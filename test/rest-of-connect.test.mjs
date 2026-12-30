// 0.36.2, bundle 6 ("the rest of Connect"): invite links that end after 48 hours (K13), the old devices tidy-up
// (K25: off by default; "Disconnect old ones" offered from 4 devices; Undo; no data deleted) and history on the
// server (K7: everyday things keep their versions for 30 days, and one can be put back). Made-up people only.
// The Rust server only (the Node server stays 0.22.0, so these are skipped under `npm test`).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, phoneOf, sync, recordAs } from './blackbox/lib.mjs';

const HOUR = 3_600_000;
const DAY = 24 * HOUR;
let T;
let has = [];
before(async () => {
  T = await startServer();
  has = (await (await joinAs(T, 'Probe Six')).call('GET', '/api/v1/hello')).json.features ?? [];
});
after(async () => {
  if (T) await T.close();
});
const only = (feature, name, fn) => test(name, async (t) => {
  if (!has.includes(feature)) return t.skip(`this server has no ${feature} yet (older than 0.36.2)`);
  return fn(t);
});
const ok = (r) => {
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return r.json;
};

/** A phone joins with [code] (an invite link's), as someone new called [name]. */
async function joinWith(code, name, { group } = {}) {
  const p = phoneOf(T, () => T.now());
  const r = await T.boxed('POST', '/api/v1/join', { code, name, device: { pub: p.pub, name: `${name}'s phone`, app: 'notes', version: '0.20.0', ...(group ? { group } : {}) } });
  if (r.status === 200) {
    p.id = r.json.deviceId;
    p.person = r.json.person.id;
  }
  return { p, r };
}
const links = async () => ok(await T.web('GET', '/api/v1/web/invite-links')).links;

// ---------------------------------------------------------------- K13, invite links that end

only('invite-links', 'an invite link works once, gives its role and ends in 48 hours; the list never shows its code', async () => {
  const made = ok(await T.web('POST', '/api/v1/web/invite-links', { label: 'For a new tablet', role: 'teen' }));
  assert.ok(made.code && made.url.includes(made.code), 'the link to share');
  assert.equal(made.link.status, 'waiting');
  assert.equal(made.link.role, 'teen');
  assert.equal(made.link.expires - made.link.made, 48 * HOUR, 'it ends after 48 hours');
  const listed = (await links()).find((l) => l.id === made.link.id);
  assert.equal(listed.label, 'For a new tablet');
  assert.equal(listed.hash, undefined, 'never its hash');
  assert.ok(!JSON.stringify(await links()).includes(made.code), 'never its code');
  const { p, r } = await joinWith(made.code, 'Kit Tablet');
  assert.equal(r.status, 200, JSON.stringify(r.json));
  const roles = ok(await T.web('GET', '/api/v1/web/roles'));
  assert.equal(roles.people[p.person], 'teen', 'someone new gets the link\'s role');
  const used = (await links()).find((l) => l.id === made.link.id);
  assert.deepEqual([used.status, used.usedBy, used.usedByName], ['used', p.person, 'Kit Tablet']);
  const again = await joinWith(made.code, 'Kit Again');
  assert.equal(again.r.status, 403, 'it works once');
});

only('invite-links', 'an invite link can be ended early, and one left alone ends after 48 hours', async () => {
  const a = ok(await T.web('POST', '/api/v1/web/invite-links', { label: 'Uncle (made up)' }));
  assert.equal(a.link.role, 'adult', 'Adult unless chosen');
  const ended = ok(await T.web('POST', `/api/v1/web/invite-links/${a.link.id}/end`));
  assert.equal(ended.link.status, 'ended');
  assert.equal((await joinWith(a.code, 'Tom Ended')).r.status, 403, 'an ended link stops working at once');
  assert.equal((await T.web('POST', `/api/v1/web/invite-links/${a.link.id}/end`)).status, 409, 'it ended already');
  assert.equal((await T.web('POST', '/api/v1/web/invite-links/inv_AAAAAAAA/end')).status, 404);
  const b = ok(await T.web('POST', '/api/v1/web/invite-links', {}));
  await T.advance(48 * HOUR + 60_000);
  await T.signIn();
  assert.equal((await joinWith(b.code, 'Late Joiner')).r.status, 403, 'it ran out');
  assert.equal((await links()).find((l) => l.id === b.link.id).status, 'ended');
});

