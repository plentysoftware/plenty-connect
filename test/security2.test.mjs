// 0.20.0 security review: each finding (F-01 to F-20, and the info notes worth fixing) and what stops it now.
// Phones here sign and encrypt as the 0.20.0 apps do, unless a test says otherwise.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { createHash, randomBytes } from 'node:crypto';
import { statSync, existsSync, readdirSync, mkdirSync, cpSync } from 'node:fs';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { startServer, phoneOf, joinAs, sync, makeBox, PASS } from './secure-lib.mjs';
import { guardedGet } from '../src/fetchguard.mjs';
import { fetchableAddress, parseProxies } from '../src/net.mjs';
import { ics, toDownload } from '../src/download.mjs';
import { nameKey } from '../src/store.mjs';
import { weakUpdateToken } from '../src/server.mjs';

let T;
before(async () => {
  T = await startServer();
});
after(async () => {
  await T.close();
});

// ---------------------------------------------------------------- F-01: the box key is signed (version 2)
test('F-01: a 0.20.0 phone signs its box key, so someone in between can\'t swap in their own and read the answer', async () => {
  const bob = await joinAs(T, 'Bob01');
  const id = `${bob.id.slice(0, 12)}.1`;
  assert.equal((await sync(bob, { c: 'notes', id, share: 'private', data: { title: 'Bank', text: 'PIN 1234' } })).ok, true);
  const path = '/api/v1/sync?c=notes&since=0';
  const mitm = await bob.call('GET', path, null, { swapBox: true });
  assert.equal(mitm.status, 401, 'refused: the box key it signed isn\'t the one that came');
  assert.ok(!mitm.buf.toString().includes('PIN 1234'));
  const ok = await bob.call('GET', path);
  assert.equal(ok.status, 200);
  assert.ok(ok.json.changes.some((c) => c.data?.text === 'PIN 1234'));
});

test('F-01: older phones (version 1) keep working until they sign the new way; then version 1 in their name is refused', async () => {
  const old = await joinAs(T, 'Oldphone');
  // an app from before 0.20.0
  assert.equal((await old.call('GET', '/api/v1/hello', null, { v: 1 })).status, 200);
  assert.equal((await old.call('GET', '/api/v1/sync?c=notes&since=0', null, { v: 1 })).status, 200);
  // updated: it signs version 2 from now on
  const hello = await old.call('GET', '/api/v1/hello');
  assert.equal(hello.status, 200);
  assert.deepEqual(hello.json.signing, { versions: [1, 2], yours: 2 });
  // a version 1 request in its name now (someone replaying an old capture, with their own box key) is refused
  const replay = await old.call('GET', '/api/v1/sync?c=notes&since=0', null, { v: 1, swapBox: true });
  assert.equal(replay.status, 401);
  assert.equal((await old.call('GET', '/api/v1/sync?c=notes&since=0', null, { v: 1 })).status, 401);
  assert.equal((await old.call('GET', '/api/v1/sync?c=notes&since=0')).status, 200);
  // the server says which signatures it takes before a phone signs anything
  assert.deepEqual((await T.req('GET', '/api/v1/box')).json.signing, [1, 2]);
});

test('F-01: a version 2 signature covers "no box" too: a box added on the way is refused', async () => {
  const U = await startServer({ env: { PLENTY_REQUIRE_ENCRYPTION: '0' } });
  try {
    const p = await joinAs(U, 'Plain');
    const path = '/api/v1/hello';
    const auth = p.auth('GET', path, Buffer.alloc(0)); // signed without a box ("-")
    const b = makeBox(U.serverKey());
    const r = await U.req('GET', path, { headers: { Authorization: auth, 'X-Plenty-Box': b.header } });
    assert.equal(r.status, 401);
    assert.equal((await U.req('GET', path, { headers: { Authorization: p.auth('GET', path, Buffer.alloc(0)) } })).status, 200);
  } finally {
    await U.close();
  }
});

test('F-01: PLENTY_ALLOW_OLD_SIGNATURES=0 refuses version 1 altogether, with words to update', async () => {
  const U = await startServer({ env: { PLENTY_ALLOW_OLD_SIGNATURES: '0' } });
  try {
    const p = await joinAs(U, 'Newonly');
    const r = await p.call('GET', '/api/v1/hello', null, { v: 1 });
    assert.equal(r.status, 426);
    assert.equal(r.json.error, 'update-app');
    assert.match(r.json.message, /Update the app/);
    assert.equal((await p.call('GET', '/api/v1/hello')).status, 200);
    assert.deepEqual((await U.req('GET', '/api/v1/box')).json.signing, [2]);
  } finally {
    await U.close();
  }
});

// ---------------------------------------------------------------- F-19: the encrypted link is required by default
test('F-19: encryption is required by default: plain requests and plain joins get "update the app or join again"', async () => {
  const p = await joinAs(T, 'Plainreq');
  const r = await p.call('GET', '/api/v1/hello', null, { box: false });
  assert.equal(r.status, 400);
  assert.equal(r.json.error, 'box');
  assert.match(r.json.message, /Update the app, or join the server again/);
  const inv = await T.web('POST', '/api/v1/web/invite', {});
  const q = phoneOf(T);
  const j = await T.req('POST', '/api/v1/join', { body: { code: inv.json.code, name: 'Nobox', device: { pub: q.pub, name: 'x' } } });
  assert.equal(j.status, 400);
  assert.equal(j.json.error, 'box');
  assert.equal((await T.req('POST', '/api/v1/join/preview', { body: { code: inv.json.code } })).status, 400);
  // and it can be turned off
  const U = await startServer({ env: { PLENTY_REQUIRE_ENCRYPTION: '0' } });
  try {
    const u = await joinAs(U, 'Plainok');
    assert.equal((await u.call('GET', '/api/v1/hello', null, { box: false, v: 1 })).status, 200);
  } finally {
    await U.close();
  }
});

