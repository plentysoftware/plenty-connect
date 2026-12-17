// 0.20.0: what the web page needs from the server: Notes (locked, files, templates), note history names, Recordings
// (transcripts, search, never the place), Clock, settings by app, shopping lists, nutrition, devices using each kind,
// sessions, backups' times, download everything, Warranty's usual length, and wording.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
// Black-box: the server is reached only over HTTP (test/blackbox). (unzipStored only reads a download's zip here.)
import { startServer, joinAs, sync, webOf, PASS, recordAs, webAllowList } from './blackbox/lib.mjs';
import { unzipStored } from '../src/download.mjs';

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
const get = (path) => T.req('GET', path, { headers: { Cookie: T.cookie, Origin: T.base } });

// ---------------------------------------------------------------- notes
test('Notes: a locked household note is never shown or changed on the web page', async () => {
  const n = (await web('POST', '/api/v1/web/items/notes', { title: 'Codes', text: 'plain' })).json.id;
  const p = await joinAs(T, 'Locker', { app: 'notes' });
  await web('PATCH', `/api/v1/web/people/${p.person}`, { admin: true });
  const r = await recordAs(p, 'notes', n);
  const sealed = 'Locked note\n<!-- plenty-lock v1 600000 c2FsdA aXY c2VhbGVkLXRleHQ -->';
  await sync(p, { c: 'notes', id: n, base: r.rev, data: { ...r.data, text: sealed, locked: true } });
  const one = (await web('GET', `/api/v1/web/items/notes/${n}`)).json;
  assert.equal(one.locked, true);
  assert.equal(one.data.text, null);
  assert.ok(!JSON.stringify(one).includes('c2VhbGVkLXRleHQ'));
  const patch = await web('PATCH', `/api/v1/web/items/notes/${n}`, { title: 'Codes', text: 'overwritten' });
  assert.equal(patch.status, 409);
  assert.equal(patch.json.error, 'locked');
  assert.equal((await recordAs(p, 'notes', n)).data.text, sealed, 'the sealed text is untouched');
  assert.equal((await web('GET', '/api/v1/web/list/notes')).json.items.find((x) => x.id === n).locked, true);
});

test('Notes: files are listed by name and download as attachments (only files a note uses; a locked note\'s never)', async () => {
  const p = await joinAs(T, 'Filer', { app: 'notes' });
  const up = async (bytes, type) => (await p.call('PUT', '/api/v1/files', null, { raw: bytes, headers: { 'X-Plenty-Type': type } })).json.hash;
  const photo = await up(Buffer.from('jpeg-bytes'), 'image/jpeg');
  const page = await up(Buffer.from('<svg onload=alert(1)></svg>'), 'image/svg+xml');
  const secret = await up(Buffer.from('PNLOCK1 sealed'), 'application/octet-stream');
  const stray = await up(Buffer.from('not in any note'), 'text/plain');
  await sync(p, [
    { c: 'notes', id: `${pre(p)}1`, share: 'household', data: { title: 'Trip', path: 'Holidays/Trip.md', text: '![x](.attachments/photo.jpg)', files: [{ name: 'photo.jpg', hash: photo, size: 10, type: 'image/jpeg' }, { name: 'map.svg', hash: page, size: 27, type: 'image/svg+xml' }] } },
    { c: 'notes', id: `${pre(p)}2`, share: 'household', data: { title: 'Secret', path: 'Secret.md', text: 'sealed', locked: true, files: [{ name: 'scan.jpg', hash: secret, size: 14, type: 'image/jpeg' }] } },
  ]);
  const items = (await web('GET', '/api/v1/web/list/notes')).json.items;
  const trip = items.find((x) => x.id === `${pre(p)}1`);
  assert.equal(trip.label, 'Trip');
  assert.deepEqual(trip.files.map((f) => [f.name, f.hash]), [['photo.jpg', photo], ['map.svg', page]]);
  assert.deepEqual(items.find((x) => x.id === `${pre(p)}2`).files.map((f) => f.hash), [null], 'a locked note\'s files: no link');
  const svg = await get(`/api/v1/web/files/${page}`);
  assert.equal(svg.status, 200);
  assert.match(svg.headers.get('content-disposition'), /^attachment; filename="map\.svg"/);
  assert.equal(svg.headers.get('content-type'), 'application/octet-stream');
  assert.equal(svg.headers.get('x-content-type-options'), 'nosniff');
  assert.equal((await get(`/api/v1/web/files/${secret}`)).status, 404);
  assert.equal((await get(`/api/v1/web/files/${stray}`)).status, 404);
  // admins only
  assert.equal((await T.req('GET', `/api/v1/web/files/${photo}`)).status, 401);
  // the download puts each note's files in .attachments/ beside it, and keeps the locked note (still locked)
  const zipped = unzipStored((await get(`/api/v1/web/download/notes?person=${p.person}`)).buf);
  const names = zipped.map((f) => f.name);
  assert.ok(names.includes('Holidays/Trip.md'));
  assert.ok(names.includes('Holidays/.attachments/photo.jpg'));
  assert.equal(zipped.find((f) => f.name === 'Holidays/.attachments/photo.jpg').bytes.toString(), 'jpeg-bytes');
  assert.ok(names.includes('Secret.md'));
  assert.equal(zipped.find((f) => f.name === 'Secret.md').bytes.toString(), 'sealed');
  assert.ok(names.includes('.attachments/scan.jpg'));
});

