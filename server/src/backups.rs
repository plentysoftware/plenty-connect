//! Phones' own backup files on the server (`src/api.mjs` `PUT/GET /api/v1/backups`; `store.mjs` putPhoneBackup):
//! the last 10 per app per phone, sealed, and a full space never stops the next one.

use crate::api::{Answer, Ctx};
use crate::error::{server_error, HttpError};
use crate::store::{atomic_write, Store};
use plenty_crypto::atrest;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

const KEEP_BACKUPS: usize = 10;
const BACKUP_APPS_MAX: usize = 24;

/// One phone backup's details.
pub struct PhoneBackup {
    id: String,
    device: String,
    app: String,
    made: i64,
    size: i64,
    name: Option<String>,
}

impl PhoneBackup {
    /// As phones and the web page get it.
    pub fn out_value(&self) -> Value {
        self.out()
    }

    /// Which phone it's from.
    pub fn device_id(&self) -> &str {
        &self.device
    }

    fn out(&self) -> Value {
        json!({ "id": self.id, "device": self.device, "app": self.app, "made": self.made, "size": self.size, "name": self.name })
    }
}

/// Where a big backup's file is noted (0.31.0, `backup-any-size`): `meta` `backup-file:<id>` holds the file's hash,
/// so the data folder's shape doesn't change. Such a backup has no blob in `phone-backups/`.
fn file_key(id: &str) -> String {
    format!("backup-file:{id}")
}

impl Store {
    /// The file a big backup lives in, if it's one (0.31.0).
    pub fn backup_file(&self, id: &str) -> rusqlite::Result<Option<String>> {
        Ok(self
            .meta_get(&file_key(id))?
            .and_then(|v| v.as_str().map(str::to_string)))
    }
}

