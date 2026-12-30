//! The storage clean-up helper (0.36.2, K17, `storage-tidy` in hello.features): for one person, what takes their room
//! on the server, and a Tidy for each line that can go. Nothing goes without the admin asking (the app asks first).
//!
//! - **Old phone backups:** backups from that person's phones that are disconnected or quiet (not in touch for the
//!   tidy-up's quiet time, 90 days unless changed). Tidy deletes them; the phones still in use keep theirs.
//! - **Recently deleted:** their deleted things' last copies and versions, which go by themselves after 30 days.
//!   Empty deletes them now (as an emptied bin does, `POST /api/v1/mine/deleted/forget`).
//! - **Other:** everything else of theirs (their things, files and parcels waiting); nothing to tidy here.
//!
//! Routes (admins): `GET /api/v1/web/storage/people/<id>` and `POST /api/v1/web/storage/people/<id>/tidy`.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::Store;
use rusqlite::params;
use serde_json::{json, Value};

const DAY: i64 = 86_400_000;
/// Deleted things' copies are kept this long.
const KEPT_DAYS: i64 = 30;

const NO_PERSON: &str = "That person isn't on this server.";
const BAD_KIND: &str = "Say what to tidy: backups or deleted.";

/// The backups from this person's phones that aren't in use: (backup id, size, device).
fn old_backups(s: &Store, person: &str, now: i64) -> Result<Vec<(String, i64, String)>, HttpError> {
    let set = crate::devtidy::settings(s)?;
    let old = now - crate::devtidy::quiet_ms(&set);
    let mut st = s.db.prepare(
        "SELECT b.id, b.size, b.device FROM phone_backups b JOIN devices d ON d.id = b.device
         WHERE d.person = ? AND (d.removed IS NOT NULL OR COALESCE(d.seen, d.added) < ?) ORDER BY b.made",
    )?;
    let rows = st
        .query_map(params![person, old], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<rusqlite::Result<Vec<(String, i64, String)>>>()?;
    Ok(rows)
}

/// This person's deleted things that still have copies: (collection, id, bytes, when deleted).
fn deleted(s: &Store, person: &str) -> Result<Vec<(String, String, i64, i64)>, HttpError> {
    let mut st = s.db.prepare(
        "SELECT r.coll, r.id, COALESCE(SUM(LENGTH(v.data)), 0), r.updated FROM records r
         JOIN versions v ON v.coll = r.coll AND v.id = r.id
         WHERE r.owner = ? AND r.deleted = 1 GROUP BY r.coll, r.id ORDER BY r.updated",
    )?;
    let rows = st
        .query_map(params![person], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<rusqlite::Result<Vec<(String, String, i64, i64)>>>()?;
    Ok(rows)
}

/// `GET /api/v1/web/storage/people/<id>`: `{ used, limit, lines: [{ kind, bytes, count, phones?, goesInDays? }] }`,
/// `kind` one of `backups`, `deleted` and `other` (`limit` 0: no limit).
pub fn person(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let s = app.store()?;
    let now = app.clock.now();
    if s.person(&id)?.is_none() {
        return Err(HttpError::new(404, "not-found", NO_PERSON));
    }
    let used = app.used_now(&s, &id)?;
    let limit = app.limit_for(&s, &id);
    let backups = old_backups(&s, &id, now)?;
    let b_bytes: i64 = backups.iter().map(|b| b.1).sum();
    let mut phones: Vec<&str> = backups.iter().map(|b| b.2.as_str()).collect();
    phones.sort_unstable();
    phones.dedup();
    let gone = deleted(&s, &id)?;
    let d_bytes: i64 = gone.iter().map(|d| d.2).sum();
    let first = gone.iter().map(|d| d.3).min();
    let goes = first.map(|t| ((t + KEPT_DAYS * DAY - now) / DAY).max(0));
    let other = (used - b_bytes - d_bytes).max(0);
    let lines = json!([
        { "kind": "backups", "bytes": b_bytes, "count": backups.len(), "phones": phones.len() },
        { "kind": "deleted", "bytes": d_bytes, "count": gone.len(), "goesInDays": goes },
        { "kind": "other", "bytes": other, "count": Value::Null },
    ]);
    let out = json!({ "used": used, "limit": limit, "lines": lines });
    Ok(Answer::Json(out))
}

/// `POST /api/v1/web/storage/people/<id>/tidy`: `{ kind: "backups" | "deleted" }`. Old phone backups are deleted, or
/// Recently deleted is emptied. `{ ok, freed, count }`; 400 `kind`.
pub fn tidy(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let kind = crate::jsstr::js_string(c.body.get("kind"));
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    if s.person(&id)?.is_none() {
        return Err(HttpError::new(404, "not-found", NO_PERSON));
    }
    let (freed, count) = match kind.as_str() {
        "backups" => {
            let old = old_backups(&s, &id, now)?;
            for (b, _, _) in &old {
                s.delete_phone_backup(b)?;
            }
            (old.iter().map(|b| b.1).sum::<i64>(), old.len())
        }
        "deleted" => {
            let gone = deleted(&s, &id)?;
            for (coll, rid, _, _) in &gone {
                crate::history::forget_one(&s, coll, rid)?;
            }
            (gone.iter().map(|d| d.2).sum::<i64>(), gone.len())
        }
        _ => return Err(HttpError::new(400, "kind", BAD_KIND)),
    };
    let by = c.me.as_ref().map(|p| p.id.clone());
    let detail = json!({ "person": id, "kind": kind, "count": count, "by": by });
    s.note("storage-tidied", &detail)?;
    let out = json!({ "ok": true, "freed": freed, "count": count });
    Ok(Answer::Json(out))
}
