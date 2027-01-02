//! Invite links that end (0.36.2, K13, `invite-links` in hello.features; on, 48 hours): an admin makes a link for
//! someone new (or for someone already on the server), with a label and a role. It works once and ends after 48
//! hours, or sooner when an admin ends it. The list says which links are waiting, used (by whom, when) or ended; used
//! and ended ones stay on it for 30 days.
//!
//! The code is a join code like any other (its hash in `invites`); the link's label, role and what became of it are
//! kept in `meta` as `invite-links`, so the data folder's shape doesn't change. Routes (admins): `GET` and
//! `POST /api/v1/web/invite-links`, `POST /api/v1/web/invite-links/<id>/end`.
//!
//! 0.36.8 (`invite-links-removed` in hello.features): when a person is removed (or leaves the server), every link
//! for them still waiting is ended with them (`endedWhy: "removed"`), as their codes already stopped working; a link
//! for someone removed can't be made; and a link's code whose person is removed is refused at the join even so.
//! (An admin's own QR code from the recycle bin, `POST /api/v1/web/invite`, still brings someone back.)

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::Store;
use plenty_crypto::encoding::{b64u, sha256};
use rusqlite::params;
use serde_json::{json, Value};

/// How long a link works (48 hours).
pub const LASTS: i64 = 48 * 3_600_000;
/// How long a used or ended link stays on the list (30 days).
const KEEP: i64 = 30 * 86_400_000;
/// The most links kept.
const MOST: usize = 200;
/// The longest label, in characters.
const MOST_LABEL: usize = 60;
/// The roles a link can give someone new (an admin is made on their page, and a guest with Add a guest).
const ROLES: [&str; 4] = ["adult", "teen", "child", "carer"];

const BAD_ROLE: &str = "A link can make someone an Adult, Teen, Child or Carer.";
const BAD_LABEL: &str = "Give the link a label of up to 60 characters, or none.";
const NO_LINK: &str = "There's no invite link like that.";
const NOT_WAITING: &str = "That link was already used or has ended.";
const NO_PERSON: &str = "That person isn't on this server.";
const NO_ADDRESS: &str =
    "Add the server's address at home or away from home first, so phones know where to find it.";

/// A text field of `v`, or "".
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// A number field of `v`.
fn num(v: &Value, k: &str) -> Option<i64> {
    v.get(k).and_then(Value::as_i64)
}

/// Every link kept, oldest first.
fn all(s: &Store) -> Result<Vec<Value>, HttpError> {
    let v = s.meta_get("invite-links")?;
    Ok(v.and_then(|v| v.as_array().cloned()).unwrap_or_default())
}

/// Where a link stands now: waiting, used or ended.
fn status(l: &Value, now: i64) -> &'static str {
    if num(l, "usedAt").is_some() {
        "used"
    } else if num(l, "endedAt").is_some() || num(l, "expires").is_none_or(|e| e <= now) {
        "ended"
    } else {
        "waiting"
    }
}

/// When a link stopped waiting (used, ended early, or ran out).
fn done_at(l: &Value) -> i64 {
    let at = num(l, "usedAt").or_else(|| num(l, "endedAt"));
    at.or_else(|| num(l, "expires")).unwrap_or(0)
}

/// Keeps the list, tidied: used and ended links go after 30 days, and only the newest 200 stay.
fn keep(s: &Store, mut list: Vec<Value>, now: i64) -> Result<(), HttpError> {
    list.retain(|l| status(l, now) == "waiting" || now - done_at(l) < KEEP);
    if list.len() > MOST {
        let extra = list.len() - MOST;
        list = list.split_off(extra);
    }
    s.meta_set("invite-links", &Value::Array(list))?;
    Ok(())
}

/// A person's name, or null.
fn name_of(s: &Store, id: &str) -> Result<Value, HttpError> {
    Ok(json!(s.person(id)?.map(|p| p.name)))
}

