20261213 · Plenty Connect data folder · 1.0.0

# The data folder (`/data`)

Everything Plenty Connect keeps, as today's Node server (0.22.0) writes it. The Rust server opens this folder **exactly as it is**, and after the Rust server has used it, the Node server must still open it (Rust outline §1, promise 3). Written from `src/store.mjs`, `src/backup.mjs`, `src/restore.mjs`, `src/parcels.mjs`, `src/maps.mjs`, `src/music.mjs`, `src/plants.mjs`, `src/ha.mjs` and `src/restock.mjs`. If this page and the Node code disagree, the Node code is right and this page is fixed.

## The rules for the Rust server

1. **No new tables, columns, indexes or `meta` keys, and no changed meanings,** until the Node server is retired (Phase 7).
2. **A fresh folder is made exactly as Node makes it:** the same `CREATE TABLE IF NOT EXISTS` lines, then the same added columns **in the same order** (so `PRAGMA table_info` lists the same columns in the same places), the same indexes, and the same one-time `meta` flags set (`household-links`, `file-refs`, `file-people`, `parents`). Then the Node server opening a folder the Rust server made sees nothing to do.
3. **An existing folder:** the Rust server runs the same "create if missing / add column if missing" steps, which on today's folders change nothing. Sealing values a server from before 0.20.0 left plain is **not** ported (every running server has done it; `test/node-only.test.mjs`).
4. **Modes on every start** (best effort; a folder it doesn't own is left alone): files `0600`, folders `0700` (list below).
5. **Write files atomically** as Node does (`src/files.mjs` `atomicWriteSync`: write in `tmp/`, then rename).
6. The SQLite file format is shared: Node 22.23 uses SQLite **3.51.2**. The Rust server's bundled SQLite must be 3.51.2 or newer.

## What's in the folder

| Name | Mode | What |
|---|---|---|
| `plenty.db`, `plenty.db-wal`, `plenty.db-shm` | 0600 | The database (below) |
| `keys.json` | 0600 | The server's keys (below) |
| `files/` | 0700 | Files by hash, sealed: `files/<hash>` (one sealed blob), or big ones in pieces `files/<hash>.p000000`, `.p000001`, … (`files.pieces` says how many) |
| `uploads/` | 0700 | Big uploads in progress: `uploads/<upload id>.p000000`, … each piece sealed. Dropped after 7 days unused |
| `phone-backups/` | 0700 | Phones' own backup files: `phone-backups/<id>`, sealed. The last 10 per app per phone |
| `parcels/` | 0700 | Plenty Files and Gallery parcels: `parcels/<parcel id>`, **exactly the bytes the phone sent** (sealed on the phone; the server can't read them). A body shared by several parcels is kept once, under the first parcel's id (`parcels.body`) |
| `maps/` | 0700 | Plenty Maps regions: `maps/<Name>.mwm`, plain (public map data). Who added each, and its version, are in `meta` `maps` |
| `backups/` | 0700 | Nightly server backups: `backups/<YYYY-MM-DD>/plenty.db` (made with `VACUUM INTO`: record data stays sealed), `backups/<date>/files/` (hard links to `files/`), and `backups/<date>/restock.rsb` (Restock's backup, locked, starts `RSB3`). `keys.json` is never copied into a backup |
| `tmp/` | 0700 | Half-written files (renamed into place when done) |
| `restock/` | (Restock's) | Restock's own server's data folder, written by `vendor/restock` (its own format; the Rust server's helper program keeps using it as it is) |
| `restore-pending.json` | 0600 | A backup to put back on the next start (`{ "date": … }`), then removed |
| `before-restore-<time>/` | | What was there before a backup was put back (`plenty.db` and `files/`), kept aside. `<time>` is an ISO time with `:` and `.` made `-` |
| `reset-passphrase` | | Made by an admin on the NAS to start a recovery: the minute's work logs a recovery code, then it's removed |
| `restock-moving.rsb` | | A Restock server's backup uploaded from the web page, waiting to be moved in |

## `keys.json`

One JSON object, written atomically, 0600:

| Field | What |
|---|---|
| `serverId` | `srv_` + 12 random bytes in base64url. Made once |
| `dataKey` | 32 bytes, base64url: the data key (AES-256-GCM) for everything sealed below. **Absent** when `PLENTY_DATA_KEY_FILE` holds it |
| `dataKeyFromFile` | `true` when the key is in `PLENTY_DATA_KEY_FILE` |
| `boxKey` | The P-256 key for the encrypted link with phones (`src/box.mjs` `newBoxKey`) |
| `loginSecret` | 32 random bytes, base64url (web sign-ins) |

`PLENTY_DATA_KEY_FILE`: a file holding the 32-byte key in base64url. If `keys.json` still has a `dataKey`, it must be the same key: then `dataKey` is removed from `keys.json` and `dataKeyFromFile` set. A different key is refused with: "PLENTY_DATA_KEY_FILE holds a different key from <file>. To move the key off the data disk, put keys.json's dataKey in that file." A key that isn't 32 bytes: "PLENTY_DATA_KEY_FILE must hold a 32-byte key in base64url." A damaged `keys.json`: "<file> is damaged. Restore it from a backup: without it the server can't read its data."

## Sealing

- **A sealed blob:** AES-256-GCM under the data key: `iv (12 bytes) | tag (16) | ciphertext`, with an **AAD label** tying it to where it belongs (below).
- **Sealed text in a column:** `"s1:" + base64url(blob)`. A value without `s1:` is read as it is.
- **Sealed `meta` values:** `{"$sealed": base64url(blob)}` as JSON, label `meta/<k>`. Only `rev` is plain JSON.

| What | Where | Label |
|---|---|---|
| A record's data (JSON) | `records.data`, `versions.data` | `<coll>/<id>` |
| The household's settings and the rest of `meta` | `meta.v` | `meta/<k>` |
| A person's name | `people.name` | `person-name` |
| A phone's name, its last address | `devices.name`, `devices.ip` | `device-name`, `device-ip` |
| The audit log's detail (JSON) | `log.detail` | `log` |
| A phone backup's name | `phone_backups.name` | `backup-name` |
| A phone backup's bytes | `phone-backups/<id>` | `phone-backup/<id>` |
| A file | `files/<hash>` | `file/<hash>` |
| A file's piece *i* | `files/<hash>.p<6 digits>`, `uploads/<id>.p<6 digits>` | `file/<hash>/<i>` |
| A calendar or public link's token (to show its owner again) | `feeds.sealed` | `feed-token` |
| A parcel's wrapped keys (JSON), its sealed name | `parcels.keys`, `parcels.name` | `parcel-keys/<id>`, `parcel-name/<id>` |
| What someone's playing | `nowplaying.data` | `nowplaying/<person>/<device id>` |
| Home Assistant's token | inside `meta` `house` | `ha-token` |
| Lidarr, Music Assistant, Odesli keys; a Jellyfin server's key | inside `meta` `house` | `lidarr-key`, `ma-token`, `odesli-key`, `jf-key/<server id>` |
| Pl@ntNet and the plant AI's keys | inside `meta` `house` | `plantnet-key`, `plants-ai-key` |

Hashes kept instead of secrets: `feeds.token` is base64url(SHA-256(token)); `invites.hash` and `sessions.hash` likewise hold hashes, never the code or cookie.

## The database

`PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;` on every open (no foreign keys are declared). Opened through Node's `node:sqlite` with its defaults otherwise.

### Tables (columns in order; ⁺ added after the table was first made, in this order)

| Table | Columns |
|---|---|
| `meta` | `k` TEXT PK, `v` TEXT |
| `people` | `id` TEXT PK, `name` TEXT NOT NULL, `admin` INTEGER NOT NULL DEFAULT 0, `added` INTEGER NOT NULL, ⁺`pass` TEXT, ⁺`leave_at` INTEGER, ⁺`gone` INTEGER, ⁺`feeds_off` INTEGER |
| `devices` | `id` TEXT PK, `person` TEXT NOT NULL, `name` TEXT NOT NULL, `pub` TEXT NOT NULL, `app` TEXT, `version` TEXT, `apps` TEXT NOT NULL DEFAULT '{}', `added` INTEGER NOT NULL, `seen` INTEGER, `ip` TEXT, `synced` INTEGER, `removed` INTEGER, ⁺`grp` TEXT, ⁺`install` TEXT, ⁺`replaced_by` TEXT, ⁺`sig` INTEGER, ⁺`colls` TEXT |
| `invites` | `hash` TEXT PK, `person` TEXT, `made` INTEGER NOT NULL, `expires` INTEGER NOT NULL, `used_by` TEXT |
| `records` | `coll` TEXT NOT NULL, `id` TEXT NOT NULL, `owner` TEXT NOT NULL, `share` TEXT NOT NULL DEFAULT 'private', `rev` INTEGER NOT NULL, `deleted` INTEGER NOT NULL DEFAULT 0, `updated` INTEGER NOT NULL, `by` TEXT, `data` BLOB, PK (`coll`, `id`) |
| `files` | `hash` TEXT PK, `size` INTEGER NOT NULL, `type` TEXT, `owner` TEXT NOT NULL, `added` INTEGER NOT NULL, ⁺`unused` INTEGER, ⁺`pieces` INTEGER |
| `sessions` | `hash` TEXT PK, `made` INTEGER NOT NULL, `expires` INTEGER NOT NULL, `label` TEXT, ⁺`person` TEXT, ⁺`seen` INTEGER |
| `log` | `ts` INTEGER NOT NULL, `kind` TEXT NOT NULL, `detail` TEXT |
| `versions` | `coll` TEXT NOT NULL, `id` TEXT NOT NULL, `rev` INTEGER NOT NULL, `saved` INTEGER NOT NULL, `by` TEXT, `data` BLOB NOT NULL, PK (`coll`, `id`, `rev`) |
| `nonces` | `k` TEXT PK, `expires` INTEGER NOT NULL |
| `hidden` | `coll` TEXT NOT NULL, `id` TEXT NOT NULL, `person` TEXT NOT NULL, `rev` INTEGER NOT NULL, PK (`coll`, `id`, `person`) |
| `feeds` | `token` TEXT PK, `coll` TEXT NOT NULL, `id` TEXT NOT NULL, `owner` TEXT NOT NULL, `made` INTEGER NOT NULL, `used` INTEGER, ⁺`sealed` TEXT, ⁺`expires` INTEGER, ⁺`mode` TEXT, ⁺`off` INTEGER |
| `phone_backups` | `id` TEXT PK, `device` TEXT NOT NULL, `app` TEXT NOT NULL, `made` INTEGER NOT NULL, `size` INTEGER NOT NULL, `name` TEXT |
| `file_refs` | `hash` TEXT NOT NULL, `coll` TEXT NOT NULL, `id` TEXT NOT NULL, PK (`hash`, `coll`, `id`) |
| `parents` | `coll` TEXT NOT NULL, `id` TEXT NOT NULL, `parent` TEXT NOT NULL, PK (`coll`, `id`) |
| `file_people` | `hash` TEXT NOT NULL, `person` TEXT NOT NULL, PK (`hash`, `person`) |
| `uploads` | `id` TEXT PK, `device` TEXT NOT NULL, `person` TEXT NOT NULL, `sha` TEXT NOT NULL, `size` INTEGER NOT NULL, `type` TEXT, `received` INTEGER NOT NULL DEFAULT 0, `started` INTEGER NOT NULL, `updated` INTEGER NOT NULL |
| `inbox_keys` | `device` TEXT PK, `key` TEXT NOT NULL, `app` TEXT, `added` INTEGER NOT NULL |
| `parcels` | `id` TEXT PK, `from_person` TEXT NOT NULL, `from_device` TEXT NOT NULL, `to_person` TEXT NOT NULL, `keys` TEXT NOT NULL, `name` TEXT NOT NULL, `size` INTEGER NOT NULL, `sha` TEXT NOT NULL, `sent` INTEGER NOT NULL, `expires` INTEGER NOT NULL, `uploaded` INTEGER, ⁺`body` TEXT |
| `nowplaying` | `person` TEXT NOT NULL, `device` TEXT NOT NULL, `at` INTEGER NOT NULL, `data` BLOB NOT NULL, PK (`person`, `device`) |
| `dropped` | `coll` TEXT NOT NULL, `id` TEXT NOT NULL, `rev` INTEGER NOT NULL, `at` INTEGER NOT NULL, `by` TEXT, PK (`coll`, `id`) (0.35.5, the Rust server only: what the web page deleted from Plenty Connect only; `rev` is the delete's. A row goes when the record is live again. Older servers going back don't read it, and take phones' sends of those records again) |

**The order Node makes them in** (`openStore`): the first 16 tables and their indexes in one `SCHEMA` block (`meta` … `file_people`, as listed), then the added columns: `people.pass`, `sessions.person`, `devices.grp`, `people.leave_at`, `people.gone`, `devices.install`, `devices.replaced_by`, `files.unused` (setting `unused = now` for files no record uses), `files.pieces`, `devices.sig`, `feeds.sealed`, `sessions.seen`; then the `uploads` table; then `devices.colls`, `feeds.expires`, `feeds.mode`, `feeds.off`, `people.feeds_off`; then `inbox_keys`, `parcels` with its two indexes, and `nowplaying`; then `parcels.body`; then (0.35.5, Rust only) `dropped` and its index.

### Indexes

`records_rev` ON `records (rev)` · `hidden_rev` ON `hidden (rev)` · `file_refs_record` ON `file_refs (coll, id)` · `parents_parent` ON `parents (coll, parent)` · `parcels_to` ON `parcels (to_person)` · `parcels_from` ON `parcels (from_person)` · `dropped_rev` ON `dropped (rev)` (0.35.5).

### `meta` keys

| Key | What |
|---|---|
| `rev` | The household's change counter (plain JSON number) |
| `house` | The household's settings: its name, addresses, backups' keep choice, app switches, Home Assistant, Music, Plants and the rest (sealed) |
| `maps` | Map regions: `{ regions: { <name>: { version, added, by, person, admin } }, preferServer }` |
| `links` | Calendar links' refresh state |
| `setup_code` | The setup code for a server not set up yet (sealed), unless `PLENTY_SETUP_CODE` gives it |
| `household-links`, `file-refs`, `file-people`, `parents` | One-time steps done (`true`) |

### What stays readable in `plenty.db`

Ids, owners and shares, times, sizes, file types, app keys and versions, and the hashes above. Everything people wrote or named is sealed (`SECURITY.md` has the list for people).

## Checking a copy

`plenty-connect check <folder>` prints a read-only summary (until 0.35.0 the Node server's `tools/data-summary.mjs` printed the same one, and CI compared them): each table's rows and columns, the indexes, the `meta` keys, and whether everything sealed opens with the data key. Counts only, never a name. They agree on Plenty Core's backup vector (`vectors/backup/`) and on a folder filled by the black-box helpers (13 December 2026); CI compares them on every push (`.github/workflows/rust-server.yml`).
