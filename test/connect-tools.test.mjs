// 0.36.2, bundle 6 (the rest of Connect): the storage clean-up helper (K17), the admin's letter (K18: off and silent
// until turned on; every week, month or 3 months) and move or merge one person's data into another's (K22: duplicate
// choices, Replace everything only with the typed word, a snapshot before, and Undo). Made-up people only.
// The Rust server only (the Node server stays 0.22.0, so these are skipped under `npm test`).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync, recordAs } from './blackbox/lib.mjs';

const DAY = 86_400_000;
let T;
let has = [];
before(async () => {
  T = await startServer();
  has = (await (await joinAs(T, 'Probe Tools')).call('GET', '/api/v1/hello')).json.features ?? [];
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
const line = (s, kind) => s.lines.find((l) => l.kind === kind);

// ---------------------------------------------------------------- K22, move or merge

only('merge-people', 'merging moves things and phones, keeps the newest of what both have, and Undo puts it all back', async () => {
  const old = await joinAs(T, 'Leo Old', { app: 'contacts' });
  const leo = await joinAs(T, 'Leo Rivers', { app: 'contacts' });
  const ben = await joinAs(T, 'Ben Else', { app: 'contacts' });
  const b1 = await sync(ben, { c: 'contacts', id: 'ben-plumber', data: { name: 'Plumber (made up)' } });
  await sync(old, { c: 'contacts', id: 'old-gran', data: { name: 'Gran (made up)' } });
  await sync(old, { c: 'contacts', id: 'old-aunt', data: { name: 'Aunt (made up)' } });
  await sync(leo, { c: 'contacts', id: 'leo-aunt', data: { name: 'Aunt (made up)' } });
  await sync(leo, { c: 'contacts', id: 'leo-coach', data: { name: 'Coach (made up)' } });
  const pre = ok(await T.web('GET', `/api/v1/web/people/${old.person}/merge?into=${leo.person}`));
  assert.equal(pre.from.things, 2);
  assert.equal(pre.into.things, 2);
  assert.deepEqual(pre.duplicates.map((d) => [d.from, d.into]), [['old-aunt', 'leo-aunt']]);
  assert.equal((await T.web('GET', `/api/v1/web/people/${old.person}/merge?into=${old.person}`)).status, 400, 'two different people');
  assert.equal((await T.web('POST', `/api/v1/web/people/${old.person}/merge`, { into: leo.person, duplicates: 'some' })).status, 400);
  assert.equal((await T.web('POST', `/api/v1/web/people/${old.person}/merge`, { into: leo.person, duplicates: 'pick', picks: [] })).status, 400, 'pick each one needs every pick');
  const m = ok(await T.web('POST', `/api/v1/web/people/${old.person}/merge`, { into: leo.person, duplicates: 'target' }));
  assert.equal(m.moved, 2);
  assert.equal(m.deleted, 1, 'the target\'s Aunt is kept, the other goes to Recently deleted');
  assert.match(m.snapshot, /^merge-\d+$/, 'a snapshot is made first');
  assert.ok(m.undoUntil > (await T.now()));
  const gran = await recordAs(leo, 'contacts', 'old-gran');
  assert.equal(gran.owner, leo.person, 'moved in');
  assert.equal((await recordAs(leo, 'contacts', 'old-aunt')).deleted, true, 'the duplicate went');
  assert.equal((await recordAs(leo, 'contacts', 'leo-aunt')).data.name, 'Aunt (made up)');
  assert.equal(ok(await old.call('GET', '/api/v1/hello')).you.person.id, leo.person, 'the old phone syncs as Leo now');
  assert.equal(await recordAs(old, 'contacts', 'leo-coach').then((r) => r?.data?.name), 'Coach (made up)', 'and sees all of Leo\'s');
  // after the merge: someone else changes their own thing, and Leo changes one that moved in
  await sync(ben, { c: 'contacts', id: 'ben-plumber', base: b1.rev, data: { name: 'Plumber (made up) 2' } });
  await sync(leo, { c: 'contacts', id: 'old-gran', base: gran.rev, data: { name: 'Gran (made up) 2' } });
  const back = ok(await T.web('POST', '/api/v1/web/merge/undo'));
  assert.equal(back.back, 2);
  assert.deepEqual(back.changedSince.map((x) => [x.id, x.kept]), [['old-gran', 'change']], 'says what changed since');
  assert.equal((await recordAs(ben, 'contacts', 'ben-plumber')).data.name, 'Plumber (made up) 2', 'another person\'s change made after the merge survives Undo');
  const gran2 = await recordAs(old, 'contacts', 'old-gran');
  assert.equal(gran2.owner, old.person, 'back as it was');
  assert.equal(gran2.data.name, 'Gran (made up) 2', 'and the change made since is kept');
  assert.equal(await recordAs(old, 'contacts', 'leo-coach').then((r) => Boolean(r && !r.deleted && r.data)), false, 'Leo\'s own things go off the old phone again');
  assert.equal((await recordAs(old, 'contacts', 'old-aunt')).deleted, false, 'put back');
  assert.equal(ok(await old.call('GET', '/api/v1/hello')).you.person.id, old.person);
  assert.equal((await T.web('POST', '/api/v1/web/merge/undo')).status, 409, 'once');
});

only('merge-people', 'Replace everything needs the typed word, wipes the target first, and Undo works after an hour no more', async () => {
  const a = await joinAs(T, 'Mia Old', { app: 'contacts' });
  const b = await joinAs(T, 'Mia Rivers', { app: 'contacts' });
  await sync(a, { c: 'contacts', id: 'mia-old-1', data: { name: 'Friend one (made up)' } });
  await sync(b, { c: 'contacts', id: 'mia-new-1', data: { name: 'Friend two (made up)' } });
  assert.equal((await T.web('POST', `/api/v1/web/people/${a.person}/merge`, { into: b.person, replace: true })).status, 400, 'no typed word');
  assert.equal((await T.web('POST', `/api/v1/web/people/${a.person}/merge`, { into: b.person, replace: true, confirm: 'replace' })).status, 400, 'exactly REPLACE');
  const m = ok(await T.web('POST', `/api/v1/web/people/${a.person}/merge`, { into: b.person, replace: true, confirm: 'REPLACE' }));
  assert.equal(m.deleted, 1);
  assert.equal((await recordAs(b, 'contacts', 'mia-new-1')).deleted, true, 'wiped first, into Recently deleted');
  assert.equal((await recordAs(b, 'contacts', 'mia-old-1')).owner, b.person);
  await T.advance(61 * 60_000);
  await T.signIn();
  assert.equal((await T.web('POST', '/api/v1/web/merge/undo')).status, 409, 'Undo is for an hour');
});

// ---------------------------------------------------------------- K17, the storage clean-up helper

only('storage-tidy', 'the clean-up helper shows old phone backups and Recently deleted, and tidies each when asked', async () => {
  const one = await joinAs(T, 'Sam Room', { app: 'notes', group: 'sam0000000000001' });
  const put = await one.call('PUT', '/api/v1/backups?app=notes&name=notes-backup.zip.locked', null, { raw: Buffer.from('made-up old backup') });
  assert.equal(put.status, 200, JSON.stringify(put.json));
  const n1 = await sync(one, { c: 'contacts', id: 'sam-c1', data: { name: 'Neighbour (made up)' } });
  await sync(one, { c: 'contacts', id: 'sam-c1', base: n1.rev, deleted: true });
  await T.advance(100 * DAY);
  await T.signIn();
  const two = await joinAs(T, 'x', { person: one.person, app: 'notes', group: 'sam0000000000002' });
  const put2 = await two.call('PUT', '/api/v1/backups?app=notes&name=notes-backup.zip.locked', null, { raw: Buffer.from('made-up new backup') });
  assert.equal(put2.status, 200);
  const st = ok(await T.web('GET', `/api/v1/web/storage/people/${one.person}`));
  assert.equal(line(st, 'backups').count, 1, 'only the phone not in use');
  assert.equal(line(st, 'backups').phones, 1);
  assert.equal(line(st, 'deleted').count, 1);
  assert.ok(line(st, 'other'));
  assert.equal((await T.web('POST', `/api/v1/web/storage/people/${one.person}/tidy`, { kind: 'everything' })).status, 400);
  const tb = ok(await T.web('POST', `/api/v1/web/storage/people/${one.person}/tidy`, { kind: 'backups' }));
  assert.equal(tb.count, 1);
  const kept = async (d) => (await T.query('SELECT COUNT(*) AS n FROM phone_backups WHERE device = ?', d))[0].n;
  assert.equal(await kept(two.id), 1, 'the phone in use keeps its backup');
  assert.equal(await kept(one.id), 0, 'the old phone\'s went');
  const td = ok(await T.web('POST', `/api/v1/web/storage/people/${one.person}/tidy`, { kind: 'deleted' }));
  assert.equal(td.count, 1);
  const after = ok(await T.web('GET', `/api/v1/web/storage/people/${one.person}`));
  assert.equal(line(after, 'backups').count, 0);
  assert.equal(line(after, 'deleted').count, 0);
  assert.equal((await T.query('SELECT COUNT(*) AS n FROM versions WHERE id = ?', 'sam-c1'))[0].n, 0, 'emptied means gone');
});

// ---------------------------------------------------------------- K18, the admin's letter

only('admin-letter', 'the admin\'s letter is off and writes nothing until turned on; then one a whole period later', async () => {
  const first = ok(await T.web('GET', '/api/v1/web/letter'));
  assert.equal(first.on, false, 'off by default');
  assert.deepEqual(first.letters, []);
  assert.deepEqual(first.choices, ['week', 'month', 'quarter']);
  await T.advance(40 * DAY);
  await T.signIn();
  await T.work();
  assert.deepEqual(ok(await T.web('GET', '/api/v1/web/letter')).letters, [], 'silent while off');
  assert.equal((await T.web('PUT', '/api/v1/web/letter', { every: 'fortnight' })).status, 400);
  assert.equal((await T.web('PUT', '/api/v1/web/letter', { on: 'yes' })).status, 400);
  const on = ok(await T.web('PUT', '/api/v1/web/letter', { on: true, every: 'week' }));
  assert.equal(on.on, true);
  assert.equal(on.every, 'week');
  await T.work();
  assert.deepEqual(ok(await T.web('GET', '/api/v1/web/letter')).letters, [], 'no letter for a week it was off for');
  await T.advance(15 * DAY);
  await T.signIn();
  await T.work();
  await T.work();
  const got = ok(await T.web('GET', '/api/v1/web/letter'));
  assert.equal(got.letters.length, 1, 'one letter, once');
  assert.match(got.letters[0].title, /^Week of \d+ [A-Z][a-z]+ \d{4}$/);
  assert.ok(got.letters[0].backups);
  assert.equal(typeof got.letters[0].signIns, 'number');
  const off = ok(await T.web('PUT', '/api/v1/web/letter', { on: false }));
  assert.deepEqual(off.letters, [], 'turned off, none kept');
});