// ---------------------------------------------------------------- F-04: ids that say whose they are
test('F-04: nobody can take another phone\'s or person\'s record ids first', async () => {
  const bob = await joinAs(T, 'Bob04');
  const mal = await joinAs(T, 'Mallory04');
  const victim = `${bob.id.slice(0, 12)}.7`;
  assert.equal((await sync(mal, { c: 'notes', id: victim, share: 'private', data: { title: 'squat' } })).error, 'taken');
  assert.equal((await sync(mal, { c: 'mealplan', id: `${bob.id.slice(0, 12)}.8`, share: 'household', data: { day: '2026-12-07', text: 'x' } })).error, 'taken');
  // Bob's own phone (and his other apps) can
  assert.equal((await sync(bob, { c: 'notes', id: victim, share: 'private', data: { title: 'Diary' } })).ok, true);
  const bobsOther = await joinAs(T, 'Bob04', { person: bob.person, app: 'todo' });
  assert.equal((await sync(bobsOther, { c: 'notes', id: `${bob.id.slice(0, 12)}.9`, data: { title: 'from his other app' } })).ok, true);
  // per-person ids (Weather's places, Files' and Gallery's settings)
  assert.equal((await sync(mal, { c: 'settings', id: `${bob.person}.places`, data: { x: 1 } })).error, 'taken');
  assert.equal((await sync(mal, { c: 'settings', id: `files-${bob.person}`, data: { x: 1 } })).error, 'taken');
  assert.equal((await sync(mal, { c: 'settings', id: `gallery-${bob.person}`, data: { x: 1 } })).error, 'taken');
  assert.equal((await sync(bob, { c: 'settings', id: `files-${bob.person}`, data: { x: 1 } })).ok, true);
  assert.equal((await sync(bob, { c: 'settings', id: `${bob.person}.places`, data: { x: 1 } })).ok, true);
  // the server's own ids, the household's, and names every object has
  assert.equal((await sync(mal, { c: 'warranties', id: 'household.warranty-defaults', data: { remind: [] } })).error, 'taken');
  assert.equal((await sync(mal, { c: 'todo', id: 'ha_abcdefghijklmnopqrstuv', data: { title: 'x' } })).error, 'taken');
  assert.equal((await sync(mal, { c: 'events', id: 'link_abcdefghij_x', data: { title: 'x' } })).error, 'taken');
  assert.equal((await sync(mal, { c: 'notes', id: '__proto__', data: { title: 'x' } })).error, 'bad');
  // a deleted record of Bob's can't be made again by someone else either
  const live = (await bob.call('GET', '/api/v1/sync?c=notes&since=0')).json.changes.find((c) => c.id === victim);
  await sync(bob, { c: 'notes', id: victim, base: live.rev, deleted: true });
  assert.equal((await sync(mal, { c: 'notes', id: victim, data: { title: 'mine now' } }, { lastWins: true })).error, 'taken');
  // other ids work as before (apps make them random)
  assert.equal((await sync(mal, { c: 'alarms', id: 'alarm-6f1c2b', data: { label: 'x' } })).ok, true);
});

// ---------------------------------------------------------------- F-05: a calendar link's address stays with admins
test('F-05: a calendar link\'s address (often a private token) isn\'t in a conflict answer or history for others', async () => {
  const secret = 'https://calendar.example.com/private/SECRET-TOKEN-abc123/basic.ics';
  T.S.putRecord({ coll: 'calendars', id: 'cal_link05', owner: 'household', share: 'household:view', deleted: false, data: { name: 'Work', kind: 'link', url: secret, refresh: 'daily' }, by: 'web' });
  T.S.putRecord({ coll: 'calendars', id: 'cal_link05', owner: 'household', share: 'household', deleted: false, data: { name: 'Work!', kind: 'link', url: secret, refresh: 'daily' }, by: 'web2' });
  const kid = await joinAs(T, 'Kid05');
  const got = (await kid.call('GET', '/api/v1/sync?c=calendars&since=0')).json.changes.find((c) => c.id === 'cal_link05');
  assert.equal(got.data.url, undefined);
  const conflict = await sync(kid, { c: 'calendars', id: 'cal_link05', base: 0, data: { name: 'x', kind: 'link' } });
  assert.equal(conflict.conflict, true);
  assert.equal(JSON.stringify(conflict).includes('SECRET-TOKEN'), false);
  const hist = await kid.call('GET', '/api/v1/history/calendars/cal_link05');
  assert.equal(hist.status, 200);
  assert.equal(JSON.stringify(hist.json).includes('SECRET-TOKEN'), false);
  // changing it from a phone without the address keeps the address
  const r = await sync(kid, { c: 'calendars', id: 'cal_link05', base: got.rev, data: { name: 'Work (renamed)', kind: 'link', refresh: 'daily' } });
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal(T.S.readData(T.S.getRecord('calendars', 'cal_link05')).url, secret);
});

// ---------------------------------------------------------------- F-03: files by hash
test('F-03: knowing a file\'s hash isn\'t enough to get it, and asking can\'t tell whether the server has it', async () => {
  const bob = await joinAs(T, 'Bob03');
  const mal = await joinAs(T, 'Mallory03');
  const secret = Buffer.from(`Bob's private scan ${randomBytes(8).toString('hex')}`);
  const up = await bob.call('PUT', '/api/v1/files', null, { raw: secret, headers: { 'X-Plenty-Type': 'image/jpeg' } });
  assert.equal(up.status, 200);
  const hash = up.json.hash;
  const card = `${bob.id.slice(0, 12)}.1`;
  await sync(bob, { c: 'wallet', id: card, share: `people:${mal.person}=view`, data: { kind: 'card', name: 'Medicare', front: hash } });
  assert.equal((await mal.call('GET', `/api/v1/files/${hash}`)).status, 200, 'shared with her: she can');
  // unshared: she kept the hash, and puts it in a note of her own
  const cur = (await bob.call('GET', '/api/v1/sync?c=wallet&since=0')).json.changes.find((c) => c.id === card);
  await sync(bob, { c: 'wallet', id: card, base: cur.rev, share: 'private', data: cur.data });
  assert.equal((await mal.call('GET', `/api/v1/files/${hash}`)).status, 404);
  await sync(mal, { c: 'notes', id: `${mal.id.slice(0, 12)}.1`, data: { title: 'x', photo: hash } });
  assert.equal((await mal.call('GET', `/api/v1/files/${hash}`)).status, 404, 'still no');
  assert.equal((await mal.call('GET', `/api/v1/files/${hash}/info`)).status, 404);
  // "is this file here?" gets an upload to send, as for any file the server doesn't have
  const ask = await mal.call('POST', '/api/v1/uploads', { size: secret.length, sha: hash });
  assert.equal(ask.status, 200);
  assert.equal(ask.json.done, undefined);
  assert.match(ask.json.id, /^up_/);
  // Bob himself is told it's there
  assert.equal((await bob.call('POST', '/api/v1/uploads', { size: secret.length, sha: hash })).json.done, true);
  // someone who really has the bytes (sends them all) may use it: the server keeps one copy
  const put = await mal.call('PUT', `/api/v1/uploads/${ask.json.id}?offset=0`, null, { raw: secret });
  assert.equal(put.status, 200, JSON.stringify(put.json));
  assert.equal(put.json.done, true);
  assert.equal((await mal.call('GET', `/api/v1/files/${hash}`)).status, 200);
  assert.equal(T.S.db.prepare('SELECT COUNT(*) AS n FROM files WHERE hash = ?').get(hash).n, 1);
});

