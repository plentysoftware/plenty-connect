// 0.36.2, bundle 6 (the rest of Connect), round 6: CalDAV and CardDAV, built in and off (K2). Other calendar and
// contacts apps sign in with an app password each person makes for themselves, and reach exactly what that person's
// phones reach, through the same checks as a phone's sync. Made-up people only.
// The Rust server only (the Node server stays 0.22.0, so these are skipped under `npm test`).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, phoneOf, sync, recordAs } from './blackbox/lib.mjs';

const DAY = 86_400_000;
let T;
let has = [];
let alice;
let sam;
before(async () => {
  T = await startServer();
  alice = await joinAs(T, 'x', { person: T.adminId, app: 'calendar' });
  has = (await alice.call('GET', '/api/v1/hello')).json.features ?? [];
  if (!has.includes('dav')) return;
  sam = await joinAs(T, 'Sam Rivers', { app: 'calendar' });
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!has.includes('dav')) return t.skip('this server has no CalDAV or CardDAV yet (older than 0.36.2)');
  return fn(t);
});
const ok = (r) => {
  assert.ok(r.status >= 200 && r.status < 300, `${r.status} ${JSON.stringify(r.json)}`);
  return r.json;
};
const allOk = (results) => assert.ok(results.every((x) => x.ok), JSON.stringify(results));
const basic = (user, password) => `Basic ${Buffer.from(`${user}:${password}`).toString('base64')}`;
/** A request as another app sends it, signed in with an app password. */
const dav = (method, path, auth, { body, headers = {} } = {}) =>
  T.req(method, path, { raw: body, headers: { ...(auth ? { Authorization: auth } : {}), ...(body ? { 'Content-Type': 'application/xml; charset=utf-8' } : {}), ...headers } });
const text = (r) => r.buf.toString('utf8');
const PROPFIND = '<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:" xmlns:cs="http://calendarserver.org/ns/"><d:prop><d:resourcetype/><d:displayname/><cs:getctag/><d:getetag/></d:prop></d:propfind>';

let alicePw;
let samPw;

only('off until an admin turns it on: nothing answers, and no one can make an app password', async () => {
  const st = ok(await T.web('GET', '/api/v1/web/dav'));
  assert.equal(st.on, false, 'off by default');
  assert.equal((await dav('PROPFIND', '/dav/', null)).status, 404);
  assert.equal((await dav('GET', '/.well-known/caldav', null)).status, 404);
  const mine = ok(await alice.call('GET', '/api/v1/mine/dav'));
  assert.equal(mine.on, false);
  assert.deepEqual(mine.passwords, []);
  assert.equal((await alice.call('POST', '/api/v1/mine/dav/passwords', { label: 'Thunderbird' })).status, 409);
  // only an admin turns it on, and only with true or false
  assert.equal((await sam.call('PUT', '/api/v1/web/dav', { on: true })).status, 403);
  assert.equal((await T.web('PUT', '/api/v1/web/dav', { on: 'yes' })).status, 400);
  assert.equal(ok(await T.web('PUT', '/api/v1/web/dav', { on: true })).on, true);
  assert.equal((await T.query("SELECT COUNT(*) AS n FROM log WHERE kind = 'dav-changed'"))[0].n, 1);
});

