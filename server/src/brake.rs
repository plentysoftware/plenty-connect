//! The mass-delete brake (0.36.0, ENG-10): a phone that deletes more than half of one kind of a person's things
//! within an hour (and at least 50 of them) is stopped on the server, and the person is asked first ("This phone
//! wants to delete 2,400 of 2,500 contacts. Go ahead?"). Nothing is deleted while it waits. Admins can pick other
//! limits (at least 20, 50, 100 or 250 things; 25, 50, 75 or 90 per cent). Go ahead lets that
//! phone's deletes of that kind through for an hour; Keep them refuses them for an hour, and the phone is told
//! they're kept (it gets them back at its next full sync). Admins can see the holds and answer them on the web
//! page, and bring back everything one person's phones deleted since a time, from the server's copies (kept 30
//! days, as Recently deleted).
//!
//! Kept in `meta`: `delete-holds`, a list of `{ id, device, person, c, count, total, at, state, answered }`, and
//! `delete-counts:<device>`, `{ <c>: { since, n, base } }`.
//! Routes: `GET /api/v1/mine/deletes/held` and `POST /api/v1/mine/deletes/held/<id>` (a phone, the person's
//! own); `GET /api/v1/web/deletes/held`, `POST /api/v1/web/deletes/held/<id>` and
//! `POST /api/v1/web/deleted/bring-back` (admins).

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::{Device, Store};
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Fewer deletes than this within the hour never stop, unless the admin picks another of `MINS`.
pub const MIN: i64 = 50;
/// The share of a kind (per cent) that, deleted within the hour, stops a phone, unless the admin picks another.
pub const SHARE: i64 = 50;
/// What the admin may pick.
const MINS: [i64; 4] = [20, 50, 100, 250];
const SHARES: [i64; 4] = [25, 50, 75, 90];
const LIMITS: &str = "delete-brake";
/// The hour deletes are counted in, and how long an answer holds.
pub const WINDOW: i64 = 3_600_000;
/// The most holds kept.
const MOST: usize = 100;
/// The most things one bring-back puts back.
const MOST_BACK: usize = 20_000;
const HOLDS: &str = "delete-holds";
const BASE: &str = "SELECT COUNT(*) FROM records WHERE coll = ? AND deleted = 0 \
    AND (owner = ? OR owner = 'household')";
const GONE: &str = "SELECT coll, id FROM records WHERE deleted = 1 AND updated >= ? \
    AND by IN (SELECT id FROM devices WHERE person = ?) ORDER BY updated DESC";
const NO_HOLD: &str = "There's no waiting delete like that.";
const PICK: &str = "Pick at least 20, 50, 100 or 250 things, and 25, 50, 75 or 90 per cent.";

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

fn num(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}

fn holds(s: &Store) -> Result<Vec<Value>, HttpError> {
    let v = s.meta_get(HOLDS)?;
    Ok(v.and_then(|v| v.as_array().cloned()).unwrap_or_default())
}

fn counts_key(device: &str) -> String {
    format!("delete-counts:{device}")
}

fn is_delete(ch: &Value) -> bool {
    ch.get("deleted").is_some_and(crate::web::truthy)
}

/// The words a phone is given for a held kind.
fn words(state: &str, count: i64, total: i64, c: &str) -> String {
    if state == "kept" {
        format!("You said to keep them: these {c} stay on the server. Sync again to get them back.")
    } else {
        format!("This phone wants to delete {count} of {total} {c}. Go ahead?")
    }
}

/// The admin's limits: `(min, share)`.
fn limits(s: &Store) -> Result<(i64, i64), HttpError> {
    let v = s.meta_get(LIMITS)?.unwrap_or(Value::Null);
    let pick = |k: &str, all: &[i64], d: i64| {
        let n = v.get(k).and_then(Value::as_i64);
        n.filter(|n| all.contains(n)).unwrap_or(d)
    };
    Ok((pick("min", &MINS, MIN), pick("share", &SHARES, SHARE)))
}

