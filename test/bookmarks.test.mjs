// Plenty Bookmarks 0.1.0 (the Rust server; skipped on a server without `public-folders`): the `bookmarks`
// collection, a shared folder's links following it, each person's own records staying their own, a locked folder's
// sealed links kept as they came, and a shared folder's public view-only page and RSS feed (never notes), with a new
// link stopping the old one.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync, recordAs } from './blackbox/lib.mjs';

let T;
let has = false;
before(async () => {
  T = await startServer();
  const p = await joinAs(T, 'Probe', { app: 'bookmarks' });
  has = ((await p.call('GET', '/api/v1/hello?app=bookmarks')).json.features ?? []).includes('public-folders');
});
const only = (name, fn) => test(name, async (t) => {
  if (!has) return t.skip('this server has no public-folders (Plenty Bookmarks needs the Rust server)');
  return fn(t);
});
after(async () => {
  if (T) await T.close();
});

const folder = (name, extra = {}) => ({ kind: 'folder', name, order: 0, copies: 'inherit', locked: false, ...extra });
const link = (folderId, title, extra = {}) => ({ kind: 'link', url: `https://example.com/${encodeURIComponent(title)}`, matchKey: 'example.com', title, folder: folderId, tags: ['cooking'], note: 'A private note', source: 'form', added: Date.UTC(2026, 11, 12), ...extra });

only('the server knows Bookmarks', async () => {
  const p = await joinAs(T, 'Bea', { app: 'bookmarks' });
  const hi = (await p.call('GET', '/api/v1/hello?app=bookmarks')).json;
  assert.ok(hi.collections.includes('bookmarks'));
  for (const f of ['bookmarks', 'public-folders']) assert.ok(hi.features.includes(f), f);
});

only('a shared folder\'s links and the folders inside it follow it; each person\'s own stays theirs', async () => {
  const a = await joinAs(T, 'Ann', { app: 'bookmarks' });
  const b = await joinAs(T, 'Ben', { app: 'bookmarks' });
  const f = `${a.id}.f1`;
  const sub = `${a.id}.f2`;
  const l = `${a.id}.l1`;
  const l2 = `${a.id}.l2`;
  assert.ok((await sync(a, [
    { c: 'bookmarks', id: f, base: 0, data: folder('Recipes') },
    { c: 'bookmarks', id: sub, base: 0, data: folder('Dinners', { parent: f }) },
    { c: 'bookmarks', id: l, base: 0, data: link(f, 'Ragu') },
    { c: 'bookmarks', id: l2, base: 0, data: link(sub, 'Pasta') },
    { c: 'bookmarks', id: `${a.person}.${l}`, base: 0, share: 'household', data: { kind: 'mine', readingList: true, favourite: true, progress: 40 } },
  ])).every((r) => r.ok));
  assert.equal(await recordAs(b, 'bookmarks', l), null, 'private to start with');
  // Ann shares the folder with the household: its links and the folder inside follow
  const fr = await recordAs(a, 'bookmarks', f);
  assert.equal((await sync(a, { c: 'bookmarks', id: f, base: fr.rev, share: 'household', data: fr.data })).ok, true);
  assert.equal((await recordAs(b, 'bookmarks', l)).data.title, 'Ragu');
  assert.equal((await recordAs(b, 'bookmarks', sub)).data.name, 'Dinners');
  assert.equal((await recordAs(b, 'bookmarks', l2)).data.title, 'Pasta');
  // Ann's own reading list and favourite never reach Ben, even asked to be shared
  assert.equal((await recordAs(a, 'bookmarks', `${a.person}.${l}`)).share, 'private');
  assert.equal(await recordAs(b, 'bookmarks', `${a.person}.${l}`), null);
  // Ben adds a link to the shared folder: it's shared like the folder, and Ann sees it
  const bl = `${b.id}.l9`;
  assert.equal((await sync(b, { c: 'bookmarks', id: bl, base: 0, data: link(f, 'Pavlova') })).ok, true);
  assert.equal((await recordAs(a, 'bookmarks', bl)).data.title, 'Pavlova');
});

