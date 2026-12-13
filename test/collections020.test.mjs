// 0.20.0: Weather and Mail's collections, Clock's label, call notes, keys older apps leave out, deleting containers,
// record sizes and full spaces, and hello's features. Phones sign and encrypt as the 0.20.0 apps do.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
// Black-box: the server is reached only over HTTP (test/blackbox). (unzipStored only reads a download's zip here.)
import { startServer, joinAs, sync, webOf, recordAs } from './blackbox/lib.mjs';
import { unzipStored } from '../src/download.mjs';

/** Whether the record is deleted, as its owner's phone [p] sees it. */
const isDeleted = async (p, c, id) => !!(await recordAs(p, c, id))?.deleted;
/** Whether the record is deleted on disk (for what no API shows: a mail backup once its owner has gone). */
const deletedOnDisk = async (c, id) => (await T.query('SELECT deleted FROM records WHERE coll = ? AND id = ?', c, id))[0]?.deleted === 1;

let T;
let web;
before(async () => {
  T = await startServer();
  web = webOf(T);
});
after(async () => {
  await T.close();
});
const pre = (p) => `${p.id.slice(0, 12)}.`;
const pull = async (p, c) => (await p.call('GET', `/api/v1/sync?c=${c}&since=0`)).json.changes;

// ---------------------------------------------------------------- hello
test('hello lists weather and mailsettings, Clock\'s new label, and the features this server has', async () => {
  const p = await joinAs(T, 'Hella', { app: 'weather' });
  const h = (await p.call('GET', '/api/v1/hello?app=weather&version=0.2.0')).json;
  assert.ok(h.collections.includes('weather'));
  assert.ok(h.collections.includes('mailsettings'));
  for (const f of ['weather', 'mailsettings', 'parcels', 'ha-control', 'music-accounts', 'nowplaying', 'links', 'history-names', 'call-notes', 'keep-left-out']) assert.ok(h.features.includes(f), f);
  const o = (await web('GET', '/api/v1/web/overview')).json;
  assert.equal(o.collections.alarms, 'Alarms, timers, world clocks and Clock settings');
  assert.equal(o.collections.weather, 'Weather places and settings');
  assert.equal(o.collections.mailsettings, 'Mail settings backups (locked)');
});

// ---------------------------------------------------------------- weather
test('Weather: two phones of one person sync <person>.places both ways (last change wins); nobody else sees or takes it', async () => {
  const a1 = await joinAs(T, 'Wendy', { app: 'weather' });
  const inv = await web('POST', '/api/v1/web/invite', { person: a1.person });
  const { phoneOf } = await import('./secure-lib.mjs');
  const a2 = phoneOf(T);
  const j = await T.boxed('POST', '/api/v1/join', { code: inv.json.code, device: { pub: a2.pub, name: 'Tablet', app: 'weather', version: '0.2.0' } });
  a2.id = j.json.deviceId;
  a2.person = j.json.person.id;
  const id = `${a1.person}.places`;
  const one = await sync(a1, { c: 'weather', id, share: 'private', data: { kind: 'places', changed: 1, places: [{ id: 'p1', name: 'Bohle Plains', lat: -19.3, lon: 146.7 }] } }, { lastWins: true });
  assert.equal(one.ok, true, JSON.stringify(one));
  const got = (await pull(a2, 'weather')).find((c) => c.id === id);
  assert.equal(got.data.places[0].name, 'Bohle Plains');
  // the other phone changes it (based on an old rev: last change wins), and the first gets it
  const two = await sync(a2, { c: 'weather', id, base: 0, share: 'private', data: { kind: 'places', changed: 2, places: [{ id: 'p2', name: 'Werribee' }] } }, { lastWins: true });
  assert.equal(two.ok, true);
  assert.equal((await pull(a1, 'weather')).filter((c) => c.id === id).pop().data.places[0].name, 'Werribee');
  // someone else: can't see it, and can't make another person's weather records (nor oddly named ones)
  const b = await joinAs(T, 'Wilbur', { app: 'weather' });
  assert.equal((await pull(b, 'weather')).some((c) => c.id === id), false);
  assert.equal((await sync(b, { c: 'weather', id: `${a1.person}.settings`, data: { kind: 'settings' } })).error, 'taken');
  assert.equal((await sync(b, { c: 'weather', id: 'anything', data: { kind: 'settings' } })).error, 'taken');
  assert.equal((await sync(b, { c: 'weather', id: `${b.person}.settings`, data: { kind: 'settings', radarKm: 128 } })).ok, true);
});