/// The limits for hello (0.36.4): `{ min, share, windowMinutes }`, so a phone's own brake stops where the server's
/// does.
pub fn hello(s: &Store) -> Result<Value, HttpError> {
    let (min, share) = limits(s)?;
    Ok(json!({ "min": min, "share": share, "windowMinutes": WINDOW / 60_000 }))
}

/// Whether `n` deletes out of `base` things pull the brake, at `min` and `share` per cent.
pub fn too_many(n: i64, base: i64, (min, share): (i64, i64)) -> bool {
    n >= min && n * 100 > base * share
}

/// Before a sync's changes go in: the kinds whose deletes wait, each with what the phone is told. Counts the
/// deletes of things still there, per kind, within the hour.
pub fn check(
    s: &mut Store,
    dev: &Device,
    list: &[Value],
    now: i64,
) -> Result<BTreeMap<String, Value>, HttpError> {
    let mut asked: BTreeMap<String, i64> = BTreeMap::new();
    for ch in list.iter().filter(|ch| is_delete(ch)) {
        let c = crate::jsstr::js_string(ch.get("c"));
        let id = crate::jsstr::js_string(ch.get("id"));
        if s.get_record(&c, &id)?.is_some_and(|r| !r.deleted) {
            *asked.entry(c).or_default() += 1;
        }
    }
    let mut out = BTreeMap::new();
    if asked.is_empty() {
        return Ok(out);
    }
    let ck = counts_key(&dev.id);
    let counts = s.meta_get(&ck)?.filter(Value::is_object);
    let mut counts = counts.unwrap_or_else(|| json!({}));
    let mut all = holds(s)?;
    let mut new_holds = Vec::new();
    let lim = limits(s)?;
    for (c, k) in asked {
        let mine = |h: &Value| text(h, "device") == dev.id && text(h, "c") == c;
        let recent = |h: &Value| text(h, "state") != "waiting" && now - num(h, "answered") < WINDOW;
        let answer = all.iter().rev().find(|h| mine(h) && recent(h));
        if let Some(a) = answer {
            if text(a, "state") == "kept" {
                let w = words("kept", num(a, "count"), num(a, "total"), &c);
                let r = json!({ "error": "kept", "hold": a.get("id"), "message": w });
                out.insert(c.clone(), r);
            }
            continue;
        }
        let entry = counts.get(&c).filter(|e| now - num(e, "since") < WINDOW);
        let (since, n, base) = match entry {
            Some(e) => (num(e, "since"), num(e, "n"), num(e, "base")),
            None => {
                let base: i64 = s.db.query_row(BASE, params![c, dev.person], |r| r.get(0))?;
                (now, 0, base)
            }
        };
        let stop = too_many(n + k, base, lim);
        if stop {
            let waiting = all
                .iter_mut()
                .rev()
                .find(|h| mine(h) && text(h, "state") == "waiting");
            let id = if let Some(h) = waiting {
                crate::json::set(h, "count", json!(n + k));
                text(h, "id").to_string()
            } else {
                let id = crate::people::new_id("del", 6);
                new_holds.push(json!({
                    "id": id, "device": dev.id, "person": dev.person, "c": c,
                    "count": n + k, "total": base, "at": now, "state": "waiting"
                }));
                id
            };
            let w = words("waiting", n + k, base, &c);
            let r = json!({ "error": "held", "hold": id, "message": w });
            out.insert(c.clone(), r);
        }
        let kept = if stop { n } else { n + k };
        let e = json!({ "since": since, "n": kept, "base": base });
        crate::json::set(&mut counts, &c, e);
    }
    s.meta_set(&ck, &counts)?;
    let held = !out.is_empty();
    for h in &new_holds {
        let (c, count) = (h.get("c"), h.get("count"));
        let detail = json!({ "person": dev.person, "device": dev.id, "c": c, "count": count });
        s.note("delete-held", &detail)?;
    }
    all.extend(new_holds);
    if all.len() > MOST {
        let extra = all.len() - MOST;
        all = all.split_off(extra);
    }
    if held {
        s.meta_set(HOLDS, &Value::Array(all))?;
    }
    Ok(out)
}

