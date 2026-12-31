//! Server health on Home (0.36.0, K5): `GET /api/v1/web/health`, for admins (the web page, or an admin's Plenty
//! Connect app). What's running, the version and whether a newer one is out (from what the update check already
//! asked, never a new request), the disk, the last backup, how many phones listen for instant sync, and what needs
//! fixing, each said in plain words with its fix. Nothing here is a raw code.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::Store;
use plenty_crypto::atrest;
use serde_json::{json, Value};

/// Below this much free disk, Home says the disk is nearly full (or a twentieth of it, whichever is less).
const LOW_DISK: u64 = 10 * 1024 * 1024 * 1024;
/// The newest of the nightly backup's lines.
const LAST_BACKUP: &str = "SELECT kind, detail FROM log WHERE kind IN ('backed-up', 'backup-failed') ORDER BY ts DESC, rowid DESC LIMIT 1";
/// A day in ms.
const DAY: i64 = 86_400_000;

/// The disk the data folder is on: its size and what's free, in bytes.
pub(crate) fn disk(s: &Store) -> Option<(u64, u64)> {
    let st = rustix::fs::statvfs(&s.dir).ok()?;
    let unit = if st.f_frsize > 0 {
        st.f_frsize
    } else {
        st.f_bsize
    };
    let total = st.f_blocks.saturating_mul(unit);
    let free = st.f_bavail.saturating_mul(unit);
    Some((total, free))
}

/// A size in words: "8 GB", "512 MB" (whole numbers, as the health card shows them).
fn size_words(bytes: u64) -> String {
    const MB: u64 = 1024 * 1024;
    if bytes >= 1024 * MB {
        format!("{} GB", bytes / (1024 * MB))
    } else {
        format!("{} MB", bytes / MB)
    }
}

/// Whether the newest of the nightly backup's lines says it failed, and its words.
fn last_backup_failed(s: &Store) -> Result<Option<String>, HttpError> {
    let row: Option<(String, Option<String>)> = {
        let mut st = s.db.prepare(LAST_BACKUP)?;
        let r = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        r.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().next()
    };
    let Some((kind, detail)) = row else {
        return Ok(None);
    };
    if kind != "backup-failed" {
        return Ok(None);
    }
    let words = detail
        .map(|x| atrest::open_text(s.key(), &x, "log"))
        .and_then(|x| serde_json::from_str::<Value>(&x).ok())
        .map(|d| crate::jsstr::js_string(d.get("message")))
        .unwrap_or_default();
    Ok(Some(words))
}

/// What needs fixing, most urgent first: `[{ code, title, message, fix }]`.
fn problems(
    failed: Option<&str>,
    free: Option<u64>,
    total: Option<u64>,
    newer: Option<&str>,
) -> Vec<Value> {
    let mut out = Vec::new();
    if let Some(why) = failed {
        let more = if why.is_empty() {
            String::new()
        } else {
            format!(" ({why})")
        };
        out.push(json!({
            "code": "backup-failed",
            "title": "Last night's backup didn't finish",
            "message": format!("Back up now to try again{more}. If the disk is nearly full, free up space first."),
            "fix": "backup",
        }));
    }
    if let (Some(free), Some(total)) = (free, total) {
        let low = LOW_DISK.min(total / 20);
        if total > 0 && free < low {
            out.push(json!({
                "code": "disk-low",
                "title": "The disk is nearly full",
                "message": format!("{} left. Free up space, then back up again.", size_words(free)),
                "fix": "storage",
            }));
        }
    }
    if let Some(v) = newer {
        out.push(json!({
            "code": "update",
            "title": format!("Plenty Connect {v} is ready"),
            "message": format!("You have {}. Update from Server health.", crate::VERSION),
            "fix": "update",
        }));
    }
    out
}

/// `GET /api/v1/web/health`: the server's health for Home and Server health.
pub fn web(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let now = app.clock.now();
    let (total, free) = disk(&s).unzip();
    let backups = s.backups();
    let kept: u64 = backups.iter().map(|b| b.size).sum();
    let mut last = Value::Null;
    let whole = backups.iter().filter(|b| b.ok);
    // 0.36.4 (K5): how many things the newest backup holds, when the server counted them as it made it
    let counted = s
        .house()?
        .and_then(|h| h.pointer("/backups/things").cloned())
        .unwrap_or(Value::Null);
    if let Some(b) = whole.max_by(|a, b| a.date.cmp(&b.date)) {
        let same = counted.get("date").and_then(Value::as_str) == Some(b.date.as_str());
        let things = if same {
            counted.get("n").cloned()
        } else {
            None
        };
        last = json!({ "date": b.date, "made": b.made, "size": b.size, "things": things });
    }
    let disk_check = s
        .meta_get(crate::nightly::DISK_CHECK)?
        .unwrap_or(Value::Null);
    let failed = last_backup_failed(&s)?;
    let newer = crate::update::cached_newer(&app);
    let devices = s.devices(false)?;
    let people = s.people()?;
    let people = people.iter().filter(|p| p.gone.is_none()).count();
    let push = crate::push::summary(&s, &devices)?;
    // 0.36.0 (SEC-03): where the data key is: a file apart from the data folder, or keys.json inside it
    let key_file = s.key_file.as_ref().map(|f| f.display().to_string());
    let found = problems(failed.as_deref(), free, total, newer.as_deref());
    // the update is the last problem, and only there when something newer is out
    let urgent = found.len() > usize::from(newer.is_some());
    let state = if urgent {
        "problem"
    } else if newer.is_some() {
        "update"
    } else {
        "ok"
    };
    Ok(Answer::Json(json!({
        "state": state,
        "version": crate::VERSION,
        "latest": newer,
        "available": newer.is_some(),
        "started": app.started,
        "runningDays": (now - app.started).max(0) / DAY,
        "disk": { "total": total, "free": free, "used": total.zip(free).map(|(t, f)| t.saturating_sub(f)), "backups": kept },
        "lastBackup": last,
        "backupFailed": failed.is_some(),
        "people": people,
        "devices": devices.len(),
        "push": push,
        "dataKey": { "file": key_file, "apart": key_file.is_some() },
        // 0.36.4 (K5): Server health's rows on the phone
        "diskCheck": disk_check,
        "testRestore": crate::testrestore::summary(&s)?,
        "away": crate::away::summary(&s)?,
        "awayCert": crate::awaycert::summary(&s, now),
        "problems": found,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problems_say_what_to_do_in_words() {
        const GB: u64 = 1 << 30;
        let fine = problems(None, Some(500 * GB), Some(1000 * GB), None);
        assert!(fine.is_empty());
        let p = problems(Some("disk full"), Some(GB), Some(1000 * GB), Some("9.9.9"));
        let codes: Vec<&str> = p
            .iter()
            .filter_map(|x| x.get("code").and_then(Value::as_str))
            .collect();
        assert_eq!(codes, ["backup-failed", "disk-low", "update"]);
        for x in &p {
            let words = x.get("message").and_then(Value::as_str).unwrap_or("");
            assert!(!words.is_empty() && !words.contains('_'), "{words}");
        }
        // a small disk is nearly full only below a twentieth of it
        let small = problems(None, Some(2 * GB), Some(32 * GB), None);
        assert!(small.is_empty());
        let smaller = problems(None, Some(GB), Some(32 * GB), None);
        assert_eq!(smaller.len(), 1);
        assert_eq!(size_words(8 * GB), "8 GB");
        assert_eq!(size_words(512 << 20), "512 MB");
    }
}