only('each person makes their own app passwords, shown once; a guest has none', async () => {
  assert.equal((await alice.call('POST', '/api/v1/mine/dav/passwords', { label: '' })).status, 400);
  assert.equal((await alice.call('POST', '/api/v1/mine/dav/passwords', { label: 'x'.repeat(61) })).status, 400);
  const made = ok(await alice.call('POST', '/api/v1/mine/dav/passwords', { label: 'Thunderbird' }));
  assert.match(made.password, /^[a-z2-9]{4}(-[a-z2-9]{4}){5}$/);
  assert.equal(made.user, alice.person);
  alicePw = made.password;
  const list = ok(await alice.call('GET', '/api/v1/mine/dav'));
  assert.equal(list.on, true);
  assert.equal(list.user, alice.person);
  assert.equal(list.passwords.length, 1);
  assert.equal(list.passwords[0].label, 'Thunderbird');
  assert.equal(list.passwords[0].password, undefined, 'never shown again');
  assert.equal(list.passwords[0].hash, undefined);
  const kept = JSON.stringify(await T.query("SELECT v FROM meta WHERE k = 'dav-passwords'"));
  assert.ok(!kept.includes(alicePw), 'only its hash is kept (sealed as all settings are)');
  assert.deepEqual(ok(await sam.call('GET', '/api/v1/mine/dav')).passwords, [], "Sam doesn't see Alice's");
  samPw = ok(await sam.call('POST', '/api/v1/mine/dav/passwords', { label: 'GNOME Calendar' })).password;
  // a guest can't
  allOk(await sync(alice, [{ c: 'calendars', id: 'dav_guestcal', share: 'private', data: { name: 'Visit (made up)', kind: 'own' } }]));
  const g = ok(await T.web('POST', '/api/v1/web/guests', { name: 'Visiting Kim', ends: (await T.now()) + 3 * DAY, sees: [{ c: 'calendars', id: 'dav_guestcal', right: 'view' }] }));
  const kim = phoneOf(T, () => T.now());
  const j = await T.boxed('POST', '/api/v1/join', { code: g.code, name: 'ignored', device: { pub: kim.pub, name: "Kim's phone", app: 'calendar', version: '0.20.0' } });
  assert.equal(j.status, 200, JSON.stringify(j.json));
  kim.id = j.json.deviceId;
  kim.person = j.json.person.id;
  assert.equal((await kim.call('POST', '/api/v1/mine/dav/passwords', { label: 'Kim' })).status, 403);
});

only('signing in: the right person with their own password, or nothing; from away only over https', async () => {
  const none = await dav('PROPFIND', '/dav/', null, { body: PROPFIND, headers: { Depth: '0' } });
  assert.equal(none.status, 401);
  assert.match(none.headers.get('www-authenticate') ?? '', /^Basic realm="Plenty Connect"/);
  assert.equal((await dav('PROPFIND', '/dav/', basic(alice.person, 'abcd-efgh-jkmn-pqrs-tuvw-xyz2'), { body: PROPFIND })).status, 401, 'a made-up password');
  assert.equal((await dav('PROPFIND', '/dav/', basic(sam.person, alicePw), { body: PROPFIND })).status, 401, "Alice's password isn't Sam's");
  const me = await dav('PROPFIND', '/dav/', basic(alice.person, alicePw), { body: '<d:propfind xmlns:d="DAV:"><d:prop><d:current-user-principal/></d:prop></d:propfind>', headers: { Depth: '0' } });
  assert.equal(me.status, 207, text(me));
  assert.ok(text(me).includes(`<d:current-user-principal><d:href>/dav/principals/${alice.person}/</d:href>`), text(me));
  // the user name may also be the person's name; capitals in the password don't matter
  assert.equal((await dav('PROPFIND', '/dav/', basic('sam rivers', samPw.toUpperCase()), { body: PROPFIND })).status, 207);
  // from away (through a proxy), plain http is refused
  const away = await dav('PROPFIND', '/dav/', basic(alice.person, alicePw), { body: PROPFIND, headers: { 'X-Forwarded-For': '203.0.113.9' } });
  assert.equal(away.status, 403);
  // someone else's part of the tree
  assert.equal((await dav('PROPFIND', `/dav/calendars/${sam.person}/`, basic(alice.person, alicePw), { body: PROPFIND, headers: { Depth: '1' } })).status, 403);
  // OPTIONS says what it can do; the well-known addresses lead to the start
  const opt = await dav('OPTIONS', '/dav/', null);
  assert.equal(opt.status, 200);
  assert.match(opt.headers.get('dav') ?? '', /calendar-access/);
  const wk = await fetch(`${T.base}/.well-known/carddav`, { redirect: 'manual' });
  assert.equal(wk.status, 301);
  assert.equal(wk.headers.get('location'), '/dav/');
});

