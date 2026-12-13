// Starts today's Node server for the black-box tests, with the test switch on (PLENTY_TEST_FIXTURES=1).
//
//   PLENTY_TEST_FIXTURES=1 node test/blackbox/start-node.mjs [port]     prints "listening <url>" when ready
//
// Every request goes to the real server code (src/server.mjs), unchanged, except paths under /__test/, the
// contract every server under test offers (test/blackbox/README.md):
//   POST /__test/reset  {env}        a fresh, empty server (new data folder), with these extra settings
//   POST /__test/restart  {env}      the server stopped and started again on the same data folder, optionally with these
//                                    settings instead; 409 { error: 'start', message } if it refuses to start with them
//   GET  /__test/clock               {now}
//   POST /__test/clock  {now} | {advance}   set the server's clock, or move it on (ms)
//   POST /__test/web    {url|null}   send the server's outgoing web requests to the suite's pretend web
//   POST /__test/work                run the once-a-minute background work now
//   POST /__test/tidy                run the clean-up of old files and note versions now (normally after the nightly backup)
//   GET  /__test/logs                {logs}, everything the server has logged since the last reset
//   POST /__test/record {coll,id,owner,share,deleted,data,by}   a record as an older server or app left it, written as the store writes one
//   GET  /__test/data-file?name=…    a file from the data folder, as it is on disk (404 if there isn't one)
//   PUT  /__test/data-file?name=…    puts a file into the data folder, as someone with access to the NAS would
//   GET  /__test/data-mode?name=…    {mode}: a file's or folder's permission bits (0o600 is 384), 404 if there's none
//   GET  /__test/data-list?name=…    the names in a folder inside the data folder ({ names: [] } if there's none); name= is the data folder itself
// Never in the Docker image (test/ isn't copied) and refused in production or inside a container.

