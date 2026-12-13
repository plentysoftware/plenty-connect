//! Two-step sign-in and signing in with a phone (`src/twostep.mjs`; `src/api.mjs` web/login/wait, cancel, two-step,
//! web/qr, qr/peek, qr/approve). Kept in memory, as the Node server keeps them (gone on a restart).

use crate::api::{Answer, Ctx};
use crate::error::{server_error, HttpError};
use plenty_crypto::encoding::{b64u, same, sha256};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const MIN: i64 = 60_000;
const WAIT_MS: i64 = 5 * MIN;
const MAX_WAITING: usize = 50;
const PER_PERSON: usize = 3;
const QR_TTL: i64 = 120_000;

/// A passphrase sign-in waiting for a yes.
struct Waiting {
    person: String,
    poll: [u8; 32],
    number: i64,
    choices: Vec<i64>,
    browser: String,
    ip: String,
    home: bool,
    made: i64,
    expires: i64,
    answer: Option<bool>,
}

/// A sign-in QR code shown on a page.
struct Qr {
    code: [u8; 32],
    poll: [u8; 32],
    expires: i64,
    person: Option<String>,
    ip: String,
    home: bool,
    browser: String,
}

/// Every sign-in waiting.
#[derive(Default)]
pub struct SignIns {
    waiting: BTreeMap<String, Waiting>,
    qr: BTreeMap<String, Qr>,
}

fn hash_of(x: &str) -> [u8; 32] {
    sha256(x.as_bytes())
}

/// A whole number in [lo, hi), evenly (`crypto.randomInt`).
fn random_int(lo: i64, hi: i64) -> i64 {
    let span = u32::try_from(hi - lo).unwrap_or(1).max(1);
    let limit = u32::MAX - (u32::MAX % span);
    loop {
        let b = plenty_crypto::keys::random_bytes(4);
        let n = u32::from_le_bytes([
            b.first().copied().unwrap_or(0),
            b.get(1).copied().unwrap_or(0),
            b.get(2).copied().unwrap_or(0),
            b.get(3).copied().unwrap_or(0),
        ]);
        if n < limit {
            return lo + i64::from(n % span);
        }
    }
}

/// "Firefox on Windows" (`browserOf`).
pub fn browser_of(ua: &str) -> String {
    let b = if ua.contains("Edg/") {
        "Edge"
    } else if ua.contains("OPR/") || ua.contains("Opera") {
        "Opera"
    } else if ua.contains("Firefox/") {
        "Firefox"
    } else if ua.contains("Chrome/") {
        "Chrome"
    } else if ua.contains("Safari/") {
        "Safari"
    } else {
        "A web browser"
    };
    let os = if ua.contains("Windows") {
        Some("Windows")
    } else if ua.contains("Android") {
        Some("Android")
    } else if ua.contains("iPhone") || ua.contains("iPad") {
        Some("iPhone or iPad")
    } else if ua.contains("Mac OS X") || ua.contains("Macintosh") {
        Some("a Mac")
    } else if ua.contains("CrOS") {
        Some("a Chromebook")
    } else if ua.contains("Linux") {
        Some("Linux")
    } else {
        None
    };
    match os {
        Some(o) => format!("{b} on {o}"),
        None => b.to_string(),
    }
}

/// The phones that can say yes for someone: their Plenty Connect apps still on the server (`phonesOf`).
fn phones_of(s: &crate::store::Store, person: &str) -> Result<Vec<String>, HttpError> {
    Ok(s.devices(false)?
        .into_iter()
        .filter(|d| d.person == person && d.app.as_deref() == Some("connect"))
        .map(|d| d.name)
        .collect())
}

