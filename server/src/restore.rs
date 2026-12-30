//! Putting a server backup back (`src/restore.mjs`): asked for from the web page, done at the next start, with who
//! may get in kept as it is now (removed phones stay removed, passphrases and admins as now, sign-ins end).

use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use std::collections::BTreeSet;
use std::path::Path;

const PENDING: &str = "restore-pending.json";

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

/// Whether there's a whole backup from that day (`hasBackup`).
pub fn has_backup(dir: &Path, date: &str) -> bool {
    is_day(date) && dir.join("backups").join(date).join("plenty.db").exists()
}

fn real_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()))?;
        } else {
            std::fs::copy(&p, to.join(e.file_name()))?;
        }
    }
    Ok(())
}

/// Puts the backup from `date` back now (the database must not be open); gives where the old data went (`restoreBackup`).
pub fn restore_backup(dir: &Path, date: &str) -> Result<std::path::PathBuf, String> {
    put_back(dir, date, true)
}

/// Puts a backup back whole, as it was that night (0.36.3, K3: a copy brought back from a friend onto a new server,
/// where nobody is set up yet to keep): only sign-ins and invites end. Gives where the data from before went.
pub fn restore_whole(dir: &Path, date: &str) -> Result<std::path::PathBuf, String> {
    put_back(dir, date, false)
}