test('Weather: always private, whatever share the phone asks for; deleting it goes to Recently deleted and comes back', async () => {
  const w = await joinAs(T, 'Wanda', { app: 'weather' });
  const id = `${w.person}.settings`;
  const r = await sync(w, { c: 'weather', id, share: 'household', data: { kind: 'settings', weather: { units: 'metric' }, radarKm: 256 } });
  assert.equal(r.ok, true);
  assert.equal(r.share, 'private');
  const other = await joinAs(T, 'Wolfgang');
  assert.equal((await pull(other, 'weather')).length, 0);
  const del = await sync(w, { c: 'weather', id, base: r.rev, deleted: true });
  assert.equal(del.ok, true);
  const list = (await web('GET', '/api/v1/web/deleted')).json.items;
  const it = list.find((x) => x.id === id);
  assert.equal(it.name, 'Private', '0.21.0: private things are never named');
  assert.equal((await web('POST', '/api/v1/web/deleted/restore', { c: 'weather', id })).status, 200);
  assert.equal((await pull(w, 'weather')).filter((c) => c.id === id).pop().data.radarKm, 256);
});

test('Weather: the download is each person\'s places.json and settings.json (one person: just the two files)', async () => {
  const w = await joinAs(T, 'Wilma', { app: 'weather' });
  await sync(w, [{ c: 'weather', id: `${w.person}.places`, data: { kind: 'places', places: [{ id: 'a', name: 'Home' }] } }, { c: 'weather', id: `${w.person}.settings`, data: { kind: 'settings', radarKm: 64 } }]);
  const mine = await T.req('GET', `/api/v1/web/download/weather?person=${w.person}`, { headers: { Cookie: T.cookie, Origin: T.base } });
  assert.equal(mine.status, 200);
  const names = unzipStored(mine.buf).map((f) => f.name).sort();
  assert.deepEqual(names, ['places.json', 'settings.json']);
  const all = await T.req('GET', '/api/v1/web/download/weather', { headers: { Cookie: T.cookie, Origin: T.base } });
  assert.ok(unzipStored(all.buf).some((f) => f.name === 'Wilma/places.json'));
  assert.equal(JSON.parse(unzipStored(all.buf).find((f) => f.name === 'Wilma/settings.json').bytes).radarKm, 64);
});

// ---------------------------------------------------------------- Mail
test('Mail: a settings backup syncs, stays private (a share is refused), and only its owner gets it back', async () => {
  const m = await joinAs(T, 'Mae', { app: 'mail' });
  const id = `${pre(m)}backup`;
  const data = { v: 1, at: 1765000000000, device: 'Pixel 8', accounts: 3, salt: 'c2FsdA', iter: 600000, iv: 'aXY', box: 'c2VhbGVk' };
  const refused = await sync(m, { c: 'mailsettings', id, share: 'household', data });
  assert.equal(refused.error, 'private-only');
  assert.match(refused.message, /only ever yours/);
  const ok = await sync(m, { c: 'mailsettings', id, data });
  assert.equal(ok.ok, true);
  assert.equal(ok.share, 'private');
  // a backup is named by its phone: another name, or another phone's, is refused
  assert.equal((await sync(m, { c: 'mailsettings', id: 'backup', data })).error, 'taken');
  const other = await joinAs(T, 'Morris', { app: 'mail' });
  assert.equal((await sync(other, { c: 'mailsettings', id: `${pre(m)}x`, data })).error, 'taken');
  assert.equal((await pull(other, 'mailsettings')).length, 0);
  const back = (await pull(m, 'mailsettings')).find((c) => c.id === id);
  assert.equal(back.data.box, 'c2VhbGVk');
  // the web page shows the phone, the time and how many accounts: never the box, salt or iv
  const users = (await web('GET', '/api/v1/web/users')).json.users;
  const me = users.find((u) => u.id === m.person);
  assert.equal(me.mailBackups.length, 1);
  assert.equal(me.mailBackups[0].accounts, 3);
  assert.equal(me.mailBackups[0].at, 1765000000000);
  assert.ok(me.mailBackups[0].phone);
  const words = JSON.stringify(users);
  for (const secret of ['c2VhbGVk', 'c2FsdA', 'aXY']) assert.ok(!words.includes(secret), secret);
  const listed = JSON.stringify((await web('GET', '/api/v1/web/list/mailsettings')).json);
  assert.ok(!listed.includes('c2VhbGVk'));
});

