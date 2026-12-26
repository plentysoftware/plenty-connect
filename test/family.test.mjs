// 0.36.0: Safety reset (F4) and Emergency access (F7). A safety reset stops all of a person's sharing and signs out
// their other phones, deleting nothing; admins see only that it happened. Emergency access names nobody by
// default: a named person asks, the owner is told and may refuse during the wait, and only after the wait can the
// named person download the owner's things, which shows in the owner's Who saw what. Made-up people only.
// The Rust server only (the Node server stays 0.22.0, so these are skipped under `npm test`).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync, recordAs } from './blackbox/lib.mjs';

const DAY = 86_400_000;
let T;
let on = false;
before(async () => {
  T = await startServer();
  on = ((await (await joinAs(T, 'Probe')).call('GET', '/api/v1/hello')).json.features ?? []).includes('emergency-access');
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!on) return t.skip('this server has no emergency access yet (the Node server stays 0.22.0)');
  return fn(t);
});

only('a safety reset stops all sharing and signs out the other phones, deleting nothing', async () => {
  const lou = await joinAs(T, 'Lou');
  const kai = await joinAs(T, 'Kai');
  const lou2 = await joinAs(T, 'Lou', { person: lou.person });
  const id1 = `${lou.id.slice(0, 12)}.n1`;
  const id2 = `${lou.id.slice(0, 12)}.n2`;
  const id3 = `${lou.id.slice(0, 12)}.n3`;
  await sync(lou, { c: 'notes', id: id1, share: 'household', data: { kind: 'note', title: 'Made-up shopping' } });
  await sync(lou, { c: 'notes', id: id2, share: `people:${kai.person}=view`, data: { kind: 'note', title: 'Made-up plans' } });
  await sync(lou, { c: 'notes', id: id3, share: 'private', data: { kind: 'note', title: 'Made-up diary' } });
  assert.ok(await recordAs(kai, 'notes', id2), 'Kai sees the shared note first');
  const pre = await lou.call('GET', '/api/v1/mine/safety-reset');
  assert.equal(pre.status, 200, JSON.stringify(pre.json));
  assert.equal(pre.json.things, 2);
  assert.ok(pre.json.people >= 1);
  assert.equal(pre.json.phones, 1, 'one other phone');
  assert.match(pre.json.limit, /doesn't stop an admin/, 'it says its limit (PRIV-02)');
  const r = await lou.call('POST', '/api/v1/mine/safety-reset', {});
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.things, 2);
  assert.equal(r.json.phones, 1);
  for (const id of [id1, id2]) {
    const seen = await recordAs(kai, 'notes', id);
    assert.ok(!seen || seen.deleted, `Kai can't see ${id} any more`);
    const mine = await recordAs(lou, 'notes', id);
    assert.ok(mine && !mine.deleted && mine.share === 'private', 'still Lou\'s, only Lou\'s');
  }
  assert.equal((await recordAs(lou, 'notes', id3)).data.title, 'Made-up diary', 'nothing deleted');
  assert.equal((await lou2.call('GET', '/api/v1/hello')).status, 401, 'the other phone is signed out');
  assert.equal((await lou.call('GET', '/api/v1/hello')).status, 200, 'this phone stays');
  const again = await lou.call('GET', '/api/v1/mine/safety-reset');
  assert.deepEqual([again.json.things, again.json.phones], [0, 0], 'nothing left to stop');
});

only('emergency access: nobody by default; a named person waits, the owner can say no, then they can download', async () => {
  const mia = await joinAs(T, 'Mia');
  const ben = await joinAs(T, 'Ben');
  const ned = await joinAs(T, 'Ned');
  await sync(mia, { c: 'notes', id: `${mia.id.slice(0, 12)}.n1`, share: 'private', data: { kind: 'note', title: 'Made-up wishes', text: 'echidnaplans' } });
  const first = await mia.call('GET', '/api/v1/mine/emergency');
  assert.deepEqual(first.json.contacts, [], 'nobody by default');
  assert.equal((await mia.call('PUT', '/api/v1/mine/emergency', { contacts: [{ person: mia.person }] })).status, 400, 'not yourself');
  assert.equal((await mia.call('PUT', '/api/v1/mine/emergency', { contacts: [{ person: ben.person, days: 2 }] })).status, 400, 'one of the waits');
  const put = await mia.call('PUT', '/api/v1/mine/emergency', { contacts: [{ person: ben.person, days: 3 }] });
  assert.equal(put.status, 200, JSON.stringify(put.json));
  const forBen = (await ben.call('GET', '/api/v1/mine/emergency')).json.forMe;
  assert.deepEqual(forBen.map((x) => [x.name, x.days, x.ask]), [['Mia', 3, null]]);
  assert.equal((await ned.call('POST', `/api/v1/emergency/${mia.person}/ask`, {})).status, 403, 'only someone named');
  const asked = await ben.call('POST', `/api/v1/emergency/${mia.person}/ask`, {});
  assert.equal(asked.status, 200, JSON.stringify(asked.json));
  assert.equal(asked.json.ask.status, 'waiting');
  assert.equal((await ben.call('GET', `/api/v1/emergency/${mia.person}/download/all`)).status, 403, 'not during the wait');
  const miaSees = (await mia.call('GET', '/api/v1/mine/emergency')).json.asks;
  assert.deepEqual(miaSees.map((a) => [a.byName, a.status]), [['Ben', 'waiting']], 'the owner is told');
  await T.advance(3 * DAY + 60_000);
  const dl = await ben.call('GET', `/api/v1/emergency/${mia.person}/download/notes`);
  assert.equal(dl.status, 200, `after the wait: ${dl.status}`);
  assert.ok(dl.buf.toString('latin1').includes('echidnaplans'), 'Mia\'s things');
  const seen = (await mia.call('GET', '/api/v1/mine/seen')).json.seen;
  assert.equal(seen[0]?.by, ben.person, 'it shows in Who saw what');
  const no = await mia.call('POST', `/api/v1/mine/emergency/${asked.json.ask.id}/refuse`, {});
  assert.equal(no.status, 200, JSON.stringify(no.json));
  assert.equal((await ben.call('GET', `/api/v1/emergency/${mia.person}/download/notes`)).status, 403, 'a no stops it');
  const later = await ben.call('POST', `/api/v1/emergency/${mia.person}/ask`, {});
  assert.equal(later.json.ask.status, 'waiting', 'asking again starts a new wait');
  assert.equal((await mia.call('PUT', '/api/v1/mine/emergency', { contacts: [] })).status, 200);
  assert.equal((await ben.call('POST', `/api/v1/emergency/${mia.person}/ask`, {})).status, 403, 'no longer named');
});

only('the web page says where the data key is (SEC-03): in keys.json on this test server, so not apart', async () => {
  const r = await T.web('GET', '/api/v1/web/health');
  assert.equal(r.status, 200);
  assert.deepEqual(r.json.dataKey, { file: null, apart: false });
});

only('a person sees every phone joined in their name (PRIV-02)', async () => {
  const ana = await joinAs(T, 'Ana');
  const second = await joinAs(T, 'Ana', { person: ana.person });
  const r = await ana.call('GET', '/api/v1/mine/phones');
  assert.equal(r.status, 200, JSON.stringify(r.json));
  const seen = Object.fromEntries(r.json.phones.map((x) => [x.id, x.this]));
  assert.deepEqual(seen, { [ana.id]: true, [second.id]: false }, 'both phones, this one marked');
});
