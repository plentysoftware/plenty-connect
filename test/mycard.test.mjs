// 0.36.3 (X7, K16): each person's own card for the household, and card links. A card is a record of kind mycard in
// its own collection, mycard, under `mycard-<person id>`, so a phone that never asks for it (Talk 0.25.5 and older) never has one: everyone at home reads it through the sync, only its owner changes it, a guest
// never sees one; only the name and photo are on by themselves, and a field that's off is never kept. A card link is
// a copy of one card taken when it's made, read only, 7 days at most, ended early with DELETE. Made-up people only.
// The Rust server only (the Node server stays 0.22.0, so these are skipped under `npm test`).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, phoneOf, sync, recordAs } from './blackbox/lib.mjs';

const DAY = 86_400_000;
let T;
let on = false;
let alice;
before(async () => {
  T = await startServer();
  alice = await joinAs(T, 'x', { person: T.adminId, app: 'talk' });
  const f = (await alice.call('GET', '/api/v1/hello')).json.features ?? [];
  on = f.includes('my-card') && f.includes('card-links');
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!on) return t.skip('this server has no family cards or card links yet (older than 0.36.3)');
  return fn(t);
});
const ok = (r) => {
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return r.json;
};
const publicGet = (token) => T.req('GET', '/api/v1/public', { headers: { 'X-Plenty-Link': token } });
const png = (words) => Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), Buffer.from(words.repeat(40))]);
const send = async (p, bytes, type = 'image/png') => {
  const up = await p.call('PUT', '/api/v1/files', null, { raw: bytes, headers: { 'X-Plenty-Type': type } });
  assert.equal(up.status, 200, JSON.stringify(up.json));
  return up.json.hash;
};
const card = (extra = {}) => ({ kind: 'mycard', name: { given: 'Sam', family: 'Sample' }, ...extra });

only('a card: everyone at home reads it, only its owner changes it, and only what is turned on is kept', async () => {
  const sam = await joinAs(T, 'Sam Sample', { app: 'talk' });
  const kim = await joinAs(T, 'Kim Adult', { app: 'talk' });
  const id = `mycard-${sam.person}`;
  // a field that's off is refused, and nothing is kept
  let r = await sync(sam, { c: 'mycard', id, base: 0, data: card({ phones: [{ number: '0491 570 006' }] }) });
  assert.equal(r.error, 'not-shown', JSON.stringify(r));
  assert.equal(await recordAs(kim, 'mycard', id), null);
  // name and photo by themselves; asked private, it's still the household's to read
  const photo = await send(sam, png('Sam at the beach '));
  r = await sync(sam, { c: 'mycard', id, base: 0, share: 'private', data: card({ photo, phones: [] }) });
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal(r.share, 'household:view');
  let seen = await recordAs(kim, 'mycard', id);
  assert.equal(seen.owner, sam.person);
  assert.deepEqual(seen.data.name, { given: 'Sam', family: 'Sample' });
  // the phone turned on, and the change heard by everyone at home
  r = await sync(sam, { c: 'mycard', id, base: r.rev, data: card({ show: { phones: true }, phones: [{ number: '0491 570 006' }] }) });
  assert.equal(r.ok, true, JSON.stringify(r));
  seen = await recordAs(kim, 'mycard', id);
  assert.equal(seen.data.phones[0].number, '0491 570 006');
  // the photo turned off can't be kept with it
  const bad = await sync(sam, { c: 'mycard', id, base: r.rev, data: card({ show: { photo: false }, photo }) });
  assert.equal(bad.error, 'not-shown');
  // fields a card can't have, a card without a name, and someone else's card are refused
  assert.equal((await sync(sam, { c: 'mycard', id, base: r.rev, data: card({ notes: 'x' }) })).error, 'mycard-field');
  assert.equal((await sync(sam, { c: 'mycard', id, base: r.rev, data: { kind: 'mycard', name: '' } })).error, 'name');
  const theirs = await sync(kim, { c: 'mycard', id: `mycard-${kim.person}x`, base: 0, data: card() });
  assert.ok(theirs.error, JSON.stringify(theirs));
  // a card never goes in contacts, where older Talk would take it for an ordinary contact
  const notMine = await sync(kim, { c: 'contacts', id: `mycard-${kim.person}`, base: 0, data: card() });
  assert.equal(notMine.error, 'mycard');
  // Kim can't change or delete Sam's card
  const change = await sync(kim, { c: 'mycard', id, base: r.rev, data: card({ name: 'Not Sam' }) });
  assert.ok(!change.ok, JSON.stringify(change));
  const del = await sync(kim, { c: 'mycard', id, base: r.rev, deleted: true });
  assert.ok(!del.ok, JSON.stringify(del));
  // Sam deletes it, and Kim's phone hears it went
  const gone = await sync(sam, { c: 'mycard', id, base: r.rev, deleted: true });
  assert.equal(gone.ok, true, JSON.stringify(gone));
  assert.equal((await recordAs(kim, 'mycard', id)).deleted, true);
});