test('F-03: a file someone sent themselves, or can see, still works in their records', async () => {
  const ann = await joinAs(T, 'Ann03');
  const ben = await joinAs(T, 'Ben03');
  const bytes = Buffer.from(`a recipe photo ${randomBytes(4).toString('hex')}`);
  const hash = (await ann.call('PUT', '/api/v1/files', null, { raw: bytes })).json.hash;
  await sync(ann, { c: 'recipes', id: `${ann.id.slice(0, 12)}.1`, share: 'household', data: { name: 'Soup', photoFile: hash } });
  // Ben can see it, so he can put it in his own record too (a copy of the recipe)
  await sync(ben, { c: 'recipes', id: `${ben.id.slice(0, 12)}.1`, share: 'private', data: { name: 'Soup (mine)', photoFile: hash } });
  // Ann takes hers off the household: Ben's copy still has the photo, as it was his to use when he made it
  const cur = (await ann.call('GET', '/api/v1/sync?c=recipes&since=0')).json.changes.find((c) => c.id === `${ann.id.slice(0, 12)}.1`);
  await sync(ann, { c: 'recipes', id: cur.id, base: cur.rev, share: 'private', data: cur.data });
  assert.equal((await ben.call('GET', `/api/v1/files/${hash}`)).status, 200);
});

// ---------------------------------------------------------------- F-10 and F-11: calendar feeds
test('F-10: an event that says it\'s a "list" is still in its calendar: view-only stops it, and feeds leave it out', async () => {
  const bob = await joinAs(T, 'Bob10');
  const mal = await joinAs(T, 'Mallory10');
  const cal = `${bob.id.slice(0, 12)}.1`;
  await sync(bob, { c: 'calendars', id: cal, share: `people:${mal.person}=view`, data: { name: 'Bob', color: '#123456' } });
  assert.equal((await sync(mal, { c: 'events', id: `${mal.id.slice(0, 12)}.1`, data: { calendar: cal, title: 'normal', start: 1 } })).error, 'view-only');
  assert.equal((await sync(mal, { c: 'events', id: `${mal.id.slice(0, 12)}.2`, data: { kind: 'list', calendar: cal, title: 'Meeting moved: call +61 400 000 000', start: 1 } })).error, 'view-only');
  // one written before 0.20.0 (straight into the store) doesn't reach the feed
  T.S.putRecord({ coll: 'events', id: `${mal.id.slice(0, 12)}.3`, owner: mal.person, share: 'private', deleted: false, data: { kind: 'list', calendar: cal, title: 'INJECTED', start: 1 }, by: mal.id });
  await sync(bob, { c: 'events', id: `${bob.id.slice(0, 12)}.2`, data: { calendar: cal, title: 'Footy', start: 1764900000000 } });
  const f = await bob.call('POST', `/api/v1/feeds/calendars/${encodeURIComponent(cal)}`, {});
  assert.equal(f.status, 200);
  const feed = await T.req('GET', `/api/v1/feed/${f.json.token}.ics`);
  assert.equal(feed.status, 200);
  assert.ok(feed.buf.toString().includes('Footy'));
  assert.ok(!feed.buf.toString().includes('INJECTED'));
  // containers keep working in their own collections
  assert.equal((await sync(bob, { c: 'todo', id: `${bob.id.slice(0, 12)}.3`, data: { kind: 'list', name: 'Jobs', listId: 'nothing' } })).ok, true);
});

test('F-11: a bare CR (or any line break or control character) can\'t start a new line in a calendar or contacts file', () => {
  const out = ics([{ id: 'e1', data: { title: 'Hi\rATTACH:http://evil.example\r\nBEGIN:VALARM\u0007', start: 0 } }]).bytes.toString();
  const lines = out.split('\r\n');
  assert.ok(!lines.some((l) => l.startsWith('ATTACH') || l.startsWith('BEGIN:VALARM')), out);
  assert.ok(!/[\u0000-\u0008\u000b-\u001f]/.test(out.replace(/\r\n/g, '')));
  const vcf = toDownload('contacts', [{ id: 'c1', data: { name: { display: 'Eve\rURL:http://evil' }, phones: [{ type: 'cell:X\rY', number: '1\r2' }] } }]).bytes.toString();
  assert.ok(!vcf.split('\r\n').some((l) => l.startsWith('URL') || l.startsWith('Y')), vcf);
});

