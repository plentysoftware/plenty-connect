// Restock inside Plenty Connect (0.21.0). vendor/restock is the Restock server's own code (plentysoftware/restock-server),
// so a phone can't tell the difference: it speaks /api/v3 at this server's address. It keeps its things in DATA_DIR/restock.
// It runs only while Restock is turned on. Its web page, its sign-in and its first-start password are never served:
// admins look after it from Plenty Connect's page, which calls it in here (call()).
//
// Like the Restock server, what it keeps in DATA_DIR/restock isn't sealed at rest (it has to merge what phones share).

import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';
import { existsSync, mkdirSync, renameSync, rmSync, createWriteStream, statSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { readFile } from 'node:fs/promises';
import { randomBytes, pbkdf2, timingSafeEqual } from 'node:crypto';
import { HttpError } from './auth.mjs';

const b64u = (b) => Buffer.from(b).toString('base64url');
/**
 * What phones may reach. The browser's half of the Restock server (its setup page, first-start password, passphrase
 * sign-in and web app sign-in) is never reachable here, so there's one way in: Plenty Connect's own sign-in.
 */
const CLOSED = /^\/api\/v3\/(account|login|logout|setup|session|browsers|qrlogin|server|backup$|phone-backup)(\/|$)/;

export function makeRestock(S, { dataDir, env = process.env, now = () => Date.now(), log = () => {}, isOn = () => false, addresses = () => ({}), haLink = () => null } = {}) {
  const dir = join(dataDir, 'restock');
  let rs = null;
  let problem = null;
  let chain = Promise.resolve();
  /** One thing at a time: starting, stopping and moving in never overlap. */
  const inTurn = (fn) => {
    const p = chain.then(fn);
    chain = p.catch(() => {});
    return p;
  };
  const trust = String(env.PLENTY_TRUST_PROXY ?? '').trim();
  const full = (a, scheme) => (!a ? null : /^https?:\/\//i.test(a) ? a.replace(/\/+$/, '') : `${scheme}://${a}`.replace(/\/+$/, ''));

  async function open() {
    const { makeServer, config } = await import('../vendor/restock/src/server.mjs');
    mkdirSync(dir, { recursive: true, mode: 0o700 });
    const cfg = {
      ...config({}), dataDir: dir, now, quiet: true, updateCheck: false, inDocker: false, password: b64u(randomBytes(24)),
      trustProxy: /^cloudflare$/i.test(trust) ? 'cloudflare' : /^(1|true|yes)$/i.test(trust),
      maxTotalMb: Number(env.PLENTY_RESTOCK_MAX_MB) || 2048, ...(env.TZ ? { timeZone: config({ TZ: env.TZ }).timeZone } : {}),
    };
    const s = await makeServer(cfg);
    if (!s.v3) {
      s.server.close();
      throw new Error('the Restock core is missing');
    }
    s.v3.restart = () => true; // "Restart" from a phone never stops Plenty Connect
    return s;
  }
  async function close() {
    const s = rs;
    rs = null;
    if (!s) return;
    await s.flush();
    await new Promise((r) => {
      s.server.once('close', r);
      s.server.close(() => {});
      setTimeout(r, 2000).unref();
    });
    await s.flush();
  }
  /** Home and away as Plenty Connect has them, so phones that reach it learn them. */
  async function syncAddresses() {
    if (!rs || rs.state.mode !== 'v3') return;
    const a = addresses();
    const body = {};
    if (a.home) body.home = full(a.home, 'http');
    if (a.away) body.away = full(a.away, 'https');
    for (const [k, v] of Object.entries(body)) {
      try {
        await call('PUT', '/api/v3/settings', { [k]: v });
      } catch (e) {
        log(`plenty-connect: Restock can't use the ${k} address (${e.message})`);
      }
    }
  }
  /**
   * 0.22.0: Restock uses the household's Home Assistant: when Plenty Connect has one connected and Restock has no
   * address of its own yet, Restock gets Plenty Connect's address and token (in-process: the token never leaves the
   * server). An admin still picks Restock's list on its page. A Restock that has its own address keeps it.
   */
  async function shareHa() {
    if (!rs || rs.state.mode !== 'v3') return false;
    const link = haLink();
    if (!link) return false;
    try {
      const v = await call('GET', '/api/v3/homeassistant');
      if (v.address && v.hasToken) return false;
      await call('PUT', '/api/v3/homeassistant', { address: link.url, token: link.token });
      return true;
    } catch (e) {
      log(`plenty-connect: Restock couldn't use the household's Home Assistant (${e.message})`);
      return false;
    }
  }
  /** A passphrase nobody knows, until an admin sets one: so nothing can be signed in to with one. */
  async function ensureAccount() {
    if (rs.state.account?.loginKey) return;
    rs.state.account = { user: 'admin' };
    await rs.v3.setPassphrase(b64u(randomBytes(16)), randomBytes(32));
    await rs.v3.st.save();
  }
  async function begin() {
    if (rs && rs.state.mode !== 'new') return;
    try {
      rs ??= await open();
      await ensureAccount();
      if (rs.state.mode === 'new') await rs.v3.house.create(S.house()?.name ?? 'Home', 'http://localhost', null);
      await syncAddresses();
      await shareHa();
      problem = null;
    } catch (e) {
      problem = String(e?.message ?? e);
      log('plenty-connect: Restock could not start:', problem);
      await close().catch(() => {});
    }
  }
  /** Starts or stops to match the switch. */
  const apply = () => inTurn(async () => (isOn() && S.house() ? begin() : close()));

  const OFF = { error: 'off', message: 'Restock is turned off on this Plenty Connect server. An admin can turn it on, on its web page.' };
  const isPath = (p) => p.startsWith('/api/v3/') || p.startsWith('/api/v2/');
  /** A phone's request, handed to the Restock server's own code. */
  async function serve(req, res, url) {
    const say = (status, body) => {
      const b = Buffer.from(JSON.stringify(body));
      res.writeHead(status, { 'Content-Type': 'application/json; charset=utf-8', 'Content-Length': b.length, 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' });
      res.end(b);
    };
    if (!isOn()) return say(503, OFF);
    if (!rs) await chain.catch(() => {});
    if (!rs) return say(503, { error: 'starting', message: problem ? 'Restock could not start on this server. An admin can see why on its web page.' : 'Restock is starting. Try again in a minute.' });
    if (CLOSED.test(url.pathname)) return say(404, { error: 'not-found', message: 'Not found. Look after Restock on Plenty Connect\'s web page.' });
    try {
      await rs.handle(req, res);
    } catch (e) {
      log('plenty-connect: Restock:', e?.stack ?? e);
      if (!res.headersSent) say(500, { error: 'server', message: 'Something went wrong on the server.' });
      else res.destroy();
    }
  }
  const need = () => {
    if (!rs) throw new HttpError(409, 'off', isOn() ? `Restock could not start${problem ? `: ${problem}` : ''}.` : 'Turn Restock on first.');
    return rs;
  };
  /** The Restock server's own API, for an admin Plenty Connect has already checked. Answers the JSON, or throws HttpError. */
  async function call(method, path, body = null, by = 'connect') {
    const s = need();
    const bytes = body ? Buffer.from(JSON.stringify(body)) : Buffer.alloc(0);
    const req = Readable.from(bytes.length ? [bytes] : []);
    Object.assign(req, { method, url: path, headers: { 'content-type': 'application/json', 'content-length': String(bytes.length), host: 'localhost' }, socket: { remoteAddress: '127.0.0.1' } });
    const got = { status: 0, body: Buffer.alloc(0) };
    const res = { cookies: [], headersSent: false, setHeader() {}, on() {}, writeHead(st) { got.status = st; this.headersSent = true; }, end(d) { if (d) got.body = Buffer.from(d); } };
    try {
      await s.v3.v3.api(req, res, '127.0.0.1', new URL(path, 'http://x'), { by });
    } catch (e) {
      if (e && Number.isInteger(e.status)) throw new HttpError(e.status, String(e.error ?? 'restock'), e.message);
      throw e;
    }
    return got.body.length ? JSON.parse(got.body.toString('utf8')) : {};
  }

  /**
   * 0.22.0: Restock on a phone that's joining Plenty Connect (or is on it already): a one-time Add a phone code for the
   * Restock inside, labelled with the phone's name and tied to its Plenty Connect device, so it shows as that phone
   * and goes when that phone leaves. Answers the restock-server:3 code the Restock app joins with.
   */
  async function phoneCode(label, connectDevice) {
    const r = await call('POST', '/api/v3/phones', { label: String(label || 'Phone').slice(0, 60), connect: connectDevice });
    if (!r?.code) throw new HttpError(503, 'restock', "Restock couldn't make a code just now. Try again in a moment.");
    return r.code;
  }
  /** 0.22.0: the Restock phones tied to a Plenty Connect device that's gone. Everything they shared stays. */
  async function dropPhonesOf(connectDevice) {
    if (!rs) return 0;
    const { phones = [] } = await call('GET', '/api/v3/phones');
    let n = 0;
    for (const p of phones) {
      if (p.connect !== connectDevice || !p.device || (p.status ?? 'active') !== 'active') continue;
      await call('DELETE', `/api/v3/phones/${p.device}`, {});
      n++;
    }
    return n;
  }

  /** What the Restock page shows: phones and settings, never a list, a pantry or a price. */
  async function view() {
    if (!rs) return { on: isOn(), running: false, problem };
    const st = await call('GET', '/api/v3/settings');
    return { on: true, running: true, version: st.version, passphrase: known(), backupsOn: !!rs.state.backupKey, size: sizeOf(dir), copies: copies() };
  }
  const sizeOf = (d) => {
    let n = 0;
    try {
      for (const f of readdirSync(d, { withFileTypes: true })) n += f.isDirectory() ? sizeOf(join(d, f.name)) : statSync(join(d, f.name)).size;
    } catch {
      /* gone meanwhile */
    }
    return n;
  };

  /**
   * Restock's own passphrase. { check }: is this it? { salt, auth, current, backupSealed }: a new one, made in the browser
   * (Restock's way: PBKDF2, 600,000 rounds), with the phone backups' key sealed again under it if there is one.
   */
  const deriveAuth = (pass, salt) => new Promise((ok, no) => pbkdf2(Buffer.from(String(pass).normalize('NFKC')), Buffer.from(salt, 'base64url'), 600_000, 64, 'sha256', (e, k) => (e ? no(e) : ok(k.subarray(0, 32)))));
  async function passphrase({ check, pass, salt, auth, current, backupSealed, reset }) {
    const s = need();
    const a = s.state.account;
    const right = async (p) => {
      const k = Buffer.from(s.v3.core.loginKeyOf(await deriveAuth(String(p ?? '').slice(0, 1024), a.salt)));
      const want = Buffer.from(a.loginKey, 'base64url');
      return k.length === want.length && timingSafeEqual(k, want);
    };
    const wrong = () => new HttpError(403, 'current', "That isn't Restock's passphrase.");
    if (check) {
      if (!await right(pass)) throw wrong();
      return { ok: true, salt: a.salt, sealed: s.state.backupKey?.sealed ?? null };
    }
    // one that people know (set here, or on the Restock server this came from) has to be said to change it
    // (forgotten: the admin's own Plenty Connect passphrase instead, checked by the caller; phone backups start again)
    if (reset !== true && known() && !await right(current)) throw wrong();
    const { checkPassphrase } = await import('../vendor/restock/public/setup/strength.js');
    const c = checkPassphrase(pass, 'admin');
    if (!c.ok) throw new HttpError(400, 'passphrase', c.reason);
    const saltB = Buffer.from(String(salt ?? ''), 'base64url');
    if (saltB.length < 16 || saltB.length > 32) throw new HttpError(400, 'passphrase', 'Try that again.');
    const own = await deriveAuth(pass, b64u(saltB));
    if (auth != null && b64u(own) !== String(auth)) throw new HttpError(400, 'passphrase', 'Try that again.');
    if (reset === true) s.state.backupKey = null;
    if (s.state.backupKey) {
      if (typeof backupSealed !== 'string' || !/^[A-Za-z0-9_-]{80,300}$/.test(backupSealed)) throw new HttpError(400, 'backup-key', "The phone backups' key has to come too. Reload the page and try again.");
      s.state.backupKey = { ...s.state.backupKey, sealed: backupSealed, at: new Date(now()).toISOString() };
    }
    await s.v3.setPassphrase(b64u(saltB), own);
    s.state.settings.connectPass = true;
    await s.v3.st.save();
    return { ok: true, salt: b64u(saltB), sealed: s.state.backupKey?.sealed ?? null };
  }
  const known = () => !!(rs?.state.settings?.connectPass || rs?.state.settings?.movedIn);
  async function phoneBackup(device) {
    const s = need();
    const name = `backups/${device}.bin`;
    if (!s.v3.hasFile(name)) throw new HttpError(404, 'not-found', "That phone hasn't kept a backup here.");
    return readFile(join(s.v3.FILES, 'backups', `${device}.bin`));
  }
  async function backupFile(pass) {
    const s = need();
    const { checkPassphrase } = await import('../vendor/restock/public/setup/strength.js');
    const c = checkPassphrase(pass, 'admin');
    if (!c.ok) throw new HttpError(400, 'passphrase', c.reason);
    return s.v3.v3.makeBackup(pass);
  }

  // ---------------------------------------------------------------- backups
  const backupsDir = join(dataDir, 'backups');
  const copies = () => {
    try {
      return readdirSync(backupsDir).filter((d) => /^\d{4}-\d{2}-\d{2}$/.test(d) && existsSync(join(backupsDir, d, 'restock.rsb'))).sort().reverse();
    } catch {
      return [];
    }
  };
  const copyPass = () => S.secretFor('restock-backup');
  /** With the nightly backup: one locked file, opened only with this server's own key (keys.json). */
  const backUp = (date) => inTurn(async () => {
    if (!rs || rs.state.mode !== 'v3') return false;
    const to = join(backupsDir, date, 'restock.rsb');
    if (!existsSync(join(backupsDir, date))) return false;
    await pipeline(await rs.v3.v3.makeBackup(copyPass()), createWriteStream(`${to}.part`, { mode: 0o600 }));
    renameSync(`${to}.part`, to);
    return true;
  });

  // ---------------------------------------------------------------- moving in from a Restock server
  const waiting = join(dataDir, 'restock-moving.rsb');
  const MAX = 4 * 1024 ** 3;
  /** The Restock server's backup file, as it arrives. Nothing is opened until receiveDone. */
  async function receive(req) {
    let n = 0;
    const tmp = `${waiting}.${b64u(randomBytes(6))}`;
    const file = createWriteStream(tmp, { mode: 0o600 });
    try {
      await pipeline(req, async function* (src) {
        for await (const c of src) {
          n += c.length;
          if (n > MAX) throw new HttpError(413, 'too-big', 'That backup is too big (the most is 4 GB).');
          yield c;
        }
      }, file);
      renameSync(tmp, waiting);
    } catch (e) {
      rmSync(tmp, { force: true });
      throw e;
    }
    return { size: n };
  }
  /** Opens [file] with [pass] into place. What was here is set aside, and comes back if anything goes wrong. */
  const moveIn = (file, pass) => inTurn(async () => {
    if (!existsSync(file)) throw new HttpError(400, 'file', 'Choose the backup file again.');
    const { restoreInto } = await import('../vendor/restock/src/v3/backup.mjs');
    const fresh = `${dir}-new`;
    rmSync(fresh, { recursive: true, force: true });
    try {
      await restoreInto(file, pass, fresh);
    } catch (e) {
      rmSync(fresh, { recursive: true, force: true });
      throw new HttpError(400, e.code === 'passphrase' ? 'passphrase' : 'file', e.message);
    }
    await close();
    const aside = existsSync(dir) ? `${dir}-before-${new Date(now()).toISOString().replace(/[:.]/g, '-')}` : null;
    if (aside) renameSync(dir, aside);
    renameSync(fresh, dir);
    await begin();
    if (!rs || rs.state.mode !== 'v3') {
      const why = problem ?? 'that backup has no household in it';
      await close();
      rmSync(dir, { recursive: true, force: true });
      if (aside) {
        renameSync(aside, dir);
        await begin();
      }
      throw new HttpError(400, 'file', `That backup didn't start here, so nothing changed (${why}).`);
    }
    rs.state.settings.movedIn = true;
    await rs.v3.st.save();
    const phones = Object.values(rs.state.devices).filter((d) => (d.status ?? 'active') === 'active').length;
    return { ok: true, house: rs.state.house?.name ?? null, phones };
  });
  const finishMove = async (pass) => {
    const out = await moveIn(waiting, String(pass ?? ''));
    rmSync(waiting, { force: true });
    return out;
  };
  const putBack = async (date) => {
    if (!copies().includes(date)) throw new HttpError(404, 'not-found', "There's no copy of Restock from that day.");
    return moveIn(join(backupsDir, date, 'restock.rsb'), copyPass());
  };

  return { apply, close: () => inTurn(close), serve, isPath, call, phoneCode, dropPhonesOf, shareHa: () => inTurn(shareHa), view, passphrase, phoneBackup, backupFile, backUp, receive, finishMove, putBack, syncAddresses: () => inTurn(syncAddresses), running: () => !!rs, dir, idle: () => chain };
}
