import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
// Black-box: the server is reached only over HTTP (test/blackbox).
// Plenty Connect 0.32.0 for Little Joey: its collection and app entry, a child's records following the child's
// share, the log-only level (daycare on their own phone, Declan's answer of 16 December 2026), and the family live
// channel (POST /api/v1/live, a long poll).
import { startServer, joinAs, sync, recordAs } from './blackbox/lib.mjs';

let T, declan, sarah, daycare, dad;
let child;
const idOf = (p, n) => `${p.id.slice(0, 12)}.${n}`;
const entry = (by, extra = {}) => ({ kind: 'entry', childId: child, type: 'nappy', start: 1797000000000, by, wet: 'normal', ...extra });

before(async () => {
  T = await startServer({ env: { PLENTY_REQUIRE_ENCRYPTION: '0', PLENTY_LIVE_HOLD_MS: '400' } });
  const sarahId = (await T.web('POST', '/api/v1/web/people', { name: 'Sarah' })).json.person.id;
  const careId = (await T.web('POST', '/api/v1/web/people', { name: 'Daycare' })).json.person.id;
  const dadId = (await T.web('POST', '/api/v1/web/people', { name: 'Dad' })).json.person.id;
  declan = await joinAs(T, 'Declan', { person: T.adminId, app: 'littlejoey' });
  sarah = await joinAs(T, 'Sarah', { person: sarahId, app: 'littlejoey' });
  daycare = await joinAs(T, 'Daycare', { person: careId, app: 'littlejoey' });
  dad = await joinAs(T, 'Dad', { person: dadId, app: 'littlejoey' });
  child = idOf(declan, 'bub');
  const r = await sync(declan, { c: 'littlejoey', id: child, base: 0, share: `people:${sarah.person}=edit,${daycare.person}=log`, data: { kind: 'child', name: 'Bub', status: 'born' } });
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal(r.share, `people:${sarah.person}=edit,${daycare.person}=log`, 'log only is kept as it was written');
});
after(async () => {
  await T.close();
});

test('hello lists the collection, the live channel and log only', async () => {
  const hi = await declan.call('GET', '/api/v1/hello?app=littlejoey&version=0.1.0');
  assert.equal(hi.status, 200);
  assert.ok(hi.json.collections.includes('littlejoey'));
  assert.ok(hi.json.features.includes('live'));
  assert.ok(hi.json.features.includes('log-only'));
  assert.equal(hi.json.apps?.littlejoey, true, 'switched on by its first sync');
});

test("a child's entries follow the child's share and belong to its parent", async () => {
  const id = idOf(sarah, 'e1');
  const r = await sync(sarah, { c: 'littlejoey', id, base: 0, data: entry(sarah.person) });
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal(r.owner, declan.person);
  assert.equal(r.share, `people:${sarah.person}=edit,${daycare.person}=log`);
  assert.ok(await recordAs(daycare, 'littlejoey', id), 'daycare sees the child\'s entries');
  assert.ok(await recordAs(daycare, 'littlejoey', child), 'and the child');
  assert.equal(await recordAs(dad, 'littlejoey', id), null, 'someone it isn\'t shared with sees nothing');
});

