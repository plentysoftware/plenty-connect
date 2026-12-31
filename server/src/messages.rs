//! Household messages (0.36.1, `household-messages` in hello.features; Plenty Talk's TALK-03, Ring a phone and
//! I'm OK): a small relay between people on the same server, and nothing more.
//!
//! - `ring`: only from someone the phone's owner allowed (nobody by default). At most 3 in 10 minutes from one
//!   person to another; each waits 10 minutes.
//! - `ok-ask` ("Are you OK?"): from anyone in the household, unless the owner turned I'm OK questions off (on by
//!   default). At most 1 an hour from one person to another; each waits a day.
//! - `ok-answer` ("I'm OK"): only to a question still waiting (`re`, its id), back to whoever asked. Nothing in it
//!   but that it was answered, and when.
//! - A ring to one of your own phones (0.36.4, A5; Plenty Connect's Ring one of my phones): `to` is you and `device`
//!   is that phone; it reaches only that phone, and the same limit counts it. Each phone says what it understands
//!   when it asks for what's waiting (`?can=ring-self,ok-missed`), and `GET /api/v1/mine/household-messages` lists
//!   your phones with `canRing` only where the phone said `ring-self`.
//! - `ok-missed` (0.36.4, A6, X13; only ever made by the server): the I'm OK check of someone who picked a check-by
//!   time wasn't answered by then. It goes to each person they chose and says nothing but who and the check-by time
//!   (`by`). The check keeps only the day it was last answered, never a time or anything the phone did.
//!
//! Each message goes to every one of its person's phones that listens (asked `GET /api/v1/household-messages` at
//! least once), and goes from the server once each of them has it (`ack`), or when it runs out. What runs out is
//! cleared at the next fetch or send for that person, and every night. The server reads only what it needs for the
//! rules (the kind, who from, who to, when); a `body`, if a phone sends one, is passed on as it came. Every request
//! is over the encrypted link as always, and `meta` is sealed on disk.
//!
//! Kept in `meta`, so the data folder's shape doesn't change: `hm-allow:<person>` (`{ ring: [people], okAsks }`),
//! `hm-to:<person>` (waiting for them), `hm-open:<person>` (questions they may still answer), `hm-sent:<person>`
//! (the last hour's sends, for the limits) and `hm-listen` (the phones that listen). Routes (a phone): `GET` and
//! `PUT /api/v1/mine/household-messages`, `POST` and `GET /api/v1/household-messages`, and
//! `POST /api/v1/household-messages/ack`. The live channel ([`crate::live`]) offers them to a listening phone, and a
//! phone with a push address hears a ping ([`crate::push::to_person`]).

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::people::Person;
use crate::store::Store;
use serde_json::{json, Map, Value};

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// How long a ring waits for the person's phones.
const RING_LASTS: i64 = 10 * MINUTE;
/// How long a question, and its answer, wait.
const ASK_LASTS: i64 = DAY;
/// At most 3 rings in 10 minutes from one person to another.
const RINGS: usize = 3;
const RING_WINDOW: i64 = 10 * MINUTE;
/// At most 1 question an hour from one person to another.
const ASKS: usize = 1;
const ASK_WINDOW: i64 = HOUR;
/// The most kept waiting for one person.
const MOST_WAITING: usize = 50;
/// The most people on one ring list.
const MOST_RING: usize = 20;
/// The longest `body` passed on, in characters.
const MOST_BODY: usize = 2048;

/// The kinds of message a phone sends.
pub const KINDS: [&str; 3] = ["ring", "ok-ask", "ok-answer"];
/// The kind the server sends when an I'm OK check isn't answered by its time.
pub const MISSED: &str = "ok-missed";
/// What a Talk saying `ok-check` (`?can=`) means: it asks its own person the I'm OK check on that phone, so Plenty
/// Connect there doesn't ask as well (0.36.6).
pub const ASKS_OK: &str = "ok-check";
/// What a phone may say it understands (`?can=`): rings to its own person, missed I'm OK checks, and that it asks
/// the I'm OK check itself.
const CAN: [&str; 3] = ["ring-self", MISSED, ASKS_OK];
/// How long what a Talk said it does (`ring-self`, `ok-check`) counts after it last said so (0.36.6): a Talk that's
/// removed, or stops asking for what's waiting, shows "can't ring yet" again and leaves the I'm OK check to Plenty
/// Connect on that phone after 2 days.
const CAN_LASTS: i64 = 48 * HOUR;
const NOT_YOURS: &str = "Pick one of your own phones.";
const PICK_TELL: &str = "Pick up to 20 other people in the household to tell.";
const BAD_TIME: &str = "Say the check-by time as HH:MM, from 00:00 to 23:59.";
const WORDS_ON: &str = "Say on: true or on: false.";
const WORDS_USING: &str = "Say usingAnswers: true or usingAnswers: false.";
const BAD_ZONE: &str = "Say the phone's time zone by its name, such as Australia/Melbourne.";

const BAD_KIND: &str = "Say which kind: ring, ok-ask or ok-answer.";
const BAD_BODY: &str = "The body is text, up to 2048 characters.";
const PICK: &str = "Pick someone else in the household.";
const PICK_RING: &str = "Pick up to 20 other people in the household.";
const NO_GUESTS: &str = "A guest can't ring phones or ask if someone's OK.";
const NO_QUESTION: &str =
    "That question isn't waiting any more (it was answered, or it's over a day old).";
