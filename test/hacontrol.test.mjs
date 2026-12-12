// 0.20.0: Home Assistant for apps (Plenty Clock): only what an admin ticked, only on and off, plenty_* events, and
// only for people an admin has given Home Assistant. Home Assistant here is a stand-in (fetchFn).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, webOf } from './blackbox/lib.mjs';

const calls = [];
const STATES = [
  { entity_id: 'light.bedroom', attributes: { friendly_name: 'Bedroom light' } },
  { entity_id: 'light.hall', attributes: { friendly_name: 'Hall' } },
  { entity_id: 'scene.wake_up', attributes: { friendly_name: 'Wake up' } },
  { entity_id: 'script.coffee', attributes: { friendly_name: 'Coffee' } },
  { entity_id: 'switch.pool_pump', attributes: { friendly_name: 'Pool pump' } },
  { entity_id: 'lock.front_door', attributes: { friendly_name: 'Front door' } },
  { entity_id: 'todo.shopping', attributes: { friendly_name: 'Shopping' } },
];
const fetchFn = async (url, opts = {}) => {
  const u = new URL(url);
  calls.push({ method: opts.method ?? 'GET', path: u.pathname + u.search, body: opts.body ? JSON.parse(opts.body) : null });
  const json = (x) => ({ ok: true, status: 200, text: async () => JSON.stringify(x), json: async () => x });
  if (u.pathname === '/api/states') return json(STATES);
  if (u.pathname.startsWith('/api/services/todo/get_items')) return json({ service_response: { 'todo.shopping': { items: [] } } });
  if (u.pathname.startsWith('/api/services/') || u.pathname.startsWith('/api/events/')) return json([]);
  return json([]);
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
const last = (prefix) => calls.filter((c) => c.path.startsWith(prefix)).pop();

test('without Home Assistant connected: 409 with plain words', async () => {
  const p = await joinAs(T, 'Early', { app: 'clock' });
  for (const [m, path, body] of [['GET', '/api/v1/ha/entities?domains=light'], ['POST', '/api/v1/ha/service', { domain: 'light', service: 'turn_on', data: { entity_id: 'light.bedroom' } }], ['POST', '/api/v1/ha/event', { type: 'plenty_clock_alarm', data: {} }]]) {
    const r = await p.call(m, path, body);
    assert.equal(r.status, 409, path);
    assert.match(r.json.message, /Home Assistant isn't connected/);
  }
});

test('an admin ticks what apps may use on the Home Assistant tab (lights, scenes, scripts, switches; nothing else)', async () => {
  assert.equal((await web('PUT', '/api/v1/web/ha', { url: 'http://ha.local:8123', token: 'tok' })).status, 200);
  const all = (await web('GET', '/api/v1/web/ha/entities')).json.entities;
  assert.deepEqual(all.map((e) => e.entity), ['light.bedroom', 'light.hall', 'scene.wake_up', 'script.coffee', 'switch.pool_pump']);
  assert.ok(all.every((e) => e.on === false));
  const st = (await web('PATCH', '/api/v1/web/ha', { control: { 'light.bedroom': true, 'scene.wake_up': true, 'script.coffee': true } })).json;
  assert.deepEqual(st.control, ['light.bedroom', 'scene.wake_up', 'script.coffee']);
  assert.equal((await web('PATCH', '/api/v1/web/ha', { control: { 'lock.front_door': true } })).status, 400);
  assert.equal((await web('PATCH', '/api/v1/web/ha', { control: { 'light.hall': true } })).json.control.includes('light.hall'), true);
  assert.equal((await web('PATCH', '/api/v1/web/ha', { control: { 'light.hall': false } })).json.control.includes('light.hall'), false);
  assert.equal((await web('GET', '/api/v1/web/ha/entities')).json.entities.find((e) => e.entity === 'scene.wake_up').on, true);
});

test('entities: only the ticked ones of the domains asked for; unknown domains are refused', async () => {
  const p = await joinAs(T, 'Clara', { app: 'clock' });
  const r = await p.call('GET', '/api/v1/ha/entities?domains=light,scene,script,switch');
  assert.equal(r.status, 200);
  assert.deepEqual(r.json.entities, [
    { entity: 'light.bedroom', name: 'Bedroom light', domain: 'light' },
    { entity: 'scene.wake_up', name: 'Wake up', domain: 'scene' },
    { entity: 'script.coffee', name: 'Coffee', domain: 'script' },
  ]);
  assert.deepEqual((await p.call('GET', '/api/v1/ha/entities?domains=scene')).json.entities.map((e) => e.entity), ['scene.wake_up']);
  assert.equal((await p.call('GET', '/api/v1/ha/entities?domains=lock')).status, 400);
  assert.equal((await p.call('GET', '/api/v1/ha/entities?domains=light,todo')).status, 400);
});

test('service: turn a ticked light on with brightness and transition; everything else is refused', async () => {
  const p = await joinAs(T, 'Colin', { app: 'clock' });
  const ok = await p.call('POST', '/api/v1/ha/service', { domain: 'light', service: 'turn_on', data: { entity_id: 'light.bedroom', brightness_pct: 30, transition: 600 } });
  assert.equal(ok.status, 200, JSON.stringify(ok.json));
  assert.deepEqual(last('/api/services/light'), { method: 'POST', path: '/api/services/light/turn_on', body: { entity_id: 'light.bedroom', brightness_pct: 30, transition: 600 } });
  assert.equal((await p.call('POST', '/api/v1/ha/service', { domain: 'scene', service: 'turn_on', data: { entity_id: 'scene.wake_up' } })).status, 200);
  assert.equal((await p.call('POST', '/api/v1/ha/service', { domain: 'script', service: 'turn_off', data: { entity_id: 'script.coffee' } })).status, 200);
  const bad = [
    [{ domain: 'lock', service: 'unlock', data: { entity_id: 'lock.front_door' } }, 400], // a domain that isn't allowed
    [{ domain: 'light', service: 'toggle', data: { entity_id: 'light.bedroom' } }, 400], // a service that isn't
    [{ domain: 'scene', service: 'turn_off', data: { entity_id: 'scene.wake_up' } }, 400], // scenes only turn on
    [{ domain: 'light', service: 'turn_on', data: { entity_id: 'light.hall' } }, 403], // not ticked
    [{ domain: 'switch', service: 'turn_on', data: { entity_id: 'switch.pool_pump' } }, 403], // switches only if ticked
    [{ domain: 'light', service: 'turn_on', data: { entity_id: 'scene.wake_up' } }, 400], // another domain's entity
    [{ domain: 'light', service: 'turn_on', data: { entity_id: ['light.bedroom', 'light.hall'] } }, 400], // more than one
    [{ domain: 'light', service: 'turn_on', data: { entity_id: 'light.bedroom', color_name: 'red' } }, 400], // an extra key
    [{ domain: 'light', service: 'turn_on', data: { entity_id: 'light.bedroom', brightness_pct: 101 } }, 400],
    [{ domain: 'light', service: 'turn_on', data: { entity_id: 'light.bedroom', brightness_pct: 50.5 } }, 400],
    [{ domain: 'light', service: 'turn_on', data: { entity_id: 'light.bedroom', brightness_pct: '50' } }, 400],
    [{ domain: 'light', service: 'turn_on', data: { entity_id: 'light.bedroom', transition: 7201 } }, 400],
    [{ domain: 'light', service: 'turn_on', data: { entity_id: 'light.bedroom', transition: -1 } }, 400],
    [{ domain: 'script', service: 'turn_on', data: { entity_id: 'script.coffee', brightness_pct: 10 } }, 400], // extras are for lights
    [{ domain: 'light', service: 'turn_on' }, 400],
  ];
  const before = calls.length;
  for (const [body, status] of bad) assert.equal((await p.call('POST', '/api/v1/ha/service', body)).status, status, JSON.stringify(body));
  assert.equal(calls.slice(before).filter((c) => c.path.startsWith('/api/services/light') || c.path.startsWith('/api/services/lock') || c.path.startsWith('/api/services/switch')).length, 0, 'nothing refused reached Home Assistant');
});

test('event: plenty_* only, flat, under 2 KB; the server adds whose it is (whatever the phone said)', async () => {
  const p = await joinAs(T, 'Pippa', { app: 'clock' });
  const r = await p.call('POST', '/api/v1/ha/event', { type: 'plenty_clock_alarm', data: { event: 'rang', alarm_id: 'a1', label: 'Work', time: '06:30', wake_up: true, device: 'Pixel 8', person: 'Someone else' } });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.deepEqual(last('/api/events/'), { method: 'POST', path: '/api/events/plenty_clock_alarm', body: { event: 'rang', alarm_id: 'a1', label: 'Work', time: '06:30', wake_up: true, device: 'Pixel 8', person: 'Pippa' } });
  for (const body of [
    { type: 'call_service', data: {} },
    { type: 'plenty_Clock', data: {} },
    { type: `plenty_${'a'.repeat(41)}`, data: {} },
    { type: 'plenty_clock_alarm', data: { nested: { a: 1 } } },
    { type: 'plenty_clock_alarm', data: { list: [1, 2] } },
    { type: 'plenty_clock_alarm', data: { 'bad key': 1 } },
    { type: 'plenty_clock_alarm', data: [1] },
  ]) assert.equal((await p.call('POST', '/api/v1/ha/event', body)).status, 400, JSON.stringify(body));
  const big = await p.call('POST', '/api/v1/ha/event', { type: 'plenty_clock_alarm', data: { label: 'x'.repeat(2100) } });
  assert.equal(big.status, 413);
});

test('someone an admin hasn\'t given Home Assistant gets 403 on all three', async () => {
  const p = await joinAs(T, 'Nobody', { app: 'clock' });
  const others = (await web('GET', '/api/v1/web/overview')).json.people.filter((x) => x.id !== p.person).map((x) => x.id);
  await web('PATCH', '/api/v1/web/ha', { access: { everyone: false, people: others } });
  for (const [m, path, body] of [['GET', '/api/v1/ha/entities'], ['POST', '/api/v1/ha/service', { domain: 'light', service: 'turn_on', data: { entity_id: 'light.bedroom' } }], ['POST', '/api/v1/ha/event', { type: 'plenty_clock_alarm', data: {} }]]) {
    const r = await p.call(m, path, body);
    assert.equal(r.status, 403, path);
    assert.equal(r.json.error, 'ha-access');
  }
  await web('PATCH', '/api/v1/web/ha', { access: { everyone: true } });
});

test('30 calls a minute per person, so a broken alarm loop can\'t flood Home Assistant', async () => {
  const p = await joinAs(T, 'Loopy', { app: 'clock' });
  let status = 200;
  for (let i = 0; i < 31 && status === 200; i++) status = (await p.call('POST', '/api/v1/ha/event', { type: 'plenty_clock_alarm', data: { i } })).status;
  assert.equal(status, 429);
});
