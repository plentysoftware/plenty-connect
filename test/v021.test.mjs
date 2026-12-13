// 0.21.0: Price Tracker, which apps sync, what the web page may show, public links, and Restock inside Plenty Connect.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
// Black-box: the server is reached only over HTTP (test/blackbox); Restock's phone is Restock's own test client.
// (An old server's app list, from before 0.21.0, is in node-only.test.mjs: a migration from older data.)
import { startServer, joinAs, sync, webOf, PASS, recordAs } from './blackbox/lib.mjs';
import { V3Phone, derive } from '../vendor/restock/test/client.mjs';

let T;
let web;
before(async () => {
  T = await startServer();
  web = webOf(T);
});
after(async () => {
  await T.close();
});
/** The admin's phone (to see what phones see of the household's things). */
let adminPhone = null;
const admin = async () => (adminPhone ??= await joinAs(T, 'Alice', { person: T.adminId, app: 'notes' }));
const pull = async (p, c) => (await p.call('GET', `/api/v1/sync?c=${c}&since=0&limit=500`)).json.changes;

// ---------------------------------------------------------------- every app's settings (0.21.3)
test('settings copy: each app keeps its settings as one private record of its person; nobody else reads or writes it', async () => {
  const a = await joinAs(T, 'Setta', { app: 'todo' });
  const b = await joinAs(T, 'Setbo', { app: 'todo' });
  const h = (await a.call('GET', '/api/v1/hello?app=todo')).json;
  assert.ok(h.features.includes('settings-copy') && h.collections.includes('settings'));
  const id = `todo-${a.person}`;
  const data = { kind: 'settings', app: 'todo', changed: 7, settings: { plenty_settings: 1, Prefs: { accent: -1 } } };
  const r = await sync(a, { c: 'settings', id, base: 0, share: 'household', data }, { lastWins: true });
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal(r.share, 'private', 'forced private whatever the phone asks');
  assert.deepEqual((await pull(a, 'settings')).find((c) => c.id === id).data, data);
  assert.deepEqual(await pull(b, 'settings'), []);
  assert.equal((await sync(b, { c: 'settings', id, base: 0, data }, { lastWins: true })).error, 'taken');
  assert.ok(!(await sync(b, { c: 'settings', id: `notes-${a.person}`, base: 0, data }, { lastWins: true })).ok, 'not someone else\'s id');
});

// ---------------------------------------------------------------- Price Tracker
const thing = { kind: 'thing', id: 'u1', name: 'Laptop', links: [{ id: 'l1', url: 'https://www.example.com/x', shop: 'Shop', price: 1299, was: 1449, inStock: true, currency: 'AUD', manual: false, history: [[1765200000000, 1449], [1765300000000, 1299]] }], alerts: { below: 1250, sale: true }, archived: '', archivedAt: 0, paid: null, paidShop: '', image: 'https://example.com/p.jpg', created: 1, updated: 2 };
test('Price Tracker: a thing and its settings save and come back; always private; nobody else sees or writes them', async () => {
  const a = await joinAs(T, 'Petra', { app: 'pricetracker' });
  const b = await joinAs(T, 'Percy', { app: 'pricetracker' });
  const h = (await a.call('GET', '/api/v1/hello?app=pricetracker')).json;
  assert.ok(h.features.includes('pricetracker') && h.collections.includes('pricetracker'));
  const id = `${a.person}.t-u1`;
  const r = await sync(a, { c: 'pricetracker', id, base: 0, share: 'household', data: thing }, { lastWins: true });
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal(r.share, 'private');
  await sync(a, { c: 'pricetracker', id: `${a.person}.settings`, base: 0, share: 'private', data: { kind: 'settings', changed: 5, settings: { x: 1 } } }, { lastWins: true });
  const got = await pull(a, 'pricetracker');
  assert.deepEqual(got.find((c) => c.id === id).data, thing);
  assert.equal(got.length, 2);
  assert.deepEqual(await pull(b, 'pricetracker'), []);
  assert.equal((await sync(b, { c: 'pricetracker', id, base: 0, data: thing }, { lastWins: true })).error, 'taken');
  assert.equal((await sync(b, { c: 'pricetracker', id: `${a.person}.t-new`, base: 0, data: thing }, { lastWins: true })).error, 'taken');
  // the download is what the app restores, without the settings
  const d = (await web('GET', `/api/v1/web/download/pricetracker?person=${a.person}`)).json;
  assert.deepEqual(d, { app: 'pricetracker', version: 1, things: [thing] });
  // the web page never shows it
  assert.deepEqual((await web('GET', '/api/v1/web/list/pricetracker')).json.items, []);
  // deleting
  assert.equal((await sync(a, { c: 'pricetracker', id, base: 0, deleted: true, data: null }, { lastWins: true })).ok, true);
  const bin = (await web('GET', '/api/v1/web/deleted')).json.items.find((x) => x.id === id);
  assert.equal(bin.name, 'Private');
  assert.equal((await web('POST', '/api/v1/web/deleted/restore', { c: 'pricetracker', id })).status, 200);
});

