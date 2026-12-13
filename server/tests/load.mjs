// The load check (the move to Rust, before the preview): 20 people, 200,000 records and a 2 GB parcel against one
// server, run as it runs for real (no test switch), with its memory watched the whole time.
//
//   node server/tests/load.mjs rust|node [records=200000] [parcel GB=2]
//
// Prints how long each part took and the most memory the server used (VmRSS). The data goes in ~/.cache (not /tmp,
// which may be memory) and is removed at the end.
import { spawn } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createHash, generateKeyPairSync } from 'node:crypto';
import { makeBox, phoneOf } from '../../test/blackbox/lib.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = join(HERE, '..', '..');
const [which = 'rust', recordsArg = '200000', gbArg = '2'] = process.argv.slice(2);
const RECORDS = Number(recordsArg);
const PARCEL = Math.round(Number(gbArg) * 1024 ** 3);
const PEOPLE = 20;
const PORT = which === 'rust' ? 18981 : 18982;
const BASE = `http://127.0.0.1:${PORT}`;
const SETUP = 'LOAD-TEST-CODE';
const PASS = 'bin night kettle reef';
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

mkdirSync(join(homedir(), '.cache'), { recursive: true });
const dir = mkdtempSync(join(homedir(), '.cache', 'plenty-load-'));
const cmd = which === 'rust' ? [join(REPO, 'server', 'target', 'release', 'plenty-connect'), []] : [process.execPath, ['--disable-warning=ExperimentalWarning', join(REPO, 'src', 'server.mjs')]];
const server = spawn(cmd[0], cmd[1], { cwd: REPO, env: { ...process.env, PORT: String(PORT), DATA_DIR: dir, PLENTY_SETUP_CODE: SETUP, PLENTY_REQUIRE_ENCRYPTION: '1' }, stdio: 'ignore' });
let peak = 0;
const rss = () => {
  try {
    return Number(/VmRSS:\s+(\d+)/.exec(readFileSync(`/proc/${server.pid}/status`, 'utf8'))[1]) / 1024;
  } catch {
    return 0;
  }
};
const sampler = setInterval(() => (peak = Math.max(peak, rss())), 100);
const phases = [];
const phase = async (name, fn) => {
  const t = Date.now();
  peak = rss();
  const out = await fn();
  phases.push({ name, seconds: (Date.now() - t) / 1000, peakMB: Math.round(peak) });
  console.log(`${name}: ${((Date.now() - t) / 1000).toFixed(1)} s, most memory ${Math.round(peak)} MB`);
  return out;
};

