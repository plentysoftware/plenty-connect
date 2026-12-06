// 0.20.0: sending files through Plenty Connect (Plenty Files 0.4.0). The phones seal the file and its name; the
// server keeps sealed bytes it can't read, for the recipient's devices only, for 7 days.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { generateKeyPairSync, createHash, randomBytes } from 'node:crypto';
import { readFileSync, existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { startServer, joinAs, webOf, phoneOf } from './secure-lib.mjs';

let T;
let web;
before(async () => {
  T = await startServer();
  web = webOf(T);
});
after(async () => {
  await T.close();
});

const inboxKey = () => generateKeyPairSync('ec', { namedCurve: 'prime256v1' }).publicKey.export({ type: 'spki', format: 'der' }).toString('base64url');
const sha = (b) => createHash('sha256').update(b).digest('base64url');
/** Sends a parcel's body the way the shared uploadStream does: streamed, signed by its sha256. */
const putBody = (p, id, bytes, hash = sha(bytes)) => p.call('PUT', `/api/v1/parcels/${id}/body`, null, { box: false, raw: bytes, bodyHash: hash, headers: { 'X-Content-SHA256': hash, 'Content-Type': 'application/octet-stream' } });
async function files(name) {
  const p = await joinAs(T, name, { app: 'files' });
  assert.equal((await p.call('PUT', '/api/v1/inbox-key', { key: inboxKey(), app: 'files' })).status, 200);
  return p;
}
async function send(from, to, bytes, { name = 'c2VhbGVkLW5hbWU', keys } = {}) {
  const r = await from.call('POST', '/api/v1/parcels', { to: to.person, keys: keys ?? { [to.id]: 'd3JhcHBlZA' }, name, size: bytes.length, sha256: sha(bytes) });
  return r;
}

test('people lists everyone on the server, with only the devices that published an inbox key', async () => {
  const a = await files('Ada');
  const b = await joinAs(T, 'Bea', { app: 'notes' });
  const list = (await a.call('GET', '/api/v1/people')).json.people;
  const ada = list.find((p) => p.id === a.person);
  assert.equal(ada.devices.length, 1);
  assert.equal(ada.devices[0].id, a.id);
  assert.equal(ada.devices[0].app, 'files');
  assert.deepEqual(list.find((p) => p.id === b.person).devices, []);
  // a key that isn't P-256 is refused; a new one replaces the old
  assert.equal((await a.call('PUT', '/api/v1/inbox-key', { key: 'bm90IGEga2V5', app: 'files' })).status, 400);
  const k2 = inboxKey();
  await a.call('PUT', '/api/v1/inbox-key', { key: k2, app: 'files' });
  assert.equal((await a.call('GET', '/api/v1/people')).json.people.find((p) => p.id === a.person).devices[0].key, k2);
});

test('a parcel goes from one person to another: the server keeps exactly the sealed bytes, never a name it can read', async () => {
  const a = await files('Alf');
  const b = await files('Bob');
  const body = randomBytes(200_000);
  const made = await send(a, b, body, { name: 'U0VBTEVELU5BTUUtWFla' });
  assert.equal(made.status, 200, JSON.stringify(made.json));
  const id = made.json.id;
  // not listed until the body is in
  assert.equal((await b.call('GET', '/api/v1/parcels')).json.parcels.length, 0);
  assert.equal((await putBody(a, id, body)).status, 200);
  // stored as it came: the same bytes
  assert.ok(readFileSync(join(T.dir, 'parcels', id)).equals(body));
  // the sealed name and wrapped keys are sealed again at rest, so the database never has them in the clear
  const raw = readFileSync(join(T.dir, 'plenty.db'));
  assert.ok(!raw.includes(Buffer.from('U0VBTEVELU5BTUUtWFla')));
  const list = (await b.call('GET', '/api/v1/parcels')).json.parcels;
  assert.equal(list.length, 1);
  assert.deepEqual({ ...list[0], sent: 0, expires: 0 }, { id, from: a.person, fromName: 'Alf', size: body.length, sent: 0, expires: 0, key: 'd3JhcHBlZA', name: 'U0VBTEVELU5BTUUtWFla' });
  assert.ok(list[0].expires - list[0].sent >= 7 * 86_400_000 - 1000);
  const got = await b.call('GET', `/api/v1/parcels/${id}/body`);
  assert.equal(got.status, 200);
  assert.ok(got.buf.equals(body));
  // picked up: gone, file and all
  assert.equal((await b.call('DELETE', `/api/v1/parcels/${id}`)).status, 200);
  assert.equal((await b.call('GET', '/api/v1/parcels')).json.parcels.length, 0);
  assert.equal(existsSync(join(T.dir, 'parcels', id)), false);
  // the log never has the name
  assert.ok(!JSON.stringify(T.S.log(50)).includes('U0VBTEVE'));
});

test('only the recipient lists, downloads or deletes it (the sender may cancel); the answer is the same 404 for anyone else', async () => {
  const a = await files('Ari');
  const b = await files('Bec');
  const c = await files('Cyd');
  const body = Buffer.from('sealed');
  const id = (await send(a, b, body)).json.id;
  await putBody(a, id, body);
  assert.equal((await c.call('GET', '/api/v1/parcels')).json.parcels.length, 0);
  const steal = await c.call('GET', `/api/v1/parcels/${id}/body`);
  assert.equal(steal.status, 404);
  const none = await c.call('GET', '/api/v1/parcels/pcl_AAAAAAAAAAAAAAAA/body');
  assert.equal(none.status, 404);
  assert.equal(steal.json.message, none.json.message);
  assert.equal((await c.call('DELETE', `/api/v1/parcels/${id}`)).status, 404);
  // the sender can't download it either (it's for the recipient), but can cancel it
  assert.equal((await a.call('GET', `/api/v1/parcels/${id}/body`)).status, 404);
  assert.equal((await a.call('DELETE', `/api/v1/parcels/${id}`)).status, 200);
  assert.equal((await b.call('GET', '/api/v1/parcels')).json.parcels.length, 0);
});

test('a parcel lists only for the devices it has a key for', async () => {
  const a = await files('Abe');
  const b = await files('Bo');
  // Bo's second device, with its own inbox key
  const inv = await web('POST', '/api/v1/web/invite', { person: b.person });
  const b2 = phoneOf(T);
  const j = await T.boxed('POST', '/api/v1/join', { code: inv.json.code, device: { pub: b2.pub, name: 'Tablet', app: 'files', version: '0.4.0' } });
  b2.id = j.json.deviceId;
  b2.person = j.json.person.id;
  await b2.call('PUT', '/api/v1/inbox-key', { key: inboxKey(), app: 'files' });
  const body = Buffer.from('for the phone only');
  const id = (await send(a, b, body, { keys: { [b.id]: 'a2V5' } })).json.id;
  await putBody(a, id, body);
  assert.equal((await b.call('GET', '/api/v1/parcels')).json.parcels.length, 1);
  assert.equal((await b2.call('GET', '/api/v1/parcels')).json.parcels.length, 0);
});

test('keys only for the recipient\'s devices with an inbox key; a removed device\'s key is gone', async () => {
  const a = await files('Amy');
  const b = await files('Ben');
  const c = await files('Cat');
  const body = Buffer.from('x');
  // a key for someone else's device, or a device id that isn't anyone's
  assert.equal((await send(a, b, body, { keys: { [c.id]: 'a2V5' } })).status, 400);
  assert.equal((await send(a, b, body, { keys: { dev_AAAAAAAAAAAA: 'a2V5' } })).status, 400);
  assert.equal((await send(a, b, body, { keys: {} })).status, 400);
  // someone who isn't on the server
  assert.equal((await a.call('POST', '/api/v1/parcels', { to: 'per_AAAAAAAA', keys: { [b.id]: 'a' }, name: 'n', size: 1, sha256: sha(body) })).status, 404);
  // Ben's phone is removed: its key goes, so nothing more can be sent to it
  await web('DELETE', `/api/v1/web/devices/${b.id}`);
  assert.equal(T.S.db.prepare('SELECT COUNT(*) AS n FROM inbox_keys WHERE device = ?').get(b.id).n, 0);
  assert.deepEqual((await a.call('GET', '/api/v1/people')).json.people.find((p) => p.id === b.person).devices, []);
  assert.equal((await send(a, b, body)).status, 400);
});

test('the body must match the size and SHA-256 it was sent with; only the sending device uploads it, once', async () => {
  const a = await files('Ash');
  const b = await files('Bai');
  const body = randomBytes(5000);
  const id = (await send(a, b, body)).json.id;
  // someone else (even the recipient) can't upload it
  assert.equal((await putBody(b, id, body)).status, 404);
  // different bytes (signed with their own hash, which isn't the parcel's)
  const wrong = randomBytes(5000);
  assert.equal((await putBody(a, id, wrong)).status, 400);
  // the right hash, wrong bytes: refused, and nothing is kept
  const lie = await putBody(a, id, wrong, sha(body));
  assert.equal(lie.status, 400, 'the bytes are checked against the sha256 the phone signed');
  // the wrong size
  const short = body.subarray(0, 4000);
  assert.equal((await putBody(a, id, short)).status, 400);
  assert.equal(readdirSync(join(T.dir, 'parcels')).filter((f) => f.startsWith(id)).length, 0);
  // the right one, once
  assert.equal((await putBody(a, id, body)).status, 200);
  assert.equal((await putBody(a, id, body)).status, 409);
});

test('limits: the biggest parcel and what may wait answer 413 with words to show; an admin sets them', async () => {
  const a = await files('Ali');
  const b = await files('Bri');
  const lim = (await web('GET', '/api/v1/web/parcels')).json.limits;
  assert.deepEqual(lim, { maxBytes: 2 * 1024 ** 3, perPersonBytes: 10 * 1024 ** 3 });
  const huge = await a.call('POST', '/api/v1/parcels', { to: b.person, keys: { [b.id]: 'k' }, name: 'n', size: 3 * 1024 ** 3, sha256: 'A'.repeat(43) });
  assert.equal(huge.status, 413);
  assert.match(huge.json.message, /too big/);
  // an admin sets 2 MB a parcel and 3 MB waiting
  assert.equal((await web('PUT', '/api/v1/web/parcels', { maxBytes: 2 * 1024 * 1024, perPersonBytes: 3 * 1024 * 1024 })).status, 200);
  assert.equal((await web('PUT', '/api/v1/web/parcels', { maxBytes: 5 * 1024 * 1024, perPersonBytes: 3 * 1024 * 1024 })).status, 400);
  const mb = 1024 * 1024;
  const one = await a.call('POST', '/api/v1/parcels', { to: b.person, keys: { [b.id]: 'k' }, name: 'n', size: 2 * mb, sha256: 'A'.repeat(43) });
  assert.equal(one.status, 200);
  const two = await a.call('POST', '/api/v1/parcels', { to: b.person, keys: { [b.id]: 'k' }, name: 'n', size: 2 * mb, sha256: 'A'.repeat(43) });
  assert.equal(two.status, 413);
  assert.match(two.json.message, /Bri has too many files waiting/);
  // and from one sender to anyone: what they have waiting counts too
  const c = await files('Cal');
  const three = await a.call('POST', '/api/v1/parcels', { to: c.person, keys: { [c.id]: 'k' }, name: 'n', size: 2 * mb, sha256: 'A'.repeat(43) });
  assert.equal(three.status, 413);
  assert.match(three.json.message, /You have too many files waiting/);
  await web('PUT', '/api/v1/web/parcels', { maxBytes: 2 * 1024 ** 3, perPersonBytes: 10 * 1024 ** 3 });
});

test('what someone sent and is still waiting counts toward their space on the server', async () => {
  const U = await startServer({ env: { PLENTY_STORAGE_PER_PERSON_GB: String(1 / 1024) } }); // 1 MB each
  try {
    const p1 = await joinAs(U, 'Sender', { app: 'files' });
    const p2 = await joinAs(U, 'Getter', { app: 'files' });
    await p2.call('PUT', '/api/v1/inbox-key', { key: inboxKey(), app: 'files' });
    const ok = await p1.call('POST', '/api/v1/parcels', { to: p2.person, keys: { [p2.id]: 'k' }, name: 'n', size: 600_000, sha256: 'A'.repeat(43) });
    assert.equal(ok.status, 200);
    assert.ok(U.S.usedBy(p1.person) >= 600_000);
    const full = await p1.call('POST', '/api/v1/parcels', { to: p2.person, keys: { [p2.id]: 'k' }, name: 'n', size: 600_000, sha256: 'A'.repeat(43) });
    assert.equal(full.status, 507);
    assert.match(full.json.message, /files waiting to be picked up/);
  } finally {
    await U.close();
  }
});

test('parcels go 7 days after they\'re sent, and an upload that never finished goes after a day', async () => {
  let t = Date.now();
  const U = await startServer({ now: () => t });
  try {
    const a = await joinAs(U, 'Old', { app: 'files', clock: () => t });
    const b = await joinAs(U, 'Older', { app: 'files', clock: () => t });
    await b.call('PUT', '/api/v1/inbox-key', { key: inboxKey(), app: 'files' });
    const body = Buffer.from('soon gone');
    const done = (await a.call('POST', '/api/v1/parcels', { to: b.person, keys: { [b.id]: 'k' }, name: 'n', size: body.length, sha256: sha(body) })).json.id;
    await putBody(a, done, body);
    const unfinished = (await a.call('POST', '/api/v1/parcels', { to: b.person, keys: { [b.id]: 'k' }, name: 'n', size: 5, sha256: 'A'.repeat(43) })).json.id;
    t += 25 * 3600_000;
    await U.app.work();
    assert.equal(U.S.db.prepare('SELECT COUNT(*) AS n FROM parcels WHERE id = ?').get(unfinished).n, 0, 'unfinished: gone after a day');
    assert.equal((await b.call('GET', '/api/v1/parcels')).json.parcels.length, 1);
    t += 6 * 86_400_000;
    assert.equal((await b.call('GET', '/api/v1/parcels')).json.parcels.length, 0, 'out of time: not listed');
    await U.app.work();
    assert.equal(existsSync(join(U.dir, 'parcels', done)), false);
  } finally {
    await U.close();
  }
});

test('deleting a person deletes the parcels they sent and the ones waiting for them, and their inbox keys', async () => {
  const a = await files('Ann');
  const b = await files('Bill');
  const body = Buffer.from('bye');
  const toB = (await send(a, b, body)).json.id;
  await putBody(a, toB, body);
  const fromB = (await send(b, a, body, { keys: { [a.id]: 'k' } })).json.id;
  await web('DELETE', `/api/v1/web/people/${b.person}`);
  await web('DELETE', `/api/v1/web/people/${b.person}?now=1`);
  assert.equal(T.S.db.prepare('SELECT COUNT(*) AS n FROM parcels WHERE id IN (?, ?)').get(toB, fromB).n, 0);
  assert.equal(existsSync(join(T.dir, 'parcels', toB)), false);
  assert.equal(T.S.db.prepare('SELECT COUNT(*) AS n FROM inbox_keys WHERE device = ?').get(b.id).n, 0);
});

test('the web page shows counts and sizes only: no names, no way to download', async () => {
  const a = await files('Ava');
  const b = await files('Bert');
  const body = randomBytes(3000);
  const id = (await send(a, b, body, { name: 'TkFNRS1PRi1GSUxF' })).json.id;
  await putBody(a, id, body);
  const users = (await web('GET', '/api/v1/web/users')).json.users;
  assert.deepEqual(users.find((u) => u.id === b.person).parcels, { waiting: 1, waitingBytes: 3000, sent: 0, sentBytes: 0 });
  assert.equal(users.find((u) => u.id === a.person).parcels.sent, 1);
  assert.ok(!JSON.stringify(users).includes('TkFNRS1PRi1GSUxF'));
  const o = (await web('GET', '/api/v1/web/overview')).json;
  assert.ok(o.storage.parcels >= 3000);
  // an admin's web session can't take the body (a phone route, for the recipient's devices)
  assert.ok([400, 401].includes((await web('GET', `/api/v1/parcels/${id}/body`)).status));
});

test('0.20.1: a phone picks up a parcel without the encrypted link (the body is sealed already), still signed', async () => {
  const a = await files('Ula');
  const b = await files('Uma');
  const bytes = randomBytes(5000);
  const id = (await send(a, b, bytes)).json.id;
  assert.equal((await putBody(a, id, bytes)).status, 200);
  const got = await b.call('GET', `/api/v1/parcels/${id}/body`, null, { box: false });
  assert.equal(got.status, 200);
  assert.equal(sha(got.buf ?? Buffer.from(got.raw ?? got.text ?? '')), sha(bytes));
  const other = await joinAs(T, 'Ulf', { app: 'files' });
  assert.equal((await other.call('GET', `/api/v1/parcels/${id}/body`, null, { box: false })).status, 404);
  // anything else still needs the encrypted link
  assert.equal((await b.call('GET', '/api/v1/parcels', null, { box: false })).status, 400);
});
