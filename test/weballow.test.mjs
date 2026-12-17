// 0.35.0: the web page through an allow-list (Declan's web page rule, 16 Dec: data is there to be downloaded and
// synced, not shown, except where sharing with the family or publicly makes sense). Shown: calendars shared with the
// household (or view only) and their events, family contacts, the household's notes and to-do lists, and anything with
// a public link. Every other app's records, even shared with everyone, are only counted and downloaded. The Rust
// server only (the Node server stays 0.22.0, so these are skipped under `npm test`).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync, webAllowList } from './blackbox/lib.mjs';

let T;
let allow = false;
before(async () => {
  T = await startServer();
  allow = await webAllowList(await joinAs(T, 'Probe'));
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!allow) return t.skip('this server lists every app on its web page (the Node server stays 0.22.0)');
  return fn(t);
});
const pre = (p) => p.id.slice(0, 12);

// a household-shared record in collections that aren't on the allow-list, each with words that must never show
const NOT_SHOWN = [
  ['clock', 'alarms', (p) => ({ c: 'alarms', id: `${pre(p)}.a1`, share: 'household', data: { kind: 'alarm', hour: 6, minute: 30, label: 'Zebra wake-up', on: true } }), 'Zebra wake-up'],
  ['recipes', 'recipes', (p) => ({ c: 'recipes', id: `${pre(p)}.r1`, share: 'household', data: { name: 'Quokka pie' } }), 'Quokka pie'],
  ['maps', 'places', (p) => ({ c: 'places', id: `${pre(p)}.pl1`, share: 'household', data: { name: 'Wombat corner', lat: -19.3, lon: 146.7 } }), 'Wombat corner'],
  ['recipes', 'mealplan', (p) => ({ c: 'mealplan', id: `${pre(p)}.m1`, share: 'household', data: { day: '2026-12-20', slot: 'dinner', text: 'Damper night' } }), 'Damper night'],
];

only("hello says so: features has web-allow-list", async () => {
  const p = await joinAs(T, 'Fia');
  assert.ok((await p.call('GET', '/api/v1/hello')).json.features.includes('web-allow-list'));
});

only("a household-shared record outside the allow-list isn't named or shown, only counted, but Download data has it", async () => {
  for (const [app, coll, make, words] of NOT_SHOWN) {
    const p = await joinAs(T, `Owner of ${coll}`, { app });
    const r = await sync(p, make(p));
    assert.equal(r.ok, true, `${coll}: ${JSON.stringify(r)}`);
    assert.equal(r.share, 'household', coll);
    // the phone's household sees it, as ever
    const other = await joinAs(T, `Family for ${coll}`, { app });
    const seen = (await other.call('GET', `/api/v1/sync?c=${coll}&since=0`)).json.changes;
    assert.ok(seen.some((x) => x.id === make(p).id), `${coll}: synced to the family`);
    // the web page: not in the list, not named anywhere in it, only counted
    const list = (await T.web('GET', `/api/v1/web/list/${coll}`)).json;
    assert.ok(!list.items.some((x) => x.id === make(p).id), `${coll}: not listed`);
    assert.ok(!JSON.stringify(list).includes(words), `${coll}: never named`);
    assert.ok(list.private >= 1, `${coll}: counted`);
    // Download data: everyone's, and that person's, both have it
    const all = await T.web('GET', `/api/v1/web/download/${coll}`);
    assert.equal(all.status, 200, coll);
    assert.ok(all.buf.includes(Buffer.from(words)), `${coll}: in everyone's download`);
    const one = await T.web('GET', `/api/v1/web/download/${coll}?person=${p.person}`);
    assert.equal(one.status, 200, coll);
    assert.ok(one.buf.includes(Buffer.from(words)), `${coll}: in the person's download`);
  }
});

only("a recording shared with everyone: no transcript and no search on the web page", async () => {
  const p = await joinAs(T, 'Rory', { app: 'recorder' });
  const id = `${pre(p)}.rec2`;
  await sync(p, { c: 'recordings', id, share: 'household', data: { name: 'Bilby meeting', transcript: [[0, 1000, 'the bandicoot spoke']] } });
  assert.equal((await T.web('GET', `/api/v1/web/recordings/${id}/transcript?as=txt`)).status, 404);
  assert.deepEqual((await T.web('GET', '/api/v1/web/recordings/search?q=bandicoot')).json.items, []);
});

only("Recently deleted puts one back without naming it", async () => {
  const p = await joinAs(T, 'Della', { app: 'recipes' });
  const id = `${pre(p)}.r9`;
  const r = await sync(p, { c: 'recipes', id, share: 'household', data: { name: 'Lamington slice' } });
  assert.equal((await sync(p, { c: 'recipes', id, base: r.rev, deleted: true })).ok, true);
  const it = (await T.web('GET', '/api/v1/web/deleted')).json.items.find((x) => x.id === id);
  assert.equal(it.name, 'Private');
  assert.equal(it.hidden, true);
  assert.ok(!JSON.stringify(it).includes('Lamington'));
  assert.equal((await T.web('POST', '/api/v1/web/deleted/restore', { c: 'recipes', id })).status, 200);
});

only('the allow-list is still shown: family calendars and their events, family contacts, household notes', async () => {
  const c = await joinAs(T, 'Cleo', { app: 'calendar' });
  await sync(c, [
    { c: 'calendars', id: `${pre(c)}.cal1`, share: 'household', data: { name: 'Kookaburra club' } },
    { c: 'calendars', id: `${pre(c)}.cal2`, share: 'household:view', data: { name: 'Magpie season' } },
    { c: 'calendars', id: `${pre(c)}.cal3`, data: { name: 'Private diary' } },
  ]);
  const cals = (await T.web('GET', '/api/v1/web/list/calendars')).json;
  const names = cals.items.map((x) => x.label);
  assert.ok(names.includes('Kookaburra club'));
  assert.ok(names.includes('Magpie season'));
  assert.ok(!JSON.stringify(cals).includes('Private diary'));
  const t = await joinAs(T, 'Tess', { app: 'talk' });
  await sync(t, { c: 'contacts', id: `${pre(t)}.k1`, share: 'household', data: { name: { display: 'Nana Rosella' } } });
  assert.ok((await T.web('GET', '/api/v1/web/list/contacts')).json.items.some((x) => x.label === 'Nana Rosella'));
  const made = (await T.web('POST', '/api/v1/web/items/notes', { title: 'Bin night', text: 'Tuesday' })).json;
  assert.ok((await T.web('GET', '/api/v1/web/list/notes')).json.items.some((x) => x.id === made.id));
});
