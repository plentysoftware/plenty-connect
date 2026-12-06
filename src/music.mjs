// Plenty Music's part of the household server, set up once by an admin on the Music tab:
//
//   Requests: Lidarr's address and API key live here (sealed on disk) and never go to a phone. A phone asks for a
//   song (its single, else the album it's on), an album, or everything by an artist; the server finds it on
//   MusicBrainz and adds it to Lidarr with only that release monitored. Admins can ask for approval first.
//   Speakers: Music Assistant's address and token, shared with everyone in the household so nobody sets it up twice.
//   Links: "open in Apple Music / Spotify / ..." looked up with one Odesli key for the household, cached a week.
//   Finds: songs people found with Listen, kept per person so they're on all their phones.

import { seal, open, b64u } from './store.mjs';
// 0.20.0 also: the household's Jellyfin (or Emby), set up once with an admin API key that never leaves the server: each
// person is linked to their user there (an admin picks, or people pick who they are), and the server approves a phone's
// Quick Connect code for that user, so nobody types a password. And "Carry on elsewhere": what each device is playing,
// kept per person (sealed) for their other devices, for 7 days.
import { HttpError } from './auth.mjs';
import { randomBytes } from 'node:crypto';

const TIMEOUT = 15_000;
const UA = 'PlentyConnect/1 (https://github.com/plentysoftware/plenty-connect)';

