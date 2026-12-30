//! The old devices tidy-up (0.36.2, K25, `device-tidy` in hello.features). A device here is one phone: every Plenty
//! app joined from it (one group), or a single app that joined on its own. Disconnecting signs it out of Plenty
//! Connect; no data is deleted unless asked, and it can join again with one tap from any Plenty app on it.
//!
//! - **Disconnect quiet devices:** off by default. When an admin turns it on, each night a device that hasn't been in
//!   touch for the time chosen (90 days unless changed) is disconnected.
//! - **Ask when someone has many:** on by default. From 4 devices, a person's devices page offers "Disconnect old
//!   ones": keep the most recent and disconnect the others, or pick each one.
//! - **Delete their data too?** Unticked unless the admin ticks it: then those phones' backups on the server go
//!   too. The nightly tidy-up never deletes anything.
//! - **Undo:** for 10 minutes after an admin disconnects some, they can be brought back as they were.
//!
//! The choices are kept in `meta` as `device-tidy`, and the last disconnect's undo as `device-undo`, so the data
//! folder's shape doesn't change. Routes (admins): `GET` and `PUT /api/v1/web/device-tidy`,
//! `GET /api/v1/web/people/<id>/devices`, `POST /api/v1/web/people/<id>/devices/disconnect` and
//! `POST /api/v1/web/devices/undo`.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::people::DeviceRow;
use crate::store::Store;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Map, Value};

const DAY: i64 = 86_400_000;
/// A device counts as quiet after this many days without being in touch, unless the admin chose otherwise.
pub const QUIET_DAYS: i64 = 90;
/// The shortest and longest quiet times an admin can choose.
const DAYS: std::ops::RangeInclusive<i64> = 30..=730;
/// Someone has many devices from this many.
pub const MANY: usize = 4;
/// How long Undo works after a disconnect.
const UNDO_FOR: i64 = 10 * 60_000;

const BAD_DAYS: &str = "Choose between 30 and 730 days.";
const NO_PERSON: &str = "That person isn't on this server.";
const NONE_PICKED: &str = "Pick at least one of their devices to disconnect.";
const NOT_THEIRS: &str = "Those aren't all this person's devices.";
const NO_UNDO: &str = "There's nothing to undo (Undo works for 10 minutes).";
const BAD_DATA: &str = "Delete their data too is yes or no.";
const BAD_KEEP: &str = "Say which devices to disconnect, or keep the most recent.";

/// One phone of a person's: its key (`grp_…`, or the app's own device id), name, app devices and when last seen.
struct Phone {
    key: String,
    name: String,
    ids: Vec<String>,
    apps: Vec<String>,
    seen: i64,
}

/// The admin's choices: `{ quietOff, quietDays, askMany }`.
pub fn settings(s: &Store) -> Result<Value, HttpError> {
    let kept = s.meta_get("device-tidy")?.unwrap_or(Value::Null);
    let on = kept.get("quietOff").and_then(Value::as_bool);
    let days = kept.get("quietDays").and_then(Value::as_i64);
    let ask = kept.get("askMany").and_then(Value::as_bool);
    Ok(json!({
        "quietOff": on.unwrap_or(false),
        "quietDays": days.filter(|d| DAYS.contains(d)).unwrap_or(QUIET_DAYS),
        "askMany": ask.unwrap_or(true),
        "many": MANY,
    }))
}

/// Which phone a device row belongs to.
fn key_of(d: &DeviceRow) -> String {
    match &d.grp {
        Some(g) => format!("grp_{}", g.chars().take(12).collect::<String>()),
        None => d.id.clone(),
    }
}

/// Every connected phone, by person, the most recently seen first.
fn phones(s: &Store) -> Result<Vec<(String, Phone)>, HttpError> {
    let mut by: Vec<(String, Phone)> = Vec::new();
    for d in s.devices(false)? {
        let key = key_of(&d);
        let seen = d.seen.unwrap_or(d.added).max(d.added);
        let app = d.app.clone().unwrap_or_default();
        match by.iter_mut().find(|(p, x)| *p == d.person && x.key == key) {
            Some((_, x)) => {
                x.ids.push(d.id.clone());
                x.apps.push(app);
                x.seen = x.seen.max(seen);
            }
            None => {
                let x = Phone {
                    key,
                    name: d.name.clone(),
                    ids: vec![d.id.clone()],
                    apps: vec![app],
                    seen,
                };
                by.push((d.person.clone(), x));
            }
        }
    }
    by.sort_by_key(|(_, x)| std::cmp::Reverse(x.seen));
    Ok(by)
}

/// One person's connected phones, the most recently seen first.
fn phones_of(s: &Store, person: &str) -> Result<Vec<Phone>, HttpError> {
    let all = phones(s)?;
    Ok(all
        .into_iter()
        .filter(|(p, _)| p == person)
        .map(|(_, x)| x)
        .collect())
}

