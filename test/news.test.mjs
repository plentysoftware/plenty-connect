// Plenty News 0.1.0 (the Rust server; skipped on a server without the `news` feature): the `news` collection, a
// shared folder's feeds following it, each person's own read marks, likes, history and Today staying their own, a
// feed's sealed login kept as it came, nothing named on the web page, and Download with an OPML file.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync, recordAs } from './blackbox/lib.mjs';

let T;
let has = false;
before(async () => {
  T = await startServer();
  const p = await joinAs(T, 'Probe', { app: 'news' });
  has = ((await p.call('GET', '/api/v1/hello?app=news')).json.features ?? []).includes('news');
});
const only = (name, fn) => test(name, async (t) => {
  if (!has) return t.skip('this server has no news (Plenty News needs the Rust server)');
  return fn(t);
});
after(async () => {
  if (T) await T.close();
});

const folder = (name, extra = {}) => ({ kind: 'folder', name, icon: 'globe', colour: '#C0432F', order: 0, ...extra });
const feed = (folderId, name, url, extra = {}) => ({ kind: 'feed', url, name, folder: folderId, order: 0, full_story: false, hidden_from_today: false, notify: false, added: Date.UTC(2026, 11, 14), ...extra });

only('the server knows News', async () => {
  const p = await joinAs(T, 'Nia', { app: 'news' });
  const hi = (await p.call('GET', '/api/v1/hello?app=news')).json;
  assert.ok(hi.collections.includes('news'));
  assert.ok(hi.features.includes('news'));
});

only('a shared folder\'s feeds follow it; read marks, likes, history and Today stay each person\'s own', async () => {
  const a = await joinAs(T, 'Ann', { app: 'news' });
  const b = await joinAs(T, 'Ben', { app: 'news' });
  const f = `${a.person}.folder.${a.id}1`;
  const lwn = `${a.person}.feed.aaa111`;
  const own = [
    { c: 'news', id: `${a.person}.read.aaa111.202612`, base: 0, share: 'household', data: { kind: 'read', feed: 'aaa111', month: '202612', keys: ['k1', 'k2'] } },
    { c: 'news', id: `${a.person}.like.k1`, base: 0, share: 'household', data: { kind: 'like', title: 'A story', link: 'https://lwn.net/Articles/1/', feed: 'aaa111', liked_at: 1 } },
    { c: 'news', id: `${a.person}.history.20261214`, base: 0, share: 'household', data: { kind: 'history', opened: [{ key: 'k1', title: 'A story', time: 1 }] } },
    { c: 'news', id: `${a.person}.today`, base: 0, share: 'household', data: { kind: 'today', show_as: 'cards', big_top: true, sort: 'newest', chips: [], mark_all_button: true } },
    { c: 'news', id: `${a.person}.saved.k1`, base: 0, share: 'household', data: { kind: 'saved', title: 'A story', link: 'https://lwn.net/Articles/1/', saved_at: 1, text_hash: 'ab' } },
  ];
  assert.ok((await sync(a, [
    { c: 'news', id: f, base: 0, data: folder('Open source') },
    { c: 'news', id: lwn, base: 0, data: feed(f, 'LWN.net', 'https://lwn.net/headlines/rss') },
    ...own,
  ])).every((r) => r.ok));
  assert.equal(await recordAs(b, 'news', lwn), null, 'private to start with');
  const fr = await recordAs(a, 'news', f);
  assert.equal((await sync(a, { c: 'news', id: f, base: fr.rev, share: 'household', data: fr.data })).ok, true);
  assert.equal((await recordAs(b, 'news', lwn)).data.name, 'LWN.net', 'the feed follows its folder');
  assert.equal((await recordAs(b, 'news', f)).data.colour, '#C0432F', 'the folder keeps its look');
  for (const r of own) {
    assert.equal((await recordAs(a, 'news', r.id)).share, 'private', r.id);
    assert.equal(await recordAs(b, 'news', r.id), null, r.id);
  }
});

only('a feed\'s sealed login is kept as it came, and the web page names nothing', async () => {
  const a = await joinAs(T, 'Lou', { person: T.adminId, app: 'news' });
  const id = `${a.person}.feed.bbb222`;
  const login = 'pcl1:' + 'A'.repeat(80);
  const r = await sync(a, { c: 'news', id, base: 0, share: 'household', data: feed(null, 'My server', 'https://nas.example/rss', { login }) });
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal((await recordAs(a, 'news', id)).data.login, login);
  const list = await T.web('GET', '/api/v1/web/list/news');
  assert.equal(list.status, 200);
  assert.deepEqual(list.json.items, [], 'nothing named, even shared with everyone');
  assert.ok(!JSON.stringify(list.json).includes('My server'));
});

only('Download has the records and an OPML file of the feeds in their folders', async () => {
  const a = await joinAs(T, 'Dee', { person: T.adminId, app: 'news' });
  const f = `${a.person}.folder.${a.id}7`;
  assert.ok((await sync(a, [
    { c: 'news', id: f, base: 0, data: folder('Self-hosting') },
    { c: 'news', id: `${a.person}.feed.ccc333`, base: 0, data: feed(f, 'selfh.st', 'https://selfh.st/rss/') },
    { c: 'news', id: `${a.person}.feed.ddd444`, base: 0, data: feed(null, 'F-Droid', 'https://f-droid.org/feed.xml', { login: 'pcl1:' + 'B'.repeat(80) }) },
  ])).every((r) => r.ok));
  const apps = (await T.web('GET', '/api/v1/web/apps')).json;
  assert.equal(apps.apps.find((x) => x.key === 'news')?.name, 'News');
  const dl = await T.web('GET', `/api/v1/web/download/news?person=${a.person}`);
  assert.equal(dl.status, 200);
  assert.equal(dl.buf.subarray(0, 2).toString(), 'PK');
  for (const name of ['news.json', 'news.opml']) assert.ok(dl.buf.includes(Buffer.from(name)), name);
  const text = dl.buf.toString('utf8');
  assert.ok(text.includes('<outline text="Self-hosting" title="Self-hosting">'), 'the folder');
  assert.ok(text.includes('xmlUrl="https://selfh.st/rss/"'), 'its feed');
  assert.ok(text.includes('xmlUrl="https://f-droid.org/feed.xml"'), 'a feed outside a folder');
});