/// Starts a sign-in that needs a yes (`two.start`): what the page shows, and its poll key.
pub fn start(c: &Ctx, s: &mut crate::store::Store, person: &str) -> Result<Value, HttpError> {
    let now = c.app.clock.now();
    let phones = phones_of(s, person)?;
    let mut si = c.app.signins.lock().map_err(|_| server_error())?;
    si.waiting.retain(|_, v| v.expires >= now);
    if phones.is_empty() {
        return Err(HttpError::new(
            403,
            "two-step",
            "Two-step sign-in is on, and you have no phone with the Plenty Connect app joined to say yes. Sign in by scanning the code below with the app, sign in at home, or ask another admin. Locked out? See \"Forgot your passphrase?\".",
        ));
    }
    let mine = si
        .waiting
        .values()
        .filter(|v| v.person == person && v.answer.is_none())
        .count();
    if mine >= PER_PERSON || si.waiting.len() >= MAX_WAITING {
        return Err(HttpError::new(
            429,
            "slow",
            "Too many sign-ins waiting for a phone. Wait a few minutes and try again.",
        ));
    }
    let id = b64u(&plenty_crypto::keys::random_bytes(12));
    let poll = b64u(&plenty_crypto::keys::random_bytes(24));
    let number = random_int(10, 100);
    let mut choices = vec![number];
    while choices.len() < 3 {
        let n = random_int(10, 100);
        if !choices.contains(&n) {
            choices.push(n);
        }
    }
    for i in (1..choices.len()).rev() {
        let j = usize::try_from(random_int(0, i64::try_from(i + 1).unwrap_or(1))).unwrap_or(0);
        choices.swap(i, j);
    }
    let browser = browser_of(&c.header("user-agent").unwrap_or_default());
    si.waiting.insert(
        id.clone(),
        Waiting {
            person: person.to_string(),
            poll: hash_of(&poll),
            number,
            choices,
            browser,
            ip: c.ip.clone(),
            home: c.home,
            made: now,
            expires: now + WAIT_MS,
            answer: None,
        },
    );
    drop(si);
    s.note("two-step-asked", &json!({ "person": person, "ip": c.ip }))?;
    Ok(
        json!({ "id": id, "poll": poll, "number": number.to_string(), "phones": phones, "expires": now + WAIT_MS }),
    )
}

/// `POST /api/v1/web/login/wait`: the page asks how its sign-in is going.
pub fn wait(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    crate::web::same_origin(c, s.house()?.as_ref())?;
    let id = crate::jsstr::js_string(c.body.get("id"));
    let poll = crate::jsstr::js_string(c.body.get("poll"));
    let now = app.clock.now();
    let person = {
        let mut si = app.signins.lock().map_err(|_| server_error())?;
        let Some(r) = si
            .waiting
            .get(&id)
            .filter(|r| same(&hash_of(&poll), &r.poll))
        else {
            return Err(HttpError::new(
                410,
                "expired",
                "That sign-in has run out. Sign in again.",
            ));
        };
        match r.answer {
            Some(false) => {
                si.waiting.remove(&id);
                return Err(HttpError::new(403, "blocked", "Your phone said no (or a different number was picked), so this sign-in was blocked. Sign in again if that was you."));
            }
            None => {
                if r.expires < now {
                    si.waiting.remove(&id);
                    return Err(HttpError::new(
                        410,
                        "expired",
                        "No phone said yes in time. Sign in again.",
                    ));
                }
                return Ok(Answer::Json(json!({ "waiting": true })));
            }
            Some(true) => {
                let p = r.person.clone();
                si.waiting.remove(&id);
                p
            }
        }
    };
    let who = s
        .person(&person)?
        .filter(|p| p.admin && p.gone.is_none())
        .ok_or_else(|| HttpError::new(403, "admin", "Only admins can sign in to the web page."))?;
    crate::web::new_session(c, &s, &who.id)?;
    s.note(
        "signed-in",
        &json!({ "ip": c.ip, "person": who.id, "by": "two-step" }),
    )?;
    Ok(Answer::Json(json!({ "ok": true, "person": who.out() })))
}

/// `POST /api/v1/web/login/cancel`.
pub fn cancel(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    {
        let s = app.store()?;
        crate::web::same_origin(c, s.house()?.as_ref())?;
    }
    let id = crate::jsstr::js_string(c.body.get("id"));
    let poll = crate::jsstr::js_string(c.body.get("poll"));
    let mut si = app.signins.lock().map_err(|_| server_error())?;
    if si
        .waiting
        .get(&id)
        .is_some_and(|r| same(&hash_of(&poll), &r.poll))
    {
        si.waiting.remove(&id);
    }
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `GET /api/v1/two-step`: the sign-ins waiting for this person's yes (in the Plenty Connect app).
pub fn list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let now = c.app.clock.now();
    let mut si = c.app.signins.lock().map_err(|_| server_error())?;
    si.waiting.retain(|_, v| v.expires >= now);
    let list: Vec<Value> = if dev.app.as_deref() == Some("connect") {
        si.waiting
            .iter()
            .filter(|(_, r)| r.person == dev.person && r.answer.is_none())
            .map(|(id, r)| json!({ "id": id, "choices": r.choices.iter().map(ToString::to_string).collect::<Vec<_>>(), "browser": r.browser, "home": r.home, "address": r.ip, "asked": r.made, "expires": r.expires }))
            .collect()
    } else {
        Vec::new()
    };
    Ok(Answer::Json(json!({ "waiting": list })))
}

