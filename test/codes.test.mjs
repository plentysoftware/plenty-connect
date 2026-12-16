import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
// Black-box: the server is reached only over HTTP (test/blackbox).
// Plenty Connect for Plenty Code Scanner: the `codes` collection (private unless shared, pictures by hash, counted in
// each person's storage, Recently deleted, Download data) and `ha-tags` (POST /api/v1/ha/tag, a Home Assistant tag
// read on a phone, passed on as a tag scan only when an admin has ticked "Allow tag scans"). The Rust server only: the
// Node server stays 0.22.0, so these are skipped under `npm test`. Home Assistant here is a stand-in (fetchFn).
import { startServer, joinAs, sync, recordAs } from './blackbox/lib.mjs';

const calls = [];
const fetchFn = async (url, opts = {}) => {
  const u = new URL(url);
  calls.push({ method: opts.method ?? 'GET', path: u.pathname, body: opts.body ? JSON.parse(opts.body) : null });
  const json = (x) => ({ ok: true, status: 200, text: async () => JSON.stringify(x), json: async () => x });
  if (u.pathname === '/api/states') return json([{ entity_id: 'light.hall', attributes: { friendly_name: 'Hall' } }]);
  return json([]);
};
const tagCalls = () => calls.filter((c) => c.path === '/api/events/tag_scanned');

let T, ana, ben;
let has = false;
const onlyCodes = (name, fn) => test(name, async (t) => {
  if (!has) return t.skip('this server has no Code Scanner yet (the Node server stays 0.22.0)');
  return fn(t);
});
const idOf = (p, n) => `${p.id.slice(0, 12)}.${n}`;
const OFF = "Tag scans through Plenty Connect are off. An admin can turn them on in Plenty Connect's Home Assistant settings.";

before(async () => {
  T = await startServer({ fetchFn });
  const probe = await joinAs(T, 'Probe', { app: 'notes' });
  has = ((await probe.call('GET', '/api/v1/hello?app=notes')).json.features ?? []).includes('ha-tags');
  if (!has) return;
  const benId = (await T.web('POST', '/api/v1/web/people', { name: 'Ben' })).json.person.id;
  ana = await joinAs(T, 'Ana', { person: T.adminId, app: 'org.plentysoftware.codescanner' });
  ben = await joinAs(T, 'Ben', { person: benId, app: 'codescanner' });
});
after(async () => {
  if (T) await T.close();
});

onlyCodes('hello lists the codes collection and the ha-tags feature', async () => {
  const hi = (await ana.call('GET', '/api/v1/hello?app=codescanner&version=0.1.0')).json;
  assert.ok(hi.collections.includes('codes'));
  assert.ok(hi.features.includes('ha-tags'));
  assert.ok('codescanner' in hi.apps, 'Code Scanner is in the app list');
  assert.equal(hi.homeAssistant.connected, false);
});

onlyCodes('a code round trip: private unless shared, its centre picture by hash, counted, deleted and put back', async () => {
  const used = async (p) => (await T.web('GET', '/api/v1/web/users')).json.users.find((u) => u.id === p.person).storage.used;
  const before0 = await used(ana);
  const pic = Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), Buffer.from('a centre picture '.repeat(40))]);
  const up = await ana.call('PUT', '/api/v1/files', null, { raw: pic, headers: { 'X-Plenty-Type': 'image/png' } });
  assert.equal(up.status, 200, JSON.stringify(up.json));
  const id = idOf(ana, 'code1');
  const data = { kind: 'code', origin: 'made', format: 'qr', text: 'https://example.org/shed', title: 'Shed Wi-Fi', centre: up.json.hash };
  const r = await sync(ana, { c: 'codes', id, base: 0, data });
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal(r.share, 'private', 'private by default');
  assert.equal(r.owner, ana.person);
  const back = await recordAs(ana, 'codes', id);
  assert.deepEqual(back.data, data);
  assert.equal(await recordAs(ben, 'codes', id), null, 'nobody else sees it');
  assert.equal((await ana.call('GET', `/api/v1/files/${up.json.hash}`)).status, 200);
  assert.notEqual((await ben.call('GET', `/api/v1/files/${up.json.hash}`)).status, 200, 'nor its picture');
  assert.ok(await used(ana) >= before0 + pic.length, 'counted in their storage');
  // a folder and a style in the same collection
  assert.equal((await sync(ana, { c: 'codes', id: idOf(ana, 'f1'), base: 0, data: { kind: 'folder', name: 'Garage' } })).ok, true);
  assert.equal((await sync(ana, { c: 'codes', id: idOf(ana, 's1'), base: 0, data: { kind: 'style', name: 'Purple dots', dots: 'round' } })).ok, true);
  // Recently deleted, and back
  const del = await sync(ana, { c: 'codes', id, base: r.rev, deleted: true });
  assert.equal(del.ok, true, JSON.stringify(del));
  assert.ok((await recordAs(ana, 'codes', id)).deleted, 'deleted on the phones');
  const gone = (await ana.call('GET', '/api/v1/mine/deleted')).json.items;
  assert.ok(gone.some((x) => x.id === id), JSON.stringify(gone));
  const restored = await ana.call('POST', '/api/v1/mine/deleted/restore', { c: 'codes', id });
  assert.equal(restored.status, 200, JSON.stringify(restored.json));
  const again = await recordAs(ana, 'codes', id);
  assert.ok(!again.deleted);
  assert.equal(again.data.title, 'Shed Wi-Fi');
});

