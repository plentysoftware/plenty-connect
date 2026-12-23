// 0.35.3: the web page's activity log (GET /api/v1/web/activity, feature `activity-log`): for admins only, newest
// first, each line in plain words with today's names, filtered by person, phone, app and time, searched, and given a
// page at a time. Only what the log holds: nothing from anyone's data.
// The Rust server only (the Node server stays 0.22.0): skipped there.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync } from './blackbox/lib.mjs';

let T;
let on = false;
let sam;
let rae;
before(async () => {
  T = await startServer();
  const p = await joinAs(T, 'Probe');
  on = ((await p.call('GET', '/api/v1/hello')).json.features ?? []).includes('activity-log');
  if (!on) return;
  sam = await joinAs(T, 'Sam', { app: 'notes', group: 'b1b1b1b1b1b1b1b1' });
  rae = await joinAs(T, 'Rae', { app: 'todo', group: 'c2c2c2c2c2c2c2c2' });
  const pre = `${sam.id.slice(0, 12)}.`;
  await sync(sam, { c: 'notes', id: `${pre}n1`, base: 0, data: { kind: 'note', title: 'Secret picnic plans', text: 'Damper' } });
  assert.equal((await T.web('PUT', '/api/v1/web/apps/budget', { on: true })).status, 200);
  assert.equal((await T.web('PUT', '/api/v1/web/apps/budget', { on: false })).status, 200);
  assert.equal((await T.web('PUT', '/api/v1/web/signin-away', { on: true })).status, 200);
  assert.equal((await T.web('DELETE', `/api/v1/web/people/${rae.person}`)).status, 200);
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!on) return t.skip('this server has no activity-log (the Node server stays 0.22.0)');
  return fn(t);
});
const get = async (query = '') => {
  const r = await T.web('GET', `/api/v1/web/activity${query}`);
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return r.json;
};

only('only an admin can read it', async () => {
  const out = await T.req('GET', '/api/v1/web/activity');
  assert.equal(out.status, 401, 'not signed in');
  const phone = await sam.call('GET', '/api/v1/web/activity');
  assert.equal(phone.status, 403, "a phone that isn't an admin's");
});

only('newest first, in plain words with names, and nothing from anyone\'s data', async () => {
  const a = await get();
  assert.equal(a.days, 90);
  assert.ok(a.items.length >= 5, JSON.stringify(a.items));
  for (let i = 1; i < a.items.length; i++) assert.ok(a.items[i - 1].at >= a.items[i].at, 'newest first');
  const texts = a.items.map((x) => x.text);
  assert.ok(texts.includes('Rae was removed by Alice'), JSON.stringify(texts));
  assert.ok(texts.includes('Signing in away from home was turned on by Alice'), JSON.stringify(texts));
  assert.ok(texts.includes('Budget was turned on by Alice'), JSON.stringify(texts));
  assert.ok(texts.includes('Budget was turned off by Alice'), JSON.stringify(texts));
  assert.ok(texts.includes('The server was set up by Alice'), JSON.stringify(texts));
  assert.ok(texts.some((x) => /^Sam's phone joined( from .+)?$/.test(x)), JSON.stringify(texts));
  assert.ok(!texts.some((x) => x === 'Phone joined'), 'every kind in words');
  const removed = a.items.find((x) => x.text === 'Rae was removed by Alice');
  assert.deepEqual(removed.people.map((p) => p.name), ['Rae', 'Alice']);
  assert.equal(removed.kind, 'person-removed');
  const budget = a.items.find((x) => x.text === 'Budget was turned on by Alice');
  assert.deepEqual(budget.app, { key: 'budget', name: 'Budget' });
  // the filters' choices: who, which phones and which apps the log names
  assert.ok(a.people.some((p) => p.name === 'Rae') && a.people.some((p) => p.name === 'Alice'));
  assert.ok(a.apps.some((x) => x.key === 'budget'));
  const all = JSON.stringify(a);
  assert.ok(!all.includes('Secret picnic') && !all.includes('Damper'), 'no one\'s data');
  assert.ok(!all.includes('s1:'), 'nothing still sealed');
});

only('filters by person, app and time, and searches', async () => {
  const rae1 = await get(`?person=${rae.person}`);
  assert.ok(rae1.items.length >= 1);
  for (const x of rae1.items) assert.ok(x.people.some((p) => p.id === rae.person), JSON.stringify(x));
  assert.equal(rae1.total, rae1.items.length);
  const budget = await get('?app=budget');
  assert.deepEqual(budget.items.map((x) => x.text), ['Budget was turned off by Alice', 'Budget was turned on by Alice']);
  const later = await get(`?since=${Date.now() + 86_400_000}`);
  assert.equal(later.items.length, 0, 'nothing from tomorrow');
  assert.ok(later.people.length > 0, 'the choices stay with nothing shown');
  const earlier = await get(`?until=${budget.items[1].at}`);
  assert.ok(earlier.items.every((x) => x.at < budget.items[1].at));
  const found = await get('?q=AWAY%20home');
  assert.deepEqual(found.items.map((x) => x.text), ['Signing in away from home was turned on by Alice'], 'every word, any case');
  const byName = await get('?q=rae');
  assert.ok(byName.items.length >= 1 && byName.items.every((x) => JSON.stringify(x).toLowerCase().includes('rae')));
  const none = await get('?q=nothing%20says%20this');
  assert.equal(none.items.length, 0);
  assert.equal(none.more, false);
  const nobody = await get('?person=per_zzzzzzzz');
  assert.equal(nobody.items.length, 0);
});

only('a page at a time, with nothing repeated or missed', async () => {
  const whole = await get('?limit=200');
  const seen = [];
  let next = null;
  for (let i = 0; i < 50; i++) {
    const p = await get(`?limit=2${next ? `&before=${encodeURIComponent(next)}` : ''}`);
    assert.ok(p.items.length <= 2);
    seen.push(...p.items.map((x) => x.id));
    if (!p.more) {
      assert.equal(p.next, null);
      break;
    }
    assert.equal(p.next, p.items.at(-1).id);
    next = p.next;
  }
  assert.deepEqual(seen, whole.items.map((x) => x.id));
  assert.equal(new Set(seen).size, seen.length);
  const one = await get('?limit=0');
  assert.equal(one.items.length, 1, 'at least one a page');
});