/// `POST /api/v1/two-step/<id>`: the number picked (the right one says yes), or no.
pub fn answer(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    let no = c.body.get("no") == Some(&Value::Bool(true));
    let (person, right) = {
        let mut si = app.signins.lock().map_err(|_| server_error())?;
        if dev.app.as_deref() != Some("connect") {
            return Err(HttpError::new(
                403,
                "app",
                "Say yes in the Plenty Connect app.",
            ));
        }
        let Some(r) = si
            .waiting
            .get_mut(&id)
            .filter(|r| r.person == dev.person && r.expires >= now)
        else {
            return Err(HttpError::new(
                410,
                "expired",
                "That sign-in has run out. Sign in again on the web page.",
            ));
        };
        if r.answer.is_some() {
            return Err(HttpError::new(
                409,
                "answered",
                "That sign-in was already answered.",
            ));
        }
        let picked = crate::jsstr::js_number(c.body.get("number").unwrap_or(&Value::Null));
        #[allow(clippy::cast_precision_loss)]
        let right = !no && picked == r.number as f64;
        r.answer = Some(right);
        (r.person.clone(), right)
    };
    s.note(
        if right { "two-step-yes" } else { "two-step-no" },
        &json!({ "person": person, "device": dev.id, "wrongNumber": !no && !right }),
    )?;
    if !no && !right {
        return Err(HttpError::new(403, "wrong-number", "That isn't the number on the web page, so the sign-in was blocked. If it was you, sign in again."));
    }
    Ok(Answer::Json(json!({ "ok": true, "signedIn": right })))
}

/// `POST /api/v1/web/qr`: a sign-in code for the page to show.
pub fn qr_start(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let house = s.house()?;
    crate::web::same_origin(c, house.as_ref())?;
    let Some(house) = house else {
        return Err(HttpError::new(
            409,
            "not-set-up",
            "This server isn't set up yet.",
        ));
    };
    let now = app.clock.now();
    {
        let b = app.brakes.lock().map_err(|_| server_error())?;
        b.slow_down(now, &c.ip, c.home, None, false)?;
    }
    let mut si = app.signins.lock().map_err(|_| server_error())?;
    si.qr.retain(|_, v| v.expires >= now);
    if si.qr.len() > 200 {
        return Err(HttpError::new(
            429,
            "slow",
            "Too many sign-in codes at once. Wait a minute.",
        ));
    }
    if !c.home && !house.get("signInAway").is_some_and(crate::web::truthy) {
        return Err(HttpError::new(403, "away", "Signing in with a phone only works at home. Sign in with your name and passphrase, or an admin can allow it from away in Settings."));
    }
    let id = b64u(&plenty_crypto::keys::random_bytes(9));
    let code = b64u(&plenty_crypto::keys::random_bytes(18));
    let poll = b64u(&plenty_crypto::keys::random_bytes(24));
    let browser = browser_of(&c.header("user-agent").unwrap_or_default());
    si.qr.insert(
        id.clone(),
        Qr {
            code: hash_of(&code),
            poll: hash_of(&poll),
            expires: now + QR_TTL,
            person: None,
            ip: c.ip.clone(),
            home: c.home,
            browser,
        },
    );
    let link = format!(
        "plentyconnect://signin?s={}&q={}",
        crate::web::form_encode(&s.server_id),
        crate::web::form_encode(&format!("{id}.{code}"))
    );
    Ok(Answer::Json(
        json!({ "id": id, "poll": poll, "link": link, "expires": now + QR_TTL }),
    ))
}

