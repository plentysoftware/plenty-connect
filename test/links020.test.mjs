// 0.20.0, Plenty Calendar: calendar links anyone in the household can add (the server fetches them, everyone it's
// shared with gets the events, view only), "Share with family" from a phone, view-only links with an end date, and an
// admin's per-person "share calendar links" switch. The internet here is a stand-in (linkGet).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
// Black-box: the server is reached only over HTTP (test/blackbox).
import { startServer, joinAs, sync, webOf, recordAs } from './blackbox/lib.mjs';

const ICS = ['BEGIN:VCALENDAR', 'VERSION:2.0', 'BEGIN:VEVENT', 'UID:term1', 'DTSTART;VALUE=DATE:20270127', 'DTEND;VALUE=DATE:20270128', 'SUMMARY:Term 1 starts', 'END:VEVENT', 'END:VCALENDAR'].join('\r\n');
const asked = [];
/** The internet: calendar.example.com has calendars; nothing else answers. */
const fetchFn = async (url, opts) => {
  asked.push({ url, home: opts.home });
  if (new URL(url).hostname === 'calendar.example.com') return new Response(ICS, { status: 200, headers: { 'Content-Type': 'text/calendar' } });
  return new Response('nothing here', { status: 404 });
};

let T;
let web;
before(async () => {
  T = await startServer({ fetchFn });
  web = webOf(T);
});
after(async () => {
  await T.close();
});
const pull = async (p, c) => (await p.call('GET', `/api/v1/sync?c=${c}&since=0`)).json.changes;

test('someone who isn\'t an admin adds a link: shared with the household by default (view only), and everyone gets its events', async () => {
  const kim = await joinAs(T, 'Kim', { app: 'calendar' });
  const lou = await joinAs(T, 'Lou', { app: 'calendar' });
  const r = await kim.call('POST', '/api/v1/links', { name: 'School terms', url: 'webcal://calendar.example.com/qld.ics', color: '#112233', refresh: 'daily' });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.share, 'household:view');
  assert.equal(r.json.owner, kim.person);
  assert.equal(r.json.count, 1);
  assert.equal(asked.pop().home, false, 'fetched the way someone who isn\'t an admin may: the internet only');
  const theirs = await pull(lou, 'calendars,events');
  const cal = theirs.find((c) => c.id === r.json.id);
  assert.equal(cal.data.name, 'School terms');
  assert.equal('url' in cal.data, false, 'the address is only for its owner (and admins)');
  const ev = theirs.find((c) => c.c === 'events' && c.data.calendar === r.json.id);
  assert.equal(ev.data.title, 'Term 1 starts');
  assert.equal(ev.data.readOnly, true);
  assert.equal((await sync(lou, { c: 'events', id: ev.id, base: ev.rev, data: { ...ev.data, title: 'Mine now' } })).error, 'view-only');
  // the owner gets the address
  assert.equal((await pull(kim, 'calendars')).find((c) => c.id === r.json.id).data.url, 'webcal://calendar.example.com/qld.ics');
  // the web page's list says whose it is
  const listed = (await web('GET', '/api/v1/web/list/calendars')).json.items.find((c) => c.id === r.json.id);
  assert.equal(listed.owner, 'Kim');
});

test('only its owner changes or removes it; removing takes its events', async () => {
  const kim = await joinAs(T, 'Kit', { app: 'calendar' });
  const lou = await joinAs(T, 'Lyn', { app: 'calendar' });
  const id = (await kim.call('POST', '/api/v1/links', { name: 'Footy', url: 'https://calendar.example.com/footy.ics', share: `people:${lou.person}=edit` })).json.id;
  // shared "can edit" is made view only: its events come from the website
  assert.equal((await recordAs(kim, 'calendars', id)).share, `people:${lou.person}=view`);
  assert.equal((await lou.call('PATCH', `/api/v1/links/${id}`, { name: 'Mine' })).status, 403);
  assert.equal((await lou.call('DELETE', `/api/v1/links/${id}`)).status, 403);
  const stranger = await joinAs(T, 'Stranger', { app: 'calendar' });
  assert.equal((await stranger.call('PATCH', `/api/v1/links/${id}`, { name: 'x' })).status, 404);
  assert.equal((await kim.call('PATCH', `/api/v1/links/${id}`, { name: 'Footy fixtures', refresh: 'hourly' })).status, 200);
  assert.equal((await kim.call('PATCH', `/api/v1/links/${id}`, { refresh: 'every minute' })).status, 400);
  assert.equal((await recordAs(kim, 'calendars', id)).data.name, 'Footy fixtures');
  const d = await kim.call('DELETE', `/api/v1/links/${id}`);
  assert.equal(d.json.events, 1);
  assert.equal((await recordAs(kim, 'calendars', id)).deleted, true);
});

test('home-network addresses are refused for people who aren\'t admins (admins may add them), with plain words', async () => {
  const kim = await joinAs(T, 'Kel', { app: 'calendar' });
  for (const url of ['http://127.0.0.1:8123/cal.ics', 'http://192.168.1.5/cal.ics', 'http://nas.local/cal.ics', 'http://localhost/cal.ics', 'http://[::1]/x.ics', 'http://169.254.169.254/latest']) {
    const r = await kim.call('POST', '/api/v1/links', { name: 'Nas', url });
    assert.equal(r.status, 400, url);
    assert.equal(r.json.error, 'link-address', url);
    assert.ok(!/ECONNREFUSED|answered/.test(r.json.message));
  }
  assert.equal((await kim.call('POST', '/api/v1/links', { name: 'x', url: 'ftp://calendar.example.com/a.ics' })).json.error, 'link-url');
  // an admin may (fetched the way that may reach home)
  const admin = await joinAs(T, 'Boss', { app: 'calendar' });
  await web('PATCH', `/api/v1/web/people/${admin.person}`, { admin: true });
  await admin.call('POST', '/api/v1/links', { name: 'Home', url: 'http://calendar.example.com/home.ics', owner: 'household' });
  assert.equal(asked.pop().home, true);
});

