// 0.36.0, K9: the web page's other ways in. Passkeys (WebAuthn, ES256, no attestation) for a page opened by a name
// over https, and Pocket ID (or any OpenID Connect sign-in) with the code flow and PKCE. Only admins get in, each
// challenge and state works once, and a copied passkey (its count going back) is refused. Made-up people only.
// The Rust server only (the Node server stays 0.22.0, so these are skipped under `npm test`).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { generateKeyPairSync, sign, createHash, randomBytes } from 'node:crypto';
import { startServer, joinAs } from './blackbox/lib.mjs';

const NAME = 'connect.example.com';
const ORIGIN = `https://${NAME}`;
const ISSUER = 'https://id.example.com';
const b64u = (b) => Buffer.from(b).toString('base64url');
const sha = (b) => createHash('sha256').update(b).digest();

let T;
let on = false;
before(async () => {
  T = await startServer();
  on = ((await (await joinAs(T, 'Probe')).call('GET', '/api/v1/hello')).json.features ?? []).includes('passkeys');
  if (on) {
    const r = await T.web('PUT', '/api/v1/web/addresses', { home: '192.168.1.20:8787', away: ORIGIN });
    assert.equal(r.status, 200, JSON.stringify(r.json));
  }
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!on) return t.skip('this server has no passkeys yet (the Node server stays 0.22.0)');
  return fn(t);
});
/** The web page opened by its name, signed in (or not, with cookie null). */
const named = (method, path, body, { cookie = T.cookie, ip } = {}) => T.req(method, path, {
  body,
  headers: { Origin: ORIGIN, ...(cookie ? { Cookie: cookie } : {}), ...(ip ? { 'X-Forwarded-For': ip } : {}) },
});
const u32 = (n) => {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(n);
  return b;
};

// one made-up authenticator
const { publicKey, privateKey } = generateKeyPairSync('ec', { namedCurve: 'P-256' });
const other = generateKeyPairSync('ec', { namedCurve: 'P-256' });
const credId = randomBytes(16);
const authData = (flags, count, withKey = false) => Buffer.concat([
  sha(NAME), Buffer.from([flags]), u32(count),
  ...(withKey ? [Buffer.alloc(16), Buffer.from([0, credId.length]), credId, Buffer.from([0xa0])] : []),
]);
const clientData = (type, challenge, origin = ORIGIN) => Buffer.from(JSON.stringify({ type, challenge, origin, crossOrigin: false }));
let passkey;

only('an admin adds a passkey on the page opened by its name; an address (an IP) can\'t have one', async () => {
  const byIp = await T.web('POST', '/api/v1/web/passkeys/start', {});
  assert.equal(byIp.status, 409);
  assert.equal(byIp.json.error, 'passkey-address');
  const st = await named('POST', '/api/v1/web/passkeys/start', {});
  assert.equal(st.status, 200, JSON.stringify(st.json));
  assert.equal(st.json.rp.id, NAME);
  assert.equal(st.json.user.name, 'Alice');
  const body = (challenge, wait) => ({
    wait, id: b64u(credId), clientData: b64u(clientData('webauthn.create', challenge)),
    authData: b64u(authData(0x45, 0, true)), publicKey: b64u(publicKey.export({ type: 'spki', format: 'der' })), alg: -7, name: 'Made-up laptop',
  });
  const wrong = await named('POST', '/api/v1/web/passkeys', body('not-the-challenge', st.json.wait));
  assert.equal(wrong.status, 400, 'a different challenge is refused');
  const again = await named('POST', '/api/v1/web/passkeys', body(st.json.challenge, st.json.wait));
  assert.equal(again.status, 400, 'and that challenge is gone once tried');
  const st2 = await named('POST', '/api/v1/web/passkeys/start', {});
  const rsa = await named('POST', '/api/v1/web/passkeys', { ...body(st2.json.challenge, st2.json.wait), alg: -257 });
  assert.equal(rsa.status, 400, 'ES256 only');
  const st3 = await named('POST', '/api/v1/web/passkeys/start', {});
  const ok = await named('POST', '/api/v1/web/passkeys', body(st3.json.challenge, st3.json.wait));
  assert.equal(ok.status, 200, JSON.stringify(ok.json));
  passkey = ok.json.passkey;
  assert.equal(passkey.name, 'Made-up laptop');
  const list = await named('GET', '/api/v1/web/passkeys');
  assert.deepEqual(list.json.passkeys.map((k) => k.name), ['Made-up laptop']);
  assert.ok(!JSON.stringify(list.json).includes('spki'), 'the key itself is never sent back');
  assert.equal((await T.req('GET', '/api/v1/about')).json.signIn.passkeys, true, 'the sign-in page offers it now');
  // a phone that isn't an admin's can't, and nobody signed out can
  const p = await joinAs(T, 'Nina');
  assert.ok([401, 403].includes((await p.call('GET', '/api/v1/web/passkeys')).status));
  assert.equal((await named('GET', '/api/v1/web/passkeys', undefined, { cookie: null })).status, 401);
});

