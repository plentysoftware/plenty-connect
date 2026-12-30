// 0.36.2 (K14): guests with an end date. A guest never sees household shares: only their own things and what's on
// their allow list ({ c, id, right }), checked by record id. A calendar on it covers its events (later ones too), a
// list its items. View only refuses every write. Only someone who can change a thing gives it. Once the end date
// passes, every request is refused and the list is deleted. A guest sees only some people, and takes no part in
// household messages. Made-up people only.
// The Rust server only (the Node server stays 0.22.0, so these are skipped under `npm test`).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, phoneOf, sync, recordAs } from './blackbox/lib.mjs';

const DAY = 86_400_000;
let T;
let on = false;
let alice;
let ben;
let priya;
let guestId;
let ends;
before(async () => {
  T = await startServer();
  alice = await joinAs(T, 'x', { person: T.adminId, app: 'calendar' });
  on = ((await alice.call('GET', '/api/v1/hello')).json.features ?? []).includes('guests');
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!on) return t.skip('this server has no guests yet (older than 0.36.2)');
  return fn(t);
});
const ok = (r) => {
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return r.json;
};
const sees = async (p, c, id) => {
  const r = await recordAs(p, c, id);
  return Boolean(r && !r.deleted && r.data);
};

only('an admin adds a guest with an end date and what she sees; she is a guest, with only that', async () => {
  // the household's things (all made up)
  const fam = await sync(alice, { c: 'calendars', id: 'famcal', share: 'household', data: { name: 'Family calendar' } });
  assert.ok(fam.ok, JSON.stringify(fam));
  await sync(alice, { c: 'events', id: 'ev-swim', data: { title: 'Swimming', calendar: 'famcal' } });
  await sync(alice, { c: 'calendars', id: 'workcal', share: 'household', data: { name: 'Work' } });
  await sync(alice, { c: 'events', id: 'ev-meet', data: { title: 'Meeting', calendar: 'workcal' } });
  await sync(alice, { c: 'events', id: 'ev-party', data: { title: 'Party', calendar: 'workcal' } });
  await sync(alice, { c: 'todo', id: 'shop', share: 'household', data: { title: 'Shopping' } });
  await sync(alice, { c: 'todo', id: 'shop-milk', data: { title: 'Milk', listId: 'shop' } });
  await sync(alice, { c: 'notes', id: 'house-note', share: 'household', data: { path: 'House.md', text: 'Bins on Tuesday' } });
  ben = await joinAs(T, 'Ben Adult', { app: 'notes' });
  ends = (await T.now()) + 3 * DAY;
  const made = ok(await T.web('POST', '/api/v1/web/guests', {
    name: 'Priya Guest',
    ends,
    sees: [{ c: 'calendars', id: 'famcal', right: 'view' }, { c: 'todo', id: 'shop', right: 'edit' }],
  }));
  guestId = made.guest.id;
  assert.equal(made.guest.ends, ends);
  assert.deepEqual(made.guest.sees.map((x) => [x.c, x.id, x.right]), [['calendars', 'famcal', 'view'], ['todo', 'shop', 'edit']]);
  assert.equal(made.guest.sees[0].label, 'Family calendar');
  priya = phoneOf(T, () => T.now());
  const j = await T.boxed('POST', '/api/v1/join', { code: made.code, name: 'ignored', device: { pub: priya.pub, name: 'Priya\'s phone', app: 'calendar', version: '0.20.0' } });
  assert.equal(j.status, 200, JSON.stringify(j.json));
  priya.id = j.json.deviceId;
  priya.person = j.json.person.id;
  assert.equal(priya.person, guestId);
  const hi = ok(await priya.call('GET', '/api/v1/hello'));
  assert.equal(hi.you.role, 'guest');
  assert.deepEqual(hi.people.map((p) => p.id).sort(), [T.adminId, guestId].sort(), 'only herself and who made her a guest (also the owner)');
  assert.equal(ok(await T.web('GET', '/api/v1/web/roles')).people[guestId], 'guest');
});

