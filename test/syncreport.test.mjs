// 0.35.3: hello's `you.apps[]` says each app's last sync on this phone (feature `sync-report`): the records in its last
// fetch (every page of it), in its last send, and how many the server refused, beside when it synced. The Plenty
// Connect app's Home draws "Synced 20 minutes ago · 14 things" from it (Plenty Core's `client::app_reports`).
// The Rust server only (the Node server stays 0.22.0): skipped there.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync } from './blackbox/lib.mjs';

let T;
let on = false;
before(async () => {
  T = await startServer();
  const p = await joinAs(T, 'Probe');
  on = ((await p.call('GET', '/api/v1/hello')).json.features ?? []).includes('sync-report');
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!on) return t.skip('this server has no sync-report (the Node server stays 0.22.0)');
  return fn(t);
});

only("each app on a phone has its last fetch, send and refusals in hello", async () => {
  const g = 'a9a9a9a9a9a9a9a9';
  const notes = await joinAs(T, 'Rae', { app: 'notes', group: g });
  const todo = await joinAs(T, 'Rae', { person: notes.person, app: 'todo', group: g });
  const pre = `${notes.id.slice(0, 12)}.`;
  const res = await sync(notes, [
    { c: 'notes', id: `${pre}1`, base: 0, data: { kind: 'note', title: 'One' } },
    { c: 'notes', id: `${pre}2`, base: 0, data: { kind: 'note', title: 'Two' } },
    { c: 'notes', id: 'not an id', base: 0, data: { kind: 'note', title: 'Refused' } },
  ]);
  assert.deepEqual(res.map((r) => r.ok === true), [true, true, false], JSON.stringify(res));
  // a fetch of two pages counts both
  let r = await notes.call('GET', '/api/v1/sync?c=notes&since=0&limit=1');
  assert.equal(r.json.more, true);
  r = await notes.call('GET', `/api/v1/sync?c=notes&since=${r.json.until}&limit=500`);
  assert.equal(r.json.more, false);
  const hi = (await todo.call('GET', '/api/v1/hello?app=todo')).json;
  const n = hi.you.apps.find((a) => a.app === 'notes');
  assert.deepEqual({ got: n.got, sent: n.sent, refused: n.refused }, { got: 2, sent: 3, refused: 1 });
  assert.ok(n.synced > 0);
  const t = hi.you.apps.find((a) => a.app === 'todo');
  assert.deepEqual({ got: t.got, sent: t.sent, refused: t.refused }, { got: 0, sent: 0, refused: 0 }, 'not synced yet');
  // the next round's fetch starts again
  await notes.call('GET', `/api/v1/sync?c=notes&since=${r.json.until}&limit=500`);
  const again = (await notes.call('GET', '/api/v1/hello?app=notes')).json.you.apps.find((a) => a.app === 'notes');
  assert.equal(again.got, 0);
});
