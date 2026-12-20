// 0.35.0: rejoining after a phone is removed works the first time (SYNC-03, SYNC-13; Declan's Bookmarks case,
// 19 Dec). All on one server process, with no restart: the server keeps no removed-device state in memory, so the
// answer can't change across a restart either.
//
// Person P's phone (group G) holds a Connect-like device C, Bookmarks B and a stale Restock-like device R. The web
// page removes the whole phone; C rejoins with a new invite; R, which still thinks it's joined, asks for join codes
// and hears "removed" (and that is written in the activity log); C asks and gets them; a fresh Bookmarks joins with
// C's code at once. Only a request signed by the phone's own key ever hears "removed" or "replaced".
// The Rust server only (feature `rejoin-signed`); the Node server stays 0.22.0, so these are skipped there.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { randomBytes } from 'node:crypto';
import { startServer, joinAs, phoneOf, sync } from './blackbox/lib.mjs';

let T;
let on = false;
const G = 'b7c6d5e4f3a29180';
before(async () => {
  T = await startServer();
  const probe = await joinAs(T, 'Probe');
  on = ((await probe.call('GET', '/api/v1/hello')).json.features ?? []).includes('rejoin-signed');
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!on) return t.skip('this server answers "removed" before checking the signature (the Node server stays 0.22.0)');
  return fn(t);
});

const codeOf = (link) => new URL(link.replace('plentyconnect://', 'http://x/')).searchParams.get('c');
/** An app joining with a code (an invite, or one the Connect app made), on phone group [group], as a fresh install (apps since 0.11 say which install they are). */
async function joinWith(code, { app, group = G, name = 'Pia' }) {
  const p = phoneOf(T, () => T.now());
  const r = await T.boxed('POST', '/api/v1/join', { code, name, device: { pub: p.pub, name: 'Pixel 3a', app, version: '0.23.0', group, install: randomBytes(16).toString('base64url') } });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  p.id = r.json.deviceId;
  p.person = r.json.person.id;
  p.joined = r.json;
  return p;
}
const invite = async (person) => (await T.web('POST', '/api/v1/web/invite', person ? { person } : {})).json.code;
const refused = async () => (await T.query("SELECT COUNT(*) AS n FROM log WHERE kind = 'refused-removed'"))[0].n;
const removePhone = async (p) => assert.equal((await T.web('DELETE', `/api/v1/web/devices/${p.id}`)).status, 200);

only('a removed phone: the Connect app rejoins, a stale app hears "removed" (logged), and a fresh app joins from the Connect app first time', async () => {
  const C = await joinWith(await invite(null), { app: 'connect', name: 'Pia' });
  const B = await joinWith(await invite(C.person), { app: 'bookmarks' });
  const R = await joinWith(await invite(C.person), { app: 'restock' });
  const pre = `${B.id.slice(0, 12)}.`;
  const put = await sync(B, { c: 'bookmarks', id: `${pre}f1`, base: 0, data: { kind: 'folder', name: 'Reading', order: 0, copies: 'inherit', locked: false } });
  assert.equal(put.ok, true, JSON.stringify(put));

  await removePhone(C);
  const before = await refused();
  for (const p of [C, B, R]) assert.equal((await p.call('GET', '/api/v1/hello')).json.error, 'removed', 'every app on the phone came off');
  assert.equal(await refused(), before + 3, 'each refusal is in the activity log');

  const C2 = await joinWith(await invite(C.person), { app: 'connect' });
  const stale = await R.call('POST', '/api/v1/join-codes', { apps: ['org.plentysoftware.bookmarks'] });
  assert.equal(stale.status, 401);
  assert.equal(stale.json.error, 'removed');
  assert.equal(await refused(), before + 3, 'once an hour per phone, not once per request');

  const codes = await C2.call('POST', '/api/v1/join-codes', { apps: ['org.plentysoftware.bookmarks'] });
  assert.equal(codes.status, 200, JSON.stringify(codes.json));
  const B2 = await joinWith(codeOf(codes.json.codes['org.plentysoftware.bookmarks']), { app: 'bookmarks' });
  assert.equal(B2.person, C.person, 'the same person, no QR');
  assert.ok(B2.joined.restore.some((x) => x.prefix === pre), `the removed install's bookmarks are offered back: ${JSON.stringify(B2.joined.restore)}`);
  assert.equal((await B2.call('GET', '/api/v1/hello?app=bookmarks')).status, 200);
});

only('the phone removed again after the Connect app rejoined: the Connect app hears "removed" on its next ask', async () => {
  const C = await joinWith(await invite(null), { app: 'connect', name: 'Quinn', group: 'c0ffee0011223344' });
  await removePhone(C);
  const C2 = await joinWith(await invite(C.person), { app: 'connect', group: 'c0ffee0011223344' });
  assert.equal((await C2.call('POST', '/api/v1/join-codes', { apps: ['org.plentysoftware.notes'] })).status, 200);
  await removePhone(C2);
  const r = await C2.call('POST', '/api/v1/join-codes', { apps: ['org.plentysoftware.notes'] });
  assert.equal(r.status, 401);
  assert.equal(r.json.error, 'removed');
});

only('SYNC-13: an unknown phone and a bad signature hear "auth"; only a phone\'s own signature hears "removed"', async () => {
  // a phone id this server never had
  const ghost = phoneOf(T, () => T.now());
  ghost.id = `dev_${randomBytes(9).toString('base64url')}`;
  const g = await ghost.call('GET', '/api/v1/hello');
  assert.equal(g.status, 401);
  assert.equal(g.json.error, 'auth');
  assert.equal(g.json.message, "This server doesn't recognise this phone. If the server was moved or put back from an older backup, join it again.");

  // a removed phone's id, signed with someone else's key
  const D = await joinAs(T, 'Dee', { group: 'dd00dd00dd00dd00' });
  await removePhone(D);
  const fake = phoneOf(T, () => T.now());
  fake.id = D.id;
  const forged = await fake.call('GET', '/api/v1/hello');
  assert.equal(forged.status, 401);
  assert.equal(forged.json.error, 'auth', 'a stranger never learns the phone was removed');

  // the phone's own key: "removed"
  const own = await D.call('GET', '/api/v1/hello');
  assert.equal(own.status, 401);
  assert.equal(own.json.error, 'removed');
});
