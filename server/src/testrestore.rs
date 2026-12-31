//! Backups that prove themselves (0.36.2, K4, `test-restore` in hello.features): once a week (on by default) the
//! newest nightly backup is opened in a closed-off, read-only copy and checked. Nothing on the server changes. The
//! check: the database's own integrity check, every kind counted, a sample of each kind opened with the data key, and
//! every stored file the backup names found beside it. "Last test restore: OK" is what Home and Backups show.
//!
//! Kept in `meta` as `test-restore` (`{ on }`) and `test-restore-last` (the last result), so the data folder's shape
//! doesn't change. Routes (admins): `GET` and `PUT /api/v1/web/test-restore`, `POST /api/v1/web/test-restore/now`.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::Store;
use plenty_crypto::atrest;
use rusqlite::{params, Connection, OpenFlags};
use serde_json::{json, Value};

const DAY: i64 = 86_400_000;
/// How many of each kind are opened to prove the key opens them.
const SAMPLE: i64 = 20;
const KEY: &str = "test-restore";
const LAST: &str = "test-restore-last";

const BAD_ON: &str = "Send on: true or on: false.";
const NO_BACKUP: &str = "There's no backup to test yet. Back up now first.";

/// Whether the weekly test is on (it is unless an admin turned it off).
fn on(s: &Store) -> Result<bool, HttpError> {
    let kept = s.meta_get(KEY)?;
    Ok(kept.and_then(|v| v.get("on").and_then(Value::as_bool)) != Some(false))
}

fn last(s: &Store) -> Result<Value, HttpError> {
    Ok(s.meta_get(LAST)?.unwrap_or(Value::Null))
}

/// Server health's line on the weekly test (0.36.4, K5): `{ on, at, ok, from }`, `at` null before the first.
pub(crate) fn summary(s: &Store) -> Result<Value, HttpError> {
    let l = last(s)?;
    Ok(json!({
        "on": on(s)?,
        "at": l.get("at").cloned().unwrap_or(Value::Null),
        "ok": l.get("ok").and_then(Value::as_bool),
        "from": l.get("from").cloned().unwrap_or(Value::Null),
    }))
}

/// What a kind is called on the pages.
fn kind_name(coll: &str) -> String {
    crate::webpeople::COLLECTION_NAMES
        .iter()
        .find(|(k, _)| *k == coll)
        .map_or_else(|| coll.to_string(), |(_, v)| (*v).to_string())
}

/// Opens the backup of `date` read-only and checks it. Never fails: what went wrong is the result's `problem`.
fn check(s: &Store, date: &str, now: i64) -> Value {
    let dir = s.dir.join("backups").join(date);
    let result = (|| -> Result<(Vec<Value>, i64), String> {
        let db = Connection::open_with_flags(
            dir.join("plenty.db"),
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|_| "The backup's database couldn't be opened.".to_string())?;
        let ok: String = db
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(|_| "The backup's database couldn't be checked.".to_string())?;
        if ok != "ok" {
            return Err(format!("The backup's database isn't whole: {ok}"));
        }
        let counts: Vec<(String, i64)> = {
            let mut st = db
                .prepare("SELECT coll, COUNT(*) FROM records WHERE deleted = 0 GROUP BY coll ORDER BY coll")
                .map_err(|e| e.to_string())?;
            let rows = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(|e| e.to_string())?;
            rows.collect::<rusqlite::Result<_>>()
                .map_err(|e| e.to_string())?
        };
        let mut kinds = Vec::new();
        for (coll, n) in counts {
            let sample: Vec<(String, Vec<u8>)> = {
                let mut st = db
                    .prepare("SELECT id, data FROM records WHERE coll = ? AND deleted = 0 AND data IS NOT NULL LIMIT ?")
                    .map_err(|e| e.to_string())?;
                let rows = st
                    .query_map(params![coll, SAMPLE], |r| Ok((r.get(0)?, r.get(1)?)))
                    .map_err(|e| e.to_string())?;
                rows.collect::<rusqlite::Result<_>>()
                    .map_err(|e| e.to_string())?
            };
            let opened = sample
                .iter()
                .filter(|(id, blob)| atrest::open(s.key(), blob, &format!("{coll}/{id}")).is_ok())
                .count();
            if opened < sample.len() {
                return Err(format!(
                    "Some of the backup's {} couldn't be opened with this server's key.",
                    kind_name(&coll).to_lowercase()
                ));
            }
            kinds
                .push(json!({ "c": coll, "name": kind_name(&coll), "count": n, "opened": opened }));
        }
        // every stored file the backup names, whole or in pieces (0.31.0: `<hash>.p000000` onwards)
        let named: Vec<(String, Option<i64>)> = {
            let mut st = db
                .prepare("SELECT hash, pieces FROM files")
                .map_err(|e| e.to_string())?;
            let rows = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(|e| e.to_string())?;
            rows.collect::<rusqlite::Result<_>>()
                .map_err(|e| e.to_string())?
        };
        let there = |name: &str| dir.join("files").join(name).exists();
        let missing = named
            .iter()
            .filter(|(h, pieces)| match pieces {
                Some(n) => (0..*n).any(|k| !there(&format!("{h}.p{k:06}"))),
                None => !there(h),
            })
            .count();
        if missing > 0 {
            return Err(format!(
                "{missing} stored files the backup names aren't in it."
            ));
        }
        let files = i64::try_from(named.len()).unwrap_or(i64::MAX);
        Ok((kinds, files))
    })();
    match result {
        Ok((kinds, files)) => {
            json!({ "at": now, "from": date, "ok": true, "kinds": kinds, "files": files, "problem": null })
        }
        Err(problem) => {
            json!({ "at": now, "from": date, "ok": false, "kinds": [], "problem": problem })
        }
    }
}