only('invite-links', 'an invite link can\'t make an admin or a guest, and only admins make them', async () => {
  for (const role of ['admin', 'guest', 'boss']) {
    assert.equal((await T.web('POST', '/api/v1/web/invite-links', { role })).status, 400, role);
  }
  assert.equal((await T.web('POST', '/api/v1/web/invite-links', { label: 'x'.repeat(61) })).status, 400, 'a label of up to 60');
  const someone = await joinAs(T, 'Not Admin');
  assert.equal((await someone.call('POST', '/api/v1/web/invite-links', {})).status, 403, 'not for someone who isn\'t an admin');
  assert.equal((await T.req('GET', '/api/v1/web/invite-links')).status, 401, 'not without signing in');
});

// ---------------------------------------------------------------- K7, history on the server

only('server-history', 'history is on: a contact changed by its own phone keeps its version, and one can be put back', async () => {
  const set = ok(await T.web('GET', '/api/v1/web/history'));
  assert.equal(set.on, true, 'on by default');
  assert.equal(set.days, 30);
  assert.ok(set.kinds.includes('contacts') && !set.kinds.includes('messages'));
  const sam = await joinAs(T, 'Sam History', { app: 'contacts' });
  const one = await sync(sam, { c: 'contacts', id: 'nan1', data: { name: 'Nan (made up)', phone: '0400 000 001' } });
  await sync(sam, { c: 'contacts', id: 'nan1', base: one.rev, data: { name: 'Nan (made up)', phone: '0400 000 002' } });
  const h = ok(await sam.call('GET', '/api/v1/history/contacts/nan1'));
  assert.equal(h.versions.length, 1, 'the version before the change');
  assert.equal(h.versions[0].data.phone, '0400 000 001');
  const back = ok(await sam.call('POST', '/api/v1/history/contacts/nan1/put-back', { rev: h.versions[0].rev }));
  assert.ok(back.rev > one.rev);
  const now = await recordAs(sam, 'contacts', 'nan1');
  assert.equal(now.data.phone, '0400 000 001', 'put back');
  const after2 = ok(await sam.call('GET', '/api/v1/history/contacts/nan1'));
  assert.equal(after2.versions.length, 2, 'the one it replaced is kept too, so nothing is lost');
  assert.ok(after2.versions.some((v) => v.data.phone === '0400 000 002'));
  assert.equal((await sam.call('POST', '/api/v1/history/contacts/nan1/put-back', { rev: 0 })).status, 404, 'no such version');
  assert.equal((await sam.call('POST', '/api/v1/history/contacts/nan1/put-back', {})).status, 400);
});

only('server-history', 'only someone who can change a thing puts a version back; others don\'t even see it', async () => {
  const owner = await joinAs(T, 'Ana Owner', { app: 'todo' });
  const viewer = await joinAs(T, 'Ben Viewer', { app: 'todo' });
  const stranger = await joinAs(T, 'Cal Stranger', { app: 'todo' });
  const one = await sync(owner, { c: 'todo', id: 'list1', share: `people:${viewer.person}=view`, data: { title: 'Shopping', items: ['milk'] } });
  await sync(owner, { c: 'todo', id: 'list1', base: one.rev, share: `people:${viewer.person}=view`, data: { title: 'Shopping', items: ['milk', 'bread'] } });
  const h = ok(await viewer.call('GET', '/api/v1/history/todo/list1'));
  assert.equal(h.versions.length, 1);
  assert.equal((await viewer.call('POST', '/api/v1/history/todo/list1/put-back', { rev: h.versions[0].rev })).status, 403, 'view only');
  assert.equal((await stranger.call('POST', '/api/v1/history/todo/list1/put-back', { rev: h.versions[0].rev })).status, 404, 'not theirs to see');
});

