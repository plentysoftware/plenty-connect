import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
// Black-box: the server is reached only over HTTP (test/blackbox).
// Plenty Health: the `health` and `cycle` collections, both private-only (a share asked for is quietly kept
// private, as Weather's and Calendar's shifts are), synced between one person's phones, never readable by anyone
// else in the household. The Rust server only: the Node server stays 0.22.0, so these are skipped under `npm test`.
import { startServer, joinAs, sync, recordAs } from './blackbox/lib.mjs';

let T;
let hasHealth = false;
const onlyHealth = (name, fn) => test(name, async (t) => {
  if (!hasHealth) return t.skip('this server has no health collection yet');
  return fn(t);
});

before(async () => {
  T = await startServer();
  const probe = await joinAs(T, 'Probe', { app: 'notes' });
  hasHealth = ((await probe.call('GET', '/api/v1/hello?app=health')).json.collections ?? []).includes('health');
});
after(async () => {
  if (T) await T.close();
});

onlyHealth('hello lists health and cycle, for Health to check before it syncs', async () => {
  const p = await joinAs(T, 'Hattie', { app: 'health' });
  const hi = (await p.call('GET', '/api/v1/hello?app=health&version=0.1.0')).json;
  assert.ok(hi.collections.includes('health'));
  assert.ok(hi.collections.includes('cycle'));
});

onlyHealth('health and cycle records are always private, whatever share is asked for', async () => {
  const a = await joinAs(T, 'Ava', { app: 'health' });
  const b = await joinAs(T, 'Ben', { app: 'health' });
  const water = { kind: 'water', time: 1797000000000, ml: 250, drink: 'Glass', caffeine_mg: 0 };
  const w = await sync(a, { c: 'health', id: `${a.person}.water.1`, base: 0, share: 'household', data: water });
  assert.equal(w.ok, true, JSON.stringify(w));
  const day = { kind: 'day', date: '2026-12-14', flow: 'medium', feelings: ['Cramps'] };
  const c = await sync(a, { c: 'cycle', id: `${a.person}.day.2026-12-14`, base: 0, share: `people:${b.person}=edit`, data: day });
  assert.equal(c.ok, true, JSON.stringify(c));
  assert.equal((await recordAs(a, 'health', `${a.person}.water.1`)).share, 'private');
  assert.equal((await recordAs(a, 'cycle', `${a.person}.day.2026-12-14`)).share, 'private');
  assert.equal((await recordAs(a, 'cycle', `${a.person}.day.2026-12-14`)).data.flow, 'medium');
  assert.equal(await recordAs(b, 'health', `${a.person}.water.1`), null, 'nobody else in the household sees it');
  assert.equal(await recordAs(b, 'cycle', `${a.person}.day.2026-12-14`), null, 'nor the cycle');
});

onlyHealth("a person's second phone gets everything, Health Connect readings included", async () => {
  const one = await joinAs(T, 'Cleo', { app: 'health' });
  const two = await joinAs(T, 'Cleo tablet', { person: one.person, app: 'health' });
  const reading = { kind: 'reading', what: 'steps', source: 'com.garmin.android.apps.connectmobile', device: one.id, day: '2026-12-14', hours: [null, 120, 300] };
  const id = `${one.person}.r.steps.garmin.2026-12-14`;
  const r = await sync(one, { c: 'health', id, base: 0, data: reading });
  assert.equal(r.ok, true, JSON.stringify(r));
  const got = await recordAs(two, 'health', id);
  assert.ok(got, 'the second phone sees what the first read');
  assert.deepEqual(got.data.hours, [null, 120, 300]);
});

onlyHealth('older apps are untouched', async () => {
  const p = await joinAs(T, 'Dot', { app: 'notes' });
  const r = await sync(p, { c: 'notes', id: `${p.person}.n1`, base: 0, data: { kind: 'note', title: 'Hi' } });
  assert.equal(r.ok, true, JSON.stringify(r));
});
