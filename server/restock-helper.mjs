// Restock inside Plenty Connect, as a helper program the Rust server starts while Restock is turned on (step 13 of
// the move to Rust). It is src/restock.mjs moved as it is: vendor/restock is the Restock server's own code, so a phone
// can't tell the difference, and what it keeps in DATA_DIR/restock is the same. It listens on a Unix socket only the
// Rust server reaches: phones' /api/v3 requests, passed through, and /__connect/<what> for the rest (with the key the
// Rust server made). What it's told by the Rust server comes in each request: the clock (only when a test sets it),
// the household's name, addresses and Home Assistant link. It stops when the Rust server goes (its stdin closes).

import http from 'node:http';
import { pipeline } from 'node:stream/promises';
import { Readable } from 'node:stream';
import { existsSync, mkdirSync, renameSync, rmSync, createWriteStream, statSync, readdirSync, unlinkSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { randomBytes, pbkdf2, timingSafeEqual } from 'node:crypto';

const env = process.env;
const SOCKET = env.PLENTY_RESTOCK_SOCKET;
const KEY = env.PLENTY_RESTOCK_KEY;
const VENDOR = env.PLENTY_RESTOCK_VENDOR;
const dataDir = env.PLENTY_DATA_DIR;
const copyPass = env.PLENTY_RESTOCK_COPY_PASS;
const vendor = (p) => import(pathToFileURL(join(VENDOR, p)).href);

class HttpError extends Error {
  constructor(status, code, message) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

let fixed = null;
const now = () => fixed ?? Date.now();
const log = (...a) => process.stderr.write(`${a.map((x) => (x instanceof Error ? x.stack ?? x.message : String(x))).join(' ')}\n`);
let told = { houseName: 'Home', addresses: {}, haLink: null };

const b64u = (b) => Buffer.from(b).toString('base64url');
const dir = join(dataDir, 'restock');
let rs = null;
let problem = null;
let chain = Promise.resolve();
const inTurn = (fn) => {
  const p = chain.then(fn);
  chain = p.catch(() => {});
  return p;
};
const trust = String(env.PLENTY_TRUST_PROXY ?? '').trim();
const full = (a, scheme) => (!a ? null : /^https?:\/\//i.test(a) ? a.replace(/\/+$/, '') : `${scheme}://${a}`.replace(/\/+$/, ''));

async function open() {
  const { makeServer, config } = await vendor('src/server.mjs');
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
async function syncAddresses() {
  if (!rs || rs.state.mode !== 'v3') return;
  const a = told.addresses ?? {};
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
async function shareHa() {
  if (!rs || rs.state.mode !== 'v3') return false;
  const link = told.haLink;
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
    if (rs.state.mode === 'new') await rs.v3.house.create(told.houseName ?? 'Home', 'http://localhost', null);
    await syncAddresses();
    await shareHa();
    problem = null;
  } catch (e) {
    problem = String(e?.message ?? e);
    log('plenty-connect: Restock could not start:', problem);
    await close().catch(() => {});
  }
}
const need = () => {
  if (!rs) throw new HttpError(409, 'off', `Restock could not start${problem ? `: ${problem}` : ''}.`);
  return rs;
};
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
async function phoneCode(label, connectDevice) {
  const r = await call('POST', '/api/v3/phones', { label: String(label || 'Phone').slice(0, 60), connect: connectDevice });
  if (!r?.code) throw new HttpError(503, 'restock', "Restock couldn't make a code just now. Try again in a moment.");
  return r.code;
}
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
const sizeOf = (d) => {
  let n = 0;
  try {
    for (const f of readdirSync(d, { withFileTypes: true })) n += f.isDirectory() ? sizeOf(join(d, f.name)) : statSync(join(d, f.name)).size;
  } catch {
    /* gone meanwhile */
  }
  return n;
};
const backupsDir = join(dataDir, 'backups');
const copies = () => {
  try {
    return readdirSync(backupsDir).filter((d) => /^\d{4}-\d{2}-\d{2}$/.test(d) && existsSync(join(backupsDir, d, 'restock.rsb'))).sort().reverse();
  } catch {
    return [];
  }
};
const known = () => !!(rs?.state.settings?.connectPass || rs?.state.settings?.movedIn);
async function view() {
  if (!rs) return { on: true, running: false, problem };
  const st = await call('GET', '/api/v3/settings');
  return { on: true, running: true, version: st.version, passphrase: known(), backupsOn: !!rs.state.backupKey, size: sizeOf(dir), copies: copies() };
}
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
  if (reset !== true && known() && !await right(current)) throw wrong();
  const { checkPassphrase } = await vendor('public/setup/strength.js');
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
function phoneBackupPath(device) {
  const s = need();
  const name = `backups/${device}.bin`;
  if (!s.v3.hasFile(name)) throw new HttpError(404, 'not-found', "That phone hasn't kept a backup here.");
  return join(s.v3.FILES, 'backups', `${device}.bin`);
}
/** The Restock server's own backup file, written to [to] (the Rust server sends it and removes it). */
async function backupFile(pass, to) {
  const s = need();
  const { checkPassphrase } = await vendor('public/setup/strength.js');
  const c = checkPassphrase(pass, 'admin');
  if (!c.ok) throw new HttpError(400, 'passphrase', c.reason);
  await pipeline(await s.v3.v3.makeBackup(pass), createWriteStream(to, { mode: 0o600 }));
  return { ok: true };
}
const backUp = (date) => inTurn(async () => {
  if (!rs || rs.state.mode !== 'v3') return false;
  const to = join(backupsDir, date, 'restock.rsb');
  if (!existsSync(join(backupsDir, date))) return false;
  await pipeline(await rs.v3.v3.makeBackup(copyPass), createWriteStream(`${to}.part`, { mode: 0o600 }));
  renameSync(`${to}.part`, to);
  return true;
});
const waiting = join(dataDir, 'restock-moving.rsb');
const moveIn = (file, pass) => inTurn(async () => {
  if (!existsSync(file)) throw new HttpError(400, 'file', 'Choose the backup file again.');
  const { restoreInto } = await vendor('src/v3/backup.mjs');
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
  return moveIn(join(backupsDir, date, 'restock.rsb'), copyPass);
};

// ---------------------------------------------------------------- what the Rust server asks for
const OPS = {
  start: () => inTurn(begin).then(() => ({ running: !!rs, problem })),
  state: () => ({ running: !!rs, problem }),
  stop: () => inTurn(close).then(() => ({ ok: true })),
  call: (b) => call(b.method, b.path, b.body ?? null, b.by ?? 'connect'),
  syncAddresses: () => inTurn(syncAddresses).then(() => ({ ok: true })),
  shareHa: () => inTurn(shareHa).then((v) => ({ shared: v })),
  phoneCode: (b) => phoneCode(b.label, b.device).then((code) => ({ code })),
  dropPhonesOf: (b) => dropPhonesOf(b.device).then((n) => ({ n })),
  view,
  passphrase: (b) => passphrase(b.body ?? {}),
  phoneBackup: (b) => ({ path: phoneBackupPath(b.device) }),
  backupFile: (b) => backupFile(String(b.pass ?? ''), b.to),
  backUp: (b) => backUp(String(b.date)).then((made) => ({ made })),
  finishMove: (b) => finishMove(b.pass),
  putBack: (b) => putBack(String(b.date ?? '')),
};

const readAll = async (req) => {
  const chunks = [];
  for await (const c of req) chunks.push(c);
  return Buffer.concat(chunks);
};
const server = http.createServer(async (req, res) => {
  const said = req.headers['x-connect-now'];
  if (said) fixed = said === 'real' ? null : Number(said);
  const ip = req.headers['x-connect-ip'];
  if (ip) Object.defineProperty(req.socket, 'remoteAddress', { value: String(ip), configurable: true });
  const url = new URL(req.url, 'http://x');
  if (url.pathname.startsWith('/__connect/')) {
    const reply = (status, body) => {
      const b = Buffer.from(JSON.stringify(body));
      res.writeHead(status, { 'Content-Type': 'application/json', 'Content-Length': b.length });
      res.end(b);
    };
    if (req.headers['x-connect-key'] !== KEY) return reply(403, { error: { status: 403, code: 'key', message: 'No.' } });
    const op = OPS[url.pathname.slice('/__connect/'.length)];
    if (!op) return reply(404, { error: { status: 404, code: 'not-found', message: 'Nothing here.' } });
    try {
      const b = JSON.parse((await readAll(req)).toString('utf8') || '{}');
      if (b.told) told = b.told;
      return reply(200, { value: await op(b) });
    } catch (e) {
      if (e instanceof HttpError) return reply(200, { error: { status: e.status, code: e.code, message: e.message } });
      log('plenty-connect: Restock:', e?.stack ?? e);
      return reply(200, { error: { status: 500, code: 'server', message: 'Something went wrong on the server.' } });
    }
  }
  // a phone's request, handed to the Restock server's own code
  const say = (status, body) => {
    const b = Buffer.from(JSON.stringify(body));
    res.writeHead(status, { 'Content-Type': 'application/json; charset=utf-8', 'Content-Length': b.length, 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' });
    res.end(b);
  };
  if (!rs) await chain.catch(() => {});
  if (!rs) return say(503, { error: 'starting', message: problem ? 'Restock could not start on this server. An admin can see why on its web page.' : 'Restock is starting. Try again in a minute.' });
  try {
    await rs.handle(req, res);
  } catch (e) {
    log('plenty-connect: Restock:', e?.stack ?? e);
    if (!res.headersSent) say(500, { error: 'server', message: 'Something went wrong on the server.' });
    else res.destroy();
  }
});
try {
  unlinkSync(SOCKET);
} catch {
  /* not there */
}
server.listen(SOCKET, () => process.stdout.write('ready\n'));
const quit = () => {
  close().finally(() => process.exit(0));
  setTimeout(() => process.exit(0), 3000).unref();
};
process.stdin.on('end', quit);
process.stdin.on('close', quit);
process.stdin.resume();
process.on('SIGTERM', quit);