/// What a held change's result is, when its kind waits: `{ c, id, error, hold, message }`.
pub fn held(map: &BTreeMap<String, Value>, change: &Value) -> Option<Value> {
    if !is_delete(change) {
        return None;
    }
    let c = crate::jsstr::js_string(change.get("c"));
    let mut r = map.get(&c)?.clone();
    crate::json::set(&mut r, "c", Value::String(c));
    let id = change.get("id").cloned().unwrap_or(Value::Null);
    crate::json::set(&mut r, "id", id);
    Some(r)
}

/// A hold with the phone's name.
fn shown(s: &Store, h: &Value) -> Result<Value, HttpError> {
    let mut h = h.clone();
    let name = s.device(text(&h, "device"))?.map(|d| d.name);
    crate::json::set(&mut h, "deviceName", json!(name));
    let who = s.person(text(&h, "person"))?.map(|p| p.name);
    crate::json::set(&mut h, "personName", json!(who));
    Ok(h)
}

fn waiting_for(s: &Store, person: Option<&str>) -> Result<Vec<Value>, HttpError> {
    let mut out = Vec::new();
    for h in holds(s)? {
        let theirs = person.is_none_or(|p| text(&h, "person") == p);
        if theirs && text(&h, "state") == "waiting" {
            out.push(shown(s, &h)?);
        }
    }
    Ok(out)
}

/// Answers a hold: `{ go: true }` lets the deletes through for an hour, `{ go: false }` keeps the things.
fn answer(c: &mut Ctx, person: Option<&str>, by: &str) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let Some(go) = c.body.get("go").and_then(Value::as_bool) else {
        let w = "Say { go: true } or { go: false }.";
        return Err(HttpError::new(400, "go", w));
    };
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    let mut all = holds(&s)?;
    let found = all.iter_mut().find(|h| {
        text(h, "id") == id
            && text(h, "state") == "waiting"
            && person.is_none_or(|p| text(h, "person") == p)
    });
    let Some(h) = found else {
        return Err(HttpError::new(404, "not-found", NO_HOLD));
    };
    let state = if go { "allowed" } else { "kept" };
    crate::json::set(h, "state", json!(state));
    crate::json::set(h, "answered", json!(now));
    let (who, kind) = (h.get("person").cloned(), h.get("c").cloned());
    let detail = json!({ "person": who, "c": kind, "state": state, "by": by });
    // the count starts again, so the go-ahead covers what was asked and no more than the hour
    let ck = counts_key(text(h, "device"));
    s.meta_set(HOLDS, &Value::Array(all))?;
    s.meta_set(&ck, &json!({}))?;
    s.note("delete-answered", &detail)?;
    Ok(Answer::Json(json!({ "ok": true, "state": state })))
}

/// `GET /api/v1/mine/deletes/held`: `{ held: [...] }`, this person's waiting deletes.
pub fn mine(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let s = app.store()?;
    let held = waiting_for(&s, Some(dev.person.as_str()))?;
    Ok(Answer::Json(json!({ "held": held })))
}

/// `POST /api/v1/mine/deletes/held/<id>`: the person answers, from any of their phones.
pub fn mine_answer(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    answer(c, Some(dev.person.as_str()), &dev.person)
}

/// `GET /api/v1/web/deletes/held`: every waiting delete (admins).
pub fn web_list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let held = waiting_for(&s, None)?;
    Ok(Answer::Json(json!({ "held": held })))
}

/// `POST /api/v1/web/deletes/held/<id>`: an admin answers.
pub fn web_answer(c: &mut Ctx) -> Result<Answer, HttpError> {
    answer(c, None, "web")
}

/// `GET /api/v1/web/delete-brake`: `{ min, share, mins, shares }`, the admin's limits and the choices.
pub fn web_limits(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let (min, share) = limits(&s)?;
    let out = json!({ "min": min, "share": share, "mins": MINS, "shares": SHARES });
    Ok(Answer::Json(out))
}

