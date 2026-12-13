// 0.20.0, Plenty Music: the household's Jellyfin (or Emby) set up once, people linked to their users there, Quick
// Connect approved by the server, and "Carry on elsewhere". Jellyfin here is a stand-in (fetchFn).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
// Black-box: the server is reached only over HTTP (test/blackbox); Jellyfin answers through the pretend web.
import { startServer, joinAs, webOf } from './blackbox/lib.mjs';

/** Nothing in the database or its write-ahead log holds [text] in plain. */
const sealedOnDisk = async (T, text) => {
  for (const name of ['plenty.db', 'plenty.db-wal']) {
    const bytes = await T.dataFile(name);
    if (bytes && bytes.includes(Buffer.from(text))) return false;
  }
  return true;
};
/** When the web page says phone [id] last synced. */
const syncedOf = async (T, id) => (await T.web('GET', '/api/v1/web/overview')).json.phones.find((d) => d.id === id).synced;

const KEY = 'jellyfin-admin-api-key-0123456789';
const jf = { users: [{ Id: 'u-alice', Name: 'Alice' }, { Id: 'u-sam', Name: 'Sam' }, { Id: 'u-kid', Name: 'Kid' }], quickConnect: true, authorize: 204, calls: [] };
const fetchFn = async (url, opts = {}) => {
  const u = new URL(url);
  const token = opts.headers?.['X-Emby-Token'];
  jf.calls.push({ method: opts.method ?? 'GET', path: u.pathname + u.search, token });
  const out = (status, x) => ({ ok: status >= 200 && status < 300, status, text: async () => (x === undefined ? '' : JSON.stringify(x)), json: async () => x });
  if (token !== KEY) return out(401, { error: 'no' });
  if (u.pathname === '/System/Info') return out(200, { Version: '10.10.3', ServerName: 'Home' });
  if (u.pathname === '/Users') return out(200, jf.users);
  if (u.pathname === '/QuickConnect/Enabled') return out(200, jf.quickConnect);
  if (u.pathname === '/QuickConnect/Authorize') return out(jf.authorize, jf.authorize === 204 ? undefined : { error: 'x' });
  return out(404, {});
};

let T;
let web;
let server;
before(async () => {
  T = await startServer({ fetchFn });
  web = webOf(T);
});
after(async () => {
  await T.close();
});

test('an admin adds Jellyfin: the key is checked, sealed, and never in any answer; people are matched by name to start with', async () => {
  const sam = await joinAs(T, 'Sam', { app: 'music' });
  const bad = await web('PUT', '/api/v1/web/music/servers', { kind: 'jellyfin', name: 'Jellyfin', url: 'http://192.168.1.10:8096', key: 'wrong' });
  assert.equal(bad.status, 400);
  const r = await web('PUT', '/api/v1/web/music/servers', { kind: 'jellyfin', name: 'Jellyfin', url: 'http://192.168.1.10:8096/', awayUrl: 'https://jf.example.com', key: KEY });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  server = r.json.servers[0];
  assert.equal(server.kind, 'jellyfin');
  assert.equal(server.url, 'http://192.168.1.10:8096');
  assert.equal(server.awayUrl, 'https://jf.example.com');
  assert.equal(server.selfPick, true, 'let people pick who they are: on by default');
  assert.equal(server.quickConnect, true);
  assert.deepEqual(server.users.map((u) => u.name), ['Alice', 'Sam', 'Kid']);
  assert.deepEqual(server.links[T.adminId], { id: 'u-alice', name: 'Alice' });
  assert.deepEqual(server.links[sam.person], { id: 'u-sam', name: 'Sam' });
  const everything = JSON.stringify([r.json, (await web('GET', '/api/v1/web/music')).json, (await sam.call('GET', '/api/v1/music/accounts')).json, (await sam.call('GET', '/api/v1/music/config')).json]);
  assert.ok(!everything.includes(KEY), 'the key is never in an answer');
  assert.ok(await sealedOnDisk(T, KEY), 'nor readable on disk');
  // an away address must be https
  assert.equal((await web('PATCH', `/api/v1/web/music/servers/${server.id}`, { awayUrl: 'http://jf.example.com' })).status, 400);
});

test('accounts: me when linked; free users only when people may pick', async () => {
  const sam = (await web('GET', '/api/v1/web/overview')).json.people.find((x) => x.name === 'Sam');
  const kid = await joinAs(T, 'Junior', { app: 'music' });
  const mine = (await kid.call('GET', '/api/v1/music/accounts')).json.accounts[0];
  assert.equal(mine.me, null);
  assert.deepEqual(mine.users, [{ id: 'u-kid', name: 'Kid' }], 'only users nobody is linked to');
  assert.equal(mine.selfPick, true);
  assert.equal(mine.quickConnect, true);
  assert.equal(mine.url, 'http://192.168.1.10:8096');
  assert.ok(sam);
  // picking off: nobody learns the server's users
  await web('PATCH', `/api/v1/web/music/servers/${server.id}`, { selfPick: false });
  assert.deepEqual((await kid.call('GET', '/api/v1/music/accounts')).json.accounts[0].users, []);
  const no = await kid.call('POST', '/api/v1/music/accounts/link', { account: server.id, code: 'ABC123', userId: 'u-kid' });
  assert.equal(no.status, 403);
  assert.equal(no.json.error, 'not-linked');
  await web('PATCH', `/api/v1/web/music/servers/${server.id}`, { selfPick: true });
});

