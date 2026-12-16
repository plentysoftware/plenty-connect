// Plenty Find 0.1.0 (the Rust server only; the Node server stays 0.22.0, so these are skipped under `npm test`):
// the `find` collection filtered per reader (everyone sees everything by default; each person's visibility record
// turns kinds off for anyone; Show only my area sends a circle; crash and help always go), watching through the live
// channel, and share-for-a-while links that end.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync, recordAs } from './blackbox/lib.mjs';

let T;
let hasFind = false;
let now0 = 0;
before(async () => {
  T = await startServer({ env: { PLENTY_LIVE_HOLD_MS: '200' } });
  const p = await joinAs(T, 'Probe', { app: 'find' });
  now0 = await T.now();
  hasFind = ((await p.call('GET', '/api/v1/hello?app=find')).json.features ?? []).includes('find');
});
const onlyFind = (name, fn) => test(name, async (t) => {
  if (!hasFind) return t.skip('this server has no find collection (the Node server stays 0.22.0)');
  return fn(t);
});
after(async () => {
  if (T) await T.close();
});

const put = (p, id, data, share = 'household') => sync(p, { c: 'find', id, base: 0, share, data });

onlyFind('the server lists Find and its collection', async () => {
  const p = await joinAs(T, 'Fay', { app: 'find' });
  const hi = (await p.call('GET', '/api/v1/hello?app=find')).json;
  assert.ok(hi.features.includes('find'));
  assert.ok(hi.collections.includes('find'));
});

onlyFind('everyone sees everything by default, and a hidden kind stays hidden', async () => {
  const mum = await joinAs(T, 'Mum', { app: 'find' });
  const liam = await joinAs(T, 'Liam', { app: 'find' });
  const sarah = await joinAs(T, 'Sarah', { app: 'find' });
  const loc = { kind: 'location', lat: -19.25, lon: 146.8, state: 'driving', speed_kmh: 62, battery_pct: 41, charging: false, updated: now0 };
  assert.equal((await put(mum, `${mum.person}.now`, loc)).ok, true);
  const drive = { kind: 'drive', start: 1, end: 2, km: 10, top: 81, events: [{ type: 'braking', t: 1, lat: 0, lon: 0, value: 0.5 }] };
  assert.equal((await put(mum, `${mum.person}.d.1`, drive)).ok, true);
  assert.equal((await recordAs(liam, 'find', `${mum.person}.now`)).data.battery_pct, 41, 'everything by default');
  // Mum: Liam sees no battery and no drive reports; Sarah sees nothing of where she is
  const vis = { kind: 'visibility', default: { where: true, history: true, drives: true, reports: true, battery: true }, people: {
    [liam.person]: { where: true, history: true, drives: true, reports: false, battery: false },
    [sarah.person]: { where: false, history: true, drives: true, reports: true, battery: true },
  }, new_people: true };
  assert.equal((await put(mum, `${mum.person}.vis`, vis)).ok, true);
  const l = await recordAs(liam, 'find', `${mum.person}.now`);
  assert.equal(l.data.battery_pct, undefined, 'battery hidden from Liam');
  assert.equal(l.data.lat, -19.25);
  assert.deepEqual((await recordAs(liam, 'find', `${mum.person}.d.1`)).data.events, [], 'no reports for Liam');
  assert.equal(await recordAs(sarah, 'find', `${mum.person}.now`), null, 'Sarah may not see where Mum is');
  assert.equal(await recordAs(liam, 'find', `${mum.person}.vis`), null, 'visibility reaches only its owner');
  assert.equal((await recordAs(mum, 'find', `${mum.person}.vis`)).data.kind, 'visibility');
  // crash and help always go, even to Sarah
  assert.equal((await put(mum, `${mum.person}-help1`, { kind: 'alertevent', type: 'help', person: mum.person, lat: -19.25, lon: 146.8, t: now0 })).ok, true);
  assert.equal((await recordAs(sarah, 'find', `${mum.person}-help1`)).data.type, 'help');
});

onlyFind('Show only my area sends the circle instead of the spot', async () => {
  const a = await joinAs(T, 'Ann', { app: 'find' });
  const b = await joinAs(T, 'Ben', { app: 'find' });
  await put(a, `${a.person}.area`, { kind: 'area', radius_m: 2000, centre: [-19.26, 146.81], until: now0 + 3600000 });
  await put(a, `${a.person}.now`, { kind: 'location', lat: -19.25, lon: 146.8, state: 'still', updated: now0 });
  const seen = await recordAs(b, 'find', `${a.person}.now`);
  assert.equal(seen.data.state, 'area');
  assert.equal(seen.data.lat, undefined);
  assert.deepEqual(seen.data.centre, [-19.26, 146.81]);
});

onlyFind('watching reaches the watched phone through the live channel', async () => {
  const viewer = await joinAs(T, 'Vic', { app: 'find' });
  const watched = await joinAs(T, 'Wes', { app: 'find' });
  const r = await viewer.call('POST', '/api/v1/find/watch', { person: watched.person });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.ok(r.json.until > now0);
  const live = await watched.call('POST', '/api/v1/live', { since: 0, c: ['find'] });
  assert.equal(live.status, 200, JSON.stringify(live.json));
  assert.ok(live.json.nudges.some((n) => n.data.kind === 'watch' && n.data.person === watched.person), JSON.stringify(live.json));
  const self = await viewer.call('POST', '/api/v1/find/watch', { person: viewer.person });
  assert.equal(self.status, 400);
});

onlyFind('a share-for-a-while link shows a plain page, then ends', async () => {
  const p = await joinAs(T, 'Jo Citizen', { app: 'find' });
  await put(p, `${p.person}.now`, { kind: 'location', lat: -19.25, lon: 146.8, state: 'still', updated: now0 });
  const made = await p.call('POST', '/api/v1/find/share', { label: 'Plumber', minutes: 15, show: 'spot' });
  assert.equal(made.status, 200, JSON.stringify(made.json));
  assert.equal(made.json.token.length, 22, '128 bits');
  const page = await fetch(`${T.base}${made.json.path}`);
  const html = await page.text();
  assert.equal(page.status, 200);
  assert.match(page.headers.get('content-security-policy') ?? '', /frame-ancestors 'none'/);
  assert.doesNotMatch(html, /<script/);
  assert.equal(page.headers.get('set-cookie'), null);
  assert.match(html, /Jo</);
  assert.doesNotMatch(html, /Citizen/, 'first name only');
  const gone = await fetch(`${T.base}/api/v1/find/s/${'A'.repeat(22)}`);
  assert.match(await gone.text(), /This link has ended/);
  assert.equal((await p.call('POST', '/api/v1/find/share', { minutes: 5000 })).status, 400);
});