impl Store {
    /// A phone's backups (or everyone's), newest first, names opened (`phoneBackups`).
    pub fn phone_backups(&self, device: Option<&str>) -> rusqlite::Result<Vec<PhoneBackup>> {
        let sql = format!(
            "SELECT id, device, app, made, size, name FROM phone_backups {} ORDER BY made DESC",
            if device.is_some() {
                "WHERE device = ?"
            } else {
                ""
            }
        );
        let mut st = self.db.prepare(&sql)?;
        let map = |r: &rusqlite::Row<'_>| -> rusqlite::Result<PhoneBackup> {
            let name: Option<String> = r.get(5)?;
            Ok(PhoneBackup {
                id: r.get(0)?,
                device: r.get(1)?,
                app: r.get(2)?,
                made: r.get(3)?,
                size: r.get(4)?,
                name: name.map(|n| atrest::open_text(self.key(), &n, "backup-name")),
            })
        };
        let rows: Vec<PhoneBackup> = match device {
            Some(d) => st
                .query_map(params![d], map)?
                .collect::<rusqlite::Result<_>>()?,
            None => st.query_map([], map)?.collect::<rusqlite::Result<_>>()?,
        };
        Ok(rows)
    }

    /// Keeps a phone's backup, and only its last `keep` for that app (`putPhoneBackup`).
    fn put_phone_backup(
        &self,
        device: &str,
        app: &str,
        bytes: &[u8],
        name: Option<&str>,
        keep: usize,
    ) -> Result<String, HttpError> {
        let id = crate::people::new_id("bak", 9);
        let dir = self.dir.join("phone-backups");
        std::fs::create_dir_all(&dir).map_err(|_| server_error())?;
        atomic_write(
            &dir.join(&id),
            &atrest::seal(self.key(), bytes, &format!("phone-backup/{id}"))?,
            &self.dir.join("tmp"),
        )
        .map_err(|_| server_error())?;
        let sealed = match name {
            Some(n) => Some(atrest::seal_text(self.key(), n, "backup-name")?),
            None => None,
        };
        self.db.execute(
            "INSERT INTO phone_backups (id, device, app, made, size, name) VALUES (?, ?, ?, ?, ?, ?)",
            params![id, device, app, self.clock.now(), i64::try_from(bytes.len()).unwrap_or(i64::MAX), sealed],
        )?;
        let old: Vec<String> = {
            let mut st = self.db.prepare("SELECT id FROM phone_backups WHERE device = ? AND app = ? ORDER BY made DESC LIMIT -1 OFFSET ?")?;
            let it = st.query_map(
                params![device, app, i64::try_from(keep).unwrap_or(10)],
                |r| r.get(0),
            )?;
            it.collect::<rusqlite::Result<_>>()?
        };
        for o in old {
            self.delete_phone_backup(&o)?;
        }
        Ok(id)
    }

    /// One backup goes (`deletePhoneBackup`). A big one's file goes too, once nothing else uses it.
    pub fn delete_phone_backup(&self, id: &str) -> rusqlite::Result<()> {
        if let Some(hash) = self.backup_file(id)? {
            self.db.execute(
                "DELETE FROM file_refs WHERE hash = ? AND coll = 'phonebackup' AND id = ?",
                params![hash, id],
            )?;
            self.db
                .execute("DELETE FROM meta WHERE k = ?", params![file_key(id)])?;
            // nothing else points at it: it's marked unused long ago, so the next clean-up takes it
            self.db.execute(
                "UPDATE files SET unused = 0 WHERE hash = ? AND hash NOT IN (SELECT hash FROM file_refs)",
                params![hash],
            )?;
        }
        self.db
            .execute("DELETE FROM phone_backups WHERE id = ?", params![id])?;
        let _ = std::fs::remove_file(self.dir.join("phone-backups").join(id));
        Ok(())
    }

    /// Keeps a big backup that's already on the server as a file (0.31.0): only its last `keep` for that app.
    fn put_file_backup(
        &self,
        device: &str,
        app: &str,
        hash: &str,
        size: i64,
        name: Option<&str>,
        keep: usize,
    ) -> Result<String, HttpError> {
        let id = crate::people::new_id("bak", 9);
        let sealed = match name {
            Some(n) => Some(atrest::seal_text(self.key(), n, "backup-name")?),
            None => None,
        };
        self.db.execute(
            "INSERT INTO phone_backups (id, device, app, made, size, name) VALUES (?, ?, ?, ?, ?, ?)",
            params![id, device, app, self.clock.now(), size, sealed],
        )?;
        self.meta_set(&file_key(&id), &json!(hash))?;
        self.db.execute(
            "INSERT OR IGNORE INTO file_refs (hash, coll, id) VALUES (?, 'phonebackup', ?)",
            params![hash, id],
        )?;
        let old: Vec<String> = {
            let mut st = self.db.prepare("SELECT id FROM phone_backups WHERE device = ? AND app = ? ORDER BY made DESC LIMIT -1 OFFSET ?")?;
            let it = st.query_map(
                params![device, app, i64::try_from(keep).unwrap_or(10)],
                |r| r.get(0),
            )?;
            it.collect::<rusqlite::Result<_>>()?
        };
        for o in old {
            self.delete_phone_backup(&o)?;
        }
        Ok(id)
    }
}

/// Room for a phone's new backup (`roomForBackup`): the oldest it pushes out doesn't count, and this app's older
/// backups on this phone make way if the space is still short (the newest is always kept).
fn room_for_backup(
    app_: &crate::app::App,
    s: &Store,
    dev: &crate::store::Device,
    app: &str,
    size: i64,
) -> Result<(), HttpError> {
    let limit = app_.limit_for(s, &dev.person);
    if limit == 0 {
        return Ok(());
    }
    let mine: Vec<PhoneBackup> = s
        .phone_backups(Some(&dev.id))?
        .into_iter()
        .filter(|b| b.app == app)
        .collect();
    let pushed_out: i64 = mine.iter().skip(KEEP_BACKUPS - 1).map(|b| b.size).sum();
    let mut short = app_.used_now(s, &dev.person)? - pushed_out + size - limit;
    if short <= 0 {
        return Ok(());
    }
    let older: Vec<&PhoneBackup> = mine.iter().skip(1).take(KEEP_BACKUPS - 2).rev().collect();
    if older.iter().map(|b| b.size).sum::<i64>() < short {
        return app_.room_for(s, &dev.person, size - pushed_out);
    }
    for b in older {
        if short <= 0 {
            break;
        }
        s.delete_phone_backup(&b.id)?;
        short -= b.size;
    }
    Ok(())
}