only('server-history', 'deleting someone for good takes their things\' server versions too; a deleted thing\'s go after 30 days', async () => {
  const gus = await joinAs(T, 'Gus Gone', { app: 'contacts' });
  const one = await sync(gus, { c: 'contacts', id: 'gus1', data: { name: 'Friend (made up)' } });
  await sync(gus, { c: 'contacts', id: 'gus1', base: one.rev, data: { name: 'Friend (made up) 2' } });
  assert.equal(ok(await gus.call('GET', '/api/v1/history/contacts/gus1')).versions.length, 1);
  const kept = async (id) => (await T.query('SELECT COUNT(*) AS n FROM versions WHERE coll = ? AND id = ?', 'contacts', id))[0].n;
  assert.equal(await kept('gus1'), 1);
  ok(await T.web('DELETE', `/api/v1/web/people/${gus.person}`));
  ok(await T.web('DELETE', `/api/v1/web/people/${gus.person}?now=1`));
  assert.equal(await kept('gus1'), 0, 'deleted for good: no versions left on the server');
});

only('server-history', 'with history off only notes keep versions; versions go after 30 days', async () => {
  ok(await T.web('PUT', '/api/v1/web/history', { on: false }));
  assert.equal(ok(await T.web('GET', '/api/v1/web/history')).on, false);
  assert.equal((await T.web('PUT', '/api/v1/web/history', { on: 'yes' })).status, 400);
  const pat = await joinAs(T, 'Pat Off', { app: 'contacts' });
  const one = await sync(pat, { c: 'contacts', id: 'aunt1', data: { name: 'Aunt (made up)' } });
  await sync(pat, { c: 'contacts', id: 'aunt1', base: one.rev, data: { name: 'Aunty (made up)' } });
  assert.equal(ok(await pat.call('GET', '/api/v1/history/contacts/aunt1')).versions.length, 0, 'off: none kept');
  const n = await sync(pat, { c: 'notes', id: 'pn1', data: { path: 'Pat.md', text: 'one' } });
  await sync(pat, { c: 'notes', id: 'pn1', base: n.rev, data: { path: 'Pat.md', text: 'two' } });
  assert.equal(ok(await pat.call('GET', '/api/v1/history/notes/pn1')).versions.length, 1, 'notes always keep theirs');
  ok(await T.web('PUT', '/api/v1/web/history', { on: true }));
  const two = await recordAs(pat, 'contacts', 'aunt1');
  await sync(pat, { c: 'contacts', id: 'aunt1', base: two.rev, data: { name: 'Auntie (made up)' } });
  assert.equal(ok(await pat.call('GET', '/api/v1/history/contacts/aunt1')).versions.length, 1, 'on again');
  await sync(pat, { c: 'contacts', id: 'aunt2', data: { name: 'Uncle (made up)' } });
  const u = await recordAs(pat, 'contacts', 'aunt2');
  await sync(pat, { c: 'contacts', id: 'aunt2', base: u.rev, deleted: true });
  const count = async (id) => (await T.query('SELECT COUNT(*) AS n FROM versions WHERE coll = ? AND id = ?', 'contacts', id))[0].n;
  assert.equal(await count('aunt2'), 1, 'a deleted thing keeps its copy for Recently deleted');
  await T.advance(31 * DAY);
  await T.tidy();
  assert.equal(ok(await pat.call('GET', '/api/v1/history/contacts/aunt1')).versions.length, 0, 'gone after 30 days');
  assert.equal(await count('aunt2'), 0, 'and a deleted thing\'s copy too');
  await T.signIn();
});

// ---------------------------------------------------------------- deleted for good (an emptied bin)

