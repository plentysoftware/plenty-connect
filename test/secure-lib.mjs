// Helpers for the 0.20.0 security tests: a throwaway server, and phones that sign and encrypt the way the 0.20.0
// apps do (version 2 signatures over the encrypted link), or the way older apps did.
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { generateKeyPairSync, sign, randomBytes, diffieHellman, hkdfSync, createPublicKey } from 'node:crypto';
import { makeServer } from '../src/server.mjs';
import { signingString, signingStringV2 } from '../src/auth.mjs';
import { seal, open } from '../src/store.mjs';

export const PASS = 'bin night kettle reef';

/** A box (the encrypted link) for one request to the server whose key is [serverPub]: what ConnectBox does. */
export function makeBox(serverPub) {
  const { privateKey, publicKey } = generateKeyPairSync('ec', { namedCurve: 'prime256v1' });
  const mine = publicKey.export({ type: 'spki', format: 'der' });
  const server = Buffer.from(serverPub, 'base64url');
  const secret = diffieHellman({ privateKey, publicKey: createPublicKey({ key: server, format: 'der', type: 'spki' }) });
  const salt = Buffer.concat([mine, server]);
  const reqKey = Buffer.from(hkdfSync('sha256', secret, salt, 'plenty-connect-box-v1 request', 32));
  const resKey = Buffer.from(hkdfSync('sha256', secret, salt, 'plenty-connect-box-v1 answer', 32));
  return { header: `v1 ${mine.toString('base64url')}`, seal: (b) => seal(reqKey, b), open: (b) => open(resKey, b) };
}

export async function startServer({ env = {}, now, fetchFn, setup = true, host = '192.168.1.20:8787', serverOpts = {} } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'pc-sec2-'));
  const logs = [];
  const app = makeServer({ dataDir: dir, env: { PLENTY_SETUP_CODE: 'ABCD-EFGH-IJKL', ...env }, log: (...a) => logs.push(a.map(String).join(' ')), timers: false, ...(now ? { now } : {}), ...(fetchFn ? { fetchFn } : {}), ...serverOpts });
  await new Promise((r) => app.server.listen(0, '127.0.0.1', r));
  const base = `http://127.0.0.1:${app.server.address().port}`;
  const T = { dir, app, base, logs, S: app.store };
  T.req = async (method, path, { body, headers = {}, raw } = {}) => {
    const r = await fetch(T.base + path, { method, headers: { ...(body ? { 'Content-Type': 'application/json' } : {}), ...headers }, body: raw ?? (body ? JSON.stringify(body) : undefined) });
    const buf = Buffer.from(await r.arrayBuffer());
    let json = null;
    try {
      json = JSON.parse(buf.toString('utf8'));
    } catch {
      /* not JSON */
    }
    return { status: r.status, headers: r.headers, json, buf };
  };
  T.close = async () => {
    await new Promise((r) => app.server.close(r));
    app.store.close();
    rmSync(dir, { recursive: true, force: true });
  };
  T.serverKey = () => app.store.boxKey.pub;
  T.web = (method, path, body, headers = {}) => T.req(method, path, { body, headers: { Cookie: T.cookie, Origin: T.base, ...headers } });
  /** A request over the encrypted link, unsigned (join): its answer opened. */
  T.boxed = async (method, path, body) => {
    const b = makeBox(T.serverKey());
    const bytes = body ? Buffer.from(JSON.stringify(body)) : Buffer.alloc(0);
    const r = await T.req(method, path, { raw: bytes.length ? b.seal(bytes) : undefined, headers: { 'X-Plenty-Box': b.header, 'Content-Type': 'application/octet-stream' } });
    return opened(r, b);
  };
  if (setup) {
    const s = await T.req('POST', '/api/v1/setup', { body: { setupCode: 'ABCD-EFGH-IJKL', houseName: 'Home', yourName: 'Alice', passphrase: PASS }, headers: { Host: host } });
    assert.equal(s.status, 200, JSON.stringify(s.json));
    T.cookie = s.headers.get('set-cookie').split(';')[0];
    T.adminId = s.json.person.id;
    await T.web('PUT', '/api/v1/web/addresses', { home: host });
  }
  return T;

  function opened(r, b) {
    if (r.headers.get('x-plenty-box') === 'v1' && r.buf.length) {
      const plain = b.open(r.buf);
      let json = null;
      try {
        json = JSON.parse(plain.toString('utf8'));
      } catch {
        /* a file */
      }
      return { ...r, json, buf: plain, boxed: true };
    }
    return { ...r, boxed: false };
  }
}