/** A passkey sign-in from the page, signed by `key` with `count`. */
async function passkeyLogin({ key = privateKey, count, origin = ORIGIN, ip } = {}) {
  const st = await named('POST', '/api/v1/web/login/passkey/start', {}, { cookie: null, ip });
  assert.equal(st.status, 200, JSON.stringify(st.json));
  assert.equal(st.json.rpId, NAME);
  const ad = authData(0x05, count);
  const cd = clientData('webauthn.get', st.json.challenge, origin);
  const signature = sign('sha256', Buffer.concat([ad, sha(cd)]), { key, dsaEncoding: 'der' });
  const body = { wait: st.json.wait, id: b64u(credId), clientData: b64u(cd), authData: b64u(ad), signature: b64u(signature) };
  return named('POST', '/api/v1/web/login/passkey', body, { cookie: null, ip });
}

only('a passkey signs its admin in; another key, another page or a count that goes back is refused', async () => {
  assert.equal((await passkeyLogin({ key: other.privateKey, count: 1, ip: '198.51.100.31' })).status, 401, 'signed by another key');
  assert.equal((await passkeyLogin({ count: 1, origin: 'https://evil.example.com', ip: '198.51.100.32' })).status, 400, 'made for another page');
  const r = await passkeyLogin({ count: 1 });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.person.name, 'Alice');
  const cookie = r.headers.get('set-cookie').split(';')[0];
  assert.equal((await named('GET', '/api/v1/web/overview', undefined, { cookie })).status, 200, 'that sign-in works');
  const copied = await passkeyLogin({ count: 1, ip: '198.51.100.33' });
  assert.equal(copied.status, 401, 'the same count again: a copy');
  assert.match(copied.json.message, /copied/);
  const used = (await named('GET', '/api/v1/web/passkeys')).json.passkeys[0];
  assert.ok(used.used, 'when it was last used');
});

only('an admin removes their passkey, and it no longer signs in', async () => {
  const r = await named('DELETE', `/api/v1/web/passkeys/${passkey.key}`);
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.deepEqual((await named('GET', '/api/v1/web/passkeys')).json.passkeys, []);
  assert.equal((await passkeyLogin({ count: 5, ip: '198.51.100.34' })).status, 401);
  assert.equal((await T.req('GET', '/api/v1/about')).json.signIn.passkeys, false);
});

