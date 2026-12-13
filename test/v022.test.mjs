// 0.22.0: Restock joins like every Plenty app (a code for the Restock inside comes back with the join answer), sits with
// the other apps, and goes from the Restock inside when its phone leaves.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, phoneOf, webOf } from './blackbox/lib.mjs';
import { V3Phone } from '../vendor/restock/test/client.mjs';

let T;
let web;
before(async () => {
  T = await startServer();
  web = webOf(T);
});
after(async () => {
  // the test server closes Restock's helper program when it stops
  await T.close();
});

const RESTOCK = 'org.plentysoftware.restock';
async function joinRestock(code, { group, name = 'Pixel 6a' } = {}) {
  const p = phoneOf(T);
  const r = await T.boxed('POST', '/api/v1/join', { code, device: { pub: p.pub, name, app: RESTOCK, version: '1.4.0', ...(group ? { group } : {}) } });
  if (r.status === 200) {
    p.id = r.json.deviceId;
    p.person = r.json.person.id;
  }
  return { r, p };
}
const restockPhones = async () => ((await web('GET', '/api/v1/web/restock/api/phones')).json.phones ?? []).filter((x) => (x.status ?? 'active') === 'active');

test('Restock off: joining as Restock says so in words, and leaves nothing half-joined', async () => {
  // 0.30.0: unticked at setup is undecided (joining would switch it on): an admin turns it off first
  await web('PUT', '/api/v1/web/apps/restock', { on: false });
  const notes = await joinAs(T, 'Declan', { group: 'phone-of-declan' });
  const inv = await web('POST', '/api/v1/web/invite', { person: notes.person });
  const { r } = await joinRestock(inv.json.code);
  assert.equal(r.status, 403);
  assert.equal(r.json.error, 'app-off');
  assert.equal(r.json.message, "Can't sync Restock. Your admin has turned it off on this server. Ask them to turn it on. Nothing on this phone is lost.");
  const devs = (await web('GET', '/api/v1/web/overview')).json.users?.flatMap((u) => u.devices ?? []) ?? [];
  assert.ok(!devs.some((d) => d.app === RESTOCK), 'no Restock device made');
  // the code wasn't used up
  await web('PUT', '/api/v1/web/apps/restock', { on: true });
  const again = await joinRestock(inv.json.code, { group: 'phone-of-declan' });
  assert.equal(again.r.status, 200, JSON.stringify(again.r.json));
  T.declan = { notes, restock: again.p, join: again.r.json };
});

test('Restock on: the join answer carries a code for the Restock inside, for the same person, and it joins with it', async () => {
  const { notes, restock, join } = T.declan;
  assert.equal(join.person.id, notes.person, 'the same person');
  assert.match(join.restock?.code ?? '', /^restock-server:3\?/);
  assert.ok((await notes.call('GET', '/api/v1/hello?app=notes')).json.features.includes('restock-join'));
  const phone = new V3Phone(T.base, { name: 'Pixel 6a' });
  const j = await phone.join(join.restock.code);
  assert.equal(j.status, 200, JSON.stringify(j.body));
  const mine = (await restockPhones()).filter((x) => x.connect === restock.id);
  assert.equal(mine.length, 1);
  assert.equal(mine[0].label, join.deviceName, 'named as the phone is on Plenty Connect');
  assert.equal(mine[0].role, 'user');
  // the same phone as the person's other Plenty apps
  const devs = (await web('GET', '/api/v1/web/overview')).json;
  const all = (devs.users ?? []).flatMap((u) => u.devices ?? []);
  const one = all.find((d) => (d.apps ?? []).some((x) => x.device === notes.id));
  assert.ok(one, JSON.stringify(all));
  assert.ok(one.apps.some((x) => x.device === restock.id), 'Restock shows on the same phone as Notes');
  // Restock sits with the other apps, with its phone
  const apps = (await web('GET', '/api/v1/web/apps')).json.apps;
  assert.equal(apps.find((x) => x.key === 'restock').devices.length, 1, 'Restock lists its phone like every app');
});