const ASKS_WORDS: &str = "Say okAsks: true or okAsks: false.";

/// A text field of `v`, or "".
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// When something was sent.
fn at(v: &Value) -> i64 {
    v.get("at").and_then(Value::as_i64).unwrap_or(0)
}

/// When a message (or a question) runs out.
fn until(v: &Value) -> i64 {
    v.get("until").and_then(Value::as_i64).unwrap_or(0)
}

/// The text items of a list (none when it isn't one).
fn ids(v: Option<&Value>) -> Vec<String> {
    let mut out = Vec::new();
    for x in v.and_then(Value::as_array).into_iter().flatten() {
        if let Some(x) = x.as_str() {
            out.push(x.to_string());
        }
    }
    out
}

/// A list kept in `meta` under `k` (empty when there's none).
fn kept(s: &Store, k: &str) -> Result<Vec<Value>, HttpError> {
    let v = s.meta_get(k)?;
    Ok(v.and_then(|v| v.as_array().cloned()).unwrap_or_default())
}

/// Keeps a list in `meta` under `k` (nothing at all when it's empty).
fn keep(s: &Store, k: &str, list: Vec<Value>) -> Result<(), HttpError> {
    let v = if list.is_empty() {
        Value::Null
    } else {
        Value::Array(list)
    };
    s.meta_set(k, &v)?;
    Ok(())
}

/// How long a kind waits.
fn lasts(kind: &str) -> i64 {
    match kind {
        "ring" => RING_LASTS,
        _ => ASK_LASTS,
    }
}

/// A person's settings: who may ring their phones (nobody by default), and whether I'm OK questions are on (on by
/// default).
fn settings(s: &Store, person: &str) -> Result<(Vec<String>, bool), HttpError> {
    let v = s.meta_get(&format!("hm-allow:{person}"))?;
    let v = v.unwrap_or(Value::Null);
    let asks = v.get("okAsks") != Some(&Value::Bool(false));
    Ok((ids(v.get("ring")), asks))
}

/// Everyone on the server who hasn't left, but `me`.
/// Guests (0.36.2, K14) take no part: a guest has nobody, and nobody has them.
fn others(s: &Store, me: &str) -> Result<Vec<Person>, HttpError> {
    let mut out = Vec::new();
    if crate::guests::is_guest(s, me)? {
        return Ok(out);
    }
    for p in s.people()? {
        if p.gone.is_none() && p.id != me && !crate::guests::is_guest(s, &p.id)? {
            out.push(p);
        }
    }
    Ok(out)
}

/// The phones that listen, by id, each with when it last asked.
fn listening(s: &Store) -> Result<Map<String, Value>, HttpError> {
    let v = s.meta_get("hm-listen")?;
    Ok(v.and_then(|v| v.as_object().cloned()).unwrap_or_default())
}

/// This phone listens (it asked for what's waiting). Phones taken off the server are let go.
fn listens(s: &Store, dev: &str, now: i64) -> Result<(), HttpError> {
    let on: Vec<String> = s.devices(false)?.into_iter().map(|d| d.id).collect();
    let mut all = Map::new();
    for (k, v) in listening(s)? {
        if on.contains(&k) {
            all.insert(k, v);
        }
    }
    all.insert(dev.to_string(), json!(now));
    s.meta_set("hm-listen", &Value::Object(all))?;
    Ok(())
}

/// A person's phones that listen.
fn phones_of(s: &Store, person: &str) -> Result<Vec<String>, HttpError> {
    let all = listening(s)?;
    let mut out = Vec::new();
    for d in s.devices(false)? {
        if d.person == person && all.contains_key(&d.id) {
            out.push(d.id);
        }
    }
    Ok(out)
}

/// Whether every one of `phones` has `m` (and there's at least one). A message for one phone (a ring to your own
/// phone) waits only for that one.
fn everyone_has(m: &Value, phones: &[String]) -> bool {
    let got = ids(m.get("got"));
    match m.get("device").and_then(Value::as_str) {
        Some(d) => got.iter().any(|g| g == d),
        None => !phones.is_empty() && phones.iter().all(|p| got.contains(p)),
    }
}

/// What each phone said it understands, by id.
fn abilities(s: &Store) -> Result<Map<String, Value>, HttpError> {
    let v = s.meta_get("hm-can")?;
    Ok(v.and_then(|v| v.as_object().cloned()).unwrap_or_default())
}

/// When each phone last said what it understands, by id (ms).
fn said_at(s: &Store) -> Result<Map<String, Value>, HttpError> {
    let v = s.meta_get("hm-can-at")?;
    Ok(v.and_then(|v| v.as_object().cloned()).unwrap_or_default())
}