only('delete-forget', 'forgetting a deleted thing leaves no copy or version on the server; someone else\'s gets 403', async () => {
  const fay = await joinAs(T, 'Fay Forget', { app: 'contacts' });
  const gil = await joinAs(T, 'Gil Other', { app: 'contacts' });
  const one = await sync(fay, { c: 'contacts', id: 'fay1', data: { name: 'Plumber (made up)' } });
  const two = await sync(fay, { c: 'contacts', id: 'fay1', base: one.rev, data: { name: 'Plumber (made up) 2' } });
  await sync(fay, { c: 'contacts', id: 'fay1', base: two.rev, deleted: true });
  await sync(fay, { c: 'contacts', id: 'fay2', data: { name: 'Still here (made up)' } });
  const versions = async (id) => (await T.query('SELECT COUNT(*) AS n FROM versions WHERE coll = ? AND id = ?', 'contacts', id))[0].n;
  const copy = async (id) => (await T.query('SELECT COUNT(*) AS n FROM records WHERE coll = ? AND id = ? AND data IS NOT NULL', 'contacts', id))[0].n;
  assert.ok(await versions('fay1') >= 2, 'its kept copy and its version');
  assert.ok(ok(await fay.call('GET', '/api/v1/mine/deleted')).items.some((x) => x.id === 'fay1'));
  assert.equal((await gil.call('POST', '/api/v1/mine/deleted/forget', { c: 'contacts', id: 'fay1' })).status, 403, 'someone else\'s');
  assert.equal((await fay.call('POST', '/api/v1/mine/deleted/forget', { c: 'contacts', id: 'fay2' })).status, 409, 'not deleted');
  assert.equal((await fay.call('POST', '/api/v1/mine/deleted/forget', {})).status, 400);
  const f = ok(await fay.call('POST', '/api/v1/mine/deleted/forget', { items: [{ c: 'contacts', id: 'fay1' }] }));
  assert.equal(f.forgotten, 1);
  assert.equal(await versions('fay1'), 0, 'no versions');
  assert.equal(await copy('fay1'), 0, 'no copy');
  assert.ok(!ok(await fay.call('GET', '/api/v1/mine/deleted')).items.some((x) => x.id === 'fay1'), 'gone from Recently deleted');
  assert.equal((await fay.call('POST', '/api/v1/mine/deleted/restore', { c: 'contacts', id: 'fay1' })).status, 404, 'nothing to put back');
  assert.equal(await copy('fay2'), 1, 'the rest stays');
});

// ---------------------------------------------------------------- K25, the old devices tidy-up

only('device-tidy', 'the tidy-up is off, asks from 4 devices, and only takes days from 30 to 730', async () => {
  const set = ok(await T.web('GET', '/api/v1/web/device-tidy'));
  assert.deepEqual([set.quietOff, set.quietDays, set.askMany, set.many], [false, 90, true, 4]);
  assert.ok(set.devices >= 1 && set.people >= 1);
  for (const quietDays of [7, 731, 'ninety']) {
    assert.equal((await T.web('PUT', '/api/v1/web/device-tidy', { quietDays })).status, 400, String(quietDays));
  }
  assert.equal((await T.web('PUT', '/api/v1/web/device-tidy', { quietOff: 'on' })).status, 400);
  assert.equal(ok(await T.web('PUT', '/api/v1/web/device-tidy', { quietDays: 120 })).quietDays, 120);
  assert.equal(ok(await T.web('PUT', '/api/v1/web/device-tidy', { quietDays: 90 })).quietOff, false, 'what isn\'t sent stays');
});

only('device-tidy', 'Disconnect old ones keeps the most recent, deletes no data, and Undo brings them back', async () => {
  const first = await joinAs(T, 'Leo Many', { app: 'notes', group: 'leo0000000000001' });
  const second = await joinAs(T, 'x', { person: first.person, app: 'notes', group: 'leo0000000000002' });
  const second2 = await joinAs(T, 'x', { person: first.person, app: 'todo', group: 'leo0000000000002' });
  const third = await joinAs(T, 'x', { person: first.person, app: 'notes', group: 'leo0000000000003' });
  const n = await sync(first, { c: 'notes', id: 'leo1', data: { path: 'Leo.md', text: 'kept' } });
  assert.ok(n.ok);
  await T.advance(100 * DAY);
  await T.signIn();
  const newest = await joinAs(T, 'x', { person: first.person, app: 'notes', group: 'leo0000000000004' });
  const mine = ok(await T.web('GET', `/api/v1/web/people/${first.person}/devices`));
  assert.equal(mine.phones.length, 4, 'one device per phone, however many apps are on it');
  assert.equal(mine.ask, true, 'from 4 devices');
  assert.equal(mine.quiet, 3);
  assert.equal(mine.phones[0].mostRecent, true);
  assert.equal(mine.phones.find((x) => x.apps.length === 2).quiet, true);
  const done = ok(await T.web('POST', `/api/v1/web/people/${first.person}/devices/disconnect`, { keep: 'recent' }));
  assert.equal(done.disconnected, 3);
  for (const p of [first, second, second2, third]) {
    assert.equal((await p.call('GET', '/api/v1/hello')).status, 401, 'signed out of Plenty Connect');
  }
  assert.equal((await newest.call('GET', '/api/v1/hello')).status, 200, 'the most recent stays');
  assert.equal((await recordAs(newest, 'notes', 'leo1')).data.text, 'kept', 'no data is deleted');
  const back = ok(await T.web('POST', '/api/v1/web/devices/undo'));
  assert.equal(back.back, 4, 'every app on the three phones');
  assert.equal((await first.call('GET', '/api/v1/hello')).status, 200, 'back as it was');
  assert.equal((await T.web('POST', '/api/v1/web/devices/undo')).status, 409, 'once');
  const pick = ok(await T.web('POST', `/api/v1/web/people/${first.person}/devices/disconnect`, { phones: [mine.phones.find((x) => x.apps.length === 2).key] }));
  assert.equal(pick.disconnected, 1, 'Pick each one');
  assert.equal((await second2.call('GET', '/api/v1/hello')).status, 401);
  assert.equal((await first.call('GET', '/api/v1/hello')).status, 200);
  assert.equal((await T.web('POST', `/api/v1/web/people/${first.person}/devices/disconnect`, { phones: ['dev_notTheirs0'] })).status, 400);
  assert.equal((await T.web('POST', `/api/v1/web/people/${first.person}/devices/disconnect`, { phones: [] })).status, 400);
  assert.equal((await T.web('POST', `/api/v1/web/people/${first.person}/devices/disconnect`, {})).status, 400);
});