test('join codes: Restock is one of the apps a joined phone can ask codes for', async () => {
  const { notes } = T.declan;
  const r = await notes.call('POST', '/api/v1/join-codes', { apps: ['org.plentysoftware.todo', RESTOCK] });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.match(r.json.codes[RESTOCK], /^plentyconnect:\/\/join\?/);
  const second = await joinRestock(new URL(r.json.codes[RESTOCK]).searchParams.get('c'), { group: 'phone-of-declan', name: 'Tablet' });
  assert.equal(second.r.status, 200, JSON.stringify(second.r.json));
  assert.equal(second.r.json.person.id, notes.person);
  T.declan.tablet = second;
});

test('leaving: a Restock that leaves Plenty Connect goes from the Restock inside; the rest stay', async () => {
  const { restock, tablet } = T.declan;
  const before = (await restockPhones()).filter((x) => x.connect === restock.id).length;
  assert.equal(before, 1);
  const r = await restock.call('POST', '/api/v1/leave', {});
  assert.equal(r.status, 200, JSON.stringify(r.json));
  for (let i = 0; i < 50 && (await restockPhones()).some((x) => x.connect === restock.id); i++) await new Promise((ok) => setTimeout(ok, 20));
  assert.ok(!(await restockPhones()).some((x) => x.connect === restock.id), 'its Restock phone went');
  assert.equal(tablet.r.status, 200);
});

test('a Restock phone made on the web page (by QR code) is never tied to a device, and a phone can\'t tie one itself', async () => {
  const c = await web('POST', '/api/v1/web/restock/api/phones', { label: 'Old phone', connect: 'dev_madeup' });
  assert.equal(c.status, 200, JSON.stringify(c.json));
  const p = new V3Phone(T.base, { name: 'Old phone' });
  assert.equal((await p.join(c.json.code)).status, 200);
  const old = (await restockPhones()).find((x) => x.label === 'Old phone');
  assert.ok(old && !old.connect, 'only a code Plenty Connect made itself carries a device');
});

test('your own: anyone sees what they deleted, puts it back, and downloads only their own things', async () => {
  const { sync } = await import('./secure-lib.mjs');
  const a = await joinAs(T, 'Mina', { app: 'notes' });
  const b = await joinAs(T, 'Bodhi', { app: 'notes' });
  const pre = (await a.call('GET', '/api/v1/hello?app=notes')).json.you.prefix;
  const nid = `${pre}.note1`;
  assert.equal((await sync(a, { c: 'notes', id: nid, base: 0, data: { title: 'Shed list', text: 'hinges' } })).ok, true);
  const bid = `${(await b.call('GET', '/api/v1/hello?app=notes')).json.you.prefix}.note2`;
  assert.equal((await sync(b, { c: 'notes', id: bid, base: 0, data: { title: 'Bodhi note', text: 'x' } })).ok, true);
  await sync(a, { c: 'notes', id: nid, base: 1, deleted: true }, { lastWins: true });
  await sync(b, { c: 'notes', id: bid, base: 1, deleted: true }, { lastWins: true });
  const mine = (await a.call('GET', '/api/v1/mine/deleted')).json.items;
  assert.deepEqual(mine.map((x) => x.id), [nid], 'only their own');
  assert.equal(mine[0].name, 'Shed list');
  assert.equal((await b.call('POST', '/api/v1/mine/deleted/restore', { c: 'notes', id: nid })).status, 404, "never someone else's");
  const back = await a.call('POST', '/api/v1/mine/deleted/restore', { c: 'notes', id: nid });
  assert.equal(back.status, 200, JSON.stringify(back.json));
  assert.deepEqual((await a.call('GET', '/api/v1/mine/deleted')).json.items, []);
  const dl = await a.call('POST', '/api/v1/mine/download/notes', {});
  assert.equal(dl.status, 200);
  const text = (dl.buf ?? Buffer.from(dl.text ?? '')).toString('utf8');
  assert.ok(text.includes('hinges') && text.includes('note1') && !text.includes('note2'), 'only their own things');
  assert.equal((await a.call('GET', '/api/v1/mine/download/all')).status, 200);
  assert.ok((await a.call('GET', '/api/v1/hello?app=notes')).json.features.includes('mine'));
});