/// What this phone says it understands (`?can=`), kept until it next asks, with when it said it.
fn says_it_can(s: &Store, dev: &str, can: Option<&str>, now: i64) -> Result<(), HttpError> {
    let want: Vec<&str> = can
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|x| CAN.contains(x))
        .collect();
    let mut all = abilities(s)?;
    let on: Vec<String> = s.devices(false)?.into_iter().map(|d| d.id).collect();
    all.retain(|k, _| on.contains(k));
    let mut at = said_at(s)?;
    at.retain(|k, _| on.contains(k));
    if want.is_empty() {
        all.remove(dev);
        at.remove(dev);
    } else {
        all.insert(dev.to_string(), json!(want));
        at.insert(dev.to_string(), json!(now));
    }
    s.meta_set("hm-can", &Value::Object(all))?;
    s.meta_set("hm-can-at", &Value::Object(at))?;
    Ok(())
}

/// Whether phone `dev` said it understands `what`.
fn can(all: &Map<String, Value>, dev: &str, what: &str) -> bool {
    ids(all.get(dev)).iter().any(|x| x == what)
}

/// What's waiting for `person`, without what ran out or what every one of their listening phones has.
fn waiting(s: &Store, person: &str, now: i64) -> Result<Vec<Value>, HttpError> {
    let phones = phones_of(s, person)?;
    let mut list = kept(s, &format!("hm-to:{person}"))?;
    list.retain(|m| until(m) > now && !everyone_has(m, &phones));
    Ok(list)
}

/// A message as a phone hears it: `{ id, kind, from, fromName, at, until, re?, body? }`.
fn shown(s: &Store, m: &Value) -> Result<Value, HttpError> {
    let mut m = m.clone();
    if let Some(o) = m.as_object_mut() {
        o.shift_remove("got");
        o.shift_remove("live");
    }
    let name = s.person(text(&m, "from"))?.map(|p| p.name);
    crate::json::set(&mut m, "fromName", json!(name));
    Ok(m)
}

/// When the next of `kind` from this person to `to` may go, if one may not go now (the limits).
fn next_allowed(sent: &[Value], kind: &str, to: &str, now: i64) -> Option<i64> {
    let (most, window) = match kind {
        "ring" => (RINGS, RING_WINDOW),
        "ok-ask" => (ASKS, ASK_WINDOW),
        _ => return None,
    };
    let mut times: Vec<i64> = Vec::new();
    for x in sent {
        if text(x, "kind") == kind && text(x, "to") == to && now - at(x) < window {
            times.push(at(x));
        }
    }
    if times.len() < most {
        return None;
    }
    times.sort_unstable();
    times.get(times.len() - most).map(|t| t + window)
}

/// Who a message goes to, and the question it answers: refused in words when the rules say no.
fn target(
    s: &Store,
    me: &str,
    kind: &str,
    b: &Value,
    now: i64,
) -> Result<(Person, Option<String>), HttpError> {
    if kind == "ok-answer" {
        let re = text(b, "re");
        let open = kept(s, &format!("hm-open:{me}"))?;
        let ask = open.iter().find(|a| text(a, "id") == re);
        let Some(ask) = ask.filter(|a| until(a) > now) else {
            return Err(HttpError::new(404, "re", NO_QUESTION));
        };
        let from = s.person(text(ask, "from"))?;
        let Some(p) = from.filter(|p| p.gone.is_none()) else {
            return Err(HttpError::new(404, "re", NO_QUESTION));
        };
        return Ok((p, Some(re.to_string())));
    }
    // a ring to one of your own phones (A5): that phone, which must be yours and still joined
    if kind == "ring" && text(b, "to") == me {
        let dev = text(b, "device");
        let mine = s
            .devices(false)?
            .into_iter()
            .any(|d| d.id == dev && d.person == me);
        let Some(p) = s.person(me)?.filter(|_| mine && !dev.is_empty()) else {
            return Err(HttpError::new(400, "device", NOT_YOURS));
        };
        return Ok((p, None));
    }
    let p = s.person(text(b, "to"))?;
    let Some(p) = p.filter(|p| p.gone.is_none() && p.id != me) else {
        return Err(HttpError::new(400, "to", PICK));
    };
    if crate::guests::is_guest(s, &p.id)? {
        return Err(HttpError::new(400, "to", PICK));
    }
    let (ring, asks) = settings(s, &p.id)?;
    if kind == "ring" && !ring.iter().any(|x| x == me) {
        let words = format!("{} hasn't let you ring their phone.", p.name);
        return Err(HttpError::new(403, "ring-not-allowed", words));
    }
    if kind == "ok-ask" && !asks {
        let words = format!("{} has turned off I'm OK questions.", p.name);
        return Err(HttpError::new(403, "ok-asks-off", words));
    }
    Ok((p, None))
}