test('Mail: an admin deletes one backup (to Recently deleted, where it can be put back); it\'s never in a download', async () => {
  const m = await joinAs(T, 'Mabel', { app: 'mail' });
  const id = `${pre(m)}backup`;
  await sync(m, { c: 'mailsettings', id, data: { v: 1, at: 1, device: 'Phone', accounts: ['a@x', 'b@y'], box: 'Ym94' } });
  assert.equal((await web('GET', '/api/v1/web/users')).json.users.find((u) => u.id === m.person).mailBackups[0].accounts, 2);
  // only Mail backups can be deleted one at a time like this
  assert.equal((await web('DELETE', `/api/v1/web/records/notes/${id}`)).status, 404);
  assert.equal((await web('DELETE', `/api/v1/web/records/mailsettings/${id}`)).status, 200);
  assert.equal((await pull(m, 'mailsettings')).filter((c) => c.id === id).pop().deleted, true);
  const it = (await web('GET', '/api/v1/web/deleted')).json.items.find((x) => x.id === id);
  assert.equal(it.name, 'Private');
  assert.ok(!JSON.stringify(it).includes('Ym94'));
  assert.equal((await web('POST', '/api/v1/web/deleted/restore', { c: 'mailsettings', id })).status, 200);
  assert.equal((await pull(m, 'mailsettings')).filter((c) => c.id === id).pop().deleted, false);
  // never downloaded, alone or with everything
  assert.equal((await web('GET', '/api/v1/web/download/mailsettings')).status, 404);
  const all = await T.req('GET', '/api/v1/web/download/all', { headers: { Cookie: T.cookie, Origin: T.base } });
  assert.equal(all.status, 200);
  assert.ok(!unzipStored(all.buf).some((f) => f.name.includes('mailsettings')));
  assert.ok(!all.buf.includes(Buffer.from('Ym94')));
});

test('Mail: backups go with the person when they are deleted (now, or after their 30 days)', async () => {
  const m = await joinAs(T, 'Matilda', { app: 'mail' });
  const id = `${pre(m)}backup`;
  await sync(m, { c: 'mailsettings', id, data: { v: 1, at: 1, accounts: 1, box: 'eA' } });
  await web('DELETE', `/api/v1/web/people/${m.person}?data=delete`);
  assert.equal((await web('DELETE', `/api/v1/web/people/${m.person}?now=1`)).status, 200);
  assert.ok(await deletedOnDisk('mailsettings', id), 'deleted with them');
  // and after the 30 days (the server's own clean-up)
  const n = await joinAs(T, 'Nell', { app: 'mail' });
  await sync(n, { c: 'mailsettings', id: `${pre(n)}backup`, data: { v: 1, box: 'eQ' } });
  assert.equal((await web('DELETE', `/api/v1/web/people/${n.person}?data=delete`)).status, 200);
  assert.ok(!(await deletedOnDisk('mailsettings', `${pre(n)}backup`)), 'not yet');
  await T.advance(31 * 86_400_000);
  await T.work();
  await T.signIn(); // (a sign-in lasts 30 days)
  assert.ok(await deletedOnDisk('mailsettings', `${pre(n)}backup`), 'deleted after their 30 days');
  assert.ok(!(await web('GET', '/api/v1/web/overview')).json.removed.some((x) => x.id === n.person), 'and they are gone');
});

