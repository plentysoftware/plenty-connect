// 0.35.0: the Update button (CONN-01, CONN-02). The server knows its own version (server/Cargo.toml's), so it never
// offers what's already installed; Update asks GitHub again first and, with nothing newer, never calls the updater;
// health's `started` changes with every restart, which is what the web page waits for; and an update that didn't
// happen (no restart within 3 minutes, or the same version after one) is said in words.
// GitHub and the updater are both the suite's pretend web here. The Rust server only (health has `started`); the
// Node server stays 0.22.0, so these are skipped there.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer } from './blackbox/lib.mjs';

const TOKEN = '3f9c1a7e5b2d4c6e8a0b1d3f5e7c9a2b4d6f8e0a';
let T;
let on = false;
let latestTag = null;
let updaterCalls = [];
before(async () => {
  T = await startServer();
  on = typeof (await T.req('GET', '/api/v1/health')).json.started === 'number';
  if (!on) return;
  assert.deepEqual(await T.restartWith({ PLENTY_UPDATE_TOKEN: TOKEN, PLENTY_UPDATE_URL: 'http://updater.test:9090/' }), { ok: true });
  await T.signIn();
  await T.fakeWeb((url, call) => {
    if (url.startsWith('https://api.github.com/')) {
      return latestTag ? Response.json({ tag_name: latestTag }) : new Response('{}', { status: 503 });
    }
    updaterCalls.push(call);
    return new Response('{}', { status: 202 });
  });
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!on) return t.skip('this server\'s health has no start time (the Node server stays 0.22.0)');
  return fn(t);
});

only('the version is the one the server was built as, and the same version on GitHub is never offered', async () => {
  const h = (await T.req('GET', '/api/v1/health')).json;
  assert.match(h.version, /^\d+\.\d+\.\d+$/);
  assert.notEqual(h.version, '0.32.0', 'never the typed 0.32.0 again');
  latestTag = `v${h.version}`;
  const st = (await T.web('GET', '/api/v1/web/update?fresh=1')).json;
  assert.equal(st.version, h.version);
  assert.equal(st.latest, h.version, 'the v is read past');
  assert.equal(st.available, false);
  assert.equal(st.canUpdate, true);
  assert.equal((await T.web('GET', '/api/v1/web/overview')).json.version, h.version);
});

only('Update with nothing newer: "up to date", and the updater is never called', async () => {
  const h = (await T.req('GET', '/api/v1/health')).json;
  latestTag = `v${h.version}`;
  updaterCalls = [];
  const r = await T.web('POST', '/api/v1/web/update', {});
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.upToDate, true);
  assert.equal(r.json.version, h.version);
  assert.equal(updaterCalls.length, 0);
});

only('Update with something newer: the updater is called once; no restart in 3 minutes is said as not applied', async () => {
  latestTag = 'v99.0.0';
  updaterCalls = [];
  const st = (await T.web('GET', '/api/v1/web/update?fresh=1')).json;
  assert.equal(st.available, true);
  assert.equal(st.latest, '99.0.0');
  const r = await T.web('POST', '/api/v1/web/update', {});
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.started, true);
  assert.equal(r.json.to, '99.0.0');
  assert.equal(updaterCalls.length, 1);
  assert.equal(updaterCalls[0].url, 'http://updater.test:9090/v1/update?container=plenty-connect&async=true');
  assert.equal(updaterCalls[0].headers.authorization, `Bearer ${TOKEN}`);
  let last = (await T.web('GET', '/api/v1/web/update')).json.lastUpdate;
  assert.equal(last.result, 'waiting');
  await T.advance(4 * 60 * 1000);
  last = (await T.web('GET', '/api/v1/web/update')).json.lastUpdate;
  assert.equal(last.result, 'update-not-applied');
  assert.match(last.message, /^The updater didn't install 99\.0\.0\. If your compose file names a version/);
  const kinds = (await T.query("SELECT kind FROM log WHERE kind IN ('update', 'update-started') ORDER BY ts")).map((x) => x.kind);
  assert.deepEqual(kinds.slice(-2), ['update', 'update-started']);
});

only('a restart with an update pending: health\'s start time changes, and how it went is kept', async () => {
  const before = (await T.req('GET', '/api/v1/health')).json;
  await T.restart();
  const after = (await T.req('GET', '/api/v1/health')).json;
  assert.notEqual(after.started, before.started, 'a restart is seen without comparing versions');
  await T.signIn();
  const last = (await T.web('GET', '/api/v1/web/update')).json.lastUpdate;
  assert.equal(last.result, 'update-not-applied', 'the same version came back up: 99.0.0 wasn\'t installed');
  assert.equal(last.from, before.version);
  assert.equal(last.to, '99.0.0');
  assert.equal((await T.query("SELECT COUNT(*) AS n FROM log WHERE kind = 'update-not-applied'"))[0].n, 1);
  // seen once: another restart doesn't note it again
  await T.restart();
  await T.signIn();
  assert.equal((await T.query("SELECT COUNT(*) AS n FROM log WHERE kind = 'update-not-applied'"))[0].n, 1);
});

only('GitHub out of reach: the updater is still asked (it checks for itself)', async () => {
  latestTag = null;
  updaterCalls = [];
  const r = await T.web('POST', '/api/v1/web/update', {});
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.started, true);
  assert.equal(updaterCalls.length, 1);
});
