// The security checks: what someone who isn't in the household (or a household member trying to be
// someone else) must not be able to do.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';

import { join } from 'node:path';
import { generateKeyPairSync, sign, randomBytes } from 'node:crypto';
// Black-box: the server is reached only over HTTP (test/blackbox).
import { startServer, signingString } from './blackbox/lib.mjs';

let T, base, cookie, adminId;
const env = { PLENTY_SETUP_CODE: 'ABCD-EFGH-IJKL', PLENTY_REQUIRE_ENCRYPTION: '0' };

const req = async (method, path, { body, headers = {}, raw } = {}) => {
  const r = await fetch(base + path, { method, headers: { ...(body ? { 'Content-Type': 'application/json' } : {}), ...headers }, body: raw ?? (body ? JSON.stringify(body) : undefined) });
  const type = r.headers.get('content-type') ?? '';
  return { status: r.status, headers: r.headers, json: type.includes('json') ? await r.json() : null };
};
const web = (method, path, body, headers = {}) => req(method, path, { body, headers: { Cookie: cookie, ...headers } });

function phone() {
  const { privateKey, publicKey } = generateKeyPairSync('ec', { namedCurve: 'prime256v1' });
  const p = { pub: publicKey.export({ type: 'spki', format: 'der' }).toString('base64url'), id: null };
  p.signed = (method, path, body, { t = String(Date.now()), n = randomBytes(18).toString('base64url') } = {}) => {
    const bytes = body ? Buffer.from(JSON.stringify(body)) : Buffer.alloc(0);
    const s = sign('sha256', Buffer.from(signingString(method, path, t, n, bytes)), privateKey).toString('base64url');
    return { raw: bytes.length ? bytes : undefined, headers: { Authorization: `PlentyConnect1 d=${p.id}, t=${t}, n=${n}, s=${s}`, 'Content-Type': 'application/json' } };
  };
  p.call = (method, path, body, opts) => req(method, path, p.signed(method, path, body, opts));
  return p;
}

before(async () => {
  T = await startServer({ env, setup: false });
  base = T.base;
  const r = await req('POST', '/api/v1/setup', { body: { setupCode: env.PLENTY_SETUP_CODE, houseName: 'Home', yourName: 'Admin', passphrase: 'bin night kettle reef' } });
  assert.equal(r.status, 200);
  cookie = r.headers.get('set-cookie').split(';')[0];
  adminId = r.json.person.id;
});
after(async () => {
  await T.close();
});

test('a broken address on the web page answers 400 instead of stopping the server', async () => {
  const r = await fetch(base + '/%E0%A4%A');
  assert.equal(r.status, 400);
  const still = await req('GET', '/api/v1/health');
  assert.equal(still.status, 200);
});

test('files outside the web page folder are never served', async () => {
  for (const p of ['/../package.json', '/..%2f..%2fpackage.json', '/%2e%2e/%2e%2e/etc/passwd', '/../src/store.mjs']) {
    const r = await fetch(base + p);
    const text = await r.text();
    assert.ok(!text.includes('"name"') || text.includes('<!doctype') || text.includes('<!DOCTYPE'), p);
    assert.ok(!text.includes('openStore'), p);
  }
});

test('security headers are on every answer', async () => {
  const r = await fetch(base + '/');
  assert.equal(r.headers.get('x-frame-options'), 'DENY');
  assert.match(r.headers.get('content-security-policy'), /frame-ancestors 'none'/);
  assert.equal(r.headers.get('referrer-policy'), 'no-referrer');
  assert.ok(r.headers.get('permissions-policy'));
  const https = await fetch(base + '/api/v1/health', { headers: { 'X-Forwarded-Proto': 'https' } });
  assert.match(https.headers.get('strict-transport-security') ?? '', /max-age/);
});

test('a phone joining with a general code can\'t join as someone already on the server', async () => {
  const inv = await web('POST', '/api/v1/web/invite', {});
  const p = phone();
  const j = await req('POST', '/api/v1/join', { body: { code: inv.json.code, name: 'Mallory', person: adminId, device: { name: 'x', pub: p.pub } } });
  assert.equal(j.status, 200);
  assert.notEqual(j.json.person.id, adminId, 'got a new person, not the admin');
  assert.equal(j.json.person.name, 'Mallory');
});

test('a signed request can\'t be sent twice, even after the server restarts', async () => {
  const inv = await web('POST', '/api/v1/web/invite', { person: adminId });
  const p = phone();
  const j = await req('POST', '/api/v1/join', { body: { code: inv.json.code, device: { name: 'Admin phone', pub: p.pub } } });
  p.id = j.json.deviceId;
  const once = p.signed('GET', '/api/v1/hello');
  assert.equal((await req('GET', '/api/v1/hello', once)).status, 200);
  assert.equal((await req('GET', '/api/v1/hello', once)).status, 401);
  await T.restart();
  assert.equal((await req('GET', '/api/v1/hello', once)).status, 401, 'still refused after a restart');
  assert.equal((await p.call('GET', '/api/v1/hello')).status, 200);
  // an old request (signed 11 minutes ago) is refused too
  assert.equal((await p.call('GET', '/api/v1/hello', null, { t: String(Date.now() - 11 * 60_000) })).status, 401);
  // and so is one signed by a different key
  const other = phone();
  other.id = p.id;
  assert.equal((await other.call('GET', '/api/v1/hello')).status, 401);
});

test('web requests from another site are refused', async () => {
  const r = await web('GET', '/api/v1/web/overview', null, { Origin: 'https://evil.example.com' });
  assert.equal(r.status, 403);
  const login = await req('POST', '/api/v1/web/login', { body: { passphrase: 'x' }, headers: { Origin: 'https://evil.example.com' } });
  assert.equal(login.status, 403);
  const ok = await web('GET', '/api/v1/web/overview');
  assert.equal(ok.status, 200);
});

test('without a session, nothing on the web side answers', async () => {
  for (const p of ['/api/v1/web/overview', '/api/v1/web/people', '/api/v1/web/devices']) {
    const r = await req('GET', p);
    assert.ok([401, 404, 405].includes(r.status), `${p}: ${r.status}`);
  }
});

test('wrong passphrases slow down', async () => {
  let last;
  for (let i = 0; i < 6; i++) last = await req('POST', '/api/v1/web/login', { body: { passphrase: 'wrong wrong wrong' } });
  assert.equal(last.status, 429);
});

test('with PLENTY_REQUIRE_ENCRYPTION, plain phone requests are refused', async () => {
  env.PLENTY_REQUIRE_ENCRYPTION = '1';
  assert.equal((await T.restartWith(env)).ok, true);
  const inv = await web('POST', '/api/v1/web/invite', { person: adminId });
  // joining with a plain request still works (the code is single-use); syncing in the open doesn't
  const p = phone();
  const j = await req('POST', '/api/v1/join', { body: { code: inv.json.code, device: { name: 'Plain phone', pub: p.pub } } });
  p.id = j.json.deviceId;
  const r = await p.call('GET', '/api/v1/hello');
  assert.equal(r.status, 400);
  assert.equal(r.json.error, 'box');
  delete env.PLENTY_REQUIRE_ENCRYPTION;
});