test('Notes: templates are always private, left out of the web page\'s list, and in .templates/ in the download', async () => {
  const p = await joinAs(T, 'Templer', { app: 'notes' });
  const r = await sync(p, { c: 'notes', id: `${pre(p)}t1`, share: 'household', data: { kind: 'template', name: 'Meeting', path: '.templates/Meeting.md', text: '# Meeting' } });
  assert.equal(r.share, 'private');
  const list = (await web('GET', '/api/v1/web/list/notes')).json;
  assert.equal(list.items.some((x) => x.id === `${pre(p)}t1`), false);
  assert.ok(list.templates >= 1);
  const names = unzipStored((await get(`/api/v1/web/download/notes?person=${p.person}`)).buf).map((f) => f.name);
  assert.ok(names.includes('.templates/Meeting.md'));
});

test('Notes: a long note\'s name is shortened at a word, without its folder or ".md" (list and Recently deleted)', async () => {
  const p = await joinAs(T, 'Longname', { app: 'notes' });
  const title = 'A very long note title that goes on and on about the things we need to remember for the holidays this year please';
  const r = await sync(p, { c: 'notes', id: `${pre(p)}l1`, share: 'household', data: { path: `Folder/${title}.md`, text: 'x' } });
  const it = (await web('GET', '/api/v1/web/list/notes')).json.items.find((x) => x.id === `${pre(p)}l1`);
  assert.ok(!it.label.includes('Folder/'));
  assert.ok(!it.label.endsWith('.md'));
  assert.ok(it.label.endsWith('…'));
  assert.ok(!/\s…$/.test(it.label));
  await sync(p, { c: 'notes', id: `${pre(p)}l1`, base: r.rev, deleted: true });
  const d = (await web('GET', '/api/v1/web/deleted')).json.items.find((x) => x.id === `${pre(p)}l1`);
  assert.equal(d.name, it.label);
});

test('note history names who changed it and on which phone; by stays as it was', async () => {
  const a = await joinAs(T, 'Sarah', { app: 'notes' });
  const b = await joinAs(T, 'Dad', { app: 'notes' });
  const id = `${pre(a)}h1`;
  const r1 = await sync(a, { c: 'notes', id, share: `people:${b.person}=edit`, data: { path: 'Shop.md', text: 'one' } });
  const r2 = await sync(b, { c: 'notes', id, base: r1.rev, data: { path: 'Shop.md', text: 'two' } });
  await sync(a, { c: 'notes', id, base: r2.rev, data: { path: 'Shop.md', text: 'three' } });
  // Dad's phone is removed: his versions still name him
  await web('DELETE', `/api/v1/web/devices/${b.id}`);
  const v = (await a.call('GET', `/api/v1/history/notes/${id}`)).json.versions;
  assert.equal(v.length, 2);
  assert.deepEqual([v[0].by, v[0].byName, v[0].deviceName, v[0].app], [b.id, 'Dad', "Dad's phone", 'Plenty Notes']);
  assert.deepEqual([v[1].by, v[1].byName], [a.id, 'Sarah']);
  const w = (await web('GET', '/api/v1/web/items/notes/x')).status;
  assert.equal(w, 404);
});