/// `POST /api/v1/household-messages`: `{ kind, to, re?, body? }`. `to` (a person) for a ring or a question; `re`
/// (the question's id) for an answer, which goes back to whoever asked. Answers `{ ok, message, to, phones }`: what
/// was sent (its id is the server's), to whom, and how many of their phones listen (0: it waits for one to).
pub fn send(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let s = app.store()?;
    let now = app.clock.now();
    let kind = text(&c.body, "kind").to_string();
    if !KINDS.contains(&kind.as_str()) {
        return Err(HttpError::new(400, "kind", BAD_KIND));
    }
    if crate::guests::is_guest(&s, &dev.person)? {
        return Err(HttpError::new(403, "guest", NO_GUESTS));
    }
    let body = match c.body.get("body") {
        None | Some(Value::Null) => None,
        Some(Value::String(x)) if x.chars().count() <= MOST_BODY => Some(x.clone()),
        _ => return Err(HttpError::new(400, "body", BAD_BODY)),
    };
    let (to, re) = target(&s, &dev.person, &kind, &c.body, now)?;
    let sent_key = format!("hm-sent:{}", dev.person);
    let mut sent = kept(&s, &sent_key)?;
    sent.retain(|x| now - at(x) < HOUR);
    if let Some(next) = next_allowed(&sent, &kind, &to.id, now) {
        let words = if kind == "ring" {
            format!("You've rung {} 3 times in 10 minutes.", to.name)
        } else {
            format!("You asked {} in the last hour.", to.name)
        };
        let mut e = HttpError::new(429, "too-many", words);
        let mut extra = Map::new();
        extra.insert("retryAt".into(), json!(next));
        e.extra = Some(Box::new(extra));
        return Err(e);
    }
    let id = crate::people::new_id("hm", 9);
    let mut m = json!({ "id": id, "kind": kind, "from": dev.person, "at": now });
    crate::json::set(&mut m, "until", json!(now + lasts(&kind)));
    if let Some(re) = &re {
        crate::json::set(&mut m, "re", json!(re));
    }
    if let Some(body) = body {
        crate::json::set(&mut m, "body", json!(body));
    }
    let own_phone = (to.id == dev.person).then(|| text(&c.body, "device").to_string());
    if let Some(d) = &own_phone {
        crate::json::set(&mut m, "device", json!(d));
    }
    let mut list = waiting(&s, &to.id, now)?;
    list.push(m.clone());
    if list.len() > MOST_WAITING {
        let extra = list.len() - MOST_WAITING;
        list = list.split_off(extra);
    }
    keep(&s, &format!("hm-to:{}", to.id), list)?;
    if kind == "ok-ask" {
        let open_key = format!("hm-open:{}", to.id);
        let mut open = kept(&s, &open_key)?;
        open.retain(|a| until(a) > now);
        open.push(json!({ "id": id, "from": dev.person, "until": now + ASK_LASTS }));
        if open.len() > MOST_WAITING {
            let extra = open.len() - MOST_WAITING;
            open = open.split_off(extra);
        }
        keep(&s, &open_key, open)?;
    }
    if let Some(re) = &re {
        answered(&s, &dev.person, re, now)?;
    }
    sent.push(json!({ "id": id, "kind": kind, "to": to.id, "at": now }));
    keep(&s, &sent_key, sent)?;
    let listening_phones = phones_of(&s, &to.id)?;
    let phones = match &own_phone {
        Some(d) => usize::from(listening_phones.contains(d)),
        None => listening_phones.len(),
    };
    crate::live::heard();
    crate::push::to_person(&app, &s, &to.id);
    let message = shown(&s, &m)?;
    let out = json!({ "ok": true, "message": message, "to": to.id, "phones": phones });
    Ok(Answer::Json(out))
}

/// A question this person answered: it can't be answered again, and it no longer waits on their other phones.
fn answered(s: &Store, me: &str, re: &str, now: i64) -> Result<(), HttpError> {
    let open_key = format!("hm-open:{me}");
    let mut open = kept(s, &open_key)?;
    open.retain(|a| text(a, "id") != re && until(a) > now);
    keep(s, &open_key, open)?;
    let mut list = waiting(s, me, now)?;
    list.retain(|m| text(m, "id") != re);
    keep(s, &format!("hm-to:{me}"), list)
}

/// What's waiting for this phone, tidying what ran out. For the live channel, only what it hasn't been offered
/// there yet, which is then marked offered.
fn for_phone(
    s: &Store,
    person: &str,
    dev: &str,
    now: i64,
    live: bool,
) -> Result<Vec<Value>, HttpError> {
    let mut list = waiting(s, person, now)?;
    let mut out = Vec::new();
    for m in &mut list {
        if ids(m.get("got")).iter().any(|d| d == dev) {
            continue;
        }
        // a ring to one of your own phones is for that phone only
        if m.get("device")
            .and_then(Value::as_str)
            .is_some_and(|d| d != dev)
        {
            continue;
        }
        if live {
            let mut offered = ids(m.get("live"));
            if offered.iter().any(|d| d == dev) {
                continue;
            }
            offered.push(dev.to_string());
            crate::json::set(m, "live", json!(offered));
        }
        out.push(shown(s, m)?);
    }
    keep(s, &format!("hm-to:{person}"), list)?;
    Ok(out)
}

/// `GET /api/v1/household-messages`: `{ messages }`, what's waiting for this phone, oldest first. Asking makes it a
/// phone that listens: from then on, what's sent to its person waits until it has it too.
pub fn list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let s = app.store()?;
    let now = app.clock.now();
    listens(&s, &dev.id, now)?;
    says_it_can(&s, &dev.id, c.q("can"), now)?;
    let messages = for_phone(&s, &dev.person, &dev.id, now, false)?;
    Ok(Answer::Json(json!({ "messages": messages })))
}