only('device-tidy', 'Delete their data too is unticked unless sent; ticked, the old phones\' backups go and the rest stay', async () => {
  const one = await joinAs(T, 'Mia Backups', { app: 'notes', group: 'mia0000000000001' });
  const two = await joinAs(T, 'x', { person: one.person, app: 'notes', group: 'mia0000000000002' });
  const backup = async (p, text) => {
    const r = await p.call('PUT', '/api/v1/backups?app=notes&name=notes-backup.zip.locked', null, { raw: Buffer.from(text) });
    assert.equal(r.status, 200, JSON.stringify(r.json));
  };
  await backup(one, 'made-up backup one');
  await T.advance(DAY);
  await backup(two, 'made-up backup two');
  const count = async () => (await T.query('SELECT COUNT(*) AS n FROM phone_backups'))[0].n;
  const before = await count();
  assert.equal((await T.web('POST', `/api/v1/web/people/${one.person}/devices/disconnect`, { keep: 'recent', deleteData: 'yes' })).status, 400);
  ok(await T.web('POST', `/api/v1/web/people/${one.person}/devices/disconnect`, { keep: 'recent' }));
  assert.equal(await count(), before, 'unticked: no backup deleted');
  ok(await T.web('POST', '/api/v1/web/devices/undo'));
  ok(await T.web('POST', `/api/v1/web/people/${one.person}/devices/disconnect`, { keep: 'recent', deleteData: true }));
  assert.equal(await count(), before - 1, 'ticked: the old phone\'s backup goes');
  assert.equal((await two.call('GET', '/api/v1/backups')).status, 200, 'the most recent stays');
  assert.equal((await one.call('GET', '/api/v1/hello')).status, 401);
});

only('device-tidy', 'nothing is disconnected by itself while it\'s off; once on, a quiet device goes in the night', async () => {
  const quiet = await joinAs(T, 'Mia Quiet', { app: 'notes', group: 'mia0000000000001' });
  await T.advance(91 * DAY);
  await T.signIn();
  const busy = await joinAs(T, 'Noa Busy', { app: 'notes', group: 'noa0000000000001' });
  await T.tidy();
  // (asked on the web page: a call from the quiet phone itself would make it in touch again)
  const still = ok(await T.web('GET', `/api/v1/web/people/${quiet.person}/devices`));
  assert.deepEqual(still.phones.map((x) => x.quiet), [true], 'off by default: nothing goes');
  const set = ok(await T.web('PUT', '/api/v1/web/device-tidy', { quietOff: true }));
  assert.equal(set.quietOff, true);
  await T.advance(DAY);
  await T.signIn();
  assert.equal((await busy.call('GET', '/api/v1/hello')).status, 200);
  await T.tidy();
  assert.deepEqual(ok(await T.web('GET', `/api/v1/web/people/${quiet.person}/devices`)).phones, [], 'quiet for over 90 days: disconnected');
  assert.equal((await quiet.call('GET', '/api/v1/hello')).status, 401);
  assert.equal((await busy.call('GET', '/api/v1/hello')).status, 200, 'in touch: stays');
  ok(await T.web('PUT', '/api/v1/web/device-tidy', { quietOff: false }));
});
