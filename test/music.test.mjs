import { test } from 'node:test';
import assert from 'node:assert/strict';
// Black-box: the server is reached only over HTTP (test/blackbox). Lidarr, MusicBrainz, Music Assistant and Odesli
// answer through the pretend web; the admin sets things up from the web page and phones ask as phones do.
import { startServer, joinAs } from './blackbox/lib.mjs';

// A pretend Lidarr, MusicBrainz, Music Assistant and Odesli, recording what was asked.
function fakeNet() {
  const calls = [];
  const lidarr = { artists: [], albums: [], monitored: [], commands: [], files: {} };
  const json = (status, body) => ({ status, ok: status < 400, text: async () => JSON.stringify(body) });
  const fetchFn = async (url, opts = {}) => {
    const u = new URL(url);
    const body = opts.body ? JSON.parse(opts.body) : null;
    calls.push({ url, method: opts.method ?? 'GET', body, headers: opts.headers });
    if (u.host === 'lidarr:8686') {
      if (opts.headers['X-Api-Key'] !== 'secret') return json(401, {});
      const p = u.pathname;
      if (p === '/api/v1/system/status') return json(200, { version: '2.9.6' });
      if (p === '/api/v1/rootfolder') return json(200, [{ id: 1, path: '/music' }]);
      if (p === '/api/v1/qualityprofile') return json(200, [{ id: 3, name: 'Lossless' }]);
      if (p === '/api/v1/metadataprofile') return json(200, [{ id: 2, name: 'Standard', primaryAlbumTypes: [{ allowed: true, albumType: { name: 'Album' } }, { allowed: true, albumType: { name: 'Single' } }] }]);
      if (p === '/api/v1/artist' && (opts.method ?? 'GET') === 'GET') return json(200, lidarr.artists.filter((a) => a.foreignArtistId === u.searchParams.get('mbId')));
      if (p === '/api/v1/artist/lookup') return json(200, [{ artistName: 'Mira Vale', foreignArtistId: 'art-1' }]);
      if (p === '/api/v1/artist' && opts.method === 'POST') {
        const a = { ...body, id: lidarr.artists.length + 10 };
        lidarr.artists.push(a);
        lidarr.albums.push({ id: 100, artistId: a.id, foreignAlbumId: 'rg-single' }, { id: 101, artistId: a.id, foreignAlbumId: 'rg-album' });
        return json(201, a);
      }
      if (p === '/api/v1/album') return json(200, lidarr.albums.filter((x) => String(x.artistId) === u.searchParams.get('artistId')));
      // an album by its id, with how many of its tracks are in the library (0.31.0's ready check)
      if (/^\/api\/v1\/album\/\d+$/.test(p)) { const id = Number(p.split('/').pop()); return json(200, { id, statistics: { trackFileCount: lidarr.files[id] ?? 0, trackCount: 10 } }); }
      if (p === '/api/v1/album/monitor') { lidarr.monitored.push(...body.albumIds); return json(202, {}); }
      if (p === '/api/v1/command') { lidarr.commands.push(body); return json(201, {}); }
      return json(404, {});
    }
    if (u.host === 'musicbrainz.org') {
      if (u.pathname.endsWith('/recording')) return json(200, { recordings: [{ title: 'Golden Hour', 'artist-credit': [{ name: 'Mira Vale', artist: { id: 'art-1' } }], releases: [
        { date: '2025-03-01', 'release-group': { id: 'rg-album', title: 'Night Drives', 'primary-type': 'Album', 'secondary-types': [] } },
        { date: '2024-11-01', 'release-group': { id: 'rg-single', title: 'Golden Hour', 'primary-type': 'Single', 'secondary-types': [] } },
        { date: '2026-01-01', 'release-group': { id: 'rg-live', title: 'Live', 'primary-type': 'Album', 'secondary-types': ['Live'] } },
      ] }] });
      if (u.pathname.endsWith('/release-group')) return json(200, { 'release-groups': [{ id: 'rg-album', title: 'Night Drives', 'primary-type': 'Album', 'artist-credit': [{ name: 'Mira Vale', artist: { id: 'art-1' } }] }] });
    }
    if (u.host === 'ma:8095') {
      if (opts.headers.Authorization !== 'Bearer matoken') return json(401, {});
      return json(200, { result: [{ player_id: 'kitchen' }, { player_id: 'lounge' }] });
    }
    if (u.host === 'api.song.link') return json(200, { linksByPlatform: { spotify: { url: 'https://open.spotify.com/track/x' }, qobuz: { url: 'https://qobuz.com/x' } } });
    return json(404, {});
  };
  return { fetchFn, calls, lidarr };
}