test('link: picking a free user claims it, then the server approves the Quick Connect code for that user', async () => {
  const kid = await joinAs(T, 'Kiddo', { app: 'music' });
  // someone else's user is refused
  const taken = await kid.call('POST', '/api/v1/music/accounts/link', { account: server.id, code: 'ABC123', userId: 'u-sam' });
  assert.equal(taken.status, 403);
  assert.equal(taken.json.error, 'taken');
  const ok = await kid.call('POST', '/api/v1/music/accounts/link', { account: server.id, code: 'ABC123', userId: 'u-kid' });
  assert.equal(ok.status, 200, JSON.stringify(ok.json));
  assert.deepEqual(ok.json, { ok: true, user: { id: 'u-kid', name: 'Kid' } });
  const auth = jf.calls.filter((c) => c.path.startsWith('/QuickConnect/Authorize')).pop();
  assert.equal(auth.method, 'POST');
  assert.equal(auth.path, '/QuickConnect/Authorize?code=ABC123&userId=u-kid');
  // the pick shows on the web page, and the user isn't offered to anyone else now
  assert.deepEqual((await web('GET', '/api/v1/web/music')).json.servers[0].links[kid.person], { id: 'u-kid', name: 'Kid' });
  const other = await joinAs(T, 'Latecomer', { app: 'music' });
  assert.deepEqual((await other.call('GET', '/api/v1/music/accounts')).json.accounts[0].users, []);
  // linked already: me is used, whatever userId says
  const again = await kid.call('POST', '/api/v1/music/accounts/link', { account: server.id, code: 'XYZ789', userId: 'u-alice' });
  assert.deepEqual(again.json.user, { id: 'u-kid', name: 'Kid' });
  assert.deepEqual((await kid.call('GET', '/api/v1/music/accounts')).json.accounts[0].me, { id: 'u-kid', name: 'Kid' });
});

test('link: Quick Connect off is a plain 403; Jellyfin refusing the admin key\'s approval is a 409 so the phone falls back', async () => {
  const sam = await joinAs(T, 'Sammy', { app: 'music' });
  await web('PATCH', `/api/v1/web/music/servers/${server.id}`, { links: { [sam.person]: 'u-alice' } });
  jf.quickConnect = false;
  const off = await sam.call('POST', '/api/v1/music/accounts/link', { account: server.id, code: 'ABC123' });
  assert.equal(off.status, 403);
  assert.match(off.json.message, /Quick Connect is off/);
  jf.quickConnect = true;
  jf.authorize = 403;
  const refused = await sam.call('POST', '/api/v1/music/accounts/link', { account: server.id, code: 'ABC123' });
  assert.equal(refused.status, 409);
  assert.match(refused.json.message, /password/);
  jf.authorize = 204;
  // a code that isn't one
  assert.equal((await sam.call('POST', '/api/v1/music/accounts/link', { account: server.id, code: 'no!' })).status, 400);
  // 10 tries a minute
  let status = 200;
  for (let i = 0; i < 12 && status !== 429; i++) status = (await sam.call('POST', '/api/v1/music/accounts/link', { account: server.id, code: 'ABC123' })).status;
  assert.equal(status, 429);
});

test('an admin links people (one person to a user) on the Music tab; Emby has no Quick Connect', async () => {
  const a = await joinAs(T, 'Moved', { app: 'music' });
  await web('PATCH', `/api/v1/web/music/servers/${server.id}`, { links: { [a.person]: 'u-kid' } });
  const st = (await web('GET', '/api/v1/web/music')).json.servers[0];
  assert.deepEqual(st.links[a.person], { id: 'u-kid', name: 'Kid' });
  assert.equal(Object.values(st.links).filter((l) => l.id === 'u-kid').length, 1, 'whoever had Kid before isn\'t linked any more');
  assert.equal((await web('PATCH', `/api/v1/web/music/servers/${server.id}`, { links: { [a.person]: 'u-nobody' } })).status, 400);
  await web('PATCH', `/api/v1/web/music/servers/${server.id}`, { links: { [a.person]: null } });
  assert.equal((await web('GET', '/api/v1/web/music')).json.servers[0].links[a.person], undefined);
  const emby = await web('PUT', '/api/v1/web/music/servers', { kind: 'emby', name: 'Emby', url: 'http://192.168.1.11:8096', key: KEY });
  const e = emby.json.servers.find((x) => x.kind === 'emby');
  assert.equal(e.quickConnect, false);
  const p = await joinAs(T, 'Embyone', { app: 'music' });
  const r = await p.call('POST', '/api/v1/music/accounts/link', { account: e.id, code: 'ABC123', userId: 'u-kid' });
  assert.equal(r.status, 409);
  assert.equal((await web('DELETE', `/api/v1/web/music/servers/${e.id}`)).status, 200);
});