// ---------------------------------------------------------------- recordings
test('Recordings: listed with format, length and whether there\'s a transcript; the transcript as .txt and .srt; search finds words', async () => {
  const p = await joinAs(T, 'Rec', { app: 'recorder' });
  await sync(p, { c: 'recordings', id: 'rec-web-1', share: 'household', data: { name: 'Planning', note: 'Weekend', ext: 'wav', format: 'wav', seconds: 75, markers: [1000, 2000], place: '-19.3,146.7', transcript: [[0, 1500, 'Hello everyone'], [1500, 3725, 'the koala is asleep']] } });
  if (await webAllowList(p)) {
    // 0.35.0 (Declan's web page rule): recordings are only counted and downloaded, never listed, played or searched
    const l = (await web('GET', '/api/v1/web/list/recordings')).json;
    assert.ok(!l.items.some((x) => x.id === 'rec-web-1'));
    assert.ok(!JSON.stringify(l).includes('Planning'));
    assert.equal((await get('/api/v1/web/recordings/rec-web-1/transcript?as=txt')).status, 404);
    assert.deepEqual((await web('GET', '/api/v1/web/recordings/search?q=KOALA')).json.items, []);
    return;
  }
  const it = (await web('GET', '/api/v1/web/list/recordings')).json.items.find((x) => x.id === 'rec-web-1');
  assert.deepEqual([it.label, it.sub, it.format, it.seconds, it.hasTranscript, it.markers], ['Planning', 'Weekend', 'wav', 75, true, 2]);
  const txt = await get('/api/v1/web/recordings/rec-web-1/transcript?as=txt');
  assert.equal(txt.status, 200);
  assert.equal(txt.buf.toString(), 'Hello everyone\nthe koala is asleep\n');
  assert.match(txt.headers.get('content-disposition'), /Planning\.txt/);
  const srt = (await get('/api/v1/web/recordings/rec-web-1/transcript?as=srt')).buf.toString();
  assert.equal(srt, '1\r\n00:00:00,000 --> 00:00:01,500\r\nHello everyone\r\n\r\n2\r\n00:00:01,500 --> 00:00:03,725\r\nthe koala is asleep\r\n');
  const found = (await web('GET', '/api/v1/web/recordings/search?q=KOALA')).json.items;
  assert.deepEqual(found.map((x) => [x.id, x.matches[0].text]), [['rec-web-1', 'the koala is asleep']]);
  assert.equal((await web('GET', '/api/v1/web/recordings/search?q=k')).status, 400);
  assert.ok(!JSON.stringify(found).includes('146.7'));
  await sync(p, { c: 'recordings', id: 'rec-web-2', data: { name: 'Untranscribed' } });
  assert.equal((await get('/api/v1/web/recordings/rec-web-2/transcript')).status, 404);
});