// ---------------------------------------------------------------- F-12: names
test('F-12: two people can\'t have the same (or a look-alike) name', async () => {
  const r = await T.web('POST', '/api/v1/web/people', { name: 'alice' });
  assert.equal(r.status, 409);
  assert.equal(r.json.error, 'name-taken');
  assert.equal((await T.web('POST', '/api/v1/web/people', { name: 'Аlice' })).status, 409, 'a Cyrillic А');
  assert.equal((await T.web('POST', '/api/v1/web/people', { name: ' ALICE ' })).status, 409);
  const inv = await T.web('POST', '/api/v1/web/invite', {});
  const q = phoneOf(T);
  const j = await T.boxed('POST', '/api/v1/join', { code: inv.json.code, name: 'Alice', device: { pub: q.pub, name: 'x' } });
  assert.equal(j.status, 409);
  const sam = (await T.web('POST', '/api/v1/web/people', { name: 'Sam12' })).json.person;
  assert.equal((await T.web('PATCH', `/api/v1/web/people/${sam.id}`, { name: 'alice' })).status, 409);
  assert.equal((await T.web('PATCH', `/api/v1/web/people/${sam.id}`, { name: 'SAM12' })).status, 200, 'their own name, written another way');
  assert.equal(nameKey('Bob'), nameKey('bоb'));
  assert.notEqual(nameKey('Bob'), nameKey('Rob'));
});

// ---------------------------------------------------------------- F-14: names every object has
test('F-14: "__proto__", "constructor" and "prototype" are refused in anything sent, and can\'t change the server', async () => {
  await T.web('PUT', '/api/v1/web/ha', { url: 'http://ha.invalid', token: 't' }).catch(() => {});
  const r = await T.req('PATCH', '/api/v1/web/ha', { raw: '{"lists":{"__proto__":true}}', headers: { Cookie: T.cookie, Origin: T.base, 'Content-Type': 'application/json' } });
  assert.equal(r.status, 400);
  assert.equal(({}).on, undefined);
  const p = await joinAs(T, 'Proto14');
  const s = await p.call('POST', '/api/v1/sync', null, { raw: Buffer.from(`{"changes":[{"c":"notes","id":"${p.id.slice(0, 12)}.1","data":{"constructor":{"prototype":{"x":1}}}}]}`) });
  assert.equal(s.status, 400);
  assert.equal(s.json.error, 'json');
  assert.equal((await T.web('GET', '/api/v1/web/items/constructor/x')).status, 404);
});

// ---------------------------------------------------------------- F-02: calendar links can't reach the home network
test('F-02: someone who isn\'t an admin can\'t point a calendar link at the home network, from a phone or on a redirect', async () => {
  const hits = [];
  const inside = createServer((q, s) => {
    hits.push(q.url);
    if (q.url.startsWith('/hop')) {
      s.writeHead(302, { Location: 'http://169.254.169.254/latest/meta-data/' });
      return s.end();
    }
    s.writeHead(200, { 'Content-Type': 'text/calendar' });
    s.end('BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nSUMMARY:Inside\r\nDTSTART:20270101T000000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n');
  });
  await new Promise((r) => inside.listen(0, '127.0.0.1', r));
  const port = inside.address().port;
  try {
    const mal = await joinAs(T, 'Mallory02');
    const mine = (n) => `${mal.id.slice(0, 12)}.${n}`;
    // from a phone: plain addresses at home, and names that only mean something at home, are refused
    for (const [n, url] of [[1, `http://127.0.0.1:${port}/admin`], [2, `http://localhost:${port}/x.ics`], [3, 'http://plenty-updater:8080/v1/update'], [4, 'http://[::1]/x'], [5, 'http://169.254.169.254/latest/'], [6, 'http://nas.local/cal.ics'], [7, 'http://10.0.0.1/x']]) {
      const r = await sync(mal, { c: 'calendars', id: mine(n), data: { name: 'x', kind: 'link', url } });
      assert.equal(r.error, 'link-address', url);
    }
    assert.equal((await sync(mal, { c: 'calendars', id: mine(8), data: { name: 'x', kind: 'link', url: 'file:///etc/passwd' } })).error, 'link-url');
    assert.equal((await sync(mal, { c: 'calendars', id: mine(9), data: { name: 'School', kind: 'link', url: 'https://calendar.example.com/school.ics' } })).ok, true);
    // one from before 0.20.0, with a name that resolves to this server: fetching it is refused, and she hears nothing about why
    T.S.putRecord({ coll: 'calendars', id: mine(10), owner: mal.person, share: 'private', deleted: false, data: { name: 'x', kind: 'link', url: `http://localhost:${port}/old.ics` }, by: mal.id });
    const r = await mal.call('POST', '/api/v1/links/refresh', { calendar: mine(10) });
    assert.equal(r.status, 200);
    assert.equal(r.json.ok, false);
    assert.match(r.json.error, /public address on the internet/);
    assert.ok(!/answered|reach|time/.test(r.json.error));
    // the minute timer doesn't fetch it either
    await T.app.links.tick();
    assert.deepEqual(hits, []);
    // an admin's link on the home network works (Nextcloud, Radicale)...
    const admin = await T.web('POST', '/api/v1/web/links', { name: 'Home cal', url: `http://127.0.0.1:${port}/home.ics` });
    assert.equal(admin.status, 200, JSON.stringify(admin.json));
    assert.equal(admin.json.ok, true);
    // ...but every redirect is checked, and cloud metadata is never fetched, even for an admin
    const hop = await T.web('POST', '/api/v1/web/links', { name: 'Hop', url: `http://127.0.0.1:${port}/hop` });
    assert.equal(hop.status, 400);
    assert.equal(hop.json.error, 'link-address');
  } finally {
    inside.close();
  }
});

test('F-02: the guarded fetch checks every address a name has, and plain addresses, before connecting', async () => {
  await assert.rejects(guardedGet('http://localhost:9/x'), (e) => e.code === 'blocked');
  await assert.rejects(guardedGet('http://127.0.0.1:9/x'), (e) => e.code === 'blocked');
  await assert.rejects(guardedGet('http://[::ffff:7f00:1]:9/x'), (e) => e.code === 'blocked');
  await assert.rejects(guardedGet('http://169.254.169.254/', { home: true }), (e) => e.code === 'blocked');
  for (const a of ['10.1.2.3', '172.17.0.1', '192.168.1.1', '100.64.0.1', 'fd00::1', 'fe80::1', '::1', '0.0.0.0', '::ffff:10.0.0.1', '64:ff9b::a9fe:a9fe']) assert.equal(fetchableAddress(a), false, a);
  for (const a of ['1.1.1.1', '2606:4700:4700::1111', '8.8.8.8']) assert.equal(fetchableAddress(a), true, a);
  assert.equal(fetchableAddress('192.168.1.1', { home: true }), true);
});