fn put_back(dir: &Path, date: &str, keep_now: bool) -> Result<std::path::PathBuf, String> {
    if !has_backup(dir, date) {
        return Err(format!(
            "There's no backup from {date} in {}.",
            dir.join("backups").display()
        ));
    }
    let from = dir.join("backups").join(date);
    let at = jiff::Timestamp::from_millisecond(real_now())
        .map(|t| t.strftime("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
        .unwrap_or_default()
        .replace([':', '.'], "-");
    let keep = dir.join(format!("before-restore-{at}"));
    std::fs::create_dir_all(&keep).map_err(|e| e.to_string())?;
    for f in ["plenty.db", "plenty.db-wal", "plenty.db-shm", "files"] {
        if dir.join(f).exists() {
            std::fs::rename(dir.join(f), keep.join(f)).map_err(|e| e.to_string())?;
        }
    }
    std::fs::copy(from.join("plenty.db"), dir.join("plenty.db")).map_err(|e| e.to_string())?;
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(
            dir.join("plenty.db"),
            std::fs::Permissions::from_mode(0o600),
        );
    }
    if from.join("files").exists() {
        copy_dir(&from.join("files"), &dir.join("files")).map_err(|e| e.to_string())?;
    } else {
        std::fs::create_dir_all(dir.join("files")).map_err(|e| e.to_string())?;
    }
    if keep_now {
        keep_access(&keep.join("plenty.db"), &dir.join("plenty.db")).map_err(|e| e.to_string())?;
    } else {
        let db = Connection::open(dir.join("plenty.db")).map_err(|e| e.to_string())?;
        db.execute_batch("DELETE FROM sessions; DELETE FROM invites;")
            .map_err(|e| e.to_string())?;
    }
    Ok(keep)
}

fn cols(db: &Connection, table: &str) -> rusqlite::Result<BTreeSet<String>> {
    let mut st = db.prepare(&format!("SELECT name FROM pragma_table_info('{table}')"))?;
    let it = st.query_map([], |r| r.get(0))?;
    it.collect()
}

/// Who may get in stays as it is now, not as it was that night (`keepAccess`).
pub fn keep_access(now_db: &Path, backup_db: &Path) -> rusqlite::Result<()> {
    if !now_db.exists() {
        return Ok(());
    }
    let cur = Connection::open_with_flags(now_db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let db = Connection::open(backup_db)?;
    let (dc, pc, cdc, cpc) = (
        cols(&db, "devices")?,
        cols(&db, "people")?,
        cols(&cur, "devices")?,
        cols(&cur, "people")?,
    );
    db.execute_batch("BEGIN")?;
    let result = (|| -> rusqlite::Result<()> {
        let now = real_now();
        let names: Vec<String> = cdc.iter().filter(|c| dc.contains(*c)).cloned().collect();
        let now_devices: Vec<Vec<(String, rusqlite::types::Value)>> = {
            let mut st = cur.prepare("SELECT * FROM devices")?;
            let col_names: Vec<String> = st.column_names().map(str::to_string).collect();
            let rows = st.query_map([], |r| {
                let mut v = Vec::new();
                for (i, n) in col_names.iter().enumerate() {
                    v.push((n.clone(), r.get::<_, rusqlite::types::Value>(i)?));
                }
                Ok(v)
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let get = |row: &[(String, rusqlite::types::Value)], k: &str| {
            row.iter()
                .find(|(n, _)| n == k)
                .map_or(rusqlite::types::Value::Null, |(_, v)| v.clone())
        };
        let id_of = |row: &[(String, rusqlite::types::Value)]| match get(row, "id") {
            rusqlite::types::Value::Text(t) => t,
            _ => String::new(),
        };
        let backup_ids: Vec<String> = {
            let mut st = db.prepare("SELECT id FROM devices")?;
            let it = st.query_map([], |r| r.get(0))?;
            it.collect::<rusqlite::Result<_>>()?
        };
        for id in &backup_ids {
            match now_devices.iter().find(|d| &id_of(d) == id) {
                None => {
                    db.execute(
                        "UPDATE devices SET removed = COALESCE(removed, ?) WHERE id = ?",
                        params![now, id],
                    )?;
                }
                Some(n) => {
                    db.execute(
                        "UPDATE devices SET pub = ?, removed = ? WHERE id = ?",
                        params![get(n, "pub"), get(n, "removed"), id],
                    )?;
                    if dc.contains("replaced_by") && cdc.contains("replaced_by") {
                        db.execute(
                            "UPDATE devices SET replaced_by = ? WHERE id = ?",
                            params![get(n, "replaced_by"), id],
                        )?;
                    }
                    if dc.contains("sig") && cdc.contains("sig") {
                        db.execute(
                            "UPDATE devices SET sig = ? WHERE id = ?",
                            params![get(n, "sig"), id],
                        )?;
                    }
                }
            }
        }
        for n in &now_devices {
            let id = id_of(n);
            if db
                .query_row(
                    "SELECT 1 FROM devices WHERE id = ?",
                    params![id],
                    |_| Ok(()),
                )
                .optional()?
                .is_some()
            {
                continue;
            }
            let person = get(n, "person");
            if db
                .query_row("SELECT 1 FROM people WHERE id = ?", params![person], |_| {
                    Ok(())
                })
                .optional()?
                .is_none()
            {
                continue;
            }
            let sql = format!(
                "INSERT INTO devices ({}) VALUES ({})",
                names.join(", "),
                vec!["?"; names.len()].join(", ")
            );
            let vals: Vec<rusqlite::types::Value> = names.iter().map(|c| get(n, c)).collect();
            db.execute(&sql, rusqlite::params_from_iter(vals))?;
        }
        let now_people: Vec<Vec<(String, rusqlite::types::Value)>> = {
            let mut st = cur.prepare("SELECT * FROM people")?;
            let col_names: Vec<String> = st.column_names().map(str::to_string).collect();
            let rows = st.query_map([], |r| {
                let mut v = Vec::new();
                for (i, n) in col_names.iter().enumerate() {
                    v.push((n.clone(), r.get::<_, rusqlite::types::Value>(i)?));
                }
                Ok(v)
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let backup_people: Vec<String> = {
            let mut st = db.prepare("SELECT id FROM people")?;
            let it = st.query_map([], |r| r.get(0))?;
            it.collect::<rusqlite::Result<_>>()?
        };
        for id in &backup_people {
            match now_people.iter().find(|p| &id_of(p) == id) {
                None => {
                    if pc.contains("gone") {
                        db.execute(
                            "UPDATE people SET gone = COALESCE(gone, ?), admin = 0 WHERE id = ?",
                            params![now, id],
                        )?;
                    }
                    if pc.contains("pass") {
                        db.execute("UPDATE people SET pass = NULL WHERE id = ?", params![id])?;
                    }
                    db.execute(
                        "UPDATE devices SET removed = COALESCE(removed, ?) WHERE person = ?",
                        params![now, id],
                    )?;
                }
                Some(n) => {
                    let admin = match get(n, "admin") {
                        rusqlite::types::Value::Null => rusqlite::types::Value::Integer(0),
                        v => v,
                    };
                    db.execute(
                        "UPDATE people SET admin = ? WHERE id = ?",
                        params![admin, id],
                    )?;
                    for c in ["pass", "gone", "leave_at"] {
                        if pc.contains(c) && cpc.contains(c) {
                            db.execute(
                                &format!("UPDATE people SET {c} = ? WHERE id = ?"),
                                params![get(n, c), id],
                            )?;
                        }
                    }
                }
            }
        }
        db.execute_batch("DELETE FROM sessions")?;
        db.execute_batch("DELETE FROM invites")?;
        if let Ok(mut st) = cur.prepare("SELECT k, expires FROM nonces WHERE expires > ?") {
            let rows: Vec<(String, i64)> = st
                .query_map(params![now], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (k, e) in rows {
                db.execute(
                    "INSERT OR IGNORE INTO nonces (k, expires) VALUES (?, ?)",
                    params![k, e],
                )?;
            }
        }
        Ok(())
    })();
    match result {
        Ok(()) => db.execute_batch("COMMIT"),
        Err(e) => {
            let _ = db.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

/// Asks for the backup from `date` to be put back at the next start (`askRestore`).
pub fn ask_restore(dir: &Path, date: &str) -> Result<(), String> {
    if !has_backup(dir, date) {
        return Err(format!("There's no backup from {date}."));
    }
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(dir.join(PENDING))
        .map_err(|e| e.to_string())?;
    f.write_all(crate::json::stringify(&serde_json::json!({ "date": date })).as_bytes())
        .map_err(|e| e.to_string())
}

/// At start-up: puts back a backup that was asked for (`restorePending`), once only.
pub fn restore_pending(dir: &Path) -> Result<(), String> {
    let p = dir.join(PENDING);
    if !p.exists() {
        return Ok(());
    }
    let date = std::fs::read_to_string(&p)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("date").and_then(|d| d.as_str()).map(str::to_string))
        .unwrap_or_default();
    let _ = std::fs::remove_file(&p);
    if !has_backup(dir, &date) {
        return Ok(());
    }
    let keep = restore_backup(dir, &date)?;
    crate::log::line(&format!(
        "plenty-connect: put back the backup from {date}; the data from before is in {}",
        keep.display()
    ));
    Ok(())
}