// ---------------------------------------------------------------- Clock, settings, shopping, recipes
test('Clock: groups and saved times are listed by name, settings records are not; app settings stay private', async () => {
  const c = await joinAs(T, 'Clocky', { app: 'clock' });
  await sync(c, [
    { c: 'alarms', id: `${pre(c)}a1`, share: 'household', data: { kind: 'alarm', hour: 6, minute: 30, label: 'Work', on: true } },
    { c: 'alarms', id: `${pre(c)}g1`, share: 'household', data: { kind: 'group', name: 'Weekdays' } },
    { c: 'alarms', id: `${pre(c)}l1`, share: 'household', data: { kind: 'laps', label: 'Run', laps: [1, 2, 3] } },
    { c: 'alarms', id: `${pre(c)}s1`, share: 'household', data: { kind: 'settings', values: { theme: 'dark' } } },
    { c: 'settings', id: `gallery-${c.person}`, share: 'household', data: { app: 'org.plentysoftware.gallery', values: { settings: {} } } },
  ]);
  const items = (await web('GET', '/api/v1/web/list/alarms')).json.items;
  if (await webAllowList(c)) {
    // 0.35.0 (Declan's web page rule): alarms are only counted and downloaded
    assert.deepEqual(items.filter((x) => x.id.startsWith(pre(c))), []);
  } else {
    assert.deepEqual(items.filter((x) => x.id.startsWith(pre(c))).map((x) => [x.label, x.sub]), [['Work', 'Alarm · 6:30'], ['Weekdays', 'Alarm group'], ['Run', 'Saved times · 3 laps']]);
  }
  // 0.21.3: an app's settings are always private, and private things never show on the web page
  const s = (await web('GET', '/api/v1/web/list/settings')).json.items.find((x) => x.id === `gallery-${c.person}`);
  assert.ok(!s || s.hidden, 'settings records stay private');
});

test('shopping lists: the web page can make one, and Plenty Recipes\' shopping items count as one', async () => {
  const made = (await web('POST', '/api/v1/web/items/todo', { name: 'Groceries', shopping: true })).json.id;
  const items = (await web('GET', '/api/v1/web/list/todo')).json.items;
  assert.equal(items.find((x) => x.id === made).shopping, true);
  const r = await web('GET', `/api/v1/web/items/todo/${made}`);
  assert.equal(r.json.data.shopping, true);
  // changing its name keeps it a shopping list
  await web('PATCH', `/api/v1/web/items/todo/${made}`, { name: 'Groceries and more' });
  assert.equal((await web('GET', `/api/v1/web/items/todo/${made}`)).json.data.shopping, true);
});

test('Recipes: nutrition per serve comes with each recipe on the web page', async () => {
  const p = await joinAs(T, 'Cook', { app: 'recipes' });
  await sync(p, { c: 'recipes', id: `${pre(p)}r1`, share: 'household', data: { name: 'Pumpkin soup', nutrition: { energy: '320 kcal', protein: '8 g', sodium: '400 mg', weird: { no: 1 } } } });
  const it = (await web('GET', '/api/v1/web/list/recipes')).json.items.find((x) => x.id === `${pre(p)}r1`);
  // 0.35.0 (Declan's web page rule): recipes are only counted and downloaded
  if (await webAllowList(p)) assert.equal(it, undefined);
  else assert.deepEqual(it.nutrition, { energy: '320 kcal', protein: '8 g', sodium: '400 mg' });
});

// ---------------------------------------------------------------- devices using each kind, storage
test('each kind of data lists the devices that sync it; storage counts phone backups and maps too', async () => {
  const p = await joinAs(T, 'User', { app: 'todo' });
  await p.call('GET', '/api/v1/sync?c=todo,calendars&since=0');
  await sync(p, { c: 'notes', id: `${pre(p)}u1`, data: { path: 'x.md', text: 'x' } });
  await p.call('PUT', '/api/v1/backups?app=todo', null, { raw: Buffer.alloc(5000, 1) });
  const o = (await web('GET', '/api/v1/web/overview')).json;
  for (const c of ['todo', 'calendars', 'notes']) assert.ok(o.using[c].some((d) => d.person === 'User' && d.app === 'Plenty To Do'), c);
  assert.ok(o.storage.phoneBackups >= 5000);
  assert.equal(typeof o.storage.maps, 'number');
});

// ---------------------------------------------------------------- sessions, backups, download all, warranty
test('the web page lists where it\'s signed in, and an admin can sign one out', async () => {
  const other = await T.req('POST', '/api/v1/web/login', { body: { name: 'Alice', passphrase: PASS }, headers: { Origin: T.base, 'User-Agent': 'Mozilla/5.0 (Windows NT 10.0) Firefox/130.0' } });
  const otherCookie = other.headers.get('set-cookie').split(';')[0];
  const list = (await web('GET', '/api/v1/web/sessions')).json.sessions;
  assert.ok(list.length >= 2);
  assert.equal(list.filter((s) => s.current).length, 1);
  const ff = list.find((s) => s.browser === 'Firefox on Windows');
  assert.ok(ff);
  assert.equal(ff.person, 'Alice');
  assert.equal((await web('DELETE', `/api/v1/web/sessions/${ff.id}`)).status, 200);
  assert.equal((await T.req('GET', '/api/v1/web/overview', { headers: { Cookie: otherCookie, Origin: T.base } })).status, 401);
  assert.equal((await web('GET', '/api/v1/web/overview')).status, 200);
});