// ---------------------------------------------------------------- F-06: Home Assistant gets only what everyone can see
test('F-06: private to-dos never go to Home Assistant, and only people with Home Assistant can add to its lists', async () => {
  const sent = [];
  const haFetch = async (url, opts = {}) => {
    const u = new URL(url);
    const ok = (b) => new Response(JSON.stringify(b), { status: 200 });
    if (u.pathname === '/api/states') return ok([{ entity_id: 'todo.shopping_list', attributes: { friendly_name: 'Shopping list' } }]);
    if (u.pathname === '/api/services/todo/get_items') return ok({ service_response: { 'todo.shopping_list': { items: [] } } });
    if (u.pathname.startsWith('/api/services/todo/')) {
      sent.push({ what: u.pathname.split('/').pop(), ...JSON.parse(opts.body) });
      return ok([]);
    }
    return ok([]);
  };
  const U = await startServer({ fetchFn: haFetch });
  try {
    assert.equal((await U.web('PUT', '/api/v1/web/ha', { url: 'http://ha.example:8123', token: 'tok' })).status, 200);
    const bob = await joinAs(U, 'Bob06');
    const kid = await joinAs(U, 'Kid06');
    // the kid isn't given Home Assistant
    const r = await U.web('PATCH', '/api/v1/web/ha', { access: { everyone: false, people: [U.adminId, bob.person] } });
    assert.equal(r.status, 200, JSON.stringify(r.json));
    await U.app.ha.cycle();
    await sync(bob, { c: 'todo', id: `${bob.id.slice(0, 12)}.1`, share: 'private', data: { list: 'Shopping list', title: 'PRIVATE from Bob', done: false } });
    await sync(kid, { c: 'todo', id: `${kid.id.slice(0, 12)}.1`, share: 'household', data: { haList: 'todo.shopping_list', title: 'from the kid', done: false } });
    await sync(bob, { c: 'todo', id: `${bob.id.slice(0, 12)}.2`, share: 'household', data: { haList: 'todo.shopping_list', title: 'Milk', done: false } });
    await U.app.ha.cycle();
    const items = sent.filter((x) => x.what === 'add_item').map((x) => x.item);
    assert.deepEqual(items, ['Milk']);
    // and the kid's change to a Home Assistant item doesn't go either
    await U.app.ha.cycle();
    assert.deepEqual(sent.filter((x) => x.what === 'add_item').map((x) => x.item), ['Milk']);
  } finally {
    await U.close();
  }
});

// ---------------------------------------------------------------- F-07 and F-16: who's at home, and wrong passphrases
test('F-07: forwarded addresses are only believed from a trusted proxy; otherwise the request counts as away', async () => {
  // no PLENTY_TRUST_PROXY: a forwarded request is someone outside, passed on
  const away = await T.req('POST', '/api/v1/web/qr', { headers: { Origin: T.base, 'X-Forwarded-For': '192.168.1.5' } });
  assert.equal(away.status, 403);
  assert.equal(away.json.error, 'away');
  assert.ok(T.logs.some((l) => /treated as from away/.test(l)));
  assert.equal((await T.req('POST', '/api/v1/web/qr', { headers: { Origin: T.base } })).status, 200, 'straight from home');
  // PLENTY_TRUST_PROXY with a proxy list the request didn't come from: its headers are ignored, and it's away
  const U = await startServer({ env: { PLENTY_TRUST_PROXY: '1', PLENTY_TRUSTED_PROXIES: '10.9.9.9' } });
  try {
    assert.equal((await U.req('POST', '/api/v1/web/qr', { headers: { Origin: U.base, 'X-Forwarded-For': '192.168.1.5' } })).status, 403);
  } finally {
    await U.close();
  }
  assert.deepEqual(parseProxies('172.18.0.5, 10.0.0.0/8 nonsense').bad, ['nonsense']);
});

test('F-07: guesses at one name from many made-up addresses get stopped; at home it still signs in', async () => {
  const U = await startServer({ env: { PLENTY_TRUST_PROXY: '1' } });
  try {
    const login = (pass, ip) => U.req('POST', '/api/v1/web/login', { body: { name: 'Alice', passphrase: pass }, headers: { Origin: U.base, 'X-Forwarded-For': ip } });
    let refused = 0;
    for (let i = 0; i < 25; i++) if ((await login(`wrong ${i}`, `203.0.113.${i + 1}`)).status === 429) refused++;
    assert.ok(refused >= 14, `refused ${refused} of 25`);
    assert.equal((await login(PASS, '198.51.100.200')).status, 429, 'that name, from away: waits');
    assert.equal((await login(PASS, '192.168.1.50')).status, 200, 'at home: still gets in');
  } finally {
    await U.close();
  }
});

test('F-16: guesses from outside can\'t lock everyone out: other names still sign in from away', async () => {
  const U = await startServer({ env: { PLENTY_TRUST_PROXY: '1' } });
  try {
    for (let i = 0; i < 40; i++) await U.req('POST', '/api/v1/web/login', { body: { name: 'x', passphrase: 'y' }, headers: { Origin: U.base, 'X-Forwarded-For': `198.51.100.${i + 20}` } });
    const r = await U.req('POST', '/api/v1/web/login', { body: { name: 'Alice', passphrase: PASS }, headers: { Origin: U.base, 'X-Forwarded-For': '192.0.2.99' } });
    assert.equal(r.status, 200, JSON.stringify(r.json));
    // and joining from away still works
    const inv = await U.web('POST', '/api/v1/web/invite', {});
    const p = phoneOf(U);
    const j = await U.boxed('POST', '/api/v1/join/preview', { code: inv.json.code });
    assert.equal(j.status, 200);
    assert.ok(p);
  } finally {
    await U.close();
  }
});