/// A link as the admins see it (never its code or hash).
fn shown(s: &Store, l: &Value, now: i64) -> Result<Value, HttpError> {
    let mut out = l.clone();
    if let Some(o) = out.as_object_mut() {
        o.shift_remove("hash");
    }
    let person = name_of(s, text(l, "person"))?;
    let used_by = name_of(s, text(l, "usedBy"))?;
    crate::json::set(&mut out, "personName", person);
    crate::json::set(&mut out, "usedByName", used_by);
    crate::json::set(&mut out, "status", json!(status(l, now)));
    Ok(out)
}

/// `GET /api/v1/web/invite-links`: `{ links, hours }`, newest first: each with its label, role, who it's for, when
/// it ends, and whether it's waiting, used (by whom, when) or ended.
pub fn list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let now = app.clock.now();
    let mut links = Vec::new();
    for l in all(&s)?.iter().rev() {
        links.push(shown(&s, l, now)?);
    }
    let out = json!({ "links": links, "hours": LASTS / 3_600_000 });
    Ok(Answer::Json(out))
}

/// `POST /api/v1/web/invite-links`: `{ label?, role?, person? }`. A new link that works once and ends in 48 hours:
/// `{ link, code, url }` (the join link to share; it's shown only now).
pub fn make(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    let label = match c.body.get("label") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) if x.trim().chars().count() <= MOST_LABEL => x.trim().to_string(),
        _ => return Err(HttpError::new(400, "label", BAD_LABEL)),
    };
    let role = match c.body.get("role") {
        None | Some(Value::Null) => "adult".to_string(),
        Some(Value::String(r)) if ROLES.contains(&r.as_str()) => r.clone(),
        _ => return Err(HttpError::new(400, "role", BAD_ROLE)),
    };
    let person = match c.body.get("person") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let id = crate::jsstr::js_string(Some(v));
            let p = s.person(&id)?;
            // 0.36.8: not for someone removed (the recycle bin's own QR code brings them back)
            let Some(p) = p.filter(|p| p.gone.is_none()) else {
                return Err(HttpError::new(400, "person", NO_PERSON));
            };
            Some(p.id)
        }
    };
    let by = c.me.as_ref().map(|p| p.id.clone());
    Ok(Answer::Json(new_link(
        &mut s,
        &label,
        &role,
        person.as_deref(),
        by,
        now,
    )?))
}

/// Whether phones know where to find the server (an address at home or away); else 409 `address`.
pub fn has_address(s: &Store) -> Result<(), HttpError> {
    let h = s.house()?;
    let a = crate::web::addresses(h.as_ref());
    let none = |k: &str| a.get(k).is_none_or(Value::is_null);
    if none("home") && none("away") {
        return Err(HttpError::new(409, "address", NO_ADDRESS));
    }
    Ok(())
}

/// A new link that works once and ends in 48 hours (`role` one of the link roles, or `admin` for someone made by
/// the new member pack): `{ link, code, url }`.
pub fn new_link(
    s: &mut Store,
    label: &str,
    role: &str,
    person: Option<&str>,
    by: Option<String>,
    now: i64,
) -> Result<Value, HttpError> {
    has_address(s)?;
    let h = s.house()?;
    let code = b64u(&plenty_crypto::keys::random_bytes(18));
    s.add_invite(&code, person, LASTS)?;
    let id = crate::people::new_id("inv", 6);
    let hash = b64u(&sha256(code.as_bytes()));
    let mut l = json!({ "id": id, "hash": hash, "label": label, "role": role, "made": now });
    crate::json::set(&mut l, "expires", json!(now + LASTS));
    crate::json::set(&mut l, "person", json!(person));
    crate::json::set(&mut l, "by", json!(by));
    let mut list = all(s)?;
    list.push(l.clone());
    keep(s, list, now)?;
    s.note(
        "invite-link-made",
        &json!({ "id": id, "role": role, "by": by }),
    )?;
    let url = crate::web::join_link(s, h.as_ref(), &code);
    let link = shown(s, &l, now)?;
    Ok(json!({ "link": link, "code": code, "url": url }))
}

