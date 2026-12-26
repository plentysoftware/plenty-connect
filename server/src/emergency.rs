//! Emergency access (0.36.0, F7; Declan: nobody by default): a person names who may reach their things if
//! something happens to them, and how long that person has to wait. When a named person asks, the owner's phones
//! are told at once, and the owner can refuse any time during the wait. Once the wait is over without a refusal,
//! the named person can download the owner's things (as the owner could), and each download shows in the owner's
//! Who saw what. Nothing changes hands before that, and nobody else (not even an admin) is named by default.
//!
//! Kept in `meta` as `emergency:<person>`: `{ contacts: [{ person, days }], asks: [{ id, by, at, until, status }] }`.
//! Routes (a phone): `GET` and `PUT /api/v1/mine/emergency`, `POST /api/v1/mine/emergency/<ask>/refuse` (the
//! owner); `POST /api/v1/emergency/<person>/ask` and `GET /api/v1/emergency/<person>/download/<kind>` (a named
//! person).

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::Store;
use serde_json::{json, Value};

const DAY: i64 = 86_400_000;
/// The waits a person may pick, in days (7 unless they pick).
const WAITS: [i64; 5] = [1, 3, 7, 14, 30];
const DEFAULT_WAIT: i64 = 7;
/// The most people one person may name.
const MOST: usize = 5;
/// The most asks kept per person.
const MOST_ASKS: usize = 20;

const NOT_NAMED: &str = "They haven't named you for emergency access.";
const PICK: &str = "Pick people on this server (not yourself), each with a wait.";
const NO_ASK: &str = "There's no ask like that.";
const WAITING: &str = "The wait isn't over yet, or they said no.";

/// A text field of `v`, or "".
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// A number field of `v`, or the wait people get unless they pick.
fn days_of(v: &Value) -> i64 {
    let d = v.get("days").and_then(Value::as_i64);
    d.unwrap_or(DEFAULT_WAIT)
}

/// Whether `who` is one of the people named.
fn has(contacts: &[Value], who: &str) -> bool {
    contacts.iter().any(|x| text(x, "person") == who)
}

fn key(person: &str) -> String {
    format!("emergency:{person}")
}

/// A person's emergency settings.
fn of(s: &Store, person: &str) -> Result<Value, HttpError> {
    let v = s.meta_get(&key(person))?.filter(Value::is_object);
    Ok(v.unwrap_or_else(|| json!({ "contacts": [], "asks": [] })))
}

fn list(v: &Value, k: &str) -> Vec<Value> {
    let l = v.get(k).and_then(Value::as_array);
    l.cloned().unwrap_or_default()
}

/// An ask as it stands now: waiting, open (the wait is over) or refused.
fn status(a: &Value, now: i64) -> &'static str {
    let until = a.get("until").and_then(Value::as_i64);
    if text(a, "status") == "refused" {
        "refused"
    } else if until.is_some_and(|u| u <= now) {
        "open"
    } else {
        "waiting"
    }
}

/// Whether an ask by `who` still stands (waiting or open).
fn live(a: &Value, who: &str, now: i64) -> bool {
    text(a, "by") == who && status(a, now) != "refused"
}

/// An ask with names and its status now.
fn shown(s: &Store, a: &Value, now: i64) -> Result<Value, HttpError> {
    let mut a = a.clone();
    let name = s.person(text(&a, "by"))?.map(|p| p.name);
    crate::json::set(&mut a, "byName", json!(name));
    let st = status(&a, now);
    crate::json::set(&mut a, "status", json!(st));
    Ok(a)
}

/// `GET /api/v1/mine/emergency`: `{ contacts, asks, forMe, waits, default }`: who you named, who asked, and the
/// people who named you (with where their ask stands).
pub fn mine(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let s = app.store()?;
    let now = app.clock.now();
    let me = of(&s, &dev.person)?;
    let mut contacts = Vec::new();
    for mut x in list(&me, "contacts") {
        let name = s.person(text(&x, "person"))?.map(|p| p.name);
        crate::json::set(&mut x, "name", json!(name));
        contacts.push(x);
    }
    let mut asks = Vec::new();
    for a in list(&me, "asks") {
        asks.push(shown(&s, &a, now)?);
    }
    let mut for_me = Vec::new();
    for p in s.people()? {
        let theirs = of(&s, &p.id)?;
        let named = list(&theirs, "contacts")
            .iter()
            .find(|x| text(x, "person") == dev.person)
            .and_then(|x| x.get("days").cloned());
        let Some(days) = named else {
            continue;
        };
        let mine = list(&theirs, "asks")
            .into_iter()
            .rev()
            .find(|a| text(a, "by") == dev.person);
        let ask = mine.map(|a| shown(&s, &a, now)).transpose()?;
        let row = json!({ "person": p.id, "name": p.name, "days": days, "ask": ask });
        for_me.push(row);
    }
    Ok(Answer::Json(json!({
        "contacts": contacts,
        "asks": asks,
        "forMe": for_me,
        "waits": WAITS,
        "default": DEFAULT_WAIT,
    })))
}