// ---------------------------------------------------------------- F-08: sealed at rest, and only the server's to read
test('F-08: names, addresses, settings, the log, backup names and calendar link tokens are sealed in plenty.db', async () => {
  const bob = await joinAs(T, 'Bobsecret');
  await bob.call('POST', '/api/v1/music/finds', { title: 'SECRET-SONG', artist: 'Someone' });
  await bob.call('PUT', '/api/v1/backups?app=notes&name=SECRET-BACKUP-NAME', null, { raw: Buffer.from('backup bytes') });
  const cal = `${bob.id.slice(0, 12)}.1`;
  await sync(bob, { c: 'calendars', id: cal, data: { name: 'Mine' } });
  const feed = (await bob.call('POST', `/api/v1/feeds/calendars/${encodeURIComponent(cal)}`, {})).json.token;
  assert.equal((await bob.call('GET', `/api/v1/feeds/calendars/${encodeURIComponent(cal)}`)).json.token, feed, 'its owner still sees the link');
  assert.equal((await T.req('GET', `/api/v1/feed/${feed}.ics`)).status, 200, 'and it still works');
  const db = new DatabaseSync(join(T.dir, 'plenty.db'), { readOnly: true });
  try {
    const all = JSON.stringify([
      db.prepare('SELECT * FROM meta').all(), db.prepare('SELECT name FROM people').all(), db.prepare('SELECT name, ip FROM devices').all(),
      db.prepare('SELECT detail FROM log').all(), db.prepare('SELECT name FROM phone_backups').all(), db.prepare('SELECT token FROM feeds').all(),
    ]);
    for (const s of ['SECRET-SONG', 'Bobsecret', "Bobsecret's phone", '127.0.0.1', 'SECRET-BACKUP-NAME', feed, '"Home"']) assert.equal(all.includes(s), false, s);
  } finally {
    db.close();
  }
  assert.equal(statSync(join(T.dir, 'plenty.db')).mode & 0o777, 0o600);
  assert.equal(statSync(join(T.dir, 'files')).mode & 0o777, 0o700);
  // the web page still reads them
  const ov = (await T.web('GET', '/api/v1/web/overview')).json;
  assert.ok(ov.people.some((p) => p.name === 'Bobsecret'));
  assert.ok(ov.phones.some((p) => p.name === "Bobsecret's phone"));
  assert.ok((await T.web('GET', '/api/v1/web/backups')).json.phones.some((b) => b.name === 'SECRET-BACKUP-NAME'));
});

test('F-08: a server from before 0.20.0 has its plain names, settings and log sealed when it starts, and the log is kept 90 days', async () => {
  let clock = Date.UTC(2026, 0, 1);
  const V = await startServer({ now: () => clock });
  try {
    const db = V.S.db;
    db.prepare("UPDATE people SET name = 'Plain Name' WHERE id = ?").run(V.adminId);
    db.prepare("INSERT INTO log (ts, kind, detail) VALUES (?, 'old', '{\"ip\":\"203.0.113.1\"}')").run(clock - 100 * 86_400_000);
    db.prepare("INSERT INTO log (ts, kind, detail) VALUES (?, 'recent', '{\"ip\":\"203.0.113.2\"}')").run(clock);
    db.prepare("INSERT OR REPLACE INTO meta (k, v) VALUES ('plainkey', '{\"x\":\"PLAIN-SETTING\"}')").run();
    await new Promise((r) => V.app.server.close(r));
    V.S.close();
    const { makeServer } = await import('../src/server.mjs');
    const again = makeServer({ dataDir: V.dir, env: { PLENTY_SETUP_CODE: 'ABCD-EFGH-IJKL' }, log: () => {}, timers: false, now: () => clock });
    const raw = JSON.stringify([again.store.db.prepare('SELECT name FROM people').all(), again.store.db.prepare('SELECT detail FROM log').all(), again.store.db.prepare('SELECT v FROM meta').all()]);
    assert.ok(!raw.includes('Plain Name') && !raw.includes('203.0.113.2') && !raw.includes('PLAIN-SETTING'), raw);
    assert.equal(again.store.person(V.adminId).name, 'Plain Name');
    assert.deepEqual(again.store.meta.get('plainkey'), { x: 'PLAIN-SETTING' });
    const kinds = again.store.log().map((l) => l.kind);
    assert.ok(kinds.includes('recent') && !kinds.includes('old'), 'older than 90 days: gone');
    clock += 91 * 86_400_000;
    again.store.pruneLog();
    assert.ok(!again.store.log().some((l) => l.kind === 'recent'));
    again.store.close();
  } finally {
    const { rmSync } = await import('node:fs');
    rmSync(V.dir, { recursive: true, force: true });
  }
});

// ---------------------------------------------------------------- F-09: space on the server
test('F-09: records count towards each person\'s space, a record has a size limit, and so do map regions and backups', async () => {
  const U = await startServer({ env: { PLENTY_STORAGE_PER_PERSON_GB: String(40_000 / 1024 ** 3) } });
  try {
    const bob = await joinAs(U, 'Bob09');
    const mine = (n) => `${bob.id.slice(0, 12)}.${n}`;
    assert.equal((await sync(bob, { c: 'notes', id: mine(1), data: { title: 'a', text: 'x'.repeat(20_000) } })).ok, true);
    assert.equal((await sync(bob, { c: 'notes', id: mine(2), data: { title: 'b', text: 'x'.repeat(30_000) } })).error, 'full');
    // deleting still works when full, and makes room
    const cur = (await bob.call('GET', '/api/v1/sync?c=notes&since=0')).json.changes.find((c) => c.id === mine(1));
    assert.equal((await sync(bob, { c: 'notes', id: mine(1), base: cur.rev, deleted: true })).ok, true);
    // a non-admin's map region counts too
    const map = Buffer.alloc(60_000, 1);
    const sha = createHash('sha256').update(map).digest('base64url');
    const r = await bob.call('PUT', '/api/v1/maps/Big.mwm', null, { raw: map, box: false, bodyHash: sha, headers: { 'X-Content-SHA256': sha, 'Content-Type': 'application/octet-stream' } });
    assert.equal(r.status, 507, JSON.stringify(r.json));
  } finally {
    await U.close();
  }
  // without a limit: still one record can't be huge, a person adds only so many map regions, and backups for so many apps
  const bob = await joinAs(T, 'Bob09b');
  assert.equal((await sync(bob, { c: 'todo', id: `${bob.id.slice(0, 12)}.1`, data: { title: 'x'.repeat(2.5 * 1024 * 1024) } })).error, 'too-big');
  for (let i = 0; i < 10; i++) {
    const m = Buffer.from(`region ${i}`);
    const sha = createHash('sha256').update(m).digest('base64url');
    const r = await bob.call('PUT', `/api/v1/maps/R${i}.mwm`, null, { raw: m, box: false, bodyHash: sha, headers: { 'X-Content-SHA256': sha, 'Content-Type': 'application/octet-stream' } });
    assert.equal(r.status, 200, JSON.stringify(r.json));
  }
  const m = Buffer.from('one too many');
  const sha = createHash('sha256').update(m).digest('base64url');
  const over = await bob.call('PUT', '/api/v1/maps/R10.mwm', null, { raw: m, box: false, bodyHash: sha, headers: { 'X-Content-SHA256': sha, 'Content-Type': 'application/octet-stream' } });
  assert.equal(over.status, 409);
  for (let i = 0; i < 24; i++) assert.equal((await bob.call('PUT', `/api/v1/backups?app=app${String.fromCharCode(97 + i)}x`, null, { raw: Buffer.from('b') })).status, 200);
  assert.equal((await bob.call('PUT', '/api/v1/backups?app=onemore', null, { raw: Buffer.from('b') })).status, 409);
  assert.equal((await bob.call('PUT', '/api/v1/backups?app=appax', null, { raw: Buffer.from('b') })).status, 200, 'an app it has already');
});