/// Tests the newest backup now, and keeps the result.
fn run(s: &mut Store, now: i64) -> Result<Option<Value>, HttpError> {
    let Some(newest) = s.backups().into_iter().find(|b| b.ok) else {
        return Ok(None);
    };
    let r = check(s, &newest.date, now);
    s.meta_set(LAST, &r)?;
    let ok = r.get("ok").and_then(Value::as_bool) == Some(true);
    s.note(
        if ok {
            "test-restore-ok"
        } else {
            "test-restore-failed"
        },
        &json!({ "from": newest.date }),
    )?;
    Ok(Some(r))
}

/// The every-minute part: with the test on, on Sundays from 3 am (the server's time), once a week.
pub fn tick(s: &mut Store, now: i64) -> Result<bool, HttpError> {
    if !on(s)? {
        return Ok(false);
    }
    let was = last(s)?.get("at").and_then(Value::as_i64);
    if was.is_some_and(|t| now - t < 6 * DAY) {
        return Ok(false);
    }
    let Ok(t) = jiff::Timestamp::from_millisecond(now) else {
        return Ok(false);
    };
    let z = t.to_zoned(jiff::tz::TimeZone::system());
    if z.weekday() != jiff::civil::Weekday::Sunday || z.hour() < 3 {
        return Ok(false);
    }
    Ok(run(s, now)?.is_some())
}

fn out(s: &Store) -> Result<Value, HttpError> {
    Ok(json!({ "on": on(s)?, "last": last(s)?, "every": "week" }))
}

/// `GET /api/v1/web/test-restore`: `{ on, every, last }`; `last` is `{ at, from, ok, kinds: [{ c, name, count,
/// opened }], files, problem }` or null.
pub fn get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    Ok(Answer::Json(out(&s)?))
}

/// `PUT /api/v1/web/test-restore`: `{ on }`.
pub fn put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let Some(want) = c.body.get("on").and_then(Value::as_bool) else {
        return Err(HttpError::new(400, "on", BAD_ON));
    };
    let mut s = c.app.store()?;
    s.meta_set(KEY, &json!({ "on": want }))?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note("test-restore-changed", &json!({ "on": want, "by": by }))?;
    Ok(Answer::Json(out(&s)?))
}

/// `POST /api/v1/web/test-restore/now`: Test now. The result (as `last`); 409 `no-backup` before any backup.
pub fn now(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let at = app.clock.now();
    match run(&mut s, at)? {
        Some(r) => Ok(Answer::Json(r)),
        None => Err(HttpError::new(409, "no-backup", NO_BACKUP)),
    }
}