only('calendars: what the person sees, events read and written through the same checks as a phone', async () => {
  const share = `people:${sam.person}=edit`;
  allOk(await sync(alice, [
    { c: 'calendars', id: 'dav_home', share: 'private', data: { name: 'Home (made up)', kind: 'own' } },
    { c: 'calendars', id: 'dav_shared', share, data: { name: 'Family (made up)', kind: 'own' } },
    { c: 'calendars', id: 'dav_view', share: `people:${sam.person}=view`, data: { name: 'Look only (made up)', kind: 'own' } },
    { c: 'events', id: 'ev_dav1', share: 'private', data: { calendar: 'dav_home', title: 'Bins out', start: 1767225600000, end: 1767229200000, colour: 'blue' } },
  ]));
  const a = basic(alice.person, alicePw);
  const home = await dav('PROPFIND', `/dav/calendars/${alice.person}/`, a, { body: PROPFIND, headers: { Depth: '1' } });
  assert.equal(home.status, 207);
  assert.match(text(home), /<d:displayname>Home \(made up\)<\/d:displayname>/);
  assert.match(text(home), /<cal:calendar\/>/);
  // Sam sees only the ones shared with him
  const s = basic(sam.person, samPw);
  const samHome = text(await dav('PROPFIND', `/dav/calendars/${sam.person}/`, s, { body: PROPFIND, headers: { Depth: '1' } }));
  assert.match(samHome, /Family \(made up\)/);
  assert.doesNotMatch(samHome, /Home \(made up\)/);
  // an event reads as a calendar file
  const ev = await dav('GET', `/dav/calendars/${alice.person}/dav_home/ev_dav1.ics`, a);
  assert.equal(ev.status, 200);
  assert.match(text(ev), /SUMMARY:Bins out/);
  const etag = ev.headers.get('etag');
  assert.match(etag, /^"\d+"$/);
  assert.equal((await dav('GET', `/dav/calendars/${sam.person}/dav_home/ev_dav1.ics`, s)).status, 404, "Sam can't reach Alice's own calendar");
  // a multiget gives the asked-for event with its data
  const mg = await dav('REPORT', `/dav/calendars/${alice.person}/dav_home/`, a, {
    body: `<c:calendar-multiget xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:getetag/><c:calendar-data/></d:prop><d:href>/dav/calendars/${alice.person}/dav_home/ev_dav1.ics</d:href><d:href>/dav/calendars/${alice.person}/dav_home/nope.ics</d:href></c:calendar-multiget>`,
    headers: { Depth: '1' },
  });
  assert.equal(mg.status, 207);
  assert.match(text(mg), /SUMMARY:Bins out/);
  assert.match(text(mg), /404 Not Found/);
  // changing it: the fields another app knows change, Plenty's own stay; an old ETag is refused
  const changed = 'BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:ev_dav1@plenty\r\nDTSTART:20260101T010000Z\r\nDTEND:20260101T020000Z\r\nSUMMARY:Bins out (both)\r\nLOCATION:Kerb\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n';
  const put = await dav('PUT', `/dav/calendars/${alice.person}/dav_home/ev_dav1.ics`, a, { body: changed, headers: { 'If-Match': etag, 'Content-Type': 'text/calendar' } });
  assert.equal(put.status, 204, text(put));
  const after1 = await recordAs(alice, 'events', 'ev_dav1');
  assert.equal(after1.data.title, 'Bins out (both)');
  assert.equal(after1.data.location, 'Kerb');
  assert.equal(after1.data.colour, 'blue', "Plenty's own fields stay");
  assert.equal(after1.data.start, Date.UTC(2026, 0, 1, 1));
  assert.equal((await dav('PUT', `/dav/calendars/${alice.person}/dav_home/ev_dav1.ics`, a, { body: changed, headers: { 'If-Match': etag } })).status, 412, 'an old version');
  // a new event from Sam's app in the calendar he may change: it's Alice's, shared as the calendar is
  const made = await dav('PUT', `/dav/calendars/${sam.person}/dav_shared/abc-123.ics`, s, {
    body: 'BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:abc-123@gnome\r\nDTSTART;VALUE=DATE:20260105\r\nDTEND;VALUE=DATE:20260106\r\nSUMMARY:Picnic\r\nRRULE:FREQ=YEARLY\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n',
    headers: { 'If-None-Match': '*' },
  });
  assert.equal(made.status, 201, text(made));
  const picnic = await recordAs(alice, 'events', 'abc-123');
  assert.equal(picnic.owner, alice.person, "it's in Alice's calendar, so it's hers");
  assert.equal(picnic.share, share);
  assert.equal(picnic.data.allDay, true);
  assert.equal(picnic.data.rrule, 'FREQ=YEARLY');
  assert.match(text(await dav('GET', `/dav/calendars/${sam.person}/dav_shared/abc-123.ics`, s)), /UID:abc-123@gnome/, 'its own UID comes back');
  // Sam can't write into Alice's own calendar (he can't see it), and view-only is view-only
  assert.equal((await dav('PUT', `/dav/calendars/${sam.person}/dav_home/x1.ics`, s, { body: changed })).status, 404);
  assert.equal((await dav('PUT', `/dav/calendars/${sam.person}/dav_view/x2.ics`, s, { body: changed })).status, 403);
  // what isn't one event is refused
  assert.equal((await dav('PUT', `/dav/calendars/${alice.person}/dav_home/x3.ics`, a, { body: 'hello' })).status, 400);
  // deleting
  const cur = (await dav('GET', `/dav/calendars/${alice.person}/dav_home/ev_dav1.ics`, a)).headers.get('etag');
  assert.equal((await dav('DELETE', `/dav/calendars/${alice.person}/dav_home/ev_dav1.ics`, a, { headers: { 'If-Match': cur } })).status, 204);
  assert.equal((await recordAs(alice, 'events', 'ev_dav1')).deleted, true);
  // the log never carries what's in an event, or a password
  const log = JSON.stringify(await T.query('SELECT * FROM log'));
  assert.ok(!log.includes('Picnic') && !log.includes(alicePw) && !log.includes(samPw));
});