/// `PUT /api/v1/mine/emergency`: `{ contacts: [{ person, days? }] }` (up to 5; nobody by default).
pub fn put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    let bad = |w: &str| HttpError::new(400, "contacts", w);
    let given = c.body.get("contacts").and_then(Value::as_array);
    let Some(given) = given.filter(|g| g.len() <= MOST) else {
        return Err(bad("Name up to 5 people, as a list."));
    };
    let mut contacts: Vec<Value> = Vec::new();
    for x in given {
        let person = text(x, "person");
        let days = days_of(x);
        let known = s.person(person)?.is_some() && person != dev.person;
        if !known || !WAITS.contains(&days) {
            return Err(bad(PICK));
        }
        if !has(&contacts, person) {
            contacts.push(json!({ "person": person, "days": days }));
        }
    }
    let mut me = of(&s, &dev.person)?;
    // an ask from someone no longer named goes with them
    let mut asks = list(&me, "asks");
    asks.retain(|a| has(&contacts, text(a, "by")));
    crate::json::set(&mut me, "contacts", Value::Array(contacts.clone()));
    crate::json::set(&mut me, "asks", Value::Array(asks));
    s.meta_set(&key(&dev.person), &me)?;
    let detail = json!({ "person": dev.person, "contacts": contacts.len() });
    s.note("emergency-changed", &detail)?;
    Ok(Answer::Json(json!({ "ok": true, "contacts": contacts })))
}

/// `POST /api/v1/emergency/<person>/ask`: a named person asks for access. The wait starts now (an ask already
/// waiting or open is given back as it is).
pub fn ask(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    let owner = c.m.first().cloned().unwrap_or_default();
    let now = app.clock.now();
    let mut theirs = of(&s, &owner)?;
    let named = list(&theirs, "contacts")
        .into_iter()
        .find(|x| text(x, "person") == dev.person);
    let Some(named) = named else {
        return Err(HttpError::new(403, "emergency", NOT_NAMED));
    };
    let mut asks = list(&theirs, "asks");
    let standing = asks.iter().rev().find(|a| live(a, &dev.person, now));
    if let Some(a) = standing {
        let out = shown(&s, a, now)?;
        return Ok(Answer::Json(json!({ "ok": true, "ask": out })));
    }
    let days = days_of(&named);
    let id = crate::people::new_id("emg", 6);
    let a = json!({ "id": id, "by": dev.person, "at": now, "until": now + days * DAY });
    asks.push(a.clone());
    if asks.len() > MOST_ASKS {
        let extra = asks.len() - MOST_ASKS;
        asks = asks.split_off(extra);
    }
    crate::json::set(&mut theirs, "asks", Value::Array(asks));
    s.meta_set(&key(&owner), &theirs)?;
    let detail = json!({ "person": owner, "by": dev.person, "days": days });
    s.note("emergency-asked", &detail)?;
    // the owner's phones hear at once (any of theirs, not the asker's)
    crate::push::changed(&app, &s, &dev.id);
    let out = shown(&s, &a, now)?;
    Ok(Answer::Json(json!({ "ok": true, "ask": out })))
}

/// `POST /api/v1/mine/emergency/<ask>/refuse`: the owner says no (any time; also after the wait).
pub fn refuse(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    let id = c.m.first().cloned().unwrap_or_default();
    let now = app.clock.now();
    let mut me = of(&s, &dev.person)?;
    let mut asks = list(&me, "asks");
    let Some(a) = asks.iter_mut().find(|a| text(a, "id") == id) else {
        return Err(HttpError::new(404, "emergency", NO_ASK));
    };
    crate::json::set(a, "status", json!("refused"));
    crate::json::set(a, "answered", json!(now));
    let out = shown(&s, a, now)?;
    crate::json::set(&mut me, "asks", Value::Array(asks));
    s.meta_set(&key(&dev.person), &me)?;
    let detail = json!({ "person": dev.person, "id": id });
    s.note("emergency-refused", &detail)?;
    Ok(Answer::Json(json!({ "ok": true, "ask": out })))
}

/// `GET /api/v1/emergency/<person>/download/<kind>`: once the wait is over, a named person downloads the owner's
/// things (one kind or `all`), as the owner could. It shows in the owner's Who saw what.
pub fn download(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    let owner = c.m.first().cloned().unwrap_or_default();
    let coll = c.m.get(1).cloned().unwrap_or_default();
    let now = app.clock.now();
    let theirs = of(&s, &owner)?;
    let named = has(&list(&theirs, "contacts"), &dev.person);
    let open = list(&theirs, "asks")
        .iter()
        .rev()
        .find(|a| text(a, "by") == dev.person)
        .is_some_and(|a| status(a, now) == "open");
    if !named {
        return Err(HttpError::new(403, "emergency", NOT_NAMED));
    }
    if !open {
        return Err(HttpError::new(403, "emergency", WAITING));
    }
    crate::download::download(c, &mut s, &coll, &owner, None, Some(&dev.person))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ask_opens_when_its_wait_is_over_unless_refused() {
        let a = json!({ "until": 100 });
        assert_eq!(status(&a, 99), "waiting");
        assert_eq!(status(&a, 100), "open");
        let r = json!({ "until": 100, "status": "refused" });
        assert_eq!(status(&r, 200), "refused");
    }
}