only('a guest never sees a card, not even given it by id, and never puts one out', async () => {
  const lee = await joinAs(T, 'Lee Sample', { app: 'talk' });
  const id = `mycard-${lee.person}`;
  assert.equal((await sync(lee, { c: 'mycard', id, base: 0, data: card({ name: 'Lee Sample' }) })).ok, true);
  const ends = (await T.now()) + 3 * DAY;
  // an admin can't give a guest a card, not even their own
  const mine = `mycard-${alice.person}`;
  assert.equal((await sync(alice, { c: 'mycard', id: mine, base: 0, data: card({ name: 'Alice Admin' }) })).ok, true);
  const refused = await T.web('POST', '/api/v1/web/guests', { name: 'Priya Sitter', ends, sees: [{ c: 'mycard', id: mine, right: 'view' }] });
  assert.equal(refused.status, 400, JSON.stringify(refused.json));
  assert.equal(refused.json.error, 'mycard');
  const made = ok(await T.web('POST', '/api/v1/web/guests', { name: 'Priya Sitter', ends, sees: [] }));
  const priya = phoneOf(T, () => T.now());
  const j = await T.boxed('POST', '/api/v1/join', { code: made.code, name: 'ignored', device: { pub: priya.pub, name: 'Priya\'s phone', app: 'talk', version: '0.20.0' } });
  assert.equal(j.status, 200, JSON.stringify(j.json));
  priya.id = j.json.deviceId;
  priya.person = j.json.person.id;
  for (const x of [id, mine]) {
    const seen = await recordAs(priya, 'mycard', x);
    assert.ok(!seen || !seen.data, 'a guest never has a card');
  }
  const hers = await sync(priya, { c: 'mycard', id: `mycard-${priya.person}`, base: 0, data: card({ name: 'Priya' }) });
  assert.equal(hers.error, 'guest');
});