test('F-09: below the free-space floor the server takes nothing new, but deleting still works', async () => {
  const U = await startServer({ env: { PLENTY_MIN_FREE_MB: String(1024 ** 3) } });
  try {
    const p = await joinAs(U, 'Disk');
    const r = await p.call('POST', '/api/v1/sync', { changes: [{ c: 'notes', id: `${p.id.slice(0, 12)}.1`, data: { title: 'x' } }] });
    assert.equal(r.status, 507);
    assert.equal(r.json.error, 'disk-full');
    assert.equal((await p.call('PUT', '/api/v1/files', null, { raw: Buffer.from('x') })).status, 507);
    assert.equal((await p.call('POST', '/api/v1/sync', { changes: [{ c: 'notes', id: `${p.id.slice(0, 12)}.1`, deleted: true }] })).status, 200);
  } finally {
    await U.close();
  }
});

// ---------------------------------------------------------------- F-13: Music Assistant's token
test('F-13: an admin picks who gets Music Assistant\'s token; nobody else\'s phone gets it', async () => {
  const maFetch = async (url) => (new URL(url).host === 'ma.example:8095' ? new Response(JSON.stringify({ result: [] }), { status: 200 }) : new Response('{}', { status: 404 }));
  const U = await startServer({ fetchFn: maFetch });
  try {
    assert.equal((await U.web('PUT', '/api/v1/web/music/assistant', { url: 'http://ma.example:8095', token: 'MA-TOKEN-xyz' })).status, 200);
    const bob = await joinAs(U, 'Bob13');
    const kid = await joinAs(U, 'Kid13');
    assert.equal((await kid.call('GET', '/api/v1/music/config')).json.musicAssistant.token, 'MA-TOKEN-xyz', 'everyone, until an admin picks');
    const r = await U.web('PATCH', '/api/v1/web/music', { maAccess: { everyone: false, people: [bob.person] } });
    assert.deepEqual(r.json.musicAssistant.access, { everyone: false, people: [bob.person] });
    assert.equal((await kid.call('GET', '/api/v1/music/config')).json.musicAssistant, null);
    assert.equal((await bob.call('GET', '/api/v1/music/config')).json.musicAssistant.token, 'MA-TOKEN-xyz');
  } finally {
    await U.close();
  }
});

// ---------------------------------------------------------------- F-15: putting a backup back
test('F-15: putting back an old backup doesn\'t bring back removed phones, old passphrases or web sign-ins', async () => {
  const U = await startServer();
  const { makeServer } = await import('../src/server.mjs');
  const { restoreBackup } = await import('../src/restore.mjs');
  const dir = U.dir;
  let again = null;
  try {
    const lost = await joinAs(U, 'Lost15');
    await sync(lost, { c: 'notes', id: `${lost.id.slice(0, 12)}.1`, data: { title: 'before' } });
    const date = U.app.backups.backUp();
    // after the backup: the phone is lost and removed, and the admin changes their passphrase
    assert.equal((await U.web('DELETE', `/api/v1/web/phones/${lost.id}`)).status, 200);
    assert.equal((await U.web('POST', '/api/v1/web/passphrase', { current: PASS, passphrase: 'a brand new passphrase here' })).status, 200);
    await new Promise((r) => U.app.server.close(r));
    U.S.close();
    restoreBackup(dir, date);
    again = makeServer({ dataDir: dir, env: { PLENTY_SETUP_CODE: 'ABCD-EFGH-IJKL' }, log: () => {}, timers: false });
    await new Promise((r) => again.server.listen(0, '127.0.0.1', r));
    U.base = `http://127.0.0.1:${again.server.address().port}`;
    U.app = again;
    U.S = again.store;
    assert.equal((await lost.call('GET', '/api/v1/hello')).status, 401, 'the removed phone stays removed');
    assert.equal((await U.web('GET', '/api/v1/web/overview')).status, 401, 'web sign-ins end');
    const old = await U.req('POST', '/api/v1/web/login', { body: { name: 'Alice', passphrase: PASS }, headers: { Origin: U.base } });
    assert.equal(old.status, 401, 'the old passphrase doesn\'t come back');
    const now = await U.req('POST', '/api/v1/web/login', { body: { name: 'Alice', passphrase: 'a brand new passphrase here' }, headers: { Origin: U.base } });
    assert.equal(now.status, 200);
    // the data did come back
    assert.ok(again.store.getRecord('notes', `${lost.id.slice(0, 12)}.1`));
  } finally {
    if (again) {
      await new Promise((r) => again.server.close(r));
      again.store.close();
    }
    const { rmSync } = await import('node:fs');
    rmSync(dir, { recursive: true, force: true });
  }
});