only('a guest never sees household shares: only what she was given, a calendar with its events', async () => {
  assert.equal(await sees(priya, 'calendars', 'famcal'), true);
  assert.equal(await sees(priya, 'events', 'ev-swim'), true, 'an event on a ticked calendar');
  assert.equal(await sees(priya, 'calendars', 'workcal'), false, 'an unticked household calendar');
  assert.equal(await sees(priya, 'events', 'ev-meet'), false, 'an event on an unticked household calendar');
  assert.equal(await sees(priya, 'notes', 'house-note'), false, 'a household note');
  assert.equal(await sees(priya, 'todo', 'shop-milk'), true, 'a ticked list\'s items');
  await sync(alice, { c: 'events', id: 'ev-later', data: { title: 'Added later', calendar: 'famcal' } });
  assert.equal(await sees(priya, 'events', 'ev-later'), true, 'events added later too');
  assert.equal(await sees(ben, 'notes', 'house-note'), true, 'everyone else still sees household shares');
  const tot = ok(await priya.call('GET', '/api/v1/sync?c=events&since=0&limit=500&totals=1'));
  assert.equal(tot.totals.events, 2, 'the totals count only what she sees');
  assert.equal((await priya.call('GET', '/api/v1/history/events/ev-meet')).status, 404, 'no history of what she can\'t see');
  assert.equal((await priya.call('GET', '/api/v1/history/events/ev-swim')).status, 200);
});

only('a Wallet card can be given too (the New guest page offers calendars, lists and Wallet cards)', async () => {
  await sync(alice, { c: 'wallet', id: 'wifi-card', share: 'household', data: { name: 'Wi-Fi (made up)' } });
  await sync(alice, { c: 'wallet', id: 'other-card', share: 'household', data: { name: 'Library card (made up)' } });
  assert.equal(await sees(priya, 'wallet', 'wifi-card'), false, 'not before it is given');
  ok(await alice.call('POST', `/api/v1/guests/${guestId}/sees`, { c: 'wallet', id: 'wifi-card', right: 'view' }));
  assert.equal(await sees(priya, 'wallet', 'wifi-card'), true, 'the ticked card');
  assert.equal(await sees(priya, 'wallet', 'other-card'), false, 'an unticked household card');
  const card = await recordAs(priya, 'wallet', 'wifi-card');
  const r = await sync(priya, { c: 'wallet', id: 'wifi-card', base: card.rev, data: { name: 'Changed' } });
  assert.ok(r.error, 'View only: no writes');
});

only('View only refuses writes; Can change lets her change and add to the list', async () => {
  const ev = await recordAs(priya, 'events', 'ev-swim');
  const w = await sync(priya, { c: 'events', id: 'ev-swim', base: ev.rev, data: { title: 'Changed', calendar: 'famcal' } });
  assert.notEqual(w.ok, true, JSON.stringify(w));
  const add = await sync(priya, { c: 'events', id: 'ev-new', data: { title: 'Mine?', calendar: 'famcal' } });
  assert.equal(add.error, 'view-only', 'nothing added to a View only calendar');
  const milk = await recordAs(priya, 'todo', 'shop-milk');
  const ch = await sync(priya, { c: 'todo', id: 'shop-milk', base: milk.rev, data: { title: 'Milk (2)', listId: 'shop' } });
  assert.equal(ch.ok, true, JSON.stringify(ch));
  const bread = await sync(priya, { c: 'todo', id: 'shop-bread', data: { title: 'Bread', listId: 'shop' } });
  assert.equal(bread.ok, true, JSON.stringify(bread));
  assert.equal((await recordAs(alice, 'todo', 'shop-bread')).data.title, 'Bread', 'the list\'s owner sees it');
  const meet = await recordAs(alice, 'events', 'ev-meet');
  const sneak = await sync(priya, { c: 'events', id: 'ev-meet', base: meet.rev, data: { title: 'x', calendar: 'workcal' } });
  assert.notEqual(sneak.ok, true, 'not a household thing she wasn\'t given');
});

only('only someone who can change a thing gives it; named on one event she can\'t see the rest of that calendar', async () => {
  await sync(alice, { c: 'calendars', id: 'viewcal', share: 'household:view', data: { name: 'School' } });
  const r = await ben.call('POST', `/api/v1/guests/${guestId}/sees`, { c: 'calendars', id: 'viewcal', right: 'view' });
  assert.equal(r.status, 403, 'Ben can only view it');
  const bens = await sync(ben, { c: 'notes', id: 'ben-private', data: { path: 'Ben.md', text: 'mine' } });
  assert.ok(bens.ok);
  const a = await T.web('POST', '/api/v1/web/guests', { name: 'Other Guest', ends: (await T.now()) + 2 * DAY, sees: [{ c: 'notes', id: 'ben-private', right: 'view' }] });
  assert.equal(a.status, 403, 'not even an admin gives what isn\'t theirs to change');
  assert.equal((await T.web('POST', '/api/v1/web/guests', { name: 'Late Guest', ends: (await T.now()) + 400 * DAY })).status, 400, 'up to a year');
  assert.equal((await T.web('POST', '/api/v1/web/guests', { name: 'Past Guest', ends: (await T.now()) - DAY })).status, 400);
  ok(await alice.call('POST', `/api/v1/guests/${guestId}/sees`, { c: 'events', id: 'ev-party', right: 'view' }));
  assert.equal(await sees(priya, 'events', 'ev-party'), true, 'the one event');
  assert.equal(await sees(priya, 'events', 'ev-meet'), false, 'not the rest of its calendar');
  assert.equal(await sees(priya, 'calendars', 'workcal'), false);
  assert.equal((await alice.call('POST', `/api/v1/guests/${guestId}/sees`, { c: 'events', id: 'ev-party', right: 'owner' })).status, 400);
});

