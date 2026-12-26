//! Requests to the admins (0.36.0, F6 and Declan's feedback 8): when a teen or a child wants something that needs an
//! adult's OK (a new contact, an app, a share), their app asks the server, and it goes to the admins only: a row in
//! the Plenty Connect app's Waiting for you (with Allow), a ping to their phones, and an email when the email link
//! (K23) and its notices are on. Other apps never see it. The asker's app hears the answer.
//!
//! Kept in `meta` as `requests` (the newest 500; answered ones for 30 days), so the data folder's shape doesn't
//! change. Routes: `POST` and `GET /api/v1/requests` (a phone: ask, and its person's own), `GET
//! /api/v1/web/requests` and `POST /api/v1/web/requests/<id>/(allow|refuse)` (admins).

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::Store;
use serde_json::{json, Value};

/// The most requests kept.
const MOST: usize = 500;
/// How long an answered request is kept (30 days).
const KEEP_ANSWERED: i64 = 30 * 86_400_000;
/// The most a request's words may be.
const MOST_WORDS: usize = 200;
/// The most a request's detail may be (JSON, in bytes).
const MOST_DETAIL: usize = 4096;

/// Every request kept, newest last.
fn all(s: &Store) -> Result<Vec<Value>, HttpError> {
    let v = s.meta_get("requests")?;
    Ok(v.and_then(|v| v.as_array().cloned()).unwrap_or_default())
}

/// Keeps the list, tidied: answered ones after 30 days go, and only the newest 500 stay.
fn keep(s: &Store, mut list: Vec<Value>, now: i64) -> Result<(), HttpError> {
    list.retain(|r| {
        let answered = r.get("answered").and_then(Value::as_i64);
        answered.is_none_or(|at| now - at < KEEP_ANSWERED)
    });
    if list.len() > MOST {
        let extra = list.len() - MOST;
        list = list.split_off(extra);
    }
    s.meta_set("requests", &Value::Array(list))?;
    Ok(())
}

/// A request as the admins see it: with the asker's name.
fn out(s: &Store, r: &Value) -> Result<Value, HttpError> {
    let mut r = r.clone();
    let person = crate::jsstr::js_string(r.get("person"));
    let name = s.person(&person)?.map(|p| p.name);
    crate::json::set(&mut r, "name", json!(name));
    Ok(r)
}

/// `POST /api/v1/requests`: `{ app?, what, kind?, detail? }`, asked by a phone. For a teen or a child it waits for
/// an admin (`{ ok, id, status: "waiting" }`); anyone else needs no OK (`{ ok, needed: false }`).
pub fn ask(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let mut s = app.store()?;
    let role = crate::roles::of_id(&s, &dev.person)?;
    if !crate::roles::needs_ok(&role) {
        return Ok(Answer::Json(json!({ "ok": true, "needed": false })));
    }
    let what = crate::jsstr::js_string(c.body.get("what"));
    let what = what.trim().to_string();
    if what.is_empty() || crate::jsstr::js_len(&what) > MOST_WORDS {
        return Err(HttpError::new(
            400,
            "what",
            "Say what's asked for, in up to 200 characters.",
        ));
    }
    let detail = c.body.get("detail").cloned().unwrap_or(Value::Null);
    if crate::json::stringify(&detail).len() > MOST_DETAIL {
        return Err(HttpError::new(
            413,
            "too-big",
            "A request's detail can be up to 4 KB of JSON.",
        ));
    }
    let app_key = crate::jsstr::js_string(c.body.get("app"));
    let kind = crate::jsstr::js_string(c.body.get("kind"));
    let now = app.clock.now();
    let id = crate::people::new_id("req", 6);
    let mut list = all(&s)?;
    list.push(json!({
        "id": id,
        "person": dev.person,
        "device": dev.id,
        "app": if app_key.is_empty() { Value::Null } else { json!(app_key) },
        "kind": if kind.is_empty() { Value::Null } else { json!(kind) },
        "what": what,
        "detail": detail,
        "at": now,
        "status": "waiting",
    }));
    keep(&s, list, now)?;
    s.note("request-asked", &json!({ "person": dev.person, "id": id }))?;
    let name = s.person(&dev.person)?.map(|p| p.name).unwrap_or_default();
    crate::push::changed(&app, &s, &dev.id);
    let subject = format!("{name} asks: {what}");
    crate::mail::to_admins(&app, &s, &subject, &request_words(&name, &what));
    Ok(Answer::Json(
        json!({ "ok": true, "id": id, "status": "waiting" }),
    ))
}

/// The email an admin gets for a request.
fn request_words(name: &str, what: &str) -> String {
    let how = "Open Plenty Connect on your phone and tap Allow in Waiting for you.";
    format!("{name} asks: {what}\n\nIt needs an adult's OK. {how}")
}

/// `GET /api/v1/requests`: this phone's person's own requests, newest first.
pub fn mine(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let s = app.store()?;
    let me = Some(dev.person.as_str());
    let mut list: Vec<Value> = all(&s)?
        .into_iter()
        .filter(|r| r.get("person").and_then(Value::as_str) == me)
        .collect();
    list.reverse();
    Ok(Answer::Json(json!({ "requests": list })))
}

/// `GET /api/v1/web/requests`: every request, waiting ones first, newest first.
pub fn web_list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let mut list = all(&s)?;
    list.reverse();
    let mut waiting = Vec::new();
    let mut answered = Vec::new();
    for r in &list {
        if r.get("status") == Some(&json!("waiting")) {
            waiting.push(out(&s, r)?);
        } else {
            answered.push(out(&s, r)?);
        }
    }
    let count = waiting.len();
    waiting.extend(answered);
    Ok(Answer::Json(
        json!({ "requests": waiting, "waiting": count }),
    ))
}

/// `POST /api/v1/web/requests/<id>/(allow|refuse)`: an admin's answer.
pub fn web_answer(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let allow = c.m.get(1).map(String::as_str) == Some("allow");
    let app = c.app.clone();
    let mut s = app.store()?;
    let me = c.me.clone().ok_or_else(crate::error::server_error)?;
    let now = app.clock.now();
    let mut list = all(&s)?;
    let Some(r) = list
        .iter_mut()
        .find(|r| r.get("id").and_then(Value::as_str) == Some(id.as_str()))
    else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That request isn't on this server any more.",
        ));
    };
    if r.get("status") != Some(&json!("waiting")) {
        return Err(HttpError::new(
            409,
            "answered",
            "An admin has already answered that request.",
        ));
    }
    let status = if allow { "allowed" } else { "refused" };
    crate::json::set(r, "status", json!(status));
    crate::json::set(r, "by", json!(me.id));
    crate::json::set(r, "answered", json!(now));
    let done = r.clone();
    keep(&s, list, now)?;
    let device = crate::jsstr::js_string(done.get("device"));
    s.note(
        "request-answered",
        &json!({ "id": id, "status": status, "by": me.id }),
    )?;
    crate::push::changed(&app, &s, &device);
    Ok(Answer::Json(
        json!({ "ok": true, "request": out(&s, &done)? }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_email_says_what_to_do() {
        let words = request_words("Mia", "Add Coach Dan");
        assert!(words.starts_with("Mia asks: Add Coach Dan"));
        assert!(words.contains("Allow"));
    }
}