/// `PUT /api/v1/backups?app=&name=`: a phone's backup file.
pub fn put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app_ = c.app.clone();
    let dev = c.device()?.clone();
    let app = c.q("app").unwrap_or("").to_string();
    if !((2..=20).contains(&app.len()) && app.bytes().all(|b| b.is_ascii_lowercase())) {
        return Err(HttpError::new(
            400,
            "app",
            "Say which app the backup is from.",
        ));
    }
    if c.raw.is_empty() {
        return Err(HttpError::new(400, "empty", "That backup is empty."));
    }
    let s = app_.store()?;
    let mut apps: Vec<String> = Vec::new();
    for b in s.phone_backups(Some(&dev.id))? {
        if !apps.contains(&b.app) {
            apps.push(b.app);
        }
    }
    if !apps.contains(&app) && apps.len() >= BACKUP_APPS_MAX {
        return Err(HttpError::new(
            409,
            "too-many",
            "This phone already keeps backups for as many apps as it can on the server.",
        ));
    }
    let len = i64::try_from(c.raw.len()).unwrap_or(i64::MAX);
    app_.disk_room(&s.dir, len)?;
    room_for_backup(&app_, &s, &dev, &app, len)?;
    let name = crate::jsstr::js_slice(c.q("name").unwrap_or(""), 120);
    let id = s.put_phone_backup(
        &dev.id,
        &app,
        &c.raw,
        Some(name.as_str()).filter(|n| !n.is_empty()),
        KEEP_BACKUPS,
    )?;
    Ok(Answer::Json(json!({ "id": id })))
}

/// `POST /api/v1/backups/file` `{ app, name, hash }` (0.31.0, `backup-any-size`): a backup of any size, uploaded
/// first as a file (the streamed, resumable upload), kept as this phone's backup for that app. It counts once
/// towards the person's storage (as the file it is).
pub fn put_file(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app_ = c.app.clone();
    let dev = c.device()?.clone();
    let app = crate::jsstr::js_string(c.body.get("app"));
    if !((2..=20).contains(&app.len()) && app.bytes().all(|b| b.is_ascii_lowercase())) {
        return Err(HttpError::new(
            400,
            "app",
            "Say which app the backup is from.",
        ));
    }
    let hash = crate::jsstr::js_string(c.body.get("hash"));
    let s = app_.store()?;
    let info = if crate::is_sha256(&hash) && s.can_read_file(&dev.person, &hash)? {
        s.file_info(&hash)?
    } else {
        None
    };
    let Some(info) = info else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That backup's file isn't on the server yet. Send it again.",
        ));
    };
    let mut apps: Vec<String> = Vec::new();
    for b in s.phone_backups(Some(&dev.id))? {
        if !apps.contains(&b.app) {
            apps.push(b.app);
        }
    }
    if !apps.contains(&app) && apps.len() >= BACKUP_APPS_MAX {
        return Err(HttpError::new(
            409,
            "too-many",
            "This phone already keeps backups for as many apps as it can on the server.",
        ));
    }
    let name = crate::jsstr::js_slice(&crate::jsstr::js_string(c.body.get("name")), 120);
    let id = s.put_file_backup(
        &dev.id,
        &app,
        &hash,
        info.size,
        Some(name.as_str()).filter(|n| !n.is_empty()),
        KEEP_BACKUPS,
    )?;
    Ok(Answer::Json(json!({ "id": id })))
}

/// Whether two app keys are the same app on the server (Talk, Phone, Messages and Contacts share one set of data).
fn same_app(a: &str, b: &str) -> bool {
    a == b
        || matches!(
            (crate::apps::entry_for(a), crate::apps::entry_for(b)),
            (Some(x), Some(y)) if x.key == y.key
        )
}

/// May this phone read that backup? Its own, and since 0.35.0 (SYNC-11, `backups-person`) any backup the same person
/// made of the same app from another of their devices, removed or replaced ones included: a reinstalled app or a new
/// phone has a new device id. Another person's backup, or another app's, never.
fn may_read(
    s: &Store,
    dev: &crate::store::Device,
    device: &str,
    app: &str,
) -> rusqlite::Result<bool> {
    if device == dev.id {
        return Ok(true);
    }
    let Some(mine) = dev.app.as_deref() else {
        return Ok(false);
    };
    if !same_app(app, mine) {
        return Ok(false);
    }
    Ok(s.device(device)?.is_some_and(|d| d.person == dev.person))
}