/// `PUT /api/v1/web/delete-brake`: `{ min, share }`, each one of the choices.
pub fn web_set_limits(c: &mut Ctx) -> Result<Answer, HttpError> {
    let min = c.body.get("min").and_then(Value::as_i64);
    let share = c.body.get("share").and_then(Value::as_i64);
    let (Some(min), Some(share)) = (min, share) else {
        return Err(HttpError::new(400, "limits", PICK));
    };
    if !MINS.contains(&min) || !SHARES.contains(&share) {
        return Err(HttpError::new(400, "limits", PICK));
    }
    let app = c.app.clone();
    let mut s = app.store()?;
    let set = json!({ "min": min, "share": share });
    s.meta_set(LIMITS, &set)?;
    s.note("delete-brake-changed", &set)?;
    let out = json!({ "ok": true, "min": min, "share": share });
    Ok(Answer::Json(out))
}

/// `POST /api/v1/web/deleted/bring-back`: `{ person, since }`: puts back everything that person's phones deleted
/// since then (ms), from the server's copies. `{ ok, back, notKept }`.
pub fn bring_back(c: &mut Ctx) -> Result<Answer, HttpError> {
    let person = crate::jsstr::js_string(c.body.get("person"));
    let since = c.body.get("since").and_then(Value::as_i64);
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    let since = since.filter(|t| *t > 0 && *t <= now);
    let known = s.person(&person)?.is_some();
    let Some(since) = since.filter(|_| known) else {
        let w = "Pick a person and a time in the past.";
        return Err(HttpError::new(400, "bad", w));
    };
    let mut gone: Vec<(String, String)> = {
        let mut q = s.db.prepare(GONE)?;
        let rows = q.query_map(params![since, person], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    gone.truncate(MOST_BACK);
    s.db.execute_batch("BEGIN IMMEDIATE")?;
    let (mut back, mut not_kept) = (0usize, 0usize);
    for (coll, id) in &gone {
        match s.put_back(coll, id, "web", 0) {
            Ok(Some(b)) => back += b.len(),
            Ok(None) => not_kept += 1,
            Err(e) => {
                let _ = s.db.execute_batch("ROLLBACK");
                return Err(e.into());
            }
        }
    }
    s.db.execute_batch("COMMIT")?;
    let detail = json!({ "person": person, "since": since, "back": back, "notKept": not_kept });
    s.note("brought-back", &detail)?;
    if back > 0 {
        crate::push::changed(&app, &s, "web");
    }
    let out = json!({ "ok": true, "back": back, "notKept": not_kept });
    Ok(Answer::Json(out))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_brake_needs_fifty_and_more_than_half() {
        let d = (MIN, SHARE);
        assert!(!too_many(49, 50, d), "under 50 never stops");
        assert!(too_many(50, 99, d));
        assert!(!too_many(50, 100, d), "exactly half goes through");
        assert!(too_many(2400, 2500, d));
        assert!(!too_many(100, 2500, d));
        assert!(too_many(20, 30, (20, 50)), "the admin's lower limit");
        assert!(!too_many(60, 100, (50, 75)));
    }

    #[test]
    fn a_held_result_names_the_change() {
        let mut m = BTreeMap::new();
        let h = json!({ "error": "held", "hold": "del_x" });
        m.insert("contacts".to_string(), h);
        let gone = json!({ "c": "contacts", "id": "a.1", "deleted": true });
        let r = held(&m, &gone).unwrap();
        assert_eq!(r.get("id"), Some(&json!("a.1")));
        assert_eq!(r.get("error"), Some(&json!("held")));
        let changed = json!({ "c": "contacts", "id": "a.1", "data": {} });
        assert!(held(&m, &changed).is_none());
        let other = json!({ "c": "notes", "id": "a.1", "deleted": true });
        assert!(held(&m, &other).is_none());
    }
}