/// `POST /api/v1/web/qr/<id>`: the page asks whether a phone said yes.
pub fn qr_wait(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    crate::web::same_origin(c, s.house()?.as_ref())?;
    let poll = crate::jsstr::js_string(c.body.get("poll"));
    let now = app.clock.now();
    let person = {
        let mut si = app.signins.lock().map_err(|_| server_error())?;
        let Some(p) = si
            .qr
            .get(&id)
            .filter(|p| p.expires >= now && same(&hash_of(&poll), &p.poll))
        else {
            return Err(HttpError::new(
                404,
                "qr",
                "That sign-in code has run out. Show a new one.",
            ));
        };
        let Some(person) = p.person.clone() else {
            return Ok(Answer::Json(
                json!({ "waiting": true, "expires": p.expires }),
            ));
        };
        si.qr.remove(&id);
        person
    };
    let who = s
        .person(&person)?
        .filter(|p| p.admin)
        .ok_or_else(|| HttpError::new(403, "admin", "Only admins can sign in to the web page."))?;
    crate::web::learn_address(c, &s)?;
    crate::web::new_session(c, &s, &who.id)?;
    s.note("signed-in", &json!({ "person": who.id, "by": "phone" }))?;
    Ok(Answer::Json(json!({ "ok": true, "person": who.out() })))
}

fn qr_code_ok(si: &SignIns, code: &str, now: i64) -> Option<String> {
    let (id, secret) = code.split_once('.').unwrap_or((code, ""));
    let p = si.qr.get(id)?;
    (p.expires >= now && same(&hash_of(secret), &p.code) && p.person.is_none())
        .then(|| id.to_string())
}

/// `POST /api/v1/qr/peek`: what's asking to sign in, before the phone says yes.
pub fn qr_peek(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let s = app.store()?;
    if !s.person(&dev.person)?.is_some_and(|p| p.admin) {
        return Err(HttpError::new(
            403,
            "admin",
            "Only admins can sign in to the web page. An admin can make you one.",
        ));
    }
    let now = app.clock.now();
    let home = crate::net::is_home_address(&c.ip);
    {
        let b = app.brakes.lock().map_err(|_| server_error())?;
        b.slow_down(now, &c.ip, home, None, false)?;
    }
    let code = crate::jsstr::js_string(c.body.get("code"));
    let si = app.signins.lock().map_err(|_| server_error())?;
    let Some(id) = qr_code_ok(&si, &code, now) else {
        drop(si);
        if let Ok(mut b) = app.brakes.lock() {
            b.failed(now, &c.ip, home, None, false);
        }
        return Err(HttpError::new(
            404,
            "qr",
            "That sign-in code has run out. Show a new one on the web page.",
        ));
    };
    let p = si.qr.get(&id).ok_or_else(server_error)?;
    Ok(Answer::Json(
        json!({ "browser": p.browser, "home": p.home, "address": p.ip, "expires": p.expires }),
    ))
}

/// `POST /api/v1/qr/approve`: an admin's phone says yes to a code it scanned.
pub fn qr_approve(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let mut s = app.store()?;
    let who = s.person(&dev.person)?.filter(|p| p.admin).ok_or_else(|| {
        HttpError::new(
            403,
            "admin",
            "Only admins can sign in to the web page. An admin can make you one.",
        )
    })?;
    let now = app.clock.now();
    let home = crate::net::is_home_address(&c.ip);
    {
        let b = app.brakes.lock().map_err(|_| server_error())?;
        b.slow_down(now, &c.ip, home, None, false)?;
    }
    let code = crate::jsstr::js_string(c.body.get("code"));
    {
        let mut si = app.signins.lock().map_err(|_| server_error())?;
        match qr_code_ok(&si, &code, now) {
            Some(id) => {
                if let Some(p) = si.qr.get_mut(&id) {
                    p.person = Some(who.id.clone());
                }
            }
            None => {
                drop(si);
                if let Ok(mut b) = app.brakes.lock() {
                    b.failed(now, &c.ip, home, None, false);
                }
                return Err(HttpError::new(
                    404,
                    "qr",
                    "That sign-in code has run out. Show a new one on the web page.",
                ));
            }
        }
    }
    s.note(
        "qr-approved",
        &json!({ "device": dev.id, "person": who.id }),
    )?;
    Ok(Answer::Json(json!({ "ok": true, "person": who.out() })))
}