/// How long a device can be quiet before it counts as old, in ms.
pub fn quiet_ms(set: &Value) -> i64 {
    let days = set.get("quietDays").and_then(Value::as_i64);
    days.unwrap_or(QUIET_DAYS) * DAY
}

/// `GET /api/v1/web/device-tidy`: the choices, and how many devices and people there are and how many are quiet.
pub fn get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let now = app.clock.now();
    let set = settings(&s)?;
    let all = phones(&s)?;
    let old = quiet_ms(&set);
    let quiet = all.iter().filter(|(_, x)| now - x.seen > old).count();
    let mut people: Vec<&str> = all.iter().map(|(p, _)| p.as_str()).collect();
    people.sort_unstable();
    people.dedup();
    let mut out = set;
    crate::json::set(&mut out, "devices", json!(all.len()));
    crate::json::set(&mut out, "people", json!(people.len()));
    crate::json::set(&mut out, "quiet", json!(quiet));
    Ok(Answer::Json(out))
}

/// `PUT /api/v1/web/device-tidy`: `{ quietOff?, quietDays?, askMany? }`; what isn't sent stays as it is.
pub fn put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let mut set = settings(&s)?;
    for k in ["quietOff", "askMany"] {
        match c.body.get(k) {
            None => {}
            Some(Value::Bool(b)) => crate::json::set(&mut set, k, json!(b)),
            Some(_) => return Err(HttpError::new(400, k, "Send true or false.")),
        }
    }
    if let Some(v) = c.body.get("quietDays") {
        let d = v.as_i64().filter(|d| DAYS.contains(d));
        let d = d.ok_or_else(|| HttpError::new(400, "quietDays", BAD_DAYS))?;
        crate::json::set(&mut set, "quietDays", json!(d));
    }
    if let Some(m) = set.as_object_mut() {
        m.shift_remove("many");
    }
    s.meta_set("device-tidy", &set)?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note("device-tidy-changed", &json!({ "by": by, "set": set }))?;
    let out = settings(&s)?;
    Ok(Answer::Json(out))
}

/// `GET /api/v1/web/people/<id>/devices`: `{ phones, ask, quiet }`: each phone with its name, apps, when last seen,
/// whether it's the most recent and whether it's quiet; `ask` when the admin should be offered "Disconnect old ones".
pub fn person(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let s = app.store()?;
    let now = app.clock.now();
    if s.person(&id)?.is_none() {
        return Err(HttpError::new(404, "not-found", NO_PERSON));
    }
    let set = settings(&s)?;
    let old = quiet_ms(&set);
    let mine = phones_of(&s, &id)?;
    let mut out = Vec::new();
    for (i, x) in mine.iter().enumerate() {
        out.push(json!({
            "key": x.key, "name": x.name, "apps": x.apps, "seen": x.seen,
            "mostRecent": i == 0, "quiet": now - x.seen > old,
        }));
    }
    let quiet = mine.iter().filter(|x| now - x.seen > old).count();
    let ask_on = set.get("askMany").and_then(Value::as_bool) == Some(true);
    let ask = ask_on && mine.len() >= MANY;
    Ok(Answer::Json(
        json!({ "phones": out, "ask": ask, "quiet": quiet }),
    ))
}

