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
            &atrest::seal(self.key(), bytes, &format!("phone-backup/{id}")),
            &self.dir.join("tmp"),
        )
        .map_err(|_| server_error())?;
        let sealed = name.map(|n| atrest::seal_text(self.key(), n, "backup-name"));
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

    /// One backup goes (`deletePhoneBackup`).
    pub fn delete_phone_backup(&self, id: &str) -> rusqlite::Result<()> {
        self.db
            .execute("DELETE FROM phone_backups WHERE id = ?", params![id])?;
        let _ = std::fs::remove_file(self.dir.join("phone-backups").join(id));
        Ok(())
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
    let limit = app_.storage_limit;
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

/// `GET /api/v1/backups`: this phone's backups.
pub fn list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    let list: Vec<Value> = s
        .phone_backups(Some(&dev.id))?
        .iter()
        .map(PhoneBackup::out)
        .collect();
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
    let Some((device, app, name)) = row.filter(|r| r.0 == dev.id) else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That backup isn't on the server.",
        ));
    };
    let _ = device;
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