only('contacts: one address book of what the person sees; vCards in and out', async () => {
  const a = basic(alice.person, alicePw);
  allOk(await sync(alice, [
    { c: 'contacts', id: 'ct_gran', share: 'private', data: { name: { display: 'Gran Rivers', given: 'Gran', family: 'Rivers' }, phones: [{ number: '0400 000 001', type: 'cell' }], favourite: true } },
  ]));
  const book = await dav('PROPFIND', `/dav/contacts/${alice.person}/`, a, { body: PROPFIND, headers: { Depth: '1' } });
  assert.equal(book.status, 207);
  assert.match(text(book), /<card:addressbook\/>/);
  const list = text(await dav('PROPFIND', `/dav/contacts/${alice.person}/all/`, a, { body: PROPFIND, headers: { Depth: '1' } }));
  assert.match(list, /ct_gran\.vcf/);
  const card = await dav('GET', `/dav/contacts/${alice.person}/all/ct_gran.vcf`, a);
  assert.equal(card.status, 200);
  assert.match(text(card), /FN:Gran Rivers/);
  const put = await dav('PUT', `/dav/contacts/${alice.person}/all/ct_gran.vcf`, a, {
    body: 'BEGIN:VCARD\r\nVERSION:3.0\r\nUID:ct_gran\r\nFN:Gran Rivers\r\nN:Rivers;Gran;;;\r\nTEL;TYPE=CELL:0400 000 002\r\nEMAIL;TYPE=HOME:gran@example.com\r\nEND:VCARD\r\n',
    headers: { 'If-Match': card.headers.get('etag'), 'Content-Type': 'text/vcard' },
  });
  assert.equal(put.status, 204, text(put));
  const after1 = await recordAs(alice, 'contacts', 'ct_gran');
  assert.equal(after1.data.phones[0].number, '0400 000 002');
  assert.equal(after1.data.emails[0].address, 'gran@example.com');
  assert.equal(after1.data.favourite, true, "Plenty's own fields stay");
  // Sam doesn't see Alice's private contact, and can't take its name
  const s = basic(sam.person, samPw);
  assert.equal((await dav('GET', `/dav/contacts/${sam.person}/all/ct_gran.vcf`, s)).status, 404);
  const q = await dav('REPORT', `/dav/contacts/${sam.person}/all/`, s, { body: '<card:addressbook-query xmlns:d="DAV:" xmlns:card="urn:ietf:params:xml:ns:carddav"><d:prop><d:getetag/><card:address-data/></d:prop></card:addressbook-query>' });
  assert.equal(q.status, 207);
  assert.doesNotMatch(text(q), /Gran/);
  assert.equal((await dav('PUT', `/dav/contacts/${sam.person}/all/ct_gran.vcf`, s, { body: 'BEGIN:VCARD\r\nFN:Not Gran\r\nEND:VCARD\r\n' })).status, 409);
  assert.equal((await recordAs(alice, 'contacts', 'ct_gran')).data.name.display, 'Gran Rivers');
});

