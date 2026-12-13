// 0.20.0: sending files through Plenty Connect (Plenty Files 0.4.0). The phones seal the file and its name; the
// server keeps sealed bytes it can't read, for the recipient's devices only, for 7 days.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { generateKeyPairSync, createHash, randomBytes } from 'node:crypto';
// Black-box: the server is reached only over HTTP (test/blackbox); what's kept is checked in the data folder.
import { startServer, joinAs, webOf, phoneOf } from './blackbox/lib.mjs';

/** Nothing in the database or its write-ahead log holds [text] in plain. */
const sealedOnDisk = async (T, text) => {
  for (const name of ['plenty.db', 'plenty.db-wal']) {
    const bytes = await T.dataFile(name);
    if (bytes && bytes.includes(Buffer.from(text))) return false;
  }
  return true;
};
const kept = async (T, id) => (await T.dataList('parcels')).includes(id);
const count = async (T, sql, ...params) => (await T.query(sql, ...params))[0].n;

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
  assert.ok((await T.dataFile(`parcels/${id}`)).equals(body));
  // the sealed name and wrapped keys are sealed again at rest, so the database never has them in the clear
  assert.ok(await sealedOnDisk(T, 'U0VBTEVELU5BTUUtWFla'));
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
  assert.equal(await kept(T, id), false);
  // the log never has the name
  assert.ok(!JSON.stringify(await T.query('SELECT * FROM log ORDER BY ts DESC LIMIT 50')).includes('U0VBTEVE'));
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
  assert.equal(await count(T, 'SELECT COUNT(*) AS n FROM inbox_keys WHERE device = ?', b.id), 0);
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
  assert.equal((await T.dataList('parcels')).filter((f) => f.startsWith(id)).length, 0);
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

