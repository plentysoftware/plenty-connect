// Plenty Talk's colours and call notes (0.35.3; the Rust server only, so these are skipped under `npm test` on the
// Node server, which stays 0.22.0): the `talk-extras` collection, Plenty Core 0.34.3's family store shared by Talk,
// Phone, Messages and Contacts on one phone. Under Talk's switch; private only (a share asked for is kept private, as
// scam reports are), never named or shown on the web page, in Download data. Ids are `<person>.<key>`, with keys
// `colour:<…>` and `note:<last nine digits>:<start ms>`. Core checks hello's `collections` for `talk-extras` first.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync, recordAs } from './blackbox/lib.mjs';

let T;
let hasExtras = false;
before(async () => {
  T = await startServer();
  const p = await joinAs(T, 'Probe', { app: 'talk' });
  hasExtras = ((await p.call('GET', '/api/v1/hello?app=talk')).json.collections ?? []).includes('talk-extras');
});
const only = (name, fn) => test(name, async (t) => {
  if (!hasExtras) return t.skip('this server has no talk-extras collection (the Node server stays 0.22.0)');
  return fn(t);
});
after(async () => {
  if (T) await T.close();
});

only('hello lists talk-extras, for Talk and the apps it replaced', async () => {
  for (const app of ['talk', 'phone', 'messages', 'contacts']) {
    const p = await joinAs(T, `Tia ${app}`, { app });
    const hi = (await p.call('GET', `/api/v1/hello?app=${app}`)).json;
    assert.ok(hi.collections.includes('talk-extras'), app);
    assert.ok(hi.features.includes('talk-extras'), app);
  }
});

only("colours and call notes are always private, reach the person's other phones and nobody else", async () => {
  const one = await joinAs(T, 'Tess', { app: 'talk' });
  const two = await joinAs(T, 'Tess tablet', { person: one.person, app: 'phone' });
  const other = await joinAs(T, 'Theo', { app: 'talk' });
  const colour = `${one.person}.colour:mum`;
  const note = `${one.person}.note:412345678:1797000000000`;
  let r = await sync(one, { c: 'talk-extras', id: colour, base: 0, share: 'household', data: { value: '#0B6E4F', changed: 1797000000000 } });
  assert.equal(r.ok, true, JSON.stringify(r));
  r = await sync(one, { c: 'talk-extras', id: note, base: 0, data: { value: 'Rang about the party', changed: 1797000000001 } });
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal((await recordAs(one, 'talk-extras', colour)).share, 'private', 'a share asked for is kept private');
  assert.equal((await recordAs(two, 'talk-extras', note)).data.value, 'Rang about the party', 'the other phone has it');
  assert.equal(await recordAs(other, 'talk-extras', colour), null, 'nobody else in the household sees it');
  assert.equal(await recordAs(other, 'talk-extras', note), null, 'nobody else in the household sees it');
});

only('a removal travels: a null value is kept as the newest change', async () => {
  const p = await joinAs(T, 'Tom', { app: 'talk' });
  const id = `${p.person}.colour:work`;
  assert.equal((await sync(p, { c: 'talk-extras', id, base: 0, data: { value: '#123456', changed: 1797000000000 } })).ok, true);
  const had = await recordAs(p, 'talk-extras', id);
  const r = await sync(p, { c: 'talk-extras', id, base: had.rev, data: { value: null, changed: 1797000000500 } });
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal((await recordAs(p, 'talk-extras', id)).data.value, null);
});

only('the web page names nothing; Download data has them', async () => {
  const a = await joinAs(T, 'Tara', { person: T.adminId, app: 'talk' });
  const id = `${a.person}.note:298765432:1797000000002`;
  assert.equal((await sync(a, { c: 'talk-extras', id, base: 0, data: { value: 'Quokka plumbing', changed: 1797000000002 } })).ok, true);
  const list = await T.web('GET', '/api/v1/web/list/talk-extras');
  assert.equal(list.status, 200);
  assert.ok(!JSON.stringify(list.json ?? {}).includes('Quokka plumbing'), 'never shown on the web page');
  const dl = await T.web('GET', `/api/v1/web/download/talk-extras?person=${a.person}`);
  assert.equal(dl.status, 200);
  assert.ok(dl.buf.toString('utf8').includes('Quokka plumbing'), 'in Download data');
});

only("Talk's other collections are untouched", async () => {
  const p = await joinAs(T, 'Tran', { app: 'talk' });
  const r = await sync(p, { c: 'calls', id: `${p.person}.c1`, base: 0, data: { number: '0400000000', type: 'missed', start: 1797000000000, duration: 0 } });
  assert.equal(r.ok, true, JSON.stringify(r));
});
