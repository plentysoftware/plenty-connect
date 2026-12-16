// The HTTP API: /api/v1/... (docs/protocol.md has the full list).
//   Anyone:  health, about, setup (only before there's a household), web login, join (with a code)
//   Phones:  hello, sync (get and send), files, leave
//   Admins: everything on the web page (a browser signed in with name and passphrase or a phone QR code, or an
//   admin's phone sending signed requests to the same routes)

import { fingerprint } from './box.mjs';
import { randomBytes, timingSafeEqual, createHash } from 'node:crypto';
import { statfsSync } from 'node:fs';
import { HttpError, makePhoneAuth, checkPublicKey, hashPassphrase, checkPassphrase, passphraseProblem } from './auth.mjs';
import { budgetKey, budgetAppId, budgetProblem, budgetLabel, BUDGET_ID } from './budget.mjs';
import { APPS, appOf, entryFor, offWords } from './apps.mjs';
import { makePublicLinks, LINKABLE } from './publiclinks.mjs';
import { COLLECTIONS, isCollection, parseShare, formatShare, rightOf, parentRef, viewOnlyShare, b64u, sha256, HOUSEHOLD, prefixOf, PIECE, nameKey, fileHashesIn, PRIVATE_ONLY, KEEP_IF_LEFT_OUT, CASCADE } from './store.mjs';
import { PLAIN_LINK_ERROR } from './links.mjs';
import { cleanAddress, placeOf } from './addr.mjs';
import { isHomeAddress, fetchableAddress } from './net.mjs';
import { isIP } from 'node:net';
import { toDownload, ics, zip, unzipStored } from './download.mjs';
import { KEEP_CHOICES } from './backup.mjs';
import { makeTwoStep, twoStepOf } from './twostep.mjs';

export const VERSION = '0.31.0';
const INVITE_TTL = 15 * 60 * 1000;
const SESSION_TTL = 30 * 24 * 3600 * 1000;
const COOKIE = 'plenty_session';
// Checked against when the name isn't known, so a wrong name takes as long as a wrong passphrase.
const DUMMY_HASH = hashPassphrase('not-a-real-passphrase-0000');
const NAME_MAX = 60;

/** A contact's name in words, whether it's plain words or the phones' { display, given, family }. */
export const nameText = (n) => (n && typeof n === 'object' ? String(n.display || [n.given, n.family].filter(Boolean).join(' ') || '') : String(n ?? ''));
/** Phone numbers or emails as words, whether plain words or the phones' { number } / { address }. */
const textsOf = (v, key) => (Array.isArray(v) ? v.map((x) => (x && typeof x === 'object' ? x[key] : x)).filter((x) => x != null && x !== '').map(String) : []);

const cleanName = (n, what = 'name') => {
  const s = String(n ?? '').replace(/\s+/g, ' ').trim();
  if (!s) throw new HttpError(400, 'name', `Give it a ${what}.`);
  if (s.length > NAME_MAX) throw new HttpError(400, 'name', `Keep the ${what} under ${NAME_MAX} characters.`);
  return s;
};

/** Big files: pieces of 4 MiB (store.PIECE); a phone may ask for up to 8 MiB at a time; whole files up to 48 MiB. */
const BIG_PIECE_MAX = 8 * 1024 * 1024;
const WHOLE_MAX = 48 * 1024 * 1024;
const UPLOAD_MAX = 4 * 1024 ** 3;

/** The most a record may be once written (JSON), notes a little more: so one phone can't fill the disk in a few requests. */
const RECORD_MAX = 2 * 1024 * 1024;
const NOTE_MAX = 6 * 1024 * 1024;
/** Ids nobody may use: they'd reach inherited properties wherever an id is a key. */
const RESERVED_IDS = new Set(['__proto__', 'constructor', 'prototype']);
/** JSON keys refused everywhere (a key like "__proto__" could change how the server's own objects behave). */
const BAD_KEYS = new Set(['__proto__', 'constructor', 'prototype']);
/** Downloads that carry files (pictures, recordings): their size is checked before they're made. */
const FILE_COLLS = new Set(['recordings', 'wallet', 'recipes', 'plants', 'warranties', 'contacts', 'photoshares', 'notes', 'budget']);
/** Recordings carry transcripts (up to about 400,000 characters), so they may be as big as a note (0.20.0). */
const BIG_RECORDS = new Set(['notes', 'recordings']);
/** Collections the web page never offers to download: Mail's backups are locked with the person's passphrase. */
const NO_DOWNLOAD = new Set(['mailsettings']);
/** The app keys phones send (org.plentysoftware.<key>), as people know the apps (the web page has the same list). */
export const APP_NAMES = {
  talk: 'Plenty Talk', phone: 'Plenty Phone', messages: 'Plenty Messages', contacts: 'Plenty Contacts', calendar: 'Plenty Calendar',
  notes: 'Plenty Notes', todo: 'Plenty To Do', connect: 'Plenty Connect', clock: 'Plenty Clock', recorder: 'Plenty Voice Recorder',
  wallet: 'Plenty Wallet', music: 'Plenty Music', recipes: 'Plenty Recipes', files: 'Plenty Files', maps: 'Plenty Maps',
  warranty: 'Plenty Warranty', gallery: 'Plenty Gallery', plants: 'Plenty Plants', weather: 'Plenty Weather', mail: 'Plenty Mail',
  calculator: 'Plenty Calculator', budget: 'Plenty Budget', pricetracker: 'Plenty Price Tracker',
};
/** An app's name from its key or its whole id (org.plentysoftware.gallery). */
export const appNameOf = (k) => {
  const key = String(k ?? '').replace(/^org\.plentysoftware\./, '').replace(/\.debug$/, '');
  return APP_NAMES[key] ?? (k ? String(k) : null);
};
/**
 * What this server can do that older ones couldn't (0.20.0), so an app can check for a feature instead of a version
 * number or a 404. Older apps ignore it.
 */
export const FEATURES = ['weather', 'mailsettings', 'parcels', 'ha-control', 'music-accounts', 'nowplaying', 'links', 'history-names', 'call-notes', 'keep-left-out', 'feed-expiry', 'container-delete', 'budget', 'parcel-limits', 'parcel-share-body', 'budget-receipt-photos', 'pricetracker', 'app-switches', 'public-links', 'settings-copy', 'restock-join', 'mine', 'apps-first-sync', 'live', 'log-only'];
/** A note's name as people know it: its file name without the folder or ".md", shortened at a word with "…". */
export const noteLabel = (path, max = 90) => {
  const t = String(path ?? '').split('/').pop().replace(/\.md$/i, '').trim();
  if (t.length <= max) return t;
  const cut = t.slice(0, max);
  const at = cut.lastIndexOf(' ');
  return `${(at > max * 0.6 ? cut.slice(0, at) : cut).replace(/[\s.,;:–-]+$/, '')}…`;
};
/** Phones' backups: how many different apps one phone may keep backups for. */
const BACKUP_APPS_MAX = 24;
/** Map regions someone who isn't an admin may add. */
const MAP_REGIONS_PER_PERSON = 10;