only('the owner sees the guests on a thing and takes one back; her phone hears it went', async () => {
  const list = ok(await alice.call('GET', '/api/v1/guests/on?c=calendars&id=famcal'));
  assert.deepEqual(list.guests.map((g) => [g.id, g.name, g.right, g.ends]), [[guestId, 'Priya Guest', 'view', ends]]);
  assert.equal((await ben.call('GET', '/api/v1/guests/on?c=calendars&id=viewcal')).status, 403, 'not for someone who can\'t change it');
  const before = ok(await priya.call('GET', '/api/v1/sync?c=calendars&since=0&limit=500')).until;
  const t = ok(await alice.call('DELETE', `/api/v1/guests/${guestId}/sees?c=calendars&id=famcal`));
  assert.equal(t.taken, 1);
  const after2 = ok(await priya.call('GET', `/api/v1/sync?c=calendars&since=${before}&limit=500`));
  const gone = after2.changes.find((x) => x.id === 'famcal');
  assert.equal(gone?.gone, 'unshared', 'her phone takes it off');
  assert.equal(await sees(priya, 'events', 'ev-swim'), false, 'nor its events');
  assert.equal((await alice.call('GET', '/api/v1/guests/on?c=calendars&id=famcal')).json.guests.length, 0);
});

only('a guest can\'t ring or ask, can\'t be made an admin or given another role, and sees only some people', async () => {
  const m = await priya.call('POST', '/api/v1/household-messages', { kind: 'ok-ask', to: T.adminId });
  assert.equal(m.status, 403);
  const toHer = await ben.call('POST', '/api/v1/household-messages', { kind: 'ok-ask', to: guestId });
  assert.equal(toHer.status, 400, 'nobody asks a guest either');
  assert.equal((await T.web('PUT', `/api/v1/web/people/${guestId}/role`, { role: 'adult' })).status, 409);
  const people = ok(await priya.call('GET', '/api/v1/people')).people.map((p) => p.id);
  assert.ok(!people.includes(ben.person), 'not Ben, who gave her nothing');
  assert.ok(people.includes(T.adminId));
  assert.equal((await priya.call('GET', `/api/v1/people/${ben.person}/photo`)).status, 404);
  const g = ok(await T.web('GET', '/api/v1/web/guests')).guests.find((x) => x.id === guestId);
  assert.equal(g.ended, false);
});

only('once her end date passes she has no access, and her list is gone', async () => {
  await T.advance(3 * DAY + 60_000);
  const r = await priya.call('GET', '/api/v1/hello');
  assert.equal(r.status, 401);
  // refused as an ended guest; or, if the server's own every-minute work got there first, as a removed phone
  assert.ok(['guest-ended', 'removed'].includes(r.json.error), JSON.stringify(r.json));
  assert.equal((await priya.call('GET', '/api/v1/sync?c=todo&since=0&limit=500')).status, 401, 'no reads');
  const w = await priya.call('POST', '/api/v1/sync', { changes: [{ c: 'todo', id: 'shop-late', data: { title: 'x', listId: 'shop' } }] });
  assert.equal(w.status, 401, 'no writes');
  await T.work();
  await T.signIn();
  const g = ok(await T.web('GET', '/api/v1/web/guests')).guests.find((x) => x.id === guestId);
  assert.equal(g.ended, true);
  assert.deepEqual(g.sees, [], 'the list is deleted');
  assert.ok(g.gone, 'she is in People\'s bin');
  assert.equal((await alice.call('POST', `/api/v1/guests/${guestId}/sees`, { c: 'todo', id: 'shop', right: 'view' })).status, 409, 'nothing more can be given');
  assert.equal((await priya.call('GET', '/api/v1/hello')).status, 401);
});