/** A fresh household: the admin (Alice) on the web page and a phone, and Sam (not an admin) on a phone. */
const setup = async () => {
  const net = fakeNet();
  const T = await startServer({ fetchFn: net.fetchFn, now: Date.now() + 10_000_000 });
  const admin = await joinAs(T, 'Alice', { person: T.adminId, app: 'music' });
  const kid = await joinAs(T, 'Sam', { app: 'music' });
  const web = (method, path, body) => T.web(method, path, body);
  return { T, net, web, admin, kid };
};
const each = (name, fn) => test(name, async () => {
  const x = await setup();
  try {
    await fn(x);
  } finally {
    await x.T.close();
  }
});
/** Nothing in the database or its write-ahead log holds [text] in plain. */
const sealedOnDisk = async (T, text) => {
  for (const name of ['plenty.db', 'plenty.db-wal']) {
    const bytes = await T.dataFile(name);
    if (bytes && bytes.includes(Buffer.from(text))) return false;
  }
  return true;
};
const refused = (r, words) => {
  assert.ok(r.status >= 400, `refused: ${r.status}`);
  assert.match(r.json?.message ?? '', words);
};
const request = (p, body) => p.call('POST', '/api/v1/music/requests', body);

each('nothing is offered until Lidarr is connected', async ({ admin }) => {
  assert.equal((await admin.call('GET', '/api/v1/music/config')).json.requests, false);
  refused(await request(admin, { kind: 'song', title: 'x', artist: 'y' }), /isn't set up|aren't set up/);
});