test('log only adds as themselves, changes and deletes only what they logged', async () => {
  const mine = idOf(daycare, 'd1');
  let r = await sync(daycare, { c: 'littlejoey', id: mine, base: 0, data: entry(daycare.person, { note: 'Daycare' }) });
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal(r.owner, declan.person);
  const fake = idOf(daycare, 'd2');
  r = await sync(daycare, { c: 'littlejoey', id: fake, base: 0, data: entry(sarah.person) });
  assert.equal(r.error, 'view-only', 'never as someone else');
  // their own: changed, then deleted
  const cur = await recordAs(daycare, 'littlejoey', mine);
  r = await sync(daycare, { c: 'littlejoey', id: mine, base: cur.rev, data: entry(daycare.person, { wet: 'heavy' }) });
  assert.equal(r.ok, true, JSON.stringify(r));
  r = await sync(daycare, { c: 'littlejoey', id: mine, base: r.rev, deleted: true });
  assert.equal(r.ok, true, JSON.stringify(r));
  // Sarah's: neither
  const hers = await recordAs(daycare, 'littlejoey', idOf(sarah, 'e1'));
  r = await sync(daycare, { c: 'littlejoey', id: hers.id, base: hers.rev, data: entry(daycare.person) });
  assert.equal(r.error, 'view-only');
  r = await sync(daycare, { c: 'littlejoey', id: hers.id, base: hers.rev, deleted: true });
  assert.equal(r.error, 'view-only');
  // nor the child, nor who looks after them
  const c = await recordAs(daycare, 'littlejoey', child);
  r = await sync(daycare, { c: 'littlejoey', id: child, base: c.rev, data: { kind: 'child', name: 'Renamed' } });
  assert.equal(r.error, 'view-only');
  r = await sync(daycare, { c: 'littlejoey', id: child, base: c.rev, share: 'private', data: c.data });
  assert.ok(r.error, 'can\'t take the share');
  // Sarah (can edit) still can change Sarah's and the daycare's entries
  const again = idOf(daycare, 'd3');
  await sync(daycare, { c: 'littlejoey', id: again, base: 0, data: entry(daycare.person) });
  const theirs = await recordAs(sarah, 'littlejoey', again);
  r = await sync(sarah, { c: 'littlejoey', id: again, base: theirs.rev, data: entry(daycare.person, { dirty: true }) });
  assert.equal(r.ok, true, JSON.stringify(r));
});

test('the live channel answers at once with news, after its hold without, and when something changes', async () => {
  // from the start: news at once
  let r = await sarah.call('POST', '/api/v1/live', { since: 0, c: ['littlejoey'] });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.deepEqual(r.json.changed, ['littlejoey']);
  const cursor = r.json.cursor;
  assert.ok(Number.isInteger(cursor) && cursor > 0);
  // nothing new: answered empty after the hold
  const t0 = Date.now();
  r = await sarah.call('POST', '/api/v1/live', { since: cursor, c: ['littlejoey'] });
  assert.equal(r.status, 200);
  assert.deepEqual(r.json.changed, []);
  assert.ok(Date.now() - t0 >= 300, 'it waited');
  // waiting, then Declan logs and asks for a hand: Sarah hears both
  const waiting = sarah.call('POST', '/api/v1/live', { since: cursor, c: ['littlejoey'] });
  await new Promise((ok) => setTimeout(ok, 50));
  await sync(declan, { c: 'littlejoey', id: idOf(declan, 'n1'), base: 0, share: `people:${sarah.person}=edit`, data: { kind: 'nudge', from: declan.person, fromName: 'Declan', to: [sarah.person], at: 1797000000000 } });
  r = await waiting;
  assert.equal(r.status, 200);
  assert.deepEqual(r.json.changed, ['littlejoey']);
  assert.equal(r.json.nudges.length, 1);
  assert.equal(r.json.nudges[0].data.fromName, 'Declan');
  assert.ok(r.json.cursor > cursor);
  // a change Dad can't see doesn't wake him
  const dadCursor = (await dad.call('POST', '/api/v1/live', { since: 0, c: ['littlejoey'] })).json.cursor;
  const dadWait = dad.call('POST', '/api/v1/live', { since: dadCursor, c: ['littlejoey'] });
  await sync(sarah, { c: 'littlejoey', id: idOf(sarah, 'e9'), base: 0, data: entry(sarah.person) });
  r = await dadWait;
  assert.deepEqual(r.json.changed, []);
  // asking for nothing known is refused in plain words
  r = await sarah.call('POST', '/api/v1/live', { since: 0, c: ['nonsense'] });
  assert.equal(r.status, 400);
  r = await sarah.call('POST', '/api/v1/live', { since: -1, c: ['littlejoey'] });
  assert.equal(r.status, 400);
});

test("deleting a child takes its entries to Recently deleted with it", async () => {
  const kid = idOf(declan, 'twin');
  await sync(declan, { c: 'littlejoey', id: kid, base: 0, data: { kind: 'child', name: 'Sam' } });
  const e = idOf(declan, 'twin-e');
  await sync(declan, { c: 'littlejoey', id: e, base: 0, data: { kind: 'entry', childId: kid, type: 'sleep', start: 1, by: declan.person } });
  const c = await recordAs(declan, 'littlejoey', kid);
  const r = await sync(declan, { c: 'littlejoey', id: kid, base: c.rev, deleted: true });
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal((await recordAs(declan, 'littlejoey', e)).deleted, true);
});