test('deleting a person takes their now playing and frees their music-server user; both are in the download first', async () => {
  const p = await joinAs(T, 'Leaver', { app: 'music' });
  await web('PATCH', `/api/v1/web/music/servers/${server.id}`, { links: { [p.person]: 'u-kid' } });
  await p.call('PUT', '/api/v1/music/nowplaying', { deviceId: 'leaver-install-1', device: 'Phone', items: [], index: 0, positionMs: 0 });
  const first = JSON.parse((await T.req('GET', `/api/v1/web/download/music?person=${p.person}`, { headers: { Cookie: T.cookie, Origin: T.base } })).buf);
  assert.equal(first.nowPlaying.length, 1);
  assert.deepEqual(first.serverLinks, [{ server: 'Jellyfin', kind: 'jellyfin', user: { id: 'u-kid', name: 'Kid' } }]);
  await web('DELETE', `/api/v1/web/people/${p.person}?data=delete`);
  await web('DELETE', `/api/v1/web/people/${p.person}?now=1`);
  const after = await T.req('GET', `/api/v1/web/download/music?person=${p.person}`, { headers: { Cookie: T.cookie, Origin: T.base } });
  assert.ok(after.status !== 200 || JSON.parse(after.buf).nowPlaying.length === 0, 'their now playing went with them');
  assert.equal((await web('GET', '/api/v1/web/music')).json.servers[0].links[p.person], undefined);
  // the People tab: who each person is on the music server, and their requests
  const users = (await web('GET', '/api/v1/web/users')).json.users;
  assert.ok(Array.isArray(users[0].music.links));
  assert.ok(Array.isArray(users[0].music.requests));
});

// The tests below start a fresh server of their own. Against one separately started server (PLENTY_TEST_URL) that
// resets it, so they come last in this file.

test('accounts: nothing set up, an empty list', async () => {
  const U = await startServer({ fetchFn });
  try {
    const p = await joinAs(U, 'Lonely', { app: 'music' });
    assert.deepEqual((await p.call('GET', '/api/v1/music/accounts')).json, { accounts: [] });
  } finally {
    await U.close();
  }
});

test('now playing: per person and device (replacing that device\'s last), newest first, at most 400 songs, gone after 7 days', async () => {
  const U = await startServer({ fetchFn, now: Date.now() });
  try {
    let t = await U.now();
    const me = await joinAs(U, 'Player', { app: 'music' });
    const them = await joinAs(U, 'Other', { app: 'music' });
    const items = [{ server: 'jellyfin:http://jf#u1', id: 's1', title: 'Song', artist: 'Band', album: 'LP', durationMs: 200000 }];
    const put = (p, deviceId, extra = {}) => p.call('PUT', '/api/v1/music/nowplaying', { deviceId, device: 'Google Pixel 6a', items, index: 0, positionMs: 1000, at: t, from: 'Home', ...extra });
    assert.equal((await put(me, 'install-aaaa-1111')).status, 200);
    const synced = await syncedOf(U, me.id);
    t = await U.advance(1000);
    assert.equal((await put(me, 'install-bbbb-2222', { positionMs: 5000 })).status, 200);
    t = await U.advance(1000);
    assert.equal((await put(me, 'install-aaaa-1111', { positionMs: 9000 })).status, 200);
    const s = (await me.call('GET', '/api/v1/music/nowplaying')).json.sessions;
    assert.deepEqual(s.map((x) => [x.deviceId, x.positionMs]), [['install-aaaa-1111', 9000], ['install-bbbb-2222', 5000]]);
    assert.deepEqual(s[0].items, items);
    // nobody else sees it
    assert.deepEqual((await them.call('GET', '/api/v1/music/nowplaying')).json.sessions, []);
    // not a sync: the web page's last sync doesn't move
    assert.equal(await syncedOf(U, me.id), synced);
    // limits
    assert.equal((await put(me, 'short')).status, 400);
    assert.equal((await put(me, 'install-cccc-3333', { items: Array.from({ length: 401 }, () => items[0]) })).status, 413);
    assert.equal((await put(me, 'install-cccc-3333', { items: Array.from({ length: 400 }, () => items[0]) })).status, 200);
    // in "download first", sealed at rest
    const dl = JSON.parse((await U.req('GET', `/api/v1/web/download/music?person=${me.person}`, { headers: { Cookie: U.cookie, Origin: U.base } })).buf);
    assert.equal(dl.nowPlaying.length, 3);
    assert.ok(await sealedOnDisk(U, 'Google Pixel 6a'));
    // 7 days on, they're gone
    await U.advance(8 * 86_400_000);
    await U.work();
    assert.deepEqual((await me.call('GET', '/api/v1/music/nowplaying')).json.sessions, []);
    assert.equal(JSON.parse((await U.req('GET', `/api/v1/web/download/music?person=${me.person}`, { headers: { Cookie: U.cookie, Origin: U.base } })).buf).nowPlaying.length, 0);
  } finally {
    await U.close();
  }
});
