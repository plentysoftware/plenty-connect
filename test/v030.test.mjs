// 0.30.0: anyone's phone switches an app on the first time it syncs it, and an admin can turn it off. Apps left
// unticked at setup are undecided; an app an admin turned off stays off, and its phones are told in plain words.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, webOf, SETUP_CODE, PASS } from './blackbox/lib.mjs';

let T;
let web;
before(async () => {
  // a household set up with only Notes ticked
  T = await startServer({ setup: false });
  const host = T.base.replace(/^https?:\/\//, '');
  const s = await T.req('POST', '/api/v1/setup', {
    body: { setupCode: SETUP_CODE, houseName: 'Home', yourName: 'Alice', passphrase: PASS, apps: ['notes'] },
    headers: { Host: host },
  });
  assert.equal(s.status, 200, JSON.stringify(s.json));
  T.cookie = s.headers.get('set-cookie').split(';')[0];
  T.adminId = s.json.person.id;
  web = webOf(T);
  await web('PUT', '/api/v1/web/addresses', { home: host });
});
after(async () => {
  await T.close();
});

const OFF = (name) => `Can't sync ${name}. Your admin has turned it off on this server. Ask them to turn it on. Nothing on this phone is lost.`;
const appOn = async (key) => (await web('GET', '/api/v1/web/apps')).json.apps.find((a) => a.key === key).on;

test('an app left unticked at setup is switched on by the first phone that syncs it', async () => {
  assert.equal(await appOn('weather'), false, 'undecided shows as not on yet');
  const p = await joinAs(T, 'Wendy', { app: 'weather' });
  const hi = await p.call('GET', '/api/v1/hello?app=weather');
  assert.equal(hi.status, 200);
  assert.ok(hi.json.features.includes('apps-first-sync'));
  assert.equal(hi.json.apps.weather, false, 'saying hello decides nothing');
  const r = await p.call('GET', '/api/v1/sync?c=weather&since=0');
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(await appOn('weather'), true);
  assert.equal((await p.call('GET', '/api/v1/hello?app=weather')).json.apps.weather, true);
});

test('an app an admin turned off stays off, for its phones and for new ones, in the same words', async () => {
  await web('PUT', '/api/v1/web/apps/weather', { on: false });
  const old = await joinAs(T, 'Will', { app: 'weather' });
  for (const p of [old, await joinAs(T, 'Wes', { app: 'weather' })]) {
    const r = await p.call('GET', '/api/v1/sync?c=weather&since=0');
    assert.equal(r.status, 403);
    assert.equal(r.json.error, 'app-off');
    assert.equal(r.json.message, OFF('Weather'));
  }
  assert.equal(await appOn('weather'), false);
  // the web page hears that a phone wanted it
  assert.ok((await web('GET', '/api/v1/web/apps')).json.apps.find((a) => a.key === 'weather').wanted);
  await web('PUT', '/api/v1/web/apps/weather', { on: true });
  assert.equal((await old.call('GET', '/api/v1/sync?c=weather&since=0')).status, 200);
});

test('a ticked app stays on, and Talk covers Phone, Messages and Contacts in the same rule', async () => {
  assert.equal(await appOn('notes'), true);
  assert.equal(await appOn('talk'), false);
  const p = await joinAs(T, 'Tess', { app: 'messages' });
  assert.equal((await p.call('GET', '/api/v1/sync?c=messages&since=0')).status, 200);
  assert.equal(await appOn('talk'), true, 'Messages switched Talk on');
});

test('a public link\'s page hears the household\'s name, and nothing else of theirs', async () => {
  const made = (await web('POST', '/api/v1/web/items/notes', { title: 'Groceries', text: 'Milk', share: 'household' })).json;
  const link = (await web('PUT', `/api/v1/web/public/notes/${made.id}`, { mode: 'read' })).json.link;
  const token = new URL(link.url).hash.slice(1);
  const r = await T.req('GET', '/api/v1/public', { headers: { 'X-Plenty-Link': token } });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.house, 'Home');
  assert.equal(r.json.name, 'Groceries');
  assert.deepEqual(Object.keys(r.json).sort(), ['house', 'kind', 'name', 'rev', 'text', 'write']);
});