/// Disconnects these phones (each app on them); gives the device rows taken off and their parcel keys, for Undo.
/// With `data`, each phone's backups on the server go too (Undo can't bring those back).
fn disconnect(s: &mut Store, picked: &[&Phone], data: bool) -> Result<Vec<Value>, HttpError> {
    let mut gone = Vec::new();
    for x in picked {
        for d in &x.ids {
            if data {
                let backups: Vec<String> = {
                    let mut st =
                        s.db.prepare("SELECT id FROM phone_backups WHERE device = ?")?;
                    let r = st.query_map(params![d], |r| r.get(0))?;
                    r.collect::<rusqlite::Result<_>>()?
                };
                // each goes the usual way, so a big backup's file goes with it
                for b in backups {
                    s.delete_phone_backup(&b)?;
                }
            }
            let key: Option<(String, Option<String>, i64)> =
                s.db.query_row(
                    "SELECT key, app, added FROM inbox_keys WHERE device = ?",
                    params![d],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            if s.remove_device(d)? {
                let inbox = key.map(|(k, a, at)| json!({ "key": k, "app": a, "added": at }));
                gone.push(json!({ "id": d, "inbox": inbox }));
            }
        }
    }
    Ok(gone)
}

/// `POST /api/v1/web/people/<id>/devices/disconnect`: `{ keep: "recent" }` disconnects all but the most recent
/// phone; `{ phones: [key…] }` disconnects those. `deleteData: true` (off unless sent) deletes those phones'
/// backups on the server too. `{ disconnected, undoUntil }`.
pub fn disconnect_some(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    if s.person(&id)?.is_none() {
        return Err(HttpError::new(404, "not-found", NO_PERSON));
    }
    let mine = phones_of(&s, &id)?;
    let picked: Vec<&Phone> = match (c.body.get("keep"), c.body.get("phones")) {
        (Some(Value::String(k)), None) if k == "recent" => mine.iter().skip(1).collect(),
        (None, Some(Value::Array(keys))) => {
            let text = |k: &Value| crate::jsstr::js_string(Some(k));
            let keys: Vec<String> = keys.iter().map(text).collect();
            if keys.is_empty() {
                return Err(HttpError::new(400, "phones", NONE_PICKED));
            }
            if keys.iter().any(|k| !mine.iter().any(|x| x.key == *k)) {
                return Err(HttpError::new(400, "phones", NOT_THEIRS));
            }
            mine.iter().filter(|x| keys.contains(&x.key)).collect()
        }
        _ => return Err(HttpError::new(400, "keep", BAD_KEEP)),
    };
    let data = match c.body.get("deleteData") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(HttpError::new(400, "deleteData", BAD_DATA)),
    };
    let n = picked.len();
    let gone = disconnect(&mut s, &picked, data)?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    let undo = json!({ "at": now, "by": by, "person": id, "devices": gone });
    s.meta_set("device-undo", &undo)?;
    let detail = json!({ "person": id, "phones": n, "by": by, "deleteData": data });
    s.note("devices-disconnected", &detail)?;
    let until = now + UNDO_FOR;
    Ok(Answer::Json(
        json!({ "ok": true, "disconnected": n, "undoUntil": until }),
    ))
}

/// `POST /api/v1/web/devices/undo`: brings back the devices the last disconnect took off, within 10 minutes.
/// (Restock's own phone inside isn't brought back: a Restock joins again by itself.)
pub fn undo(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    let kept = s.meta_get("device-undo")?.unwrap_or(Value::Null);
    let at = kept.get("at").and_then(Value::as_i64);
    if at.is_none_or(|t| now - t > UNDO_FOR) {
        return Err(HttpError::new(409, "no-undo", NO_UNDO));
    }
    let empty = Vec::new();
    let list = kept.get("devices").and_then(Value::as_array);
    let list = list.unwrap_or(&empty);
    let mut back = 0;
    for d in list {
        let id = d.get("id").and_then(Value::as_str).unwrap_or("");
        let n = s.db.execute(
            "UPDATE devices SET removed = NULL WHERE id = ? AND removed IS NOT NULL AND replaced_by IS NULL",
            params![id],
        )?;
        back += n;
        if let Some(k) = d.get("inbox").filter(|v| !v.is_null()) {
            let key = k.get("key").and_then(Value::as_str).unwrap_or("");
            let app_key = k.get("app").and_then(Value::as_str);
            let added = k.get("added").and_then(Value::as_i64).unwrap_or(now);
            s.db.execute(
                "INSERT OR IGNORE INTO inbox_keys (device, key, app, added) VALUES (?, ?, ?, ?)",
                params![id, key, app_key, added],
            )?;
        }
    }
    s.meta_set("device-undo", &Value::Null)?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note("devices-back", &json!({ "devices": back, "by": by }))?;
    Ok(Answer::Json(json!({ "ok": true, "back": back })))
}

/// The nightly part: with Disconnect quiet devices on, every phone quiet for longer than chosen is disconnected.
pub fn nightly(s: &mut Store, now: i64) -> Result<usize, HttpError> {
    let set = settings(s)?;
    if set.get("quietOff").and_then(Value::as_bool) != Some(true) {
        return Ok(0);
    }
    let old = quiet_ms(&set);
    let all = phones(s)?;
    let quiet: Vec<&Phone> = all
        .iter()
        .map(|(_, x)| x)
        .filter(|x| now - x.seen > old)
        .collect();
    if quiet.is_empty() {
        return Ok(0);
    }
    let n = quiet.len();
    disconnect(s, &quiet, false)?;
    let mut detail = Map::new();
    detail.insert("phones".into(), json!(n));
    detail.insert("by".into(), json!("quiet devices"));
    s.note("devices-disconnected", &Value::Object(detail))?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tidy_up_is_off_and_asks_from_four_devices() {
        assert_eq!(QUIET_DAYS, 90);
        assert_eq!(MANY, 4);
        assert!(DAYS.contains(&QUIET_DAYS));
        assert!(!DAYS.contains(&7));
        assert_eq!(quiet_ms(&json!({})), 90 * DAY);
        assert_eq!(quiet_ms(&json!({ "quietDays": 30 })), 30 * DAY);
    }
}