export function makeMusic(S, { now = () => Date.now(), log = () => {}, fetchFn = fetch } = {}) {
  const cfg = () => S.house()?.music ?? {};
  const save = (m) => {
    const h = S.house();
    h.music = m;
    S.setHouse(h);
  };
  const secret = (sealed, label) => (sealed ? open(S.key, Buffer.from(sealed, 'base64url'), label).toString('utf8') : null);
  const sealIt = (v, label) => b64u(seal(S.key, Buffer.from(String(v)), label));
  const cleanUrl = (url, what) => {
    try {
      const x = new URL(String(url ?? '').trim().replace(/\/+$/, ''));
      if (x.protocol !== 'http:' && x.protocol !== 'https:') throw new Error();
      return `${x.protocol}//${x.host}${x.pathname.replace(/\/+$/, '')}`;
    } catch {
      throw new HttpError(400, 'url', `Use ${what}'s address, like http://192.168.1.10:8686.`);
    }
  };

  async function get(url, { headers = {}, method = 'GET', body } = {}) {
    const ctl = new AbortController();
    const timer = setTimeout(() => ctl.abort(), TIMEOUT);
    try {
      const r = await fetchFn(url, { method, headers: { 'User-Agent': UA, Accept: 'application/json', ...(body ? { 'Content-Type': 'application/json' } : {}), ...headers }, body: body ? JSON.stringify(body) : undefined, signal: ctl.signal });
      const text = await r.text();
      let json = null;
      try { json = text ? JSON.parse(text) : null; } catch { json = null; }
      return { status: r.status, ok: r.ok, json, text };
    } catch (e) {
      throw new HttpError(502, 'unreachable', e?.name === 'AbortError' ? 'It didn\'t answer in time.' : 'Couldn\'t reach it at that address.');
    } finally {
      clearTimeout(timer);
    }
  }

  // ------------------------------------------------------------ Lidarr

  const lidarr = async (method, path, body) => {
    const c = cfg().lidarr;
    if (!c) throw new HttpError(409, 'lidarr', 'Lidarr isn\'t connected.');
    const r = await get(c.url + path, { method, body, headers: { 'X-Api-Key': secret(c.key, 'lidarr-key') } });
    if (r.status === 401) throw new HttpError(400, 'lidarr-key', 'Lidarr didn\'t accept that API key (Settings › General › Security in Lidarr).');
    if (!r.ok) {
      // what Lidarr said is for admins (on the Music tab, and in the log): a phone just hears it didn't work (0.20.0)
      const said = String(r.json?.message ?? (Array.isArray(r.json) ? r.json.map((e) => e.errorMessage).join(' ') : r.status)).slice(0, 300);
      log(`plenty-connect: Lidarr said: ${said}`);
      throw Object.assign(new HttpError(502, 'lidarr', 'Lidarr turned that down. An admin can see why on the Music tab.'), { detail: said });
    }
    return r.json;
  };

  /** Checks Lidarr and returns what can be picked: root folders, quality and metadata profiles. */
  async function connectLidarr({ url, key, rootFolder, qualityProfileId, metadataProfileId, approval, wholeArtist }) {
    const u = cleanUrl(url, 'Lidarr');
    const old = cfg().lidarr;
    const k = String(key ?? '').trim() || (old?.url === u ? secret(old.key, 'lidarr-key') : null);
    if (!k) throw new HttpError(400, 'lidarr-key', 'Paste Lidarr\'s API key (Settings › General › Security).');
    const probe = async (path) => {
      const r = await get(u + path, { headers: { 'X-Api-Key': k } });
      if (r.status === 401) throw new HttpError(400, 'lidarr-key', 'Lidarr didn\'t accept that API key.');
      if (!r.ok) throw new HttpError(502, 'lidarr', `Lidarr answered ${r.status}. Is that Lidarr's address?`);
      return r.json;
    };
    const status = await probe('/api/v1/system/status');
    const roots = (await probe('/api/v1/rootfolder')) ?? [];
    const quality = (await probe('/api/v1/qualityprofile')) ?? [];
    const metadata = (await probe('/api/v1/metadataprofile')) ?? [];
    const pick = (list, want, fallback) => list.find((x) => String(x.id ?? x.path) === String(want)) ?? fallback;
    const m = cfg();
    m.lidarr = {
      url: u, key: sealIt(k, 'lidarr-key'), version: status?.version ?? '',
      rootFolder: pick(roots, rootFolder, roots[0])?.path ?? null,
      qualityProfileId: pick(quality, qualityProfileId, quality[0])?.id ?? null,
      metadataProfileId: pick(metadata, metadataProfileId, metadata[0])?.id ?? null,
      approval: approval ?? old?.approval ?? false,
      wholeArtist: wholeArtist ?? old?.wholeArtist ?? true,
      error: null, lastOk: now(),
    };
    save(m);
    return status;
  }

  async function lidarrChoices() {
    const c = cfg().lidarr;
    if (!c) return null;
    try {
      const [roots, quality, metadata] = await Promise.all([lidarr('GET', '/api/v1/rootfolder'), lidarr('GET', '/api/v1/qualityprofile'), lidarr('GET', '/api/v1/metadataprofile')]);
      return {
        roots: (roots ?? []).map((r) => ({ path: r.path, free: r.freeSpace ?? null })),
        quality: (quality ?? []).map((q) => ({ id: q.id, name: q.name })),
        metadata: (metadata ?? []).map((q) => ({ id: q.id, name: q.name, albums: (q.primaryAlbumTypes ?? []).filter((t) => t.allowed).map((t) => t.albumType?.name) })),
      };
    } catch (e) {
      return { error: e.message };
    }
  }

  // MusicBrainz: finding the release (single or album) a request means. One request a second, as it asks.
  let mbLast = 0;
  const mb = async (path) => {
    const wait = mbLast + 1100 - now();
    if (wait > 0) await new Promise((r) => setTimeout(r, wait));
    mbLast = now();
    const r = await get(`https://musicbrainz.org/ws/2/${path}${path.includes('?') ? '&' : '?'}fmt=json`);
    if (!r.ok) throw new HttpError(502, 'musicbrainz', 'MusicBrainz didn\'t answer. Try again in a minute.');
    return r.json;
  };
  const q = (s) => String(s ?? '').replace(/["\\]/g, ' ').trim();
  const norm = (s) => String(s ?? '').toLowerCase().normalize('NFD').replace(/\p{M}+/gu, '').replace(/\(.*?\)|\[.*?\]/g, '').replace(/[^\p{L}\p{N}]+/gu, ' ').trim();

  /** The release group to get: for a song, its single if there is one, else the earliest album with it on. */
  async function findRelease({ kind, title, artist, album }) {
    if (kind === 'album') {
      const r = await mb(`release-group?query=${encodeURIComponent(`releasegroup:"${q(album || title)}" AND artist:"${q(artist)}"`)}&limit=10`);
      const groups = (r?.['release-groups'] ?? []).filter((g) => norm(g['artist-credit']?.map((a) => a.name).join(' ')).includes(norm(artist).split(' ')[0] ?? ''));
      const best = groups.find((g) => norm(g.title) === norm(album || title)) ?? groups[0];
      return best ? { mbid: best.id, title: best.title, type: best['primary-type'] ?? 'Album', artistMbid: best['artist-credit']?.[0]?.artist?.id, artist: best['artist-credit']?.[0]?.name } : null;
    }
    const r = await mb(`recording?query=${encodeURIComponent(`recording:"${q(title)}" AND artist:"${q(artist)}"`)}&limit=15`);
    const recs = (r?.recordings ?? []).filter((x) => norm(x.title) === norm(title) || norm(x.title).startsWith(norm(title)));
    const groups = [];
    for (const rec of recs) for (const rel of rec.releases ?? []) {
      const g = rel['release-group'];
      if (!g || (g['secondary-types'] ?? []).length) continue;
      groups.push({ mbid: g.id, title: g.title, type: g['primary-type'] ?? 'Album', date: rel.date ?? '9999', artistMbid: rec['artist-credit']?.[0]?.artist?.id, artist: rec['artist-credit']?.[0]?.name });
    }
    if (!groups.length) return null;
    const single = groups.filter((g) => g.type === 'Single').sort((a, b) => a.date.localeCompare(b.date))[0];
    if (single) return single;
    return groups.filter((g) => g.type === 'Album').sort((a, b) => a.date.localeCompare(b.date))[0] ?? groups[0];
  }

  async function artistInLidarr(mbid) {
    const list = await lidarr('GET', `/api/v1/artist?mbId=${encodeURIComponent(mbid)}`);
    return (list ?? []).find((a) => a.foreignArtistId === mbid) ?? null;
  }

  async function addArtist(artistMbid, name, { whole }) {
    const c = cfg().lidarr;
    if (!c.rootFolder || !c.qualityProfileId || !c.metadataProfileId) throw new HttpError(409, 'lidarr-setup', 'Pick Lidarr\'s root folder and profiles on the Music tab first.');
    const found = (await lidarr('GET', `/api/v1/artist/lookup?term=${encodeURIComponent(`lidarr:${artistMbid}`)}`))?.[0];
    return lidarr('POST', '/api/v1/artist', {
      ...(found ?? {}), foreignArtistId: artistMbid, artistName: found?.artistName ?? name,
      qualityProfileId: c.qualityProfileId, metadataProfileId: c.metadataProfileId, rootFolderPath: c.rootFolder,
      monitored: true, monitorNewItems: whole ? 'all' : 'none',
      addOptions: { monitor: whole ? 'all' : 'none', searchForMissingAlbums: !!whole },
    });
  }

  /** Puts one request into Lidarr. Returns words for the person. */
  async function fulfil(r) {
    if (r.kind === 'artist') {
      if (!cfg().lidarr?.wholeArtist) throw new HttpError(403, 'whole-artist', 'Whole-artist requests are turned off on this server.');
      const rel = await findRelease({ kind: 'song', title: r.title, artist: r.artist }) ?? await findRelease({ kind: 'album', title: r.album || r.title, artist: r.artist });
      const artistMbid = rel?.artistMbid ?? (await mb(`artist?query=${encodeURIComponent(`artist:"${q(r.artist)}"`)}&limit=1`))?.artists?.[0]?.id;
      if (!artistMbid) throw new HttpError(404, 'not-found', `Couldn't find ${r.artist} on MusicBrainz.`);
      const have = await artistInLidarr(artistMbid);
      if (have) {
        await lidarr('PUT', `/api/v1/artist/${have.id}`, { ...have, monitored: true, monitorNewItems: 'all' });
        const albums = (await lidarr('GET', `/api/v1/album?artistId=${have.id}`)) ?? [];
        await lidarr('PUT', '/api/v1/album/monitor', { albumIds: albums.map((a) => a.id), monitored: true });
        await lidarr('POST', '/api/v1/command', { name: 'ArtistSearch', artistId: have.id });
      } else await addArtist(artistMbid, r.artist, { whole: true });
      return `Everything by ${r.artist} is on its way`;
    }
    const rel = await findRelease(r);
    if (!rel) throw new HttpError(404, 'not-found', `Couldn't find "${r.kind === 'album' ? r.album || r.title : r.title}" by ${r.artist} on MusicBrainz.`);
    let artist = rel.artistMbid ? await artistInLidarr(rel.artistMbid) : null;
    if (!artist) artist = await addArtist(rel.artistMbid, rel.artist ?? r.artist, { whole: false });
    // the artist's albums take a moment to appear after adding: look a few times
    let album = null;
    for (let i = 0; i < 6 && !album; i++) {
      const albums = (await lidarr('GET', `/api/v1/album?artistId=${artist.id}`)) ?? [];
      album = albums.find((a) => a.foreignAlbumId === rel.mbid) ?? null;
      if (!album) {
        if (i === 0) await lidarr('POST', '/api/v1/command', { name: 'RefreshArtist', artistId: artist.id }).catch(() => {});
        await new Promise((res) => setTimeout(res, 2500));
      }
    }
    if (!album) throw new HttpError(409, 'lidarr-profile', `Lidarr doesn't list "${rel.title}" for ${rel.artist ?? r.artist}. Its metadata profile may leave out ${rel.type.toLowerCase()}s.`);
    await lidarr('PUT', '/api/v1/album/monitor', { albumIds: [album.id], monitored: true });
    await lidarr('POST', '/api/v1/command', { name: 'AlbumSearch', albumIds: [album.id] });
    return rel.type === 'Single' ? `Requested the single "${rel.title}"` : `Requested the ${rel.type.toLowerCase()} "${rel.title}"`;
  }

  const requests = () => cfg().requests ?? [];
  const saveRequests = (list) => { const m = cfg(); m.requests = list.slice(-500); save(m); };

  async function request(person, body) {
    const c = cfg().lidarr;
    if (!c) throw new HttpError(409, 'lidarr', 'Requests aren\'t set up: an admin connects Lidarr on the server\'s Music tab.');
    const kind = ['song', 'album', 'artist'].includes(body.kind) ? body.kind : 'song';
    const r = {
      id: 'req_' + randomBytes(6).toString('base64url'), person, kind,
      title: String(body.title ?? '').slice(0, 200), artist: String(body.artist ?? '').slice(0, 200), album: String(body.album ?? '').slice(0, 200),
      at: now(), status: 'waiting', message: '',
    };
    if (!r.artist || !(r.title || r.album)) throw new HttpError(400, 'request', 'Say what to request: a title and an artist.');
    if (kind === 'artist' && !c.wholeArtist) throw new HttpError(403, 'whole-artist', 'Whole-artist requests are turned off on this server.');
    const dup = requests().find((x) => x.kind === r.kind && norm(x.title) === norm(r.title) && norm(x.artist) === norm(r.artist) && x.status !== 'failed' && x.status !== 'refused');
    const admin = S.person(person)?.admin;
    // someone else's request: not who asked for it (0.20.0)
    if (dup) return { ...out(dup), ...(dup.person !== person && !admin ? { id: null, who: '' } : {}), message: 'Already requested' };
    if (c.approval && !admin) {
      saveRequests([...requests(), r]);
      // (what was asked for stays out of the log: an admin sees it on the Music tab)
      log('plenty-connect: a music request is waiting for an admin to approve it');
      return { ...out(r), message: 'Sent: an admin approves requests first' };
    }
    return run(r);
  }

  async function run(r) {
    try {
      r.message = await fulfil(r);
      r.status = 'sent';
    } catch (e) {
      r.status = 'failed';
      r.message = e.message;
      // what Lidarr itself said: on the Music tab only
      if (e.detail) r.detail = e.detail;
    }
    saveRequests([...requests().filter((x) => x.id !== r.id), r]);
    if (r.status === 'failed') throw new HttpError(502, 'request', r.message);
    return { ...out(r) };
  }

  async function decide(id, approve) {
    const r = requests().find((x) => x.id === id);
    if (!r) throw new HttpError(404, 'request', 'That request isn\'t there any more.');
    if (!approve) { r.status = 'refused'; saveRequests(requests().map((x) => (x.id === id ? r : x))); return out(r); }
    return run(r).catch((e) => ({ ...out(r), error: e.message }));
  }

  const out = (r) => ({ id: r.id, kind: r.kind, title: r.title, artist: r.artist, album: r.album, status: r.status, message: r.message, at: String(r.at), who: S.person(r.person)?.name ?? '' });

  // ------------------------------------------------------------ links (Odesli, cached)

  const cache = new Map();
  async function links(body) {
    const m = cfg();
    const key = secret(m.odesli?.key, 'odesli-key');
    const seed = body.appleMusic || body.spotify;
    if (!seed) return { links: {} };
    const ck = seed;
    const hit = cache.get(ck);
    if (hit && now() - hit.at < 7 * 86_400_000) return { links: hit.links };
    const r = await get(`https://api.song.link/v1-alpha.1/links?url=${encodeURIComponent(seed)}&userCountry=${encodeURIComponent(m.country ?? 'AU')}${key ? `&key=${encodeURIComponent(key)}` : ''}`);
    const by = r.json?.linksByPlatform ?? {};
    const out = Object.fromEntries(Object.entries(by).map(([k, v]) => [k, v?.url]).filter(([, v]) => v));
    if (cache.size > 2000) cache.delete(cache.keys().next().value);
    cache.set(ck, { at: now(), links: out });
    return { links: out };
  }

  // ------------------------------------------------------------ finds

  function addFind(person, f) {
    const m = cfg();
    m.finds = m.finds ?? {};
    const list = Object.hasOwn(m.finds, person) ? m.finds[person] : [];
    const cover = String(f.cover ?? '').trim();
    const item = {
      title: String(f.title ?? '').slice(0, 200), artist: String(f.artist ?? '').slice(0, 200), album: String(f.album ?? '').slice(0, 200), year: String(f.year ?? '').slice(0, 10),
      isrc: String(f.isrc ?? '').slice(0, 20), at: Number(f.at) || now(), by: String(f.by ?? '').slice(0, 20),
      // the cover's address, when the phone has one: http or https only
      cover: /^https?:\/\/\S+$/i.test(cover) && cover.length <= 500 ? cover : '',
    };
    if (!item.title) throw new HttpError(400, 'find', 'A find needs a title.');
    m.finds[person] = [item, ...list.filter((x) => !(x.title === item.title && x.artist === item.artist && Math.abs(x.at - item.at) < 600_000))].slice(0, 500);
    save(m);
    return { ok: true };
  }

  /** This person's song finds, newest first: back after a reinstall, the new app ID, or on a second phone. */
  function myFinds(person) {
    return { finds: (cfg().finds?.[person] ?? []).map((f) => ({ title: f.title, artist: f.artist, album: f.album, year: f.year, isrc: f.isrc, at: f.at, by: f.by, cover: f.cover ?? '' })) };
  }

  /** Removes this person's finds that match { at, title } (the same find, removed on a phone). */
  function removeFinds(person, body) {
    const list = Array.isArray(body?.finds) ? body.finds.slice(0, 500) : null;
    if (!list) throw new HttpError(400, 'finds', 'Send { finds: [{ at, title }] }.');
    const m = cfg();
    const mine = m.finds?.[person] ?? [];
    const gone = (x) => list.some((r) => Number(r?.at) === x.at && String(r?.title ?? '') === x.title);
    const left = mine.filter((x) => !gone(x));
    if (left.length !== mine.length) {
      m.finds = { ...(m.finds ?? {}), [person]: left };
      save(m);
    }
    return { ok: true, removed: mine.length - left.length };
  }

  /**
   * Everything Music keeps for a person (or everyone, '*'): their finds, their requests, (0.20.0) what they were
   * playing on each device and who they are on the household's music servers. For downloads ("download first").
   */
  function personData(person) {
    const m = cfg();
    const linksOf = (p) => servers().filter((x) => x.links?.[p]).map((x) => ({ server: x.name, kind: x.kind, user: x.links[p] }));
    if (person === '*') {
      const everyone = S.people().map((p) => p.id);
      return { finds: m.finds ?? {}, requests: requests().map(out), nowPlaying: Object.fromEntries(everyone.map((p) => [p, nowPlaying(p).sessions]).filter(([, v]) => v.length)), serverLinks: Object.fromEntries(everyone.map((p) => [p, linksOf(p)]).filter(([, v]) => v.length)) };
    }
    return { finds: m.finds?.[person] ?? [], requests: requests().filter((r) => r.person === person).map(out), nowPlaying: nowPlaying(person).sessions, serverLinks: linksOf(person) };
  }

  /** A person's finds and requests go with them (they were deleted from the server). */
  function forgetPerson(person) {
    const m = cfg();
    let changed = false;
    if (m.ma?.access?.people?.includes(person)) {
      m.ma.access.people = m.ma.access.people.filter((p) => p !== person);
      changed = true;
    }
    if (m.finds?.[person]) {
      delete m.finds[person];
      changed = true;
    }
    const left = (m.requests ?? []).filter((r) => r.person !== person);
    if (left.length !== (m.requests ?? []).length) {
      m.requests = left;
      changed = true;
    }
    // 0.20.0: their music-server user is free to be picked again, and what they were playing goes
    for (const x of m.servers ?? []) {
      if (x.links && Object.hasOwn(x.links, person)) {
        delete x.links[person];
        changed = true;
      }
    }
    if (changed) save(m);
    S.db.prepare('DELETE FROM nowplaying WHERE person = ?').run(person);
  }

  // ------------------------------------------------------------ the household's Jellyfin or Emby (0.20.0)
  const servers = () => (Array.isArray(cfg().servers) ? cfg().servers : []);
  const serverOf = (id) => servers().find((x) => x.id === id) ?? null;
  const jfKey = (x) => secret(x.key, `jf-key/${x.id}`);
  /** Jellyfin and Emby both take the key in X-Emby-Token. */
  const jf = (x, method, path, key = jfKey(x)) => get(x.url + path, { method, headers: { 'X-Emby-Token': key } });
  const usersOf = async (x, key) => {
    const r = await jf(x, 'GET', '/Users', key);
    if (r.status === 401 || r.status === 403) throw new HttpError(400, 'key', `${x.kind === 'emby' ? 'Emby' : 'Jellyfin'} didn't accept that API key.`);
    if (!r.ok || !Array.isArray(r.json)) throw new HttpError(502, 'music-server', `${x.kind === 'emby' ? 'Emby' : 'Jellyfin'} answered ${r.status} when asked for its users.`);
    return r.json.filter((u) => u && typeof u.Id === 'string').map((u) => ({ id: String(u.Id).slice(0, 64), name: String(u.Name ?? '').slice(0, 100) }));
  };
  /** Is Quick Connect on? Emby has none. */
  const quickConnectOn = async (x) => {
    if (x.kind !== 'jellyfin') return false;
    const r = await jf(x, 'GET', '/QuickConnect/Enabled');
    return r.ok && (r.json === true || r.text?.trim() === 'true');
  };
  const cleanServer = (body, old) => {
    const kind = body.kind != null ? String(body.kind) : old?.kind ?? 'jellyfin';
    if (!['jellyfin', 'emby'].includes(kind)) throw new HttpError(400, 'kind', 'Pick Jellyfin or Emby.');
    const name = String(body.name ?? old?.name ?? '').replace(/\s+/g, ' ').trim().slice(0, 60) || (kind === 'emby' ? 'Emby' : 'Jellyfin');
    const url = body.url != null ? cleanUrl(body.url, kind === 'emby' ? 'Emby' : 'Jellyfin') : old?.url;
    if (!url) throw new HttpError(400, 'url', `Use ${kind === 'emby' ? 'Emby' : 'Jellyfin'}'s address at home, like http://192.168.1.10:8096.`);
    let awayUrl = old?.awayUrl ?? null;
    if (body.awayUrl != null) {
      const a = String(body.awayUrl).trim();
      awayUrl = a ? cleanUrl(a, 'the server away from home') : null;
      if (awayUrl && !awayUrl.startsWith('https://')) throw new HttpError(400, 'awayUrl', 'Away from home needs an https:// address.');
    }
    return { kind, name, url, awayUrl };
  };
  /**
   * Add or change a music server: its key is checked (GET /System/Info, then /Users) before it's kept. The key is
   * sealed, and never goes to a phone or into any answer.
   */
  async function putServer(body) {
    const m = cfg();
    const list = servers();
    const old = body.id ? list.find((x) => x.id === body.id) : null;
    if (body.id && !old) throw new HttpError(404, 'not-found', "That music server isn't set up here.");
    if (!old && list.length >= 5) throw new HttpError(409, 'too-many', 'Five music servers is the most.');
    const c = cleanServer(body, old);
    // the key saved for one address is never sent to another
    const key = String(body.key ?? '').trim() || (old && old.url === c.url ? jfKey(old) : null);
    if (!key) throw new HttpError(400, 'key', `Paste an API key (${c.kind === 'emby' ? 'Emby: Settings › API Keys' : 'Jellyfin: Dashboard › API Keys'}).`);
    const probe = { ...c, id: old?.id ?? `jf_${randomBytes(6).toString('base64url')}` };
    const info = await get(c.url + '/System/Info', { headers: { 'X-Emby-Token': key } });
    if (info.status === 401 || info.status === 403) throw new HttpError(400, 'key', `${c.kind === 'emby' ? 'Emby' : 'Jellyfin'} didn't accept that API key.`);
    if (!info.ok) throw new HttpError(502, 'music-server', `That address answered ${info.status}. Is it ${c.kind === 'emby' ? 'Emby' : 'Jellyfin'}'s address?`);
    const users = await usersOf(probe, key);
    const next = {
      ...probe, key: sealIt(key, `jf-key/${probe.id}`), version: String(info.json?.Version ?? '').slice(0, 30),
      selfPick: old?.selfPick ?? true,
      links: old?.links ?? {},
    };
    // nobody linked yet: people whose names match a user there are linked to start with (the admin can change it)
    if (!old) {
      const taken = new Set();
      for (const p of S.people().filter((x) => !x.gone)) {
        const u = users.find((x) => x.name.trim().toLowerCase() === p.name.trim().toLowerCase() && !taken.has(x.id));
        if (u) {
          next.links[p.id] = u;
          taken.add(u.id);
        }
      }
    }
    m.servers = old ? list.map((x) => (x.id === old.id ? next : x)) : [...list, next];
    save(m);
    return { id: next.id };
  }
  /** Change who's who, whether people may pick themselves, the name or the address away. */
  async function patchServer(id, body) {
    const m = cfg();
    const x = (m.servers ?? []).find((y) => y.id === id);
    if (!x) throw new HttpError(404, 'not-found', "That music server isn't set up here.");
    if (body.selfPick != null) x.selfPick = !!body.selfPick;
    if (body.name != null || body.awayUrl != null) Object.assign(x, cleanServer({ name: body.name, awayUrl: body.awayUrl }, x));
    if (body.links && typeof body.links === 'object') {
      const users = await usersOf(x);
      x.links ??= {};
      for (const [person, uid] of Object.entries(body.links)) {
        if (!S.person(person)) throw new HttpError(400, 'person', "One of those people isn't on this server any more.");
        if (uid == null || uid === '') {
          delete x.links[person];
          continue;
        }
        const u = users.find((y) => y.id === String(uid));
        if (!u) throw new HttpError(400, 'user', "That user isn't on the music server any more.");
        // one person to a user: whoever had it before isn't linked any more
        for (const [p, l] of Object.entries(x.links)) if (l.id === u.id && p !== person) delete x.links[p];
        x.links[person] = u;
      }
    }
    save(m);
  }
  function removeServer(id) {
    const m = cfg();
    if (!(m.servers ?? []).some((x) => x.id === id)) throw new HttpError(404, 'not-found', "That music server isn't set up here.");
    m.servers = m.servers.filter((x) => x.id !== id);
    save(m);
  }
  /** For the Music tab: each server with its users, whether Quick Connect is on, and who's who. Never the key. */
  async function serversStatus() {
    const out = [];
    for (const x of servers()) {
      let users = [];
      let quickConnect = false;
      let error = null;
      try {
        users = await usersOf(x);
        quickConnect = await quickConnectOn(x);
      } catch (e) {
        error = e.message;
      }
      out.push({ id: x.id, kind: x.kind, name: x.name, url: x.url, awayUrl: x.awayUrl ?? null, version: x.version ?? '', selfPick: !!x.selfPick, users, quickConnect, links: x.links ?? {}, error });
    }
    return out;
  }
  /** A phone's view: every server, who this person is there, and (only when picking is allowed) who's still free. */
  async function accounts(person) {
    const out = [];
    for (const x of servers()) {
      const me = x.links?.[person] ?? null;
      let users = [];
      let quickConnect = false;
      try {
        if (!me && x.selfPick) {
          const claimed = new Set(Object.values(x.links ?? {}).map((l) => l.id));
          users = (await usersOf(x)).filter((u) => !claimed.has(u.id));
        }
        quickConnect = await quickConnectOn(x);
      } catch {
        // unreachable just now: the phone can still use the address and fill in the name
      }
      out.push({ id: x.id, kind: x.kind, name: x.name, url: x.url, awayUrl: x.awayUrl ?? null, me, users, selfPick: !!x.selfPick, quickConnect });
    }
    return { accounts: out };
  }
  /**
   * Sign a phone in with Quick Connect: the phone started it on Jellyfin and sends the code; the server approves it for
   * this person's user there (picking that user first if they may and it's free), with the admin key.
   */
  async function link(person, body) {
    const x = serverOf(String(body.account ?? ''));
    if (!x) throw new HttpError(404, 'not-found', "That music server isn't set up on Plenty Connect.");
    const code = String(body.code ?? '').trim();
    if (!/^[A-Za-z0-9]{4,20}$/.test(code)) throw new HttpError(400, 'code', "That Quick Connect code doesn't look right.");
    if (x.kind !== 'jellyfin') throw new HttpError(409, 'no-quick-connect', 'Emby has no Quick Connect: sign in with your password once.');
    const m = cfg();
    const live = m.servers.find((y) => y.id === x.id);
    let me = live.links?.[person] ?? null;
    if (!me) {
      if (!live.selfPick) throw new HttpError(403, 'not-linked', "An admin hasn't said who you are on this music server yet. Ask them to, on the server's Music tab.");
      const want = String(body.userId ?? '');
      if (!want) throw new HttpError(400, 'userId', 'Pick who you are first.');
      const users = await usersOf(live);
      const u = users.find((y) => y.id === want);
      if (!u) throw new HttpError(404, 'userId', "That user isn't on the music server.");
      if (Object.values(live.links ?? {}).some((l) => l.id === u.id)) throw new HttpError(403, 'taken', 'Someone else here is already that user. Ask an admin if that\'s wrong.');
      live.links = { ...(live.links ?? {}), [person]: u };
      save(m);
      me = u;
      S.note('music-user-picked', { person, server: x.id });
    }
    if (!(await quickConnectOn(live).catch(() => false))) throw new HttpError(403, 'quick-connect-off', 'Quick Connect is off on Jellyfin. An admin can turn it on (Dashboard › General), or sign in with your password.');
    const r = await jf(live, 'POST', `/QuickConnect/Authorize?code=${encodeURIComponent(code)}&userId=${encodeURIComponent(me.id)}`).catch(() => ({ ok: false, status: 0 }));
    if (!r.ok) {
      log(`plenty-connect: Jellyfin didn't approve a Quick Connect code (${r.status})`);
      throw new HttpError(409, 'quick-connect-failed', "Jellyfin didn't let Plenty Connect approve that code for you. Sign in with your password instead (it's filled in for you).");
    }
    return { ok: true, user: me };
  }

  // ------------------------------------------------------------ carry on elsewhere (now playing)
  const NP_DAYS = 7;
  const str = (v, max) => String(v ?? '').slice(0, max);
  /** One device's now playing, kept sealed per person and device (replacing that device's last one). */
  function putNowPlaying(person, body) {
    const deviceId = String(body.deviceId ?? '');
    if (!/^[A-Za-z0-9_-]{8,64}$/.test(deviceId)) throw new HttpError(400, 'deviceId', 'Send the deviceId this install made (8 to 64 letters, digits, - or _).');
    const items = Array.isArray(body.items) ? body.items : null;
    if (!items) throw new HttpError(400, 'items', 'Send the queue as items: [...].');
    if (items.length > 400) throw new HttpError(413, 'too-many', 'Send at most 400 songs.');
    const num = (v) => (Number.isFinite(Number(v)) ? Number(v) : null);
    const data = {
      deviceId, device: str(body.device, 100),
      items: items.map((it) => ({ server: str(it?.server, 300), id: str(it?.id, 200), title: str(it?.title, 300), artist: str(it?.artist, 300), album: str(it?.album, 300), durationMs: num(it?.durationMs) })),
      index: Math.max(0, Math.min(items.length, Number.parseInt(body.index, 10) || 0)), positionMs: Math.max(0, num(body.positionMs) ?? 0),
      at: num(body.at) ?? now(), from: str(body.from, 100),
    };
    const blob = seal(S.key, Buffer.from(JSON.stringify(data)), `nowplaying/${person}/${deviceId}`);
    if (blob.length > 300 * 1024) throw new HttpError(413, 'too-big', 'That queue is too big to keep.');
    S.db.prepare('INSERT INTO nowplaying (person, device, at, data) VALUES (?, ?, ?, ?) ON CONFLICT(person, device) DO UPDATE SET at = excluded.at, data = excluded.data').run(person, deviceId, now(), blob);
    return { ok: true };
  }
  /** This person's sessions on every device, newest first; anything older than 7 days goes. */
  function nowPlaying(person) {
    S.db.prepare('DELETE FROM nowplaying WHERE person = ? AND at < ?').run(person, now() - NP_DAYS * 86_400_000);
    const rows = S.db.prepare('SELECT device, at, data FROM nowplaying WHERE person = ? ORDER BY at DESC').all(person);
    const sessions = [];
    for (const r of rows) {
      try {
        sessions.push(JSON.parse(open(S.key, r.data, `nowplaying/${person}/${r.device}`).toString('utf8')));
      } catch {
        // one that can't be opened isn't offered
      }
    }
    return { sessions };
  }
  function tidyNowPlaying() {
    return S.db.prepare('DELETE FROM nowplaying WHERE at < ?').run(now() - NP_DAYS * 86_400_000).changes;
  }
  /** Who each person is on the music servers, and how many requests they've made (the Users tab). */
  function personSummary(person) {
    return {
      links: servers().filter((x) => x.links?.[person]).map((x) => ({ server: x.name, user: x.links[person].name })),
      requests: requests().filter((r) => r.person === person).slice(-20).reverse().map(out),
    };
  }

  // ------------------------------------------------------------ what phones and the web page see

  // ------------------------------------------------------------ who gets Music Assistant's token
  // The app talks to Music Assistant itself, so a phone that may use the speakers gets its address and token. An admin
  // picks who (0.20.0: everyone, as before, or just the people picked), and is told to give Plenty Music a Music
  // Assistant user of its own that isn't an admin there: the server can't take a token back from a phone.
  const maAccessOf = (m = cfg()) => ({ everyone: m.ma?.access?.everyone ?? true, people: Array.isArray(m.ma?.access?.people) ? m.ma.access.people : [] });
  const mayUseMa = (person) => {
    const a = maAccessOf();
    return a.everyone || a.people.includes(person);
  };
  function setMaAccess({ everyone, people }) {
    const m = cfg();
    if (!m.ma) throw new HttpError(409, 'ma', 'Connect Music Assistant first.');
    const a = maAccessOf(m);
    if (everyone != null) a.everyone = !!everyone;
    if (Array.isArray(people)) {
      for (const id of people) if (!S.person(String(id))) throw new HttpError(400, 'person', "One of those people isn't on this server any more.");
      a.people = [...new Set(people.map(String))];
    }
    m.ma.access = a;
    save(m);
  }

  function phoneConfig(person = null) {
    const m = cfg();
    const ma = m.ma && (person == null || mayUseMa(person)) ? { url: m.ma.url, token: secret(m.ma.token, 'ma-token') } : null;
    return {
      requests: !!m.lidarr, wholeArtist: !!m.lidarr?.wholeArtist, approval: !!m.lidarr?.approval,
      musicAssistant: ma, links: true,
      why: m.lidarr ? null : 'Your Plenty Connect server doesn\'t have Lidarr connected yet. An admin adds it on the server\'s Music tab.',
    };
  }

  function myRequests(person) {
    return { requests: requests().filter((r) => r.person === person).reverse().slice(0, 100).map(out) };
  }

  async function status() {
    const m = cfg();
    return {
      lidarr: m.lidarr ? { url: m.lidarr.url, version: m.lidarr.version, rootFolder: m.lidarr.rootFolder, qualityProfileId: m.lidarr.qualityProfileId, metadataProfileId: m.lidarr.metadataProfileId, approval: !!m.lidarr.approval, wholeArtist: !!m.lidarr.wholeArtist, choices: await lidarrChoices() } : null,
      musicAssistant: m.ma ? { url: m.ma.url, access: maAccessOf(m) } : null,
      odesli: !!m.odesli?.key,
      requests: requests().slice().reverse().slice(0, 200).map((r) => ({ ...out(r), ...(r.detail ? { detail: r.detail } : {}) })),
      servers: await serversStatus(),
    };
  }

  async function setMusicAssistant({ url, token }) {
    const u = cleanUrl(url, 'Music Assistant');
    const old = cfg().ma;
    const t = String(token ?? '').trim() || (old?.url === u ? secret(old.token, 'ma-token') : null);
    if (!t) throw new HttpError(400, 'ma-token', 'Paste a Music Assistant token (Music Assistant: Settings › Users › Create token).');
    const r = await get(u + '/api', { method: 'POST', headers: { Authorization: `Bearer ${t}` }, body: { command: 'players/all', message_id: 'check', args: {} } });
    if (r.status === 401 || r.status === 403) throw new HttpError(400, 'ma-token', 'Music Assistant didn\'t accept that token.');
    if (!r.ok) throw new HttpError(502, 'ma', `Music Assistant answered ${r.status}. It needs version 2.7 or newer.`);
    const m = cfg();
    m.ma = { url: u, token: sealIt(t, 'ma-token'), ...(old?.access ? { access: old.access } : {}) };
    save(m);
    const players = Array.isArray(r.json?.result ?? r.json) ? (r.json?.result ?? r.json).length : 0;
    return { ok: true, players };
  }

  function setOptions(body) {
    const m = cfg();
    if (m.lidarr) {
      for (const k of ['approval', 'wholeArtist']) if (body[k] != null) m.lidarr[k] = !!body[k];
      for (const k of ['rootFolder', 'qualityProfileId', 'metadataProfileId']) if (body[k] != null) m.lidarr[k] = body[k];
    }
    if (body.odesliKey != null) m.odesli = String(body.odesliKey).trim() ? { key: sealIt(String(body.odesliKey).trim(), 'odesli-key') } : null;
    if (body.country != null && /^[A-Z]{2}$/.test(String(body.country))) m.country = String(body.country);
    save(m);
    if (body.maAccess != null && typeof body.maAccess === 'object') setMaAccess(body.maAccess);
  }

  function disconnect(what) {
    const m = cfg();
    if (what === 'lidarr') delete m.lidarr;
    if (what === 'ma') delete m.ma;
    save(m);
  }

  return { putServer, patchServer, removeServer, accounts, link, putNowPlaying, nowPlaying, tidyNowPlaying, personSummary, phoneConfig, setMaAccess, mayUseMa, request, myRequests, links, addFind, myFinds, removeFinds, personData, forgetPerson, status, connectLidarr, setMusicAssistant, setOptions, disconnect, decide, findRelease };
}