test('20 links a person; refreshing is never faster than hourly', async () => {
  const p = await joinAs(T, 'Lots', { app: 'calendar' });
  // added one at a time over a while, as a person would (adding links is limited per person per hour)
  for (let i = 0; i < 20; i++) {
    assert.equal((await p.call('POST', '/api/v1/links', { name: `L${i}`, url: 'https://calendar.example.com/a.ics', share: 'private' })).status, 200);
    await T.advance(3_600_000);
  }
  const r = await p.call('POST', '/api/v1/links', { name: 'One more', url: 'https://calendar.example.com/b.ics' });
  assert.equal(r.status, 409);
  const q = await joinAs(T, 'Quick', { app: 'calendar' });
  assert.equal((await q.call('POST', '/api/v1/links', { name: 'Fast', url: 'https://calendar.example.com/c.ics', refresh: 'minutely' })).status, 400);
});

test('"Share with family": a link that was only on the phone goes to the server for everyone', async () => {
  const p = await joinAs(T, 'Sharer', { app: 'calendar' });
  const other = await joinAs(T, 'Family', { app: 'calendar' });
  const r = await p.call('POST', '/api/v1/links', { name: 'Bin days', url: 'https://calendar.example.com/bins.ics', share: 'household' });
  assert.equal(r.json.share, 'household:view');
  assert.ok((await pull(other, 'calendars')).some((c) => c.id === r.json.id));
});

test('view-only links: an end date, the web page makes them for household calendars, and an admin can turn sharing off for someone', async () => {
  const cal = (await web('POST', '/api/v1/web/items/calendars', { name: 'Family' })).json.id;
  const made = await web('POST', `/api/v1/web/feeds/calendars/${cal}`, { expiresDays: 7 });
  assert.equal(made.status, 200, JSON.stringify(made.json));
  assert.ok(made.json.expires > Date.now() + 6 * 86_400_000);
  assert.equal((await T.req('GET', `/api/v1/feed/${made.json.token}.ics`)).status, 200);
  assert.ok((await web('GET', '/api/v1/web/list/calendars')).json.items.find((c) => c.id === cal).feed.expires);
  assert.equal((await web('POST', `/api/v1/web/feeds/calendars/${cal}`, { expiresDays: 3 })).status, 400);
  // a new one: the old stops working
  const renewed = (await web('POST', `/api/v1/web/feeds/calendars/${cal}`, { renew: true })).json;
  assert.equal(renewed.expires, null);
  assert.equal((await T.req('GET', `/api/v1/feed/${made.json.token}.ics`)).status, 404);
  assert.equal((await web('DELETE', `/api/v1/web/feeds/calendars/${cal}`)).json.ok, true);
  assert.equal((await T.req('GET', `/api/v1/feed/${renewed.token}.ics`)).status, 404);
  // only the household's calendars on the web page
  const p = await joinAs(T, 'Feeder', { app: 'calendar' });
  const mine = `${p.id.slice(0, 12)}.c1`;
  await sync(p, { c: 'calendars', id: mine, data: { name: 'Mine' } });
  assert.equal((await web('POST', `/api/v1/web/feeds/calendars/${mine}`, {})).status, 404);
  // the person's own link, then an admin turns "share calendar links" off for them: it stops, and they can't make one
  const own = (await p.call('POST', `/api/v1/feeds/calendars/${mine}`, { expiresDays: 30 })).json;
  assert.equal((await T.req('GET', `/api/v1/feed/${own.token}.ics`)).status, 200);
  assert.equal((await web('GET', '/api/v1/web/users')).json.users.find((u) => u.id === p.person).shareLinks, true, 'on by default');
  await web('PATCH', `/api/v1/web/people/${p.person}`, { shareLinks: false });
  assert.equal((await web('GET', '/api/v1/web/users')).json.users.find((u) => u.id === p.person).shareLinks, false);
  assert.equal((await T.req('GET', `/api/v1/feed/${own.token}.ics`)).status, 404);
  const no = await p.call('POST', `/api/v1/feeds/calendars/${mine}`, {});
  assert.equal(no.status, 403);
  assert.equal(no.json.error, 'share-links-off');
  await web('PATCH', `/api/v1/web/people/${p.person}`, { shareLinks: true });
  assert.equal((await p.call('POST', `/api/v1/feeds/calendars/${mine}`, {})).status, 200);
});

test('a link\'s end date passes: it stops working by itself', async () => {
  let t = Date.now();
  const U = await startServer({ now: t, fetchFn });
  try {
    const p = await joinAs(U, 'Timed', { app: 'calendar', clock: () => t });
    const id = `${p.id.slice(0, 12)}.c1`;
    await sync(p, { c: 'calendars', id, data: { name: 'Trip' } });
    const f = (await p.call('POST', `/api/v1/feeds/calendars/${id}`, { expiresDays: 1 })).json;
    assert.equal((await U.req('GET', `/api/v1/feed/${f.token}.ics`)).status, 200);
    t += 2 * 86_400_000;
    await U.setNow(t);
    assert.equal((await U.req('GET', `/api/v1/feed/${f.token}.ics`)).status, 404);
    assert.equal((await p.call('GET', `/api/v1/feeds/calendars/${id}`)).json.token, null);
  } finally {
    await U.close();
  }
});