only('removing a password, Safety reset, or turning it off stops other apps at once', async () => {
  const id = ok(await sam.call('GET', '/api/v1/mine/dav')).passwords[0].id;
  assert.equal((await alice.call('DELETE', `/api/v1/mine/dav/passwords/${id}`)).status, 404, "Alice can't remove Sam's");
  assert.equal(ok(await sam.call('DELETE', `/api/v1/mine/dav/passwords/${id}`)).ok, true);
  assert.equal((await dav('PROPFIND', '/dav/', basic(sam.person, samPw), { body: PROPFIND })).status, 401);
  // turning it off: nothing answers; on again, Alice's password still works
  ok(await T.web('PUT', '/api/v1/web/dav', { on: false }));
  assert.equal((await dav('PROPFIND', '/dav/', basic(alice.person, alicePw), { body: PROPFIND })).status, 404);
  ok(await T.web('PUT', '/api/v1/web/dav', { on: true }));
  assert.equal((await dav('PROPFIND', '/dav/', basic(alice.person, alicePw), { body: PROPFIND })).status, 207);
  // Sam's Safety reset signs out his other apps too
  const again = ok(await sam.call('POST', '/api/v1/mine/dav/passwords', { label: 'Phone contacts' })).password;
  assert.equal((await dav('PROPFIND', '/dav/', basic(sam.person, again), { body: PROPFIND })).status, 207);
  const reset = ok(await sam.call('POST', '/api/v1/mine/safety-reset', { sharing: false, phones: true }));
  assert.equal(reset.otherApps, 1);
  assert.equal((await dav('PROPFIND', '/dav/', basic(sam.person, again), { body: PROPFIND })).status, 401);
});

only('wrong passwords from one address are slowed down', async () => {
  let last = 0;
  for (let i = 0; i < 21; i += 1) {
    last = (await dav('PROPFIND', '/dav/', basic(alice.person, `wrong-${i}`), { body: PROPFIND })).status;
  }
  assert.equal(last, 429);
  assert.equal((await dav('PROPFIND', '/dav/', basic(alice.person, alicePw), { body: PROPFIND })).status, 429, 'even the right one waits');
  await T.advance(11 * 60_000);
  assert.equal((await dav('PROPFIND', '/dav/', basic(alice.person, alicePw), { body: PROPFIND })).status, 207, "it's over after 10 minutes");
});