/// `POST /api/v1/household-messages/ack`: `{ ids }`, this phone has them. Each goes from the server once every
/// listening phone of its person has it. Answers `{ ok, waiting }`: how many still wait for any of their phones.
pub fn ack(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let s = app.store()?;
    let now = app.clock.now();
    let have = ids(c.body.get("ids"));
    listens(&s, &dev.id, now)?;
    let mut list = waiting(&s, &dev.person, now)?;
    for m in &mut list {
        if have.iter().any(|x| x == text(m, "id")) {
            let mut got = ids(m.get("got"));
            if !got.contains(&dev.id) {
                got.push(dev.id.clone());
            }
            crate::json::set(m, "got", json!(got));
        }
    }
    let phones = phones_of(&s, &dev.person)?;
    list.retain(|m| !everyone_has(m, &phones));
    let left = list.len();
    keep(&s, &format!("hm-to:{}", dev.person), list)?;
    Ok(Answer::Json(json!({ "ok": true, "waiting": left })))
}

/// The live channel ([`crate::live`]): adds `messages` to its answer when something new waits for this phone, if it
/// listens (each is offered there once; the phone still says it has it with `ack`).
pub fn on_live(s: &Store, person: &str, dev: &str, out: &mut Value) -> Result<(), HttpError> {
    if !listening(s)?.contains_key(dev) {
        return Ok(());
    }
    let list = for_phone(s, person, dev, s.clock.now(), true)?;
    if !list.is_empty() {
        crate::json::set(out, "messages", Value::Array(list));
    }
    Ok(())
}

/// Whether a live answer carries messages.
pub fn any(out: &Value) -> bool {
    out.get("messages")
        .and_then(Value::as_array)
        .is_some_and(|a| !a.is_empty())
}

/// `GET /api/v1/mine/household-messages`: `{ ring, okAsks, people, phones, limits }`: who may ring your phones (nobody
/// by default), whether I'm OK questions are on (on by default), everyone else in the household with their role,
/// whether you may ring them (`canRing`) and ask them (`canAsk`), and your own phones, each with whether its Talk rings
/// for you (`canRing`) and asks you the I'm OK check itself (`canOk`, 0.36.6).
pub fn mine(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let s = app.store()?;
    let (ring, asks) = settings(&s, &dev.person)?;
    let mut allowed = Vec::new();
    let mut people = Vec::new();
    for p in others(&s, &dev.person)? {
        let (theirs, open) = settings(&s, &p.id)?;
        let role = crate::roles::of(&s, &p)?;
        let can_ring = theirs.contains(&dev.person);
        if ring.contains(&p.id) {
            allowed.push(json!({ "id": p.id, "name": p.name }));
        }
        let row = json!({
            "id": p.id,
            "name": p.name,
            "role": role,
            "canRing": can_ring,
            "canAsk": open,
        });
        people.push(row);
    }
    // your own phones (A5): each one, its Talk if it has one, and whether that Talk said it rings for you
    let all = abilities(&s)?;
    let heard = listening(&s)?;
    let at = said_at(&s)?;
    let now = app.clock.now();
    let mut groups: Vec<(String, Value)> = Vec::new();
    let my_grp = s.device_full(&dev.id)?.and_then(|d| d.grp);
    for d in s
        .devices(false)?
        .into_iter()
        .filter(|d| d.person == dev.person)
    {
        let key = d.grp.clone().unwrap_or_else(|| d.id.clone());
        let pos = match groups.iter().position(|(k, _)| *k == key) {
            Some(i) => i,
            None => {
                let here = d.id == dev.id || (d.grp.is_some() && d.grp == my_grp);
                let row = json!({ "id": d.id, "name": d.name, "here": here, "seen": d.seen, "talk": null, "talkVersion": null, "canRing": false, "canOk": false });
                groups.push((key, row));
                groups.len() - 1
            }
        };
        if let Some((_, row)) = groups.get_mut(pos) {
            let seen = row
                .get("seen")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .max(d.seen.unwrap_or(0));
            crate::json::set(
                row,
                "seen",
                if seen == 0 { Value::Null } else { json!(seen) },
            );
        }
        if d.app.as_deref() == Some("talk") {
            if let Some((_, row)) = groups.get_mut(pos) {
                crate::json::set(row, "talk", json!(d.id));
                crate::json::set(row, "talkVersion", json!(d.version));
                // each only while that Talk said so in the last 2 days (0.36.6)
                let fresh = at
                    .get(&d.id)
                    .and_then(Value::as_i64)
                    .is_some_and(|t| now - t < CAN_LASTS);
                let rings = heard.contains_key(&d.id) && can(&all, &d.id, "ring-self") && fresh;
                crate::json::set(row, "canRing", json!(rings));
                // its Talk asks the I'm OK check there itself (0.36.6), so Connect on that phone doesn't
                let asks = heard.contains_key(&d.id) && can(&all, &d.id, ASKS_OK) && fresh;
                crate::json::set(row, "canOk", json!(asks));
            }
        }
    }
    let phones: Vec<Value> = groups.into_iter().map(|(_, v)| v).collect();
    Ok(Answer::Json(json!({
        "ring": allowed,
        "okAsks": asks,
        "people": people,
        "phones": phones,
        "limits": {
            "rings": RINGS,
            "ringMinutes": RING_WINDOW / MINUTE,
            "asks": ASKS,
            "askMinutes": ASK_WINDOW / MINUTE,
            "ringLastsMinutes": RING_LASTS / MINUTE,
            "askLastsMinutes": ASK_LASTS / MINUTE,
        },
    })))
}

