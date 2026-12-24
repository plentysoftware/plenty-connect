//! Everything kept in the data folder, opened exactly as the Node server opens it (`src/store.mjs`,
//! `server/docs/DATA.md`): the same `keys.json`, the same tables and columns in the same order, the same modes, the
//! same sealing. Nothing here adds anything the Node server wouldn't (DATA.md, "The rules for the Rust server").

use crate::clock::Clock;
use crate::error::not_sealed;
use crate::json;
use p256::SecretKey;
use plenty_crypto::atrest;
use plenty_crypto::encoding::{b64u, unb64u};
use plenty_crypto::keys::{self, Key};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// Seals bytes for a column or file (Plenty Core's `atrest::seal`), in the store's own error: a value that can't be
/// sealed is never written (`error::not_sealed`).
pub fn seal_bytes(key: &Key, plain: &[u8], label: &str) -> Result<Vec<u8>, rusqlite::Error> {
    atrest::seal(key, plain, label).map_err(not_sealed)
}

/// Seals text for a column (Plenty Core's `atrest::seal_text`), in the store's own error.
pub fn seal_column(key: &Key, text: &str, label: &str) -> Result<String, rusqlite::Error> {
    atrest::seal_text(key, text, label).map_err(not_sealed)
}

/// Something wrong with the data folder, in plain words (the Node server's where it has them).
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// keys.json isn't JSON.
    #[error(
        "{0} is damaged. Restore it from a backup: without it the server can't read its data."
    )]
    KeysDamaged(String),
    /// PLENTY_DATA_KEY_FILE isn't a 32-byte key.
    #[error("PLENTY_DATA_KEY_FILE must hold a 32-byte key in base64url.")]
    KeyFileBad,
    /// PLENTY_DATA_KEY_FILE holds another key.
    #[error("PLENTY_DATA_KEY_FILE holds a different key from {0}. To move the key off the data disk, put keys.json's dataKey in that file.")]
    KeyFileDiffers(String),
    /// A folder from before 0.9.3, which only the Node server can bring up to date.
    #[error("This data folder is from a Plenty Connect older than 0.9.3. Start the Node server on it once first, then this one.")]
    TooOld,
    /// Reading or writing the folder.
    #[error("The data folder can't be used: {0}")]
    Io(#[from] std::io::Error),
    /// The database.
    #[error("The database can't be used: {0}")]
    Db(#[from] rusqlite::Error),
    /// The server's own box key.
    #[error("keys.json's boxKey can't be read. Restore it from a backup.")]
    BoxKey,
}

/// The tables Node makes first, in one block (`store.mjs` `SCHEMA`), word for word.
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta (k TEXT PRIMARY KEY, v TEXT);
CREATE TABLE IF NOT EXISTS people (id TEXT PRIMARY KEY, name TEXT NOT NULL, admin INTEGER NOT NULL DEFAULT 0, added INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS devices (
  id TEXT PRIMARY KEY, person TEXT NOT NULL, name TEXT NOT NULL, pub TEXT NOT NULL, app TEXT, version TEXT,
  apps TEXT NOT NULL DEFAULT '{}', added INTEGER NOT NULL, seen INTEGER, ip TEXT, synced INTEGER, removed INTEGER);
CREATE TABLE IF NOT EXISTS invites (hash TEXT PRIMARY KEY, person TEXT, made INTEGER NOT NULL, expires INTEGER NOT NULL, used_by TEXT);
CREATE TABLE IF NOT EXISTS records (
  coll TEXT NOT NULL, id TEXT NOT NULL, owner TEXT NOT NULL, share TEXT NOT NULL DEFAULT 'private',
  rev INTEGER NOT NULL, deleted INTEGER NOT NULL DEFAULT 0, updated INTEGER NOT NULL, by TEXT, data BLOB,
  PRIMARY KEY (coll, id));
CREATE INDEX IF NOT EXISTS records_rev ON records (rev);
CREATE TABLE IF NOT EXISTS files (hash TEXT PRIMARY KEY, size INTEGER NOT NULL, type TEXT, owner TEXT NOT NULL, added INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS sessions (hash TEXT PRIMARY KEY, made INTEGER NOT NULL, expires INTEGER NOT NULL, label TEXT);
CREATE TABLE IF NOT EXISTS log (ts INTEGER NOT NULL, kind TEXT NOT NULL, detail TEXT);
CREATE TABLE IF NOT EXISTS versions (coll TEXT NOT NULL, id TEXT NOT NULL, rev INTEGER NOT NULL, saved INTEGER NOT NULL, by TEXT, data BLOB NOT NULL, PRIMARY KEY (coll, id, rev));
CREATE TABLE IF NOT EXISTS nonces (k TEXT PRIMARY KEY, expires INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS hidden (coll TEXT NOT NULL, id TEXT NOT NULL, person TEXT NOT NULL, rev INTEGER NOT NULL, PRIMARY KEY (coll, id, person));
CREATE INDEX IF NOT EXISTS hidden_rev ON hidden (rev);
CREATE TABLE IF NOT EXISTS feeds (token TEXT PRIMARY KEY, coll TEXT NOT NULL, id TEXT NOT NULL, owner TEXT NOT NULL, made INTEGER NOT NULL, used INTEGER);
CREATE TABLE IF NOT EXISTS phone_backups (id TEXT PRIMARY KEY, device TEXT NOT NULL, app TEXT NOT NULL, made INTEGER NOT NULL, size INTEGER NOT NULL, name TEXT);
CREATE TABLE IF NOT EXISTS file_refs (hash TEXT NOT NULL, coll TEXT NOT NULL, id TEXT NOT NULL, PRIMARY KEY (hash, coll, id));
CREATE INDEX IF NOT EXISTS file_refs_record ON file_refs (coll, id);
CREATE TABLE IF NOT EXISTS parents (coll TEXT NOT NULL, id TEXT NOT NULL, parent TEXT NOT NULL, PRIMARY KEY (coll, id));
CREATE INDEX IF NOT EXISTS parents_parent ON parents (coll, parent);
CREATE TABLE IF NOT EXISTS file_people (hash TEXT NOT NULL, person TEXT NOT NULL, PRIMARY KEY (hash, person));
";

/// The server's long-term key for the encrypted link.
pub struct BoxKey {
    /// The private half.
    pub secret: SecretKey,
    /// The public half, SPKI.
    pub spki: Vec<u8>,
    /// The public half as keys.json keeps it (base64url).
    pub pub_b64u: String,
}

/// The open data folder.
pub struct Store {
    /// Phones removed since the last request finished, with their app (`onDeviceRemoved`'s hooks run then).
    pub removed: Vec<(String, Option<String>)>,
    /// The folder.
    pub dir: PathBuf,
    /// The database.
    pub db: Connection,
    /// The data key.
    key: Key,
    /// keys.json's serverId.
    pub server_id: String,
    /// The box key.
    pub box_key: BoxKey,
    /// keys.json's loginSecret.
    pub login_secret: Vec<u8>,
    /// What time it is.
    pub clock: Clock,
    /// PLENTY_SETUP_CODE, when given.
    setup_code_env: Option<String>,
    notes: u64,
    /// PLENTY_BACKUP_COPY_DIR (0.35.0): a folder on another disk where each night's backup is really copied.
    pub copy_dir: Option<PathBuf>,
}

/// A phone, as the database keeps it (names opened).
#[derive(Debug, Clone)]
pub struct Device {
    /// Its id (`dev_…`).
    pub id: String,
    /// Whose it is.
    pub person: String,
    /// Its name.
    pub name: String,
    /// Its public key, SPKI base64url.
    pub pub_key: String,
    /// Its app's key.
    pub app: Option<String>,
    /// When it was taken off the server.
    pub removed: Option<i64>,
    /// The device that took over from it.
    pub replaced_by: Option<String>,
    /// The newest signature version it has used.
    pub sig: Option<i64>,
}

/// The days the audit log is kept.
pub const LOG_DAYS: i64 = 90;

impl Store {
    /// Opens (or makes) the data folder at `dir`, as `openStore` does.
    pub fn open(dir: &Path, env: &crate::config::Env, clock: Clock) -> Result<Store, StoreError> {
        let tmp = dir.join("tmp");
        std::fs::create_dir_all(&tmp)?;
        std::fs::create_dir_all(dir.join("files"))?;
        let (keys_json, key) = open_keys(dir, &tmp, env)?;
        let server_id = keys_json
            .get("serverId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let bk = keys_json.get("boxKey").ok_or(StoreError::BoxKey)?;
        let priv_der = bk
            .get("priv")
            .and_then(Value::as_str)
            .and_then(|s| unb64u(s).ok())
            .ok_or(StoreError::BoxKey)?;
        let secret = keys::secret_from_pkcs8(&priv_der).map_err(|_| StoreError::BoxKey)?;
        let pub_b64u = bk
            .get("pub")
            .and_then(Value::as_str)
            .ok_or(StoreError::BoxKey)?
            .to_string();
        let spki = unb64u(&pub_b64u).map_err(|_| StoreError::BoxKey)?;
        let login_secret = keys_json
            .get("loginSecret")
            .and_then(Value::as_str)
            .and_then(|s| unb64u(s).ok())
            .unwrap_or_default();

        let db = Connection::open(dir.join("plenty.db"))?;
        db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
        db.execute_batch(SCHEMA)?;
        lock_down(dir);
        let mut s = Store {
            dir: dir.to_path_buf(),
            db,
            key,
            server_id,
            box_key: BoxKey {
                secret,
                spki,
                pub_b64u,
            },
            login_secret,
            clock,
            setup_code_env: env.get("PLENTY_SETUP_CODE").map(str::to_string),
            notes: 0,
            copy_dir: env
                .get("PLENTY_BACKUP_COPY_DIR")
                .map(str::trim)
                .filter(|d| !d.is_empty())
                .map(PathBuf::from),
            removed: Vec::new(),
        };
        s.add_columns()?;
        s.one_time_steps()?;
        Ok(s)
    }

    fn has_column(&self, table: &str, col: &str) -> Result<bool, rusqlite::Error> {
        let mut st = self
            .db
            .prepare(&format!("SELECT name FROM pragma_table_info('{table}')"))?;
        let names: Result<Vec<String>, _> = st.query_map([], |r| r.get(0))?.collect();
        Ok(names?.iter().any(|n| n == col))
    }

    fn add_column(&self, table: &str, col: &str, ty: &str) -> Result<(), rusqlite::Error> {
        if !self.has_column(table, col)? {
            self.db
                .execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {col} {ty}"))?;
        }
        Ok(())
    }

    /// The columns and tables added over the years, in the Node server's order (DATA.md).
    fn add_columns(&self) -> Result<(), StoreError> {
        let now = self.clock.now();
        self.add_column("people", "pass", "TEXT")?;
        self.add_column("sessions", "person", "TEXT")?;
        self.add_column("devices", "grp", "TEXT")?;
        self.add_column("people", "leave_at", "INTEGER")?;
        self.add_column("people", "gone", "INTEGER")?;
        self.add_column("devices", "install", "TEXT")?;
        self.add_column("devices", "replaced_by", "TEXT")?;
        if !self.has_column("files", "unused")? {
            self.db
                .execute_batch("ALTER TABLE files ADD COLUMN unused INTEGER")?;
            self.db.execute(
                "UPDATE files SET unused = ? WHERE hash NOT IN (SELECT hash FROM file_refs)",
                params![now],
            )?;
        }
        self.add_column("files", "pieces", "INTEGER")?;
        self.add_column("devices", "sig", "INTEGER")?;
        self.add_column("feeds", "sealed", "TEXT")?;
        self.add_column("sessions", "seen", "INTEGER")?;
        self.db.execute_batch(
            "CREATE TABLE IF NOT EXISTS uploads (
    id TEXT PRIMARY KEY, device TEXT NOT NULL, person TEXT NOT NULL, sha TEXT NOT NULL, size INTEGER NOT NULL,
    type TEXT, received INTEGER NOT NULL DEFAULT 0, started INTEGER NOT NULL, updated INTEGER NOT NULL)",
        )?;
        std::fs::create_dir_all(self.dir.join("uploads"))?;
        self.add_column("devices", "colls", "TEXT")?;
        self.add_column("feeds", "expires", "INTEGER")?;
        self.add_column("feeds", "mode", "TEXT")?;
        self.add_column("feeds", "off", "INTEGER")?;
        self.add_column("people", "feeds_off", "INTEGER")?;
        self.db.execute_batch(
            "CREATE TABLE IF NOT EXISTS inbox_keys (device TEXT PRIMARY KEY, key TEXT NOT NULL, app TEXT, added INTEGER NOT NULL);
    CREATE TABLE IF NOT EXISTS parcels (id TEXT PRIMARY KEY, from_person TEXT NOT NULL, from_device TEXT NOT NULL, to_person TEXT NOT NULL,
      keys TEXT NOT NULL, name TEXT NOT NULL, size INTEGER NOT NULL, sha TEXT NOT NULL, sent INTEGER NOT NULL, expires INTEGER NOT NULL, uploaded INTEGER);
    CREATE INDEX IF NOT EXISTS parcels_to ON parcels (to_person);
    CREATE INDEX IF NOT EXISTS parcels_from ON parcels (from_person);
    CREATE TABLE IF NOT EXISTS nowplaying (person TEXT NOT NULL, device TEXT NOT NULL, at INTEGER NOT NULL, data BLOB NOT NULL, PRIMARY KEY (person, device));",
        )?;
        self.add_column("parcels", "body", "TEXT")?;
        // 0.35.5: what the web page deleted from Plenty Connect only (webdelete.rs)
        self.db.execute_batch(crate::webdelete::TABLE)?;
        std::fs::create_dir_all(self.dir.join("parcels"))?;
        Ok(())
    }

    /// The one-time steps Node marks done in `meta`. On today's folders all four are done already; a fresh folder
    /// has nothing for them to change, so they're marked done as Node marks them.
    fn one_time_steps(&mut self) -> Result<(), StoreError> {
        if !self
            .meta_get("household-links")?
            .is_some_and(|v| v == Value::Bool(true))
        {
            self.db.execute_batch("UPDATE records SET owner = 'household' WHERE coll = 'calendars' AND id LIKE 'cal\\_%' ESCAPE '\\' AND by = 'web'")?;
            self.db.execute_batch(
                "UPDATE records SET owner = 'household' WHERE coll = 'events' AND by = 'link'",
            )?;
            self.meta_set("household-links", &Value::Bool(true))?;
        }
        let live: i64 = self.db.query_row(
            "SELECT COUNT(*) FROM records WHERE deleted = 0 AND data IS NOT NULL",
            [],
            |r| r.get(0),
        )?;
        if !self
            .meta_get("file-refs")?
            .is_some_and(|v| v == Value::Bool(true))
        {
            if live > 0 {
                return Err(StoreError::TooOld);
            }
            self.db.execute(
                "UPDATE files SET unused = ? WHERE hash NOT IN (SELECT hash FROM file_refs)",
                params![self.clock.now()],
            )?;
            self.meta_set("file-refs", &Value::Bool(true))?;
        }
        if !self
            .meta_get("file-people")?
            .is_some_and(|v| v == Value::Bool(true))
        {
            self.db.execute_batch(
                "INSERT OR IGNORE INTO file_people (hash, person) SELECT hash, owner FROM files",
            )?;
            self.meta_set("file-people", &Value::Bool(true))?;
        }
        if !self
            .meta_get("parents")?
            .is_some_and(|v| v == Value::Bool(true))
        {
            if live > 0 {
                return Err(StoreError::TooOld);
            }
            self.meta_set("parents", &Value::Bool(true))?;
        }
        Ok(())
    }

    /// A `meta` value, opened (`meta.get`).
    pub fn meta_get(&self, k: &str) -> Result<Option<Value>, rusqlite::Error> {
        let raw: Option<Option<String>> = self
            .db
            .query_row("SELECT v FROM meta WHERE k = ?", params![k], |r| r.get(0))
            .optional()?;
        let Some(Some(raw)) = raw else {
            return Ok(None);
        };
        let Ok(v) = serde_json::from_str::<Value>(&raw) else {
            return Ok(None);
        };
        if let Some(m) = v.as_object() {
            if m.len() == 1 {
                if let Some(sealed) = m.get("$sealed").and_then(Value::as_str) {
                    let opened = unb64u(sealed)
                        .ok()
                        .and_then(|b| atrest::open(&self.key, &b, &format!("meta/{k}")).ok())
                        .and_then(|p| serde_json::from_slice::<Value>(&p).ok())
                        .map(json::js_numbers);
                    return Ok(opened);
                }
            }
        }
        Ok(Some(json::js_numbers(v)))
    }

    /// Sets a `meta` value, sealed unless it's `rev` (`meta.set`).
    pub fn meta_set(&self, k: &str, v: &Value) -> Result<(), rusqlite::Error> {
        let out = if k == "rev" {
            json::stringify(v)
        } else {
            let blob = seal_bytes(
                &self.key,
                json::stringify(v).as_bytes(),
                &format!("meta/{k}"),
            )?;
            let mut m = Map::new();
            m.insert("$sealed".into(), Value::String(b64u(&blob)));
            json::stringify(&Value::Object(m))
        };
        self.db.execute(
            "INSERT INTO meta (k, v) VALUES (?, ?) ON CONFLICT(k) DO UPDATE SET v = excluded.v",
            params![k, out],
        )?;
        Ok(())
    }

    /// The household's settings, or `None` before setup.
    pub fn house(&self) -> Result<Option<Value>, rusqlite::Error> {
        Ok(self.meta_get("house")?.filter(|v| !v.is_null()))
    }

    /// The setup code (`store.mjs` `setupCode`).
    pub fn setup_code(&self) -> Result<String, rusqlite::Error> {
        if let Some(c) = &self.setup_code_env {
            return Ok(c.clone());
        }
        if let Some(Value::String(c)) = self.meta_get("setup_code")? {
            if !c.is_empty() {
                return Ok(c);
            }
        }
        let words = crate::hex(&keys::random_bytes(6)).to_uppercase();
        let c = format!(
            "{}-{}-{}",
            words.get(0..4).unwrap_or(""),
            words.get(4..8).unwrap_or(""),
            words.get(8..12).unwrap_or("")
        );
        self.meta_set("setup_code", &Value::String(c.clone()))?;
        Ok(c)
    }

    /// Adds a line to the audit log, its detail sealed (`note`).
    pub fn note(&mut self, kind: &str, detail: &Value) -> Result<(), rusqlite::Error> {
        let now = self.clock.now();
        let sealed = seal_column(&self.key, &json::stringify(detail), "log")?;
        self.db.execute(
            "INSERT INTO log (ts, kind, detail) VALUES (?, ?, ?)",
            params![now, kind, sealed],
        )?;
        self.notes += 1;
        if self.notes.is_multiple_of(500) {
            self.db.execute(
                "DELETE FROM log WHERE ts < ?",
                params![now - LOG_DAYS * 86_400_000],
            )?;
        }
        Ok(())
    }

    /// The same as `note`, through a shared borrow (the phone check holds one): no clean-up of old lines here.
    pub fn note_shared(&self, kind: &str, detail: &Value) -> Result<(), rusqlite::Error> {
        let now = self.clock.now();
        let sealed = seal_column(&self.key, &json::stringify(detail), "log")?;
        self.db.execute(
            "INSERT INTO log (ts, kind, detail) VALUES (?, ?, ?)",
            params![now, kind, sealed],
        )?;
        Ok(())
    }

    /// A phone by its id, its name opened.
    pub fn device(&self, id: &str) -> Result<Option<Device>, rusqlite::Error> {
        self.db
            .query_row(
                "SELECT id, person, name, pub, app, removed, replaced_by, sig FROM devices WHERE id = ?",
                params![id],
                |r| {
                    Ok(Device {
                        id: r.get(0)?,
                        person: r.get(1)?,
                        name: r.get(2)?,
                        pub_key: r.get(3)?,
                        app: r.get(4)?,
                        removed: r.get(5)?,
                        replaced_by: r.get(6)?,
                        sig: r.get(7)?,
                    })
                },
            )
            .optional()
            .map(|d| d.map(|d| Device { name: atrest::open_text(&self.key, &d.name, "device-name"), ..d }))
    }

    /// Marks that a phone signs the newer way (`setSignatureVersion`).
    pub fn set_signature_version(&self, id: &str, v: i64) -> Result<(), rusqlite::Error> {
        self.db
            .execute("UPDATE devices SET sig = ? WHERE id = ?", params![v, id])?;
        Ok(())
    }

    /// Remembers a request's nonce until `expires`; false if it was seen before (`useNonce`).
    pub fn use_nonce(&self, k: &str, expires: i64) -> Result<bool, rusqlite::Error> {
        self.db.execute(
            "DELETE FROM nonces WHERE expires < ?",
            params![self.clock.now()],
        )?;
        let n = self.db.execute(
            "INSERT OR IGNORE INTO nonces (k, expires) VALUES (?, ?)",
            params![k, expires],
        )?;
        Ok(n == 1)
    }

    /// The data key (for the modules that seal).
    pub fn secret_for(&self, what: &str) -> String {
        use hmac::Mac;
        let Ok(mut m) = hmac::Hmac::<sha2::Sha256>::new_from_slice(self.key.bytes()) else {
            return String::new();
        };
        m.update(format!("plenty-connect {what}").as_bytes());
        plenty_crypto::encoding::b64u(&m.finalize().into_bytes())
    }

    /// The data key.
    pub fn key(&self) -> &Key {
        &self.key
    }
}

/// keys.json, made on the first start, written atomically, 0600 (`openKeys`).
fn open_keys(
    dir: &Path,
    tmp: &Path,
    env: &crate::config::Env,
) -> Result<(Map<String, Value>, Key), StoreError> {
    let file = dir.join("keys.json");
    let name = file.display().to_string();
    let mut data: Map<String, Value> = if file.exists() {
        let text = std::fs::read_to_string(&file)?;
        match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(m)) => m,
            _ => return Err(StoreError::KeysDamaged(name)),
        }
    } else {
        Map::new()
    };
    let mut changed = false;
    if !data.get("serverId").is_some_and(truthy) {
        data.insert(
            "serverId".into(),
            Value::String(format!("srv_{}", b64u(&keys::random_bytes(12)))),
        );
        changed = true;
    }
    let key = if let Some(path) = env.get("PLENTY_DATA_KEY_FILE").filter(|s| !s.is_empty()) {
        let k = std::fs::read_to_string(path)?;
        let bytes = unb64u(k.trim()).map_err(|_| StoreError::KeyFileBad)?;
        let key = Key::from_slice(&bytes).map_err(|_| StoreError::KeyFileBad)?;
        if data.get("dataKey").is_some_and(truthy) {
            if data.get("dataKey").and_then(Value::as_str) != Some(b64u(&bytes).as_str()) {
                return Err(StoreError::KeyFileDiffers(name));
            }
            data.remove("dataKey");
            changed = true;
        }
        data.insert("dataKeyFromFile".into(), Value::Bool(true));
        key
    } else {
        if !data.get("dataKey").is_some_and(truthy) {
            data.insert(
                "dataKey".into(),
                Value::String(b64u(&keys::random_bytes(32))),
            );
            changed = true;
        }
        let bytes = data
            .get("dataKey")
            .and_then(Value::as_str)
            .and_then(|s| unb64u(s).ok())
            .unwrap_or_default();
        Key::from_slice(&bytes).map_err(|_| StoreError::KeysDamaged(name.clone()))?
    };
    if !data.get("boxKey").is_some_and(truthy) {
        let s = keys::new_secret();
        let mut bk = Map::new();
        bk.insert(
            "priv".into(),
            Value::String(b64u(&keys::pkcs8(&s).map_err(|_| StoreError::BoxKey)?)),
        );
        bk.insert(
            "pub".into(),
            Value::String(b64u(&keys::spki(&s.public_key()))),
        );
        data.insert("boxKey".into(), Value::Object(bk));
        changed = true;
    }
    if !data.get("loginSecret").is_some_and(truthy) {
        data.insert(
            "loginSecret".into(),
            Value::String(b64u(&keys::random_bytes(32))),
        );
        changed = true;
    }
    if changed {
        atomic_write(
            &file,
            json::stringify(&Value::Object(data.clone())).as_bytes(),
            tmp,
        )?;
    }
    Ok((data, key))
}

/// JavaScript's truthiness for a JSON value (`!data.x`).
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// Writes a file so a crash leaves the old one or the new one, never half (`files.mjs` `atomicWriteSync`): in
/// `tmp`, 0600, synced, then renamed into place.
pub fn atomic_write(path: &Path, data: &[u8], tmp: &Path) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let base = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let t = tmp.join(format!("{base}.{}.tmp", crate::hex(&keys::random_bytes(6))));
    {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&t)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    std::fs::rename(&t, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&t);
    })
}

/// Only the server's own user can read what it keeps (`lockDown`): files 0600, folders 0700, best effort.
pub fn lock_down(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let try_mode = |p: PathBuf, mode: u32| {
        if p.exists() {
            let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode));
        }
    };
    for f in [
        "plenty.db",
        "plenty.db-wal",
        "plenty.db-shm",
        "keys.json",
        "restore-pending.json",
    ] {
        try_mode(dir.join(f), 0o600);
    }
    for d in [
        "files",
        "tmp",
        "uploads",
        "phone-backups",
        "backups",
        "maps",
        "parcels",
    ] {
        try_mode(dir.join(d), 0o700);
    }
}
