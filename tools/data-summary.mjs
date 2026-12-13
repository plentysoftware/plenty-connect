// Plenty Connect data summary: READ ONLY. Changes nothing in the data folder.
//
//   node tools/data-summary.mjs [data folder]         (default: DATA_DIR, or /data)
//
// Prints counts only (never a name, a title or anything people wrote): each table's rows and columns, the meta keys,
// and whether everything sealed opens with the data key. The Rust server's `plenty-connect check [data folder]`
// prints exactly the same text (server/docs/DATA.md), so the two can be compared on any copy of a data folder.
import { DatabaseSync } from 'node:sqlite';
import { readFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { open, openText } from '../src/store.mjs';

const DATA = process.argv[2] ?? process.env.DATA_DIR ?? '/data';
const keys = JSON.parse(readFileSync(join(DATA, 'keys.json'), 'utf8'));
const key = process.env.PLENTY_DATA_KEY_FILE ? Buffer.from(readFileSync(process.env.PLENTY_DATA_KEY_FILE, 'utf8').trim(), 'base64url') : Buffer.from(keys.dataKey ?? '', 'base64url');
const db = new DatabaseSync(join(DATA, 'plenty.db'), { readOnly: true });

const TABLES = ['meta', 'people', 'devices', 'invites', 'records', 'files', 'sessions', 'log', 'versions', 'nonces', 'hidden', 'feeds', 'phone_backups', 'file_refs', 'parents', 'file_people', 'uploads', 'inbox_keys', 'parcels', 'nowplaying'];
const out = [];
const p = (s) => out.push(s);
const opens = (blob, label) => {
  try {
    open(key, blob, label);
    return true;
  } catch {
    return false;
  }
};
const textOpens = (v, label) => v == null || !String(v).startsWith('s1:') || openText(key, v, label) !== v;

p('Plenty Connect data summary (read only)');
p(`keys.json: serverId ${keys.serverId ? 'yes' : 'no'}, data key ${keys.dataKey ? 'in keys.json' : keys.dataKeyFromFile ? 'in PLENTY_DATA_KEY_FILE' : 'missing'}, boxKey ${keys.boxKey ? 'yes' : 'no'}, loginSecret ${keys.loginSecret ? 'yes' : 'no'}`);
const have = new Set(db.prepare("SELECT name FROM sqlite_master WHERE type = 'table'").all().map((r) => r.name));
for (const t of TABLES) {
  if (!have.has(t)) {
    p(`table ${t}: missing`);
    continue;
  }
  const n = db.prepare(`SELECT COUNT(*) AS n FROM ${t}`).get().n;
  const cols = db.prepare(`PRAGMA table_info(${t})`).all().map((c) => c.name).join(',');
  p(`table ${t}: ${n} rows; ${cols}`);
}
const extra = [...have].filter((t) => !TABLES.includes(t) && !t.startsWith('sqlite_')).sort();
p(`other tables: ${extra.length ? extra.join(',') : 'none'}`);
const idx = db.prepare("SELECT name FROM sqlite_master WHERE type = 'index' AND name NOT LIKE 'sqlite_%' ORDER BY name").all().map((r) => r.name);
p(`indexes: ${idx.join(',')}`);

const meta = db.prepare('SELECT k, v FROM meta ORDER BY k').all();
let metaOpen = 0;
for (const m of meta) {
  let v = null;
  try {
    v = JSON.parse(m.v);
  } catch {
    /* not JSON */
  }
  if (m.k === 'rev' || (v && typeof v.$sealed === 'string' && opens(Buffer.from(v.$sealed, 'base64url'), `meta/${m.k}`))) metaOpen++;
}
p(`meta: ${meta.map((m) => m.k).join(',')}; ${metaOpen} of ${meta.length} open`);

const count = (rows, ok) => `${rows.filter(ok).length} of ${rows.length}`;
const people = db.prepare('SELECT name, admin FROM people').all();
p(`people: ${people.length} (${people.filter((x) => x.admin).length} admins); names open ${count(people, (x) => textOpens(x.name, 'person-name'))}`);
const devices = db.prepare('SELECT name, ip, removed FROM devices').all();
p(`devices: ${devices.length} (${devices.filter((d) => d.removed).length} removed); names open ${count(devices, (d) => textOpens(d.name, 'device-name'))}; addresses open ${count(devices, (d) => textOpens(d.ip, 'device-ip'))}`);
const records = db.prepare('SELECT coll, id, deleted, data FROM records ORDER BY coll').all();
const live = records.filter((r) => !r.deleted);
const byColl = {};
for (const r of live) byColl[r.coll] = (byColl[r.coll] ?? 0) + 1;
p(`records: ${live.length} live, ${records.length - live.length} deleted; data opens ${count(live.filter((r) => r.data != null), (r) => opens(r.data, `${r.coll}/${r.id}`))}`);
p(`records by collection: ${Object.entries(byColl).map(([c, n]) => `${c} ${n}`).join(', ') || 'none'}`);
const versions = db.prepare('SELECT coll, id, data FROM versions').all();
p(`versions: ${versions.length}; open ${count(versions, (v) => opens(v.data, `${v.coll}/${v.id}`))}`);
const log = db.prepare('SELECT detail FROM log').all();
p(`log: ${log.length}; open ${count(log, (l) => textOpens(l.detail, 'log'))}`);
const feeds = db.prepare('SELECT sealed FROM feeds').all();
p(`feeds: ${feeds.length}; tokens open ${count(feeds, (f) => textOpens(f.sealed, 'feed-token'))}`);
const backups = db.prepare('SELECT name FROM phone_backups').all();
p(`phone backups: ${backups.length}; names open ${count(backups, (b) => textOpens(b.name, 'backup-name'))}`);
const files = db.prepare('SELECT hash, pieces FROM files').all();
p(`files: ${files.length} (${files.filter((f) => f.pieces).length} in pieces); on disk ${count(files, (f) => existsSync(join(DATA, 'files', f.pieces ? `${f.hash}.p000000` : f.hash)))}`);
const parcels = db.prepare('SELECT id, keys, name FROM parcels').all();
p(`parcels: ${parcels.length}; keys and names open ${count(parcels, (x) => textOpens(x.keys, `parcel-keys/${x.id}`) && textOpens(x.name, `parcel-name/${x.id}`))}`);
const np = db.prepare('SELECT person, device, data FROM nowplaying').all();
p(`now playing: ${np.length}; open ${count(np, (x) => opens(x.data, `nowplaying/${x.person}/${x.device}`))}`);
db.close();
console.log(out.join('\n'));
