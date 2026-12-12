// The black-box helpers and fixtures themselves (test/blackbox/): a phone joins, syncs and pulls over the network
// only; the clock, the pretend web and the logs are steered through /__test/. And the guard that keeps the test
// switch out of real households (this part tests the Node code itself, so it's Node-only).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync } from './blackbox/lib.mjs';
import { testFixturesRefusal } from '../src/server.mjs';

let T;
before(async () => {
  T = await startServer();
});
after(async () => {
  await T.close();
});

test('a phone joins, syncs a record and pulls it back, over the network only', async () => {
  const bob = await joinAs(T, 'Bob');
  const r = await sync(bob, { c: 'notes', id: 'n_blackbox1', data: { title: 'Shopping' } });
  assert.equal(r.ok, true, JSON.stringify(r));
  const pulled = await bob.call('GET', '/api/v1/sync?c=notes&since=0&limit=500');
  assert.equal(pulled.status, 200);
  assert.ok(pulled.json.changes.some((c) => c.id === 'n_blackbox1' && c.data.title === 'Shopping'));
});

test('the clock can be set and moved on, and phones follow it', async () => {
  // close to now, so the web page's sign-in hasn't run out
  const at = Math.floor(Date.now() / 60_000) * 60_000 + 5 * 60_000;
  assert.equal(await T.setNow(at), at);
  assert.equal(await T.advance(60_000), at + 60_000);
  const carol = await joinAs(T, 'Carol');
  const r = await carol.call('GET', '/api/v1/hello');
  assert.equal(r.status, 200, JSON.stringify(r.json));
  // a phone whose clock is 11 minutes out is refused, as with real time
  const late = await carol.call('GET', '/api/v1/hello', null, { t: at + 60_000 - 11 * 60_000 });
  assert.equal(late.status, 401);
  assert.equal(late.json.error, 'clock');
});

test('a reset gives a fresh, empty server', async () => {
  await T.reset();
  await T.loadServerKey();
  const s = await T.req('GET', '/api/v1/health');
  assert.equal(s.status, 200);
  const setup = await T.req('POST', '/api/v1/setup', { body: { setupCode: 'ABCD-EFGH-IJKL', houseName: 'Home', yourName: 'Alice', passphrase: 'bin night kettle reef' } });
  assert.equal(setup.status, 200, JSON.stringify(setup.json));
  T.cookie = setup.headers.get('set-cookie').split(';')[0];
});

test('the logs can be read', async () => {
  const logs = await T.logs();
  assert.ok(Array.isArray(logs));
});

test('the pretend web answers the server, and sees what it sent', async () => {
  const seen = await T.fakeWeb(() => new Response('BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n', { headers: { 'Content-Type': 'text/calendar' } }));
  await T.work();
  assert.ok(Array.isArray(seen));
});

test('the test switch is refused in production and inside containers', () => {
  const none = () => false;
  assert.equal(testFixturesRefusal({}, none), null);
  assert.equal(testFixturesRefusal({ PLENTY_TEST_FIXTURES: '1', NODE_ENV: 'test' }, none), null);
  assert.match(testFixturesRefusal({ PLENTY_TEST_FIXTURES: '1', NODE_ENV: 'production' }, none), /never allowed with NODE_ENV=production/);
  assert.match(testFixturesRefusal({ PLENTY_TEST_FIXTURES: 'yes' }, (p) => p === '/.dockerenv'), /inside a container/);
  assert.match(testFixturesRefusal({ PLENTY_TEST_FIXTURES: 'true' }, (p) => p === '/run/.containerenv'), /inside a container/);
  assert.equal(testFixturesRefusal({ PLENTY_TEST_FIXTURES: '0', NODE_ENV: 'production' }, none), null);
});

test('the data-file fixture only reads inside the data folder', async () => {
  for (const name of ['../etc/passwd', '/etc/passwd', 'a/../../x', '..', '.hidden/../x', 'a//b', '']) {
    const r = await T.req('GET', `/__test/data-file?name=${encodeURIComponent(name)}`);
    assert.equal(r.status, 400, name);
  }
  assert.ok(await T.dataFile('plenty.db'), 'a plain name inside the folder works');
  assert.equal(await T.dataFile('no-such-file'), null);
});

test('a restart keeps what is on disk', async () => {
  const before = (await T.req('GET', '/api/v1/box')).json.key;
  await T.restart();
  assert.equal((await T.req('GET', '/api/v1/box')).json.key, before);
});