/// `PUT /api/v1/mine/household-messages`: `{ ring?: [people], okAsks? }`. Who may ring your phones (up to 20 others
/// in the household; `[]` is nobody) and whether I'm OK questions are on. Rings waiting from someone taken off the
/// list go at once, and so do waiting questions when they're turned off.
pub fn put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    let (mut ring, mut asks) = settings(&s, &dev.person)?;
    if let Some(v) = c.body.get("ring") {
        let Some(given) = v.as_array().filter(|l| l.len() <= MOST_RING) else {
            return Err(HttpError::new(400, "ring", PICK_RING));
        };
        let mut want: Vec<String> = Vec::new();
        for x in given {
            let id = x.as_str().unwrap_or("");
            let p = s.person(id)?.filter(|p| p.gone.is_none());
            if p.is_none() || id == dev.person {
                return Err(HttpError::new(400, "ring", PICK_RING));
            }
            if !want.iter().any(|w| w == id) {
                want.push(id.to_string());
            }
        }
        ring = want;
    }
    match c.body.get("okAsks") {
        None => {}
        Some(Value::Bool(b)) => asks = *b,
        Some(_) => return Err(HttpError::new(400, "okAsks", ASKS_WORDS)),
    }
    let key = format!("hm-allow:{}", dev.person);
    let v = json!({ "ring": ring, "okAsks": asks });
    s.meta_set(&key, &v)?;
    let mut list = waiting(&s, &dev.person, now)?;
    list.retain(|m| match text(m, "kind") {
        "ring" => text(m, "from") == dev.person || ring.iter().any(|x| x == text(m, "from")),
        "ok-ask" => asks,
        _ => true,
    });
    keep(&s, &format!("hm-to:{}", dev.person), list)?;
    let detail = json!({ "person": dev.person, "ring": ring.len(), "okAsks": asks });
    s.note("household-messages-changed", &detail)?;
    let out = json!({ "ok": true, "ring": ring, "okAsks": asks });
    Ok(Answer::Json(out))
}

// ------------------------------------------------------------------ the I'm OK check (0.36.4, A6; X13)

/// A person's I'm OK check: off by default. `checkBy` is "HH:MM" in the person's own zone (`zone`, the IANA name
/// their phone last sent; the server's until it does), and "today" is their day there; `tell`, the people told when
/// it isn't answered by then; `usingAnswers`, whether using the phone answers it (the phone decides that and only
/// ever sends that it was answered). `answered` and `done` are days ("2026-12-31"), never times.
fn ok_check(s: &Store, person: &str) -> Result<Value, HttpError> {
    let v = s.meta_get(&format!("okc:{person}"))?.unwrap_or(Value::Null);
    let mut out = json!({ "on": false, "checkBy": "11:00", "tell": [], "usingAnswers": true, "answered": null, "done": null });
    if let Some(o) = v.as_object() {
        for (k, x) in o {
            crate::json::set(&mut out, k, x.clone());
        }
    }
    Ok(out)
}

/// The person's own zone, as their phone last sent it ("Australia/Melbourne"), or the server's when it never has.
fn zone_of(v: &Value) -> jiff::tz::TimeZone {
    v.get("zone")
        .and_then(Value::as_str)
        .and_then(|z| jiff::tz::TimeZone::get(z).ok())
        .unwrap_or_else(jiff::tz::TimeZone::system)
}

/// The day and minute of the day for `ms` in `zone` (summer time included).
fn local_day(ms: i64, zone: &jiff::tz::TimeZone) -> (String, i64) {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| {
            let z = t.to_zoned(zone.clone());
            (
                z.strftime("%Y-%m-%d").to_string(),
                i64::from(z.hour()) * 60 + i64::from(z.minute()),
            )
        })
        .unwrap_or_default()
}

/// "10:00" as minutes of the day.
fn minutes_of(hhmm: &str) -> Option<i64> {
    let (h, m) = hhmm.split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

/// `GET /api/v1/mine/ok-check`: `{ on, checkBy, tell: [{ id, name }], usingAnswers, answeredToday, people }`.
pub fn ok_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let s = app.store()?;
    let v = ok_check(&s, &dev.person)?;
    let (today, _) = local_day(app.clock.now(), &zone_of(&v));
    let tell = ids(v.get("tell"));
    let people: Vec<Value> = others(&s, &dev.person)?
        .into_iter()
        .map(|p| json!({ "id": p.id, "name": p.name }))
        .collect();
    let told: Vec<&Value> = people
        .iter()
        .filter(|p| {
            tell.iter()
                .any(|x| Some(x.as_str()) == p.get("id").and_then(Value::as_str))
        })
        .collect();
    Ok(Answer::Json(json!({
        "on": v.get("on"),
        "checkBy": v.get("checkBy"),
        "tell": told,
        "usingAnswers": v.get("usingAnswers"),
        "zone": v.get("zone"),
        "answeredToday": v.get("answered").and_then(Value::as_str) == Some(today.as_str()),
        "people": people,
    })))
}