test('server backups say when they were made', async () => {
  await web('POST', '/api/v1/web/backups');
  const b = (await web('GET', '/api/v1/web/backups')).json;
  assert.ok(b.server[0].made > Date.now() - 60_000);
});

test('download everything: one .zip with every kind (with a password: encrypted), never Mail backups', async () => {
  const p = await joinAs(T, 'Every', { app: 'notes' });
  await sync(p, { c: 'notes', id: `${pre(p)}e1`, data: { path: 'E.md', text: 'everything' } });
  const plain = await get('/api/v1/web/download/all');
  assert.equal(plain.status, 200);
  assert.match(plain.headers.get('content-disposition'), /plenty-everything-/);
  const inside = unzipStored(plain.buf).map((f) => f.name);
  assert.ok(inside.includes('plenty-notes.zip'));
  assert.ok(inside.includes('plenty-music.json'));
  assert.ok(!inside.some((n) => n.includes('mailsettings')));
  const locked = await T.req('POST', '/api/v1/web/download/all', { body: { password: 'a long password here' }, headers: { Cookie: T.cookie, Origin: T.base } });
  assert.equal(locked.status, 200);
  assert.ok(!locked.buf.includes(Buffer.from('everything')));
  const short = await T.req('POST', '/api/v1/web/download/all', { body: { password: 'short' }, headers: { Cookie: T.cookie, Origin: T.base } });
  assert.equal(short.status, 400);
});

test('Warranty: the usual length of a new warranty (12 months unless an admin changes it)', async () => {
  assert.equal((await web('GET', '/api/v1/web/warranty-defaults')).json.defaults.defaultMonths, 12);
  const r = await web('PUT', '/api/v1/web/warranty-defaults', { remind: [30], defaultMonths: 24 });
  assert.equal(r.json.defaults.defaultMonths, 24);
  const w = await joinAs(T, 'Wanda', { app: 'warranty' });
  assert.equal((await recordAs(w, 'warranties', 'household.warranty-defaults')).data.defaultMonths, 24, 'phones get it');
  assert.equal((await web('PUT', '/api/v1/web/warranty-defaults', { defaultMonths: 5000 })).json.defaults.defaultMonths, 12);
});

// ---------------------------------------------------------------- words
test('words: the away address, the setup code\'s error, and too many tries for a name from away', async () => {
  const a = await web('PUT', '/api/v1/web/addresses', { home: '192.168.1.20:8787', away: 'http://connect.example.com' });
  assert.match(a.json.message, /^Public \(away from home\) needs an https:\/\/ address/);
  const U = await startServer({ setup: false, env: { PLENTY_TRUST_PROXY: '1' } });
  try {
    const s = await U.req('POST', '/api/v1/setup', { body: { setupCode: 'WRONG', yourName: 'x', passphrase: PASS } });
    assert.equal(s.json.error, 'setupCode');
    await U.req('POST', '/api/v1/setup', { body: { setupCode: 'ABCD-EFGH-IJKL', houseName: 'Home', yourName: 'Alice', passphrase: PASS } });
    let r;
    for (let i = 0; i < 12; i++) {
      r = await U.req('POST', '/api/v1/web/login', { body: { name: 'Alice', passphrase: 'wrong wrong wrong' }, headers: { Origin: U.base, 'X-Forwarded-For': `203.0.113.${i + 1}` } });
    }
    assert.equal(r.status, 429);
    assert.equal(r.json.message, 'Too many tries for that name. Sign in at home, or with your phone.');
  } finally {
    await U.close();
  }
});