/// `POST /api/v1/web/invite-links/<id>/end`: ends a waiting link now (its code stops working at once).
pub fn end(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    let mut list = all(&s)?;
    let Some(l) = list.iter_mut().find(|l| text(l, "id") == id) else {
        return Err(HttpError::new(404, "not-found", NO_LINK));
    };
    if status(l, now) != "waiting" {
        return Err(HttpError::new(409, "not-waiting", NOT_WAITING));
    }
    let hash = text(l, "hash").to_string();
    s.db.execute("DELETE FROM invites WHERE hash = ?", params![hash])?;
    crate::json::set(l, "endedAt", json!(now));
    let out = shown(&s, l, now)?;
    keep(&s, list, now)?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note("invite-link-ended", &json!({ "id": id, "by": by }))?;
    Ok(Answer::Json(json!({ "ok": true, "link": out })))
}

/// `person` was removed or left the server (0.36.8): every link for them still waiting ends now, with them (their
/// codes were deleted with them), so the list never shows a removed person's link as waiting. How many ended.
pub fn person_gone(s: &mut Store, person: &str, now: i64) -> Result<usize, HttpError> {
    let mut list = all(s)?;
    let mut ended = 0;
    for l in list
        .iter_mut()
        .filter(|l| text(l, "person") == person && status(l, now) == "waiting")
    {
        let hash = text(l, "hash").to_string();
        s.db.execute("DELETE FROM invites WHERE hash = ?", params![hash])?;
        crate::json::set(l, "endedAt", json!(now));
        crate::json::set(l, "endedWhy", json!("removed"));
        ended += 1;
    }
    if ended > 0 {
        keep(s, list, now)?;
        s.note(
            "invite-links-ended",
            &json!({ "person": person, "links": ended, "why": "removed" }),
        )?;
    }
    Ok(ended)
}

/// Whether `code` is an invite link's (or a member pack's) code, rather than an admin's own QR code (0.36.8).
pub fn is_link(s: &Store, code: &str) -> Result<bool, HttpError> {
    let hash = b64u(&sha256(code.as_bytes()));
    Ok(all(s)?.iter().any(|l| text(l, "hash") == hash))
}

/// A phone joined with `code` (after the join went through): if it was an invite link, it's used now, by `person`,
/// and someone new gets the link's role.
pub fn used(s: &Store, code: &str, person: &str, is_new: bool, now: i64) -> Result<(), HttpError> {
    let hash = b64u(&sha256(code.as_bytes()));
    let mut list = all(s)?;
    let Some(l) = list.iter_mut().find(|l| text(l, "hash") == hash) else {
        return Ok(());
    };
    if num(l, "usedAt").is_some() {
        return Ok(());
    }
    crate::json::set(l, "usedAt", json!(now));
    crate::json::set(l, "usedBy", json!(person));
    let role = text(l, "role").to_string();
    if is_new && role != "adult" && ROLES.contains(&role.as_str()) {
        s.meta_set(&format!("role:{person}"), &Value::String(role))?;
    }
    keep(s, list, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_waits_until_it_is_used_ended_or_runs_out() {
        let l = json!({ "expires": 100 });
        assert_eq!(status(&l, 99), "waiting");
        assert_eq!(status(&l, 100), "ended");
        let used = json!({ "expires": 100, "usedAt": 50 });
        assert_eq!(status(&used, 200), "used");
        let ended = json!({ "expires": 100, "endedAt": 20 });
        assert_eq!(status(&ended, 30), "ended");
        assert_eq!(done_at(&ended), 20);
        assert_eq!(LASTS, 172_800_000);
        // 0.36.8: a link ended with its removed person is ended, not waiting
        let removed = json!({ "expires": 100, "endedAt": 40, "endedWhy": "removed" });
        assert_eq!(status(&removed, 50), "ended");
    }
}