// ---------------------------------------------------------------- app switches
test('an app that is off can say hello, but not sync; turning it on starts it; nothing is lost', async () => {
  const p = await joinAs(T, 'Wilma', { app: 'wallet' });
  const r = await sync(p, { c: 'wallet', id: `${p.id.slice(0, 12)}.1`, base: 0, data: { kind: 'card', name: 'Library' } });
  assert.equal(r.ok, true);
  const off = await web('PUT', '/api/v1/web/apps/wallet', { on: false });
  assert.equal(off.json.apps.find((a) => a.key === 'wallet').on, false);
  const no = await p.call('GET', '/api/v1/sync?c=wallet&since=0');
  assert.equal(no.status, 403);
  assert.equal(no.json.error, 'app-off');
  assert.match(no.json.message, /^Can't sync Wallet\. Your admin has turned it off on this server\. Ask them to turn it on\. Nothing on this phone is lost\.$/);
  const hi = await p.call('GET', '/api/v1/hello?app=wallet');
  assert.equal(hi.status, 200);
  assert.equal(hi.json.apps.wallet, false);
  assert.ok((await web('GET', '/api/v1/web/apps')).json.apps.find((a) => a.key === 'wallet').wanted);
  await web('PUT', '/api/v1/web/apps/wallet', { on: true });
  assert.equal((await pull(p, 'wallet')).length, 1);
  assert.equal((await web('PUT', '/api/v1/web/apps/nonsense', { on: true })).status, 404);
  assert.equal((await web('PUT', '/api/v1/web/apps/connect', { on: false })).status, 404, 'Plenty Connect is always on');
});
test('0.30.0: an app an admin turned off stays off for every phone, in the same words', async () => {
  await web('PUT', '/api/v1/web/apps/recorder', { on: false });
  const p = await joinAs(T, 'Ruby Recorder', { app: 'recorder' });
  const r = await p.call('GET', '/api/v1/sync?c=recordings&since=0');
  assert.equal(r.status, 403);
  assert.equal(r.json.error, 'app-off');
  assert.equal(r.json.message, "Can't sync Voice Recorder. Your admin has turned it off on this server. Ask them to turn it on. Nothing on this phone is lost.");
  await web('PUT', '/api/v1/web/apps/recorder', { on: true });
});
test('Talk covers Phone, Messages and Contacts; only admins switch', async () => {
  await web('PUT', '/api/v1/web/apps/talk', { on: false });
  for (const app of ['talk', 'phone', 'messages', 'contacts']) assert.equal((await (await joinAs(T, `T${app}`, { app })).call('GET', '/api/v1/sync?c=contacts&since=0')).status, 403, app);
  await web('PUT', '/api/v1/web/apps/talk', { on: true });
  const p = await joinAs(T, 'Nosy', { app: 'connect' });
  assert.equal((await p.call('PUT', '/api/v1/web/apps/talk', { on: false })).status, 403);
  assert.equal((await T.req('PUT', '/api/v1/web/apps/talk', { body: { on: false } })).status, 401);
});
test('the web page shows what is shared with everyone or by link, and nothing else', async () => {
  const p = await joinAs(T, 'Hidey', { app: 'notes' });
  const pre = `${p.id.slice(0, 12)}.`;
  const note = (id, share, extra = {}) => sync(p, { c: 'notes', id: pre + id, base: 0, share, data: { title: `Title ${id}`, path: `${id}.md`, text: 'hush', ...extra } });
  await note('priv', 'private');
  await note('some', `people:${T.adminId}=edit`);
  await note('all', 'household:view');
  const l = (await web('GET', '/api/v1/web/list/notes')).json;
  const mine = l.items.filter((x) => x.id.startsWith(pre)).map((x) => x.label);
  assert.deepEqual(mine, ['Title all']);
  assert.ok(l.private >= 2);
  assert.ok(!JSON.stringify(l).includes('Title priv') && !JSON.stringify(l).includes('Title some'));
  // a household thing shared with only some people: not even by its id
  const made = (await web('POST', '/api/v1/web/items/notes', { title: 'Surprise', text: 'party', share: `people:${p.person}=view` })).json;
  assert.equal((await web('GET', `/api/v1/web/items/notes/${made.id}`)).status, 403);
  assert.ok(!JSON.stringify((await web('GET', '/api/v1/web/list/notes')).json).includes('Surprise'));
});

test('the month view has shared calendars\' events, with repeats written out, and never a private one\'s', async () => {
  const cal = (await web('POST', '/api/v1/web/items/calendars', { name: 'Family', color: '#123456', share: 'household' })).json.id;
  const p = await joinAs(T, 'Calla', { app: 'calendar' });
  const pre = `${p.id.slice(0, 12)}.`;
  await sync(p, { c: 'calendars', id: `${pre}mine`, base: 0, data: { name: 'Mine' } });
  await sync(p, { c: 'events', id: `${pre}s`, base: 0, data: { calendar: `${pre}mine`, title: 'Secret', start: Date.UTC(2026, 11, 9), end: Date.UTC(2026, 11, 9) } });
  await sync(p, { c: 'events', id: `${pre}b`, base: 0, data: { calendar: cal, title: 'Bin night', start: Date.UTC(2026, 11, 2), end: Date.UTC(2026, 11, 2), allDay: true, repeatInterval: 7 * 86400 } });
  const q = (a, b) => web('GET', `/api/v1/web/calendar?from=${a}&to=${b}`);
  const r = (await q(Date.UTC(2026, 11, 1), Date.UTC(2027, 0, 1) - 1)).json.events;
  assert.deepEqual(r.filter((e) => e.title === 'Bin night').map((e) => new Date(e.start).getUTCDate()), [2, 9, 16, 23, 30]);
  assert.ok(!JSON.stringify(r).includes('Secret'));
  assert.equal((await q(0, 1e12)).status, 400);
});
test('repeats: months, years, counts, ends, and daylight saving (as the month view writes them out)', async () => {
  const at = (...a) => Date.UTC(...a);
  const cal = (await web('POST', '/api/v1/web/items/calendars', { name: 'Repeats', share: 'household' })).json.id;
  const p = await joinAs(T, 'Rita', { app: 'calendar' });
  let n = 0;
  /** Where an event repeats between [a] and [b], as the month view says (100 days at a time). */
  const occurrences = async (data, a, b) => {
    const title = `repeat-${++n}`;
    await sync(p, { c: 'events', id: `${p.id.slice(0, 12)}.r${n}`, base: 0, data: { calendar: cal, title, ...data } });
    const seen = new Set();
    for (let from = a; from < b; from += 100 * 86_400_000) {
      const to = Math.min(b, from + 100 * 86_400_000);
      const r = await web('GET', `/api/v1/web/calendar?from=${from}&to=${to}`);
      assert.equal(r.status, 200, JSON.stringify(r.json));
      for (const e of r.json.events) if (e.title === title) seen.add(e.start);
    }
    return [...seen].sort((x, y) => x - y);
  };
  const days = async (e, a, b) => (await occurrences(e, a, b)).map((t) => new Date(t).toISOString().slice(0, 16));
  assert.deepEqual((await days({ start: at(2026, 0, 31), allDay: true, end: at(2026, 0, 31), rrule: 'FREQ=MONTHLY' }, at(2026, 0, 1), at(2026, 4, 30))).map((d) => d.slice(5, 10)), ['01-31', '03-31']);
  assert.deepEqual((await days({ start: at(2024, 1, 29), end: at(2024, 1, 29), allDay: true, rrule: 'FREQ=YEARLY' }, at(2024, 0, 1), at(2029, 0, 1))).map((d) => d.slice(0, 4)), ['2024', '2028']);
  assert.equal((await days({ start: at(2026, 0, 1), end: at(2026, 0, 1), rrule: 'FREQ=DAILY;COUNT=3' }, at(2026, 0, 1), at(2026, 1, 1))).length, 3);
  assert.equal((await days({ start: at(2020, 0, 1), end: at(2020, 0, 1), rrule: 'FREQ=DAILY;UNTIL=20200105' }, at(2019, 11, 1), at(2020, 2, 1))).length, 5);
  assert.deepEqual((await days({ start: at(2026, 11, 7, 1), end: at(2026, 11, 7, 2), tz: 'UTC', rrule: 'FREQ=WEEKLY;BYDAY=MO,WE' }, at(2026, 11, 7), at(2026, 11, 17))).map((d) => d.slice(8, 10)), ['07', '09', '14', '16']);
  // 9 am in Sydney stays 9 am across the change (4 Oct 2026)
  const syd = await occurrences({ start: at(2026, 8, 30, 23), end: at(2026, 8, 30, 23), tz: 'Australia/Sydney', rrule: 'FREQ=WEEKLY' }, at(2026, 8, 29), at(2026, 9, 10));
  assert.deepEqual(syd.map((t) => new Date(t).getUTCHours()), [23, 22]);
  // an event with no usable start doesn't stop the month view
  assert.deepEqual(await occurrences({ start: 'not a time', rrule: 'FREQ=DAILY' }, at(2026, 0, 1), at(2026, 0, 2)), []);
});

// ---------------------------------------------------------------- public links
const open = (token, q = '') => T.req('GET', `/api/v1/public${q}`, { headers: { 'X-Plenty-Link': token } });
const change = (token, body) => T.req('POST', '/api/v1/public', { body, headers: { 'X-Plenty-Link': token, Origin: T.base } });
const tokenIn = (url) => url.split('#')[1];
test('a note\'s public link: read only by default, then read and write; off, renewed, ended', async () => {
  const id = (await web('POST', '/api/v1/web/items/notes', { title: 'House rules', text: 'Shoes off', share: 'household' })).json.id;
  const path = `/api/v1/web/public/notes/${id}`;
  assert.equal((await web('GET', path)).json.link, null);
  const l = (await web('PUT', path, { mode: 'read' })).json.link;
  assert.match(l.url, /\/link#[A-Za-z0-9_-]{32}$/);
  const t = tokenIn(l.url);
  const r = (await open(t)).json;
  assert.deepEqual([r.kind, r.name, r.text, r.write], ['note', 'House rules', 'Shoes off', false]);
  assert.ok(!JSON.stringify(r).includes('per_'), 'nobody in the household is named');
  assert.equal((await change(t, { op: 'save', text: 'Hacked', rev: r.rev })).status, 403);
  await web('PUT', path, { mode: 'write' });
  assert.equal((await change(t, { op: 'save', text: 'Shoes on', rev: r.rev })).status, 200);
  assert.equal((await change(t, { op: 'save', text: 'Old copy', rev: r.rev })).status, 409, 'never over someone else\'s');
  assert.equal((await open(t)).json.text, 'Shoes on');
  assert.equal((await (await admin()).call('GET', `/api/v1/history/notes/${id}`)).json.versions[0].data.text, 'Shoes off', 'the one before is kept');
  // off, then on again: the same link
  await web('PUT', path, { on: false });
  assert.equal((await open(t)).status, 404);
  assert.equal((await web('GET', path)).json.link.on, false);
  await web('PUT', path, { on: true });
  assert.equal((await open(t)).status, 200);
  // renewed: the old one stops, and it keeps its mode
  const l2 = (await web('PUT', path, { renew: true })).json.link;
  assert.equal(l2.mode, 'write');
  assert.equal((await open(t)).status, 404);
  assert.equal((await open(tokenIn(l2.url))).status, 200);
  // deleted: gone
  await web('DELETE', `/api/v1/web/items/notes/${id}`);
  assert.equal((await open(tokenIn(l2.url))).status, 404);
});
test('a list\'s link adds, ticks and removes only what is on that list', async () => {
  const id = (await web('POST', '/api/v1/web/items/todo', { name: 'Party', share: 'household' })).json.id;
  const other = (await web('POST', '/api/v1/web/items/todo', { name: 'Private jobs', share: 'household' })).json.id;
  await T.putRecord({ coll: 'todo', id: 'td_other', owner: 'household', share: 'household', deleted: false, data: { list: 'Private jobs', listId: other, title: 'Not yours', done: false }, by: null });
  const t = tokenIn((await web('PUT', `/api/v1/web/public/todo/${id}`, { mode: 'write' })).json.link.url);
  const add = (await change(t, { op: 'add', title: '  Bring\nice ' })).json;
  assert.ok(add.id);
  assert.equal((await open(t)).json.items[0].title, 'Bring ice');
  await change(t, { op: 'set', id: add.id, done: true });
  assert.equal((await open(t)).json.items[0].done, true);
  assert.equal((await recordAs(await admin(), 'todo', add.id)).data.listId, id, 'in the list, as To Do keeps it');
  for (const op of ['set', 'remove']) assert.equal((await change(t, { op, id: 'td_other', title: 'x' })).status, 404);
  assert.equal((await change(t, { op: 'set', id: id, title: 'x' })).status, 404, 'not the list itself');
  for (const bad of [{ op: 'add', title: ' ' }, { op: 'add', title: 'x'.repeat(301) }, { op: 'nope' }, {}]) assert.equal((await change(t, bad)).status, 400, JSON.stringify(bad));
  assert.equal((await change(t, { op: 'remove', id: add.id })).status, 200);
  assert.deepEqual((await open(t)).json.items, []);
  assert.ok((await web('GET', '/api/v1/web/deleted')).json.items.some((x) => x.id === add.id), 'can be put back');
});
test('a calendar\'s link: adds and changes events, leaves repeating ones and calendars from elsewhere alone', async () => {
  const id = (await web('POST', '/api/v1/web/items/calendars', { name: 'Roster', share: 'household' })).json.id;
  const l = (await web('PUT', `/api/v1/web/public/calendars/${id}`, { mode: 'write', expiresDays: 7 })).json.link;
  const t = tokenIn(l.url);
  assert.ok(l.subscribe.endsWith('.ics') && l.expires > Date.now());
  const q = `?from=${Date.UTC(2026, 11, 1)}&to=${Date.UTC(2026, 11, 31)}`;
  const start = Date.UTC(2026, 11, 10, 2);
  const a = (await change(t, { op: 'add', title: 'Shift', start, end: start + 3600_000 })).json;
  assert.equal((await open(t, q)).json.events[0].title, 'Shift');
  assert.equal((await change(t, { op: 'set', id: a.id, title: 'Late shift', start, end: start })).status, 200);
  assert.equal((await change(t, { op: 'add', title: 'Backwards', start, end: start - 1 })).status, 400);
  assert.equal((await change(t, { op: 'add', title: 'All day', start: Date.UTC(2026, 11, 11) + 5, allDay: true })).status, 400);
  await T.putRecord({ coll: 'events', id: 'ev_rep', owner: 'household', share: 'household', deleted: false, data: { calendar: id, title: 'Weekly', start, end: start, repeatInterval: 7 * 86400 }, by: null });
  assert.equal((await change(t, { op: 'remove', id: 'ev_rep' })).status, 409);
  assert.equal((await open(t)).status, 400, 'a window is needed');
  const sub = await T.req('GET', `/api/v1/feed/${t}.ics`);
  assert.match(sub.buf.toString(), /SUMMARY:Late shift/);
  await T.putRecord({ coll: 'calendars', id: 'cal_linkedone12', owner: 'household', share: 'household:view', deleted: false, data: { name: 'School', kind: 'link', url: 'https://secret.example/x.ics' }, by: null });
  assert.equal((await web('PUT', '/api/v1/web/public/calendars/cal_linkedone12', { mode: 'write' })).status, 409);
  const ro = tokenIn((await web('PUT', '/api/v1/web/public/calendars/cal_linkedone12', { mode: 'read' })).json.link.url);
  assert.ok(!JSON.stringify((await open(ro, q)).json).includes('secret.example'));
});
test('links: only for what can have one, only by its owner, never another page\'s, and turned off with the app', async () => {
  const p = await joinAs(T, 'Linkless', { app: 'notes' });
  const pre = `${p.id.slice(0, 12)}.`;
  await sync(p, { c: 'notes', id: `${pre}n`, base: 0, share: 'household', data: { title: 'Mine', path: 'm.md', text: 'x' } });
  assert.equal((await web('PUT', `/api/v1/web/public/notes/${pre}n`, { mode: 'read' })).status, 403, 'an admin can\'t publish someone else\'s note');
  assert.equal((await p.call('PUT', `/api/v1/public-links/notes/${pre}n`, { mode: 'read' })).status, 200);
  const listed = (await web('GET', '/api/v1/web/list/notes')).json.items.find((x) => x.id === `${pre}n`);
  assert.equal(listed.feed.on, true);
  const t = tokenIn((await p.call('GET', `/api/v1/public-links/notes/${pre}n`)).json.link.url);
  assert.equal((await T.req('POST', '/api/v1/public', { body: { op: 'save' }, headers: { 'X-Plenty-Link': t, Origin: 'https://evil.example' } })).status, 403);
  await web('PUT', '/api/v1/web/apps/notes', { on: false });
  assert.equal((await open(t)).status, 404);
  await web('PUT', '/api/v1/web/apps/notes', { on: true });
  // any admin can turn anyone's off
  assert.equal((await web('DELETE', `/api/v1/web/public/notes/${pre}n`)).json.ok, true);
  assert.equal((await open(t)).status, 404);
  await sync(p, [{ c: 'notes', id: `${pre}l`, base: 0, data: { title: 'L', path: 'l.md', text: 'sealed', locked: true } }, { c: 'notes', id: `${pre}f`, base: 0, data: { kind: 'folder', name: 'F' } }]);
  assert.equal((await p.call('PUT', `/api/v1/public-links/notes/${pre}l`, {})).status, 409);
  assert.equal((await p.call('PUT', `/api/v1/public-links/notes/${pre}f`, {})).status, 404);
  assert.equal((await web('PUT', '/api/v1/web/public/wallet/x', {})).status, 404);
  for (const bad of ['', 'x', 'a'.repeat(32), '../etc/passwd']) assert.equal((await open(bad)).status, 404);
});
test('the link page is served, has no inline code, and search engines are told to leave it alone', async () => {
  const r = await T.req('GET', '/link');
  assert.match(r.buf.toString(), /link\.js\?v=/);
  assert.match(r.headers.get('x-robots-tag'), /noindex/);
  assert.match(r.headers.get('content-security-policy'), /script-src 'self'/);
});

// ---------------------------------------------------------------- Restock
test('Restock: off until it is turned on; then a Restock phone joins and syncs at this server\'s address', async () => {
  assert.equal((await T.req('GET', '/api/v3/health')).status, 503);
  assert.equal((await web('GET', '/api/v1/web/restock')).json.on, false);
  await web('PUT', '/api/v1/web/apps/restock', { on: true });
  const h = (await T.req('GET', '/api/v3/health')).json;
  assert.deepEqual([h.ok, h.app, h.mode, h.house], [true, 'restock-server', 'v3', 'Home']);
  const c = await web('POST', '/api/v1/web/restock/api/phones', { label: 'Sarah\'s phone', admin: true });
  assert.equal(c.status, 200, JSON.stringify(c.json));
  assert.match(c.json.code, /^restock-server:3\?h=http%3A%2F%2F192\.168\.1\.20%3A8787/);
  const p = new V3Phone(T.base, { name: 'Pixel' });
  const j = await p.join(c.json.code);
  assert.equal(j.status, 200, JSON.stringify(j.body));
  assert.equal((await p.get('/api/v3/me')).body.role, 'admin');
  assert.equal((await p.get('/api/v3/files')).status, 200);
  const again = await new V3Phone(T.base).join(c.json.code);
  assert.notEqual(again.status, 200, 'a code works once');
  const { phones } = (await web('GET', '/api/v1/web/restock/api/phones')).json;
  assert.deepEqual(phones.map((x) => [x.label, x.role]), [["Sarah's phone", 'admin']]);
  // turned off: phones wait, and nothing is lost
  await web('PUT', '/api/v1/web/apps/restock', { on: false });
  assert.equal((await p.get('/api/v3/me')).status, 503);
  await web('PUT', '/api/v1/web/apps/restock', { on: true });
  assert.equal((await p.get('/api/v3/me')).status, 200);
  T.rphone = p;
});
test('Restock: its own sign-in, setup page and first password are never reachable', async () => {
  for (const [m, path] of [['POST', '/api/v3/account/login'], ['POST', '/api/v3/account/passphrase'], ['GET', '/api/v3/account/salt'], ['GET', '/api/v3/login/challenge'], ['POST', '/api/v3/login'], ['POST', '/api/v3/setup'], ['POST', '/api/v3/qrlogin'], ['POST', '/api/v3/backup'], ['POST', '/api/v3/phone-backup/x']]) {
    assert.equal((await T.req(m, path, m === 'POST' ? { body: { user: 'admin', password: 'admin' } } : {})).status, 404, path);
  }
  for (const path of ['/api/v3/phones', '/api/v3/settings', '/api/v3/data/summary', '/api/v3/homeassistant', '/api/v3/recovery', '/api/v3/files']) assert.equal((await T.req('GET', path)).status, 401, path);
  for (const tricky of ['/api/v3/%61ccount/login', '/api/v3//account/login', '/api/v3/x/../account/login']) assert.notEqual((await T.req('POST', tricky, { body: { user: 'admin', password: 'admin' } })).status, 200, tricky);
  // Plenty Connect's routes for it: admins only, and only what's on the list
  assert.equal((await T.req('GET', '/api/v1/web/restock/api/phones')).status, 401);
  for (const x of ['files', 'login', 'server/restart', 'passphrase', 'me']) assert.equal((await web('GET', `/api/v1/web/restock/api/${x}`)).status, 404, x);
  assert.equal((await web('POST', '/api/v1/web/restock/api/server/restart')).status, 404);
});
test('Restock: everything its own web page does, from this one', async () => {
  const api = (m, p, b) => web(m, `/api/v1/web/restock/api/${p}`, b);
  // phones: rename, make admin, remove (with the passphrase again)
  const code = (await api('POST', 'phones', { label: 'Old phone' })).json.code;
  const old = new V3Phone(T.base, { name: 'Old' });
  await old.join(code);
  assert.equal((await api('PATCH', `phones/${old.device}`, { label: 'Older phone' })).json.label, 'Older phone');
  assert.equal((await api('PATCH', `phones/${old.device}`, { role: 'admin' })).json.role, 'admin');
  assert.equal((await api('PATCH', `phones/${old.device}`, { role: 'user' })).json.role, 'user');
  assert.equal((await api('DELETE', `phones/${old.device}`, {})).json.error, 'connectPass');
  assert.equal((await api('DELETE', `phones/${old.device}`, { connectPass: 'wrong' })).status, 403);
  assert.equal((await api('DELETE', `phones/${old.device}`, { connectPass: PASS })).status, 200);
  assert.equal((await old.get('/api/v3/me')).status, 401);
  // settings
  assert.equal((await api('PUT', 'settings', { name: 'Our shop', timeZone: 'Australia/Brisbane', beta: true })).json.name, 'Our shop');
  assert.equal((await api('GET', 'settings')).json.timeZone, 'Australia/Brisbane');
  assert.equal((await api('PUT', 'settings', { minApp: '99.0.0' })).status, 400);
  // shop data
  const sum = (await api('GET', 'data/summary')).json;
  assert.ok(sum.kinds.prices && sum.total > 0);
  const exp = (await api('GET', 'data/export')).json;
  assert.ok(exp.tables);
  assert.deepEqual((await api('GET', 'data/export/prices?limit=10')).json.rows, []);
  assert.equal((await api('POST', 'data/delete', { kinds: ['prices'], dryRun: true })).status, 200);
  assert.equal((await api('POST', 'data/delete', { kinds: ['prices'], typed: 'DELETE' })).status, 403);
  assert.equal((await api('POST', 'data/delete', { kinds: ['prices'], connectPass: PASS })).status, 400, 'and the word');
  assert.equal((await api('POST', 'data/delete', { kinds: ['prices'], typed: 'DELETE', connectPass: PASS })).status, 200);
  assert.equal((await api('PUT', 'data/autodelete', { months: 12, typed: 'DELETE', connectPass: PASS })).json.months, 12);
  // importing: a product and a price
  const products = [{ chain: 'coles', store_product_id: '123', name: 'Milk 2L', prices: [{ date: '2026-12-01', price: 3.1 }] }];
  assert.equal((await api('POST', 'data/import/check', { products })).status, 200);
  assert.equal((await api('POST', 'data/import/start', {})).status, 403);
  const imp = (await api('POST', 'data/import/start', { connectPass: PASS })).json.import;
  assert.ok(imp);
  assert.equal((await api('POST', 'data/import/chunk', { import: imp, n: 0, products })).status, 200);
  assert.equal((await api('POST', 'data/import/finish', { import: imp })).status, 200);
  // the rest
  assert.ok(Array.isArray((await api('GET', 'activity?limit=50')).json.activity));
  assert.ok((await api('GET', 'server/log')).json.text.includes('Restock server'));
  assert.equal((await api('POST', 'recovery', { confirm: {} })).status, 403);
  assert.match((await api('POST', 'recovery', { confirm: {}, connectPass: PASS })).json.recovery, /^[A-Z2-7]{4}-/);
  assert.equal((await api('GET', 'homeassistant')).json.enabled, false);
  assert.equal((await api('PUT', 'homeassistant', { address: 'http://192.168.1.5:8123', token: 'x'.repeat(40) })).status, 200);
  assert.ok(!JSON.stringify((await api('GET', 'homeassistant')).json).includes('xxxxxxxx'), 'the token never comes back');
  // nothing of the household's shopping is on Plenty Connect's own pages
  assert.ok(!JSON.stringify((await web('GET', '/api/v1/web/restock')).json).includes('Milk'));
});
test('Restock: its passphrase, set here, is the one its admin phones use', async () => {
  const pass = 'kettle orbit lemon fence';
  const post = (b) => web('POST', '/api/v1/web/restock/passphrase', b);
  const salt = Buffer.alloc(16, 7).toString('base64url');
  assert.equal((await post({ pass: 'short', salt })).status, 400);
  assert.equal((await post({ pass, salt, auth: derive(pass, salt).auth })).status, 200);
  assert.equal((await post({ check: true, pass: 'not it at all really' })).status, 403);
  assert.equal((await post({ check: true, pass })).json.salt, salt);
  assert.equal((await post({ pass: 'another good pass phrase', salt, current: 'wrong wrong wrong' })).status, 403);
  // forgotten: the admin's own Plenty Connect passphrase resets it
  assert.equal((await post({ pass: 'brand new pass phrase', salt, reset: true })).status, 403);
  assert.equal((await post({ pass: 'brand new pass phrase', salt, reset: true, connectPass: PASS })).status, 200);
  assert.equal((await post({ check: true, pass })).status, 403);
  assert.equal((await post({ pass, salt, current: 'brand new pass phrase' })).status, 200);
  // an admin phone is given the same salt to prove it with
  const ch = await T.rphone.get('/api/v3/confirm/challenge');
  assert.ok(ch.status === 200 || ch.status === 400, JSON.stringify(ch.body));
});
let restockFile = null;
const RESTOCK_PASS = 'orbit lemon fence kettle';
test('Restock: in the nightly backup as one locked file; a Restock server\'s own backup file can be made; last night\'s copy goes back', async () => {
  const b = await web('POST', '/api/v1/web/backups');
  const f = await T.dataFile(`backups/${b.json.date}/restock.rsb`);
  assert.ok(f);
  assert.equal(f.subarray(0, 4).toString(), 'RSB3');
  // a Restock server's own backup file, made with a passphrase
  assert.equal((await web('POST', '/api/v1/web/restock/backup', { passphrase: RESTOCK_PASS })).status, 403);
  const file = await web('POST', '/api/v1/web/restock/backup', { passphrase: RESTOCK_PASS, connectPass: PASS });
  assert.equal(file.status, 200);
  restockFile = file.buf;
  // last night's copy goes back
  assert.equal((await web('POST', '/api/v1/web/restock/put-back', { date: b.json.date, connectPass: PASS })).status, 200);
  assert.equal((await T.rphone.get('/api/v3/me')).status, 200);
});
test('Restock: deleting everything leaves a new, empty one, and the rest of Plenty Connect alone', async () => {
  const before = (await web('GET', '/api/v1/web/list/notes')).json.items.length;
  assert.equal((await web('POST', '/api/v1/web/restock/api/data/delete-everything', { typed: 'DELETE EVERYTHING', connectPass: PASS })).status, 200);
  assert.deepEqual((await web('GET', '/api/v1/web/restock/api/phones')).json.phones.filter((p) => p.status === 'active'), []);
  assert.equal((await T.rphone.get('/api/v3/me')).status, 401);
  assert.equal((await web('GET', '/api/v1/web/list/notes')).json.items.length, before);
});

// The tests below start a fresh server of their own. Against one separately started server (PLENTY_TEST_URL) that
// resets it, so they come last in this file.

test('a new server starts with only what was picked', async () => {
  const U = await startServer({ setup: false });
  const s = await U.req('POST', '/api/v1/setup', { body: { setupCode: 'ABCD-EFGH-IJKL', houseName: 'Home', yourName: 'Al', passphrase: PASS, apps: ['notes', 'bogus'] }, headers: { Host: '192.168.1.20:8787' } });
  assert.equal(s.status, 200);
  U.cookie = s.headers.get('set-cookie').split(';')[0];
  const on = (await webOf(U)('GET', '/api/v1/web/apps')).json.apps.filter((a) => a.on).map((a) => a.key);
  assert.deepEqual(on, ['notes']);
  await U.close();
});

// ---------------------------------------------------------------- what the web page shows
test('links: guessing and flooding are slowed', async () => {
  const U = await startServer();
  let last;
  for (let i = 0; i < 25; i++) last = await U.req('GET', '/api/v1/public', { headers: { 'X-Plenty-Link': 'b'.repeat(32) } });
  assert.equal(last.status, 429);
  await U.close();
  const V = await startServer();
  const w = webOf(V);
  const id = (await w('POST', '/api/v1/web/items/todo', { name: 'Busy', share: 'household' })).json.id;
  const t = tokenIn((await w('PUT', `/api/v1/web/public/todo/${id}`, { mode: 'write' })).json.link.url);
  for (let i = 0; i < 61; i++) last = await V.req('POST', '/api/v1/public', { body: { op: 'add', title: `n${i}` }, headers: { 'X-Plenty-Link': t, Origin: V.base } });
  assert.equal(last.status, 429);
  await V.close();
});

test('Restock: moves in from a Restock server with its phones; a bad file changes nothing', async () => {
  assert.ok(restockFile, 'made by the backup test above');
  const U = await startServer({ env: {} });
  try {
    const w = webOf(U);
    const put = () => U.req('PUT', '/api/v1/web/restock/move', { raw: restockFile, headers: { Cookie: U.cookie, Origin: U.base, 'Content-Type': 'application/octet-stream' } });
    assert.equal((await U.req('PUT', '/api/v1/web/restock/move', { raw: restockFile })).status, 401);
    assert.equal((await put()).json.size, restockFile.length);
    assert.equal((await w('POST', '/api/v1/web/restock/move', { passphrase: 'wrong one entirely', connectPass: PASS })).json.error, 'passphrase');
    await put();
    const moved = await w('POST', '/api/v1/web/restock/move', { passphrase: RESTOCK_PASS, connectPass: PASS });
    assert.equal(moved.status, 200, JSON.stringify(moved.json));
    assert.deepEqual([moved.json.house, moved.json.phones], ['Our shop', 1]);
    // the same phone, with the keys it already has, just carries on
    T.rphone.base = U.base;
    assert.equal((await T.rphone.get('/api/v3/me')).body.role, 'admin');
    // a bad file changes nothing
    await U.putDataFile('restock-moving.rsb', Buffer.from('nonsense'));
    assert.equal((await w('POST', '/api/v1/web/restock/move', { passphrase: RESTOCK_PASS, connectPass: PASS })).status, 400);
    assert.equal((await T.rphone.get('/api/v3/me')).status, 200);
  } finally {
    T.rphone.base = T.base;
    await U.close();
  }
});
