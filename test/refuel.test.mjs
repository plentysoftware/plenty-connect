// Plenty Refuel 0.1.0 (the Rust server only; the Node server stays 0.22.0, so these are skipped under `npm test`):
// the `refuel` collection (cars, saved places, discounts, alerts, fill-ups), private by default, and a car shared
// with the household reaching everyone, so a shared family car's fill-ups are logged by whoever drives it.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync, recordAs } from './blackbox/lib.mjs';

let T;
let hasRefuel = false;
before(async () => {
  T = await startServer();
  const p = await joinAs(T, 'Probe', { app: 'refuel' });
  hasRefuel = ((await p.call('GET', '/api/v1/hello?app=refuel')).json.features ?? []).includes('refuel');
});
const onlyRefuel = (name, fn) => test(name, async (t) => {
  if (!hasRefuel) return t.skip('this server has no refuel collection (the Node server stays 0.22.0)');
  return fn(t);
});
after(async () => {
  if (T) await T.close();
});

onlyRefuel('the server lists Refuel and its collection', async () => {
  const p = await joinAs(T, 'Rae', { app: 'refuel' });
  const hi = (await p.call('GET', '/api/v1/hello?app=refuel')).json;
  assert.ok(hi.features.includes('refuel'));
  assert.ok(hi.collections.includes('refuel'));
});

onlyRefuel('fill-ups are private; a shared car reaches the household and keeps fields it doesn\'t know', async () => {
  const a = await joinAs(T, 'Rory', { app: 'refuel' });
  const b = await joinAs(T, 'Ruth', { app: 'refuel' });
  const fill = { kind: 'fillup', car: 'c1', type: 'fuel', place_name: 'Made Up Servo', at: '2026-12-09T07:40:00+10:00[Australia/Brisbane]', amount: 41200, price: 1929, total: 7947, filled: true };
  const ok = await sync(a, { c: 'refuel', id: `${a.person}.fill.1`, base: 0, data: fill });
  assert.equal(ok.ok, true, JSON.stringify(ok));
  assert.equal((await recordAs(a, 'refuel', `${a.person}.fill.1`)).data.total, 7947);
  assert.equal(await recordAs(b, 'refuel', `${a.person}.fill.1`), null, 'private by default');
  const car = { kind: 'car', name: 'Family hybrid', runs_on: 'phev', fuel: 'u91', tank_l: 55, future_field: 7 };
  const shared = await sync(a, { c: 'refuel', id: `${a.person}.car.1`, base: 0, share: 'household', data: car });
  assert.equal(shared.ok, true, JSON.stringify(shared));
  const seen = await recordAs(b, 'refuel', `${a.person}.car.1`);
  assert.equal(seen.data.name, 'Family hybrid');
  assert.equal(seen.data.future_field, 7);
});