// ---------------------------------------------------------------- call notes
test('Talk: a call\'s note round-trips, over 1000 characters is refused (not cut), and the calls spreadsheet has a Note column', async () => {
  const t = await joinAs(T, 'Tess', { app: 'talk' });
  const id = `${pre(t)}c1`;
  const call = { number: '0400 000 000', name: 'Mum', type: 'incoming', start: Date.UTC(2026, 11, 6, 9), duration: 60, sim: 1 };
  assert.equal((await sync(t, { c: 'calls', id, data: { ...call, note: 'Call back about Christmas' } })).ok, true);
  assert.equal((await pull(t, 'calls')).find((c) => c.id === id).data.note, 'Call back about Christmas');
  const long = await sync(t, { c: 'calls', id: `${pre(t)}c2`, data: { ...call, note: 'x'.repeat(1001) } });
  assert.equal(long.error, 'note-too-long');
  assert.equal((await sync(t, { c: 'calls', id: `${pre(t)}c3`, data: { ...call, note: 'x'.repeat(1000) } })).ok, true);
  assert.equal((await sync(t, { c: 'calls', id: `${pre(t)}c4`, data: { ...call, note: 5 } })).error, 'note-too-long');
  const csv = (await T.req('GET', `/api/v1/web/download/calls?person=${t.person}`, { headers: { Cookie: T.cookie, Origin: T.base } })).buf.toString();
  assert.match(csv.split('\r\n')[0], /,Note$/);
  assert.ok(csv.includes('Call back about Christmas'));
});

// ---------------------------------------------------------------- keys older apps leave out
test('keys an older app leaves out are kept (a recording\'s transcript, a call\'s note); null still clears one', async () => {
  const v = await joinAs(T, 'Vera', { app: 'recorder' });
  const id = 'rec-uuid-1';
  const first = await sync(v, { c: 'recordings', id, data: { name: 'Meeting', ext: 'm4a', seconds: 60, transcript: [[0, 1000, 'hello']], markers: [500], format: 'm4a', place: '-19.3,146.7' } });
  // Voice Recorder 0.4 renames it, without any of the new keys
  const old = await sync(v, { c: 'recordings', id, base: first.rev, data: { name: 'Team meeting', ext: 'm4a', seconds: 60 } });
  assert.equal(old.ok, true);
  let d = (await pull(v, 'recordings')).filter((c) => c.id === id).pop().data;
  assert.equal(d.name, 'Team meeting');
  assert.deepEqual(d.transcript, [[0, 1000, 'hello']]);
  assert.deepEqual(d.markers, [500]);
  assert.equal(d.place, '-19.3,146.7');
  // a newer app turning location off sends place: null, which clears it
  const cleared = await sync(v, { c: 'recordings', id, base: old.rev, data: { name: 'Team meeting', ext: 'm4a', seconds: 60, transcript: [[0, 1000, 'hello']], place: null } });
  d = (await pull(v, 'recordings')).filter((c) => c.id === id).pop().data;
  assert.equal(d.place, null);
  assert.ok(cleared.ok);
  // a call's note survives Talk 0.8 changing the call
  const t = await joinAs(T, 'Theo', { app: 'talk' });
  const cid = `${pre(t)}c1`;
  const c1 = await sync(t, { c: 'calls', id: cid, data: { number: '1', type: 'missed', start: 1, note: 'keep me' } });
  await sync(t, { c: 'calls', id: cid, base: c1.rev, data: { number: '1', type: 'missed', start: 1, name: 'Bob' } });
  assert.equal((await pull(t, 'calls')).filter((c) => c.id === cid).pop().data.note, 'keep me');
});

test('a recording\'s place is only ever its owner\'s: not for people it\'s shared with, and not in a household download', async () => {
  const o = await joinAs(T, 'Olive', { app: 'recorder' });
  const s = await joinAs(T, 'Sid', { app: 'recorder' });
  const id = 'rec-place-1';
  const r = await sync(o, { c: 'recordings', id, share: `people:${s.person}=edit`, data: { name: 'Beach', ext: 'm4a', place: '-19.2,146.8' } });
  assert.equal(r.ok, true);
  assert.equal((await pull(o, 'recordings')).find((c) => c.id === id).data.place, '-19.2,146.8');
  const theirs = (await pull(s, 'recordings')).find((c) => c.id === id);
  assert.equal('place' in theirs.data, false);
  // Sid renames it (without the place he never had): Olive's place stays
  await sync(s, { c: 'recordings', id, base: theirs.rev, data: { ...theirs.data, name: 'Beach walk' } });
  assert.equal((await pull(o, 'recordings')).filter((c) => c.id === id).pop().data.place, '-19.2,146.8');
  const all = await T.req('GET', '/api/v1/web/download/recordings', { headers: { Cookie: T.cookie, Origin: T.base } });
  const json = unzipStored(all.buf).find((f) => f.name === 'recordings.json').bytes.toString();
  assert.ok(json.includes('Beach walk'));
  assert.ok(!json.includes('-19.2,146.8'));
  // Olive's own download keeps it
  const own = await T.req('GET', `/api/v1/web/download/recordings?person=${o.person}`, { headers: { Cookie: T.cookie, Origin: T.base } });
  assert.ok(unzipStored(own.buf).find((f) => f.name === 'recordings.json').bytes.toString().includes('-19.2,146.8'));
  // the web page's list never has it either
  assert.ok(!JSON.stringify((await web('GET', '/api/v1/web/list/recordings')).json).includes('-19.2'));
});