only('a locked folder\'s sealed links are kept as they came', async () => {
  const a = await joinAs(T, 'Lou', { app: 'bookmarks' });
  const f = `${a.id}.lock1`;
  const l = `${a.id}.sealed1`;
  const sealed = 'pcl1:' + 'A'.repeat(80);
  assert.ok((await sync(a, [
    { c: 'bookmarks', id: f, base: 0, data: { kind: 'folder', locked: true, sealed } },
    { c: 'bookmarks', id: l, base: 0, data: { kind: 'link', folder: f, sealed } },
  ])).every((r) => r.ok));
  const got = await recordAs(a, 'bookmarks', l);
  assert.equal(got.data.sealed, sealed);
  assert.equal(got.data.url, undefined);
  // and a locked folder never gets a public link
  const r = await a.call('PUT', `/api/v1/public-links/bookmarks/${f}`, { on: true, mode: 'read' });
  assert.equal(r.status, 409, JSON.stringify(r.json));
});

only('a shared folder\'s public page and RSS feed show its links, never notes; a new link stops the old', async () => {
  const a = await joinAs(T, 'Pip', { app: 'bookmarks' });
  const f = `${a.id}.pub1`;
  assert.ok((await sync(a, [
    { c: 'bookmarks', id: f, base: 0, share: 'household', data: folder('Camping') },
    { c: 'bookmarks', id: `${a.id}.p1`, base: 0, data: link(f, 'Paluma', { added: Date.UTC(2026, 11, 1) }) },
    { c: 'bookmarks', id: `${a.id}.p2`, base: 0, data: link(f, 'Wallaman Falls', { added: Date.UTC(2026, 11, 10), note: 'Bring the long lens' }) },
  ])).every((r) => r.ok));
  // read only: a folder's link can't change anything
  assert.equal((await a.call('PUT', `/api/v1/public-links/bookmarks/${f}`, { on: true, mode: 'write' })).status, 409);
  const made = await a.call('PUT', `/api/v1/public-links/bookmarks/${f}`, { on: true, mode: 'read' });
  assert.equal(made.status, 200, JSON.stringify(made.json));
  const token = made.json.link.url.split('#')[1];
  assert.match(made.json.link.subscribe, /\/api\/v1\/feed\/.+\.rss$/);
  const page = await T.req('GET', '/api/v1/public', { headers: { 'X-Plenty-Link': token } });
  assert.equal(page.status, 200);
  const d = page.json;
  assert.equal(d.kind, 'bookmarks');
  assert.equal(d.name, 'Camping');
  assert.equal(d.write, false);
  assert.deepEqual(d.links.map((l) => l.title), ['Wallaman Falls', 'Paluma'], 'newest first');
  assert.equal(d.links[0].site, 'example.com');
  assert.deepEqual(d.links[0].tags, ['cooking']);
  assert.ok(!JSON.stringify(d).includes('long lens'), 'notes never appear');
  assert.ok(!JSON.stringify(d).includes('private note'));
  const rss = await T.req('GET', `/api/v1/feed/${token}.rss`);
  assert.equal(rss.status, 200);
  assert.match(rss.headers.get('content-type'), /rss/);
  const xml = rss.buf.toString('utf8');
  assert.match(xml, /<title>Wallaman Falls<\/title>/);
  assert.ok(!xml.includes('long lens'));
  // writing through it is refused
  const w = await T.req('POST', '/api/v1/public', { body: { op: 'add', title: 'x' }, headers: { 'X-Plenty-Link': token, Origin: T.base } });
  assert.notEqual(w.status, 200);
  // Make a new link: the old one stops working
  const again = await a.call('PUT', `/api/v1/public-links/bookmarks/${f}`, { on: true, mode: 'read', renew: true });
  const token2 = again.json.link.url.split('#')[1];
  assert.notEqual(token2, token);
  assert.equal((await T.req('GET', '/api/v1/public', { headers: { 'X-Plenty-Link': token } })).status, 404);
  assert.equal((await T.req('GET', `/api/v1/feed/${token}.rss`)).status, 404);
  assert.equal((await T.req('GET', '/api/v1/public', { headers: { 'X-Plenty-Link': token2 } })).status, 200);
  // off: gone
  assert.equal((await a.call('DELETE', `/api/v1/public-links/bookmarks/${f}`)).status, 200);
  assert.equal((await T.req('GET', '/api/v1/public', { headers: { 'X-Plenty-Link': token2 } })).status, 404);
});