only('Pocket ID: off by default; an admin turns it on, links their account, then signs in with it', async () => {
  let lastForm = null;
  const calls = await T.fakeWeb((url, call) => {
    if (url === `${ISSUER}/.well-known/openid-configuration`) {
      return { issuer: ISSUER, authorization_endpoint: `${ISSUER}/authorize`, token_endpoint: `${ISSUER}/api/oidc/token`, userinfo_endpoint: `${ISSUER}/api/oidc/userinfo` };
    }
    if (url === `${ISSUER}/api/oidc/token`) {
      const f = new URLSearchParams(call.body.toString());
      lastForm = { form: f, auth: call.headers.authorization };
      if (!['good', 'other'].includes(f.get('code'))) return new Response('{}', { status: 400 });
      return { access_token: `tok-${f.get('code')}`, token_type: 'Bearer' };
    }
    if (url === `${ISSUER}/api/oidc/userinfo`) {
      if (call.headers.authorization === 'Bearer tok-good') return { sub: 'made-up-alice' };
      if (call.headers.authorization === 'Bearer tok-other') return { sub: 'made-up-mallory' };
      return new Response('{}', { status: 401 });
    }
    return new Response('', { status: 404 });
  });
  const first = await named('GET', '/api/v1/web/oidc');
  assert.equal(first.json.on, false, 'off by default');
  assert.equal((await named('POST', '/api/v1/web/login/oidc/start', {}, { cookie: null })).status, 409, 'no button while it is off');
  assert.equal((await named('PUT', '/api/v1/web/oidc', { on: true, issuer: ISSUER, clientId: 'connect' })).status, 400, 'a secret is needed');
  assert.equal((await named('PUT', '/api/v1/web/oidc', { on: true, issuer: 'http://id.example.com', clientId: 'connect', clientSecret: 'x' })).status, 400, 'https only');
  const nowhere = await named('PUT', '/api/v1/web/oidc', { on: true, issuer: 'https://nowhere.example.com', clientId: 'connect', clientSecret: 'made-up-secret' });
  assert.equal(nowhere.status, 502, 'a wrong address is said now');
  const put = await named('PUT', '/api/v1/web/oidc', { on: true, issuer: `${ISSUER}/`, clientId: 'connect', clientSecret: 'made-up-secret' });
  assert.equal(put.status, 200, JSON.stringify(put.json));
  assert.equal(put.json.on, true);
  assert.equal(put.json.issuer, ISSUER);
  assert.equal(put.json.hasSecret, true);
  assert.ok(!JSON.stringify(put.json).includes('made-up-secret'), 'the secret is never sent back');
  assert.equal((await T.req('GET', '/api/v1/about')).json.signIn.oidc, null, 'no button until an admin has linked');

  // nobody linked yet: the account is refused
  const tryIt = async (code, { cookie = null, path = '/api/v1/web/login/oidc/start', ip } = {}) => {
    const st = await named('POST', path, {}, { cookie, ip });
    assert.equal(st.status, 200, JSON.stringify(st.json));
    const u = new URL(st.json.url);
    return { u, done: await named('POST', '/api/v1/web/login/oidc', { code, state: u.searchParams.get('state') }, { cookie, ip }) };
  };
  assert.equal((await tryIt('good', { ip: '198.51.100.41' })).done.status, 401, 'not linked to anyone');

  // Alice links her account while signed in
  const { u, done } = await tryIt('good', { cookie: T.cookie, path: '/api/v1/web/oidc/link' });
  assert.equal(done.status, 200, JSON.stringify(done.json));
  assert.equal(done.json.linked, true);
  assert.equal(`${u.origin}${u.pathname}`, `${ISSUER}/authorize`);
  assert.equal(u.searchParams.get('client_id'), 'connect');
  assert.equal(u.searchParams.get('redirect_uri'), `${ORIGIN}/?signin=oidc`);
  assert.equal(u.searchParams.get('code_challenge_method'), 'S256');
  assert.equal(u.searchParams.get('code_challenge'), b64u(sha(lastForm.form.get('code_verifier'))), 'PKCE: the verifier matches');
  assert.equal(lastForm.auth, `Basic ${Buffer.from('connect:made-up-secret').toString('base64')}`, 'the client secret goes to the issuer only');
  assert.equal((await named('GET', '/api/v1/web/oidc')).json.linked, true);
  assert.equal((await T.req('GET', '/api/v1/about')).json.signIn.oidc, 'Pocket ID');

  // now the sign-in page's button signs her in; a state works once; another account is refused
  const signIn = await tryIt('good');
  assert.equal(signIn.done.status, 200, JSON.stringify(signIn.done.json));
  assert.equal(signIn.done.json.person.name, 'Alice');
  const cookie = signIn.done.headers.get('set-cookie').split(';')[0];
  assert.equal((await named('GET', '/api/v1/web/overview', undefined, { cookie })).status, 200);
  const replay = await named('POST', '/api/v1/web/login/oidc', { code: 'good', state: signIn.u.searchParams.get('state') }, { cookie: null, ip: '198.51.100.42' });
  assert.equal(replay.status, 400, 'a state works once');
  assert.equal((await tryIt('other', { ip: '198.51.100.43' })).done.status, 401, 'an account nobody linked');
  assert.ok(calls.every((c) => c.url.startsWith(ISSUER) || c.url.startsWith('https://nowhere.example.com')), 'nothing else is asked');

  // unlinking takes the button away again
  assert.equal((await named('DELETE', '/api/v1/web/oidc/link')).status, 200);
  assert.equal((await named('GET', '/api/v1/web/oidc')).json.linked, false);
  assert.equal((await tryIt('good', { ip: '198.51.100.44' })).done.status, 401);
});

only('the sign-in routes are admin only, and a page elsewhere is refused', async () => {
  const p = await joinAs(T, 'Ozzie');
  for (const [method, path, body] of [
    ['GET', '/api/v1/web/oidc'], ['PUT', '/api/v1/web/oidc', { on: false }], ['POST', '/api/v1/web/oidc/link', {}],
    ['DELETE', '/api/v1/web/oidc/link'], ['POST', '/api/v1/web/passkeys/start', {}], ['POST', '/api/v1/web/passkeys', {}],
  ]) {
    assert.ok([401, 403].includes((await p.call(method, path, body)).status), `${method} ${path} from a phone`);
    assert.ok([401, 403].includes((await named(method, path, body, { cookie: null })).status), `${method} ${path} signed out`);
  }
  const evil = await T.req('POST', '/api/v1/web/login/passkey/start', { body: {}, headers: { Origin: 'https://evil.example.com' } });
  assert.equal(evil.status, 403, 'another site can\'t start a sign-in');
});