// ---------------------------------------------------------------- sizes and space
test('unfinished uploads go after 7 days', async () => {
  const p = await joinAs(T, 'Uma', { app: 'recorder' });
  const up = await p.call('POST', '/api/v1/uploads', { size: 10 * 1024 * 1024, sha: 'A'.repeat(43), type: 'audio/wav' });
  assert.equal(up.status, 200);
  const where = async () => (await p.call('GET', `/api/v1/uploads/${up.json.id}`)).status;
  assert.equal(await where(), 200, 'the upload is waiting');
  await T.advance(8 * 86_400_000);
  await T.work();
  assert.equal(await where(), 404, 'gone after 7 days');
});

// ---------------------------------------------------------------- deleting a container takes its contents along
test('deleting a calendar takes the events still in it to Recently deleted, and putting it back brings them back', async () => {
  const c = await joinAs(T, 'Cal', { app: 'calendar' });
  const cal = `${pre(c)}cal1`;
  const ev = `${pre(c)}ev1`;
  const r1 = await sync(c, { c: 'calendars', id: cal, data: { name: 'Work', color: '#123456' } });
  await sync(c, { c: 'events', id: ev, data: { calendar: cal, title: 'Stand-up', start: 1, end: 2 } });
  const gone = await sync(c, { c: 'calendars', id: cal, base: r1.rev, deleted: true });
  assert.equal(gone.ok, true);
  assert.equal(await isDeleted(c, 'events', ev), true);
  const list = (await web('GET', '/api/v1/web/deleted')).json.items;
  assert.ok(list.some((x) => x.id === ev && x.name === 'Private' && x.hidden));
  // the phone deleting the event too, after the calendar: fine (it's already gone)
  const again = await sync(c, { c: 'events', id: ev, base: 1, deleted: true });
  assert.equal(again.ok, true);
  const back = (await web('POST', '/api/v1/web/deleted/restore', { c: 'calendars', id: cal })).json.back;
  assert.deepEqual(back.map((b) => b.c).sort(), ['calendars', 'events']);
  assert.equal(await isDeleted(c, 'events', ev), false);
});

test('to-do lists, note folders and lists of places take what\'s in them too; someone who can only view can\'t delete', async () => {
  const o = await joinAs(T, 'Ozzy', { app: 'todo' });
  const v = await joinAs(T, 'Viv', { app: 'todo' });
  const list = `${pre(o)}l1`;
  const l = await sync(o, { c: 'todo', id: list, share: `people:${v.person}=view`, data: { kind: 'list', name: 'Jobs' } });
  await sync(o, [{ c: 'todo', id: `${pre(o)}t1`, data: { listId: list, title: 'Mow' } }, { c: 'todo', id: `${pre(o)}t2`, data: { listId: list, title: 'Sweep' } }]);
  // view only: refused, and nothing on it goes
  assert.equal((await sync(v, { c: 'todo', id: list, base: l.rev, deleted: true })).error, 'view-only');
  assert.equal(await isDeleted(o, 'todo', `${pre(o)}t1`), false);
  await sync(o, { c: 'todo', id: list, base: l.rev, deleted: true });
  assert.equal(await isDeleted(o, 'todo', `${pre(o)}t1`), true);
  assert.equal(await isDeleted(o, 'todo', `${pre(o)}t2`), true);
  // a notes folder
  const f = await sync(o, { c: 'notes', id: `${pre(o)}f1`, data: { kind: 'folder', name: 'Trip', path: 'Trip' } });
  await sync(o, { c: 'notes', id: `${pre(o)}n1`, data: { folder: `${pre(o)}f1`, path: 'Trip/Plan.md', text: 'x' } });
  await sync(o, { c: 'notes', id: `${pre(o)}f1`, base: f.rev, deleted: true });
  assert.equal(await isDeleted(o, 'notes', `${pre(o)}n1`), true);
  // a list of places
  const pl = await sync(o, { c: 'places', id: `${pre(o)}pl`, data: { kind: 'list', name: 'Cafes' } });
  await sync(o, { c: 'places', id: `${pre(o)}p1`, data: { listId: `${pre(o)}pl`, name: 'Corner cafe', lat: 1, lon: 2 } });
  await sync(o, { c: 'places', id: `${pre(o)}pl`, base: pl.rev, deleted: true });
  assert.equal(await isDeleted(o, 'places', `${pre(o)}p1`), true);
  // putting the list back brings its to-dos back
  const back = (await web('POST', '/api/v1/web/deleted/restore', { c: 'todo', id: list })).json.back;
  assert.equal(back.length, 3);
});