only('a card link: a copy from when it was made, read only, 7 days at most, ended early', async () => {
  const pip = await joinAs(T, 'Pip Sample', { app: 'talk' });
  const id = `${pip.id.slice(0, 12)}.c1`;
  let r = await sync(pip, { c: 'contacts', id, base: 0, data: { name: { given: 'Rowan', family: 'Example' }, phones: [{ number: '0491 570 157', type: 'cell' }], emails: [{ address: 'rowan@example.com' }], notes: 'met at the markets', groups: ['Friends'] } });
  assert.equal(r.ok, true, JSON.stringify(r));
  // read only, and 1 to 7 days
  assert.equal((await pip.call('PUT', `/api/v1/public-links/contacts/${id}`, { on: true, mode: 'write' })).status, 409);
  assert.equal((await pip.call('PUT', `/api/v1/public-links/contacts/${id}`, { on: true, expiresDays: 30 })).status, 400);
  const made = ok(await pip.call('PUT', `/api/v1/public-links/contacts/${id}`, { on: true }));
  assert.equal(made.link.mode, 'read');
  const now = await T.now();
  assert.ok(Math.abs(made.link.expires - (now + 7 * DAY)) < 60_000, 'it lasts 7 days');
  const token = made.link.url.split('#')[1];
  let page = await publicGet(token);
  assert.equal(page.status, 200, JSON.stringify(page.json));
  assert.equal(page.json.kind, 'card');
  assert.equal(page.json.write, false);
  assert.equal(page.json.name, 'Rowan Example');
  assert.deepEqual(page.json.lines, [{ label: 'Phone', value: '0491 570 157' }, { label: 'Email', value: 'rowan@example.com' }]);
  assert.match(page.json.vcf, /^BEGIN:VCARD\r\n/);
  assert.match(page.json.vcf, /TEL;TYPE=CELL:0491 570 157/);
  assert.ok(!page.json.vcf.includes('markets') && !page.json.vcf.includes('Friends'), 'never its notes or groups');
  assert.ok(!page.json.vcf.includes(id), 'never the record\'s own id');
  // a change after the link was made doesn't show through it
  r = await sync(pip, { c: 'contacts', id, base: r.rev, data: { name: { given: 'Rowan', family: 'Changed' }, phones: [{ number: '0491 570 110' }] } });
  assert.equal(r.ok, true);
  page = await publicGet(token);
  assert.equal(page.json.name, 'Rowan Example');
  // nothing can be changed through it
  const write = await T.req('POST', '/api/v1/public', { body: { op: 'add', title: 'x' }, headers: { 'X-Plenty-Link': token, Origin: T.base } });
  assert.notEqual(write.status, 200);
  // it can't be stretched past 7 days from when it was made
  await T.advance(2 * DAY);
  const longer = ok(await pip.call('PUT', `/api/v1/public-links/contacts/${id}`, { expiresDays: 7 }));
  assert.ok(longer.link.expires <= made.link.made + 7 * DAY);
  // a new link takes a new copy and stops the old one
  const again = ok(await pip.call('PUT', `/api/v1/public-links/contacts/${id}`, { on: true, renew: true, expiresDays: 1 }));
  const token2 = again.link.url.split('#')[1];
  assert.equal((await publicGet(token)).status, 404);
  page = ok(await publicGet(token2));
  assert.equal(page.name, 'Rowan Changed');
  // ended early: it stops at once, and its copy goes with it
  ok(await pip.call('DELETE', `/api/v1/public-links/contacts/${id}`));
  assert.equal((await publicGet(token2)).status, 404);
  assert.equal((await T.query(`SELECT COUNT(*) AS n FROM meta WHERE k = 'card-link:contacts:${id}'`))[0].n, 0);
  // run out: after its day it's gone
  const third = ok(await pip.call('PUT', `/api/v1/public-links/contacts/${id}`, { on: true, expiresDays: 1 }));
  await T.advance(DAY + 60_000);
  assert.equal((await publicGet(third.link.url.split('#')[1])).status, 404);
  // only its owner gives a contact a link, and never a group
  const kim = await joinAs(T, 'Kim Other', { app: 'talk' });
  assert.equal((await kim.call('PUT', `/api/v1/public-links/contacts/${id}`, { on: true })).status, 403);
  const g = `${pip.id.slice(0, 12)}.g1`;
  assert.equal((await sync(pip, { c: 'contacts', id: g, base: 0, data: { kind: 'group', name: 'Friends' } })).ok, true);
  assert.equal((await pip.call('PUT', `/api/v1/public-links/contacts/${g}`, { on: true })).status, 404);
  // the log has the date and who made it, never the card
  const log = await T.query("SELECT detail FROM log WHERE kind = 'card-link-made'");
  assert.ok(log.length >= 1);
  assert.ok(log.every((l) => !String(l.detail).includes('Rowan') && !String(l.detail).includes(id)));
});