import { createServer } from 'node:http';
import { mkdtempSync, rmSync, readFileSync, existsSync, writeFileSync, readdirSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { makeServer, testFixturesRefusal } from '../../src/server.mjs';

if (!/^(1|true|yes)$/i.test(String(process.env.PLENTY_TEST_FIXTURES ?? '').trim())) {
  console.error('Start this with PLENTY_TEST_FIXTURES=1: it is the black-box tests\' server, never a real one.');
  process.exit(78);
}
const refusal = testFixturesRefusal();
if (refusal) {
  console.error(refusal);
  process.exit(78);
}

/** The clock the server sees: real time unless a test has set it. */
let fixed = null;
let offset = 0;
const now = () => (fixed ?? Date.now()) + offset;

/** Where outgoing web requests go: the suite's pretend web, with the address the server asked for in a header. */
let webUrl = null;
const fetchFn = async (url, opts = {}) => {
  if (!webUrl) throw new TypeError('fetch failed: the black-box server has no network');
  const headers = new Headers(opts.headers ?? {});
  headers.set('x-plenty-test-url', String(url));
  headers.set('x-plenty-test-method', String(opts.method ?? 'GET'));
  return fetch(webUrl, { ...opts, headers, redirect: 'manual' });
};

/** Calendar links fetch through their own guarded route ({ status, headers, body: bytes }): through the pretend web too. */
const linkGet = async (url, opts = {}) => {
  // whether the server fetched it the way that may reach the home network (admins' links)
  const r = await fetchFn(url, { ...opts, headers: { ...(opts.headers ?? {}), 'x-plenty-test-home': opts.home ? '1' : '0' } });
  return { status: r.status, headers: Object.fromEntries(r.headers), body: Buffer.from(await r.arrayBuffer()) };
};

let current = null;
let dataDir = null;
let currentEnv = {};
let logs = [];

function fresh(extraEnv = {}) {
  if (current) {
    current.restock?.close?.().catch(() => {});
    current.store.close();
    rmSync(dataDir, { recursive: true, force: true });
  }
  dataDir = mkdtempSync(join(tmpdir(), 'pc-blackbox-'));
  logs = [];
  fixed = null;
  offset = 0;
  webUrl = null;
  currentEnv = { PLENTY_SETUP_CODE: 'ABCD-EFGH-IJKL', ...extraEnv };
  start();
}

/** The server on the current data folder (a fresh start, or a restart: what's on disk is kept). */
function start() {
  const env = currentEnv;
  current = makeServer({ dataDir, env, now, fetchFn, linkGet, log: (...a) => logs.push(a.map(String).join(' ')), timers: false });
}

const readJson = async (req) => {
  const chunks = [];
  for await (const c of req) chunks.push(c);
  const text = Buffer.concat(chunks).toString('utf8');
  return text ? JSON.parse(text) : {};
};
const answer = (res, status, body) => {
  res.writeHead(status, { 'Content-Type': 'application/json' });
  res.end(JSON.stringify(body));
};

async function fixture(req, res, path) {
  if (path === '/__test/reset' && req.method === 'POST') {
    fresh((await readJson(req)).env ?? {});
    return answer(res, 200, { ok: true });
  }
  if (path === '/__test/restart' && req.method === 'POST') {
    const b = await readJson(req);
    current.store.close();
    if (!b.env) {
      start();
      return answer(res, 200, { ok: true });
    }
    const before = currentEnv;
    currentEnv = { PLENTY_SETUP_CODE: 'ABCD-EFGH-IJKL', ...b.env };
    try {
      start();
      return answer(res, 200, { ok: true });
    } catch (e) {
      // it refused to start with those settings: say why, and come back up as it was
      currentEnv = before;
      start();
      return answer(res, 409, { error: 'start', message: String(e?.message ?? e) });
    }
  }
  if (path === '/__test/clock' && req.method === 'GET') return answer(res, 200, { now: now() });
  if (path === '/__test/clock' && req.method === 'POST') {
    const b = await readJson(req);
    if (typeof b.now === 'number') {
      fixed = b.now;
      offset = 0;
    }
    if (typeof b.advance === 'number') offset += b.advance;
    return answer(res, 200, { now: now() });
  }
  if (path === '/__test/web' && req.method === 'POST') {
    webUrl = (await readJson(req)).url ?? null;
    return answer(res, 200, { ok: true });
  }
  if (path === '/__test/work' && req.method === 'POST') {
    await current.work();
    return answer(res, 200, { ok: true });
  }
  if (path === '/__test/tidy' && req.method === 'POST') {
    current.backups.prune();
    return answer(res, 200, { ok: true });
  }
  if (path === '/__test/record' && req.method === 'POST') {
    const b = await readJson(req);
    const rev = current.store.putRecord({ coll: String(b.coll), id: String(b.id), owner: String(b.owner), share: String(b.share ?? 'private'), deleted: !!b.deleted, data: b.data ?? null, by: b.by ?? null });
    return answer(res, 200, { ok: true, rev });
  }
  if (path === '/__test/logs' && req.method === 'GET') return answer(res, 200, { logs });
  if (path === '/__test/data-mode' && req.method === 'GET') {
    const name = new URL(req.url, 'http://x').searchParams.get('name') ?? '';
    if (!/^[A-Za-z0-9_-][A-Za-z0-9._-]*(\/[A-Za-z0-9_-][A-Za-z0-9._-]*)*$/.test(name) || name.split('/').includes('..')) return answer(res, 400, { error: 'name', message: 'A plain name inside the data folder.' });
    const file = join(dataDir, name);
    if (!existsSync(file)) return answer(res, 404, { error: 'not-found', message: 'No such file.' });
    return answer(res, 200, { mode: statSync(file).mode & 0o777 });
  }
  if (path === '/__test/data-list' && req.method === 'GET') {
    const name = new URL(req.url, 'http://x').searchParams.get('name') ?? '';
    if (name !== '' && (!/^[A-Za-z0-9_-][A-Za-z0-9._-]*(\/[A-Za-z0-9_-][A-Za-z0-9._-]*)*$/.test(name) || name.split('/').includes('..'))) return answer(res, 400, { error: 'name', message: 'A plain name inside the data folder.' });
    const dir = join(dataDir, name);
    const names = existsSync(dir) && statSync(dir).isDirectory() ? readdirSync(dir).sort() : [];
    return answer(res, 200, { names });
  }
  if (path === '/__test/data-file' && (req.method === 'GET' || req.method === 'PUT')) {
    // only inside the data folder: plain names, no ".." and nothing absolute
    const name = new URL(req.url, 'http://x').searchParams.get('name') ?? '';
    if (!/^[A-Za-z0-9_-][A-Za-z0-9._-]*(\/[A-Za-z0-9_-][A-Za-z0-9._-]*)*$/.test(name) || name.split('/').includes('..')) return answer(res, 400, { error: 'name', message: 'A plain name inside the data folder.' });
    const file = join(dataDir, name);
    if (req.method === 'PUT') {
      const chunks = [];
      for await (const c of req) chunks.push(c);
      writeFileSync(file, Buffer.concat(chunks));
      return answer(res, 200, { ok: true });
    }
    if (!existsSync(file)) return answer(res, 404, { error: 'not-found', message: 'No such file.' });
    res.writeHead(200, { 'Content-Type': 'application/octet-stream' });
    return res.end(readFileSync(file));
  }
  return answer(res, 404, { error: 'not-found', message: 'No such test fixture.' });
}

fresh();
const outer = createServer((req, res) => {
  const path = (req.url ?? '/').split('?')[0];
  if (path.startsWith('/__test/')) {
    fixture(req, res, path).catch((e) => answer(res, 500, { error: 'fixture', message: String(e?.message ?? e) }));
    return;
  }
  current.server.emit('request', req, res);
});
const port = Number(process.argv[2] ?? 0);
outer.listen(port, '127.0.0.1', () => console.log(`listening http://127.0.0.1:${outer.address().port}`));
const stop = async () => {
  outer.close();
  await current?.restock?.close?.().catch(() => {});
  current?.store.close();
  if (dataDir) rmSync(dataDir, { recursive: true, force: true });
  process.exit(0);
};
process.on('SIGTERM', stop);
process.on('SIGINT', stop);
