// The black-box test helpers: everything a test needs to talk to a Plenty Connect server only over the network.
//
// With PLENTY_TEST_URL set (for example http://127.0.0.1:18990), the tests use that server. Without it, each test file
// starts its own: the Rust server when it's built (server/target/debug/plenty-connect test-server), or the old Node
// server with PLENTY_TEST_SERVER=node (or when there's no Rust build). Either way, the server is reached only over HTTP, set up
// through its API, and steered only through the /__test/ fixtures (see README.md here).

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { mkdirSync, writeFileSync, mkdtempSync, rmSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { generateKeyPairSync, sign, randomBytes, diffieHellman, hkdfSync, createPublicKey, createCipheriv, createDecipheriv, createHash } from 'node:crypto';

const HERE = dirname(fileURLToPath(import.meta.url));
export const PASS = 'bin night kettle reef';
export const SETUP_CODE = 'ABCD-EFGH-IJKL';

// ---- What a phone does, written from docs/protocol.md (not imported from the server) ----

const b64u = (b) => Buffer.from(b).toString('base64url');

/** AES-256-GCM: iv (12) | tag (16) | ciphertext. */
export function seal(key, plain) {
  const iv = randomBytes(12);
  const c = createCipheriv('aes-256-gcm', key, iv);
  const ct = Buffer.concat([c.update(plain), c.final()]);
  return Buffer.concat([iv, c.getAuthTag(), ct]);
}
export function open(key, blob) {
  const b = Buffer.from(blob);
  const d = createDecipheriv('aes-256-gcm', key, b.subarray(0, 12));
  d.setAuthTag(b.subarray(12, 28));
  return Buffer.concat([d.update(b.subarray(28)), d.final()]);
}

/** A box (the encrypted link) for one request to the server whose key is [serverPub]. */
export function makeBox(serverPub) {
  const { privateKey, publicKey } = generateKeyPairSync('ec', { namedCurve: 'prime256v1' });
  const mine = publicKey.export({ type: 'spki', format: 'der' });
  const server = Buffer.from(serverPub, 'base64url');
  const secret = diffieHellman({ privateKey, publicKey: createPublicKey({ key: server, format: 'der', type: 'spki' }) });
  const salt = Buffer.concat([mine, server]);
  const reqKey = Buffer.from(hkdfSync('sha256', secret, salt, 'plenty-connect-box-v1 request', 32));
  const resKey = Buffer.from(hkdfSync('sha256', secret, salt, 'plenty-connect-box-v1 answer', 32));
  return { header: `v1 ${b64u(mine)}`, seal: (b) => seal(reqKey, b), open: (b) => open(resKey, b) };
}

const bodyHash = (body) => createHash('sha256').update(body ?? Buffer.alloc(0)).digest('base64url');
/** The text a phone signs (version 1): the same arguments as the server's own, written from docs/protocol.md. */
export const signingString = (method, path, t, n, body, hash) => `plenty-connect-v1\n${method.toUpperCase()}\n${path}\n${t}\n${n}\n${hash ?? bodyHash(body)}`;
/** Version 2: version 1's lines with "v2", then the X-Plenty-Box header as sent, or "-". */
export const signingStringV2 = (method, path, t, n, body, hash, box) =>
  `plenty-connect-v2\n${method.toUpperCase()}\n${path}\n${t}\n${n}\n${hash ?? bodyHash(body)}\n${String(box ?? '').trim() || '-'}`;

// ---- The server under test ----

/**
 * The server under test when no PLENTY_TEST_URL is given: the Rust server (`plenty-connect test-server`, built in
 * server/target/debug), which is what ships. PLENTY_TEST_SERVER=node starts the old Node server instead (test.yml,
 * until it leaves main); with no Rust build there yet, Node too.
 */
const RUST_BIN = join(HERE, '../../server/target/debug/plenty-connect');
async function startLocal() {
  const node = process.env.PLENTY_TEST_SERVER === 'node' || !existsSync(RUST_BIN);
  const [cmd, args] = node
    ? [process.execPath, ['--disable-warning=ExperimentalWarning', join(HERE, 'start-node.mjs'), '0']]
    : [RUST_BIN, ['test-server', '0']];
  const child = spawn(cmd, args, {
    env: { ...process.env, PLENTY_TEST_FIXTURES: '1', NODE_ENV: 'test' },
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  const url = await new Promise((resolve, reject) => {
    let out = '';
    child.stdout.on('data', (d) => {
      out += d;
      const m = /listening (\S+)/.exec(out);
      if (m) resolve(m[1]);
    });
    child.on('exit', (code) => reject(new Error(`the test server stopped (${code})`)));
  });
  return { url, stop: () => child.kill('SIGTERM') };
}

/**
 * A fresh server. Options: env (extra settings), now (ms: the server's clock starts there), setup (set up the
 * household and sign in on the web page, as the old tests did), host (the Host the web page was opened on), fetchFn
 * (a stand-in for the web, written the old way: (url, opts) -> a Response or { ok, status, text(), json() }; it
 * answers through the pretend web, so the server's requests really go over HTTP).
 */
export async function startServer({ env = {}, now, setup = true, host = '192.168.1.20:8787', fetchFn } = {}) {
  const own = process.env.PLENTY_TEST_URL ? null : await startLocal();
  const base = (process.env.PLENTY_TEST_URL ?? own.url).replace(/\/+$/, '');
  const T = { base, cookie: null, adminId: null, fakeWebs: [] };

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
  const fixture = async (method, path, body) => {
    const r = await T.req(method, `/__test/${path}`, { body });
    assert.equal(r.status, 200, `the server under test has no /__test/${path} fixture: ${JSON.stringify(r.json)}`);
    return r.json;
  };
  T.reset = (extraEnv = env) => fixture('POST', 'reset', { env: extraEnv });
  T.setNow = async (ms) => (await fixture('POST', 'clock', { now: ms })).now;
  T.advance = async (ms) => (await fixture('POST', 'clock', { advance: ms })).now;
  T.now = async () => (await fixture('GET', 'clock')).now;
  T.work = () => fixture('POST', 'work');
  /** Runs the clean-up of old files and note versions now (normally after the nightly backup). */
  T.tidy = () => fixture('POST', 'tidy');
  /** Stops the server and starts it again on the same data folder (its clock and pretend web stay as they are). */
  T.restart = () => fixture('POST', 'restart');
  /** Restarts with these settings instead: { ok: true }, or { error: 'start', message } if it refuses to start with them. */
  T.restartWith = async (newEnv) => (await T.req('POST', '/__test/restart', { body: { env: newEnv } })).json;
  T.logs = async () => (await fixture('GET', 'logs')).logs;
  /** Puts a file into the server's data folder, as someone with access to the NAS would. */
  T.putDataFile = async (name, bytes = Buffer.alloc(0)) => {
    const r = await T.req('PUT', `/__test/data-file?name=${encodeURIComponent(name)}`, { raw: bytes, headers: { 'Content-Type': 'application/octet-stream' } });
    assert.equal(r.status, 200, `the server under test can't take /__test/data-file: ${r.status}`);
  };
  /** A file from the server's data folder as it is on disk (both servers keep the same folder), or null. */
  T.dataFile = async (name) => {
    const r = await T.req('GET', `/__test/data-file?name=${encodeURIComponent(name)}`);
    if (r.status === 404) return null;
    assert.equal(r.status, 200, `the server under test has no /__test/data-file fixture: ${r.status}`);
    return r.buf;
  };
  /**
   * Reads the server's database as it is on disk (a copy of plenty.db and its write-ahead log, taken through the
   * data-file fixture): rows for [sql]. Both servers keep the same data folder (Rust plan §6, rule 2), so this is how
   * a test checks something no API shows any more (a mail backup deleted with its owner).
   */
  T.query = async (sql, ...params) => {
    const dir = mkdtempSync(join(tmpdir(), 'pc-db-'));
    try {
      for (const name of ['plenty.db', 'plenty.db-wal']) {
        const bytes = await T.dataFile(name);
        if (bytes) writeFileSync(join(dir, name), bytes);
      }
      const { DatabaseSync } = await import('node:sqlite');
      const db = new DatabaseSync(join(dir, 'plenty.db'));
      try {
        return db.prepare(sql).all(...params);
      } finally {
        db.close();
      }
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  };
  /**
   * Writes a record as an older server or app left it ({ coll, id, owner, share, deleted, data, by }), as the store
   * writes one, past the rules today's API keeps: for checking what today's server does with old data.
   */
  T.putRecord = (r) => fixture('POST', 'record', r);
  /** A file's or folder's permission bits in the data folder (0o600), or null if there's none. */
  T.dataMode = async (name) => {
    const r = await T.req('GET', `/__test/data-mode?name=${encodeURIComponent(name)}`);
    if (r.status === 404) return null;
    assert.equal(r.status, 200, `the server under test has no /__test/data-mode fixture: ${r.status}`);
    return r.json.mode;
  };
  /** The names in a folder inside the data folder ('' for the folder itself), sorted; [] if there's no such folder. */
  T.dataList = async (name = '') => (await fixture('GET', `data-list?name=${encodeURIComponent(name)}`)).names;
  /**
   * The pretend web: handler(url, { method, headers, body }) answers every outgoing request the server makes with
   * a Response (or something Response can be made from). Returns the list of requests it saw.
   */
  T.fakeWeb = async (handler) => {
    const seen = [];
    const web = createServer(async (req, res) => {
      const chunks = [];
      for await (const c of req) chunks.push(c);
      const url = req.headers['x-plenty-test-url'];
      const method = req.headers['x-plenty-test-method'] ?? req.method;
      const headers = Object.fromEntries(Object.entries(req.headers).filter(([k]) => !k.startsWith('x-plenty-test-') && k !== 'host' && k !== 'content-length'));
      const call = { url, method, headers, body: Buffer.concat(chunks), home: req.headers['x-plenty-test-home'] === '1' };
      seen.push(call);
      try {
        let out = await handler(url, call);
        if (!(out instanceof Response)) out = new Response(typeof out === 'string' ? out : JSON.stringify(out));
        res.writeHead(out.status, Object.fromEntries(out.headers));
        res.end(Buffer.from(await out.arrayBuffer()));
      } catch {
        res.destroy();
      }
    });
    await new Promise((r) => web.listen(0, '127.0.0.1', r));
    T.fakeWebs.push(web);
    await fixture('POST', 'web', { url: `http://127.0.0.1:${web.address().port}/` });
    return seen;
  };
  T.close = async () => {
    for (const w of T.fakeWebs) await new Promise((r) => w.close(r));
    own?.stop();
  };
  let key = null;
  T.serverKey = () => key;
  T.loadServerKey = async () => {
    const r = await T.req('GET', '/api/v1/box');
    assert.equal(r.status, 200);
    key = r.json.key;
    return r.json;
  };
  /** Signs the admin (Alice) in on the web page again, for example after the clock has passed a sign-in's 30 days. */
  T.signIn = async () => {
    const r = await T.req('POST', '/api/v1/web/login', { body: { name: 'Alice', passphrase: PASS } });
    assert.equal(r.status, 200, JSON.stringify(r.json));
    T.cookie = r.headers.get('set-cookie').split(';')[0];
  };
  T.web = async (method, path, body, headers = {}) => {
    const r = await T.req(method, path, { body, headers: { Cookie: T.cookie, Origin: T.base, ...headers } });
    // (the comparison tool's transcripts: the web page's calls too, with PLENTY_RECORD_WEB)
    if (RECORD && process.env.PLENTY_RECORD_WEB) recorded.push({ web: true, method, path, request: body ?? null, status: r.status, answer: r.json ?? null });
    return r;
  };
  /** A request over the encrypted link, unsigned (join): its answer opened. */
  T.boxed = async (method, path, body) => {
    const b = makeBox(T.serverKey());
    const bytes = body ? Buffer.from(JSON.stringify(body)) : Buffer.alloc(0);
    const r = await T.req(method, path, { raw: bytes.length ? b.seal(bytes) : undefined, headers: { 'X-Plenty-Box': b.header, 'Content-Type': 'application/octet-stream' } });
    return openedAnswer(r, b);
  };

  await T.reset(env);
  if (now !== undefined) await T.setNow(now);
  if (fetchFn) await T.fakeWeb(oldStyle(fetchFn));
  await T.loadServerKey();
  if (setup) {
    const s = await T.req('POST', '/api/v1/setup', { body: { setupCode: SETUP_CODE, houseName: 'Home', yourName: 'Alice', passphrase: PASS }, headers: { Host: host } });
    assert.equal(s.status, 200, JSON.stringify(s.json));
    T.cookie = s.headers.get('set-cookie').split(';')[0];
    T.adminId = s.json.person.id;
    await T.web('PUT', '/api/v1/web/addresses', { home: host });
  }
  return T;
}

/** An old-style stand-in for the web, answering through the pretend web. */
function oldStyle(fetchFn) {
  return async (url, call) => {
    // headers readable in any case (HTTP lowercases them), and with .get() like real Headers
    const lower = Object.fromEntries(Object.entries(call.headers).map(([k, v]) => [k.toLowerCase(), v]));
    const headers = new Proxy(lower, { get: (o, k) => (k === 'get' ? (name) => o[String(name).toLowerCase()] ?? null : typeof k === 'string' ? o[k.toLowerCase()] : undefined) });
    // a form upload arrives as form data, as the server sent it; anything else as text
    const type = lower['content-type'] ?? '';
    let body;
    if (call.body.length && /^multipart\/form-data/i.test(type)) body = await new Request('http://local/', { method: 'POST', headers: { 'content-type': type }, body: call.body }).formData();
    else body = call.body.length ? call.body.toString('utf8') : undefined;
    const r = await fetchFn(url, { method: call.method, headers, body, home: call.home });
    if (r instanceof Response) return r;
    const status = r.status ?? (r.ok === false ? 500 : 200);
    let answerHeaders = {};
    if (r.headers) answerHeaders = typeof r.headers.entries === 'function' ? Object.fromEntries(r.headers.entries()) : r.headers;
    let bytes = '';
    if (r.arrayBuffer) bytes = Buffer.from(await r.arrayBuffer());
    else if (r.text) bytes = await r.text();
    else if (r.json) bytes = JSON.stringify(await r.json());
    // 204, 205 and 304 can't carry a body (Response refuses one, even empty)
    return new Response([204, 205, 304].includes(status) ? null : bytes, { status, headers: answerHeaders });
  };
}

function openedAnswer(r, b) {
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

/** Signed in on the web page (the admin's session). */
export function webOf(T) {
  return T.web;
}

/**
 * A phone. call(method, path, body, { v: 2 | 1, box: true | false, raw, headers, swapBox, bodyHash, t }): signs like
 * a 0.20.0 app (v 2) or an older one (v 1), over the encrypted link unless box is false. swapBox: someone in between
 * puts their own box key in place of the phone's. [clock]: what the phone's clock says (ms), sync or async.
 */
/**
 * Protocol vectors (plenty-core's vectors/protocol/): with PLENTY_RECORD set to a folder, every call a phone makes
 * (protocol v1 as the apps use it: the method, the path, the request and the opened answer) is kept, and each test
 * file writes its own <file>.json there when it ends. Test fixtures (/__test) aren't calls a phone makes.
 * With PLENTY_RECORD_WEB set as well, the web page's calls are kept too (marked web: true), for the comparison tool
 * (plenty-core tools/compare), which compares what two servers answered to the same calls.
 */
const RECORD = process.env.PLENTY_RECORD;
const recorded = [];
if (RECORD) {
  process.on('exit', () => {
    const file = (process.argv.find((a) => a.endsWith('.test.mjs')) ?? 'calls').split('/').pop().replace(/\.test\.mjs$/, '');
    mkdirSync(RECORD, { recursive: true });
    writeFileSync(join(RECORD, `${file}.json`), JSON.stringify({ writer: 'node', file, calls: recorded }, null, 1));
  });
}

export function phoneOf(T, clock = () => Date.now()) {
  const { privateKey, publicKey } = generateKeyPairSync('ec', { namedCurve: 'prime256v1' });
  const p = { pub: b64u(publicKey.export({ type: 'spki', format: 'der' })), id: null, person: null };
  p.auth = async (method, path, bytes, { v = 2, boxHeader = null, t, n = randomBytes(18).toString('base64url'), bodyHash } = {}) => {
    const when = String(t ?? (await clock()));
    const text = v === 2 ? signingStringV2(method, path, when, n, bytes, bodyHash, boxHeader) : signingString(method, path, when, n, bytes, bodyHash);
    const s = b64u(sign('sha256', Buffer.from(text), privateKey));
    return `PlentyConnect1 d=${p.id}, t=${when}, n=${n}, s=${s}${v === 2 ? ', v=2' : ''}`;
  };
  p.call = async (method, path, body, { v = 2, box = true, raw, headers = {}, swapBox = false, bodyHash, t } = {}) => {
    const bytes = raw ?? (body ? Buffer.from(JSON.stringify(body)) : Buffer.alloc(0));
    if (!box) {
      return T.req(method, path, { raw: bytes.length ? bytes : undefined, headers: { Authorization: await p.auth(method, path, bytes, { v, bodyHash, t }), 'Content-Type': 'application/json', ...headers } });
    }
    const b = makeBox(T.serverKey());
    const auth = await p.auth(method, path, bytes, { v, boxHeader: b.header, bodyHash, t });
    const use = swapBox ? makeBox(T.serverKey()) : b;
    const r = await T.req(method, path, { raw: bytes.length ? use.seal(bytes) : undefined, headers: { Authorization: auth, 'X-Plenty-Box': use.header, 'Content-Type': 'application/octet-stream', ...headers } });
    const opened = await openedAnswer(r, use);
    if (RECORD && !swapBox && raw === undefined) {
      recorded.push({ method, path, request: body ?? null, status: opened.status, answer: opened.json ?? null });
    }
    return opened;
  };
  return p;
}

/** Someone new joins (over the encrypted link, as the apps do) with a general code, or as [person]. */
export async function joinAs(T, name, { person = null, clock, app = 'notes', group } = {}) {
  const inv = await T.web('POST', '/api/v1/web/invite', person ? { person } : {});
  assert.equal(inv.status, 200, JSON.stringify(inv.json));
  const p = phoneOf(T, clock ?? (() => T.now()));
  const r = await T.boxed('POST', '/api/v1/join', { code: inv.json.code, name, device: { pub: p.pub, name: `${name}'s phone`, app, version: '0.20.0', ...(group ? { group } : {}) } });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  p.id = r.json.deviceId;
  p.person = r.json.person.id;
  return p;
}

/**
 * 0.35.0: whether this server's web page shows only its allow-list (calendars, family contacts, the household's notes
 * and lists; every other app's records only counted and downloaded). The Rust server says so in hello's features;
 * the Node server stays 0.22.0 and still lists household-shared records of every app.
 */
export const webAllowList = async (p) => ((await p.call('GET', '/api/v1/hello')).json.features ?? []).includes('web-allow-list');

export const sync = async (p, changes, opts = {}) => {
  const r = await p.call('POST', '/api/v1/sync', { lastWins: opts.lastWins ?? false, changes: Array.isArray(changes) ? changes : [changes] }, opts);
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return Array.isArray(changes) ? r.json.results : r.json.results[0];
};

/**
 * A record as phone [p] sees it over the API ({ c, id, rev, owner, share, deleted, updated, data }), or null if it
 * can't see it. Pulls everything since the start, a page at a time, as a phone does.
 */
export async function recordAs(p, c, id) {
  let since = 0;
  for (;;) {
    const r = await p.call('GET', `/api/v1/sync?c=${encodeURIComponent(c)}&since=${since}&limit=500`);
    assert.equal(r.status, 200, JSON.stringify(r.json));
    const found = r.json.changes.find((x) => x.id === id);
    if (found) return found;
    if (!r.json.more) return null;
    since = r.json.until;
  }
}
