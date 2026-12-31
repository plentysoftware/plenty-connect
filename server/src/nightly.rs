//! The nightly server backup and the clean-ups (`src/backup.mjs`), the every-minute work (`server.mjs` `work`) and
//! the recovery code (`server.mjs` `checkReset`, `twostep.mjs` startRecovery).
//!
//! A backup is one folder: `backups/<YYYY-MM-DD>/plenty.db` (`VACUUM INTO`, record data still sealed) and
//! `backups/<date>/files/` (hard links). Named by its UTC day; made once a day after 3 am local time (`TZ`).

use crate::app::App;
use crate::error::{server_error, HttpError};
use crate::store::Store;
use rusqlite::params;
use serde_json::{json, Value};
use std::path::Path;

const DAY: i64 = 86_400_000;
/// Where the nightly check of the database on the disk is kept (0.36.4, K5).
pub const DISK_CHECK: &str = "disk-check";
/// A recovery code lasts an hour.
pub const RECOVERY_MS: i64 = 60 * 60 * 1000;

/// The UTC day of a time (`stamp`): "2026-12-13".
pub fn stamp(ms: i64) -> String {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| t.strftime("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// The local hour of a time (`new Date(ms).getHours()`), in `TZ` or the system's zone.
pub(crate) fn local_hour(ms: i64) -> i8 {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| t.to_zoned(jiff::tz::TimeZone::system()).hour())
        .unwrap_or(0)
}

fn is_day(d: &str) -> bool {
    d.len() == 10
        && d.chars().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                c == '-'
            } else {
                c.is_ascii_digit()
            }
        })
}

/// Whether a folder's name is a backup's day (2026-12-20).
fn is_stamp(name: &str) -> bool {
    name.len() == 10
        && name.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

/// Copies one backup into `to`: the database into `<date>/` (written aside, then put in place) and each stored file
/// that isn't there yet into `files/`. Real copies, never links: `to` is meant to be another disk. Gives how many
/// files were copied.
fn copy_tree(from: &Path, to: &Path, date: &str) -> Result<usize, String> {
    let words = |e: std::io::Error| e.kind().to_string();
    std::fs::create_dir_all(to.join("files")).map_err(words)?;
    let day = to.join(date);
    let tmp = to.join(format!(".{date}.tmp"));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(words)?;
    std::fs::copy(from.join("plenty.db"), tmp.join("plenty.db")).map_err(words)?;
    let _ = std::fs::remove_dir_all(&day);
    std::fs::rename(&tmp, &day).map_err(words)?;
    let mut n = 0;
    if let Ok(it) = std::fs::read_dir(from.join("files")) {
        for e in it.flatten() {
            let target = to.join("files").join(e.file_name());
            let same = std::fs::metadata(&target)
                .ok()
                .zip(e.metadata().ok())
                .is_some_and(|(a, b)| a.len() == b.len());
            if same {
                continue;
            }
            let part = to
                .join("files")
                .join(format!(".{}.tmp", e.file_name().to_string_lossy()));
            std::fs::copy(e.path(), &part).map_err(words)?;
            std::fs::rename(&part, &target).map_err(words)?;
            n += 1;
        }
    }
    Ok(n)
}

fn chmod(p: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode));
}

/// One server backup (`list`'s entries).
pub struct Backup {
    /// Its day.
    pub date: String,
    /// Its size (database and files).
    pub size: u64,
    /// Whether it's whole.
    pub ok: bool,
    /// When it was made.
    pub made: Option<i64>,
}