test('deleting a person deletes the parcels they sent and the ones waiting for them, and their inbox keys', async () => {
  const a = await files('Ann');
  const b = await files('Bill');
  const body = Buffer.from('bye');
  const toB = (await send(a, b, body)).json.id;
  await putBody(a, toB, body);
  const fromB = (await send(b, a, body, { keys: { [a.id]: 'k' } })).json.id;
  await web('DELETE', `/api/v1/web/people/${b.person}`);
  await web('DELETE', `/api/v1/web/people/${b.person}?now=1`);
  assert.equal(await count(T, 'SELECT COUNT(*) AS n FROM parcels WHERE id IN (?, ?)', toB, fromB), 0);
  assert.equal(await kept(T, toB), false);
  assert.equal(await count(T, 'SELECT COUNT(*) AS n FROM inbox_keys WHERE device = ?', b.id), 0);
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

// ---------------------------------------------------------------- 0.20.3: Plenty Gallery, limits phones can read, one body for several people
async function gallery(name) {
  const p = await joinAs(T, name, { app: 'gallery' });
  assert.equal((await p.call('PUT', '/api/v1/inbox-key', { key: inboxKey(), app: 'gallery' })).status, 200);
  return p;
}

test('0.20.3: an inbox key with app "gallery" is stored and listed; each app lists only its own devices (any app name is taken: lower-case letters, digits and dots, 40 characters)', async () => {
  const g = await gallery('Gina');
  const f = await files('Fenn');
  const list = (await g.call('GET', '/api/v1/people')).json.people;
  const gina = list.find((p) => p.id === g.person);
  assert.deepEqual(gina.devices.map((d) => [d.id, d.app]), [[g.id, 'gallery']]);
  assert.deepEqual(list.find((p) => p.id === f.person).devices.map((d) => d.app), ['files']);
  // any name is taken, tidied to a-z, 0-9 and dots, 40 characters
  const k = await joinAs(T, 'Kit', { app: 'plenty-thing' });
  await k.call('PUT', '/api/v1/inbox-key', { key: inboxKey(), app: `Weird-App_${'x'.repeat(60)}` });
  const kit = (await g.call('GET', '/api/v1/people')).json.people.find((p) => p.id === k.person).devices[0];
  assert.match(kit.app, /^[a-z0-9.]{1,40}$/);
  assert.equal(kit.app, `eirdpp${'x'.repeat(30)}`, 'cut to 40 characters first, then only a-z, 0-9 and dots kept');
});

test('0.20.3: Gallery and Files can\'t see each other\'s parcels (a parcel only has keys for its own app\'s devices)', async () => {
  const sender = await gallery('Gus');
  const gal = await gallery('Gwen');
  const fil = await files('Finn');
  const body = randomBytes(2000);
  // a Gallery send can only wrap keys for the recipient's devices that have an inbox key; Finn's is a Files one, so the
  // sender picks Gwen's. Finn's Files phone has no key in it, so it lists nothing.
  const id = (await send(sender, gal, body)).json.id;
  await putBody(sender, id, body);
  assert.equal((await gal.call('GET', '/api/v1/parcels')).json.parcels.length, 1);
  assert.equal((await fil.call('GET', '/api/v1/parcels')).json.parcels.length, 0);
});

test('0.20.3: phones can read the limits (hello.limits and GET /api/v1/parcels/limits), and they follow what an admin sets', async () => {
  const p = await files('Lim');
  const h = (await p.call('GET', '/api/v1/hello?app=files&version=0.20.1')).json;
  assert.deepEqual(h.limits.parcels, { maxBytes: 2 * 1024 ** 3, perPersonBytes: 10 * 1024 ** 3 });
  assert.deepEqual((await p.call('GET', '/api/v1/parcels/limits')).json, { maxBytes: 2 * 1024 ** 3, perPersonBytes: 10 * 1024 ** 3 });
  assert.ok(h.features.includes('parcel-limits'));
  await web('PUT', '/api/v1/web/parcels', { maxBytes: 1024 ** 3, perPersonBytes: 4 * 1024 ** 3 });
  assert.deepEqual((await p.call('GET', '/api/v1/parcels/limits')).json, { maxBytes: 1024 ** 3, perPersonBytes: 4 * 1024 ** 3 });
  assert.equal((await p.call('GET', '/api/v1/hello?app=files&version=0.20.1')).json.limits.parcels.maxBytes, 1024 ** 3);
  await web('PUT', '/api/v1/web/parcels', { maxBytes: 2 * 1024 ** 3, perPersonBytes: 10 * 1024 ** 3 });
});

test('0.20.3: one body for several people: sent once, kept once, gone when the last parcel goes', async () => {
  const s = await gallery('Sam');
  const x = await gallery('Xena');
  const y = await gallery('Yara');
  const z = await gallery('Zed');
  const body = randomBytes(40_000);
  const first = await send(s, x, body);
  const id1 = first.json.id;
  assert.equal(first.json.uploaded, undefined);
  // the others can share it before the body is in: they wait until it arrives, together
  const second = await s.call('POST', '/api/v1/parcels', { to: y.person, keys: { [y.id]: 'd3JhcHBlZA' }, name: 'c2VhbGVkLW5hbWU', size: body.length, sha256: sha(body), sameBodyAs: id1 });
  assert.equal(second.status, 200, JSON.stringify(second.json));
  const id2 = second.json.id;
  assert.equal((await y.call('GET', '/api/v1/parcels')).json.parcels.length, 0);
  assert.equal((await putBody(s, id1, body)).status, 200);
  assert.equal((await y.call('GET', '/api/v1/parcels')).json.parcels.length, 1, 'ready as soon as the one body is in');
  // one that comes after the body is there needs no upload at all
  const third = await s.call('POST', '/api/v1/parcels', { to: z.person, keys: { [z.id]: 'd3JhcHBlZA' }, name: 'c2VhbGVkLW5hbWU', size: body.length, sha256: sha(body), sameBodyAs: id2 });
  assert.equal(third.status, 200);
  assert.equal(third.json.uploaded, true);
  const id3 = third.json.id;
  assert.equal((await putBody(s, id3, body)).status, 409);
  // only one file on disk, and the sender is charged for it once
  assert.equal((await T.dataList('parcels')).filter((f) => [id1, id2, id3].includes(f)).length, 1);
  assert.equal((await web('GET', '/api/v1/web/users')).json.users.find((u) => u.id === s.person).parcels.sentBytes, body.length, 'charged once');
  // each person gets the same bytes, and picks it up on their own
  for (const [who, id] of [[x, id1], [y, id2], [z, id3]]) {
    const got = await who.call('GET', `/api/v1/parcels/${id}/body`, null, { box: false });
    assert.equal(got.status, 200);
    assert.equal(sha(got.buf ?? Buffer.from(got.raw ?? got.text ?? '')), sha(body));
  }
  // the first person picks theirs up (it was the one the body came in with): the others still have theirs
  assert.equal((await x.call('DELETE', `/api/v1/parcels/${id1}`)).status, 200);
  assert.equal((await T.dataList('parcels')).filter((f) => f === id1).length, 1, 'kept for the others');
  assert.equal((await y.call('GET', `/api/v1/parcels/${id2}/body`, null, { box: false })).status, 200);
  // turn one down, then the sender cancels the last: now the bytes go
  assert.equal((await y.call('DELETE', `/api/v1/parcels/${id2}`)).status, 200);
  assert.equal((await T.dataList('parcels')).filter((f) => f === id1).length, 1);
  assert.equal((await s.call('DELETE', `/api/v1/parcels/${id3}`)).status, 200);
  assert.equal((await T.dataList('parcels')).filter((f) => f === id1).length, 0);
  assert.equal((await web('GET', '/api/v1/web/users')).json.users.find((u) => u.id === s.person).parcels.sentBytes, 0);
});

test('0.20.3: a shared body is only for the same sender\'s same bytes; one that\'s gone says so (body-gone) so the app sends it whole', async () => {
  const s = await gallery('Sid');
  const other = await gallery('Olly');
  const r = await gallery('Rex');
  const body = randomBytes(3000);
  const id = (await send(s, r, body)).json.id;
  const share = (from, over = {}) => from.call('POST', '/api/v1/parcels', { to: r.person, keys: { [r.id]: 'k' }, name: 'n', size: body.length, sha256: sha(body), sameBodyAs: id, ...over });
  // someone else's, other bytes, other size, not a parcel id, or gone: all body-gone, nothing made
  assert.equal((await share(other)).status, 409);
  assert.equal((await share(s, { sha256: sha(randomBytes(3000)) })).status, 409);
  assert.equal((await share(s, { size: 3001 })).status, 409);
  assert.equal((await share(s, { sameBodyAs: 'pcl_' + 'A'.repeat(16) })).status, 409);
  assert.equal((await share(s, { sameBodyAs: 'nonsense' })).status, 409);
  assert.equal((await share(s)).json.id.startsWith('pcl_'), true);
  await s.call('DELETE', `/api/v1/parcels/${id}`);
  const gone = await share(s);
  assert.equal(gone.status, 409);
  assert.equal(gone.json.error, 'body-gone');
  assert.match(gone.json.message, /with its own body/);
});

test('0.20.3: sharing a body doesn\'t add to what the sender has waiting or to the disk the server checks, but each person\'s own waiting still counts', async () => {
  const a = await gallery('Anneka');
  const b = await gallery('Bodhi');
  const c = await gallery('Cyrus');
  const mb = 1024 * 1024;
  const before = (await web('GET', '/api/v1/web/overview')).json.storage.parcels;
  await web('PUT', '/api/v1/web/parcels', { maxBytes: 2 * mb, perPersonBytes: 3 * mb });
  try {
    const sh = 'A'.repeat(43);
    const one = await a.call('POST', '/api/v1/parcels', { to: b.person, keys: { [b.id]: 'k' }, name: 'n', size: 2 * mb, sha256: sh });
    assert.equal(one.status, 200);
    // a second parcel with its own body would be over what Ann may have waiting (3 MB); sharing it is not
    const alone = await a.call('POST', '/api/v1/parcels', { to: c.person, keys: { [c.id]: 'k' }, name: 'n', size: 2 * mb, sha256: sh });
    assert.equal(alone.status, 413);
    const shared = await a.call('POST', '/api/v1/parcels', { to: c.person, keys: { [c.id]: 'k' }, name: 'n', size: 2 * mb, sha256: sh, sameBodyAs: one.json.id });
    assert.equal(shared.status, 200, JSON.stringify(shared.json));
    // but what waits for one person is still counted for that person
    const again = await a.call('POST', '/api/v1/parcels', { to: c.person, keys: { [c.id]: 'k' }, name: 'n', size: 2 * mb, sha256: sh, sameBodyAs: one.json.id });
    assert.equal(again.status, 413);
    assert.match(again.json.message, /Cyrus has too many files waiting/);
    assert.equal((await web('GET', '/api/v1/web/overview')).json.storage.parcels - before, 2 * mb, 'two parcels, one body: counted once on the server');
  } finally {
    await web('PUT', '/api/v1/web/parcels', { maxBytes: 2 * 1024 ** 3, perPersonBytes: 10 * 1024 ** 3 });
  }
});

// These start a fresh server of their own. Against one separately started server (PLENTY_TEST_URL) that resets it,
// so they come last in this file.
test('what someone sent and is still waiting counts toward their space on the server', async () => {
  const U = await startServer({ env: { PLENTY_STORAGE_PER_PERSON_GB: String(1 / 1024) } }); // 1 MB each
  try {
    const p1 = await joinAs(U, 'Sender', { app: 'files' });
    const p2 = await joinAs(U, 'Getter', { app: 'files' });
    await p2.call('PUT', '/api/v1/inbox-key', { key: inboxKey(), app: 'files' });
    const ok = await p1.call('POST', '/api/v1/parcels', { to: p2.person, keys: { [p2.id]: 'k' }, name: 'n', size: 600_000, sha256: 'A'.repeat(43) });
    assert.equal(ok.status, 200);
    assert.ok((await U.web('GET', '/api/v1/web/users')).json.users.find((u) => u.id === p1.person).parcels.sentBytes >= 600_000, 'counted as theirs');
    const full = await p1.call('POST', '/api/v1/parcels', { to: p2.person, keys: { [p2.id]: 'k' }, name: 'n', size: 600_000, sha256: 'A'.repeat(43) });
    assert.equal(full.status, 507);
    assert.match(full.json.message, /files waiting to be picked up/);
  } finally {
    await U.close();
  }
});

test('parcels go 7 days after they\'re sent, and an upload that never finished goes after a day', async () => {
  const U = await startServer({ now: Date.now() });
  try {
    const a = await joinAs(U, 'Old', { app: 'files' });
    const b = await joinAs(U, 'Older', { app: 'files' });
    await b.call('PUT', '/api/v1/inbox-key', { key: inboxKey(), app: 'files' });
    const body = Buffer.from('soon gone');
    const done = (await a.call('POST', '/api/v1/parcels', { to: b.person, keys: { [b.id]: 'k' }, name: 'n', size: body.length, sha256: sha(body) })).json.id;
    await putBody(a, done, body);
    const unfinished = (await a.call('POST', '/api/v1/parcels', { to: b.person, keys: { [b.id]: 'k' }, name: 'n', size: 5, sha256: 'A'.repeat(43) })).json.id;
    await U.advance(25 * 3600_000);
    await U.work();
    assert.equal(await count(U, 'SELECT COUNT(*) AS n FROM parcels WHERE id = ?', unfinished), 0, 'unfinished: gone after a day');
    assert.equal((await b.call('GET', '/api/v1/parcels')).json.parcels.length, 1);
    await U.advance(6 * 86_400_000);
    assert.equal((await b.call('GET', '/api/v1/parcels')).json.parcels.length, 0, 'out of time: not listed');
    await U.work();
    assert.equal(await kept(U, done), false);
  } finally {
    await U.close();
  }
});