/** Signed in on the web page (the admin's session). */
export function webOf(T) {
  return (method, path, body, headers = {}) => T.req(method, path, { body, headers: { Cookie: T.cookie, Origin: T.base, ...headers } });
}

/**
 * A phone. call(method, path, body, { v: 2 | 1, box: true | false, raw, headers, swapBox }): signs like a 0.20.0 app
 * (v 2) or an older one (v 1), over the encrypted link unless box is false. swapBox: someone in between puts their
 * own box key in place of the phone's (returns what they could read).
 */
export function phoneOf(T, clock = () => Date.now()) {
  const { privateKey, publicKey } = generateKeyPairSync('ec', { namedCurve: 'prime256v1' });
  const p = { pub: publicKey.export({ type: 'spki', format: 'der' }).toString('base64url'), id: null, person: null };
  p.auth = (method, path, bytes, { v = 2, boxHeader = null, t = String(clock()), n = randomBytes(18).toString('base64url'), bodyHash } = {}) => {
    const text = v === 2 ? signingStringV2(method, path, t, n, bytes, bodyHash, boxHeader) : signingString(method, path, t, n, bytes, bodyHash);
    const s = sign('sha256', Buffer.from(text), privateKey).toString('base64url');
    return `PlentyConnect1 d=${p.id}, t=${t}, n=${n}, s=${s}${v === 2 ? ', v=2' : ''}`;
  };
  p.call = async (method, path, body, { v = 2, box = true, raw, headers = {}, swapBox = false, bodyHash } = {}) => {
    const bytes = raw ?? (body ? Buffer.from(JSON.stringify(body)) : Buffer.alloc(0));
    if (!box) {
      return T.req(method, path, { raw: bytes.length ? bytes : undefined, headers: { Authorization: p.auth(method, path, bytes, { v, bodyHash }), 'Content-Type': 'application/json', ...headers } });
    }
    const b = makeBox(T.serverKey());
    const auth = p.auth(method, path, bytes, { v, boxHeader: b.header, bodyHash });
    let use = b;
    if (swapBox) use = makeBox(T.serverKey()); // the one in between, with its own key, sending on what the phone signed
    const r = await T.req(method, path, { raw: bytes.length ? use.seal(bytes) : undefined, headers: { Authorization: auth, 'X-Plenty-Box': use.header, 'Content-Type': 'application/octet-stream', ...headers } });
    if (r.headers.get('x-plenty-box') === 'v1' && r.buf.length) {
      const plain = use.open(r.buf);
      let json = null;
      try {
        json = JSON.parse(plain.toString('utf8'));
      } catch {
        /* a file */
      }
      return { ...r, json, buf: plain, boxed: true };
    }
    return r;
  };
  return p;
}

/** Someone new joins (over the encrypted link, as the apps do) with a general code, or as [person]. */
export async function joinAs(T, name, { person = null, clock, app = 'notes', group } = {}) {
  const web = webOf(T);
  const inv = await web('POST', '/api/v1/web/invite', person ? { person } : {});
  assert.equal(inv.status, 200, JSON.stringify(inv.json));
  const p = phoneOf(T, clock);
  const r = await T.boxed('POST', '/api/v1/join', { code: inv.json.code, name, device: { pub: p.pub, name: `${name}'s phone`, app, version: '0.20.0', ...(group ? { group } : {}) } });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  p.id = r.json.deviceId;
  p.person = r.json.person.id;
  return p;
}

export const sync = async (p, changes, opts = {}) => {
  const r = await p.call('POST', '/api/v1/sync', { lastWins: opts.lastWins ?? false, changes: Array.isArray(changes) ? changes : [changes] }, opts);
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return Array.isArray(changes) ? r.json.results : r.json.results[0];
};