// ---------------------------------------------------------------- F-17: fair use of what the household pays for
test('F-17: one phone can\'t use up the household\'s plant identifications, AI or calendar link checks', async () => {
  const p = await joinAs(T, 'Busy17');
  let last;
  for (let i = 0; i < 31; i++) last = await p.call('POST', '/api/v1/plants/identify', { images: [] });
  assert.equal(last.status, 429);
  for (let i = 0; i < 21; i++) last = await p.call('POST', '/api/v1/plants/ai', { prompt: 'hi' });
  assert.equal(last.status, 429);
  const cal = `${p.id.slice(0, 12)}.1`;
  await sync(p, { c: 'calendars', id: cal, data: { name: 'x' } });
  for (let i = 0; i < 11; i++) last = await p.call('POST', '/api/v1/links/refresh', { calendar: cal });
  assert.equal(last.status, 429);
  // someone else isn't held up by it
  const q = await joinAs(T, 'Calm17');
  assert.notEqual((await q.call('POST', '/api/v1/plants/identify', { images: [] })).status, 429);
});

// ---------------------------------------------------------------- F-18: the updater's token
test('F-18: the compose file\'s example update token (or a short one) never turns the Update button on', async () => {
  for (const t of ['change-me-to-a-long-random-token', 'short', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'your-token-goes-here-please-1234']) assert.equal(weakUpdateToken(t), true, t);
  assert.equal(weakUpdateToken('3f9c1a7e5b2d4c6e8a0b1d3f5e7c9a2b4d6f8e0a'), false);
  const U = await startServer({ env: { PLENTY_UPDATE_TOKEN: 'change-me-to-a-long-random-token' } });
  try {
    const r = await U.web('GET', '/api/v1/web/update');
    assert.equal(r.json.canUpdate, false);
    assert.ok(U.logs.some((l) => /PLENTY_UPDATE_TOKEN is too short or still the example/.test(l)));
  } finally {
    await U.close();
  }
});

// ---------------------------------------------------------------- F-20: downloads too big to make
test('F-20: a download too big to make in memory is refused before it\'s made', async () => {
  const U = await startServer({ env: { PLENTY_DOWNLOAD_MAX_GB: String(4096 / 1024 ** 3) } });
  try {
    const p = await joinAs(U, 'Rec20');
    const h = (await p.call('PUT', '/api/v1/files', null, { raw: randomBytes(8000) })).json.hash;
    await sync(p, { c: 'recordings', id: `${p.id.slice(0, 12)}.1`, data: { name: 'Long', file: h, ext: 'm4a' } });
    const r = await U.web('GET', '/api/v1/web/download/recordings');
    assert.equal(r.status, 413);
    assert.match(r.json.message, /PLENTY_DOWNLOAD_MAX_GB/);
    assert.equal((await U.web('GET', '/api/v1/web/download/notes')).status, 200, 'small ones still work');
  } finally {
    await U.close();
  }
});

// ---------------------------------------------------------------- I-02: web sessions
test('I-02: web sign-ins end after 14 days unused, and when two-step is turned on or after a recovery', async () => {
  let clock = Date.now();
  const U = await startServer({ now: () => clock });
  try {
    await joinAs(U, 'Alice', { person: U.adminId, app: 'connect', clock: () => clock });
    const second = (await U.req('POST', '/api/v1/web/login', { body: { name: 'Alice', passphrase: PASS }, headers: { Origin: U.base } })).headers.get('set-cookie').split(';')[0];
    const as2 = (path) => U.req('GET', path, { headers: { Cookie: second, Origin: U.base } });
    assert.equal((await as2('/api/v1/web/overview')).status, 200);
    assert.equal((await U.web('PUT', '/api/v1/web/two-step', { on: true })).status, 200);
    assert.equal((await as2('/api/v1/web/overview')).status, 401, 'signed in without two-step: signed out');
    assert.equal((await U.web('GET', '/api/v1/web/overview')).status, 200, 'the one that turned it on stays');
    clock += 15 * 86_400_000;
    assert.equal((await U.web('GET', '/api/v1/web/overview')).status, 401, '14 days unused');
    // a recovery signs everyone out
    const third = (await U.req('POST', '/api/v1/web/login', { body: { name: 'Alice', passphrase: PASS }, headers: { Origin: U.base } }));
    assert.equal(third.status, 200, JSON.stringify(third.json));
    const c3 = third.headers.get('set-cookie')?.split(';')[0];
    const code = U.app.handle.startRecovery();
    const rec = await U.req('POST', '/api/v1/recover', { body: { recoveryCode: code, name: 'Alice', passphrase: 'another long passphrase' }, headers: { Origin: U.base } });
    assert.equal(rec.status, 200, JSON.stringify(rec.json));
    if (c3) assert.equal((await U.req('GET', '/api/v1/web/overview', { headers: { Cookie: c3, Origin: U.base } })).status, 401);
  } finally {
    await U.close();
  }
});

// ---------------------------------------------------------------- I-05: Music requests
test('I-05: asking for something someone else already asked for doesn\'t say who', async () => {
  const { makeMusic } = await import('../src/music.mjs');
  let house = { name: 'Home' };
  const people = { per_a: { id: 'per_a', name: 'Ann', admin: false }, per_b: { id: 'per_b', name: 'Ben', admin: false } };
  const S = { key: randomBytes(32), house: () => house, setHouse: (h) => { house = JSON.parse(JSON.stringify(h)); }, person: (id) => people[id], people: () => Object.values(people) };
  const logs = [];
  const ok = (b) => ({ status: 200, ok: true, text: async () => JSON.stringify(b) });
  const music = makeMusic(S, { log: (...a) => logs.push(a.join(' ')), fetchFn: async () => ok([{ id: 1, path: '/m', name: 'x' }]) });
  await music.connectLidarr({ url: 'http://lidarr:8686', key: 'k', approval: true });
  await music.request('per_a', { kind: 'song', title: 'Private Song', artist: 'Someone' });
  const dup = await music.request('per_b', { kind: 'song', title: 'Private Song', artist: 'Someone' });
  assert.match(dup.message, /Already requested/);
  assert.equal(dup.who, '');
  assert.equal(dup.id, null);
  assert.ok(!logs.some((l) => l.includes('Private Song')), 'what was asked for stays out of the log');
});