onlyCodes('the web page: Code Scanner has data and Download, and nothing of it is shown', async () => {
  const shared = idOf(ana, 'everyone');
  assert.equal((await sync(ana, { c: 'codes', id: shared, base: 0, share: 'household', data: { kind: 'code', format: 'ean13', text: '9310000000001', title: 'Milk' } })).ok, true);
  const list = await T.web('GET', '/api/v1/web/list/codes');
  assert.equal(list.status, 200);
  assert.deepEqual(list.json.items, []);
  assert.ok(!JSON.stringify(list.json).includes('Milk'));
  const app = (await T.web('GET', '/api/v1/web/apps')).json.apps.find((a) => a.key === 'codescanner');
  assert.ok(app, 'Code Scanner is in the app list');
  assert.equal(app.name, 'Code Scanner');
  const dl = await T.web('GET', `/api/v1/web/download/codes?person=${ana.person}`);
  assert.equal(dl.status, 200);
  assert.ok(dl.buf.includes(Buffer.from('codes.json')));
  assert.ok(dl.buf.includes(Buffer.from('Shed Wi-Fi')));
  assert.ok(dl.buf.includes(Buffer.from('pictures/')), 'with the centre picture');
  // and in a person's own download of everything
  const mine = await ana.call('GET', '/api/v1/mine/download/all');
  assert.equal(mine.status, 200);
  assert.ok((mine.buf ?? Buffer.from('')).includes(Buffer.from('plenty-codes.zip')));
});

onlyCodes('ha-tags: refused in plain words until an admin allows tag scans', async () => {
  let r = await ana.call('POST', '/api/v1/ha/tag', { tag: 'front-door' });
  assert.equal(r.status, 403, 'Home Assistant not linked yet');
  assert.equal(r.json.error, 'ha-tags-off');
  assert.equal((await T.web('PUT', '/api/v1/web/ha', { url: 'http://ha.local:8123', token: 'tok' })).status, 200);
  const st = (await T.web('GET', '/api/v1/web/ha')).json;
  assert.equal(st.tags, false, 'off by default');
  r = await ana.call('POST', '/api/v1/ha/tag', { tag: 'front-door' });
  assert.equal(r.status, 403);
  assert.equal(r.json.error, 'ha-tags-off');
  assert.equal(r.json.message, OFF);
  assert.equal((await ana.call('GET', '/api/v1/hello?app=codescanner')).json.homeAssistant.tags, false);
  assert.equal(tagCalls().length, 0, 'nothing went to Home Assistant');
});

onlyCodes('ha-tags: passed on to Home Assistant as a tag scan once allowed, and off again', async () => {
  const st = (await T.web('PATCH', '/api/v1/web/ha', { tags: true })).json;
  assert.equal(st.tags, true);
  assert.equal((await ben.call('GET', '/api/v1/hello?app=codescanner')).json.homeAssistant.tags, true);
  const r = await ben.call('POST', '/api/v1/ha/tag', { tag: 'front-door' });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.deepEqual(tagCalls().pop(), { method: 'POST', path: '/api/events/tag_scanned', body: { tag_id: 'front-door', person: 'Ben', device: "Ben's phone" } });
  // the outline's name for it is the same call
  assert.equal((await ben.call('POST', '/api/ha/tag', { tag: 'garage' })).status, 200);
  assert.equal(tagCalls().pop().body.tag_id, 'garage');
  for (const body of [{}, { tag: '' }, { tag: 7 }, { tag: 'x'.repeat(201) }]) {
    assert.equal((await ben.call('POST', '/api/v1/ha/tag', body)).status, 400, JSON.stringify(body));
  }
  assert.equal((await T.web('PATCH', '/api/v1/web/ha', { tags: false })).json.tags, false);
  const off = await ben.call('POST', '/api/v1/ha/tag', { tag: 'front-door' });
  assert.equal(off.status, 403);
  assert.equal(off.json.error, 'ha-tags-off');
});
