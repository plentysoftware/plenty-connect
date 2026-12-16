// Plenty Connect: the household server for the Plenty apps. Runs with Node 22.13+ and nothing else.
//   PORT (8787)  DATA_DIR (/data)  PLENTY_DATA_KEY_FILE (optional, keeps the data key off the data disk)

import { createServer } from 'node:http';
import { readFileSync, existsSync, statSync, unlinkSync } from 'node:fs';
import { join, extname, normalize, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { openStore } from './store.mjs';
import { restorePending, askRestore } from './restore.mjs';
import { makeApi, VERSION } from './api.mjs';
import { HttpError } from './auth.mjs';
import { makeHA } from './ha.mjs';
import { makeMusic } from './music.mjs';
import { makePlants } from './plants.mjs';
import { makeLinks } from './links.mjs';
import { makeBackups } from './backup.mjs';
import { makeMaps } from './maps.mjs';
import { makeParcels } from './parcels.mjs';
import { makeApps } from './apps.mjs';
import { makeRestock } from './restock.mjs';
import { BOX_HEADER, parseBoxHeader, boxKeys, sealBox, openBox } from './box.mjs';
import { parseProxies, DEFAULT_PROXIES } from './net.mjs';

/** An environment switch: on unless it says 0, false, no or off (or the other way round, with [dflt] false). */
const envFlag = (v, dflt) => {
  const s = String(v ?? '').trim();
  if (!s) return dflt;
  return !/^(0|false|no|off)$/i.test(s);
};
/** The compose file's example token, and anything as weak, never turns the updater on. */
const UPDATE_TOKEN_MIN = 24;
export const weakUpdateToken = (t) => t.length < UPDATE_TOKEN_MIN || /change-?me|example|placeholder|your-?token|^(.)\1+$/i.test(t) || new Set(t).size < 8;

/**
 * The black-box tests' switch (PLENTY_TEST_FIXTURES=1: a settable clock and a pretend web, for test/blackbox only).
 * Returns why it must not run here, or null. It's never allowed in production (NODE_ENV=production, as the Docker
 * image sets) or inside a container (Docker or Podman), so it can't be turned on for a real household by mistake.
 */
export function testFixturesRefusal(env = process.env, exists = existsSync) {
  if (!/^(1|true|yes)$/i.test(String(env.PLENTY_TEST_FIXTURES ?? '').trim())) return null;
  if (String(env.NODE_ENV ?? '').trim().toLowerCase() === 'production') return 'PLENTY_TEST_FIXTURES is for tests only and is never allowed with NODE_ENV=production. Remove it.';
  if (exists('/.dockerenv') || exists('/run/.containerenv')) return 'PLENTY_TEST_FIXTURES is for tests only and is never allowed inside a container. Remove it.';
  return null;
}

const HERE = dirname(fileURLToPath(import.meta.url));
const PUBLIC = join(HERE, '..', 'public');
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.svg': 'image/svg+xml', '.png': 'image/png', '.json': 'application/json', '.webmanifest': 'application/manifest+json', '.woff2': 'font/woff2' };
const SECURITY = {
  'X-Content-Type-Options': 'nosniff',
  'Referrer-Policy': 'no-referrer',
  'X-Robots-Tag': 'noindex, nofollow',
  'X-Frame-Options': 'DENY',
  'Cross-Origin-Opener-Policy': 'same-origin',
  'Cross-Origin-Resource-Policy': 'same-origin',
  'Permissions-Policy': 'camera=(), microphone=(), geolocation=(), payment=(), usb=(), interest-cohort=()',
  'Content-Security-Policy': "default-src 'self'; img-src 'self' data: blob:; style-src 'self'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
};

/** Over https (directly or behind a proxy that says so), browsers are told to stay on https. */
const hsts = (req) => (req?.socket?.encrypted || /^https$/i.test(String(req?.headers?.['x-forwarded-proto'] ?? '')) ? { 'Strict-Transport-Security': 'max-age=31536000' } : {});

export function makeServer({ dataDir, env = process.env, now = () => Date.now(), log = (...a) => console.error(...a), fetchFn = fetch, timers = true, restart = () => {}, linkGet } = {}) {
  // a backup asked for from the web page or the app goes back before the database opens
  restorePending(dataDir, log);
  const S = openStore(dataDir, { env, now });
  S.migratePassphrase();
  const ha = makeHA(S, { now, log, fetchFn });
  const music = makeMusic(S, { now, log, fetchFn });
  const plants = makePlants(S, { ha, log, fetchFn });
  // [linkGet]: how calendar links are fetched (tests give a stand-in for the internet)
  const links = makeLinks(S, { now, log, ...(linkGet ? { get: linkGet } : {}) });
  const backups = makeBackups(S, { now, log });
  const maps = makeMaps(S, { now });
  const parcels = makeParcels(S, { now });
  // 0.21.0: which apps sync, and Restock's own server inside this one (only while it's turned on)
  const apps = makeApps(S);
  apps.migrate();
  const restock = makeRestock(S, { dataDir, env, now, log, isOn: () => apps.isOn('restock'), addresses: () => ({ home: S.house()?.home || null, away: S.house()?.away || null }), haLink: () => ha.linkForRestock() });
  void restock.apply();
  const restoreLater = (date) => {
    askRestore(dataDir, date);
    setTimeout(restart, 300);
  };
  // Updating from the web page: the updater container (Watchtower) pulls the new image and restarts this one.
  // This container never touches Docker itself.
  const updateToken = String(env.PLENTY_UPDATE_TOKEN ?? '').trim();
  const updateUrl = String(env.PLENTY_UPDATE_URL ?? 'http://plenty-updater:8080').replace(/\/+$/, '');
  // 0.20.0: the updater can replace this container (it holds Docker's socket), so a short or example token is refused
  if (updateToken && weakUpdateToken(updateToken)) log(`plenty-connect: PLENTY_UPDATE_TOKEN is too short or still the example, so the Update button stays off. Use ${UPDATE_TOKEN_MIN}+ random letters and numbers (openssl rand -hex 24) on both containers.`);
  const updater = {
    ready: !!updateToken && !weakUpdateToken(updateToken),
    weak: !!updateToken && weakUpdateToken(updateToken),
    async start() {
      const u = `${updateUrl}/v1/update?container=${encodeURIComponent(env.PLENTY_CONTAINER_NAME ?? 'plenty-connect')}&async=true`;
      // the updater answers straight away (async); it then stops and replaces this container
      const r = await fetchFn(u, { method: 'POST', headers: { Authorization: `Bearer ${updateToken}` }, signal: AbortSignal.timeout(15000) }).catch((e) => {
        throw new HttpError(502, 'updater', `The updater didn't answer (${e.message}). Is it running in the same stack?`);
      });
      if (r.status === 401 || r.status === 403) throw new HttpError(502, 'updater', "The updater turned the request down: its token doesn't match PLENTY_UPDATE_TOKEN.");
      if (!r.ok) throw new HttpError(502, 'updater', `The updater answered ${r.status}.`);
    },
  };
  // PLENTY_STORAGE_PER_PERSON_GB: how much each person's phones can put on the server (pictures, recordings, backups). 0: no limit.
  const perPerson = Number(env.PLENTY_STORAGE_PER_PERSON_GB ?? 20);
  const storageLimit = Number.isFinite(perPerson) && perPerson > 0 ? Math.round(perPerson * 1024 ** 3) : 0;
  // PLENTY_TRUSTED_PROXIES: which proxies' forwarded addresses are believed (with PLENTY_TRUST_PROXY)
  const proxies = parseProxies(env.PLENTY_TRUSTED_PROXIES ?? DEFAULT_PROXIES);
  if (proxies.bad.length) log(`plenty-connect: PLENTY_TRUSTED_PROXIES has things that aren't addresses or ranges, left out: ${proxies.bad.join(', ')}`);
  // PLENTY_MIN_FREE_MB: below this much free space on the data disk, nothing new is taken (deleting still works). 0: off.
  const minFreeMb = Number(env.PLENTY_MIN_FREE_MB ?? 512);
  const handle = makeApi(S, {
    now, log, ha, music, plants, links, backups, maps, parcels, apps, restock, restoreLater, updater, storageLimit,
    // 0.32.0: how long the live channel holds a quiet poll (tests make it short)
    liveHoldMs: Number(env.PLENTY_LIVE_HOLD_MS) || 25000,
    trustProxy: /^cloudflare$/i.test(String(env.PLENTY_TRUST_PROXY ?? '').trim()) ? 'cloudflare' : /^(1|true|yes)$/i.test(String(env.PLENTY_TRUST_PROXY ?? '').trim()),
    trustedProxy: proxies.check,
    // PLENTY_ALLOW_OLD_SIGNATURES=0: phones must sign the 0.20.0 way (auth.mjs); on until every app is 0.20.0 or newer
    allowV1: envFlag(env.PLENTY_ALLOW_OLD_SIGNATURES, true),
    minFree: Number.isFinite(minFreeMb) && minFreeMb > 0 ? minFreeMb * 1024 * 1024 : 0,
    downloadMax: Math.round((Number(env.PLENTY_DOWNLOAD_MAX_GB ?? 2) || 2) * 1024 ** 3),
  });
  // The encrypted link is required (0.20.0: on unless PLENTY_REQUIRE_ENCRYPTION=0; every app since 0.2.0 uses it).
  const requireEncryption = envFlag(env.PLENTY_REQUIRE_ENCRYPTION, true);
  if (!S.house()) log(`plenty-connect: not set up yet. Open the web page and use this setup code: ${S.setupCode()}`);
  // Locked out? `docker exec plenty-connect touch /data/reset-passphrase`: within a minute (or at the next start) a
  // one-time recovery code goes to the log, for setting a new passphrase from the web page's sign-in screen.
  const resetFile = join(dataDir, 'reset-passphrase');
  const checkReset = () => {
    if (!existsSync(resetFile) || !S.house()) return;
    try {
      unlinkSync(resetFile);
    } catch {
      return log('plenty-connect: found reset-passphrase but could not remove it, so no recovery code was made. Check the data folder\'s permissions.');
    }
    const code = handle.startRecovery();
    log(`plenty-connect: RECOVERY CODE ${code} (good for an hour, once). Open the web page, tap "Forgot your passphrase?", and use it to set a new passphrase.`);
  };
  checkReset();
  // Every minute: Home Assistant, calendar links when due, and the nightly backup.
  let busy = false;
  const work = async () => {
    if (busy) return;
    busy = true;
    try {
      checkReset();
      await ha.cycle();
      await links.tick();
      const made = backups.tick();
      if (made) await restock.backUp(made).catch((e) => log('plenty-connect: Restock\'s backup failed', e));
      // big files' uploads nobody carried on with for a week
      S.dropStaleUploads(now() - 7 * 86_400_000);
      // 0.20.0: files sent through Plenty Files after their 7 days (and ones whose upload never finished, after a day),
      // and what people were playing in Plenty Music more than 7 days ago
      parcels.tidy();
      music.tidyNowPlaying();
      // people in the recycle bin whose 30 days are up: their data goes for good
      for (const p of S.purgeLeavers()) {
        music.forgetPerson(p.person);
        S.note('person-deleted', { ...p, by: 'after 30 days' });
        log(`plenty-connect: deleted a removed person's data after 30 days (${p.records} things)`);
      }
    } catch (e) {
      log('plenty-connect: background work failed', e);
    } finally {
      busy = false;
    }
  };
  const timer = timers ? setInterval(work, 60_000) : null;
  timer?.unref();

  // `box`: the answer key when the phone sent an encrypted request (box.mjs); the answer is encrypted too.
  const send = (res, status, obj, extra = {}, box = null) => {
    let body = Buffer.from(JSON.stringify(obj));
    const headers = { ...SECURITY, ...hsts(res.req), 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store', ...extra };
    if (box) {
      body = sealBox(box, body);
      headers['X-Plenty-Box'] = 'v1';
      headers['Content-Type'] = 'application/octet-stream';
    }
    headers['Content-Length'] = body.length;
    res.writeHead(status, headers);
    res.end(body);
  };

  const server = createServer(async (req, res) => {
    let url;
    try {
      url = new URL(req.url, 'http://x');
    } catch {
      return send(res, 400, { error: 'bad-url', message: "That address isn't valid." });
    }
    // Bodies are read only when a route wants them, with a size limit.
    let used = false;
    const readBody = (limit) => new Promise((resolve, reject) => {
      if (used) return resolve(Buffer.alloc(0));
      used = true;
      const chunks = [];
      let size = 0;
      let over = false;
      const tooBig = () => {
        // answered with 413 { error: "too-big" } (not a dropped connection, which a phone reads as "unreachable"):
        // what's still coming is read and thrown away first, up to a point, and only then answered, so the phone
        // has finished sending and reads the answer (answering at once and closing could reset the connection
        // under the phone while it was still sending; the Rust server reads on the same way)
        over = true;
        chunks.length = 0;
      };
      const refuse = () => reject(new HttpError(413, 'too-big', 'That is too big to send in one go.'));
      const declared = Number(req.headers['content-length']);
      if (Number.isFinite(declared) && declared > limit) tooBig();
      req.on('data', (c) => {
        size += c.length;
        if (over) {
          if (size > limit + 64 * 1024 * 1024) {
            req.destroy();
            refuse();
          }
          return;
        }
        if (size > limit) tooBig();
        else chunks.push(c);
      });
      req.on('end', () => {
        if (over) refuse();
        else resolve(Buffer.concat(chunks));
      });
      req.on('error', reject);
    });

    // Restock's phones (their own protocol, at this same address)
    if (restock.isPath(url.pathname)) return restock.serve(req, res, url);
    if (url.pathname.startsWith('/api/')) {
      // An encrypted request: open the body, and encrypt the answer.
      let box = null;
      let boxHeader = null;
      try {
        const phoneKey = parseBoxHeader(req.headers[BOX_HEADER]);
        if (phoneKey) {
          box = boxKeys(S.boxKey.priv, S.boxKey.pub, phoneKey);
          // what a phone signs (auth.mjs, version 2): the header as it sent it
          boxHeader = `v1 ${phoneKey}`;
        }
      } catch {
        return send(res, 400, { error: 'box', message: "That request's encryption couldn't be read. Update the app, or join the server again." });
      }
      const read = box
        ? async (limit) => {
            const blob = await readBody(limit + 28);
            if (!blob.length) return blob;
            try {
              return openBox(box.req, blob);
            } catch {
              throw new HttpError(400, 'box', "That request's encryption couldn't be read. Update the app, or join the server again.");
            }
          }
        : readBody;
      try {
        const out = await handle(req, res, url, read, { boxed: !!box, boxHeader, requireBox: requireEncryption });
        if (out && out.$handled) return;
        if (out && out.$file) {
          const file = box ? sealBox(box.res, out.$file) : out.$file;
          const headers = { ...SECURITY, ...hsts(req), 'Content-Type': box ? 'application/octet-stream' : out.type, 'Content-Length': file.length, 'Cache-Control': 'no-store' };
          if (box) headers['X-Plenty-Box'] = 'v1';
          if (out.name) headers['Content-Disposition'] = `attachment; filename="${out.name.replace(/[^A-Za-z0-9._-]/g, '_')}"`;
          res.writeHead(200, headers);
          return res.end(file);
        }
        return send(res, 200, out ?? { ok: true }, {}, box?.res);
      } catch (e) {
        if (res.headersSent) return res.destroy();
        if (e instanceof HttpError) return send(res, e.status, { ...(e.extra ?? {}), error: e.code, message: e.message }, e.code === 'too-big' ? { Connection: 'close' } : {}, box?.res);
        log('plenty-connect: error', req.method, url.pathname, e);
        return send(res, 500, { error: 'server', message: 'Something went wrong on the server. Check its log.' }, {}, box?.res);
      }
    }
    // The web page: files from public/, and index.html for everything else.
    if (req.method !== 'GET' && req.method !== 'HEAD') return send(res, 405, { error: 'method', message: 'Not allowed.' });
    let decoded;
    try {
      decoded = decodeURIComponent(url.pathname);
    } catch {
      return send(res, 400, { error: 'bad-url', message: "That address isn't valid." });
    }
    let path = normalize(decoded).replace(/^(\.\.[/\\])+/, '');
    let file = join(PUBLIC, path === '/link' || path === '/link/' ? '/link.html' : path);
    if (!file.startsWith(PUBLIC + '/') || !existsSync(file) || statSync(file).isDirectory()) file = join(PUBLIC, 'index.html');
    if (!existsSync(file)) return send(res, 404, { error: 'not-found', message: 'Nothing here.' });
    let body = readFileSync(file);
    // the page's script and styles carry the server's version, so a browser never keeps last version's for an hour
    if (file.endsWith('.html')) body = Buffer.from(body.toString('utf8').replace(/(\/(?:app|link)\.(?:js|css))"/g, `$1?v=${VERSION}"`));
    if (file === join(PUBLIC, 'app.js')) body = Buffer.from(body.toString('utf8').replace(/'(\.\/(?:qr|restock)\.js)'/g, `'$1?v=${VERSION}'`));
    res.writeHead(200, { ...SECURITY, ...hsts(req), 'Content-Type': TYPES[extname(file)] ?? 'application/octet-stream', 'Content-Length': body.length, 'Cache-Control': extname(file) === '.html' ? 'no-cache' : 'public, max-age=3600' });
    res.end(req.method === 'HEAD' ? undefined : body);
  });
  server.requestTimeout = 120_000;
  server.on('close', () => {
    if (timer) clearInterval(timer);
    void restock.close();
  });
  return { server, store: S, ha, links, backups, maps, parcels, music, apps, restock, work, handle, checkReset };
}

if (process.argv[1] && fileURLToPath(import.meta.url) === normalize(process.argv[1])) {
  // The real server never offers the test switch: only test/blackbox/start-node.mjs does, and only outside production.
  if (/^(1|true|yes)$/i.test(String(process.env.PLENTY_TEST_FIXTURES ?? '').trim())) {
    console.error(testFixturesRefusal() ?? 'PLENTY_TEST_FIXTURES is for tests only: the server itself never uses it. Remove it, or start test/blackbox/start-node.mjs.');
    process.exit(78);
  }
  const port = Number(process.env.PORT ?? 8787);
  const dataDir = process.env.DATA_DIR ?? '/data';
  // restart: to put a backup back. Docker (restart: unless-stopped) starts it again straight away.
  let stop = () => process.exit(0);
  // everything the server writes is its own user's alone (0.20.0)
  process.umask(0o077);
  const { server, store, restock } = makeServer({ dataDir, restart: () => stop(75) });
  server.listen(port, () => console.error(`Plenty Connect ${VERSION} on port ${port}, data in ${dataDir}`));
  stop = (code = 0) => {
    server.close(() => {
      restock.close().finally(() => {
        store.close();
        process.exit(code);
      });
    });
    server.closeAllConnections?.();
    setTimeout(() => process.exit(code), 5000).unref();
  };
  process.on('SIGTERM', () => stop(0));
  process.on('SIGINT', () => stop(0));
}