each('a wrong Lidarr key is refused with plain words', async ({ web }) => {
  refused(await web('PUT', '/api/v1/web/music/lidarr', { url: 'http://lidarr:8686', key: 'nope' }), /didn't accept that API key/);
});

each('connecting picks the first root folder and profiles, and the key never leaves the server', async ({ T, web, admin }) => {
  const r = await web('PUT', '/api/v1/web/music/lidarr', { url: 'http://lidarr:8686/', key: 'secret' });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  const st = (await web('GET', '/api/v1/web/music')).json;
  assert.equal(st.lidarr.rootFolder, '/music');
  assert.equal(st.lidarr.qualityProfileId, 3);
  assert.equal(JSON.stringify(st).includes('secret'), false);
  assert.ok(await sealedOnDisk(T, 'secret'), 'sealed on disk');
  assert.equal(JSON.stringify((await admin.call('GET', '/api/v1/music/config')).json).includes('secret'), false);
});

each('a song request gets its single, monitors only that release, and searches', async ({ web, admin, net }) => {
  await web('PUT', '/api/v1/web/music/lidarr', { url: 'http://lidarr:8686', key: 'secret' });
  const r = (await request(admin, { kind: 'song', title: 'Golden Hour', artist: 'Mira Vale', album: 'Night Drives' })).json;
  assert.equal(r.status, 'sent');
  assert.match(r.message, /single "Golden Hour"/);
  assert.deepEqual(net.lidarr.monitored, [100]);
  assert.equal(net.lidarr.artists[0].addOptions.monitor, 'none', 'the rest of the artist is not monitored');
  assert.ok(net.lidarr.commands.some((c) => c.name === 'AlbumSearch' && c.albumIds[0] === 100));
});

each('an album request gets that album', async ({ web, admin, net }) => {
  await web('PUT', '/api/v1/web/music/lidarr', { url: 'http://lidarr:8686', key: 'secret' });
  const r = (await request(admin, { kind: 'album', title: 'Night Drives', artist: 'Mira Vale', album: 'Night Drives' })).json;
  assert.equal(r.status, 'sent');
  assert.ok(net.lidarr.monitored.includes(101));
});

each('with approval on, a non-admin waits and an admin approves', async ({ web, kid, net }) => {
  await web('PUT', '/api/v1/web/music/lidarr', { url: 'http://lidarr:8686', key: 'secret', approval: true });
  const r = (await request(kid, { kind: 'song', title: 'Golden Hour', artist: 'Mira Vale' })).json;
  assert.equal(r.status, 'waiting');
  assert.equal(net.lidarr.monitored.length, 0);
  const again = (await request(kid, { kind: 'song', title: 'Golden Hour', artist: 'Mira Vale' })).json;
  assert.match(again.message, /Already requested/);
  const st = (await web('GET', '/api/v1/web/music')).json;
  const id = st.requests[0].id;
  const done = (await web('POST', `/api/v1/web/music/requests/${id}/approve`)).json;
  assert.equal(done.status, 'sent');
  assert.deepEqual(net.lidarr.monitored, [100]);
});

each('whole-artist requests can be turned off', async ({ web, admin }) => {
  await web('PUT', '/api/v1/web/music/lidarr', { url: 'http://lidarr:8686', key: 'secret', wholeArtist: false });
  refused(await request(admin, { kind: 'artist', title: 'x', artist: 'Mira Vale' }), /turned off/);
  assert.equal((await admin.call('GET', '/api/v1/music/config')).json.wholeArtist, false);
});

each('Music Assistant is checked, sealed, and shared with phones', async ({ T, web, admin }) => {
  refused(await web('PUT', '/api/v1/web/music/assistant', { url: 'http://ma:8095', token: 'bad' }), /didn't accept/);
  const r = (await web('PUT', '/api/v1/web/music/assistant', { url: 'http://ma:8095', token: 'matoken' })).json;
  assert.equal(r.players, 2);
  assert.ok(await sealedOnDisk(T, 'matoken'), 'sealed on disk');
  assert.deepEqual((await admin.call('GET', '/api/v1/music/config')).json.musicAssistant, { url: 'http://ma:8095', token: 'matoken' });
});

each('links are looked up once and cached', async ({ admin, net }) => {
  const a = (await admin.call('POST', '/api/v1/music/links', { appleMusic: 'https://music.apple.com/x' })).json;
  const b = (await admin.call('POST', '/api/v1/music/links', { appleMusic: 'https://music.apple.com/x' })).json;
  assert.equal(a.links.qobuz, 'https://qobuz.com/x');
  assert.deepEqual(a, b);
  assert.equal(net.calls.filter((c) => c.url.includes('song.link')).length, 1);
});

each('finds are kept per person, without repeats', async ({ admin, kid }) => {
  await admin.call('POST', '/api/v1/music/finds', { title: 'A', artist: 'B', at: 1000 });
  await admin.call('POST', '/api/v1/music/finds', { title: 'A', artist: 'B', at: 2000 });
  await kid.call('POST', '/api/v1/music/finds', { title: 'C', artist: 'D' });
  const count = async (p) => {
    const j = (await p.call('GET', '/api/v1/music/finds')).json;
    return (Array.isArray(j) ? j : j.finds).length;
  };
  assert.equal(await count(admin), 1);
  assert.equal(await count(kid), 1);
});

// 0.31.0 (the Rust server only): a request becomes ready once Lidarr has every track of what was asked for
each('a sent request becomes ready, with when, once Lidarr has it all', async ({ T, web, admin, net }) => {
  // only a server that lists 0.31.0's music-requests-ready (the Rust server; Node stays 0.22.0)
  if (!((await admin.call('GET', '/api/v1/hello?app=music')).json.features ?? []).includes('music-requests-ready')) return;
  await web('PUT', '/api/v1/web/music/lidarr', { url: 'http://lidarr:8686', key: 'secret' });
  const r = (await request(admin, { kind: 'album', title: 'Night Drives', artist: 'Mira Vale', album: 'Night Drives' })).json;
  assert.equal(r.status, 'sent');
  const mine = async () => (await admin.call('GET', '/api/v1/music/requests')).json.requests[0];
  assert.equal((await mine()).status, 'sent', 'nothing in the library yet');
  net.lidarr.files[101] = 4;
  await T.advance(6 * 60_000);
  assert.equal((await mine()).status, 'sent', 'only some of its tracks');
  net.lidarr.files[101] = 10;
  assert.equal((await mine()).status, 'sent', 'checked at most every 5 minutes');
  await T.advance(6 * 60_000);
  const done = await mine();
  assert.equal(done.status, 'ready');
  assert.equal(typeof done.readyAt, 'number');
});