test('a household calendar deleted on the web page takes its events to Recently deleted too', async () => {
  const made = (await web('POST', '/api/v1/web/items/calendars', { name: 'Bins' })).json;
  const p = await joinAs(T, 'Binny', { app: 'calendar' });
  await sync(p, { c: 'events', id: `${pre(p)}b1`, data: { calendar: made.id, title: 'Recycling', start: 1, end: 2 } });
  assert.equal((await web('DELETE', `/api/v1/web/items/calendars/${made.id}`)).json.removed, 1);
  assert.ok((await web('GET', '/api/v1/web/deleted')).json.items.some((x) => x.name === 'Recycling'));
});

// ---------------------------------------------------------------- shared to-do lists from any app (Recipes)
test('Recipes can write the household\'s shopping to-dos (todo is open to every Plenty app), and hello has homeAssistant', async () => {
  const r = await joinAs(T, 'Rita', { app: 'recipes' });
  const id = `${pre(r)}shop0123456789abcdef`;
  const out = await sync(r, { c: 'todo', id, owner: 'household', share: 'household', data: { list: 'Shopping', haList: 'todo.shopping', title: 'Milk', done: false, order: 1 } });
  assert.equal(out.ok, true);
  const h = (await r.call('GET', '/api/v1/hello?app=recipes')).json;
  assert.deepEqual(h.homeAssistant, { connected: false });
  // the web page sees it as a shopping item
  const it = (await web('GET', '/api/v1/web/list/todo')).json.items.find((x) => x.id === id);
  assert.equal(it.shopping, true);
  assert.equal(it.done, false);
});

// This one starts a fresh server of its own. Against one separately started server (PLENTY_TEST_URL) that resets it,
// so it comes last in this file.
test('a recording record of 3 MB (a long transcript) is kept; the clear "full" message comes with the error', async () => {
  const v = await joinAs(T, 'Rowan', { app: 'recorder' });
  const transcript = Array.from({ length: 30000 }, (_, i) => [i * 1000, i * 1000 + 900, 'words '.repeat(16)]);
  const big = await sync(v, { c: 'recordings', id: 'rec-big', data: { name: 'Long', transcript } });
  assert.ok(JSON.stringify(transcript).length > 2.5 * 1024 * 1024);
  assert.equal(big.ok, true, JSON.stringify(big));
  const U = await startServer({ env: { PLENTY_STORAGE_PER_PERSON_GB: String(1 / 1024 / 1024) } });
  try {
    const p = await joinAs(U, 'Fuller');
    const r = await sync(p, { c: 'notes', id: `${pre(p)}1`, data: { title: 'x', text: 'y'.repeat(4000) } });
    assert.equal(r.error, 'full');
    assert.match(r.message, /Your space on the server is full/);
    const f = await p.call('PUT', '/api/v1/files', null, { box: true, raw: Buffer.alloc(2_000_000, 1) });
    assert.equal(f.status, 507);
    assert.match(f.json.message, /Your space on the server is full/);
  } finally {
    await U.close();
  }
});
