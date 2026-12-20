// Tests that can only be done from inside the Node server (test/blackbox/README.md): each says why. They run with
// `npm test`, and are skipped when the suite is pointed at another server (PLENTY_TEST_URL), such as the Rust one.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { openStore } from '../src/store.mjs';
import { hashPassphrase } from '../src/auth.mjs';
import { testFixturesRefusal } from '../src/server.mjs';

const skip = process.env.PLENTY_TEST_URL ? 'Node-only: inside the Node server' : false;

// Why Node-only: a migration from data older than today's (0.4 moved the household passphrase to the first admin).
// Every server running today has already done it; the Rust server only opens today's data (Rust plan §6, rule 2).
test('an old household passphrase becomes the first admin\'s', { skip }, () => {
  const d = mkdtempSync(join(tmpdir(), 'pc-old-'));
  try {
    const S = openStore(d, { env: {} });
    const old = hashPassphrase('the old household one');
    const p = S.addPerson('Declan', true);
    S.addPerson('Emily');
    S.setHouse({ name: 'Home', pass: old });
    assert.equal(S.migratePassphrase(), true);
    assert.equal(S.house().pass, undefined, 'household passphrase dropped');
    assert.deepEqual(S.passOf(p.id), old);
    assert.equal(S.migratePassphrase(), false, 'only once');
    S.db.close();
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});

// Why Node-only: the guarded fetch itself (fetchguard.mjs, net.mjs). It looks up every address a name has and checks
// each redirect before connecting; the black-box server's pretend web stands in for the whole network (names and
// redirects included), so these can't be seen from outside. The Rust server has the same checks as its own tests.
test('F-02: the guarded fetch checks every address a name has, and plain addresses, before connecting', { skip }, async () => {
  const { guardedGet } = await import('../src/fetchguard.mjs');
  const { fetchableAddress } = await import('../src/net.mjs');
  await assert.rejects(guardedGet('http://localhost:9/x'), (e) => e.code === 'blocked');
  await assert.rejects(guardedGet('http://127.0.0.1:9/x'), (e) => e.code === 'blocked');
  await assert.rejects(guardedGet('http://[::ffff:7f00:1]:9/x'), (e) => e.code === 'blocked');
  await assert.rejects(guardedGet('http://169.254.169.254/', { home: true }), (e) => e.code === 'blocked');
  for (const a of ['10.1.2.3', '172.17.0.1', '192.168.1.1', '100.64.0.1', 'fd00::1', 'fe80::1', '::1', '0.0.0.0', '::ffff:10.0.0.1', '64:ff9b::a9fe:a9fe']) assert.equal(fetchableAddress(a), false, a);
  for (const a of ['1.1.1.1', '2606:4700:4700::1111', '8.8.8.8']) assert.equal(fetchableAddress(a), true, a);
  assert.equal(fetchableAddress('192.168.1.1', { home: true }), true);
});

// Why Node-only: as above (the guard's name lookups and redirect checks, with the real network).
test('F-02: a link from before 0.20.0 whose name means this server isn\'t fetched; redirects are checked, even for an admin', { skip }, async () => {
  const { startServer, joinAs } = await import('./secure-lib.mjs');
  const { createServer } = await import('node:http');
  const hits = [];
  const inside = createServer((q, s) => {
    hits.push(q.url);
    if (q.url.startsWith('/hop')) {
      s.writeHead(302, { Location: 'http://169.254.169.254/latest/meta-data/' });
      return s.end();
    }
    s.writeHead(200, { 'Content-Type': 'text/calendar' });
    s.end('BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nSUMMARY:Inside\r\nDTSTART:20270101T000000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n');
  });
  await new Promise((r) => inside.listen(0, '127.0.0.1', r));
  const port = inside.address().port;
  const T = await startServer();
  try {
    const mal = await joinAs(T, 'Mallory02');
    const mine = (n) => `${mal.id.slice(0, 12)}.${n}`;
    T.S.putRecord({ coll: 'calendars', id: mine(10), owner: mal.person, share: 'private', deleted: false, data: { name: 'x', kind: 'link', url: `http://localhost:${port}/old.ics` }, by: mal.id });
    const r = await mal.call('POST', '/api/v1/links/refresh', { calendar: mine(10) });
    assert.equal(r.status, 200);
    assert.equal(r.json.ok, false);
    assert.match(r.json.error, /public address on the internet/);
    assert.ok(!/answered|reach|time/.test(r.json.error));
    // the minute timer doesn't fetch it either
    await T.app.links.tick();
    assert.deepEqual(hits, []);
    // every redirect is checked, and cloud metadata is never fetched, even for an admin
    const hop = await T.web('POST', '/api/v1/web/links', { name: 'Hop', url: `http://127.0.0.1:${port}/hop` });
    assert.equal(hop.status, 400);
    assert.equal(hop.json.error, 'link-address');
  } finally {
    inside.close();
    await T.close();
  }
});

// Why Node-only: how the PLENTY_TRUSTED_PROXIES setting is read, word by word (net.mjs). From outside, only its effect
// shows (security2: forwarded addresses believed only from a trusted proxy).
test('F-07: a proxy list keeps what it can read and names what it can\'t', { skip }, async () => {
  const { parseProxies } = await import('../src/net.mjs');
  assert.deepEqual(parseProxies('172.18.0.5, 10.0.0.0/8 nonsense').bad, ['nonsense']);
});

// Why Node-only: a migration from data older than today's (0.20.0 sealed names, settings and the log that were plain).
// Every server running today has already done it; the Rust server only opens today's data (Rust plan §6, rule 2).
test('F-08: a server from before 0.20.0 has its plain names, settings and log sealed when it starts, and the log is kept 90 days', { skip }, async () => {
  let clock = Date.UTC(2026, 0, 1);
  const { startServer } = await import('./secure-lib.mjs');
  const V = await startServer({ now: () => clock });
  try {
    const db = V.S.db;
    db.prepare("UPDATE people SET name = 'Plain Name' WHERE id = ?").run(V.adminId);
    db.prepare("INSERT INTO log (ts, kind, detail) VALUES (?, 'old', '{\"ip\":\"203.0.113.1\"}')").run(clock - 100 * 86_400_000);
    db.prepare("INSERT INTO log (ts, kind, detail) VALUES (?, 'recent', '{\"ip\":\"203.0.113.2\"}')").run(clock);
    db.prepare("INSERT OR REPLACE INTO meta (k, v) VALUES ('plainkey', '{\"x\":\"PLAIN-SETTING\"}')").run();
    await new Promise((r) => V.app.server.close(r));
    V.S.close();
    const { makeServer } = await import('../src/server.mjs');
    const again = makeServer({ dataDir: V.dir, env: { PLENTY_SETUP_CODE: 'ABCD-EFGH-IJKL' }, log: () => {}, timers: false, now: () => clock });
    const raw = JSON.stringify([again.store.db.prepare('SELECT name FROM people').all(), again.store.db.prepare('SELECT detail FROM log').all(), again.store.db.prepare('SELECT v FROM meta').all()]);
    assert.ok(!raw.includes('Plain Name') && !raw.includes('203.0.113.2') && !raw.includes('PLAIN-SETTING'), raw);
    assert.equal(again.store.person(V.adminId).name, 'Plain Name');
    assert.deepEqual(again.store.meta.get('plainkey'), { x: 'PLAIN-SETTING' });
    const kinds = again.store.log().map((l) => l.kind);
    assert.ok(kinds.includes('recent') && !kinds.includes('old'), 'older than 90 days: gone');
    clock += 91 * 86_400_000;
    again.store.pruneLog();
    assert.ok(!again.store.log().some((l) => l.kind === 'recent'));
    again.store.close();
  } finally {
    const { rmSync } = await import('node:fs');
    rmSync(V.dir, { recursive: true, force: true });
  }
});

// Why Node-only: a migration from data older than today's (a server from before 0.21.0 had no list of which apps
// sync; it gets one from what it already syncs). Every server running today has done it; the Rust server only opens
// today's data (Rust plan §6, rule 2).
test('an old server (before 0.21.0) keeps the apps it already syncs', { skip }, async () => {
  const { startServer, joinAs } = await import('./secure-lib.mjs');
  const { makeApps } = await import('../src/apps.mjs');
  const U = await startServer();
  try {
    const h = U.S.house();
    delete h.apps;
    U.S.setHouse(h);
    await joinAs(U, 'Cal', { app: 'calendar' });
    U.S.putRecord({ coll: 'recipes', id: 'r1', owner: 'x', share: 'private', deleted: false, data: { name: 'Soup' }, by: null });
    makeApps(U.S).migrate();
    assert.deepEqual(Object.keys(U.S.house().apps).sort(), ['calendar', 'recipes']);
  } finally {
    await U.close();
  }
});

// (moved from blackbox.test.mjs in 0.35.0: it calls the Node server's own function; the Rust server's is
// config::test_fixtures_refusal, with its unit test)
test('the test switch is refused in production and inside containers', () => {
  const none = () => false;
  assert.equal(testFixturesRefusal({}, none), null);
  assert.equal(testFixturesRefusal({ PLENTY_TEST_FIXTURES: '1', NODE_ENV: 'test' }, none), null);
  assert.match(testFixturesRefusal({ PLENTY_TEST_FIXTURES: '1', NODE_ENV: 'production' }, none), /never allowed with NODE_ENV=production/);
  assert.match(testFixturesRefusal({ PLENTY_TEST_FIXTURES: 'yes' }, (p) => p === '/.dockerenv'), /inside a container/);
  assert.match(testFixturesRefusal({ PLENTY_TEST_FIXTURES: 'true' }, (p) => p === '/run/.containerenv'), /inside a container/);
  assert.equal(testFixturesRefusal({ PLENTY_TEST_FIXTURES: '0', NODE_ENV: 'production' }, none), null);
});
