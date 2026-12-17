// Plenty Talk 0.21.0's scam reports (the Rust server only; the Node server stays 0.22.0, so these are skipped under
// `npm test`): the `scam-reports` collection under Talk's switch, each person's own "This is a scam" numbers. Private
// only (a share asked for is kept private, as Health's records are), never named or shown on the web page, in
// Download data. Talk checks hello's `collections` for `scam-reports` before it syncs them.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync, recordAs } from './blackbox/lib.mjs';

let T;
let hasScam = false;
before(async () => {
  T = await startServer();
  const p = await joinAs(T, 'Probe', { app: 'talk' });
  hasScam = ((await p.call('GET', '/api/v1/hello?app=talk')).json.collections ?? []).includes('scam-reports');
});
const only = (name, fn) => test(name, async (t) => {
  if (!hasScam) return t.skip('this server has no scam-reports collection (the Node server stays 0.22.0)');
  return fn(t);
});
after(async () => {
  if (T) await T.close();
});

only('hello lists scam-reports, and Talk syncs it under its own switch', async () => {
  const p = await joinAs(T, 'Sam', { app: 'talk' });
  const hi = (await p.call('GET', '/api/v1/hello?app=talk&version=0.21.0')).json;
  assert.ok(hi.collections.includes('scam-reports'));
  assert.ok(hi.features.includes('scam-reports'));
  const apps = (await T.web('GET', '/api/v1/web/apps')).json;
  assert.equal(apps.apps.find((a) => a.key === 'talk')?.name, 'Talk');
});

only("scam reports are always private, reach the person's other phones and nobody else", async () => {
  const one = await joinAs(T, 'Sky', { app: 'talk' });
  const two = await joinAs(T, 'Sky tablet', { person: one.person, app: 'talk' });
  const other = await joinAs(T, 'Stan', { app: 'talk' });
  const id = `${one.person}.scam.412345678`;
  const r = await sync(one, { c: 'scam-reports', id, base: 0, share: 'household', data: { number: '412345678', at: 1797000000000 } });
  assert.equal(r.ok, true, JSON.stringify(r));
  const mine = await recordAs(one, 'scam-reports', id);
  assert.equal(mine.share, 'private', 'a share asked for is kept private');
  assert.equal((await recordAs(two, 'scam-reports', id)).data.number, '412345678', 'the second phone has it');
  assert.equal(await recordAs(other, 'scam-reports', id), null, 'nobody else in the household sees it');
});

only('the web page names nothing; Download data has them', async () => {
  const a = await joinAs(T, 'Sol', { person: T.adminId, app: 'talk' });
  const id = `${a.person}.scam.298765432`;
  assert.equal((await sync(a, { c: 'scam-reports', id, base: 0, data: { number: '298765432', at: 1797000000001 } })).ok, true);
  const list = await T.web('GET', '/api/v1/web/list/scam-reports');
  assert.equal(list.status, 200);
  assert.ok(!JSON.stringify(list.json ?? {}).includes('298765432'), 'never shown on the web page');
  const dl = await T.web('GET', `/api/v1/web/download/scam-reports?person=${a.person}`);
  assert.equal(dl.status, 200);
  assert.ok(dl.buf.toString('utf8').includes('298765432'), 'in Download data');
});

only("Talk's other collections are untouched", async () => {
  const p = await joinAs(T, 'Suz', { app: 'talk' });
  const r = await sync(p, { c: 'calls', id: `${p.person}.c1`, base: 0, data: { number: '0400000000', type: 'missed', start: 1797000000000, duration: 0 } });
  assert.equal(r.ok, true, JSON.stringify(r));
});