/// `PUT /api/v1/mine/ok-check`: `{ on?, checkBy?, tell?, usingAnswers? }`. Only the person themselves sets it.
pub fn ok_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    if crate::guests::is_guest(&s, &dev.person)? {
        return Err(HttpError::new(403, "guest", NO_GUESTS));
    }
    let now = app.clock.now();
    let mut v = ok_check(&s, &dev.person)?;
    match c.body.get("on") {
        None => {}
        Some(Value::Bool(b)) => crate::json::set(&mut v, "on", json!(b)),
        Some(_) => return Err(HttpError::new(400, "on", WORDS_ON)),
    }
    if let Some(x) = c.body.get("checkBy") {
        let ok = x.as_str().and_then(minutes_of).is_some();
        if !ok {
            return Err(HttpError::new(400, "checkBy", BAD_TIME));
        }
        crate::json::set(&mut v, "checkBy", x.clone());
    }
    if let Some(x) = c.body.get("tell") {
        let Some(given) = x.as_array().filter(|l| l.len() <= MOST_RING) else {
            return Err(HttpError::new(400, "tell", PICK_TELL));
        };
        let can_tell: Vec<String> = others(&s, &dev.person)?.into_iter().map(|p| p.id).collect();
        let mut want: Vec<String> = Vec::new();
        for g in given {
            let id = g.as_str().unwrap_or("");
            if !can_tell.iter().any(|x| x == id) {
                return Err(HttpError::new(400, "tell", PICK_TELL));
            }
            if !want.iter().any(|w| w == id) {
                want.push(id.to_string());
            }
        }
        crate::json::set(&mut v, "tell", json!(want));
    }
    match c.body.get("usingAnswers") {
        None => {}
        Some(Value::Bool(b)) => crate::json::set(&mut v, "usingAnswers", json!(b)),
        Some(_) => return Err(HttpError::new(400, "usingAnswers", WORDS_USING)),
    }
    set_zone(&mut v, c.body.get("zone"))?;
    // turned on (or moved) after today's time: today's check is over, so the first one is tomorrow
    let (today, minute) = local_day(now, &zone_of(&v));
    let by = minutes_of(text(&v, "checkBy")).unwrap_or(600);
    if minute >= by {
        crate::json::set(&mut v, "done", json!(today));
    }
    s.meta_set(&format!("okc:{}", dev.person), &v)?;
    let on = v.get("on") == Some(&Value::Bool(true));
    s.note(
        "ok-check-changed",
        &json!({ "person": dev.person, "on": on }),
    )?;
    drop(s);
    ok_get(c)
}

/// `POST /api/v1/mine/ok-check/ok`: today's check is answered (the big I'm OK, or using the phone when that
/// answers it). Only the day is kept.
pub fn ok_answered(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let s = app.store()?;
    let mut v = ok_check(&s, &dev.person)?;
    set_zone(&mut v, c.body.get("zone"))?;
    let (today, _) = local_day(app.clock.now(), &zone_of(&v));
    crate::json::set(&mut v, "answered", json!(today));
    s.meta_set(&format!("okc:{}", dev.person), &v)?;
    Ok(Answer::Json(json!({ "ok": true, "answeredToday": true })))
}

/// The zone a phone sent (`zone`, an IANA name such as "Australia/Melbourne"), kept with the check; 400 `zone` for
/// a name that isn't one.
fn set_zone(v: &mut Value, given: Option<&Value>) -> Result<(), HttpError> {
    match given {
        None | Some(Value::Null) => Ok(()),
        Some(Value::String(z)) if z.len() <= 64 && jiff::tz::TimeZone::get(z).is_ok() => {
            crate::json::set(v, "zone", json!(z));
            Ok(())
        }
        Some(_) => Err(HttpError::new(400, "zone", BAD_ZONE)),
    }
}

/// Every minute: each check that's on and past its time on the person's own day, and not answered that day, tells
/// its people once.
pub fn ok_tick(s: &Store, now: i64) -> Result<usize, HttpError> {
    let mut told = 0;
    for p in s.people()?.into_iter().filter(|p| p.gone.is_none()) {
        let mut v = ok_check(s, &p.id)?;
        let (today, minute) = local_day(now, &zone_of(&v));
        if v.get("on") != Some(&Value::Bool(true))
            || v.get("done").and_then(Value::as_str) == Some(today.as_str())
        {
            continue;
        }
        let by = text(&v, "checkBy").to_string();
        if minute < minutes_of(&by).unwrap_or(600) {
            continue;
        }
        crate::json::set(&mut v, "done", json!(today));
        s.meta_set(&format!("okc:{}", p.id), &v)?;
        if v.get("answered").and_then(Value::as_str) == Some(today.as_str()) {
            continue;
        }
        let present: Vec<String> = others(s, &p.id)?.into_iter().map(|x| x.id).collect();
        for to in ids(v.get("tell"))
            .into_iter()
            .filter(|x| present.contains(x))
        {
            let id = crate::people::new_id("hm", 9);
            let m = json!({ "id": id, "kind": MISSED, "from": p.id, "at": now, "until": now + ASK_LASTS, "by": by });
            let mut list = waiting(s, &to, now)?;
            list.push(m);
            if list.len() > MOST_WAITING {
                let extra = list.len() - MOST_WAITING;
                list = list.split_off(extra);
            }
            keep(s, &format!("hm-to:{to}"), list)?;
            told += 1;
        }
    }
    if told > 0 {
        crate::live::heard();
    }
    Ok(told)
}