only('a phone that never asks for mycard (Talk 0.25.5 and older) has no card in any read path', async () => {
  const ana = await joinAs(T, 'Ana Sample', { app: 'talk' });
  const old = await joinAs(T, 'Old Talk', { app: 'talk' });
  const totals = async () => ok(await old.call('GET', '/api/v1/sync?c=contacts&since=0&limit=2000&totals=1'));
  const before = await totals();
  const id = `mycard-${ana.person}`;
  const made = await sync(ana, { c: 'mycard', id, base: 0, data: card({ name: { given: 'Ana', family: 'Cardholder' }, show: { phones: true }, phones: [{ number: '0491 570 159' }] }) });
  assert.equal(made.ok, true, JSON.stringify(made));
  // a phone that asks for it has it
  assert.equal((await recordAs(ana, 'mycard', id)).data.name.family, 'Cardholder');
  assert.equal((await recordAs(old, 'mycard', id)).owner, ana.person);
  // contacts' changes and totals: nothing new
  const after = await totals();
  assert.ok(!after.changes.some((x) => x.id === id || x.data?.kind === 'mycard'), 'no card in contacts');
  assert.deepEqual(after.totals, before.totals);
  assert.equal(after.total, before.total);
  // history: none under contacts
  const h = await old.call('GET', `/api/v1/history/contacts/${id}`);
  assert.ok(h.status !== 200 || !(h.json.versions ?? []).length, JSON.stringify(h.json));
  // downloads: not in their contacts file
  const file = await old.call('GET', '/api/v1/mine/download/contacts');
  assert.ok(!(file.buf?.toString('utf8') ?? JSON.stringify(file.json ?? '')).includes('Cardholder'));
  // CardDAV: not in their address book
  ok(await T.web('PUT', '/api/v1/web/dav', { on: true }));
  const pw = ok(await old.call('POST', '/api/v1/mine/dav/passwords', { label: 'Old app' })).password;
  const auth = `Basic ${Buffer.from(`${old.person}:${pw}`).toString('base64')}`;
  const q = await T.req('REPORT', `/dav/contacts/${old.person}/all/`, { raw: '<card:addressbook-query xmlns:d="DAV:" xmlns:card="urn:ietf:params:xml:ns:carddav"><d:prop><d:getetag/><card:address-data/></d:prop></card:addressbook-query>', headers: { Authorization: auth, 'Content-Type': 'application/xml; charset=utf-8', Depth: '1' } });
  assert.ok(q.status >= 200 && q.status < 300, String(q.status));
  const body = q.buf.toString('utf8');
  assert.ok(!body.includes('Cardholder') && !body.includes(id), 'no card over CardDAV');
});

only('a person\'s own card can have a card link too', async () => {
  const bo = await joinAs(T, 'Bo Sample', { app: 'talk' });
  const id = `mycard-${bo.person}`;
  assert.equal((await sync(bo, { c: 'mycard', id, base: 0, data: card({ name: 'Bo Sample', show: { emails: true }, emails: [{ address: 'bo@example.com' }] }) })).ok, true);
  const made = ok(await bo.call('PUT', `/api/v1/public-links/mycard/${id}`, { on: true }));
  const page = ok(await publicGet(made.link.url.split('#')[1]));
  assert.equal(page.kind, 'card');
  assert.equal(page.name, 'Bo Sample');
  assert.deepEqual(page.lines, [{ label: 'Email', value: 'bo@example.com' }]);
  // nobody else gives someone's card a link
  const other = await joinAs(T, 'Other Sample', { app: 'talk' });
  assert.equal((await other.call('PUT', `/api/v1/public-links/mycard/${id}`, { on: true })).status, 403);
});