impl Store {
    /// The server backups, newest first (`list`).
    pub fn backups(&self) -> Vec<Backup> {
        let dir = self.dir.join("backups");
        let mut days: Vec<String> = std::fs::read_dir(&dir)
            .map(|it| {
                it.filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|d| is_day(d))
                    .collect()
            })
            .unwrap_or_default();
        days.sort();
        days.reverse();
        days.into_iter()
            .map(|d| {
                let db = dir.join(&d).join("plenty.db");
                let mut size = 0;
                let mut made = None;
                if let Ok(m) = std::fs::metadata(&db) {
                    size = m.len();
                    made = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|x| i64::try_from(x.as_millis()).unwrap_or(0));
                    if let Ok(it) = std::fs::read_dir(dir.join(&d).join("files")) {
                        size += it
                            .filter_map(Result::ok)
                            .filter_map(|e| e.metadata().ok())
                            .map(|m| m.len())
                            .sum::<u64>();
                    }
                }
                Backup {
                    ok: db.exists(),
                    date: d,
                    size,
                    made,
                }
            })
            .collect()
    }

    /// Old note versions go (`pruneVersions`).
    pub fn prune_versions(&self, older_than: i64) -> rusqlite::Result<usize> {
        self.db
            .execute("DELETE FROM versions WHERE saved < ?", params![older_than])
    }

    /// The audit log's entries older than 90 days go (`pruneLog`).
    pub fn prune_log(&self) -> rusqlite::Result<usize> {
        self.db.execute(
            "DELETE FROM log WHERE ts < ?",
            params![self.clock.now() - crate::store::LOG_DAYS * DAY],
        )
    }

    /// Files nothing has used since before `older_than`, and those of someone removed for good, go (`dropUnusedFiles`).
    pub fn drop_unused_files(&self, older_than: i64) -> rusqlite::Result<usize> {
        let unused: Vec<String> = {
            let mut st = self.db.prepare(
                "SELECT hash FROM files WHERE hash NOT IN (SELECT hash FROM file_refs)
        AND (unused < ? OR (unused IS NULL AND added < ?) OR owner NOT IN (SELECT id FROM people))",
            )?;
            let it = st.query_map(params![older_than, older_than], |r| r.get(0))?;
            it.collect::<rusqlite::Result<_>>()?
        };
        for hash in &unused {
            self.drop_file(hash)?;
        }
        Ok(unused.len())
    }

    /// One file goes: its bytes (whole or in pieces) and its rows.
    pub fn drop_file(&self, hash: &str) -> rusqlite::Result<()> {
        let files = self.dir.join("files");
        let _ = std::fs::remove_file(files.join(hash));
        if let Ok(it) = std::fs::read_dir(&files) {
            for e in it.flatten() {
                if e.file_name()
                    .to_string_lossy()
                    .starts_with(&format!("{hash}.p"))
                {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        self.db
            .execute("DELETE FROM files WHERE hash = ?", params![hash])?;
        self.db
            .execute("DELETE FROM file_people WHERE hash = ?", params![hash])?;
        Ok(())
    }

    /// Backs the whole server up now (`backUp`), replacing today's if there is one. Gives the day.
    pub fn back_up(&mut self) -> Result<String, HttpError> {
        let now = self.clock.now();
        let date = stamp(now);
        let dir = self.dir.join("backups");
        std::fs::create_dir_all(&dir).map_err(|_| server_error())?;
        chmod(&dir, 0o700);
        let target = dir.join(&date);
        let tmp = dir.join(format!(".{date}.tmp"));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("files")).map_err(|_| server_error())?;
        chmod(&tmp, 0o700);
        chmod(&tmp.join("files"), 0o700);
        let into = tmp
            .join("plenty.db")
            .display()
            .to_string()
            .replace('\'', "''");
        // 0.36.4 (K5): the database on the disk is checked first, for Server health's Disk health row
        self.disk_check(now);
        self.db.execute_batch(&format!("VACUUM INTO '{into}'"))?;
        chmod(&tmp.join("plenty.db"), 0o600);
        // 0.36.4 (K5): how many things the backup holds, for Server health's Last backup row
        let things: i64 = self
            .db
            .query_row("SELECT COUNT(*) FROM records WHERE deleted = 0", [], |r| {
                r.get(0)
            })
            .unwrap_or(0);
        if let Ok(it) = std::fs::read_dir(self.dir.join("files")) {
            for e in it.flatten() {
                let to = tmp.join("files").join(e.file_name());
                if std::fs::hard_link(e.path(), &to).is_err() {
                    let _ = std::fs::copy(e.path(), &to);
                }
            }
        }
        let _ = std::fs::remove_dir_all(&target);
        std::fs::rename(&tmp, &target).map_err(|_| server_error())?;
        if let Some(mut h) = self.house()? {
            let mut b = h
                .get("backups")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            b.insert("last".into(), json!(now));
            b.insert("things".into(), json!({ "date": date, "n": things }));
            crate::json::set(&mut h, "backups", Value::Object(b));
            self.meta_set("house", &h)?;
        }
        self.note("backed-up", &json!({ "date": date }))?;
        self.prune()?;
        self.copy_backup(&date);
        Ok(date)
    }

    /// 0.36.4 (K5): SQLite's own quick check of the database on the disk, kept in meta `disk-check` as
    /// `{ at, ok }` for Server health. Never stops the backup.
    fn disk_check(&self, now: i64) {
        let ok = self
            .db
            .query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))
            .is_ok_and(|x| x == "ok");
        let _ = self.meta_set(DISK_CHECK, &json!({ "at": now, "ok": ok }));
    }

    /// 0.35.0 (SYNC-12): with PLENTY_BACKUP_COPY_DIR set, the night's backup is really copied there (another disk):
    /// `<date>/plenty.db`, and `files/` shared by every copy (a stored file's name is its hash, so one that's there
    /// already is the same file and isn't copied again). Never keys.json. How it went is kept in meta `backup-copy`
    /// for the Backups page.
    fn copy_backup(&mut self, date: &str) {
        let Some(to) = self.copy_dir.clone() else {
            return;
        };
        // 0.36.2 (K3): only when the drive is the off-site copy chosen
        if !crate::offsite::to_drive(self) {
            return;
        }
        let from = self.dir.join("backups").join(date);
        let now = self.clock.now();
        let result = copy_tree(&from, &to, date);
        let status = match &result {
            Ok(n) => {
                json!({ "dir": to.display().to_string(), "last": now, "ok": true, "files": n, "message": null })
            }
            Err(e) => {
                crate::log::line(&format!(
                    "plenty-connect: copying the backup to {} failed: {e}",
                    to.display()
                ));
                json!({ "dir": to.display().to_string(), "last": now, "ok": false, "message": format!("Copying the backup to {} didn't work: {e}. Check the folder is mounted and the server's user may write there.", to.display()) })
            }
        };
        let _ = self.meta_set("backup-copy", &status);
        let _ = self.note(
            if result.is_ok() {
                "backup-copied"
            } else {
                "backup-copy-failed"
            },
            &json!({ "date": date }),
        );
        if result.is_ok() {
            self.prune_copies(&to);
        }
    }

    /// The copies older than the backups kept here go too, and any stored file no kept backup has any more.
    fn prune_copies(&self, to: &Path) {
        let kept: std::collections::BTreeSet<String> =
            self.backups().into_iter().map(|b| b.date).collect();
        let mut wanted = std::collections::BTreeSet::new();
        for d in &kept {
            if let Ok(it) = std::fs::read_dir(self.dir.join("backups").join(d).join("files")) {
                for e in it.flatten() {
                    wanted.insert(e.file_name().to_string_lossy().to_string());
                }
            }
        }
        if let Ok(it) = std::fs::read_dir(to) {
            for e in it.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if is_stamp(&name) && !kept.contains(&name) {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        }
        if let Ok(it) = std::fs::read_dir(to.join("files")) {
            for e in it.flatten() {
                if !wanted.contains(&e.file_name().to_string_lossy().to_string()) {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }

    /// Old backups, half-made ones, old note versions, the old log and unused files go (`prune`).
    pub fn prune(&mut self) -> Result<(), HttpError> {
        let now = self.clock.now();
        let months = self
            .house()?
            .and_then(|h| {
                h.get("backups")
                    .and_then(|b| b.get("keepMonths"))
                    .and_then(Value::as_i64)
            })
            .unwrap_or(3);
        let dir = self.dir.join("backups");
        if months != 0 {
            let cutoff = stamp(now - months * 31 * DAY);
            for b in self.backups() {
                if b.date < cutoff {
                    let _ = std::fs::remove_dir_all(dir.join(&b.date));
                }
            }
        }
        if let Ok(it) = std::fs::read_dir(&dir) {
            for e in it.flatten() {
                if e.file_name().to_string_lossy().ends_with(".tmp") {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        }
        self.prune_versions(now - 30 * DAY)?;
        self.prune_log()?;
        crate::messages::tidy(self, now)?;
        // 0.36.2 (K25): quiet devices disconnected, when an admin turned it on
        crate::devtidy::nightly(self, now)?;
        // 0.36.2 (K22): merge snapshots after their 30 days
        crate::merge::prune_snapshots(self, now);
        // 0.36.3 (K16): card links' copies once their link has gone
        crate::cardlinks::tidy(self, now)?;
        let dropped = self.drop_unused_files(now - 30 * DAY)?;
        if dropped > 0 {
            self.note("files-dropped", &json!({ "files": dropped }))?;
        }
        Ok(())
    }

    /// Once a day, any time after 3 am local time (`tick`). Gives the day if it made one.
    pub fn backup_tick(&mut self) -> Option<String> {
        let h = self.house().ok().flatten()?;
        let now = self.clock.now();
        let last = h
            .get("backups")
            .and_then(|b| b.get("last"))
            .and_then(Value::as_i64)
            .map(stamp);
        if local_hour(now) >= 3 && last.as_deref() != Some(stamp(now).as_str()) {
            match self.back_up() {
                Ok(d) => return Some(d),
                Err(e) => {
                    crate::log::line(&format!("plenty-connect: backup failed {}", e.message));
                    let _ = self.note("backup-failed", &json!({ "message": e.message }));
                }
            }
        }
        None
    }
}

impl App {
    /// A new recovery code, good for an hour, once (`startRecovery`).
    pub fn start_recovery(&self, s: &mut Store) -> Result<String, HttpError> {
        let words = crate::hex(&plenty_crypto::keys::random_bytes(6)).to_uppercase();
        let code = format!(
            "{}-{}-{}",
            words.get(0..4).unwrap_or(""),
            words.get(4..8).unwrap_or(""),
            words.get(8..12).unwrap_or("")
        );
        let hash = plenty_crypto::encoding::sha256(code.as_bytes()).to_vec();
        if let Ok(mut r) = self.recovery.lock() {
            *r = Some((hash, self.clock.now() + RECOVERY_MS));
        }
        s.note("recovery-started", &json!({}))?;
        Ok(code)
    }

    /// Whether a recovery code is waiting (`recovering`).
    pub fn recovering(&self) -> bool {
        self.recovery
            .lock()
            .ok()
            .and_then(|r| r.as_ref().map(|(_, e)| *e > self.clock.now()))
            .unwrap_or(false)
    }

    /// Whether `code` is the recovery code; used up unless `peek` (`useRecovery`).
    pub fn use_recovery(&self, code: &str, peek: bool) -> bool {
        if !self.recovering() {
            return false;
        }
        let tidy: String = code
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_uppercase();
        let shaped = if tidy.len() == 12 {
            format!("{}-{}-{}", &tidy[0..4], &tidy[4..8], &tidy[8..12])
        } else {
            tidy
        };
        let hash = plenty_crypto::encoding::sha256(shaped.as_bytes());
        let Ok(mut r) = self.recovery.lock() else {
            return false;
        };
        let ok = r
            .as_ref()
            .is_some_and(|(h, _)| plenty_crypto::encoding::same(h, &hash));
        if ok && !peek {
            *r = None;
        }
        ok
    }

    /// Locked out? `touch /data/reset-passphrase`: a one-time recovery code goes to the log (`checkReset`).
    pub fn check_reset(&self) -> Result<(), HttpError> {
        let mut s = self.store()?;
        let file = s.dir.join("reset-passphrase");
        if !file.exists() || s.house()?.is_none() {
            return Ok(());
        }
        if std::fs::remove_file(&file).is_err() {
            crate::log::line("plenty-connect: found reset-passphrase but could not remove it, so no recovery code was made. Check the data folder's permissions.");
            return Ok(());
        }
        let code = self.start_recovery(&mut s)?;
        crate::log::line(&format!(
            "plenty-connect: RECOVERY CODE {code} (good for an hour, once). Open the web page, tap \"Forgot your passphrase?\", and use it to set a new passphrase."
        ));
        Ok(())
    }

    /// The every-minute work (`work`): the recovery code, the nightly backup, stale uploads, parcels and now playing
    /// out of time, people whose 30 days are up. (Home Assistant and calendar links come with their steps.)
    pub fn work(&self) {
        if let Err(e) = self.work_inner() {
            crate::log::line(&format!(
                "plenty-connect: background work failed {}",
                e.message
            ));
        }
    }

    fn work_inner(&self) -> Result<(), HttpError> {
        self.check_reset()?;
        // 0.36.3 (K3): a bit of each copy going to a friend's server, and a restore being fetched onto a server not
        // set up yet (first, so nothing before it stops it; the store isn't held while the network is used)
        crate::friend::tick(self);
        // 0.36.4 (K5): the away address's certificate, once a day (the store isn't held while it's checked)
        crate::awaycert::tick(self);
        // Home Assistant, then calendar links when due (fetched without holding the store)
        crate::ha::cycle(self)?;
        crate::links::tick(self)?;
        // Plenty Find's Home Assistant and nightly clean-up, and country maps (each takes the store itself)
        crate::find::tick(self);
        crate::maptiles::tick(self);
        // Plenty Refuel's prices and chargers when they're due (fetched without holding the store)
        crate::refuel::tick(self);
        let mut s = self.store()?;
        let now = self.clock.now();
        // 0.36.4 (A6, X13): I'm OK checks past their time and not answered today
        crate::messages::ok_tick(&s, now)?;
        // (Restock's backup goes with the nightly one from step 13)
        let made = s.backup_tick();
        if let Some(date) = made {
            // Restock's copy goes with it (the helper doesn't need the store)
            drop(s);
            crate::restock::back_up(self, &date);
            s = self.store()?;
        }
        s.drop_stale_uploads(now - 7 * DAY)?;
        // parcels after their 7 days, and uploads that never finished after a day (`parcels.tidy`)
        let old: Vec<String> = {
            let mut st = s.db.prepare(
                "SELECT id FROM parcels WHERE expires <= ? OR (uploaded IS NULL AND sent < ?)",
            )?;
            let it = st.query_map(params![now, now - DAY], |r| r.get(0))?;
            it.collect::<rusqlite::Result<_>>()?
        };
        for p in old {
            s.drop_parcel(&p)?;
        }
        // what people were playing more than 7 days ago (`music.tidyNowPlaying`)
        s.db.execute(
            "DELETE FROM nowplaying WHERE at < ?",
            params![now - 7 * DAY],
        )?;
        // people in the recycle bin whose 30 days are up (`purgeLeavers`)
        let due: Vec<String> = {
            let mut st =
                s.db.prepare("SELECT id FROM people WHERE leave_at IS NOT NULL AND leave_at <= ?")?;
            let it = st.query_map(params![now], |r| r.get(0))?;
            it.collect::<rusqlite::Result<_>>()?
        };
        for person in due {
            let (records, phones) = s.remove_person(&person)?;
            crate::music::forget_person(&s, &person)?;
            s.note("person-deleted", &json!({ "person": person, "records": records, "phones": phones, "by": "after 30 days" }))?;
            crate::log::line(&format!(
                "plenty-connect: deleted a removed person's data after 30 days ({records} things)"
            ));
        }
        // 0.36.2 (K14): guests whose end date has passed
        crate::guests::tick(&mut s, now)?;
        // 0.36.2 (K18): the admin's letter, once its period is over (only when an admin turned it on)
        crate::letter::tick(&mut s, now)?;
        // 0.36.2 (K4): Sundays from 3 am, the newest backup opened in a closed-off copy and checked
        crate::testrestore::tick(&mut s, now)?;
        Ok(())
    }
}

/// `GET /api/v1/web/backups`: the server's backups, the keep choice, and every phone's backups.
pub fn web_list(c: &mut crate::api::Ctx) -> Result<crate::api::Answer, HttpError> {
    let s = c.app.store()?;
    let h = s.house()?.unwrap_or(Value::Null);
    let phones = s.devices(true)?;
    let server: Vec<Value> = s
        .backups()
        .iter()
        .map(|b| json!({ "date": b.date, "size": b.size, "ok": b.ok, "made": b.made }))
        .collect();
    let keep = h
        .get("backups")
        .and_then(|b| b.get("keepMonths"))
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(json!(3));
    let last = h
        .get("backups")
        .and_then(|b| b.get("last"))
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(Value::Null);
    let mut list = Vec::new();
    for b in s.phone_backups(None)? {
        let mut o = b.out_value();
        let dev = phones.iter().find(|d| d.id == b.device_id());
        let phone = dev.map_or_else(|| json!("A removed phone"), |d| json!(d.name));
        crate::json::set(&mut o, "phone", phone);
        // 0.35.0: whose it is, so an admin can download it for them (it stays locked with their backup password)
        let owner = match s.device(b.device_id())? {
            Some(d) => s.person(&d.person)?.map(|p| p.name),
            None => None,
        };
        crate::json::set(&mut o, "person", json!(owner));
        list.push(o);
    }
    // 0.35.0 (SYNC-12): where the backups are, said plainly
    let copy = match &s.copy_dir {
        None => Value::Null,
        Some(d) => s.meta_get("backup-copy")?.filter(Value::is_object).unwrap_or_else(
            || json!({ "dir": d.display().to_string(), "last": null, "ok": null, "message": null }),
        ),
    };
    Ok(crate::api::Answer::Json(
        json!({ "server": server, "keepMonths": keep, "last": last, "choices": [1, 3, 6, 12, 0], "phones": list, "copy": copy }),
    ))
}

/// `POST /api/v1/web/backups`: back up now.
pub fn web_now(c: &mut crate::api::Ctx) -> Result<crate::api::Answer, HttpError> {
    let mut s = c.app.store()?;
    let date = s.back_up()?;
    drop(s);
    crate::restock::back_up(&c.app, &date);
    Ok(crate::api::Answer::Json(json!({ "date": date })))
}

/// `PUT /api/v1/web/backups`: how long backups are kept.
pub fn web_keep(c: &mut crate::api::Ctx) -> Result<crate::api::Answer, HttpError> {
    let months = crate::jsstr::js_number(c.body.get("keepMonths").unwrap_or(&Value::Null));
    if ![1.0, 3.0, 6.0, 12.0, 0.0].contains(&months) || c.body.get("keepMonths").is_none() {
        return Err(HttpError::new(
            400,
            "keepMonths",
            "Pick 1, 3, 6 or 12 months, or until deleted.",
        ));
    }
    let mut s = c.app.store()?;
    let mut h = s.house()?.ok_or_else(server_error)?;
    let mut b = h
        .get("backups")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    #[allow(clippy::cast_possible_truncation)]
    b.insert("keepMonths".into(), json!(months as i64));
    crate::json::set(&mut h, "backups", Value::Object(b));
    s.meta_set("house", &h)?;
    s.prune()?;
    Ok(crate::api::Answer::Json(json!({ "ok": true })))
}
