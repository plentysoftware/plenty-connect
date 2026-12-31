// 0.36.0 (ENG-10): the mass-delete brake. A phone that deletes more than half of one kind of a person's things at
// once (50 or more) is stopped on the server and the person is asked first; nothing is deleted while it waits. Keep
// them refuses the deletes, Go ahead lets them through, and an admin can bring back everything one person's phones
// deleted, from the server's copies. Made-up people and notes only.
// The Rust server only (the Node server stays 0.22.0, so these are skipped under `npm test`).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync, recordAs } from './blackbox/lib.mjs';

let T;
let on = false;
before(async () => {
  T = await startServer();
  on = ((await (await joinAs(T, 'Probe')).call('GET', '/api/v1/hello')).json.features ?? []).includes('delete-brake');
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!on) return t.skip('this server has no delete brake yet (the Node server stays 0.22.0)');
  return fn(t);
});

const ids = (p, tag, n) => Array.from({ length: n }, (_, i) => `${p.id.slice(0, 12)}.${tag}${i}`);
// each thing's rev as the phone last saw it (a delete names it, as the apps do)
const revs = new Map();
const make = async (p, list) => {
  const r = await sync(p, list.map((id) => ({ c: 'notes', id, data: { title: 'Bin night', text: 'made-up' } })));
  assert.ok(r.every((x) => x.ok), JSON.stringify(r.find((x) => !x.ok)));
  for (const x of r) revs.set(x.id, x.rev);
};
const drop = (p, list) => sync(p, list.map((id) => ({ c: 'notes', id, base: revs.get(id), deleted: true })));

only('a few deletes go through as before', async () => {
  const p = await joinAs(T, 'Nell');
  const list = ids(p, 'f', 10);
  await make(p, list);
  const r = await drop(p, list);
  assert.ok(r.every((x) => x.ok), JSON.stringify(r));
  assert.equal((await recordAs(p, 'notes', list[0])).deleted, true);
});

only('deleting most of a kind at once waits; Keep them keeps every one', async () => {
  const p = await joinAs(T, 'Oli');
  const list = ids(p, 'k', 60);
  await make(p, list);
  const r = await drop(p, list);
  assert.ok(r.every((x) => x.error === 'held'), JSON.stringify(r[0]));
  assert.match(r[0].message, /wants to delete 60 of 60 notes/);
  assert.equal((await recordAs(p, 'notes', list[0])).deleted, false, 'nothing deleted while it waits');
  const { json: mine } = await p.call('GET', '/api/v1/mine/deletes/held');
  assert.equal(mine.held.length, 1);
  assert.equal(mine.held[0].count, 60);
  const someoneElse = await joinAs(T, 'Pip');
  const notTheirs = await someoneElse.call('POST', `/api/v1/mine/deletes/held/${mine.held[0].id}`, { go: true });
  assert.equal(notTheirs.status, 404, 'only the person (or an admin) answers');
  const kept = await p.call('POST', `/api/v1/mine/deletes/held/${mine.held[0].id}`, { go: false });
  assert.equal(kept.json.state, 'kept');
  const again = await drop(p, list);
  assert.ok(again.every((x) => x.error === 'kept'), JSON.stringify(again[0]));
  assert.equal((await recordAs(p, 'notes', list[59])).deleted, false);
});

only('Go ahead lets the deletes through, and an admin can bring them all back', async () => {
  const p = await joinAs(T, 'Quin');
  const list = ids(p, 'g', 60);
  await make(p, list);
  assert.equal((await drop(p, list))[0].error, 'held');
  const web = await T.web('GET', '/api/v1/web/deletes/held');
  const hold = web.json.held.find((x) => x.person === p.person);
  assert.ok(hold, 'admins see it');
  assert.equal(hold.personName, 'Quin');
  assert.equal((await T.web('POST', `/api/v1/web/deletes/held/${hold.id}`, { go: true })).json.state, 'allowed');
  const r = await drop(p, list);
  assert.ok(r.every((x) => x.ok), JSON.stringify(r.find((x) => !x.ok)));
  assert.equal((await recordAs(p, 'notes', list[0])).deleted, true);
  const back = await T.web('POST', '/api/v1/web/deleted/bring-back', { person: p.person, since: 1 });
  assert.equal(back.status, 200, JSON.stringify(back.json));
  assert.equal(back.json.back, 60);
  assert.equal((await recordAs(p, 'notes', list[0])).deleted, false, 'back on the phone too');
  const bad = await T.web('POST', '/api/v1/web/deleted/bring-back', { person: p.person });
  assert.equal(bad.status, 400);
});

only('admins pick the limits from the choices given', async () => {
  const now = await T.web('GET', '/api/v1/web/delete-brake');
  assert.deepEqual([now.json.min, now.json.share], [50, 50], 'more than half of 50 or more, unless changed');
  assert.equal((await T.web('PUT', '/api/v1/web/delete-brake', { min: 7, share: 50 })).status, 400);
  assert.equal((await T.web('PUT', '/api/v1/web/delete-brake', { min: 20, share: 50 })).status, 200);
  const p = await joinAs(T, 'Rae');
  // 0.36.4: hello sends the admin's limits, so the phone's own brake stops where the server's does
  const told = (await p.call('GET', '/api/v1/hello')).json.limits.brake;
  assert.deepEqual(told, { min: 20, share: 50, windowMinutes: 60 }, JSON.stringify(told));
  const list = ids(p, 'l', 25);
  await make(p, list);
  assert.equal((await drop(p, list))[0].error, 'held', '25 of 25 stops at the lower limit');
  assert.equal((await T.web('PUT', '/api/v1/web/delete-brake', { min: 50, share: 50 })).status, 200);
  assert.deepEqual((await p.call('GET', '/api/v1/hello')).json.limits.brake, { min: 50, share: 50, windowMinutes: 60 });
});