only('a card\'s photo: a small picture the owner sent, read by everyone at home, never a guest, gone with the card', async () => {
  const mia = await joinAs(T, 'Mia Sample', { app: 'talk' });
  const zed = await joinAs(T, 'Zed Sample', { app: 'talk' });
  const id = `mycard-${mia.person}`;
  // a hash nobody sent, someone else's file, a file that isn't a picture, and a picture over 1 MB are refused
  assert.equal((await sync(mia, { c: 'mycard', id, base: 0, data: card({ name: 'Mia', photo: 'b'.repeat(64) }) })).error, 'photo-missing');
  const zeds = await send(zed, png('Zed only '));
  assert.equal((await sync(mia, { c: 'mycard', id, base: 0, data: card({ name: 'Mia', photo: zeds }) })).error, 'photo-missing');
  const doc = await send(mia, Buffer.from('not a picture '.repeat(20)), 'application/pdf');
  assert.equal((await sync(mia, { c: 'mycard', id, base: 0, data: card({ name: 'Mia', photo: doc }) })).error, 'photo-type');
  const huge = await send(mia, Buffer.concat([png('x'), Buffer.alloc(1024 * 1024 + 10, 7)]));
  assert.equal((await sync(mia, { c: 'mycard', id, base: 0, data: card({ name: 'Mia', photo: huge }) })).error, 'photo-too-big');
  // one that fits: everyone at home reads it through the files path
  const first = await send(mia, png('Mia in the garden '));
  let r = await sync(mia, { c: 'mycard', id, base: 0, data: card({ name: 'Mia', photo: first }) });
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal((await zed.call('GET', `/api/v1/files/${first}`)).status, 200);
  // never a guest
  const ends = (await T.now()) + 3 * DAY;
  const made = ok(await T.web('POST', '/api/v1/web/guests', { name: 'Gus Guest', ends, sees: [] }));
  const gus = phoneOf(T, () => T.now());
  const j = await T.boxed('POST', '/api/v1/join', { code: made.code, name: 'ignored', device: { pub: gus.pub, name: 'Gus\'s phone', app: 'talk', version: '0.20.0' } });
  assert.equal(j.status, 200, JSON.stringify(j.json));
  gus.id = j.json.deviceId;
  gus.person = j.json.person.id;
  assert.equal((await gus.call('GET', `/api/v1/files/${first}`)).status, 404);
  // a new photo: the old one goes at once
  const second = await send(mia, png('Mia on the bike '));
  r = await sync(mia, { c: 'mycard', id, base: r.rev, data: card({ name: 'Mia', photo: second }) });
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal((await mia.call('GET', `/api/v1/files/${first}`)).status, 404, 'the old photo went');
  assert.equal((await zed.call('GET', `/api/v1/files/${second}`)).status, 200);
  // a card link has the photo only when asked for
  let link = ok(await mia.call('PUT', `/api/v1/public-links/mycard/${id}`, { on: true }));
  let page = ok(await publicGet(link.link.url.split('#')[1]));
  assert.equal(page.photo, null);
  assert.ok(!page.vcf.includes('PHOTO'));
  link = ok(await mia.call('PUT', `/api/v1/public-links/mycard/${id}`, { on: true, renew: true, photo: true }));
  page = ok(await publicGet(link.link.url.split('#')[1]));
  assert.match(page.photo, /^data:image\/png;base64,/);
  assert.match(page.vcf, /\r\nPHOTO;ENCODING=b;TYPE=PNG:/);
  assert.ok(page.vcf.split('\r\n').every((l) => Buffer.byteLength(l) <= 75), 'folded');
  ok(await mia.call('DELETE', `/api/v1/public-links/mycard/${id}`));
  // deleted: the card's photo goes with it
  assert.equal((await sync(mia, { c: 'mycard', id, base: r.rev, deleted: true })).ok, true);
  assert.equal((await mia.call('GET', `/api/v1/files/${second}`)).status, 404, 'the photo went with the card');
});

only('a card link for a contact the phone hasn\'t sent yet says not-synced', async () => {
  const ivy = await joinAs(T, 'Ivy Sample', { app: 'talk' });
  const r = await ivy.call('PUT', `/api/v1/public-links/contacts/${ivy.id.slice(0, 12)}.later`, { on: true });
  assert.equal(r.status, 404);
  assert.equal(r.json.error, 'not-synced');
  const m = await ivy.call('PUT', `/api/v1/public-links/mycard/mycard-${ivy.person}`, { on: true });
  assert.equal(m.status, 404);
  assert.equal(m.json.error, 'not-synced');
});