/// Every night (with the rest of the clean-up): what ran out goes, for everyone.
pub fn tidy(s: &Store, now: i64) -> Result<(), HttpError> {
    for p in s.people()? {
        let list = waiting(s, &p.id, now)?;
        keep(s, &format!("hm-to:{}", p.id), list)?;
        let open_key = format!("hm-open:{}", p.id);
        let mut open = kept(s, &open_key)?;
        open.retain(|a| until(a) > now);
        keep(s, &open_key, open)?;
        let sent_key = format!("hm-sent:{}", p.id);
        let mut sent = kept(s, &sent_key)?;
        sent.retain(|x| now - at(x) < HOUR);
        keep(s, &sent_key, sent)?;
    }
    Ok(())
}

/// The test server's `GET /__test/household-messages`: everything kept right now, as stored (`{ waiting: [{ to,
/// id, kind, from }], open }`), so a check can see nothing stays after delivery.
pub fn everything_kept(s: &Store) -> Result<Value, HttpError> {
    let mut out = Vec::new();
    let mut open = 0;
    for p in s.people()? {
        for m in kept(s, &format!("hm-to:{}", p.id))? {
            let row = json!({
                "to": p.id,
                "id": m.get("id"),
                "kind": m.get("kind"),
                "from": m.get("from"),
            });
            out.push(row);
        }
        open += kept(s, &format!("hm-open:{}", p.id))?.len();
    }
    Ok(json!({ "waiting": out, "open": open }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_by_times_read_as_hh_mm() {
        assert_eq!(minutes_of("10:00"), Some(600));
        assert_eq!(minutes_of("00:00"), Some(0));
        assert_eq!(minutes_of("23:59"), Some(1439));
        // the person's own zone: 12:00 UTC on 10 January 2030 is 2 am on the 11th in Kiritimati, 1 am on the 10th
        // in Pago Pago, and 11 pm on the 10th in Melbourne (summer time)
        let at = 1_894_276_800_000;
        let zone = |z: &str| zone_of(&json!({ "zone": z }));
        assert_eq!(
            local_day(at, &zone("Pacific/Kiritimati")),
            ("2030-01-11".into(), 120)
        );
        assert_eq!(
            local_day(at, &zone("Pacific/Pago_Pago")),
            ("2030-01-10".into(), 60)
        );
        assert_eq!(
            local_day(at, &zone("Australia/Melbourne")),
            ("2030-01-10".into(), 23 * 60)
        );
        let mut v = json!({});
        assert!(set_zone(&mut v, Some(&json!("Not/AZone"))).is_err());
        assert!(set_zone(&mut v, Some(&json!(5))).is_err());
        assert!(set_zone(&mut v, Some(&json!("Australia/Melbourne"))).is_ok());
        assert_eq!(v.get("zone"), Some(&json!("Australia/Melbourne")));
        for bad in ["24:00", "9:00", "10:60", "1000", "", "ab:cd"] {
            assert_eq!(minutes_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn three_rings_in_ten_minutes_and_one_question_an_hour() {
        let sent = |kind: &str, to: &str, at: i64| json!({ "kind": kind, "to": to, "at": at });
        let mut more = vec![
            sent("ring", "per_a", 1_000),
            sent("ring", "per_a", 2_000),
            sent("ring", "per_b", 2_500),
        ];
        assert_eq!(next_allowed(&more, "ring", "per_a", 3_000), None);
        more.push(sent("ring", "per_a", 3_000));
        let want = Some(1_000 + RING_WINDOW);
        assert_eq!(next_allowed(&more, "ring", "per_a", 4_000), want);
        assert_eq!(next_allowed(&more, "ring", "per_b", 4_000), None);
        let later = 1_000 + RING_WINDOW;
        assert_eq!(next_allowed(&more, "ring", "per_a", later), None);
        let asked = [sent("ok-ask", "per_a", 5_000)];
        let want = Some(5_000 + HOUR);
        assert_eq!(next_allowed(&asked, "ok-ask", "per_a", 6_000), want);
        let hour_on = 5_000 + HOUR;
        assert_eq!(next_allowed(&asked, "ok-ask", "per_a", hour_on), None);
        assert_eq!(next_allowed(&asked, "ok-answer", "per_a", 6_000), None);
    }

    #[test]
    fn a_message_goes_once_every_listening_phone_has_it() {
        let m = json!({ "got": ["dev_1"] });
        assert!(!everyone_has(&m, &[]), "kept until a phone listens");
        assert!(everyone_has(&m, &["dev_1".to_string()]));
        let two = ["dev_1".to_string(), "dev_2".to_string()];
        assert!(!everyone_has(&m, &two));
        assert_eq!(lasts("ring"), 10 * MINUTE);
        assert_eq!(lasts("ok-ask"), DAY);
    }
}
