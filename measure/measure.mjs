// Measures the Plenty Connect server for the website's requirements (RAM, CPU, disk), with made-up households.
// Runs on GitHub only (measure.yml). The server is the release build with its test fixtures (the :fixtures image's
// binary, copied to server/target/debug/plenty-connect), started by the black-box helpers.
import { startServer, joinAs, sync } from '../test/blackbox/lib.mjs';
import { readFileSync, readlinkSync, readdirSync, statSync, writeFileSync, appendFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { execFileSync } from 'node:child_process';

const OUT = process.env.MEASURE_OUT ?? 'measure-out';
const TICK = 100; // CLK_TCK on the runner
const log = (s) => { console.log(s); appendFileSync(`${OUT}/log.txt`, s + '\n'); };

// ---- the process
function serverPids() {
  return readdirSync('/proc').filter((d) => /^\d+$/.test(d)).filter((d) => {
    try { return readFileSync(`/proc/${d}/cmdline`, 'utf8').includes('plenty-connect\0test-server'); } catch { return false; }
  }).map(Number);
}
function mem(pid) {
  const s = readFileSync(`/proc/${pid}/status`, 'utf8');
  const kb = (k) => Number((new RegExp(`${k}:\\s+(\\d+)`).exec(s) ?? [0, 0])[1]);
  return { rss: kb('VmRSS'), hwm: kb('VmHWM') };
}
function cpu(pid) {
  const f = readFileSync(`/proc/${pid}/stat`, 'utf8').split(') ')[1].split(' ');
  return (Number(f[11]) + Number(f[12])) / TICK; // utime + stime, seconds
}
function dataDir(pid) {
  for (const fd of readdirSync(`/proc/${pid}/fd`)) {
    try {
      const l = readlinkSync(`/proc/${pid}/fd/${fd}`);
      if (l.endsWith('/plenty.db')) return dirname(l);
    } catch {}
  }
  return null;
}
function du(p) {
  let n = 0;
  const st = statSync(p);
  if (!st.isDirectory()) return st.blocks * 512;
  for (const e of readdirSync(p)) n += du(join(p, e));
  return n;
}
function files(p, pre = '') {
  const out = {};
  for (const e of readdirSync(p)) {
    const f = join(p, e);
    const st = statSync(f);
    if (st.isDirectory()) Object.assign(out, files(f, pre + e + '/'));
    else out[pre + e] = st.size;
  }
  return out;
}
// samples RSS and CPU every 100 ms while fn runs
async function sampled(pid, fn) {
  let peak = 0;
  const c0 = cpu(pid);
  const t0 = Date.now();
  const iv = setInterval(() => { try { peak = Math.max(peak, mem(pid).rss); } catch {} }, 100);
  try { await fn(); } finally { clearInterval(iv); }
  const secs = (Date.now() - t0) / 1000;
  const used = cpu(pid) - c0;
  return { seconds: +secs.toFixed(1), cpuSeconds: +used.toFixed(2), cpuAvgCores: +(used / secs).toFixed(2), peakRssMB: +(peak / 1024).toFixed(1) };
}

// ---- made-up data: a realistic year for one person (see the doc for why these counts)
const pad = (s, n) => (s + ' ').repeat(Math.ceil(n / (s.length + 1))).slice(0, n);
const YEAR = {
  contacts:  { n: 300,   make: (i) => ({ name: `Made Up Person ${i}`, phones: [{ n: `0400 000 ${String(i).padStart(3, '0')}`, kind: 'mobile' }], emails: [`person${i}@example.org`], birthday: '1990-01-01', note: pad('made up note', 60), groups: ['Family'] }) },
  calls:     { n: 1800,  make: (i) => ({ number: `0400 000 ${String(i % 300).padStart(3, '0')}`, at: 1790000000000 + i * 17280000, seconds: 90 + (i % 300), kind: ['in', 'out', 'missed'][i % 3] }) },
  messages:  { n: 11000, make: (i) => ({ thread: `t${i % 40}`, from: i % 2 ? 'me' : `0400 000 ${String(i % 40).padStart(3, '0')}`, at: 1790000000000 + i * 2867000, text: pad('See you at the shops after work, bring the list', 40 + (i % 120)), read: true }) },
  calendars: { n: 3,     make: (i) => ({ name: `Made up calendar ${i}`, colour: '#3366cc' }) },
  events:    { n: 250,   make: (i) => ({ calendar: 'cal0', title: pad('Made up appointment', 30), start: 1790000000000 + i * 126000000, end: 1790000000000 + i * 126000000 + 3600000, place: 'Made Up Street', notes: pad('bring the forms', 80), alarms: [15] }) },
  notes:     { n: 120,   make: (i) => ({ path: `Notes/Note ${i}.md`, text: pad('A made up note with a few lines of writing in it', 1500) }) },
  todo:      { n: 600,   make: (i) => ({ title: pad('Buy something made up', 25), list: `l${i % 6}`, done: i % 3 === 0, due: 1790000000000 + i * 52000000 }) },
  recipes:   { n: 60,    make: (i) => ({ title: `Made up recipe ${i}`, ingredients: Array.from({ length: 10 }, (_, k) => `${k + 1} cup made up thing`), steps: Array.from({ length: 8 }, () => pad('Stir it and wait a bit', 90)), serves: 4 }) },
  mealplan:  { n: 365,   make: (i) => ({ day: i, meals: [{ recipe: `r${i % 60}`, slot: 'dinner' }] }) },
  bookmarks: { n: 400,   make: (i) => ({ url: `https://example.org/made-up/page/${i}`, title: pad('A made up page title', 40), folder: `f${i % 12}`, tags: ['made-up'] }) },
  settings:  { n: 40,    make: (i) => ({ app: `app${i}`, values: Object.fromEntries(Array.from({ length: 25 }, (_, k) => [`key${k}`, k % 2 ? true : 'value'])) }) },
  alarms:    { n: 12,    make: (i) => ({ time: '06:30', days: [1, 2, 3, 4, 5], label: 'Made up alarm', on: true }) },
  health:    { n: 3650,  make: (i) => ({ kind: ['food', 'water', 'sleep', 'workout', 'weight'][i % 5], at: 1790000000000 + i * 8640000, value: 100 + (i % 50), note: i % 5 === 0 ? pad('made up meal', 30) : '' }) },
  budget:    { n: 1200,  make: (i) => ({ amount: -(5 + (i % 90)), what: pad('Made up shop', 20), category: `c${i % 15}`, at: 1790000000000 + i * 26000000 }) },
  news:      { n: 3000,  make: (i) => ({ kind: i < 60 ? 'feed' : 'read', url: `https://example.org/feed/${i % 60}/story/${i}`, at: 1790000000000 + i * 10500000 }) },
  codes:     { n: 50,    make: (i) => ({ kind: 'code', text: `MADEUP${i}`, format: 'QR_CODE', title: 'Made up code' }) },
  wallet:    { n: 20,    make: (i) => ({ name: `Made up card ${i}`, number: `0000${i}`, format: 'CODE_128' }) },
  warranties:{ n: 15,    make: (i) => ({ item: `Made up kettle ${i}`, bought: '2026-01-01', months: 24 }) },
};
const SHARED = new Set(['calendars', 'events', 'todo', 'recipes', 'mealplan', 'notes']);
// everyday edits across the year: notes 5 versions each, to-dos ticked, events moved; some things deleted
const EDITS = { notes: 4, todo: 1, events: 1, contacts: 1 };
const DELETE_SHARE = { messages: 0.05, todo: 0.2, notes: 0.05, bookmarks: 0.05, news: 0.1 };

async function push(p, changes) {
  for (let i = 0; i < changes.length; i += 200) {
    for (let tries = 0; ; tries++) {
      const r = await p.call('POST', '/api/v1/sync', { lastWins: true, changes: changes.slice(i, i + 200) });
      if (r.status === 200) break;
      if (r.status === 429 && tries < 20) { await new Promise((ok) => setTimeout(ok, 1000)); continue; }
      throw new Error(`sync ${r.status} ${JSON.stringify(r.json).slice(0, 300)}`);
    }
  }
}
async function pullAll(p, colls, since = {}) {
  let n = 0;
  for (const c of colls) {
    let s = since[c] ?? 0;
    for (;;) {
      const r = await p.call('GET', `/api/v1/sync?c=${c}&since=${s}&limit=500`);
      if (r.status !== 200) throw new Error(`pull ${c} ${r.status}`);
      n += r.json.changes.length;
      if (!r.json.more) { since[c] = r.json.until ?? s; break; }
      s = r.json.until;
    }
  }
  return n;
}

const results = { households: [] };
for (const people of (process.env.MEASURE_PEOPLE ?? '2,4,8').split(',').map(Number)) {
  const before = new Set(serverPids());
  const T = await startServer();
  const pid = serverPids().find((x) => !before.has(x));
  const dir = dataDir(pid);
  await new Promise((ok) => setTimeout(ok, 3000));
  const h = { people, idle: mem(pid), dataDir: dir };
  log(`== ${people} people: pid ${pid}, data ${dir}, idle RSS ${(h.idle.rss / 1024).toFixed(1)} MB`);
  const phones = [];
  // each person: a phone (every app in one group) and a tablet
  h.join = await sampled(pid, async () => {
    for (let k = 0; k < people; k++) {
      const name = `Made Up ${k}`;
      const a = await joinAs(T, name, k === 0 ? { person: T.adminId, app: 'talk', group: `phone${k}` } : { app: 'talk', group: `phone${k}` });
      const b = await joinAs(T, name, { person: a.person, app: 'notes', group: `tablet${k}` });
      phones.push({ k, a, b });
    }
  });
  // a year of each person's data
  const sizeEmpty = du(dir);
  h.seed = await sampled(pid, async () => {
    await Promise.all(phones.map(async ({ k, a }) => {
      for (const [c, { n, make }] of Object.entries(YEAR)) {
        const ch = Array.from({ length: n }, (_, i) => ({ c, id: `${c}-${k}-${i}`, share: SHARED.has(c) && i % 2 ? 'household' : 'private', data: make(i) }));
        await push(a, ch);
        for (let e = 0; e < (EDITS[c] ?? 0); e++) {
          await push(a, ch.map((x) => ({ ...x, data: { ...x.data, edited: e + 1 } })));
        }
        const del = DELETE_SHARE[c] ?? 0;
        if (del) await push(a, ch.filter((_, i) => i < n * del).map((x) => ({ c, id: x.id, deleted: true })));
      }
    }));
  });
  const colls = Object.keys(YEAR);
  // every device's first full sync at once (a new phone each), then 5 rounds of everyone syncing a little at once
  h.fullSync = await sampled(pid, async () => {
    await Promise.all(phones.flatMap(({ a, b }) => [pullAll(a, colls), pullAll(b, colls)]));
  });
  const cursors = phones.flatMap(({ a, b }) => [[a, {}], [b, {}]]);
  await Promise.all(cursors.map(([p, s]) => pullAll(p, colls, s)));
  h.rounds = await sampled(pid, async () => {
    for (let r = 0; r < 5; r++) {
      await Promise.all(cursors.map(async ([p, s], i) => {
        await push(p, Array.from({ length: 5 }, (_, j) => ({ c: 'messages', id: `round-${r}-${i}-${j}`, share: 'private', data: { text: 'Made up reply', at: Date.now() } })));
        await pullAll(p, colls, s);
      }));
    }
  });
  // the nightly work and a backup
  const sizeSeeded = du(dir);
  h.backup = await sampled(pid, async () => {
    const r = await T.web('POST', '/api/v1/web/backups', {});
    if (r.status !== 200) log(`backup ${r.status} ${JSON.stringify(r.json).slice(0, 200)}`);
  });
  h.after = mem(pid);
  h.cpuTotal = cpu(pid);
  h.disk = { emptyBytes: sizeEmpty, seededBytes: sizeSeeded, afterBackupBytes: du(dir), files: files(dir) };
  h.recordsPerPerson = Object.values(YEAR).reduce((n, x) => n + x.n, 0);
  const q = (sql) => execFileSync('sqlite3', ['-json', '-readonly', join(dir, 'plenty.db'), sql]).toString() || '[]';
  h.db = {
    records: JSON.parse(q('SELECT coll, count(*) AS n, sum(deleted) AS deleted, sum(length(data)) AS dataBytes FROM records GROUP BY coll')),
    versions: JSON.parse(q('SELECT coll, count(*) AS n, sum(length(data)) AS dataBytes FROM versions GROUP BY coll')),
    pages: JSON.parse(q('SELECT page_count * page_size AS bytes FROM pragma_page_count(), pragma_page_size()')),
    tables: JSON.parse(q("SELECT name, sum(pgsize) AS bytes FROM dbstat GROUP BY name ORDER BY bytes DESC LIMIT 15")),
  };
  try { h.disk.backupsBytes = du(join(dir, 'backups')); } catch { h.disk.backupsBytes = null; }
  log(JSON.stringify({ ...h, disk: { ...h.disk, files: undefined } }));
  results.households.push(h);
  writeFileSync(`${OUT}/dir-${people}.txt`, dir);
  // keep the server running for the workflow's sqlite look, then stop it
  if (process.env.MEASURE_KEEP !== '1') await T.close();
}
writeFileSync(`${OUT}/results.json`, JSON.stringify(results, null, 2));
log('done');
process.exit(0);