/// `GET /api/v1/backups`: this phone's backups, and the same person's backups of the same app from their other
/// devices (each with `deviceName` and `thisDevice`).
pub fn list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    let mut list: Vec<Value> = Vec::new();
    for b in s.phone_backups(None)? {
        if !may_read(&s, &dev, &b.device, &b.app)? {
            continue;
        }
        let mut o = b.out();
        // a big backup (0.31.0): fetched as the file it is, in parts
        if let Ok(Some(f)) = s.backup_file(&b.id) {
            crate::json::set(&mut o, "file", json!(f));
        }
        let name = s.device(&b.device)?.map(|d| d.name);
        crate::json::set(&mut o, "deviceName", json!(name));
        crate::json::set(&mut o, "thisDevice", json!(b.device == dev.id));
        list.push(o);
    }
    Ok(Answer::Json(json!({ "backups": list })))
}

/// `GET /api/v1/backups/<id>`: one of this phone's backups.
pub fn get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    let row: Option<(String, String, Option<String>)> =
        s.db.query_row(
            "SELECT device, app, name FROM phone_backups WHERE id = ?",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let row = match row {
        Some(r) if may_read(&s, &dev, &r.0, &r.1)? => Some(r),
        _ => None,
    };
    let Some((_device, app, name)) = row else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That backup isn't on the server.",
        ));
    };
    if let Some(f) = s.backup_file(&id)? {
        let mut e = HttpError::new(
            409,
            "use-file",
            "This backup is big: fetch it as its file, in parts.",
        );
        let mut m = serde_json::Map::new();
        m.insert("file".into(), json!(f));
        e.extra = Some(Box::new(m));
        return Err(e);
    }
    let blob = std::fs::read(s.dir.join("phone-backups").join(&id)).map_err(|_| server_error())?;
    let bytes =
        atrest::open(s.key(), &blob, &format!("phone-backup/{id}")).map_err(|_| server_error())?;
    let name = name
        .map(|n| atrest::open_text(s.key(), &n, "backup-name"))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| format!("{app}-backup"));
    Ok(Answer::File {
        bytes,
        content_type: "application/octet-stream".into(),
        name: Some(name),
    })
}

/// `GET /api/v1/web/backups/phone/<id>`: an admin downloads a phone's backup for its person (0.35.0). It stays locked
/// with that person's backup password (the server can't open it), and the download is written in the activity log.
pub fn web_download(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let by = c.me.as_ref().map(|m| m.id.clone());
    let mut s = c.app.store()?;
    let row: Option<(String, String, Option<String>, i64)> =
        s.db.query_row(
            "SELECT device, app, name, made FROM phone_backups WHERE id = ?",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((device, app, name, made)) = row else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That backup isn't on the server.",
        ));
    };
    let bytes = if let Some(f) = s.backup_file(&id)? {
        let info = s.file_info(&f)?.ok_or_else(server_error)?;
        if info.size > WEB_WHOLE_MAX {
            return Err(HttpError::new(
                413,
                "too-big",
                "That backup is too big to download here. Bring it back in its app on the phone.",
            ));
        }
        s.read_file_part(&f, 0, info.size)?
    } else {
        let blob =
            std::fs::read(s.dir.join("phone-backups").join(&id)).map_err(|_| server_error())?;
        atrest::open(s.key(), &blob, &format!("phone-backup/{id}")).map_err(|_| server_error())?
    };
    let name = name
        .map(|n| atrest::open_text(s.key(), &n, "backup-name"))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| format!("{app}-backup-{}", crate::nightly::stamp(made)));
    let person = s.device(&device)?.map(|d| d.person);
    s.note(
        "backup-downloaded",
        &json!({ "backup": id, "app": app, "device": device, "person": person, "by": by }),
    )?;
    Ok(Answer::File {
        bytes,
        content_type: "application/octet-stream".into(),
        name: Some(name),
    })
}

/// The biggest phone backup the web page downloads whole (as a note's file).
const WEB_WHOLE_MAX: i64 = 48 * 1024 * 1024;