try {
  for (let i = 0; i < 100; i++) {
    try {
      if ((await fetch(`${BASE}/api/v1/health`)).ok) break;
    } catch {
      /* not yet */
    }
    await wait(100);
  }
  console.log(`${which}: started, ${Math.round(rss())} MB`);
  const T = {
    base: BASE,
    async req(method, path, { body, headers = {}, raw } = {}) {
      const r = await fetch(BASE + path, { method, headers: { ...(body ? { 'Content-Type': 'application/json' } : {}), ...headers }, body: raw ?? (body ? JSON.stringify(body) : undefined) });
      const buf = Buffer.from(await r.arrayBuffer());
      let json = null;
      try {
        json = JSON.parse(buf.toString('utf8'));
      } catch {
        /* not JSON */
      }
      return { status: r.status, headers: r.headers, json, buf };
    },
  };
  const key = (await T.req('GET', '/api/v1/box')).json.key;
  T.serverKey = () => key;
  const setup = await fetch(`${BASE}/api/v1/setup`, { method: 'POST', headers: { 'Content-Type': 'application/json', Origin: BASE }, body: JSON.stringify({ setupCode: SETUP, houseName: 'Load test', yourName: 'Declan', passphrase: PASS }) });
  if (!setup.ok) throw new Error(`setup: ${setup.status} ${await setup.text()}`);
  const cookie = setup.headers.get('set-cookie').split(';')[0];
  const web = (method, path, body) => T.req(method, path, { body, headers: { Cookie: cookie, Origin: BASE } });
  const boxed = async (path, body) => {
    const b = makeBox(key);
    const r = await T.req('POST', path, { raw: b.seal(Buffer.from(JSON.stringify(body))), headers: { 'X-Plenty-Box': b.header, 'Content-Type': 'application/octet-stream' } });
    return JSON.parse(b.open(r.buf).toString('utf8'));
  };
  const phones = await phase(`${PEOPLE} people join`, async () => {
    const out = [];
    for (let i = 0; i < PEOPLE; i++) {
      const code = (await web('POST', '/api/v1/web/invite', {})).json.code;
      const p = phoneOf(T);
      const j = await boxed('/api/v1/join', { code, name: `Person ${i + 1}`, device: { pub: p.pub, name: `Phone ${i + 1}`, app: 'notes', version: '0.20.0' } });
      p.id = j.deviceId;
      p.person = j.person.id;
      out.push(p);
    }
    return out;
  });
  await phase(`${RECORDS} records sent (1,000 a sync)`, async () => {
    const each = Math.ceil(RECORDS / PEOPLE);
    for (const [k, p] of phones.entries()) {
      for (let n = 0; n < each; n += 1000) {
        const changes = [];
        for (let i = n; i < Math.min(n + 1000, each); i++) {
          changes.push({ c: 'notes', id: `${p.id.slice(0, 12)}.${i}`, share: i % 4 === 0 ? 'household' : 'private', data: { title: `Note ${i} of person ${k + 1}`, text: `Some words for note ${i}. `.repeat(8) } });
        }
        const r = await p.call('POST', '/api/v1/sync', { changes });
        if (r.status !== 200) throw new Error(`sync: ${r.status} ${JSON.stringify(r.json)}`);
      }
    }
  });
  await phase('everyone reads everything they can see (500 a page)', async () => {
    let total = 0;
    for (const p of phones) {
      let since = 0;
      for (;;) {
        const r = await p.call('GET', `/api/v1/sync?c=notes&since=${since}&limit=500`);
        if (r.status !== 200) throw new Error(`read: ${r.status}`);
        total += r.json.changes.length;
        since = r.json.until;
        if (!r.json.more) break;
      }
    }
    console.log(`  read ${total} changes in all`);
  });
  if (PARCEL > 0) {
    const [a, b] = phones;
    const { publicKey } = generateKeyPairSync('ec', { namedCurve: 'prime256v1' });
    const inbox = publicKey.export({ type: 'spki', format: 'der' }).toString('base64url');
    if ((await b.call('PUT', '/api/v1/inbox-key', { key: inbox, app: 'files' })).status !== 200) throw new Error('inbox key');
    const chunk = Buffer.alloc(1024 * 1024);
    for (let i = 0; i < chunk.length; i++) chunk[i] = (i * 31 + 7) & 255;
    const pieces = Math.ceil(PARCEL / chunk.length);
    const piece = (i) => (i === pieces - 1 && PARCEL % chunk.length ? chunk.subarray(0, PARCEL % chunk.length) : chunk);
    const h = createHash('sha256');
    for (let i = 0; i < pieces; i++) h.update(piece(i));
    const sha = h.digest('base64url');
    const made = await a.call('POST', '/api/v1/parcels', { to: b.person, keys: { [b.id]: 'wrapped-key' }, name: 'sealed-name', size: PARCEL, sha256: sha });
    if (made.status !== 200) throw new Error(`parcel: ${made.status} ${JSON.stringify(made.json)}`);
    const id = made.json.id;
    await phase(`a ${(PARCEL / 1024 ** 3).toFixed(1)} GB parcel goes up`, async () => {
      const path = `/api/v1/parcels/${id}/body`;
      const auth = await a.auth('PUT', path, Buffer.alloc(0), { bodyHash: sha });
      let i = 0;
      const body = new ReadableStream({ pull(c) { if (i < pieces) c.enqueue(piece(i++)); else c.close(); } });
      const r = await fetch(BASE + path, { method: 'PUT', body, duplex: 'half', headers: { Authorization: auth, 'X-Content-SHA256': sha, 'Content-Type': 'application/octet-stream', 'Content-Length': String(PARCEL) } });
      if (r.status !== 200) throw new Error(`upload: ${r.status} ${await r.text()}`);
    });
    await phase('and comes down', async () => {
      const path = `/api/v1/parcels/${id}/body`;
      const r = await fetch(BASE + path, { headers: { Authorization: await b.auth('GET', path, Buffer.alloc(0)) } });
      if (r.status !== 200) throw new Error(`download: ${r.status}`);
      const got = createHash('sha256');
      let n = 0;
      for await (const c of r.body) {
        got.update(c);
        n += c.length;
      }
      if (n !== PARCEL || got.digest('base64url') !== sha) throw new Error('the parcel came down different');
    });
  }
  console.log(JSON.stringify({ server: which, records: RECORDS, people: PEOPLE, parcelGB: PARCEL / 1024 ** 3, phases }));
} finally {
  clearInterval(sampler);
  server.kill('SIGTERM');
  await wait(500);
  rmSync(dir, { recursive: true, force: true });
}