export function makeApi(S, { now = () => Date.now(), log = () => {}, ha, music, plants, links, backups, maps, parcels, restoreLater = null, trustProxy = false, trustedProxy = () => false, allowV1 = true, minFree = 0, apps = null, restock = null, downloadMax = 2 * 1024 ** 3, updater = null, storageLimit = 0, liveHoldMs = 25000 } = {}) {
  const phoneAuth = makePhoneAuth(S, { now, allowV1 });
  /** What a phone without the encrypted link is told (an app from before 0.2.0, or a phone that joined before it). */
  const NEED_BOX = 'This server only takes encrypted requests. Update the app, or join the server again with a new QR code.';
  /** A new or changed name for a person: not the same as (or a look-alike of) anyone else's on the server (0.20.0). */
  const uniqueName = (name, except = null) => {
    if (S.nameTaken(name, except)) throw new HttpError(409, 'name-taken', 'Someone on this server already has that name (or one that looks the same). Use another, like adding an initial.');
    return name;
  };
  const direct = (req) => String(req.socket?.remoteAddress ?? '').replace(/^::ffff:/, '');
  /**
   * Who is asking. Proxy headers are only believed with PLENTY_TRUST_PROXY, and only when the connection itself
   * comes from a trusted proxy (PLENTY_TRUSTED_PROXIES; by default the server itself and Docker's own networks): someone
   * reaching the port directly, or any other gadget at home, can't make up their own address (0.20.0).
   * PLENTY_TRUST_PROXY=cloudflare uses CF-Connecting-IP; otherwise the last X-Forwarded-For address (the one the proxy
   * added; anything before it the visitor could have written). As restock-server does.
   */
  const viaProxy = (req) => !!trustProxy && trustedProxy(direct(req));
  const clientIp = (req) => {
    const d = direct(req);
    if (!viaProxy(req)) return d;
    if (trustProxy === 'cloudflare' && req.headers['cf-connecting-ip']) return String(req.headers['cf-connecting-ip']).trim();
    const xff = String(req.headers['x-forwarded-for'] ?? '').split(',').map((x) => x.trim()).filter(Boolean);
    return xff.length ? xff[xff.length - 1] : d;
  };
  const forwarded = (req) => !!(req.headers['x-forwarded-for'] || req.headers['cf-connecting-ip'] || req.headers['x-real-ip'] || req.headers.forwarded);
  let warned = false;
  /**
   * Is this request from home? A request that came through a proxy the server doesn't trust is never "home", whatever
   * address it comes from: it's someone outside, passed on by a tunnel or proxy (0.20.0, failing safe).
   */
  const atHome = (req, ip) => {
    if (forwarded(req) && !viaProxy(req)) {
      if (!warned) {
        warned = true;
        log(`plenty-connect: a request came through a proxy (${trustProxy ? 'not one in PLENTY_TRUSTED_PROXIES' : 'PLENTY_TRUST_PROXY isn\'t set'}), so it's treated as from away. Set PLENTY_TRUST_PROXY (and PLENTY_TRUSTED_PROXIES) to say which proxy is yours: see docs/configuration.md.`);
      }
      return false;
    }
    return isHomeAddress(ip);
  };
  const fails = new Map(); // ip -> { n, until }
  const two = makeTwoStep(S, { now, HttpError, isHomeAddress });
  const accounts = new Map(); // name key -> { n, since, until, level }

  const cookieOf = (req) => {
    const m = new RegExp(`(?:^|;\\s*)${COOKIE}=([A-Za-z0-9_-]+)`).exec(String(req.headers.cookie ?? ''));
    return m ? m[1] : null;
  };
  /** The web page is for admins: a session is theirs, and stops working the moment they're no longer an admin. */
  const needWeb = (req) => {
    const t = cookieOf(req);
    const s = t ? S.session(t) : null;
    const p = s?.person ? S.person(s.person) : null;
    if (!s || !p || !p.admin) throw new HttpError(401, 'signin', 'Sign in with your name and passphrase (admins only).');
    return { token: t, person: p };
  };
  const newSession = (res, req, person) => {
    const token = b64u(randomBytes(32));
    S.addSession(token, SESSION_TTL, String(req.headers['user-agent'] ?? '').slice(0, 120), person);
    const secure = req.socket?.encrypted || /https/i.test(String(req.headers['x-forwarded-proto'] ?? '')) ? '; Secure' : '';
    res.setHeader('Set-Cookie', `${COOKIE}=${token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=${SESSION_TTL / 1000}${secure}`);
  };
  // Wrong passphrases and codes (0.20.0):
  //   - per address: 5 tries, then a wait that doubles each time (up to an hour), at home too;
  //   - per name signed in with: 10 wrong in 15 minutes and that name can't sign in from away for a while (15 minutes,
  //     doubling up to a day while it goes on); at home only after 30. Guesses spread over many addresses get nowhere,
  //     and they only ever lock out the name being guessed, and only from away: never everyone;
  //   - the setup and recovery codes (short, and rarely used) also have a household-wide brake from away.
  const brake = { n: 0, since: 0, until: 0 };
  const ACCOUNT_WINDOW = 15 * 60_000;
  const slowDown = (ip, { home = isHomeAddress(ip), account = null, brakeToo = false } = {}) => {
    const f = fails.get(ip);
    if (f && f.until > now()) throw new HttpError(429, 'slow', 'Too many wrong tries. Wait a minute and try again.');
    if (account != null) {
      const a = accounts.get(nameKey(account));
      if (a && a.until > now() && (!home || a.n >= 30)) throw new HttpError(429, 'slow', home ? 'Too many wrong passphrases for that name lately. Wait a few minutes and try again.' : 'Too many tries for that name. Sign in at home, or with your phone.');
    }
    if (brakeToo && brake.until > now() && !home) throw new HttpError(429, 'slow', 'Too many wrong tries lately. Wait a few minutes and try again.');
  };
  const failed = (ip, { home = isHomeAddress(ip), account = null, brakeToo = false } = {}) => {
    const f = fails.get(ip) ?? { n: 0, until: 0 };
    f.n += 1;
    if (f.n >= 5) f.until = now() + Math.min(60_000 * 2 ** (f.n - 5), 3600_000);
    fails.set(ip, f);
    if (fails.size > 10_000) for (const [k, v] of fails) if (v.until < now()) fails.delete(k);
    if (account != null) {
      const k = nameKey(account);
      const a = accounts.get(k) ?? { n: 0, since: now(), until: 0, level: 0 };
      if (now() - a.since > ACCOUNT_WINDOW && a.until < now()) Object.assign(a, { n: 0, since: now() });
      a.n += 1;
      if (a.n >= 10) {
        a.until = now() + Math.min(ACCOUNT_WINDOW * 2 ** a.level, 86_400_000);
        a.level = Math.min(a.level + 1, 7);
      }
      accounts.set(k, a);
      if (accounts.size > 10_000) for (const [x, v] of accounts) if (v.until < now() && now() - v.since > ACCOUNT_WINDOW) accounts.delete(x);
    }
    if (!brakeToo || home) return;
    if (now() - brake.since > 600_000) Object.assign(brake, { n: 0, since: now() });
    brake.n += 1;
    if (brake.n > 30) brake.until = now() + 300_000;
  };
  // ---- limits per person on what costs the household (a Pl@ntNet day's quota, the AI, Lidarr, fetching links) ----
  const used = new Map(); // person + what -> times
  const perPerson = (person, what, max, windowMs) => {
    const k = `${person}\n${what}`;
    const t = now();
    const list = (used.get(k) ?? []).filter((x) => x > t - windowMs);
    if (list.length >= max) throw new HttpError(429, 'slow', "You've done that a lot just now. Try again in a little while.");
    list.push(t);
    used.set(k, list);
    if (used.size > 20_000) for (const [x, v] of used) if (!v.some((y) => y > t - 86_400_000)) used.delete(x);
  };
  // ---- free space on the data disk: below the floor, nothing new is taken (deleting still works) ----
  let freeAt = 0;
  let free = Infinity;
  const diskRoom = (more = 0) => {
    if (!minFree) return;
    if (now() - freeAt > 30_000 || more > 64 * 1024 * 1024) {
      try {
        const st = statfsSync(S.dataDir);
        free = Number(st.bavail) * Number(st.bsize);
      } catch {
        free = Infinity;
      }
      freeAt = now();
    }
    if (free - more < minFree) throw new HttpError(507, 'disk-full', "The server's disk is nearly full, so it can't take anything new. An admin needs to free some space.");
  };
  /** Web routes only answer requests from the server's own page: a page elsewhere can't use a signed-in browser. */
  const sameOrigin = (req) => {
    const origin = req.headers.origin;
    if (!origin) return;
    let o;
    try {
      o = new URL(origin).host.toLowerCase();
    } catch {
      o = null;
    }
    // The page's own address: as the browser asked for it, as a proxy passed it on, or a home/away address.
    const h = S.house() ?? {};
    const hostOf = (u) => {
      try {
        return new URL(u).host.toLowerCase();
      } catch {
        return null;
      }
    };
    const allowed = new Set([req.headers.host, req.headers['x-forwarded-host'], hostOf(h.home), hostOf(h.away)]
      .filter(Boolean).map((x) => String(x).split(',')[0].trim().toLowerCase()));
    if (!o || !allowed.has(o)) throw new HttpError(403, 'origin', 'That request came from another web page, so it was refused.');
  };
  const addresses = () => {
    const h = S.house() ?? {};
    return { home: h.home || null, away: h.away || null };
  };
  /** The link a phone gets from a QR code. */
  const joinLink = (code) => {
    const a = addresses();
    const q = new URLSearchParams({ s: S.serverId, c: code, k: fingerprint(S.boxKey.pub) });
    if (a.home) q.set('h', a.home);
    if (a.away) q.set('a', a.away);
    return `plentyconnect://join?${q}`;
  };
  /** Learn a home or away address from how the page was opened, if we don't have one. */
  const learnAddress = (req) => {
    const host = req.headers['x-forwarded-host'] || req.headers.host;
    if (!host) return;
    const proto = /https/i.test(String(req.headers['x-forwarded-proto'] ?? '')) || req.socket?.encrypted ? 'https' : 'http';
    const p = placeOf(`${proto}://${host}`, isHomeAddress);
    const h = S.house();
    if (!p || !h) return;
    if (p.home && !p.loop && !h.home) h.home = p.home;
    else if (p.home && p.loop && !h.home) h.home = p.home;
    if (p.away && !h.away) h.away = p.away;
    S.setHouse(h);
  };

  const personOut = (p) => p && { id: p.id, name: p.name, admin: !!p.admin, hasPassphrase: !!p.hasPass, gone: p.gone ?? null, deleteAt: p.leaveAt ?? null };
  /** Everyone still on the server (not left or removed). */
  const active = () => S.people().filter((p) => !p.gone);
  /** The recycle bin: people who left or were removed, their data kept or waiting to be deleted. */
  const removedOut = () => S.people().filter((p) => p.gone).map((p) => ({ ...personOut(p), records: S.ownedCount(p.id) }));
  const LEAVE_DAYS = 30;
  const deviceOut = (d) => ({ id: d.id, name: d.name, person: d.person, app: d.app, version: d.version, apps: d.apps, added: d.added, seen: d.seen, synced: d.synced, removed: d.removed ?? null, device: d.grp ? `grp_${d.grp.slice(0, 12)}` : d.id });
  /** A phone's group: its Android ID (the same for every app signed with the Plenty key), hashed with this server's id. */
  const groupOf = (g) => {
    const x = String(g ?? '').trim();
    return /^[A-Za-z0-9_-]{8,128}$/.test(x) ? b64u(sha256(`${S.serverId}\n${x}`)).slice(0, 22) : null;
  };
  /** Which install of an app a phone is (0.11 apps make a random one, kept until the app is uninstalled). */
  const installOf = (x) => {
    const v = String(x ?? '').trim();
    return /^[A-Za-z0-9_-]{16,64}$/.test(v) ? v : null;
  };
  /** Where this app can take its things back from: its old installs on this phone, and the person's old phones. */
  const restoreOut = (deviceId) => S.restoreSources(deviceId).map((x) => ({ prefix: x.prefix, name: x.name, removed: x.removed, replaced: x.replaced, samePhone: x.samePhone, records: x.records }));
  /** Shown on phones and the web page: who something is shared with, in words. */
  const names = () => Object.fromEntries(S.people().map((p) => [p.id, p.name]));
  const listNames = (xs) => (xs.length <= 1 ? xs.join('') : `${xs.slice(0, -1).join(', ')} and ${xs[xs.length - 1]}`);
  const ownerName = (owner, n = names()) => (owner === HOUSEHOLD ? 'The household' : owner === 'ha' ? 'Home Assistant' : n[owner] ?? 'Someone');
  const shareLabel = (owner, share, n = names()) => {
    const s = parseShare(share);
    if (s.kind === 'household') {
      const base = `Everyone in the household (${s.view ? 'view only' : 'can edit'})`;
      const ex = s.people.filter((p) => s.rights[p] !== (s.view ? 'view' : 'edit'));
      return ex.length ? `${base}, ${listNames(ex.map((p) => n[p] ?? 'someone'))} ${s.view ? 'can edit' : 'view only'}` : base;
    }
    if (s.kind === 'people') {
      const edit = s.people.filter((p) => s.rights[p] === 'edit').map((p) => n[p] ?? 'someone');
      const view = s.people.filter((p) => s.rights[p] !== 'edit').map((p) => n[p] ?? 'someone');
      return [edit.length ? `${listNames(edit)} (can edit)` : '', view.length ? `${listNames(view)} (view only)` : ''].filter(Boolean).join(', ');
    }
    return owner === HOUSEHOLD ? 'Only admins' : owner === 'ha' ? 'Nobody (no one has Home Assistant)' : `Only ${n[owner] ?? 'them'}`;
  };
  /**
   * A to-do on one of the household's lists, or an event in one of its calendars, belongs to the household too when
   * whoever adds it can change that list or calendar (so anyone it's shared with "can change" can change or delete it).
   */
  const inHouseholdParent = (person, coll, data) => {
    const parent = coll === 'todo' ? ['todo', data?.listId] : coll === 'events' ? ['calendars', data?.calendar] : null;
    if (!parent || typeof parent[1] !== 'string') return false;
    const r = S.getRecord(parent[0], parent[1]);
    return !!r && !r.deleted && r.owner === HOUSEHOLD && S.canEdit(person, r.owner, r.share);
  };
  /** Deleting and re-sharing: the owner (every admin, for the household's things), or anyone who can change a household or Home Assistant thing. */
  const mayManage = (person, row) => S.owns(person, row.owner) || ((row.owner === HOUSEHOLD || row.owner === 'ha') && S.canEdit(person, row.owner, row.share));

  /**
   * 0.32.0: a log-only person (Little Joey's daycare, on their own phone) and the child a record is logged under:
   * the child's record when `person` is log only on it, else null. Only Little Joey's children have the level.
   */
  const logChild = (person, coll, data) => {
    if (coll !== 'littlejoey' || !data || typeof data !== 'object') return null;
    const pr = parentRef(coll, data);
    const parent = pr ? S.getRecord(pr[0], pr[1]) : null;
    return parent && !parent.deleted && rightOf(parent.share, person) === 'log' ? parent : null;
  };
  /** 0.32.0: something a log-only person logged themselves (they may change or delete it, and nothing else). */
  const ownLog = (person, coll, live) => {
    if (!live || coll !== 'littlejoey') return false;
    const d = S.readData(live);
    return d?.by === person && !!logChild(person, coll, d);
  };

  const checkShare = (share) => {
    const s = parseShare(share);
    if (s.kind === 'people' && !s.people.length) throw new HttpError(400, 'share', 'Pick at least one person to share with.');
    for (const id of s.people) if (!S.person(id)) throw new HttpError(400, 'share', "One of those people isn't on this server any more.");
    return formatShare(s);
  };

  // ---------------------------------------------------------------- routes
  const routes = [];
  /** [opts.v2]: a phone route only a version 2 signature may use (auth.mjs). */
  const on = (method, pattern, kind, fn, opts = {}) => routes.push({ method, re: new RegExp(`^${pattern}$`), kind, fn, ...opts });

  // ---- anyone ----
  on('GET', '/api/v1/health', 'open', () => ({ ok: true, version: VERSION }));
  // The server's key for the encrypted link (box.mjs). Phones check it against the fingerprint in the QR code.
  // signing: the request signatures this server takes (auth.mjs); a phone signs with 2 when it's listed
  on('GET', '/api/v1/box', 'open', () => ({ serverId: S.serverId, key: S.boxKey.pub, fingerprint: fingerprint(S.boxKey.pub), signing: allowV1 ? [1, 2] : [2] }));
  on('GET', '/api/v1/about', 'open', () => {
    const h = S.house();
    return { name: 'Plenty Connect', version: VERSION, serverId: S.serverId, setUp: !!h, house: h ? h.name : null, recovering: two.recovering() };
  });

  /** 0.21.0: the apps the setup page offers (names only: the same on every server). */
  on('GET', '/api/v1/apps', 'open', () => ({ apps: APPS.map(({ key, name }) => ({ key, name })) }));
  on('POST', '/api/v1/setup', 'open', ({ body, req, res, ip, home }) => {
    if (S.house()) throw new HttpError(409, 'set-up', 'This server is already set up. Sign in with your name and passphrase.');
    // Whoever reaches a new server first could claim it, so setting up needs the code from the server's log.
    slowDown(ip, { home, brakeToo: true });
    if (!S.checkSetupCode(body.setupCode)) {
      failed(ip, { home, brakeToo: true });
      throw new HttpError(403, 'setupCode', "That setup code isn't right. It's in the server's log (in Dockge: the container's log), or set PLENTY_SETUP_CODE.");
    }
    const problem = passphraseProblem(body.passphrase);
    if (problem) throw new HttpError(400, 'passphrase', problem);
    const name = cleanName(body.houseName ?? 'Home', 'household name');
    const you = cleanName(body.yourName, 'name');
    // 0.21.0: the apps picked on the setup page (none to start with). Left out altogether (a script, a test): every app but Restock.
    const on = Array.isArray(body.apps) ? body.apps.filter((k) => typeof k === 'string' && appOf(k)) : APPS.map((a) => a.key).filter((k) => k !== 'restock');
    S.setHouse({ name, home: null, away: null, made: now(), backups: { keepMonths: 3 }, ha: null, apps: Object.fromEntries(on.map((k) => [k, true])) });
    const p = S.addPerson(you, true);
    S.setPass(p.id, hashPassphrase(body.passphrase));
    learnAddress(req);
    void restock?.apply();
    S.note('set-up', { by: p.id });
    newSession(res, req, p.id);
    return { ok: true, house: name, person: personOut(p) };
  });

  on('POST', '/api/v1/web/login', 'open', ({ body, req, res, ip, home }) => {
    sameOrigin(req);
    const h = S.house();
    if (!h) throw new HttpError(409, 'not-set-up', 'This server isn\'t set up yet.');
    const account = String(body.name ?? '').trim().slice(0, 200);
    slowDown(ip, { home, account });
    const who = S.personByName(body.name);
    // the same answer (and about the same time) whether the name, the passphrase or admin is what's wrong
    const ok = checkPassphrase(body.passphrase, who?.pass ?? DUMMY_HASH) && !!who?.pass && !!who?.admin;
    if (!ok) {
      failed(ip, { home, account });
      S.note('sign-in-failed', { ip });
      throw new HttpError(401, 'passphrase', "That name and passphrase don't match an admin on this server.");
    }
    fails.delete(ip);
    learnAddress(req);
    // two-step sign-in: a yes in the Plenty Connect app first (the page waits on /web/login/wait)
    if (two.needed(ip, home)) return { twoStep: two.start(who, { browser: browserOf(req.headers['user-agent']), ip, home }) };
    newSession(res, req, who.id);
    S.note('signed-in', { ip, person: who.id });
    return { ok: true, person: personOut(S.person(who.id)) };
  });
  /** The web page, waiting for the yes on the phone (it alone has the poll key). */
  on('POST', '/api/v1/web/login/wait', 'open', ({ body, req, res, ip }) => {
    sameOrigin(req);
    const person = two.done(body.id, body.poll);
    if (!person) return { waiting: true };
    const who = S.person(person);
    if (!who?.admin || who.gone) throw new HttpError(403, 'admin', 'Only admins can sign in to the web page.');
    newSession(res, req, who.id);
    S.note('signed-in', { ip, person: who.id, by: 'two-step' });
    return { ok: true, person: personOut(who) };
  });
  on('POST', '/api/v1/web/login/cancel', 'open', ({ body, req }) => {
    sameOrigin(req);
    two.cancel(body.id, body.poll);
    return { ok: true };
  });
  /** The Plenty Connect app: sign-ins waiting for this person's yes, and the answer (the number picked, or no). */
  on('GET', '/api/v1/two-step', 'phone', ({ dev }) => ({ waiting: two.list(dev) }));
  on('POST', '/api/v1/two-step/([A-Za-z0-9_-]{16})', 'phone', ({ m, dev, body }) => two.answer(m[1], dev, { number: body.number, no: body.no === true }));

  /**
   * Locked out (the only admin forgot their passphrase, or has two-step on and lost their phone): someone with the
   * server itself runs `touch /data/reset-passphrase` in its container, and the server writes a one-time recovery code
   * to its log (good for an hour). With it, they set a new passphrase for someone on the server, who becomes an admin.
   */
  on('POST', '/api/v1/recover', 'open', ({ body, req, res, ip, home }) => {
    sameOrigin(req);
    if (!S.house()) throw new HttpError(409, 'not-set-up', 'This server isn\'t set up yet.');
    slowDown(ip, { home, brakeToo: true });
    if (!two.recovering()) throw new HttpError(409, 'not-recovering', 'There\'s no recovery code waiting. Run: docker exec plenty-connect touch /data/reset-passphrase (the code appears in the log within a minute).');
    // the code first (without using it up), so a wrong guess learns nothing about who's on the server
    if (!two.useRecovery(body.recoveryCode, { peek: true })) {
      failed(ip, { home, brakeToo: true });
      S.note('recovery-refused', { ip });
      throw new HttpError(403, 'recoveryCode', "That recovery code isn't right, or it was used already. It's in the server's log.");
    }
    const problem = passphraseProblem(body.passphrase);
    if (problem) throw new HttpError(400, 'passphrase', problem);
    const who = S.personByName(body.name);
    if (!who || who.gone) throw new HttpError(404, 'name', "There's nobody on this server with that name. Use the name on the web page's Users tab.");
    two.useRecovery(body.recoveryCode);
    S.setPass(who.id, hashPassphrase(body.passphrase));
    if (!who.admin) S.setAdmin(who.id, true);
    // a recovery may be because someone else got in: every web sign-in ends, not just this person's (0.20.0)
    S.dropAllSessions();
    if (body.twoStepOff === true) {
      const h = S.house();
      h.twoStep = { ...twoStepOf(h), on: false };
      S.setHouse(h);
    }
    fails.delete(ip);
    S.note('recovered', { person: who.id, ip, twoStepOff: body.twoStepOff === true });
    newSession(res, req, who.id);
    return { ok: true, person: personOut(S.person(who.id)) };
  });

  // ---- signing in with a phone (like WhatsApp Web) ----
  // The page asks for a sign-in QR code and shows it; an admin's phone scans it and says yes; the page (which
  // alone holds the second half, the poll key) then gets its session. A photo of the QR code is no use without
  // the page that asked for it, and only a phone of an admin can say yes.
  const qr = new Map(); // id -> { code hash, poll hash, expires, person, ip, home, browser }
  /** "Firefox on Windows": enough for someone to recognise their own computer. */
  const browserOf = (ua) => {
    const u = String(ua ?? '');
    const b = /Edg\//.test(u) ? 'Edge' : /OPR\/|Opera/.test(u) ? 'Opera' : /Firefox\//.test(u) ? 'Firefox' : /Chrome\//.test(u) ? 'Chrome' : /Safari\//.test(u) ? 'Safari' : 'A web browser';
    const os = /Windows/.test(u) ? 'Windows' : /Android/.test(u) ? 'Android' : /iPhone|iPad/.test(u) ? 'iPhone or iPad' : /Mac OS X|Macintosh/.test(u) ? 'a Mac' : /CrOS/.test(u) ? 'a Chromebook' : /Linux/.test(u) ? 'Linux' : null;
    return os ? `${b} on ${os}` : b;
  };
  const QR_TTL = 120_000;
  const hashOf = (x) => createHash('sha256').update(String(x)).digest();
  const sameHash = (a, b) => a.length === b.length && timingSafeEqual(a, b);
  on('POST', '/api/v1/web/qr', 'open', ({ req, ip, home: atHomeNow }) => {
    sameOrigin(req);
    if (!S.house()) throw new HttpError(409, 'not-set-up', 'This server isn\'t set up yet.');
    slowDown(ip, { home: atHomeNow });
    for (const [k, v] of qr) if (v.expires < now()) qr.delete(k);
    if (qr.size > 200) throw new HttpError(429, 'slow', 'Too many sign-in codes at once. Wait a minute.');
    // Phishing: someone outside could open this page, and send an admin the code's link to tap. So from away
    // it only works if an admin turned it on, and the phone says where and what is asking before it says yes.
    const home = atHomeNow;
    if (!home && !S.house().signInAway) throw new HttpError(403, 'away', 'Signing in with a phone only works at home. Sign in with your name and passphrase, or an admin can allow it from away in Settings.');
    const id = b64u(randomBytes(9));
    const code = b64u(randomBytes(18));
    const poll = b64u(randomBytes(24));
    qr.set(id, { code: hashOf(code), poll: hashOf(poll), expires: now() + QR_TTL, person: null, ip, home, browser: browserOf(req.headers['user-agent']) });
    const link = `plentyconnect://signin?${new URLSearchParams({ s: S.serverId, q: `${id}.${code}` })}`;
    return { id, poll, link, expires: now() + QR_TTL };
  });
  on('POST', '/api/v1/web/qr/([A-Za-z0-9_-]{12})', 'open', ({ m, body, req, res }) => {
    sameOrigin(req);
    const p = qr.get(m[1]);
    if (!p || p.expires < now() || !sameHash(hashOf(body.poll ?? ''), p.poll)) throw new HttpError(404, 'qr', 'That sign-in code has run out. Show a new one.');
    if (!p.person) return { waiting: true, expires: p.expires };
    qr.delete(m[1]);
    const who = S.person(p.person);
    if (!who?.admin) throw new HttpError(403, 'admin', 'Only admins can sign in to the web page.');
    learnAddress(req);
    newSession(res, req, who.id);
    S.note('signed-in', { person: who.id, by: 'phone' });
    return { ok: true, person: personOut(who) };
  });
  /** What's asking to sign in, for the phone to show before it says yes (and nothing is used up). */
  on('POST', '/api/v1/qr/peek', 'phone', ({ dev, body, ip }) => {
    const who = S.person(dev.person);
    if (!who?.admin) throw new HttpError(403, 'admin', 'Only admins can sign in to the web page. An admin can make you one.');
    slowDown(ip);
    const [id, code] = String(body.code ?? '').split('.');
    const p = id ? qr.get(id) : null;
    if (!p || p.expires < now() || !sameHash(hashOf(code ?? ''), p.code) || p.person) {
      failed(ip);
      throw new HttpError(404, 'qr', 'That sign-in code has run out. Show a new one on the web page.');
    }
    return { browser: p.browser, home: p.home, address: p.ip, expires: p.expires };
  });
  /** An admin's phone says yes to a sign-in QR code it scanned. */
  on('POST', '/api/v1/qr/approve', 'phone', ({ dev, body, ip }) => {
    const who = S.person(dev.person);
    if (!who?.admin) throw new HttpError(403, 'admin', 'Only admins can sign in to the web page. An admin can make you one.');
    slowDown(ip);
    const [id, code] = String(body.code ?? '').split('.');
    const p = id ? qr.get(id) : null;
    if (!p || p.expires < now() || !sameHash(hashOf(code ?? ''), p.code) || p.person) {
      failed(ip);
      throw new HttpError(404, 'qr', 'That sign-in code has run out. Show a new one on the web page.');
    }
    p.person = who.id;
    S.note('qr-approved', { device: dev.id, person: who.id });
    return { ok: true, person: personOut(who) };
  });

  on('POST', '/api/v1/join', 'open', async ({ body, ip, boxed, requireBox }) => {
    const h = S.house();
    if (!h) throw new HttpError(409, 'not-set-up', 'This server isn\'t set up yet.');
    // the join code and the phone's key travel encrypted too (every app since 0.2.0 does)
    if (requireBox && !boxed) throw new HttpError(400, 'box', NEED_BOX);
    slowDown(ip);
    const inv = S.peekInvite(body.code);
    if (!inv) {
      failed(ip);
      throw new HttpError(403, 'code', 'That code has run out or was already used. Show a new QR code on the server\'s web page.');
    }
    const dev = body.device ?? {};
    checkPublicKey(dev.pub);
    const devName = cleanName(dev.name, 'phone name');
    // 0.22.0: Restock joins like every Plenty app, then joins the Restock inside with a code made here. It's checked
    // first, so a Restock that can't join leaves nothing half-joined (the code isn't used up).
    const forRestock = entryFor(dev.app)?.key === 'restock';
    if (forRestock) {
      // 0.30.0: Restock follows the same rule as every app: off stays off; undecided is switched on by joining
      if (apps && apps.state('restock') === false) throw new HttpError(403, 'app-off', offWords('Restock'));
      if (apps && apps.state('restock') !== true) {
        apps.set('restock', true);
        S.note('app-on', { app: 'restock', device: null, first: true });
        await restock?.apply();
      }
      if (!restock?.running()) throw new HttpError(409, 'no-restock', "Restock isn't running on your Plenty Connect server. An admin can check its page.");
    }
    // All or nothing: a code someone else used a moment ago leaves no half-made person or phone behind.
    const { person, d, back, isNew, replaced } = S.tx(() => {
      // A code made for someone joins as them; any other code always makes a new person. (A phone can't pick
      // an existing person itself, or anyone with a code could join as someone else and see their things.)
      let person = inv.person ? S.person(inv.person) : null;
      if (inv.person && !person) throw new HttpError(403, 'code', "The person that code was made for isn't on this server any more.");
      // someone in the recycle bin, given a QR code again: back on the server, their data kept
      if (person?.gone) {
        S.bringBack(person.id);
        S.note('person-back', { person: person.id, by: 'joined again' });
      }
      const isNew = !person;
      if (!person) person = S.addPerson(uniqueName(cleanName(body.name, 'name')));
      const app = String(dev.app ?? '').slice(0, 40) || null;
      const version = String(dev.version ?? '').slice(0, 20) || null;
      const install = installOf(dev.install);
      // the same install of the app on the same phone, back again (it left, or was removed): its old record (and
      // everything it put on the server) is its own again
      const back = S.reviveDevice({ person: person.id, app, grp: groupOf(dev.group), pub: dev.pub, install });
      const d = back ?? S.addDevice({ person: person.id, name: devName, pub: dev.pub, app, version, grp: groupOf(dev.group), install });
      if (back) S.touchDevice(d.id, { app, version });
      if (!S.useInvite(body.code, d.id)) throw new HttpError(403, 'code', 'That code was just used by another phone. Show a new QR code.');
      // 0.11: a new install (reinstalled, or the new app ID) takes over from the old one on this phone
      const replaced = !back && install ? S.replaceDevices(d.id) : [];
      return { person, d, back, isNew, replaced };
    });
    if (isNew) ha?.personAdded?.(person.id);
    S.note(back ? 'phone-rejoined' : 'phone-joined', { device: d.id, person: person.id, ip, ...(replaced.length ? { replaced } : {}) });
    let restockOut;
    if (forRestock) {
      try {
        // a phone back again (reinstalled) gets a fresh Restock phone: the old one went with the old install
        if (back) await restock.dropPhonesOf(d.id).catch(() => 0);
        restockOut = { code: await restock.phoneCode(d.name, d.id) };
      } catch (e) {
        // nothing half-joined: this phone comes off again, and Restock says what went wrong
        S.removeDevice(d.id);
        throw e instanceof HttpError ? e : new HttpError(503, 'restock', "Restock couldn't join just now. Try again in a moment.");
      }
    }
    return { ok: true, serverId: S.serverId, deviceId: d.id, deviceName: d.name, person: personOut(S.person(person.id)), house: h.name, addresses: addresses(), box: S.boxKey.pub, restore: restoreOut(d.id), ...(restockOut ? { restock: restockOut } : {}) };
  });
  /**
   * Before joining: what the code is for, so the join screen can say "Joining Home as Declan" with the name filled
   * in and locked (a code made for someone), or ask for a name (a code for someone new). Doesn't use the code up.
   */
  on('POST', '/api/v1/join/preview', 'open', ({ body, ip, boxed, requireBox }) => {
    const h = S.house();
    if (!h) throw new HttpError(409, 'not-set-up', 'This server isn\'t set up yet.');
    if (requireBox && !boxed) throw new HttpError(400, 'box', NEED_BOX);
    slowDown(ip);
    const inv = S.peekInvite(body.code);
    if (!inv) {
      failed(ip);
      throw new HttpError(403, 'code', 'That code has run out or was already used. Show a new QR code on the server\'s web page.');
    }
    const p = inv.person ? S.person(inv.person) : null;
    return { house: h.name, person: p ? { name: p.name } : null, addresses: addresses(), expires: inv.expires };
  });

  // ---- phones ----
  on('GET', '/api/v1/hello', 'phone', ({ dev, query }) => {
    const h = S.house();
    S.touchDevice(dev.id, { app: query.get('app') || undefined, version: query.get('version') || undefined, grp: groupOf(query.get('group')) ?? undefined });
    // 0.11 apps say which install they are. One that joined before it said (a reinstall that joined on 0.10 as a
    // second device beside the old install) takes over from the old installs of the same app on this phone now.
    const install = installOf(query.get('install'));
    if (install && !dev.install) {
      S.setInstall(dev.id, install);
      const replaced = S.replaceDevices(dev.id);
      if (replaced.length) S.note('phone-replaced', { device: dev.id, replaced });
    }
    const me = S.device(dev.id);
    return {
      serverId: S.serverId,
      version: VERSION,
      box: S.boxKey.pub,
      house: h.name,
      you: { device: dev.id, prefix: prefixOf(dev.id), deviceName: me?.name ?? null, person: personOut(S.person(dev.person)), apps: S.sameDevice(dev.id).map((d) => ({ app: d.app, version: d.version, synced: d.synced })) },
      // 0.11: what this app can take over from its old installs and phones (ConnectRestore)
      restore: restoreOut(dev.id),
      people: active().map(personOut),
      addresses: addresses(),
      rev: S.rev(),
      collections: Object.keys(COLLECTIONS),
      backups: h.backups,
      homeAssistant: (() => {
        const st = ha?.status();
        return st?.connected && ha.canUse(dev.person) ? { connected: true, lists: st.lists.filter((l) => l.on).map((l) => ({ entity: l.entity, name: l.name })) } : { connected: false };
      })(),
      maps: { preferServer: maps?.info().preferServer ?? false },
      // 0.20.0: the signatures this server takes, and the one this phone has used (2 once it signs the box's key)
      signing: { versions: allowV1 ? [1, 2] : [2], yours: dev.sig >= 2 ? 2 : 1 },
      // 0.20.0: what this server can do, so apps check for a feature instead of a version number
      features: FEATURES,
      // 0.21.0: which apps an admin has turned on (Plenty Connect itself always is)
      apps: apps ? Object.fromEntries(APPS.map((a) => [a.key, apps.isOn(a.key)])) : undefined,
      // 0.20.3: what an app may send, so it can say no before it seals a big send (older apps ignore it)
      limits: { parcels: parcels?.limits?.() ?? null },
    };
  });

  /**
   * A record's data as this person may have it, wherever record data goes to a phone (sync, a conflict's current copy,
   * history): a calendar link's address can carry a private token, so only admins (who add and change them) and
   * whoever owns the calendar get it (0.20.0: the conflict answer and history gave it away).
   */
  const dataFor = (person, coll, owner, data, admin = S.isAdmin(person)) => {
    if (!data || typeof data !== 'object') return data;
    if (coll === 'calendars' && data.kind === 'link' && 'url' in data && !admin && owner !== person) {
      const { url, ...rest } = data;
      return rest;
    }
    // where a recording was made is its owner's alone (0.20.0), even for admins and people it's shared with
    if (coll === 'recordings' && 'place' in data && owner !== person) {
      const { place, ...rest } = data;
      return rest;
    }
    return data;
  };
  on('GET', '/api/v1/sync', 'phone', ({ dev, query }) => {
    const colls = String(query.get('c') ?? '').split(',').filter(Boolean);
    if (!colls.length) throw new HttpError(400, 'collections', 'Ask for at least one known collection.');
    // 0.20.3: a collection this server doesn't have (an app newer than the server) is said so, so the app can wait quietly
    if (!colls.every(isCollection)) throw new HttpError(400, 'unknown-collection', "This server doesn't have one of those collections. Update it, and the app tries again later.");
    const since = Number(query.get('since') ?? 0);
    if (!Number.isInteger(since) || since < 0) throw new HttpError(400, 'since', 'since must be a whole number.');
    const limit = Math.min(Math.max(Number(query.get('limit') ?? 500) || 500, 1), 2000);
    const out = S.changes(dev.person, colls, since, limit);
    const admin = S.isAdmin(dev.person);
    for (const ch of out.changes) if (ch.data) ch.data = dataFor(dev.person, ch.c, ch.owner, ch.data, admin);
    // 0.20.3: Budget's ids are kept with the person's id in front (so two people's starter accounts don't clash)
    for (const ch of out.changes) if (ch.c === 'budget') ch.id = budgetAppId(ch.id);
    S.touchDevice(dev.id, { synced: now() });
    // which collections this device syncs (the web page's "Devices using this")
    S.noteColls(dev.id, colls);
    return out;
  });

  /**
   * The family live channel (0.32.0, `live` in hello.features; Little Joey, Plenty Find later): a long poll through the
   * same signed, sealed request as every call. It answers as soon as something this person can see changes in the
   * collections asked for (or after about 25 seconds with nothing), with which collections changed, any Need a hand?
   * calls for them (Little Joey's `nudge` records to or from them) and where to carry on from. One waiting poll per
   * device: a new one answers the old one at once.
   */
  const LIVE_HOLD_MS = Math.max(50, Number(liveHoldMs) || 25000);
  const liveWaiting = new Map();
  const liveNews = (person, colls, since) => {
    const out = S.changes(person, colls, since, 200);
    const changed = [...new Set(out.changes.map((ch) => ch.c))];
    const nudges = out.changes
      .filter((ch) => ch.c === 'littlejoey' && ch.data?.kind === 'nudge' && (ch.data.from === person || (Array.isArray(ch.data.to) && ch.data.to.includes(person))))
      .map((ch) => ({ id: ch.id, data: ch.data }));
    return { changed, nudges, cursor: out.more ? out.until : Math.max(out.until, S.rev()) };
  };
  on('POST', '/api/v1/live', 'phone', ({ dev, body }) => {
    const colls = Array.isArray(body?.c) ? [...new Set(body.c.filter((c) => typeof c === 'string' && isCollection(c)))].slice(0, 20) : [];
    if (!colls.length) throw new HttpError(400, 'collections', 'Ask for at least one known collection.');
    const since = Number(body.since ?? 0);
    if (!Number.isInteger(since) || since < 0) throw new HttpError(400, 'since', 'since must be a whole number.');
    S.touchDevice(dev.id, { synced: now() });
    const first = liveNews(dev.person, colls, since);
    if (first.changed.length) return first;
    liveWaiting.get(dev.id)?.();
    return new Promise((resolve) => {
      let done = false;
      let stop = () => {};
      const finish = () => {
        if (done) return;
        done = true;
        clearTimeout(timer);
        stop();
        if (liveWaiting.get(dev.id) === finish) liveWaiting.delete(dev.id);
        resolve(liveNews(dev.person, colls, since));
      };
      const timer = setTimeout(finish, LIVE_HOLD_MS);
      stop = S.watch((coll) => {
        if (colls.includes(coll) && liveNews(dev.person, colls, since).changed.length) finish();
      });
      liveWaiting.set(dev.id, finish);
    });
  });

  /**
   * Who may make a record with this id (0.20.0). Ids that say whose they are can't be taken first by someone else:
   *   "<device prefix>.<n>" (what every app names its own records): only that phone's person;
   *   "<person id>.<anything>" and "<app>-<person id>" (Weather's places, Files' and Gallery's settings): only that person;
   *   "household.<anything>": only admins; "ha.", "ha_" and "link_" (Home Assistant's and calendar links'): only the server.
   * Any other id is as before (they aren't predictable: apps make them random).
   */
  const DEVICE_ID = /^(dev_[A-Za-z0-9_-]{8})\./;
  const PERSON_FIRST = /^(per_[A-Za-z0-9_-]{8})\./;
  const PERSON_LAST = /^[a-z][a-z0-9]{0,30}-(per_[A-Za-z0-9_-]{8})$/;
  const WEATHER_ID = /^(per_[A-Za-z0-9_-]{8})\.(places|settings)$/;
  const mayMakeId = (id, dev, admin, coll = null) => {
    if (RESERVED_IDS.has(id)) return false;
    // 0.20.0: Weather's two records are "<your person id>.places" and ".settings"; a Mail backup is named by its phone
    if (coll === 'weather') return WEATHER_ID.exec(id)?.[1] === dev.person;
    if (coll === 'mailsettings' && !DEVICE_ID.test(id)) return false;
    if (/^(ha[._]|link_)/.test(id)) return false;
    if (id.startsWith('household.')) return admin;
    const d = DEVICE_ID.exec(id);
    if (d) return `${d[1]}.` === prefixOf(dev.id) || S.devicePrefixesOf(dev.person).has(`${d[1]}.`);
    const p = PERSON_FIRST.exec(id) ?? PERSON_LAST.exec(id);
    if (p) return p[1] === dev.person;
    return true;
  };
  /** A calendar link someone who isn't an admin adds on a phone: a web address, and not one on this network by name. */
  const linkProblem = (data) => {
    let u;
    try {
      u = new URL(String(data.url ?? '').trim().replace(/^webcals?:\/\//i, 'https://'));
    } catch {
      return 'link-url';
    }
    if (u.protocol !== 'https:' && u.protocol !== 'http:') return 'link-url';
    if (u.username || u.password) return 'link-url';
    const host = u.hostname.replace(/^\[|\]$/g, '').toLowerCase();
    // a plain address must be a public one; a name is checked (with every address it has) each time it's fetched
    if (isIP(host) ? !fetchableAddress(host) : (!host.includes('.') || /\.(local|localhost|internal|lan|home|arpa)$/.test(host))) return 'link-address';
    return null;
  };

  /** Plain words for the refusals that had none (0.20.3), so an app can show why with no change of its own. */
  const REFUSED_WORDS = {
    bad: "The server couldn't take that one: its name or kind isn't one it knows.",
    taken: "That belongs to someone else on this server, so it can't be used.",
    'view-only': "That's only shared with you to look at, so it can't be changed.",
    'not-owner': 'Only whoever made that can change who it is shared with or delete it.',
    'no-data': 'That arrived with nothing in it.',
  };
  const withWords = (r) => (r && r.error && !r.message && REFUSED_WORDS[r.error] ? { ...r, message: REFUSED_WORDS[r.error] } : r);
  on('POST', '/api/v1/sync', 'phone', ({ dev, body }) => {
    const list = Array.isArray(body.changes) ? body.changes : null;
    if (!list) throw new HttpError(400, 'changes', 'Send { changes: [...] }.');
    if (list.length > 1000) throw new HttpError(413, 'too-many', 'Send at most 1000 changes at a time.');
    // 0.6 apps: the last change wins; what it replaced is kept in the record's versions on the server
    const lastWins = body.lastWins === true;
    const admin = S.isAdmin(dev.person);
    // nothing new while the disk is nearly full (deleting still works)
    if (list.some((x) => !x?.deleted)) diskRoom();
    // room in the person's space (records count too since 0.20.0): worked out once, then added to as it goes
    let room = storageLimit ? storageLimit - usedNow(dev.person) : Infinity;
    const results = S.tx(() => list.map((change) => {
      let ch = change;
      const c = String(ch.c ?? '');
      // 0.20.3: Budget's records are kept under "<person id>.<id>" (ids are unique per person), and answered with the id sent
      const appId = String(ch.id ?? '');
      if (c === 'budget' && (!BUDGET_ID.test(appId) || RESERVED_IDS.has(appId))) return { c, id: appId, error: 'bad' };
      const id = c === 'budget' ? budgetKey(dev.person, appId) : appId;
      if (!isCollection(c) && /^[a-z][a-z0-9]{0,30}$/.test(c)) return { c, id: appId, error: 'unknown-collection', message: "This server doesn't have that collection yet. Update it, and the app tries again later." };
      if (!isCollection(c) || !/^[A-Za-z0-9_.:-]{1,128}$/.test(id) || RESERVED_IDS.has(id)) return { c, id, error: 'bad' };
      // a Mail settings backup never goes to anyone else, even by mistake (0.20.0): asking to share it is refused
      if (c === 'mailsettings' && !ch.deleted && ch.share != null && ch.share !== 'private') return { c, id, error: 'private-only', message: 'Mail settings backups are only ever yours: they can\'t be shared.' };
      if (c === 'budget' && !ch.deleted && ch.share != null && ch.share !== 'private') return { c, id, error: 'private-only', message: 'Budget is only ever yours: it can\'t be shared.' };
      const cur = S.getRecord(c, id);
      // deleting something that's already deleted (a calendar's events went with it): nothing to do (0.20.0)
      if (ch.deleted && cur?.deleted) {
        if (S.canSee(dev.person, cur.owner, cur.share) || cur.owner === dev.person) return { c, id, ok: true, rev: cur.rev, owner: cur.owner, share: cur.share };
      }
      const base = ch.base == null ? 0 : Number(ch.base);
      // a deleted record can be made again by anyone (it isn't anyone's any more)
      const live = cur && !cur.deleted ? cur : null;
      let won = false;
      if (cur && cur.rev !== base) {
        if (live && !S.canSee(dev.person, cur.owner, cur.share)) return { c, id, error: 'taken' };
        if (!lastWins || (live && !S.canEdit(dev.person, cur.owner, cur.share))) {
          return { c, id, conflict: true, current: { rev: cur.rev, deleted: !!cur.deleted, share: cur.share, owner: cur.owner, data: dataFor(dev.person, c, cur.owner, S.readData(cur), admin) } };
        }
        won = !!live;
      }
      if (!cur && base !== 0 && !lastWins) return { c, id, conflict: true, current: null };
      // 0.32.0: a log-only person changes only what they logged themselves, and keeps it theirs
      const mine = ownLog(dev.person, c, live);
      if (mine && !ch.deleted && ch.data?.by !== dev.person) return { c, id, error: 'view-only' };
      if (live && !S.canEdit(dev.person, live.owner, live.share) && !mine) return { c, id, error: 'view-only' };
      // making something new (or again, after it was deleted): only under an id that may be this person's
      if (!live && !ch.deleted && !mayMakeId(id, dev, admin, c)) return { c, id, error: 'taken' };
      // new: theirs, or the household's (an admin making a household calendar, list or contact on a phone)
      let owner = live ? live.owner : (cur && cur.owner === HOUSEHOLD) || ch.owner === HOUSEHOLD ? HOUSEHOLD : dev.person;
      if (!live && owner === HOUSEHOLD && !admin && !inHouseholdParent(dev.person, c, ch.data)) owner = dev.person;
      const manage = !live || mayManage(dev.person, live);
      let share = live ? live.share : cur && owner === HOUSEHOLD ? cur.share : 'private';
      // something inside something else (an event in a calendar, a to-do on a list): shared the way its parent is,
      // and when it's added to someone else's calendar or list by a person who can edit it, it's that owner's
      const pr = !ch.deleted ? parentRef(c, ch.data) : null;
      const parent = pr ? S.getRecord(pr[0], pr[1]) : null;
      if (parent && !parent.deleted && !(pr[0] === c && pr[1] === id)) {
        if (!S.owns(dev.person, parent.owner)) {
          // 0.32.0: log only adds under the child (as themselves), or changes what they logged
          const logs = c === 'littlejoey' && rightOf(parent.share, dev.person) === 'log' && ch.data?.by === dev.person && (!live || mine);
          if (!S.canEdit(dev.person, parent.owner, parent.share) && !logs) return { c, id, error: 'view-only' };
          if (!live) owner = parent.owner;
        }
        if (live ? live.owner === parent.owner : true) {
          share = parent.share;
          ch = { ...ch, share: null };
        }
      }
      if (ch.share != null && ch.share !== share) {
        if (!manage) return { c, id, error: 'not-owner' };
        try {
          share = checkShare(ch.share);
        } catch (e) {
          return { c, id, error: e.code };
        }
      }
      // deleting: the owner, or anyone who can edit what it's in (an event in a calendar, a note in a folder);
      // the calendar, list or folder itself, or a note shared on its own, only its owner
      if (ch.deleted && live && !manage) {
        const lp = parentRef(c, S.readData(live));
        const holder = lp && !(lp[0] === c && lp[1] === id) ? S.getRecord(lp[0], lp[1]) : null;
        if (!holder || holder.deleted || (!S.canEdit(dev.person, holder.owner, holder.share) && !mine)) return { c, id, error: 'not-owner' };
      }
      if (!ch.deleted && (ch.data == null || typeof ch.data !== 'object')) return { c, id, error: 'no-data' };
      // Budget (0.20.3): what it is, money as whole cents, receipt photos only in `files`, nothing over its sizes
      if (c === 'budget' && !ch.deleted) {
        const problem = budgetProblem(appId, ch.data);
        if (problem) return { c, id, ...problem };
      }
      // ID cards (a licence, a Medicare card) are only ever their owner's, whatever the phone asks for; so are (0.20.0)
      // Weather's places and settings, Mail's settings backups, and Notes' templates
      if ((c === 'wallet' && ch.data?.kind === 'id') || PRIVATE_ONLY.has(c) || (c === 'notes' && ch.data?.kind === 'template')) share = 'private';
      // a call's note (Plenty Talk 0.9): words, up to 1000 characters (refused, not cut, so phone and server agree)
      if (!ch.deleted && c === 'calls' && ch.data.note != null && (typeof ch.data.note !== 'string' || ch.data.note.length > 1000)) return { c, id, error: 'note-too-long', message: 'A call\'s note can be up to 1000 characters.' };
      // a calendar link that isn't an admin's: only addresses on the internet (checked again whenever it's fetched)
      if (!ch.deleted && c === 'calendars' && ch.data.kind === 'link' && ch.data.url != null && !admin) {
        const keepsUrl = live && S.readData(live)?.url === ch.data.url;
        const problem = keepsUrl ? null : linkProblem(ch.data);
        if (problem) return { c, id, error: problem };
      }
      // someone without the address (it's left out for them) keeps the one it has
      let data = ch.deleted ? null : ch.data;
      if (data && c === 'calendars' && live && data.kind === 'link' && !('url' in data)) {
        const old = S.readData(live);
        if (old?.kind === 'link' && old.url && dataFor(dev.person, c, live.owner, old, admin) !== old) data = { ...data, url: old.url };
      }
      // keys a newer app added that this change leaves out altogether (an older app, or someone the key isn't sent to):
      // the server keeps the ones it has, so they aren't wiped (0.20.0). Sending null still clears one.
      if (data && live && KEEP_IF_LEFT_OUT[c]) {
        const old = S.readData(live);
        const keep = old ? KEEP_IF_LEFT_OUT[c].filter((k) => !Object.hasOwn(data, k) && Object.hasOwn(old, k)) : [];
        if (keep.length) data = { ...data, ...Object.fromEntries(keep.map((k) => [k, old[k]])) };
      }
      if (data) {
        const size = Buffer.byteLength(JSON.stringify(data));
        if (size > (BIG_RECORDS.has(c) ? NOTE_MAX : RECORD_MAX)) return { c, id, error: 'too-big', message: `That's too big to keep on the server (the most is ${BIG_RECORDS.has(c) ? 6 : 2} MB for one).` };
        // what it adds to the owner's space (only someone's own: the household's and shared parents' owners aren't charged)
        if (owner === dev.person && room !== Infinity) {
          const grows = size - (live?.data?.length ?? 0);
          if (grows > 0 && grows > room) return { c, id, error: 'full', message: FULL_WORDS(usedNow(dev.person)) };
          room -= grows;
        }
      }
      // a calendar, to-do list, note folder or list of places that's deleted takes what's still in it to Recently deleted
      const wasKind = ch.deleted && live && Object.hasOwn(CASCADE, c) ? (S.readData(live)?.kind ?? null) : undefined;
      const rev = S.putRecord({ coll: c, id, owner, share, deleted: !!ch.deleted, data, by: dev.id, keep: won, writer: dev.person });
      if (wasKind !== undefined && (CASCADE[c] == null || wasKind === CASCADE[c])) S.deleteContents(c, id, dev.id);
      return { c, id, ok: true, rev, owner, share, ...(won ? { replaced: true } : {}) };
    }));
    S.touchDevice(dev.id, { synced: now() });
    S.noteColls(dev.id, [...new Set(list.map((x) => String(x?.c ?? '')))]);
    // Budget's answers carry the id it sent, not the one it's kept under
    return { results: results.map((r, i) => withWords(r?.c === 'budget' ? { ...r, id: String(list[i]?.id ?? '') } : r)), rev: S.rev() };
  });

  /** Each person's room on the server (PLENTY_STORAGE_PER_PERSON_GB, 0 for no limit), so one phone can't fill the disk. */
  /** What a person has put on the server: files, phone backups, records (S.usedBy) and map regions they added. */
  const usedNow = (person) => S.usedBy(person) + (maps?.bytesBy?.(person) ?? 0);
  /** What a phone shows when someone's space is full: how much they have, and what to do (0.20.0: one wording everywhere). */
  const FULL_WORDS = (used) => {
    const gb = (n) => `${Math.round((n / 1024 ** 3) * 10) / 10} GB`;
    return `Your space on the server is full (${gb(used)} of ${gb(storageLimit)}). Delete some recordings, pictures or files waiting to be picked up, or ask whoever runs the server to give everyone more room.`;
  };
  const roomFor = (person, more) => {
    if (!storageLimit) return;
    const used = usedNow(person);
    if (used + more > storageLimit) throw new HttpError(507, 'full', FULL_WORDS(used), { used, limit: storageLimit });
  };
  /**
   * Room for a phone's new backup. The oldest one it pushes out (10 are kept for each app) doesn't count, and if the
   * person's space is still short, this app's older backups on this phone make way, oldest first (the newest is always
   * kept), so a full space never stops the next backup.
   */
  const KEEP_BACKUPS = 10;
  const roomForBackup = (dev, app, size) => {
    if (!storageLimit) return;
    const mine = S.phoneBackups(dev.id).filter((b) => b.app === app);
    const pushedOut = mine.slice(KEEP_BACKUPS - 1).reduce((n, b) => n + b.size, 0);
    let short = usedNow(dev.person) - pushedOut + size - storageLimit;
    if (short <= 0) return;
    const older = mine.slice(1, KEEP_BACKUPS - 1).reverse();
    // not enough even with them gone: say the space is full, and delete nothing
    if (older.reduce((n, b) => n + b.size, 0) < short) return roomFor(dev.person, size - pushedOut);
    for (const b of older) {
      if (short <= 0) break;
      S.deletePhoneBackup(b.id);
      short -= b.size;
    }
  };
  on('PUT', '/api/v1/files', 'phone-raw', ({ dev, raw, req }) => {
    if (!raw.length) throw new HttpError(400, 'empty', 'That file is empty.');
    diskRoom(raw.length);
    roomFor(dev.person, raw.length);
    const hash = S.putFile(raw, { type: String(req.headers['x-plenty-type'] ?? req.headers['content-type'] ?? 'application/octet-stream').slice(0, 100), owner: dev.person });
    return { hash, size: raw.length };
  });
  on('GET', '/api/v1/files/([A-Za-z0-9_-]{43})', 'phone', ({ m, dev, query }) => {
    // only whoever sent it, or someone who can see something that uses it (the same answer either way: no hint it exists)
    const info = S.canReadFile(dev.person, m[1]) ? S.fileInfo(m[1]) : null;
    if (!info) throw new HttpError(404, 'not-found', "That file isn't on the server.");
    // 0.12: part of it (?offset=&length=, up to 8 MiB): how big files come down, a piece at a time
    if (query.has('offset') || query.has('length')) {
      const offset = Math.max(0, Number(query.get('offset')) || 0);
      const length = Math.min(BIG_PIECE_MAX, Math.max(0, Number(query.get('length')) || PIECE));
      return { $file: S.readFilePart(m[1], offset, length), type: 'application/octet-stream' };
    }
    if (info.size > WHOLE_MAX) throw new HttpError(413, 'too-big', 'That file is big: ask for it in parts (offset and length), or update the app.');
    return { $file: S.getFile(m[1]).bytes, type: info.type || 'application/octet-stream' };
  });
  /** 0.12: a file's size and type, before getting it in parts. */
  on('GET', '/api/v1/files/([A-Za-z0-9_-]{43})/info', 'phone', ({ m, dev }) => {
    const info = S.canReadFile(dev.person, m[1]) ? S.fileInfo(m[1]) : null;
    if (!info) throw new HttpError(404, 'not-found', "That file isn't on the server.");
    return { hash: info.hash, size: info.size, type: info.type || 'application/octet-stream', piece: PIECE };
  });

  /**
   * 0.12, big files (a long recording): sent in pieces of 4 MiB, each a request of its own, so a dropped connection
   * loses at most one piece and the phone carries on from where it stopped. Start (or find where it got to) with
   * POST /api/v1/uploads { size, sha, type } -> { id, offset, piece } (or { done, hash } if the server has it already);
   * send each piece with PUT /api/v1/uploads/<id>?offset=<where it starts>; ask how far it got with GET.
   */
  on('POST', '/api/v1/uploads', 'phone', ({ dev, body }) => {
    const size = Number(body.size);
    const sha = String(body.sha ?? '');
    if (!Number.isSafeInteger(size) || size < 1 || size > UPLOAD_MAX) throw new HttpError(400, 'size', 'Say how big the file is (up to 4 GB).');
    if (!/^[A-Za-z0-9_-]{43}$/.test(sha)) throw new HttpError(400, 'sha', 'Say the file\'s SHA-256 (base64url).');
    const type = String(body.type ?? 'application/octet-stream').slice(0, 100);
    const u = S.startUpload({ device: dev.id, person: dev.person, sha, size, type });
    if (u.done) return { done: true, hash: sha, size };
    if (u.received === 0) {
      diskRoom(size);
      // room for it (and the person's other unfinished uploads) in their space on the server
      try {
        roomFor(dev.person, S.uploadingBy(dev.person));
      } catch (e) {
        S.dropUpload(u.id);
        throw e;
      }
    }
    return { id: u.id, offset: u.received, size: u.size, piece: PIECE };
  });
  const myUpload = (id, dev) => {
    const u = S.upload(id);
    if (!u || u.device !== dev.id) throw new HttpError(404, 'not-found', 'That upload isn\'t on the server any more. Start again.');
    return u;
  };
  on('GET', '/api/v1/uploads/(up_[A-Za-z0-9_-]{16})', 'phone', ({ m, dev }) => {
    const u = myUpload(m[1], dev);
    return { id: u.id, offset: u.received, size: u.size, piece: PIECE };
  });
  on('PUT', '/api/v1/uploads/(up_[A-Za-z0-9_-]{16})', 'phone-raw', ({ m, dev, raw, query }) => {
    myUpload(m[1], dev);
    const offset = Number(query.get('offset'));
    if (!Number.isSafeInteger(offset)) throw new HttpError(400, 'offset', 'Say where this piece starts (?offset=).');
    const r = S.uploadPiece(m[1], offset, raw);
    if (r.wrongOffset) throw new HttpError(409, 'offset', `The server has ${r.offset} bytes of this file: carry on from there.`, { offset: r.offset });
    if (r.wrongSize != null) throw new HttpError(400, 'piece', `Send pieces of ${r.wrongSize} bytes here.`, { offset: r.offset });
    if (r.damaged) throw new HttpError(400, 'checksum', 'The file arrived damaged (its SHA-256 doesn\'t match). Start again.');
    return r.done ? { offset: r.offset, done: true, hash: r.hash } : { offset: r.offset, done: false };
  });

  /**
   * 0.11, taking things over (ConnectRestore): a new install of an app moves what its old install (or an old phone of
   * the same person) sent onto its own name, once it has made each thing again on the phone. Only things the person
   * owns, only from their devices that are off the server (replaced, left or removed) or from this device itself, and
   * only to an id of this device's own. { moves: [{ c, from, to }] } -> { results: [{ ok, rev, merged } | { error }] }
   */
  on('POST', '/api/v1/move', 'phone', ({ dev, body }) => {
    const list = Array.isArray(body.moves) ? body.moves : null;
    if (!list) throw new HttpError(400, 'moves', 'Send { moves: [...] }.');
    if (list.length > 1000) throw new HttpError(413, 'too-many', 'Send at most 1000 moves at a time.');
    const own = prefixOf(dev.id);
    const mine = new Set(S.restoreSources(dev.id).map((x) => x.prefix));
    const ID = /^[A-Za-z0-9_.:-]{1,128}$/;
    const results = S.tx(() => list.map((mv) => {
      const c = String(mv?.c ?? '');
      const from = String(mv?.from ?? '');
      const to = String(mv?.to ?? '');
      if (!isCollection(c) || !ID.test(from) || !ID.test(to) || !to.startsWith(own)) return { c, from, to, error: 'bad' };
      if (!(from.startsWith(own) || (from[12] === '.' && mine.has(prefixOf(from))))) return { c, from, to, error: 'not-yours' };
      const r = S.getRecord(c, from);
      if (!r || r.deleted) return { c, from, to, error: 'gone' };
      if (r.owner !== dev.person) return { c, from, to, error: 'not-yours' };
      if (from === to) return { c, from, to, ok: true, rev: r.rev, merged: false };
      const t = S.getRecord(c, to);
      if (t && !t.deleted && t.owner !== dev.person) return { c, from, to, error: 'taken' };
      const out = S.moveRecord(c, from, to, dev.id);
      return { c, from, to, ok: true, rev: out.rev, merged: out.merged };
    }));
    const moved = results.filter((x) => x.ok && x.from !== x.to).length;
    if (moved) S.note('records-moved', { device: dev.id, moved });
    S.touchDevice(dev.id, { synced: now() });
    return { results, rev: S.rev() };
  });

  /**
   * Join once: the Plenty Connect app asks for a code for each other Plenty app on the phone. Each app joins with
   * its own key, as the same person. Codes last 5 minutes and only make phones for this person.
   */
  on('POST', '/api/v1/join-codes', 'phone', ({ dev, body }) => {
    const apps = Array.isArray(body.apps) ? body.apps.map((a) => String(a)).filter((a) => /^[a-z][a-z0-9.]{2,80}$/.test(a)).slice(0, 40) : [];
    if (!apps.length) throw new HttpError(400, 'apps', 'Say which apps to make codes for.');
    const codes = {};
    for (const a of apps) {
      const code = b64u(randomBytes(18));
      S.addInvite(code, { person: dev.person, ttlMs: 5 * 60_000 });
      codes[a] = joinLink(code);
    }
    S.note('join-codes', { device: dev.id, apps: apps.length });
    return { codes };
  });

  /** Leave: this app, or (all: true) every Plenty app on this phone. */
  /**
   * Leaving. Just this app; every app on this phone (all); or the server altogether (everywhere: every phone of
   * yours, and you're off the server). Leaving altogether keeps your data on the server (an admin can bring you
   * back), or asks for it to go (deleteData): it's deleted in 30 days, or sooner by an admin, who can download it first.
   */
  on('POST', '/api/v1/leave', 'phone', ({ dev, body }) => {
    if (body.everywhere === true) {
      const person = S.person(dev.person);
      if (person?.admin && S.admins().length <= 1) {
        throw new HttpError(409, 'last-admin', "You're the only admin. Make someone else an admin first, so someone can still look after the server.");
      }
      const deleteAt = body.deleteData === true ? now() + LEAVE_DAYS * 86_400_000 : null;
      S.setGone(dev.person, deleteAt);
      ha?.personRemoved?.(dev.person);
      S.note('person-left', { person: dev.person, device: dev.id, deleteAt });
      return { ok: true, deleteAt };
    }
    const which = body.all === true ? S.sameDevice(dev.id) : [S.device(dev.id)];
    for (const d of which) S.removeDevice(d.id);
    S.note('phone-left', { device: dev.id, apps: which.length });
    return { ok: true, left: which.map((d) => d.app) };
  });

  // ---- the web page ----
  on('POST', '/api/v1/web/logout', 'web', ({ token, res }) => {
    if (token) S.dropSession(token);
    res.setHeader('Set-Cookie', `${COOKIE}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0`);
    return { ok: true };
  });

  on('GET', '/api/v1/web/overview', 'web', ({ me, dev }) => {
    const h = S.house();
    const devices = S.devices();
    const lastSync = devices.reduce((m, d) => Math.max(m, d.synced ?? 0), 0) || null;
    const counts = {};
    for (const r of S.counts()) counts[r.coll] = (counts[r.coll] ?? 0) + r.n;
    return {
      house: h.name,
      me: personOut(me),
      version: VERSION,
      addresses: addresses(),
      phones: devices.map(deviceOut),
      people: active().map(personOut),
      users: active().map((p) => ({ ...personOut(p), devices: devicesOf(p.id, dev) })),
      removed: removedOut(),
      lastSync,
      // 0.20.0: phone backups, files waiting to be picked up and map regions too
      storage: { ...S.storage(), maps: (maps?.list?.() ?? []).reduce((n, r) => n + r.size, 0) },
      counts,
      collections: COLLECTIONS,
      apps: appsOut(),
      // 0.20.0: which devices sync each collection (each data tab lists them)
      using: usingOf(),
      backups: h.backups,
      signInAway: !!h.signInAway,
      twoStep: { ...twoStepOf(h), yours: two.phonesOf(me.id).length > 0, adminsWithout: active().filter((p) => p.admin && !two.phonesOf(p.id).length).map((p) => p.name) },
    };
  });

  // ---------------------------------------------------------------- 0.21.0: which apps sync
  const appsOut = () => {
    const devs = S.devices();
    return APPS.map((a) => {
      // 0.22.0: Restock's phones too (they join like every app, then sync with the Restock inside)
      const mine = devs.filter((d) => entryFor(d.app)?.key === a.key);
      const n = names();
      return { key: a.key, name: a.name, syncs: a.syncs, on: !!apps?.isOn(a.key), colls: a.colls, synced: mine.reduce((m, d) => Math.max(m, d.synced ?? 0), 0) || null,
        devices: mine.map((d) => ({ name: d.name, person: n[d.person] ?? 'Someone', app: appNameOf(d.app), synced: d.synced })), wanted: apps?.isOn(a.key) ? null : apps?.wanted(a.key) ?? null };
    });
  };
  on('GET', '/api/v1/web/apps', 'web', () => ({ apps: appsOut() }));
  on('PUT', '/api/v1/web/apps/([a-z]+)', 'web', async ({ m, body, me }) => {
    if (!appOf(m[1])) throw new HttpError(404, 'not-found', "That isn't an app this server knows.");
    if (typeof body.on !== 'boolean') throw new HttpError(400, 'on', 'Turn it on or off.');
    apps.set(m[1], body.on);
    apps.forget(m[1]);
    if (m[1] === 'restock') await restock?.apply();
    S.note(body.on ? 'app-on' : 'app-off', { app: m[1], by: me.id });
    return { apps: appsOut() };
  });

  // ---------------------------------------------------------------- 0.21.0: what the web page may show
  /**
   * Only what's for everyone: shared with the whole household, the admins' own household things, or given a public link
   * (and what's in those). Anything private, or shared with just some people, is never named or shown, only counted.
   */
  const shownBy = () => {
    const linked = Object.fromEntries([...LINKABLE].map((c) => [c, S.linkedIds(c)]));
    return (coll, r, data = r.data) => {
      if (PRIVATE_ONLY.has(coll)) return false;
      if (coll === 'wallet' && data?.kind === 'id') return false;
      const s = parseShare(r.share);
      if (s.kind === 'household' || (s.kind === 'private' && r.owner === HOUSEHOLD)) return true;
      if (linked[coll]?.has(r.id)) return true;
      const p = parentRef(coll, data);
      return !!p && !!linked[p[0]]?.has(p[1]);
    };
  };
  const needShown = (coll, r) => {
    if (!shownBy()(coll, r, S.readData(r))) throw new HttpError(403, 'hidden', 'That is only shared with some people, so it isn\'t shown here. Open it in its app.');
    return r;
  };

  /** Each collection, and the devices (by name, each once, with the person) that sync it. */
  const usingOf = () => {
    const n = names();
    const out = {};
    const seen = new Set();
    for (const d of S.devices()) {
      for (const c of d.colls ?? []) {
        const k = `${c}\n${d.grp ?? d.id}`;
        if (seen.has(k)) continue;
        seen.add(k);
        (out[c] ??= []).push({ name: d.name, person: n[d.person] ?? 'Someone', app: appNameOf(d.app) });
      }
    }
    return out;
  };
  on('POST', '/api/v1/web/invite', 'web', ({ body }) => {
    const person = body.person ? S.person(String(body.person)) : null;
    if (body.person && !person) throw new HttpError(400, 'person', "That person isn't on this server.");
    const a = addresses();
    if (!a.home && !a.away) throw new HttpError(409, 'address', 'Add the server\'s address at home or away from home first, so phones know where to find it.');
    const code = b64u(randomBytes(18));
    S.addInvite(code, { person: person?.id ?? null, ttlMs: INVITE_TTL });
    return { code, link: joinLink(code), expires: now() + INVITE_TTL, addresses: a, person: personOut(person) };
  });

  on('PUT', '/api/v1/web/addresses', 'web', ({ body }) => {
    const home = cleanAddress(body.home, 'home', isHomeAddress);
    const away = cleanAddress(body.away, 'away', isHomeAddress);
    if (home.error) throw new HttpError(400, 'home', home.error);
    if (away.error) throw new HttpError(400, 'away', away.error);
    const h = S.house();
    h.home = home.value;
    h.away = away.value;
    S.setHouse(h);
    void restock?.syncAddresses();
    return { ok: true, addresses: addresses() };
  });

  /**
   * Two-step sign-in (off until an admin turns it on): a yes in the Plenty Connect app for passphrase sign-ins, away
   * from home (on by default once it's on) and at home (off unless ticked). Turning it on needs a phone of your own
   * with the app, so you can't lock yourself out.
   */
  on('PUT', '/api/v1/web/two-step', 'web', ({ body, me, token }) => {
    const h = S.house();
    const cur = twoStepOf(h);
    const want = { on: body.on != null ? body.on === true : cur.on, home: body.home != null ? body.home === true : cur.home, away: body.away != null ? body.away === true : cur.away };
    if (want.on && !cur.on && !two.phonesOf(me.id).length) throw new HttpError(409, 'no-phone', 'Join the Plenty Connect app on your phone first: it\'s where you say yes.');
    if (want.on && !want.home && !want.away) throw new HttpError(400, 'where', 'Ask at least one of: away from home, or at home.');
    h.twoStep = want;
    S.setHouse(h);
    // turned on: sign-ins made without it end (everyone's but the one turning it on), so they need the yes too (0.20.0)
    if (want.on && !cur.on && token) S.dropSessionsExcept(token);
    S.note('two-step', { ...want, by: me.id });
    return { ok: true, twoStep: want };
  });

  /** Signing in to this page with a phone from away from home (off unless an admin turns it on). */
  on('PUT', '/api/v1/web/signin-away', 'web', ({ body, me }) => {
    const h = S.house();
    h.signInAway = body.on === true;
    S.setHouse(h);
    S.note('signin-away', { on: h.signInAway, by: me.id });
    return { ok: true, on: h.signInAway };
  });

  on('PATCH', '/api/v1/web/phones/(dev_[A-Za-z0-9_-]{12})', 'web', ({ m, body }) => {
    if (!S.device(m[1])) throw new HttpError(404, 'not-found', "That phone isn't on this server.");
    S.renameDevice(m[1], cleanName(body.name, 'phone name'));
    return { ok: true };
  });
  on('DELETE', '/api/v1/web/phones/(dev_[A-Za-z0-9_-]{12})', 'web', ({ m }) => {
    if (!S.device(m[1])) throw new HttpError(404, 'not-found', "That phone isn't on this server.");
    S.removeDevice(m[1]);
    S.note('phone-removed', { device: m[1] });
    return { ok: true };
  });

  on('POST', '/api/v1/web/people', 'web', ({ body }) => {
    const p = S.addPerson(uniqueName(cleanName(body.name, 'name')));
    ha?.personAdded?.(p.id);
    return { person: personOut(p) };
  });

  /**
   * Everyone, with their devices: each phone (or tablet) once, with the Plenty apps on it, their versions and when
   * each last synced. Apps from before 0.6 don't say which phone they're on, so each shows as its own device
   * until it's updated.
   */
  const devicesOf = (person, here = null) => {
    const groups = new Map();
    const hereGrp = here ? S.device(here.id)?.grp ?? null : null;
    for (const d of S.devices().filter((x) => x.person === person)) {
      const k = d.grp ?? d.id;
      if (!groups.has(k)) groups.set(k, { id: d.id, name: d.name, added: d.added, seen: d.seen, synced: d.synced, here: false, apps: [] });
      const g = groups.get(k);
      // the phone this is being asked from (any of its apps), so it isn't offered for removing
      if (here && (d.id === here.id || (hereGrp && d.grp === hereGrp))) g.here = true;
      g.seen = Math.max(g.seen ?? 0, d.seen ?? 0) || null;
      g.synced = Math.max(g.synced ?? 0, d.synced ?? 0) || null;
      g.apps.push({ device: d.id, app: d.app, version: d.version, synced: d.synced, seen: d.seen, added: d.added });
    }
    return [...groups.values()];
  };
  /** A person's Mail settings backups (Plenty Mail): which phone, when, how many accounts. Never what's in them. */
  const mailBackupsOf = (person) => {
    const phones = new Map(S.devices({ all: true }).map((d) => [prefixOf(d.id), d]));
    return S.db.prepare("SELECT id, owner, updated FROM records WHERE coll = 'mailsettings' AND deleted = 0 AND owner = ? ORDER BY updated DESC").all(person).map((r) => {
      let d = {};
      try {
        d = S.readData(S.getRecord('mailsettings', r.id)) ?? {};
      } catch {
        d = {};
      }
      const ph = r.id[12] === '.' ? phones.get(r.id.slice(0, 13)) : null;
      const accounts = Array.isArray(d.accounts) ? d.accounts.length : Number.isInteger(d.accounts) ? d.accounts : null;
      return { id: r.id, phone: ph?.name ?? (typeof d.device === 'string' ? d.device.slice(0, 60) : null), at: Number(d.at) || r.updated, accounts };
    });
  };
  /** 0.21.0: who they are on the music servers, and how many requests (never what for). */
  const musicOf = (id) => {
    const s = music?.personSummary?.(id);
    return s ? { links: s.links, requests: [], requestCount: s.requests.length } : null;
  };
  on('GET', '/api/v1/web/users', 'web', ({ dev }) => {
    const st = ha?.status?.() ?? { connected: false };
    return {
      removed: removedOut(),
      users: active().map((p) => ({
        ...personOut(p), added: p.added, devices: devicesOf(p.id, dev), homeAssistant: st.connected ? ha.canUse(p.id) : null,
        // 0.20.0: whether they may make view-only calendar links, their Mail backups, who they are on the music
        // servers and their Lidarr requests, and files waiting for them (counts only)
        shareLinks: !p.feedsOff, mailBackups: mailBackupsOf(p.id), music: musicOf(p.id), parcels: parcels?.countsFor?.(p.id) ?? null,
      })),
    };
  });
  /** Rename or remove a whole device (every Plenty app on it), by any of its apps' ids. */
  on('PATCH', '/api/v1/web/devices/(dev_[A-Za-z0-9_-]{12})', 'web', ({ m, body }) => {
    if (!S.device(m[1])) throw new HttpError(404, 'not-found', "That device isn't on this server.");
    const name = cleanName(body.name, 'device name');
    for (const d of S.sameDevice(m[1])) S.renameDevice(d.id, name);
    return { ok: true };
  });
  on('DELETE', '/api/v1/web/devices/(dev_[A-Za-z0-9_-]{12})', 'web', ({ m, me }) => {
    if (!S.device(m[1])) throw new HttpError(404, 'not-found', "That device isn't on this server.");
    const all = S.sameDevice(m[1]);
    for (const d of all) S.removeDevice(d.id);
    S.note('device-removed', { device: m[1], apps: all.length, by: me.id });
    return { ok: true, apps: all.length };
  });

  // ---- web: the household's own things (made here or by an admin; every admin can change them) ----
  const ITEM_KINDS = {
    calendars: { prefix: 'cal', make: (b, old) => ({ ...(old ?? {}), name: cleanName(b.name ?? old?.name, 'calendar name'), color: colorOf(b.color) ?? old?.color ?? '#3A8F5C', kind: 'household' }) },
    notes: {
      prefix: 'note',
      make: (b, old) => {
        const title = cleanName(b.title ?? b.name ?? old?.title, 'note title').replace(/[\\/:*?"<>|]/g, '-');
        const text = String(b.text ?? old?.text ?? '');
        if (text.length > 500_000) throw new HttpError(413, 'text', 'That note is too long.');
        return { ...(old ?? {}), title, path: `Household/${title}.md`, text, tags: Array.isArray(b.tags) ? b.tags.map(String).slice(0, 30) : old?.tags ?? [], household: true };
      },
    },
    // (0.20.0: shopping: true marks a shopping list, which the web page shows in its own view)
    todo: { prefix: 'list', make: (b, old) => ({ ...(old ?? {}), kind: 'list', name: cleanName(b.name ?? old?.name, 'list name'), list: cleanName(b.name ?? old?.name, 'list name'), color: colorOf(b.color) ?? old?.color ?? null, ...(b.shopping != null ? { shopping: b.shopping === true } : {}) }) },
    contacts: {
      prefix: 'fam',
      // the same shape the phones write (FamilyContacts), so a contact changed on either side reads the same on both
      make: (b, old) => {
        const strs = (v, max) => (Array.isArray(v) ? v.map((x) => String(x ?? '').trim()).filter(Boolean).slice(0, 10).map((x) => x.slice(0, max)) : null);
        const display = cleanName(b.name ?? nameText(old?.name), 'name');
        const [given, ...rest] = display.split(' ');
        const phones = (strs(b.phones, 40) ?? textsOf(old?.phones, 'number')).map((number) => ({ type: 'mobile', number }));
        const emails = (strs(b.emails, 120) ?? textsOf(old?.emails, 'address')).map((address) => ({ type: 'home', address }));
        return { ...(old ?? {}), name: { display, given, family: rest.join(' ') }, phones, emails, notes: b.notes != null ? String(b.notes).slice(0, 5000) : old?.notes ?? '', family: true };
      },
    },
  };
  const colorOf = (c) => (typeof c === 'string' && /^#[0-9a-f]{6}$/i.test(c) ? c.toUpperCase() : null);
  const kindOf = (coll) => {
    const k = Object.hasOwn(ITEM_KINDS, coll) ? ITEM_KINDS[coll] : null;
    if (!k) throw new HttpError(404, 'not-found', 'The household can make calendars, notes, to-do lists and contacts.');
    return k;
  };
  const shareIn = (share, dflt) => (share == null ? dflt : checkShare(share));
  on('POST', '/api/v1/web/items/([a-z]+)', 'web', ({ m, body, me, dev }) => {
    const k = kindOf(m[1]);
    const data = k.make(body);
    const id = `${k.prefix}_${b64u(randomBytes(9))}`;
    const share = shareIn(body.share, 'household');
    const rev = S.putRecord({ coll: m[1], id, owner: HOUSEHOLD, share, deleted: false, data, by: dev?.id ?? 'web' });
    S.note('household-item', { coll: m[1], id, by: me.id });
    return { id, rev, share, label: shareLabel(HOUSEHOLD, share) };
  });
  const itemOf = (coll, id) => {
    const r = S.getRecord(coll, id);
    if (!r || r.deleted || r.owner !== HOUSEHOLD) throw new HttpError(404, 'not-found', "That isn't one of the household's things.");
    return needShown(coll, r);
  };
  on('GET', '/api/v1/web/items/([a-z]+)/([A-Za-z0-9_.:-]{1,128})', 'web', ({ m }) => {
    kindOf(m[1]);
    const r = itemOf(m[1], m[2]);
    const d = S.readData(r);
    // the web page's form takes words: a contact's name, numbers and emails as the phones keep them, in words
    const data = m[1] === 'contacts' ? { ...d, name: nameText(d.name), phones: textsOf(d.phones, 'number'), emails: textsOf(d.emails, 'address') } : d;
    // a locked note's text is sealed on the phone: never shown here, and never changed (saving over it would lose it)
    if (m[1] === 'notes' && d.locked) return { id: r.id, share: r.share, label: shareLabel(r.owner, r.share), data: { ...data, text: null }, locked: true, updated: r.updated };
    return { id: r.id, share: r.share, label: shareLabel(r.owner, r.share), data, updated: r.updated };
  });
  on('PATCH', '/api/v1/web/items/([a-z]+)/([A-Za-z0-9_.:-]{1,128})', 'web', ({ m, body, dev }) => {
    const k = kindOf(m[1]);
    const r = itemOf(m[1], m[2]);
    const old = S.readData(r);
    if (m[1] === 'notes' && old?.locked) throw new HttpError(409, 'locked', 'That note is locked in Plenty Notes, so it can only be changed there.');
    const data = k.make(body, old);
    const share = shareIn(body.share, r.share);
    const rev = S.putRecord({ coll: m[1], id: r.id, owner: HOUSEHOLD, share, deleted: false, data, by: dev?.id ?? 'web' });
    return { ok: true, rev, share, label: shareLabel(HOUSEHOLD, share) };
  });
  on('DELETE', '/api/v1/web/items/([a-z]+)/([A-Za-z0-9_.:-]{1,128})', 'web', ({ m, dev }) => {
    kindOf(m[1]);
    const r = itemOf(m[1], m[2]);
    let n = 0;
    // a calendar takes its events with it (to Recently deleted, so putting it back brings them back); a list its to-dos
    if (m[1] === 'calendars') n += S.deleteContents('calendars', r.id, dev?.id ?? 'web');
    if (m[1] === 'todo') {
      const d = S.readData(r);
      for (const t of S.allVisible('*', 'todo')) if (t.id !== r.id && t.data?.kind !== 'list' && (t.data?.listId === r.id || (t.owner === HOUSEHOLD && t.data?.list === d.name))) {
        S.putRecord({ coll: 'todo', id: t.id, owner: t.owner, share: t.share, deleted: true, data: null, by: dev?.id ?? 'web' });
        n++;
      }
    }
    S.putRecord({ coll: m[1], id: r.id, owner: HOUSEHOLD, share: r.share, deleted: true, data: null, by: dev?.id ?? 'web' });
    return { ok: true, removed: n };
  });
  // ---------------------------------------------------------------- Plenty Warranty: the household's reminder settings
  /**
   * When everyone's warranty reminders come, until each person picks their own: set by an admin here or in Plenty
   * Warranty. One record for the household (id below), everyone can see it, only admins change it.
   */
  const WARRANTY_DEFAULTS = 'household.warranty-defaults';
  const warrantyDefaults = (b = {}) => {
    const int = (v, lo, hi, d) => (Number.isInteger(Number(v)) && Number(v) >= lo && Number(v) <= hi ? Number(v) : d);
    const remind = Array.isArray(b.remind) ? [...new Set(b.remind.map(Number).filter((n) => Number.isInteger(n) && n >= 0 && n <= 365))].sort((x, y) => y - x).slice(0, 6) : [30, 7];
    return {
      kind: 'defaults', name: 'Reminder settings for everyone', remind,
      hour: int(b.hour, 0, 23, 9), soonDays: int(b.soonDays, 1, 365, 30), expired: b.expired !== false,
      claimDays: int(b.claimDays, 0, 365, 14), newPlace: b.newPlace === 'household' ? 'household' : 'private',
      // 0.20.0: how long a new warranty is to start with, in months (Plenty Warranty reads it when it's there)
      defaultMonths: int(b.defaultMonths, 1, 1200, 12),
    };
  };
  on('GET', '/api/v1/web/warranty-defaults', 'web', () => {
    const r = S.getRecord('warranties', WARRANTY_DEFAULTS);
    return { defaults: warrantyDefaults(r && !r.deleted ? S.readData(r) : {}), set: !!(r && !r.deleted) };
  });
  on('PUT', '/api/v1/web/warranty-defaults', 'web', ({ body, dev }) => {
    const data = warrantyDefaults(body);
    const rev = S.putRecord({ coll: 'warranties', id: WARRANTY_DEFAULTS, owner: HOUSEHOLD, share: 'household:view', deleted: false, data, by: dev?.id ?? 'web' });
    return { defaults: data, rev };
  });

  /** Who can be picked to share with, and the words for each choice (the same everywhere). */
  on('GET', '/api/v1/web/shares', 'web', () => ({
    people: active().map(personOut),
    choices: [
      { share: 'private', label: 'Only admins' },
      { share: 'household:view', label: 'Everyone in the household (view only)' },
      { share: 'household', label: 'Everyone in the household (can change)' },
    ],
  }));
  /** Rename someone, make them an admin (or not), or set their passphrase (for signing in to this page). */
  on('PATCH', '/api/v1/web/people/(per_[A-Za-z0-9_-]{8})', 'web', ({ m, body, me }) => {
    const p = S.person(m[1]);
    if (!p) throw new HttpError(404, 'not-found', "That person isn't on this server.");
    if (body.name != null) S.renamePerson(p.id, uniqueName(cleanName(body.name, 'name'), p.id));
    if (body.passphrase != null) {
      const problem = passphraseProblem(body.passphrase);
      if (problem) throw new HttpError(400, 'passphrase', problem);
      S.setPass(p.id, hashPassphrase(body.passphrase));
      if (p.id !== me.id) S.dropSessionsOf(p.id);
      S.note('passphrase-set', { person: p.id, by: me.id });
    }
    // 0.20.0: whether they may make view-only calendar links (on unless turned off); off turns their links off too
    if (body.shareLinks != null) {
      const on = body.shareLinks === true;
      S.setFeedsAllowed(p.id, on);
      if (!on) S.db.prepare('DELETE FROM feeds WHERE owner = ?').run(p.id);
      S.note('share-links', { person: p.id, on, by: me.id });
    }
    if (body.admin != null) {
      const want = !!body.admin;
      if (!want && p.admin && S.admins().length <= 1) throw new HttpError(409, 'last-admin', 'Someone has to be an admin. Make someone else an admin first.');
      S.setAdmin(p.id, want);
      if (!want) S.dropSessionsOf(p.id);
      S.note(want ? 'admin-added' : 'admin-removed', { person: p.id, by: me.id });
    }
    return { ok: true, person: personOut(S.person(p.id)) };
  });

  /** Take someone off the server, with their phones and everything they own (download it first if wanted). */
  /**
   * Removing someone: off the server and into the recycle bin. Their data is kept (?data=keep, the default), or
   * deleted in 30 days (?data=delete). Someone already in the bin can be deleted for good now (?now=1).
   */
  on('DELETE', '/api/v1/web/people/(per_[A-Za-z0-9_-]{8})', 'web', ({ m, me, query }) => {
    const p = S.person(m[1]);
    if (!p) throw new HttpError(404, 'not-found', "That person isn't on this server.");
    if (p.id === me.id) throw new HttpError(409, 'yourself', "You can't remove yourself. Ask another admin.");
    if (query.get('now') === '1') {
      if (!p.gone) throw new HttpError(409, 'not-removed', 'Remove them first; then they can be deleted for good from the recycle bin.');
      const did = S.removePerson(p.id);
      music?.forgetPerson?.(p.id);
      S.note('person-deleted', { person: p.id, by: me.id, ...did });
      return { ok: true, ...did };
    }
    if (p.admin && S.admins().length <= 1) throw new HttpError(409, 'last-admin', 'Someone has to be an admin. Make someone else an admin first.');
    const deleteAt = query.get('data') === 'delete' ? now() + LEAVE_DAYS * 86_400_000 : null;
    S.setGone(p.id, deleteAt);
    ha?.personRemoved?.(p.id);
    S.note('person-removed', { person: p.id, by: me.id, deleteAt });
    return { ok: true, deleteAt };
  });
  /** The recycle bin: keep their data after all, have it deleted in 30 days, or bring them back onto the server. */
  on('POST', '/api/v1/web/people/(per_[A-Za-z0-9_-]{8})/(keep|back|delete-later)', 'web', ({ m, me }) => {
    const p = S.person(m[1]);
    if (!p?.gone) throw new HttpError(404, 'not-found', "That person isn't in the recycle bin.");
    if (m[2] === 'keep') S.setLeaving(p.id, null);
    else if (m[2] === 'delete-later') S.setLeaving(p.id, now() + LEAVE_DAYS * 86_400_000);
    else S.bringBack(p.id);
    S.note(`person-${m[2]}`, { person: p.id, by: me.id });
    return { ok: true, person: personOut(S.person(p.id)) };
  });

  /** Your own passphrase. Signs you out everywhere. (On a phone, an admin's phone proves it's them instead.) */
  on('POST', '/api/v1/web/passphrase', 'web', ({ body, me, dev }) => {
    if (!dev && !checkPassphrase(body.current, S.passOf(me.id) ?? DUMMY_HASH)) throw new HttpError(401, 'passphrase', "Your current passphrase isn't right.");
    const problem = passphraseProblem(body.passphrase);
    if (problem) throw new HttpError(400, 'passphrase', problem);
    S.setPass(me.id, hashPassphrase(body.passphrase));
    S.dropSessionsOf(me.id);
    S.note('passphrase-changed', { person: me.id });
    return { ok: true, signedOut: !dev };
  });

  // ---- phones: note history, their own backup files, maps, calendar links ----
  on('GET', '/api/v1/history/([a-z]+)/([A-Za-z0-9_.:-]{1,128})', 'phone', ({ dev, m }) => {
    const cur = S.getRecord(m[1], m[2]);
    if (!cur || !S.canSee(dev.person, cur.owner, cur.share)) throw new HttpError(404, 'not-found', "That isn't on the server.");
    const admin = S.isAdmin(dev.person);
    // 0.20.0: who made each version, in words ("Sarah, on her Pixel"); by is kept as it was for older phones
    const n = names();
    const who = (by) => {
      if (by === 'web') return { byName: 'the web page', deviceName: null, app: null };
      if (by === 'ha') return { byName: 'Home Assistant', deviceName: null, app: null };
      if (by === 'link') return { byName: 'a calendar link', deviceName: null, app: null };
      const d = by ? S.device(by) : null;
      return d ? { byName: n[d.person] ?? 'Someone who left', deviceName: d.name, app: appNameOf(d.app) } : { byName: null, deviceName: null, app: null };
    };
    return { versions: S.versions(m[1], m[2]).map((v) => ({ ...v, ...who(v.by), data: dataFor(dev.person, m[1], cur.owner, v.data, admin) })) };
  });
  on('PUT', '/api/v1/backups', 'phone-raw', ({ dev, raw, query }) => {
    const app = String(query.get('app') ?? '');
    if (!/^[a-z]{2,20}$/.test(app)) throw new HttpError(400, 'app', 'Say which app the backup is from.');
    if (!raw.length) throw new HttpError(400, 'empty', 'That backup is empty.');
    // one phone keeps backups for so many apps, so made-up app names can't pile them up (0.20.0)
    const apps = new Set(S.phoneBackups(dev.id).map((b) => b.app));
    if (!apps.has(app) && apps.size >= BACKUP_APPS_MAX) throw new HttpError(409, 'too-many', 'This phone already keeps backups for as many apps as it can on the server.');
    diskRoom(raw.length);
    roomForBackup(dev, app, raw.length);
    const id = S.putPhoneBackup(dev.id, app, raw, String(query.get('name') ?? '').slice(0, 120) || null, KEEP_BACKUPS);
    return { id };
  });
  on('GET', '/api/v1/backups', 'phone', ({ dev }) => ({ backups: S.phoneBackups(dev.id) }));
  on('GET', '/api/v1/backups/(bak_[A-Za-z0-9_-]{12})', 'phone', ({ dev, m }) => {
    const b = S.getPhoneBackup(m[1]);
    if (!b || b.device !== dev.id) throw new HttpError(404, 'not-found', "That backup isn't on the server.");
    return { $file: b.bytes, type: 'application/octet-stream', name: b.name || `${b.app}-backup` };
  });
  on('GET', '/api/v1/maps', 'phone', () => ({ regions: maps.list(), preferServer: maps.info().preferServer }));
  on('GET', '/api/v1/maps/([^/]+)', 'phone-out', ({ m, res }) => maps.send(res, decodeURIComponent(m[1])).then(() => ({ $handled: true })));
  on('PUT', '/api/v1/maps/([^/]+)', 'phone-stream', ({ m, req, dev, query, sha }) => {
    // every phone downloads these, so only an admin can replace one that's already here
    const name = decodeURIComponent(m[1]);
    const admin = S.isAdmin(dev.person);
    if (!admin && maps.list().some((r) => r.name === name)) throw new HttpError(409, 'map-exists', 'That map region is already on the server. An admin can replace it.');
    const len = Number(req.headers['content-length'] ?? 0);
    diskRoom(Number.isFinite(len) ? len : 0);
    // 0.20.0: someone who isn't an admin adds a few regions, and they count towards their space on the server
    let limit = null;
    if (!admin) {
      if (maps.regionsBy(dev.person).length >= MAP_REGIONS_PER_PERSON) throw new HttpError(409, 'too-many', `You've added ${MAP_REGIONS_PER_PERSON} map regions already. An admin can add more.`);
      if (storageLimit) {
        roomFor(dev.person, Number.isFinite(len) ? len : 0);
        limit = Math.max(0, storageLimit - usedNow(dev.person));
      }
    }
    return maps.receive(req, name, sha, { version: query.get('version'), by: dev.id, person: dev.person, limit, admin });
  });
  /** A phone adds, changes or deletes an event in a Home Assistant calendar (where Home Assistant allows it). */
  // ---- Plenty Music: requests to Lidarr, Music Assistant, link lookups, song finds (music.mjs) ----
  on('GET', '/api/v1/music/config', 'phone', ({ dev }) => music.phoneConfig(dev.person));
  on('POST', '/api/v1/music/requests', 'phone', ({ body, dev }) => {
    perPerson(dev.person, 'music-request', 30, 3600_000);
    return music.request(dev.person, body);
  });
  on('GET', '/api/v1/music/requests', 'phone', ({ dev }) => music.myRequests(dev.person));
  on('POST', '/api/v1/music/links', 'phone', ({ body, dev }) => {
    perPerson(dev.person, 'music-links', 20, 60_000);
    return music.links(body);
  });
  on('POST', '/api/v1/music/finds', 'phone', ({ body, dev }) => {
    perPerson(dev.person, 'music-finds', 120, 60_000);
    return music.addFind(dev.person, body);
  });
  on('GET', '/api/v1/music/finds', 'phone', ({ dev }) => music.myFinds(dev.person));
  on('POST', '/api/v1/music/finds/remove', 'phone', ({ body, dev }) => music.removeFinds(dev.person, body));
  on('POST', '/api/v1/ha/calendar', 'phone', ({ body, dev }) => {
    perPerson(dev.person, 'ha', 30, 60_000);
    return ha.editCalendarEvent({ op: String(body.op ?? ''), calendar: String(body.calendar ?? ''), id: body.id, event: body.event, person: dev.person });
  });
  on('POST', '/api/v1/links/refresh', 'phone', async ({ dev, body }) => {
    const row = S.getRecord('calendars', String(body.calendar ?? ''));
    if (!row || !S.canSee(dev.person, row.owner, row.share)) throw new HttpError(404, 'not-found', "That calendar isn't on the server.");
    perPerson(dev.person, 'link-refresh', 10, 3600_000);
    const out = await links.refresh(row.id);
    // what the far end said is for admins: anyone else just hears it didn't work (0.20.0)
    if (out && !out.ok && !S.isAdmin(dev.person)) return { ok: false, error: PLAIN_LINK_ERROR };
    return out;
  });

  // ---------------------------------------------------------------- 0.20.0: Plenty Files sends files to people
  const parcelsOn = () => {
    if (!parcels) throw new HttpError(404, 'not-found', 'Not on this server.');
    return parcels;
  };
  on('PUT', '/api/v1/inbox-key', 'phone', ({ dev, body }) => parcelsOn().setInboxKey(dev, body));
  on('GET', '/api/v1/people', 'phone', () => parcelsOn().people());
  on('POST', '/api/v1/parcels', 'phone', ({ dev, body }) => {
    const p = parcelsOn();
    perPerson(dev.person, 'parcels', 60, 3600_000);
    return p.create(dev, body, { room: (size) => {
      diskRoom(size);
      roomFor(dev.person, size);
    } });
  });
  on('PUT', '/api/v1/parcels/(pcl_[A-Za-z0-9_-]{16})/body', 'phone-stream', ({ m, req, dev, sha }) => {
    diskRoom(Number(req.headers['content-length'] ?? 0) || 0);
    return parcelsOn().receive(req, m[1], dev, sha);
  });
  on('GET', '/api/v1/parcels', 'phone', ({ dev }) => parcelsOn().list(dev));
  // 0.20.3: the biggest parcel and what may wait for one person (the web page's, for phones)
  on('GET', '/api/v1/parcels/limits', 'phone', () => parcelsOn().limits());
  on('GET', '/api/v1/parcels/(pcl_[A-Za-z0-9_-]{16})/body', 'phone-out', ({ m, res, dev }) => parcelsOn().send(res, m[1], dev).then(() => ({ $handled: true })));
  on('DELETE', '/api/v1/parcels/(pcl_[A-Za-z0-9_-]{16})', 'phone', ({ m, dev }) => parcelsOn().remove(m[1], dev));
  on('GET', '/api/v1/web/parcels', 'web', () => ({ limits: parcelsOn().limits() }));
  on('PUT', '/api/v1/web/parcels', 'web', ({ body, me }) => {
    const limits = parcelsOn().setLimits(body);
    S.note('parcel-limits', { ...limits, by: me.id });
    return { limits };
  });

  // ---------------------------------------------------------------- 0.20.0: Home Assistant for apps (Plenty Clock)
  const haOn = () => {
    if (!ha) throw new HttpError(409, 'ha-off', "Home Assistant isn't connected to Plenty Connect.");
    return ha;
  };
  on('GET', '/api/v1/ha/entities', 'phone', ({ dev, query }) => haOn().appEntities(dev.person, query.get('domains')));
  // a broken alarm loop can't flood Home Assistant: 30 a minute for each person
  on('POST', '/api/v1/ha/service', 'phone', ({ dev, body }) => {
    perPerson(dev.person, 'ha-control', 30, 60_000);
    return haOn().appService(dev.person, body);
  });
  on('POST', '/api/v1/ha/event', 'phone', ({ dev, body }) => {
    perPerson(dev.person, 'ha-control', 30, 60_000);
    return haOn().appEvent(dev.person, body);
  });
  on('GET', '/api/v1/web/ha/entities', 'web', () => haOn().controllable());

  // ---------------------------------------------------------------- 0.20.0: Plenty Music's accounts and Carry on
  on('GET', '/api/v1/music/accounts', 'phone', ({ dev }) => music.accounts(dev.person));
  // Quick Connect codes are short-lived but guessable: 10 tries a minute for each person
  on('POST', '/api/v1/music/accounts/link', 'phone', ({ dev, body }) => {
    perPerson(dev.person, 'music-link', 10, 60_000);
    return music.link(dev.person, body);
  });
  // (not a sync: the web page's "last sync" and counts don't change)
  on('PUT', '/api/v1/music/nowplaying', 'phone', ({ dev, body }) => {
    perPerson(dev.person, 'nowplaying', 60, 60_000);
    return music.putNowPlaying(dev.person, body);
  });
  on('GET', '/api/v1/music/nowplaying', 'phone', ({ dev }) => music.nowPlaying(dev.person));
  on('PUT', '/api/v1/web/music/servers', 'web', async ({ body, me }) => {
    const out = await music.putServer(body);
    S.note('music-server', { id: out.id, by: me.id });
    return music.status();
  });
  on('PATCH', '/api/v1/web/music/servers/(jf_[A-Za-z0-9_-]{8})', 'web', async ({ m, body }) => {
    await music.patchServer(m[1], body);
    return music.status();
  });
  on('DELETE', '/api/v1/web/music/servers/(jf_[A-Za-z0-9_-]{8})', 'web', ({ m, me }) => {
    music.removeServer(m[1]);
    S.note('music-server-removed', { id: m[1], by: me.id });
    return music.status();
  });

  // ---------------------------------------------------------------- 0.20.0: calendar links anyone can add
  /** Calendar links one person may have on the server (the household's don't count). */
  const LINKS_PER_PERSON = 20;
  const REFRESHES = ['hourly', 'daily', 'weekly'];
  const linksOwnedBy = (person) => S.allVisible('*', 'calendars').filter((c) => c.owner === person && c.data.kind === 'link').length;
  /**
   * Someone adds a calendar link from their phone (or moves a link that was only on their phone to the server: "Share
   * with family"). The server fetches it, so everyone it's shared with gets its events, view only. Shared with the
   * household unless they say otherwise. Someone who isn't an admin can only add links on the internet.
   */
  on('POST', '/api/v1/links', 'phone', async ({ dev, body }) => {
    const admin = S.isAdmin(dev.person);
    perPerson(dev.person, 'link-add', 10, 3600_000);
    const owner = body.owner === HOUSEHOLD && admin ? HOUSEHOLD : dev.person;
    if (owner !== HOUSEHOLD && linksOwnedBy(dev.person) >= LINKS_PER_PERSON) throw new HttpError(409, 'too-many', `You have ${LINKS_PER_PERSON} calendar links on the server already. Remove one to add another.`);
    const name = cleanName(body.name, 'calendar name');
    const url = String(body.url ?? '').trim();
    if (!admin) {
      const problem = linkProblem({ url });
      if (problem) throw new HttpError(400, problem, problem === 'link-url' ? 'Use an https://, http:// or webcal:// link to a calendar.' : PLAIN_LINK_ERROR);
    }
    const refresh = body.refresh == null ? 'daily' : String(body.refresh);
    if (!REFRESHES.includes(refresh)) throw new HttpError(400, 'refresh', 'Pick hourly, daily or weekly.');
    const share = viewOnlyShare(body.share == null ? 'household:view' : checkShare(String(body.share)));
    // checked before it's kept: someone who isn't an admin hears only that it didn't work
    try {
      await links.fetchIcs(url, { home: links.mayReachHome(owner) });
    } catch (e) {
      if (admin) throw e;
      throw new HttpError(e.status === 400 ? 400 : 422, e.code === 'url' ? 'link-url' : e.code === 'link-address' ? 'link-address' : 'link', PLAIN_LINK_ERROR);
    }
    const id = `cal_${b64u(randomBytes(9))}`;
    const color = colorOf(body.color) ?? '#F2B53A';
    S.putRecord({ coll: 'calendars', id, owner, share, deleted: false, data: { name, color, kind: 'link', url, refresh }, by: dev.id });
    S.note('link-added', { calendar: id, by: dev.person });
    const r = await links.refresh(id);
    return { id, share, owner, ...(r && !r.ok && !admin ? { ok: false, error: PLAIN_LINK_ERROR } : r) };
  });
  const myLink = (dev, id) => {
    const r = S.getRecord('calendars', id);
    const d = r && !r.deleted ? S.readData(r) : null;
    if (!d || d.kind !== 'link' || !S.canSee(dev.person, r.owner, r.share)) throw new HttpError(404, 'not-found', "That calendar link isn't on this server.");
    if (!S.owns(dev.person, r.owner)) throw new HttpError(403, 'not-owner', 'Only whoever added a calendar link can change or remove it.');
    return { r, d };
  };
  on('PATCH', '/api/v1/links/(cal_[A-Za-z0-9_-]{12})', 'phone', ({ m, dev, body }) => {
    const { r, d } = myLink(dev, m[1]);
    const next = { ...d };
    if (body.name != null) next.name = cleanName(body.name, 'calendar name');
    if (body.color != null) next.color = colorOf(body.color) ?? d.color;
    if (body.refresh != null) {
      if (!REFRESHES.includes(body.refresh)) throw new HttpError(400, 'refresh', 'Pick hourly, daily or weekly.');
      next.refresh = body.refresh;
    }
    const share = body.share != null ? viewOnlyShare(checkShare(String(body.share))) : r.share;
    const rev = S.putRecord({ coll: 'calendars', id: r.id, owner: r.owner, share, deleted: false, data: next, by: dev.id });
    return { ok: true, rev, share };
  });
  on('DELETE', '/api/v1/links/(cal_[A-Za-z0-9_-]{12})', 'phone', ({ m, dev }) => {
    const { r } = myLink(dev, m[1]);
    const n = S.tx(() => {
      const k = S.deleteContents('calendars', r.id, dev.id);
      S.putRecord({ coll: 'calendars', id: r.id, owner: r.owner, share: r.share, deleted: true, data: null, by: dev.id });
      return k;
    });
    links.forget?.(r.id);
    return { ok: true, events: n };
  });

  // ---------------------------------------------------------------- 0.20.0: the web page's Notes, Recordings, Mail
  /** A note's photo or file, for an admin: always as a download (never opened on this page), only one a note uses. */
  on('GET', '/api/v1/web/files/([A-Za-z0-9_-]{43})', 'web', ({ m, query }) => {
    const notes = S.db.prepare("SELECT r.* FROM file_refs f JOIN records r ON r.coll = f.coll AND r.id = f.id WHERE f.hash = ? AND f.coll = 'notes' AND r.deleted = 0").all(m[1]);
    const may = shownBy();
    const usable = notes.filter((r) => may('notes', r, S.readData(r))).map((r) => S.readData(r)).find((d) => d && !d.locked);
    const info = usable ? S.fileInfo(m[1]) : null;
    if (!info) throw new HttpError(404, 'not-found', "That file isn't in a note on this server.");
    if (info.size > WHOLE_MAX) throw new HttpError(413, 'too-big', 'That file is too big to download here. Get it in Plenty Notes.');
    const named = Array.isArray(usable.files) ? usable.files.find((f) => f?.hash === m[1])?.name : null;
    const name = String(query.get('name') || named || 'file').slice(0, 120);
    return { $file: S.getFile(m[1]).bytes, type: 'application/octet-stream', name };
  });
  /** A recording's transcript as a text file or subtitles (.srt). */
  const transcriptOf = (id) => {
    const r = S.getRecord('recordings', id);
    const d = r && !r.deleted ? S.readData(r) : null;
    if (!d || !shownBy()('recordings', r, d)) throw new HttpError(404, 'not-found', "That recording isn't on this server, or isn't shared with everyone.");
    const lines = (Array.isArray(d.transcript) ? d.transcript : []).filter((x) => Array.isArray(x) && x.length >= 3).map((x) => ({ from: Number(x[0]) || 0, to: Number(x[1]) || Number(x[0]) || 0, text: String(x[2] ?? '').trim() })).filter((x) => x.text);
    return { d, lines };
  };
  const srtTime = (ms) => {
    const t = Math.max(0, Math.round(ms));
    const two = (n) => String(n).padStart(2, '0');
    return `${two(Math.floor(t / 3600000))}:${two(Math.floor(t / 60000) % 60)}:${two(Math.floor(t / 1000) % 60)},${String(t % 1000).padStart(3, '0')}`;
  };
  on('GET', '/api/v1/web/recordings/([A-Za-z0-9_.:-]{1,128})/transcript', 'web', ({ m, query }) => {
    const { d, lines } = transcriptOf(m[1]);
    if (!lines.length) throw new HttpError(404, 'no-transcript', "That recording hasn't been transcribed.");
    const base = String(d.name ?? 'recording').replace(/[^\p{L}\p{N} ._-]+/gu, '_').trim().slice(0, 80) || 'recording';
    if (query.get('as') === 'srt') {
      const srt = lines.map((l, i) => `${i + 1}\r\n${srtTime(l.from)} --> ${srtTime(Math.max(l.to, l.from))}\r\n${l.text}\r\n`).join('\r\n');
      return { $file: Buffer.from(srt), type: 'application/x-subrip; charset=utf-8', name: `${base}.srt` };
    }
    return { $file: Buffer.from(lines.map((l) => l.text).join('\n') + '\n'), type: 'text/plain; charset=utf-8', name: `${base}.txt` };
  });
  /** Words in recordings' names, notes and transcripts (searched here, so whole transcripts don't go to the page). */
  on('GET', '/api/v1/web/recordings/search', 'web', ({ query }) => {
    const q = String(query.get('q') ?? '').trim().toLowerCase();
    if (q.length < 2 || q.length > 100) throw new HttpError(400, 'q', 'Search for 2 to 100 characters.');
    const n = names();
    const out = [];
    const may = shownBy();
    for (const r of S.allVisible('*', 'recordings')) {
      const d = r.data;
      if (!may('recordings', r)) continue;
      const lines = (Array.isArray(d.transcript) ? d.transcript : []).filter((x) => Array.isArray(x) && String(x[2] ?? '').toLowerCase().includes(q)).slice(0, 5).map((x) => ({ at: Number(x[0]) || 0, text: String(x[2]).slice(0, 300) }));
      const inName = `${d.name ?? ''} ${d.note ?? ''} ${d.description ?? ''}`.toLowerCase().includes(q);
      if (lines.length || inName) out.push({ id: r.id, label: String(d.name ?? '').slice(0, 120), owner: ownerName(r.owner, n), matches: lines });
      if (out.length >= 50) break;
    }
    return { items: out };
  });
  /** An admin deletes one of a few kinds of record by itself (to Recently deleted): a Mail settings backup. */
  const ADMIN_DELETES = new Set(['mailsettings']);
  on('DELETE', '/api/v1/web/records/([a-z]+)/([A-Za-z0-9_.:-]{1,128})', 'web', ({ m, me, dev }) => {
    if (!ADMIN_DELETES.has(m[1])) throw new HttpError(404, 'not-found', 'Those can\'t be deleted one by one here.');
    const r = S.getRecord(m[1], m[2]);
    if (!r || r.deleted) throw new HttpError(404, 'not-found', "That isn't on the server.");
    S.putRecord({ coll: m[1], id: r.id, owner: r.owner, share: r.share, deleted: true, data: null, by: dev?.id ?? 'web' });
    S.note('record-deleted', { coll: m[1], id: r.id, by: me.id });
    return { ok: true };
  });

  // ---------------------------------------------------------------- 0.20.0: the web page's sessions
  /** Where this page is signed in (each browser), so an admin can sign one out. */
  on('GET', '/api/v1/web/sessions', 'web', ({ token }) => {
    const mine = token ? b64u(sha256(token)) : null;
    const n = names();
    const rows = S.db.prepare('SELECT hash, made, expires, label, person, seen FROM sessions WHERE expires > ? ORDER BY COALESCE(seen, made) DESC').all(now());
    return { sessions: rows.map((r) => ({ id: r.hash.slice(0, 16), person: n[r.person] ?? 'Someone', browser: browserOf(r.label), made: r.made, seen: r.seen ?? r.made, expires: r.expires, current: r.hash === mine })) };
  });
  on('DELETE', '/api/v1/web/sessions/([A-Za-z0-9_-]{16})', 'web', ({ m, me }) => {
    const row = S.db.prepare('SELECT hash FROM sessions WHERE substr(hash, 1, 16) = ?').get(m[1]);
    if (!row) throw new HttpError(404, 'not-found', 'That sign-in has already ended.');
    S.db.prepare('DELETE FROM sessions WHERE hash = ?').run(row.hash);
    S.note('signed-out', { by: me.id, other: true });
    return { ok: true };
  });

  // ---- web: backups ----
  on('GET', '/api/v1/web/backups', 'web', () => {
    const names = Object.fromEntries(S.devices({ all: true }).map((d) => [d.id, d.name]));
    return { server: backups.list(), keepMonths: S.house().backups?.keepMonths ?? 3, last: S.house().backups?.last ?? null, choices: KEEP_CHOICES, phones: S.phoneBackups().map((b) => ({ ...b, phone: names[b.device] ?? 'A removed phone' })) };
  });
  on('POST', '/api/v1/web/backups', 'web', async () => {
    const date = backups.backUp();
    await restock?.backUp(date).catch((e) => log('plenty-connect: Restock\'s backup failed', e));
    return { date };
  });
  /**
   * Put a server backup back: everything goes back to how it was that night (what's there now is kept aside in
   * before-restore-<time>). The server restarts to do it, so phones and this page reconnect a moment later.
   */
  on('POST', '/api/v1/web/backups/restore', 'web', ({ body, me }) => {
    const date = String(body.date ?? '');
    if (!backups.list().some((b) => b.date === date)) throw new HttpError(404, 'not-found', "There's no backup from that day.");
    if (body.confirm !== date) throw new HttpError(400, 'confirm', 'Say the same date in "confirm" to put it back.');
    if (!restoreLater) throw new HttpError(501, 'restore', 'This server can\'t restart itself. Stop it and run: node scripts/restore.mjs ' + date);
    S.note('restore-asked', { date, by: me.id });
    restoreLater(date);
    return { ok: true, restarting: true };
  });
  on('PUT', '/api/v1/web/backups', 'web', ({ body }) => {
    const months = Number(body.keepMonths);
    if (!KEEP_CHOICES.includes(months)) throw new HttpError(400, 'keepMonths', 'Pick 1, 3, 6 or 12 months, or until deleted.');
    const h = S.house();
    h.backups = { ...h.backups, keepMonths: months };
    S.setHouse(h);
    backups.prune();
    return { ok: true };
  });

  // ---- web: Home Assistant ----
  // ---- Plenty Plants: soil sensors from Home Assistant, the household's Pl@ntNet key and AI (plants.mjs) ----
  const plantsOn = () => {
    if (!plants) throw new HttpError(404, 'not-found', 'Not on this server.');
    return plants;
  };
  on('GET', '/api/v1/plants/sensors', 'phone', ({ dev }) => plantsOn().sensors(dev.person));
  // the household's Pl@ntNet quota and AI are shared: each person gets their fair go (0.20.0)
  on('POST', '/api/v1/plants/identify', 'phone', ({ body, dev }) => {
    const p = plantsOn();
    perPerson(dev.person, 'plants-identify', 30, 86_400_000);
    return p.identify(body);
  });
  on('POST', '/api/v1/plants/ai', 'phone', ({ body, dev }) => {
    const p = plantsOn();
    perPerson(dev.person, 'plants-ai', 20, 3600_000);
    return p.ai(body);
  });
  on('GET', '/api/v1/web/plants', 'web', () => plantsOn().status());
  on('PUT', '/api/v1/web/plants/identify', 'web', ({ body }) => plantsOn().setIdentify(body));
  on('PUT', '/api/v1/web/plants/ai', 'web', ({ body }) => plantsOn().setAi(body));

  on('GET', '/api/v1/web/music', 'web', () => music.status());
  on('PUT', '/api/v1/web/music/lidarr', 'web', async ({ body }) => { await music.connectLidarr(body); return music.status(); });
  on('PUT', '/api/v1/web/music/assistant', 'web', ({ body }) => music.setMusicAssistant(body));
  on('PATCH', '/api/v1/web/music', 'web', ({ body }) => { music.setOptions(body); return music.status(); });
  on('DELETE', '/api/v1/web/music/(lidarr|assistant)', 'web', ({ m }) => { music.disconnect(m[1] === 'assistant' ? 'ma' : 'lidarr'); return music.status(); });
  on('POST', '/api/v1/web/music/requests/(req_[A-Za-z0-9_-]{8})/(approve|refuse)', 'web', ({ m }) => music.decide(m[1], m[2] === 'approve'));
  on('GET', '/api/v1/web/ha', 'web', () => ha.status());
  on('PUT', '/api/v1/web/ha', 'web', async ({ body }) => {
    const out = await ha.connect({ url: body.url, token: body.token, auto: body.auto ?? true });
    // 0.22.0: Restock (inside) uses the household's Home Assistant too, unless it has its own
    void restock?.shareHa?.();
    return out;
  });
  on('PATCH', '/api/v1/web/ha', 'web', ({ body }) => {
    if (body.access) ha.setAccess(body.access);
    // 0.20.0: which lights, scenes, scripts and switches apps (Plenty Clock) may use: { entity: true | false }
    if (body.control && typeof body.control === 'object') ha.setControl(body.control);
    if (body.lists || body.auto != null || body.calendars || body.calendarSync != null) return ha.setLists({ lists: body.lists, auto: body.auto, calendars: body.calendars, calendarSync: body.calendarSync });
    return ha.status();
  });
  on('POST', '/api/v1/web/ha/sync', 'web', async () => ({ result: await ha.cycle(), status: ha.status() }));
  on('DELETE', '/api/v1/web/ha', 'web', () => {
    ha.disconnect();
    return { ok: true };
  });

  // ---- web: calendar links the server subscribes to (shared with the household) ----
  on('POST', '/api/v1/web/links', 'web', async ({ body }) => {
    const name = cleanName(body.name, 'calendar name');
    await links.fetchIcs(body.url); // check it works before saving
    const id = `cal_${b64u(randomBytes(9))}`;
    const owner = HOUSEHOLD;
    const color = typeof body.color === 'string' && /^#[0-9a-f]{6}$/i.test(body.color) ? body.color : '#F2B53A';
    const refresh = ['hourly', 'daily', 'weekly'].includes(body.refresh) ? body.refresh : 'daily';
    S.putRecord({ coll: 'calendars', id, owner, share: 'household:view', deleted: false, data: { name, color, kind: 'link', url: String(body.url).trim(), refresh }, by: 'web' });
    return { id, ...(await links.refresh(id)) };
  });
  on('GET', '/api/v1/web/links', 'web', () => ({ status: links.status() }));
  const linkOf = (id) => {
    const r = S.getRecord('calendars', id);
    const d = r && !r.deleted ? S.readData(r) : null;
    if (!d || d.kind !== 'link') throw new HttpError(404, 'not-found', "That calendar link isn't on this server.");
    return { r, d };
  };
  /** Check a calendar link now, or change how often it's checked. */
  on('POST', '/api/v1/web/links/(cal_[A-Za-z0-9_-]{12})/refresh', 'web', async ({ m }) => {
    linkOf(m[1]);
    return await links.refresh(m[1]);
  });
  on('PATCH', '/api/v1/web/links/(cal_[A-Za-z0-9_-]{12})', 'web', async ({ m, body }) => {
    const { r, d } = linkOf(m[1]);
    const next = { ...d };
    if (body.name != null) next.name = cleanName(body.name, 'calendar name');
    if (body.refresh != null) {
      if (!['hourly', 'daily', 'weekly'].includes(body.refresh)) throw new HttpError(400, 'refresh', 'Pick hourly, daily or weekly.');
      next.refresh = body.refresh;
    }
    // who sees it (everyone in the household by default): always view only, as its events come from the website
    const share = body.share != null ? viewOnlyShare(checkShare(body.share)) : r.share;
    S.putRecord({ coll: 'calendars', id: r.id, owner: r.owner, share, deleted: false, data: next, by: 'web' });
    return { ok: true, share };
  });
  /** Stop showing a calendar link: the calendar and its events go from every phone. */
  on('DELETE', '/api/v1/web/links/(cal_[A-Za-z0-9_-]{12})', 'web', ({ m }) => {
    const { r } = linkOf(m[1]);
    const prefix = `${m[1]}.`;
    let n = 0;
    for (const e of S.allVisible('*', 'events')) {
      if (e.data?.calendar === m[1] || e.id.startsWith(prefix)) {
        S.putRecord({ coll: 'events', id: e.id, owner: e.owner, share: e.share, deleted: true, data: null, by: 'web' });
        n++;
      }
    }
    S.putRecord({ coll: 'calendars', id: r.id, owner: r.owner, share: r.share, deleted: true, data: null, by: 'web' });
    links.forget?.(m[1]);
    return { ok: true, events: n };
  });

  // ---- web: maps ----
  on('GET', '/api/v1/web/maps', 'web', () => ({ regions: maps.list(), preferServer: maps.info().preferServer }));
  on('PUT', '/api/v1/web/maps', 'web', ({ body }) => {
    maps.setPrefer(body.preferServer);
    return { ok: true };
  });
  /** Add a map region from the web page or the app (a .mwm file from Plenty Maps or CoMaps). */
  on('PUT', '/api/v1/web/maps/([^/]+)', 'web-stream', ({ m, req, me, query, sha }) => maps.receive(req, decodeURIComponent(m[1]), sha, { version: query.get('version'), by: me.id, person: me.id, admin: true }));
  on('DELETE', '/api/v1/web/maps/([^/]+)', 'web', ({ m }) => {
    maps.remove(decodeURIComponent(m[1]));
    return { ok: true };
  });

  /**
   * What the web page calls a record (never what's inside it): a note by its name (without its folder or ".md"), a text
   * by who it's with, a Mail backup by its phone, Weather's by what they are (0.20.0).
   */
  const recordLabel = (coll, d) => {
    if (!d || typeof d !== 'object') return '';
    if (coll === 'mailsettings') return `Mail settings backup${typeof d.device === 'string' && d.device ? ` (${d.device.slice(0, 60)})` : ''}`;
    if (coll === 'budget') return budgetLabel(d);
    if (coll === 'pricetracker') return d.kind === 'settings' ? 'Price Tracker settings' : String(d.name ?? '').slice(0, 120);
    if (coll === 'settings') return `${d.app ? appNameOf(String(d.app)) : 'App'} settings`;
    if (coll === 'weather') return d.kind === 'places' ? `Weather places (${Array.isArray(d.places) ? d.places.length : 0})` : 'Weather settings';
    if (coll === 'notes' && d.kind !== 'folder') return noteLabel(d.title || d.path || d.name || '');
    if (coll === 'alarms') return String(d.label || d.name || d.zone || '').slice(0, 120) || clockLine(d);
    return (nameText(d.name) || String(d.title ?? d.path ?? d.label ?? d.list ?? d.number ?? '') ||
      (Array.isArray(d.addresses) ? d.addresses.filter((a) => typeof a === 'string').join(', ') : '')).slice(0, 120);
  };
  /** One of Clock's things in words: "Alarm · 6:30", "Timer · 5 min", "World clock", "Group", "Saved times". */
  const clockLine = (d) => {
    const two = (x) => String(x).padStart(2, '0');
    if (d.kind === 'alarm' || (d.kind == null && Number.isInteger(d.hour))) return `Alarm${Number.isInteger(d.hour) ? ` · ${d.hour}:${two(d.minute ?? 0)}` : ''}${d.on === false ? ' (off)' : ''}`;
    if (d.kind === 'timer') return `Timer${Number(d.seconds) ? ` · ${Math.round(Number(d.seconds) / 60)} min` : ''}`;
    if (d.kind === 'city') return `World clock${d.zone ? ` · ${String(d.zone).slice(0, 60)}` : ''}`;
    if (d.kind === 'group') return 'Alarm group';
    if (d.kind === 'laps') return `Saved times${Array.isArray(d.laps) ? ` · ${d.laps.length} lap${d.laps.length === 1 ? '' : 's'}` : ''}`;
    return 'Clock';
  };
  /** A short list of one kind of data for the web page (names and who has them, never the contents). */
  /**
   * Recently deleted (0.11.1): everything deleted in the last 30 days that the server kept a copy of, newest first,
   * with a name to know it by. Put back with POST /api/v1/web/deleted/restore { c, id }.
   */
  on('GET', '/api/v1/web/deleted', 'web', () => {
    const n = names();
    const phones = new Map(S.devices({ all: true }).map((d) => [prefixOf(d.id), d]));
    const byWho = (by) => {
      if (!by) return null;
      const d = S.device(by);
      // "Pixel 8 Pro (Plenty Talk)" (0.20.0: the app by its name)
      if (d) return `${d.name}${d.app ? ` (${appNameOf(d.app)})` : ''}`;
      return by === 'web' ? 'the web page' : by === 'ha' ? 'Home Assistant' : null;
    };
    const may = shownBy();
    const items = S.recentlyDeleted(now() - 30 * 86_400_000).map((r) => {
      const d = r.data;
      // 0.21.0: something private is put back without being named
      const open = may(r.coll, r);
      const label = open ? recordLabel(r.coll, d) : '';
      const ph = r.id[12] === '.' ? phones.get(r.id.slice(0, 13)) : null;
      return {
        c: r.coll, id: r.id, name: open ? label || '(no name)' : 'Private', hidden: !open, kind: COLLECTIONS[r.coll] ?? r.coll,
        owner: r.owner === HOUSEHOLD ? 'The household' : n[r.owner] ?? 'Someone',
        deleted: r.deleted, by: byWho(r.by), phone: ph?.name ?? null,
        // a copy an old install sent (replaced or off the server): putting it back can make a second one
        oldInstall: !!(ph && ph.removed),
      };
    });
    return { items, days: 30 };
  });
  on('POST', '/api/v1/web/deleted/restore', 'web', ({ body }) => {
    const c = String(body.c ?? '');
    const id = String(body.id ?? '');
    if (!isCollection(c) || !/^[A-Za-z0-9_.:-]{1,128}$/.test(id)) throw new HttpError(400, 'bad', 'That isn\'t something that was deleted.');
    const back = S.tx(() => S.putBack(c, id, 'web'));
    if (back === null) throw new HttpError(404, 'not-kept', 'There\'s no copy of that to put back (copies are kept for 30 days).');
    if (back.length) S.note('put-back', { c, id, with: back.length - 1 });
    return { ok: true, back };
  });

  on('GET', '/api/v1/web/list/([a-z]+)', 'web', ({ m }) => {
    const coll = m[1];
    if (!isCollection(coll)) throw new HttpError(404, 'not-found', 'There is no data of that kind.');
    const n = names();
    const label = (d) => recordLabel(coll, d);
    // which phone sent it (records a phone sends are named "<its device id, 12 characters>.<its own id>"), so two
    // things with one name (a "Local calendar" on each phone, or an old install's that hasn't come back yet) can be told apart
    const phones = new Map(S.devices({ all: true }).map((d) => [prefixOf(d.id), d]));
    const phoneOf = (id) => (id[12] === '.' ? phones.get(id.slice(0, 13)) : null);
    // Notes' templates are their owner's own tools, not notes: left out (counted); Clock's settings records too (0.20.0)
    const all = S.allVisible('*', coll);
    // Budget's entries, plans, receipts and categories are money details: counted, never listed (0.20.3)
    const hidden = (r) => (coll === 'notes' && r.data.kind === 'template') || (coll === 'alarms' && r.data.kind === 'settings') || (coll === 'budget' && ['txn', 'plan', 'receipt', 'category'].includes(r.data._kind));
    const feeds = LINKABLE.has(coll) ? new Map(S.db.prepare('SELECT id, made, used, expires, mode, off FROM feeds WHERE coll = ?').all(coll).filter((f) => !f.expires || f.expires > now()).map((f) => [f.id, f])) : null;
    const may = shownBy();
    const items = all.filter((r) => !hidden(r) && may(coll, r)).map((r) => {
      const s = parseShare(r.share);
      const ph = phoneOf(r.id);
      return {
        id: r.id,
        phone: ph ? ph.name : null,
        // from an install that was replaced (reinstalled, the new app ID) or a phone that's off the server
        phoneGone: ph ? (ph.replaced_by ? 'replaced' : ph.removed ? 'removed' : null) : null,
        label: label(r.data),
        group: String(r.data.list ?? r.data.calendar ?? (r.data.path ? String(r.data.path).split('/').slice(0, -1).join('/') : '') ?? '').slice(0, 120),
        color: typeof r.data.color === 'string' && /^#[0-9a-f]{6}$/i.test(r.data.color) ? r.data.color : null,
        kind: r.data.kind ?? null,
        refresh: r.data.kind === 'link' ? (r.data.refresh ?? 'daily') : undefined,
        locked: !!r.data.locked,
        owner: ownerName(r.owner, n),
        ownerId: r.owner,
        household: r.owner === HOUSEHOLD,
        share: shareLabel(r.owner, r.share, n),
        shareRaw: r.share,
        view: s.view,
        updated: r.updated,
        // a plant: its scientific name under its name; a plant home: where it is and how many spots
        ...(coll === 'plants' ? { sub: String(r.data.scientific ?? '').slice(0, 120), status: String(r.data.status ?? '').slice(0, 30) } : {}),
        ...(coll === 'planthomes' ? { sub: [String(r.data.place ?? '').slice(0, 120), Array.isArray(r.data.spots) && r.data.spots.length ? `${r.data.spots.length} spot${r.data.spots.length === 1 ? '' : 's'}` : ''].filter(Boolean).join(' · ') } : {}),
        // 0.20.0 ------------------------------------------------------------------------------------------------
        // a note's photos and files, by name (each downloadable from the web page as an attachment); a locked note's
        // files are sealed on the phone, so they're listed as locked, with nothing to download
        ...(coll === 'notes' ? { files: Array.isArray(r.data.files) ? r.data.files.filter((f) => f && typeof f === 'object').slice(0, 200).map((f) => ({
          name: String(f.name ?? 'file').slice(0, 120), hash: typeof f.hash === 'string' && /^[A-Za-z0-9_-]{43}$/.test(f.hash) && !r.data.locked ? f.hash : null,
          size: Number(f.size) || 0, type: String(f.type ?? '').slice(0, 60) })) : [] } : {}),
        // a recording: what it is, how long, whether it has a transcript (never where it was made)
        ...(coll === 'recordings' ? { sub: String(r.data.note ?? r.data.description ?? '').slice(0, 200), format: String(r.data.format ?? r.data.ext ?? '').slice(0, 10),
          seconds: Number(r.data.seconds) || null, hasTranscript: Array.isArray(r.data.transcript) && r.data.transcript.length > 0, markers: Array.isArray(r.data.markers) ? r.data.markers.length : 0 } : {}),
        // Clock: what kind of thing, and its time (settings records aren't listed)
        ...(coll === 'alarms' ? { sub: clockLine(r.data) } : {}),
        // a settings record: the app it's from ("Plenty Gallery")
        ...(coll === 'settings' && r.data.app ? { sub: appNameOf(String(r.data.app)) } : {}),
        // To Do: a shopping list (marked shopping: true, or Plenty Recipes' shopping items), and whether a to-do is done
        ...(coll === 'todo' ? { shopping: r.data.shopping === true || /\.shop[0-9a-f]{16}$/.test(r.id), done: !!r.data.done, listId: typeof r.data.listId === 'string' ? r.data.listId : null } : {}),
        // a recipe: its nutrition per serve, when Plenty Recipes worked it out
        ...(coll === 'recipes' && r.data.nutrition && typeof r.data.nutrition === 'object' ? { nutrition: Object.fromEntries(Object.entries(r.data.nutrition).filter(([, v]) => typeof v === 'string' || typeof v === 'number').slice(0, 12).map(([k, v]) => [String(k).slice(0, 30), String(v).slice(0, 30)])) } : {}),
        // a calendar: its view-only link, if it has one (when it was made, last used, when it stops)
        ...(feeds ? { feed: feeds.has(r.id) ? { made: feeds.get(r.id).made, used: feeds.get(r.id).used ?? null, expires: feeds.get(r.id).expires ?? null, mode: feeds.get(r.id).mode === 'write' ? 'write' : 'read', on: !feeds.get(r.id).off } : null } : {}),
        // 0.21.0: a family contact's numbers and emails (it's for everyone)
        ...(coll === 'contacts' ? { phones: textsOf(r.data.phones, 'number').slice(0, 10), emails: textsOf(r.data.emails, 'address').slice(0, 10) } : {}),
        // a warranty: where it's from, when it ends, how many files and open claims (never what's in them)
        ...(coll === 'warranties' ? {
          vendor: String(r.data.vendor ?? '').slice(0, 120),
          ends: typeof r.data.expires === 'string' && /^(\d{4}-\d{2}-\d{2}|lifetime)$/.test(r.data.expires) ? r.data.expires : '',
          archived: !!r.data.archived,
          files: Array.isArray(r.data.files) ? r.data.files.length : 0,
          openClaims: Array.isArray(r.data.claims) ? r.data.claims.filter((c) => c && (c.status === 'Submitted' || c.status === 'In Progress')).length : 0,
        } : {}),
      };
    });
    return { items, private: all.filter((r) => !hidden(r) && !may(coll, r)).length, ...(coll === 'notes' ? { templates: all.filter((r) => r.data.kind === 'template').length } : {}), ...(coll === 'budget' ? { entries: all.filter(hidden).length } : {}) };
  });

  // ---------------------------------------------------------------- view-only calendar links
  /** Plenty Calendar's repeats (Fossify's interval in seconds, limit as a time or a count) as an iCalendar RRULE. */
  const rruleOf = (e) => {
    if (typeof e.rrule === 'string') return e.rrule;
    const iv = Number(e.repeatInterval ?? 0);
    if (!iv) return null;
    const day = 86400;
    let freq;
    let n;
    if (iv % (365 * day) === 0) [freq, n] = ['YEARLY', iv / (365 * day)];
    else if (iv % (30 * day) === 0) [freq, n] = ['MONTHLY', iv / (30 * day)];
    else if (iv % (7 * day) === 0) [freq, n] = ['WEEKLY', iv / (7 * day)];
    else if (iv % day === 0) [freq, n] = ['DAILY', iv / day];
    else return null;
    let r = `FREQ=${freq}${n > 1 ? `;INTERVAL=${n}` : ''}`;
    const lim = Number(e.repeatLimit ?? 0);
    if (lim > 0) r += `;UNTIL=${new Date(lim * 1000).toISOString().replace(/[-:]/g, '').replace(/\.\d{3}/, '')}`;
    else if (lim < 0) r += `;COUNT=${-lim}`;
    return r;
  };
  /** The address people outside the house use, for a link to work anywhere ("away"), else the home one. */
  const publicBase = () => {
    const a = addresses();
    const pick = a.away || a.home;
    if (!pick) return null;
    return /^https?:\/\//.test(pick) ? pick.replace(/\/+$/, '') : `${a.away ? 'https' : 'http'}://${pick}`;
  };
  const feedOut = (token) => {
    const b = publicBase();
    const url = b ? `${b}/api/v1/feed/${token}.ics` : null;
    return { token, url, webcal: url ? url.replace(/^https?:/, 'webcal:') : null, outside: !!addresses().away };
  };
  /** A calendar's view-only link: made (or the one it has) by its owner. */
  const feedOwner = (person, id) => {
    const r = S.getRecord('calendars', id);
    if (!r || r.deleted) throw new HttpError(404, 'not-found', "That calendar isn't on the server. Sync it first.");
    if (!S.owns(person, r.owner)) throw new HttpError(403, 'not-owner', 'Only whoever owns a calendar can make a link to it.');
    return r;
  };
  /** How long a new link works (0.20.0): expiresDays 1, 7, 30, 90 or 365, or never (left out, null or 0). */
  const FEED_DAYS = [1, 7, 30, 90, 365];
  const feedExpiry = (days) => {
    if (days == null || days === 0 || days === '') return null;
    if (!FEED_DAYS.includes(Number(days))) throw new HttpError(400, 'expiresDays', 'Pick 1, 7, 30, 90 or 365 days, or never.');
    return now() + Number(days) * 86_400_000;
  };
  /** Make (or renew) a calendar's link: [person] owns it (an admin, for the household's). */
  const makeFeed = (person, id, body) => {
    const r = feedOwner(person, id);
    // an admin can turn this off for someone (0.20.0); the household's calendars are the admins' to share
    if (r.owner !== HOUSEHOLD && !S.feedsAllowed(person)) throw new HttpError(403, 'share-links-off', 'An admin has turned off sharing calendar links for you.');
    const expires = feedExpiry(body?.expiresDays);
    // a new link (or a new end date): the old one stops working
    if (body?.renew || (body?.expiresDays !== undefined && S.feedOf('calendars', id))) S.dropFeed('calendars', id);
    const token = S.feedFor('calendars', id, r.owner, expires);
    S.setFeed('calendars', id, { off: false });
    S.note(body?.renew ? 'feed-renewed' : 'feed-made', { calendar: id, by: person, expires });
    return { ...feedOut(token), expires };
  };
  const feedNow = (id) => {
    const f = S.feedOf('calendars', id);
    return f && !f.off ? { ...feedOut(f.token), made: f.made, used: f.used ?? null, expires: f.expires ?? null } : { token: null };
  };
  on('GET', '/api/v1/feeds/calendars/([A-Za-z0-9_.:-]{1,128})', 'phone', ({ dev, m }) => {
    feedOwner(dev.person, m[1]);
    return feedNow(m[1]);
  });
  on('POST', '/api/v1/feeds/calendars/([A-Za-z0-9_.:-]{1,128})', 'phone', ({ dev, m, body }) => makeFeed(dev.person, m[1], body));
  on('DELETE', '/api/v1/feeds/calendars/([A-Za-z0-9_.:-]{1,128})', 'phone', ({ dev, m }) => {
    feedOwner(dev.person, m[1]);
    return { ok: S.dropFeed('calendars', m[1]) };
  });
  // the web page: the household's calendars' links (made, renewed, given an end, turned off by an admin)
  const householdCal = (id) => {
    const r = S.getRecord('calendars', id);
    if (!r || r.deleted || r.owner !== HOUSEHOLD) throw new HttpError(404, 'not-found', "That isn't one of the household's calendars.");
    return r;
  };
  on('GET', '/api/v1/web/feeds/calendars/([A-Za-z0-9_.:-]{1,128})', 'web', ({ m }) => {
    householdCal(m[1]);
    return feedNow(m[1]);
  });
  on('POST', '/api/v1/web/feeds/calendars/([A-Za-z0-9_.:-]{1,128})', 'web', ({ m, me, body }) => {
    householdCal(m[1]);
    return makeFeed(me.id, m[1], body);
  });
  on('DELETE', '/api/v1/web/feeds/calendars/([A-Za-z0-9_.:-]{1,128})', 'web', ({ m, me }) => {
    householdCal(m[1]);
    S.note('feed-off', { calendar: m[1], by: me.id });
    return { ok: S.dropFeed('calendars', m[1]) };
  });
  /** The link itself: anyone with it can see the calendar (only see), in any calendar app. */
  on('GET', '/api/v1/feed/([A-Za-z0-9_-]{32})\\.ics', 'open', ({ m }) => {
    const f = S.feed(m[1]);
    const cal = f ? S.getRecord(f.coll, f.id) : null;
    if (!f || !cal || cal.deleted || (f.owner !== HOUSEHOLD && !S.feedsAllowed(f.owner))) throw new HttpError(404, 'not-found', 'This calendar link has been turned off.');
    const name = S.readData(cal)?.name ?? 'Calendar';
    // only events that are in it, put there by someone who may (its owner, or someone it's shared with "can edit"):
    // the link goes to people outside the house (0.20.0)
    const rows = S.allVisible('*', 'events')
      .filter((e) => e.data.calendar === f.id && (e.owner === cal.owner || S.canEdit(e.owner, cal.owner, cal.share)) && parentRef('events', e.data)?.[1] === f.id)
      .map((e) => ({ id: e.id, data: { ...e.data, rrule: rruleOf(e.data) } }));
    return { $file: ics(rows, name).bytes, type: 'text/calendar; charset=utf-8' };
  });

  // ---------------------------------------------------------------- 0.21.0: public links
  const pub = makePublicLinks(S, { now, rruleOf, appOn: (coll) => !apps || !!apps.isOn(coll === 'calendars' ? 'calendar' : coll) });
  const linkOut = (coll, id) => {
    const f = S.feedOf(coll, id);
    if (!f) return { link: null };
    const b = publicBase();
    return { link: { url: b ? `${b}/link#${f.token}` : null, subscribe: coll === 'calendars' && b ? `${b}/api/v1/feed/${f.token}.ics` : null, mode: f.mode, on: !f.off, made: f.made, used: f.used ?? null, expires: f.expires, outside: !!addresses().away } };
  };
  const linkable = (coll, id, person) => {
    const r = LINKABLE.has(coll) ? S.getRecord(coll, id) : null;
    const d = r && !r.deleted ? S.readData(r) : null;
    const problem = pub.problemOf(coll, d);
    if (problem === 'locked') throw new HttpError(409, 'locked', 'That note is locked, so it can\'t have a public link.');
    if (problem) throw new HttpError(404, 'not-found', "That isn't on this server, or can't have a public link.");
    if (!S.owns(person, r.owner)) throw new HttpError(403, 'not-owner', 'Only whoever owns that can give it a public link.');
    if (r.owner !== HOUSEHOLD && !S.feedsAllowed(person)) throw new HttpError(403, 'share-links-off', 'An admin has turned off sharing links for you.');
    return { r, d };
  };
  /** Make a link, or change it: { on, mode: read|write, expiresDays, renew }. */
  const putLink = (coll, id, person, body) => {
    const { r, d } = linkable(coll, id, person);
    const mode = body.mode === undefined ? undefined : body.mode === 'write' ? 'write' : body.mode === 'read' ? 'read' : null;
    if (mode === null) throw new HttpError(400, 'mode', 'Pick read only, or read and write.');
    if (mode === 'write' && pub.fixed(coll, d)) throw new HttpError(409, 'mode', 'That calendar comes from somewhere else, so its link can only be for reading.');
    const expires = body.expiresDays === undefined ? undefined : feedExpiry(body.expiresDays);
    const had = S.feedOf(coll, id);
    if (body.renew === true && had) S.dropFeed(coll, id);
    S.feedFor(coll, id, r.owner, expires ?? (body.renew ? had?.expires : null) ?? null);
    S.setFeed(coll, id, { mode: mode ?? had?.mode ?? 'read', off: body.on === undefined ? (had && !body.renew ? had.off : false) : !body.on, ...(expires !== undefined ? { expires } : {}) });
    S.note(had && !body.renew ? 'public-link-changed' : 'public-link-made', { coll, id, by: person, mode: S.feedOf(coll, id).mode, on: !S.feedOf(coll, id).off });
    return linkOut(coll, id);
  };
  const LINK_PATH = '/(calendars|notes|todo)/([A-Za-z0-9_.:-]{1,128})';
  on('GET', `/api/v1/web/public${LINK_PATH}`, 'web', ({ m, me }) => {
    linkable(m[1], m[2], me.id);
    return linkOut(m[1], m[2]);
  });
  on('PUT', `/api/v1/web/public${LINK_PATH}`, 'web', ({ m, me, body }) => putLink(m[1], m[2], me.id, body));
  /** Any admin may turn off any link, whoever made it. */
  on('DELETE', `/api/v1/web/public${LINK_PATH}`, 'web', ({ m, me }) => {
    S.note('public-link-off', { coll: m[1], id: m[2], by: me.id });
    return { ok: S.dropFeed(m[1], m[2]) };
  });
  on('GET', `/api/v1/public-links${LINK_PATH}`, 'phone', ({ m, dev }) => {
    linkable(m[1], m[2], dev.person);
    return linkOut(m[1], m[2]);
  });
  on('PUT', `/api/v1/public-links${LINK_PATH}`, 'phone', ({ m, dev, body }) => putLink(m[1], m[2], dev.person, body));
  on('DELETE', `/api/v1/public-links${LINK_PATH}`, 'phone', ({ m, dev }) => {
    linkable(m[1], m[2], dev.person);
    S.note('public-link-off', { coll: m[1], id: m[2], by: dev.person });
    return { ok: S.dropFeed(m[1], m[2]) };
  });
  // ---- what anyone with a link reaches. Wrong tokens, reading and changing are each limited by address; changing by link too.
  const hits = new Map();
  const limit = (what, ip, max, ms) => {
    const k = `${what}\n${ip}`;
    const t = now();
    const h = hits.get(k);
    if (!h || t - h.since > ms) hits.set(k, { n: 1, since: t });
    else if (++h.n > max) throw new HttpError(429, 'slow', 'Too many requests. Wait a few minutes and try again.');
    if (hits.size > 20_000) for (const [x, v] of hits) if (t - v.since > 3600_000) hits.delete(x);
  };
  const tokenOf = (req, ip) => {
    limit('public', ip, 240, 600_000);
    const t = String(req.headers['x-plenty-link'] ?? '');
    const bad = hits.get(`public-bad\n${ip}`);
    if (bad && bad.n > 20 && now() - bad.since < 600_000) throw new HttpError(429, 'slow', 'Too many wrong links. Wait a few minutes and try again.');
    try {
      pub.openLink(t);
    } catch (e) {
      limit('public-bad', ip, 1000, 600_000);
      throw e;
    }
    return t;
  };
  on('GET', '/api/v1/public', 'open', ({ req, ip, query }) => pub.read(tokenOf(req, ip), { from: query.get('from'), to: query.get('to') }));
  on('POST', '/api/v1/public', 'open', ({ req, ip, body }) => {
    sameOrigin(req);
    const t = tokenOf(req, ip);
    limit('public-write', ip, 60, 600_000);
    limit('public-write-link', b64u(sha256(t)), 200, 3600_000);
    if (body.op !== 'remove') diskRoom();
    return pub.change(t, body);
  });

  /** 0.21.0: the shared calendars' events between two times, for the month view. Never a private calendar's. */
  on('GET', '/api/v1/web/calendar', 'web', ({ query }) => {
    const [from, to] = pub.windowOf(query.get('from'), query.get('to'));
    const may = shownBy();
    return { events: S.allVisible('*', 'calendars').filter((c) => may('calendars', c)).flatMap((c) => pub.eventsOf(S.getRecord('calendars', c.id), from, to, { calendar: String(c.data.name ?? '').slice(0, 120), color: /^#[0-9a-f]{6}$/i.test(c.data.color ?? '') ? c.data.color : '#16804A' })).sort((a, b) => a.start - b.start) };
  });

  /** 0.21.0: an admin adds, changes or removes an event or to-do in one of the household's own calendars or lists. */
  on('POST', '/api/v1/web/inside/(calendars|todo)/([A-Za-z0-9_.:-]{1,128})', 'web', ({ m, body }) => {
    const r = itemOf(m[1], m[2]);
    if (pub.problemOf(m[1], S.readData(r))) throw new HttpError(404, 'not-found', "That isn't a calendar or a list.");
    return pub.adminChange(m[1], r, body);
  });

  // ---------------------------------------------------------------- 0.21.0: Restock (restock.mjs)
  // 0.22.0: a Restock that joined here goes from the Restock inside when its phone leaves or is removed (what it shared stays)
  S.onDeviceRemoved?.((d) => {
    if (!d || entryFor(d.app)?.key !== 'restock' || !restock?.running()) return;
    restock.dropPhonesOf(d.id).then((n) => n && S.note('restock-phone-gone', { device: d.id }), (e) => log("plenty-connect: Restock's phone didn't go", e));
  });
  const restockOn = () => {
    if (!restock) throw new HttpError(501, 'restock', "This copy of the server doesn't have Restock in it.");
    return restock;
  };
  on('GET', '/api/v1/web/restock', 'web', () => restockOn().view());
  /**
   * Everything else the Restock server's own web page does, passed on to it for an admin signed in here: only what's on
   * this list. Deleting data, removing a phone, the recovery key, backups and importing ask for the admin's passphrase
   * again (connectPass), as the Restock server's page does.
   */
  const RESTOCK_API = new RegExp('^(GET (phones|backupkey|settings|activity|logs|recovery|homeassistant|server/log|data/(summary|autodelete|export|export/(prices|ticked)))'
    + '|POST (phones|addresses/test|recovery|homeassistant/(test|sync)|data/(delete|delete-everything|resend|recount|import/(check|start|chunk|finish)))'
    + '|PUT (backupkey|settings|homeassistant|data/autodelete)|(PATCH|DELETE) phones/[A-Za-z0-9_-]{1,64})$');
  const RISKY = /^(DELETE phones|POST (data\/(delete|delete-everything|import\/start))$|PUT (backupkey|data\/autodelete)$)/;
  const passAgain = (me, dev, body, ip, home) => {
    // an admin's own phone, signing every request, or an admin with no passphrase (who signed in with their phone)
    const stored = S.passOf(me.id);
    if (dev || !stored) return;
    slowDown(ip, { home, account: me.name });
    if (checkPassphrase(body.connectPass, stored)) return;
    if (body.connectPass) failed(ip, { home, account: me.name });
    throw new HttpError(403, 'connectPass', body.connectPass ? "That isn't your Plenty Connect passphrase." : 'Type your Plenty Connect passphrase to do that.');
  };
  for (const method of ['GET', 'POST', 'PUT', 'PATCH', 'DELETE']) {
    on(method, '/api/v1/web/restock/api/([a-z/-]+|phones/[A-Za-z0-9_-]{1,64})', 'web', async ({ m, query, body, me, dev, ip, home }) => {
      const what = `${method} ${m[1]}`;
      if (!RESTOCK_API.test(what)) throw new HttpError(404, 'not-found', 'Nothing here.');
      const risky = (RISKY.test(what) && !(m[1] === 'data/delete' && body.dryRun === true)) || (what === 'POST recovery' && body.confirm !== undefined);
      if (risky) passAgain(me, dev, body, ip, home);
      // 0.22.0: tying a Restock phone to a device (connect) is only for the codes the join makes, never from the web page
      const { connectPass, connect: _connect, ...rest } = body;
      if (risky) rest.confirm = {};
      if (what === 'POST phones') {
        const a = addresses();
        if (!a.home && !a.away) throw new HttpError(409, 'address', "Add the server's address in Settings first, so the phone can find it.");
        await restockOn().syncAddresses();
      }
      const q = query.toString();
      const out = await restockOn().call(method, `/api/v3/${m[1]}${q ? `?${q}` : ''}`, method === 'GET' ? null : rest, me.id);
      if (method !== 'GET' && !/^(addresses|homeassistant|data\/import)/.test(m[1])) S.note('restock', { what, by: me.id });
      // a new, empty household straight away (everything deleted): phones are added again
      if (what === 'POST data/delete-everything') await restockOn().apply();
      return out;
    });
  }
  /** Restock's own passphrase (its admin phones and phone backups use it): made and changed here, sealed in the browser. */
  on('POST', '/api/v1/web/restock/passphrase', 'web', async ({ body, me, dev, ip, home }) => {
    slowDown(ip, { home });
    if (body.reset === true && body.check !== true) passAgain(me, dev, body, ip, home);
    const out = await restockOn().passphrase(body).catch((e) => {
      if (e.code === 'current') failed(ip, { home });
      throw e;
    });
    if (body.salt) S.note('restock-passphrase', { by: me.id, ...(body.reset === true ? { reset: true } : {}) });
    return out;
  });
  /** A phone's locked backup (opened in the browser with Restock's passphrase: the server can't read it). */
  on('POST', '/api/v1/web/restock/phone-backup/([A-Za-z0-9_-]{1,64})', 'web', async ({ m, body, me, dev, ip, home }) => {
    passAgain(me, dev, body, ip, home);
    S.note('restock-phone-backup', { by: me.id });
    return { $file: await restockOn().phoneBackup(m[1]), type: 'application/octet-stream', name: 'restock-phone.bin' };
  });
  /** Everything Restock keeps, in one file locked with a passphrase of its own (the same file a Restock server makes). */
  on('POST', '/api/v1/web/restock/backup', 'web', async ({ body, me, dev, ip, home, res }) => {
    passAgain(me, dev, body, ip, home);
    const stream = await restockOn().backupFile(String(body.passphrase ?? ''));
    S.note('restock-backup', { by: me.id });
    res.writeHead(200, { 'Content-Type': 'application/octet-stream', 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff', 'Content-Disposition': `attachment; filename="restock-server-${new Date(now()).toISOString().slice(0, 10)}.rsb"` });
    stream.on('error', () => res.destroy());
    stream.pipe(res);
    return { $handled: true };
  });
  /** Moving in from a Restock server: its backup file, then that backup's passphrase. */
  on('PUT', '/api/v1/web/restock/move', 'web-stream', ({ req }) => {
    diskRoom(Number(req.headers['content-length']) || 0);
    return restockOn().receive(req);
  });
  on('POST', '/api/v1/web/restock/move', 'web', async ({ body, me, dev, ip, home }) => {
    passAgain(me, dev, body, ip, home);
    if (!apps.isOn('restock')) apps.set('restock', true);
    const out = await restockOn().finishMove(body.passphrase);
    S.note('restock-moved-in', { by: me.id, phones: out.phones });
    return out;
  });
  on('POST', '/api/v1/web/restock/put-back', 'web', async ({ body, me, dev, ip, home }) => {
    passAgain(me, dev, body, ip, home);
    const out = await restockOn().putBack(String(body.date ?? ''));
    S.note('restock-put-back', { by: me.id, date: body.date });
    return out;
  });

  // ---------------------------------------------------------------- updating the server (the updater container)
  let latestCache = { at: 0, version: null };
  const latest = async () => {
    if (now() - latestCache.at < 60 * 60 * 1000 && latestCache.version) return latestCache.version;
    try {
      const r = await fetch('https://api.github.com/repos/plentysoftware/plenty-connect/releases/latest', { headers: { Accept: 'application/vnd.github+json', 'User-Agent': 'plenty-connect' }, signal: AbortSignal.timeout(6000) });
      if (r.ok) latestCache = { at: now(), version: String((await r.json()).tag_name ?? '').replace(/^v/, '') || null };
    } catch {
      // offline: no answer, try again next time
    }
    return latestCache.version;
  };
  const newer = (a, b) => {
    const x = String(a ?? '').split('.').map(Number);
    const y = String(b ?? '').split('.').map(Number);
    for (let i = 0; i < 3; i++) if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0);
    return false;
  };
  on('GET', '/api/v1/web/update', 'web', async () => {
    const v = await latest();
    return { version: VERSION, latest: v, available: !!v && newer(v, VERSION), canUpdate: !!updater?.ready, how: updater?.ready ? null : updater?.weak ? 'PLENTY_UPDATE_TOKEN is too short or still the example from the compose file. Make a long random one (openssl rand -hex 24), put it on both containers, and restart.' : 'Add the updater to the stack (see the README) to update from here.' };
  });
  on('POST', '/api/v1/web/update', 'web', async ({ me }) => {
    if (!updater?.ready) throw new HttpError(409, 'no-updater', 'The updater isn\'t set up. Add it to the stack (see the README), then this button updates the server.');
    S.note('update', { by: me?.id ?? null, from: VERSION });
    await updater.start();
    return { started: true, version: VERSION };
  });

  /** Download one kind of data: everything on the server, or one person's. */
  const gbOf = (n) => `${Math.round((n / 1024 ** 3) * 10) / 10} GB`;
  /** The rows of one kind of data in a download: everyone's, or one person's own. */
  const rowsFor = (coll, person) => {
    const rows = coll === 'music' ? [] : S.allVisible(person === '*' ? '*' : person, coll).filter((r) => person === '*' || r.owner === person);
    // Budget's ids are kept with the person's id in front: a download has the ids Budget uses (0.20.3)
    if (coll === 'budget') return rows.map((r) => ({ ...r, id: budgetAppId(r.id) }));
    // where a recording was made stays out of everything but a person's own download (0.20.0)
    if (coll === 'recordings') return rows.map((r) => (person !== '*' && r.owner === person ? r : { ...r, data: dataFor('*', coll, r.owner, r.data, true) }));
    return rows;
  };
  /** How big a download of these rows would be (their data, and every file they use once). */
  const sizeOf = (coll, rows, hashes = new Set()) => {
    if (!FILE_COLLS.has(coll)) return 0;
    let total = 0;
    for (const r of rows) {
      total += Buffer.byteLength(JSON.stringify(r.data));
      for (const h of fileHashesIn(r.data)) if (!hashes.has(h)) {
        hashes.add(h);
        total += S.fileInfo(h)?.size ?? 0;
      }
    }
    return total;
  };
  const tooBig = (total, password) => {
    // built in memory (and no zip over 4 GB), so one that's too big to make is refused before it's made: PLENTY_DOWNLOAD_MAX_GB
    if ((password ? total * 2 : total) > Math.min(downloadMax, 4 * 1024 ** 3 - 1)) {
      throw new HttpError(413, 'too-big', `That download would be ${gbOf(total)}, more than the server makes in one go (${gbOf(downloadMax)}). Download one person's at a time, or ask whoever runs the server to raise PLENTY_DOWNLOAD_MAX_GB.`);
    }
  };
  const build = (coll, person, rows) => (coll === 'music'
    ? { bytes: Buffer.from(JSON.stringify(music?.personData?.(person) ?? {}, null, 2)), type: 'application/json', ext: 'json' }
    : toDownload(coll, rows, (h) => S.getFile(h), (o) => ownerName(o), { single: person !== '*' }));
  const download = (coll, person, password, me) => {
    if (coll !== 'all' && ((!isCollection(coll) && coll !== 'music') || NO_DOWNLOAD.has(coll))) throw new HttpError(404, 'not-found', 'There is no data of that kind to download.');
    if (person !== '*' && !S.person(person)) throw new HttpError(404, 'not-found', "That person isn't on this server.");
    const day = new Date(now()).toISOString().slice(0, 10);
    let out;
    if (coll === 'all') {
      // 0.20.0: every kind in one .zip (each kind's own file inside it)
      const kinds = [...Object.keys(COLLECTIONS).filter((c) => !NO_DOWNLOAD.has(c)), 'music'];
      const rows = Object.fromEntries(kinds.map((c) => [c, rowsFor(c, person)]));
      const hashes = new Set();
      tooBig(kinds.reduce((n, c) => n + sizeOf(c, rows[c], hashes), 0), password);
      const files = [];
      for (const c of kinds) {
        if (c !== 'music' && !rows[c].length) continue;
        const one = build(c, person, rows[c]);
        files.push({ name: `plenty-${c}.${one.ext}`, bytes: one.bytes });
      }
      out = { bytes: zip(files), type: 'application/zip', ext: 'zip' };
    } else {
      const rows = rowsFor(coll, person);
      tooBig(sizeOf(coll, rows), password);
      out = build(coll, person, rows);
    }
    const name = `plenty-${coll === 'all' ? 'everything' : coll}-${day}.${out.ext}`;
    S.note('downloaded', { coll, person, by: me?.id ?? null, password: !!password });
    if (!password) return { $file: out.bytes, type: out.type, name };
    // with a password: the same file inside a .zip encrypted with AES-256 (a .zip already: its files encrypted instead)
    const files = out.ext === 'zip' ? unzipStored(out.bytes) : [{ name, bytes: out.bytes }];
    return { $file: zip(files, { password }), type: 'application/zip', name: out.ext === 'zip' ? name : `${name}.zip` };
  };
  on('GET', '/api/v1/web/download/([a-z]+)', 'web', ({ m, query, me }) => download(m[1], query.get('person') || '*', null, me));
  /** The same, with a password (sent in the body, so it isn't in the address or the server's log). */
  on('POST', '/api/v1/web/download/([a-z]+)', 'web', ({ m, body, me }) => {
    const password = body.password == null || body.password === '' ? null : String(body.password);
    if (password != null && password.length < 8) throw new HttpError(400, 'password', 'Use at least 8 characters for the password.');
    if (password != null && password.length > 200) throw new HttpError(400, 'password', 'Keep the password under 200 characters.');
    return download(m[1], String(body.person ?? '*') || '*', password, me);
  });

  // ---------------------------------------------------------------- 0.22.0: your own, from the Plenty Connect app
  // Anyone on the server (not only admins) sees what they deleted in the last 30 days and puts it back, and downloads
  // their own things. Only what they own: never the household's or anyone else's.
  on('GET', '/api/v1/mine/deleted', 'phone', ({ dev }) => {
    const items = S.recentlyDeleted(now() - 30 * 86_400_000).filter((r) => r.owner === dev.person).map((r) => {
      // their own things, on their own phone: named, but never a locked note's or a settings backup's name
      const open = !['mailsettings', 'settings'].includes(r.coll) && r.data?.locked !== true;
      return { c: r.coll, id: r.id, name: open ? recordLabel(r.coll, r.data) || '(no name)' : 'Private', hidden: !open, kind: COLLECTIONS[r.coll] ?? r.coll, deleted: r.deleted };
    });
    return { items, days: 30 };
  });
  on('POST', '/api/v1/mine/deleted/restore', 'phone', ({ dev, body }) => {
    const c = String(body.c ?? '');
    const id = String(body.id ?? '');
    if (!isCollection(c) || !/^[A-Za-z0-9_.:-]{1,128}$/.test(id)) throw new HttpError(400, 'bad', "That isn't something that was deleted.");
    const r = S.getRecord(c, id);
    if (!r || r.owner !== dev.person) throw new HttpError(404, 'not-kept', "There's no copy of that to put back (copies are kept for 30 days).");
    const back = S.tx(() => S.putBack(c, id, dev.id));
    if (back === null) throw new HttpError(404, 'not-kept', "There's no copy of that to put back (copies are kept for 30 days).");
    if (back.length) S.note('put-back', { c, id, with: back.length - 1, by: dev.id });
    return { ok: true, back };
  });
  on('GET', '/api/v1/mine/download/([a-z]+)', 'phone', ({ m, dev }) => download(m[1], dev.person, null, { id: dev.person }));
  /** Your own things, everything in one .zip or one kind, with an optional password (in the body). */
  on('POST', '/api/v1/mine/download/([a-z]+)', 'phone', ({ m, dev, body }) => {
    const password = body.password == null || body.password === '' ? null : String(body.password);
    if (password != null && password.length < 8) throw new HttpError(400, 'password', 'Use at least 8 characters for the password.');
    if (password != null && password.length > 200) throw new HttpError(400, 'password', 'Keep the password under 200 characters.');
    return download(m[1], dev.person, password, { id: dev.person });
  });

  /** What a phone may use even when its app is turned off. */
  const ALWAYS_OPEN = /^\/api\/v1\/(hello|leave|join-codes|two-step|qr|people|move|mine)(\/|$)/;

  // ---------------------------------------------------------------- dispatch
  handle.startRecovery = () => two.startRecovery();
  return handle;
  async function handle(req, res, url, readBody, { boxed = false, boxHeader = null, requireBox = false } = {}) {
    const route = routes.find((r) => r.method === req.method && r.re.test(url.pathname));
    if (!route) {
      const known = routes.some((r) => r.re.test(url.pathname));
      throw new HttpError(known ? 405 : 404, known ? 'method' : 'not-found', known ? 'Not allowed.' : 'Nothing here.');
    }
    const m = route.re.exec(url.pathname);
    const ip = clientIp(req);
    const streaming = route.kind.endsWith('-stream');
    const raw = streaming ? Buffer.alloc(0) : await readBody(route.kind === 'phone-raw' ? 50 * 1024 * 1024 : 8 * 1024 * 1024);
    let body = {};
    if (route.kind !== 'phone-raw' && !streaming && raw.length) {
      let bad = false;
      try {
        // a key like "__proto__" could change how the server's own objects behave: refused wherever JSON comes in (0.20.0)
        body = JSON.parse(raw.toString('utf8'), (k, v) => {
          if (BAD_KEYS.has(k)) bad = true;
          return v;
        });
      } catch {
        throw new HttpError(400, 'json', "That isn't valid JSON.");
      }
      if (bad) throw new HttpError(400, 'json', 'That has a name in it the server never takes (__proto__, constructor or prototype).');
      if (body === null || typeof body !== 'object') body = {};
    }
    if (streaming && boxed) throw new HttpError(400, 'box', 'Send big files without the encrypted link: they are checked by their sha256.');
    const ctx = { req, res, m, body, raw, query: url.searchParams, ip, boxed, requireBox, home: atHome(req, ip) };
    if (route.kind.startsWith('phone')) {
      if (!S.house()) throw new HttpError(409, 'not-set-up', 'This server isn\'t set up yet.');
      if (streaming) {
        ctx.sha = String(req.headers['x-content-sha256'] ?? '');
        if (!/^[A-Za-z0-9_-]{43}$/.test(ctx.sha)) throw new HttpError(400, 'checksum', 'Send the file\'s sha256 in X-Content-SHA256.');
      }
      // 'phone-out' routes stream a file back as it is (a map region, a parcel already sealed on the phone), never
      // boxed, so the phone may ask for them without the encrypted link. The request is still signed.
      if (requireBox && !boxed && !streaming && route.kind !== 'phone-out') throw new HttpError(400, 'box', NEED_BOX);
      ctx.dev = phoneAuth(req, url.pathname + url.search, raw, streaming ? ctx.sha : undefined, { box: boxHeader, needV2: !!route.v2 });
      S.touchDevice(ctx.dev.id, { ip });
      // 0.21.0: an app an admin hasn't turned on can say hello, leave, and look after its joining, and nothing else
      // 0.30.0: an undecided app is switched on by its first sync; one an admin turned off stays off
      if (apps && !ALWAYS_OPEN.test(url.pathname) && !apps.allowed(ctx.dev.app, ctx.dev.id)) {
        apps.ask(ctx.dev.app, ctx.dev.name ?? S.device(ctx.dev.id)?.name ?? 'A phone', now());
        throw new HttpError(403, 'app-off', offWords(entryFor(ctx.dev.app).name));
      }
    } else if (route.kind === 'web' || route.kind === 'web-stream') {
      sameOrigin(req);
      if (!S.house()) throw new HttpError(409, 'not-set-up', 'This server isn\'t set up yet.');
      if (streaming) {
        // a big upload (a map): checked by its sha256 when one is sent (the app always sends it)
        ctx.sha = String(req.headers['x-content-sha256'] ?? '') || null;
        if (ctx.sha && !/^[A-Za-z0-9_-]{43}$/.test(ctx.sha)) throw new HttpError(400, 'checksum', 'That X-Content-SHA256 isn\'t a sha256.');
      }
      if (req.headers.authorization) {
        // An admin's phone (the Plenty Connect app) does everything the web page does, with its signed requests.
        if (requireBox && !boxed && !streaming) throw new HttpError(400, 'box', NEED_BOX);
        if (streaming && !ctx.sha) throw new HttpError(400, 'checksum', 'Send the file\'s sha256 in X-Content-SHA256.');
        ctx.dev = phoneAuth(req, url.pathname + url.search, raw, streaming ? ctx.sha : undefined, { box: boxHeader, needV2: !!route.v2 });
        const p = S.person(ctx.dev.person);
        if (!p?.admin) throw new HttpError(403, 'admin', 'Only admins can do that. An admin can make you one.');
        S.touchDevice(ctx.dev.id, { ip });
        ctx.me = p;
      } else {
        const w = needWeb(req);
        ctx.token = w.token;
        ctx.me = w.person;
      }
    }
    return route.fn(ctx);
  };
}
