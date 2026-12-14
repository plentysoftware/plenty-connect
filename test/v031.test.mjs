// 0.31.0 (the Rust server only; the Node server stays 0.22.0, so these are skipped under `npm test`): Plenty
// Calendar's saved shifts, each person's storage set by an admin, backups of any size kept as files, and Plenty
// Warranty's receipts on their own in Download data. Music's "your request is ready" is in music.test.mjs.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync, recordAs } from './blackbox/lib.mjs';

// Run only against a server that lists 0.31.0's features (the Rust server); the Node server stays 0.22.0.
let T;
let web;
let has031 = false;
before(async () => {
  T = await startServer();
  web = (method, path, body) => T.web(method, path, body);
  const p = await joinAs(T, 'Probe', { app: 'notes' });
  has031 = ((await p.call('GET', '/api/v1/hello?app=notes')).json.features ?? []).includes('storage-per-person');
});
const only031 = (name, fn) => test(name, async (t) => {
  if (!has031) return t.skip('this server is older than 0.31.0 (the Node server stays 0.22.0)');
  return fn(t);
});
after(async () => {
  if (T) await T.close();
});

only031('the server says what 0.31.0 adds', async () => {
  const p = await joinAs(T, 'Hana', { app: 'calendar' });
  const hi = (await p.call('GET', '/api/v1/hello?app=calendar')).json;
  for (const f of ['shifts', 'storage-per-person', 'backup-any-size', 'music-requests-ready']) assert.ok(hi.features.includes(f), f);
  assert.ok(hi.collections.includes('shifts'));
});

only031('saved shifts are always a person\'s own, and never reach anyone else', async () => {
  const a = await joinAs(T, 'Shay', { app: 'calendar' });
  const b = await joinAs(T, 'Sid', { app: 'calendar' });
  const shift = { kind: 'shift', name: 'Morning', start: '06:00', end: '14:30', calendar: 'x', colour: '#FF6B5B' };
  // asking to share it is quietly kept private, as Weather's records are
  const ok = await sync(a, { c: 'shifts', id: `${a.person}.shift.1`, base: 0, share: 'household', data: shift });
  assert.equal(ok.ok, true, JSON.stringify(ok));
  assert.equal((await recordAs(a, 'shifts', `${a.person}.shift.1`)).share, 'private');
  assert.equal((await recordAs(a, 'shifts', `${a.person}.shift.1`)).data.name, 'Morning');
  assert.equal(await recordAs(b, 'shifts', `${a.person}.shift.1`), null);
  // a calendar on an old phone is untouched: nothing new appears in `calendars`
  assert.equal(await recordAs(a, 'calendars', `${a.person}.shift.1`), null);
});

only031('an admin sets each person\'s storage; 0 means no limit', async () => {
  const p = await joinAs(T, 'Polly', { app: 'notes' });
  const me = async () => (await web('GET', '/api/v1/web/users')).json.users.find((u) => u.id === p.person).storage;
  const before = await me();
  assert.equal(before.ownGb, null, 'the server\'s own limit to start with');
  assert.equal(before.limit, 20 * 1024 ** 3);
  // a tiny limit: a big note no longer fits, in plain words, with their own limit
  assert.equal((await web('PATCH', `/api/v1/web/people/${p.person}`, { storageGb: 2048 / 1024 ** 3 })).status, 200);
  const big = await sync(p, { c: 'notes', id: `${p.id}.big`, base: 0, data: { title: 'Big', text: 'x'.repeat(4096) } });
  assert.equal(big.error, 'full', JSON.stringify(big));
  assert.match(big.message, /ask whoever runs the server to give you more room/);
  // no limit
  assert.equal((await web('PATCH', `/api/v1/web/people/${p.person}`, { storageGb: 0 })).status, 200);
  assert.equal((await me()).limit, 0);
  assert.equal((await sync(p, { c: 'notes', id: `${p.id}.big`, base: 0, data: { title: 'Big', text: 'x'.repeat(4096) } })).ok, true);
  // nonsense is refused
  const bad = await web('PATCH', `/api/v1/web/people/${p.person}`, { storageGb: -1 });
  assert.equal(bad.status, 400);
  assert.equal(bad.json.error, 'storage');
});

only031('a backup of any size is kept as its file, listed with it, counted once, and the oldest go past 10', async () => {
  const p = await joinAs(T, 'Bea', { app: 'notes' });
  const used = async () => (await web('GET', '/api/v1/web/users')).json.users.find((u) => u.id === p.person).storage.used;
  const ids = [];
  for (let i = 0; i < 11; i++) {
    const up = await p.call('PUT', '/api/v1/files', null, { raw: Buffer.from(`a locked backup ${i} `.repeat(50)), headers: { 'X-Plenty-Type': 'application/octet-stream' } });
    assert.equal(up.status, 200, JSON.stringify(up.json));
    const r = await p.call('POST', '/api/v1/backups/file', { app: 'notes', name: `plenty-notes-${i}.zip.locked`, hash: up.json.hash });
    assert.equal(r.status, 200, JSON.stringify(r.json));
    ids.push(r.json.id);
    await T.advance(1000);
  }
  const list = (await p.call('GET', '/api/v1/backups')).json.backups;
  assert.equal(list.length, 10, 'the newest 10 are kept');
  assert.ok(!list.some((b) => b.id === ids[0]), 'the oldest went');
  assert.ok(list.every((b) => typeof b.file === 'string' && b.file.length === 43));
  const one = await p.call('GET', `/api/v1/backups/${list[0].id}`);
  assert.equal(one.status, 409);
  assert.equal(one.json.error, 'use-file');
  assert.equal(one.json.file, list[0].file);
  const part = await p.call('GET', `/api/v1/files/${list[0].file}?offset=0&length=16`);
  assert.equal(part.status, 200);
  // counted once: the files, not the backups' sizes as well
  const files = list.reduce((n, b) => n + b.size, 0);
  assert.ok(await used() < files * 2, 'not counted twice');
  // a hash that isn't theirs (or isn't there) is refused in plain words
  const none = await p.call('POST', '/api/v1/backups/file', { app: 'notes', hash: 'A'.repeat(43) });
  assert.equal(none.status, 404);
  assert.match(none.json.message, /isn't on the server yet/);
});

only031('receipts on their own go in Warranty\'s download as receipts.json, with their files', async () => {
  const w = await joinAs(T, 'Wren', { app: 'warranty' });
  const up = await w.call('PUT', '/api/v1/files', null, { raw: Buffer.from('%PDF-1.4 a receipt of its own'), headers: { 'X-Plenty-Type': 'application/pdf' } });
  assert.equal(up.status, 200);
  const r = await sync(w, { c: 'warranties', id: `${w.person}.r1`, base: 0, data: { kind: 'receipt', shop: 'JB Hi-Fi', date: '2026-12-01', price: 99, file: { id: 'bbbbbbbb-1111-2222-3333-444444444444', name: 'r.pdf', kind: 'receipt', mime: 'application/pdf', hash: up.json.hash, size: 29 } } });
  assert.equal(r.ok, true, JSON.stringify(r));
  const dl = await web('GET', '/api/v1/web/download/warranties');
  assert.equal(dl.status, 200);
  assert.ok(dl.buf.includes(Buffer.from('receipts.json')));
  assert.ok(dl.buf.includes(Buffer.from('files/bbbbbbbb-1111-2222-3333-444444444444.pdf')));
});
