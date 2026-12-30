//! History on the server (0.36.2, K7, `server-history` in hello.features; on, 30 days). Each change to a contact,
//! event, note, list or other everyday thing keeps the version before it for 30 days (the nightly clean-up takes
//! older ones), as notes always did. `GET /api/v1/history/<coll>/<id>` lists a thing's versions, with who and where;
//! `POST /api/v1/history/<coll>/<id>/put-back` `{ rev }` puts one back, and keeps the one it replaces as a version
//! too, so nothing is lost.
//!
//! An admin can turn it off (`GET` and `PUT /api/v1/web/history`, `{ on }`); then only notes keep versions, and the
//! versions already kept go after their 30 days. The choice is kept in `meta` as `history`.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::Store;
use serde_json::{json, Value};

/// How long versions are kept, in days.
pub const DAYS: i64 = 30;

/// The everyday things that keep versions while history is on (texts, calls, tracks, settings, weather and other
/// things that change all the time or are kept elsewhere don't).
pub const KEPT: [&str; 18] = [
    "contacts",
    "calendars",
    "events",
    "notes",
    "todo",
    "places",
    "alarms",
    "wallet",
    "recipes",
    "mealplan",
    "warranties",
    "planthomes",
    "plants",
    "budget",
    "shifts",
    "littlejoey",
    "bookmarks",
    "codes",
];

const NOT_ON: &str = "Send on: true or on: false.";
const BAD_REV: &str = "Say which version to put back (its rev).";
const NOT_HERE: &str = "That isn't on the server.";
const NO_VERSION: &str = "There's no version like that (versions are kept for 30 days).";
const VIEW_ONLY: &str = "Only someone who can change it can put a version back.";
const DELETED: &str = "That was deleted. Put it back from Recently deleted.";

/// Whether history on the server is on (it is unless an admin turned it off).
pub fn on(s: &Store) -> Result<bool, rusqlite::Error> {
    let kept = s.meta_get("history")?;
    Ok(kept.and_then(|v| v.get("on").and_then(Value::as_bool)) != Some(false))
}

/// Whether a change to something in `coll` keeps the version before it.
pub fn keeps(s: &Store, coll: &str) -> Result<bool, rusqlite::Error> {
    Ok(KEPT.contains(&coll) && on(s)?)
}

/// What the admins see: `{ on, days, kinds, versions }`.
fn out(s: &Store) -> Result<Value, HttpError> {
    let n: i64 = s
        .db
        .query_row("SELECT COUNT(*) FROM versions", [], |r| r.get(0))?;
    Ok(json!({ "on": on(s)?, "days": DAYS, "kinds": KEPT, "versions": n }))
}

/// `GET /api/v1/web/history`.
pub fn get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    Ok(Answer::Json(out(&s)?))
}

/// `PUT /api/v1/web/history`: `{ on }`.
pub fn put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let Some(want) = c.body.get("on").and_then(Value::as_bool) else {
        return Err(HttpError::new(400, "on", NOT_ON));
    };
    let app = c.app.clone();
    let mut s = app.store()?;
    s.meta_set("history", &json!({ "on": want }))?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note("history-changed", &json!({ "on": want, "by": by }))?;
    Ok(Answer::Json(out(&s)?))
}

/// `POST /api/v1/history/<coll>/<id>/put-back`: `{ rev }`, from someone who can change it. The thing as it is now
/// becomes a version too. `{ ok, rev }`.
pub fn put_back(c: &mut Ctx) -> Result<Answer, HttpError> {
    let coll = c.m.first().cloned().unwrap_or_default();
    let id = c.m.get(1).cloned().unwrap_or_default();
    let Some(want) = c.body.get("rev").and_then(Value::as_i64) else {
        return Err(HttpError::new(400, "rev", BAD_REV));
    };
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let mut s = app.store()?;
    let Some(cur) = s.get_record(&coll, &id)? else {
        return Err(HttpError::new(404, "not-found", NOT_HERE));
    };
    if !s.can_see_row(&dev.person, &cur)? {
        return Err(HttpError::new(404, "not-found", NOT_HERE));
    }
    if !s.can_edit_in(&dev.person, &coll, &id, &cur.owner, &cur.share)? {
        return Err(HttpError::new(403, "view-only", VIEW_ONLY));
    }
    if cur.deleted {
        return Err(HttpError::new(409, "deleted", DELETED));
    }
    let kept = s.versions(&coll, &id)?;
    let found = kept.into_iter().find(|v| v.rev == want);
    let Some(v) = found.filter(|v| !v.data.is_null()) else {
        return Err(HttpError::new(404, "no-version", NO_VERSION));
    };
    let rev = s.put_record(
        &coll,
        &id,
        &cur.owner,
        &cur.share,
        false,
        Some(&v.data),
        Some(&dev.id),
        true,
        None,
    )?;
    let detail = json!({ "c": coll, "id": id, "rev": want, "by": dev.person });
    s.note("version-put-back", &detail)?;
    crate::push::changed(&app, &s, &dev.id);
    Ok(Answer::Json(json!({ "ok": true, "rev": rev })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyday_things_keep_versions_and_busy_ones_dont() {
        for c in ["contacts", "events", "notes", "todo", "wallet"] {
            assert!(KEPT.contains(&c), "{c}");
        }
        for c in ["messages", "calls", "tracks", "settings", "weather"] {
            assert!(!KEPT.contains(&c), "{c}");
        }
        for c in KEPT {
            assert!(crate::join::COLLECTIONS.contains(&c), "{c}");
        }
        assert_eq!(DAYS, 30);
    }
}
