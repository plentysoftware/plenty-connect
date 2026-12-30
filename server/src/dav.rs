//! CalDAV and CardDAV, built in (0.36.2, K2, `dav` in hello.features): **off** until an admin turns it on (one
//! switch). Then other calendar and contacts apps (Thunderbird, GNOME, KDE, an iPhone, DAVx⁵) can read and write the
//! household's calendars and contacts at `<address>/dav/`, each person with their own app passwords, one per app,
//! made in the Plenty Connect app. A guest never has any.
//!
//! What each person reaches is exactly what their phones reach: the calendars and contacts they can see, changed only
//! where they may change them. Every change goes through the same checks and writing as a phone's sync
//! (`sync::change_for`): versions, the mass-delete brake, sharing and instant sync to the phones. Only plain https, or
//! a request from home, is taken; failed sign-ins are slowed down per address.
//!
//! The tree: `/dav/principals/<person>/`, `/dav/calendars/<person>/<calendar>/<event>.ics` and
//! `/dav/contacts/<person>/all/<contact>.vcf`. ETags are record revs; a calendar's `getctag` is the server's rev.
//! Reports: `calendar-multiget`, `calendar-query`, `addressbook-multiget` and `addressbook-query` (all of a
//! collection; filters aren't applied). An event's own exceptions (RECURRENCE-ID) aren't kept.
//!
//! Kept in `meta` as `dav` (`{ on }`) and `dav-passwords` (`[{ id, person, label, hash, made, used }]`, only the
//! password's SHA-256: it's shown once). Routes: `GET` and `PUT /api/v1/web/dav` (admins); `GET /api/v1/mine/dav`,
//! `POST /api/v1/mine/dav/passwords`, `DELETE /api/v1/mine/dav/passwords/<id>` (each person, for themselves).

use crate::api::{Answer, Ctx, Request};
use crate::app::App;
use crate::error::HttpError;
use crate::records::RecordRow;
use crate::store::{Device, Store};
use plenty_crypto::encoding::{b64u, sha256, unb64u};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

const KEY: &str = "dav";
const PASSWORDS: &str = "dav-passwords";
/// The most app passwords one person keeps.
const MOST: usize = 20;
/// Failed sign-ins from one address before it waits.
const TRIES: u32 = 20;
/// How long it waits.
const WAIT: i64 = 10 * 60_000;
/// How long a password's "last used" may be behind.
const USED_EVERY: i64 = 3_600_000;
/// The letters an app password is made of (no 0, O, 1, l or i).
const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";

const OFF: &str = "Calendars and contacts for other apps is off on this server. An admin turns it on in Settings.";
const GUEST: &str = "A guest can't use other calendar and contacts apps with this server.";
const BAD_LABEL: &str =
    "Name the app this password is for (up to 60 characters), like Thunderbird.";
const TOO_MANY: &str = "You have 20 app passwords. Remove one you no longer use first.";
const NO_PASSWORD: &str = "There's no app password like that.";

const NS: &str = "xmlns:d=\"DAV:\" xmlns:cal=\"urn:ietf:params:xml:ns:caldav\" \
xmlns:card=\"urn:ietf:params:xml:ns:carddav\" xmlns:cs=\"http://calendarserver.org/ns/\"";

// ---------------------------------------------------------------- the switch and the passwords (JSON)

/// Whether it's on (off unless an admin turned it on).
pub fn on(s: &Store) -> Result<bool, rusqlite::Error> {
    let v = s.meta_get(KEY)?;
    Ok(v.and_then(|v| v.get("on").and_then(Value::as_bool)) == Some(true))
}

fn passwords(s: &Store) -> Result<Vec<Value>, rusqlite::Error> {
    let v = s.meta_get(PASSWORDS)?;
    Ok(v.and_then(|v| v.as_array().cloned()).unwrap_or_default())
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// Where other apps find it: the away address (else the home one) and `/dav/`.
fn address(s: &Store) -> Result<Value, HttpError> {
    let h = s.house()?;
    let a = crate::web::addresses(h.as_ref());
    let base = [text(&a, "away"), text(&a, "home")]
        .into_iter()
        .find(|x| !x.is_empty())
        .map(|x| format!("{}/dav/", x.trim_end_matches('/')));
    Ok(json!(base))
}

/// A person's app passwords go (Safety reset signs other apps out too).
pub fn forget(s: &Store, person: &str) -> Result<usize, rusqlite::Error> {
    let all = passwords(s)?;
    let before = all.len();
    let keep: Vec<Value> = all
        .into_iter()
        .filter(|p| text(p, "person") != person)
        .collect();
    let gone = before - keep.len();
    if gone > 0 {
        s.meta_set(PASSWORDS, &Value::Array(keep))?;
    }
    Ok(gone)
}

/// `GET /api/v1/web/dav` (admins): `{ on, address }`.
pub fn web_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    Ok(Answer::Json(
        json!({ "on": on(&s)?, "address": address(&s)? }),
    ))
}

/// `PUT /api/v1/web/dav` (admins): `{ on }`. Turning it off stops every app password at once (they stay, so turning
/// it on again needs no new ones).
pub fn web_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let Some(want) = c.body.get("on").and_then(Value::as_bool) else {
        return Err(HttpError::new(400, "on", "Send on: true or on: false."));
    };
    let mut s = c.app.store()?;
    s.meta_set(KEY, &json!({ "on": want }))?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note("dav-changed", &json!({ "on": want, "by": by }))?;
    Ok(Answer::Json(json!({ "on": want, "address": address(&s)? })))
}

fn shown(p: &Value) -> Value {
    json!({ "id": p.get("id"), "label": p.get("label"), "made": p.get("made"), "used": p.get("used") })
}

/// `GET /api/v1/mine/dav`: `{ on, address, user, passwords: [{ id, label, made, used }] }` for the person asking
/// (`user` is what other apps sign in with).
pub fn mine_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    let mine: Vec<Value> = passwords(&s)?
        .iter()
        .filter(|p| text(p, "person") == dev.person)
        .map(shown)
        .collect();
    let out =
        json!({ "on": on(&s)?, "address": address(&s)?, "user": dev.person, "passwords": mine });
    Ok(Answer::Json(out))
}

/// A new app password: 24 letters in groups of four (about 119 bits).
fn new_password() -> String {
    let mut out = String::new();
    while out.len() < 29 {
        for b in plenty_crypto::keys::random_bytes(32) {
            // only bytes under 248 (8 × 31), so every letter is as likely
            if b >= 248 || out.len() >= 29 {
                continue;
            }
            if out.len() % 5 == 4 {
                out.push('-');
            }
            let i = usize::from(b) % ALPHABET.len();
            if let Some(ch) = ALPHABET.get(i) {
                out.push(char::from(*ch));
            }
        }
    }
    out
}

fn hash_of(password: &str) -> String {
    b64u(&sha256(password.trim().to_lowercase().as_bytes()))
}

/// `POST /api/v1/mine/dav/passwords`: `{ label }`. A new app password for the person asking: `{ id, label, password,
/// user, address }`; the password is shown only now. 400 `label`; 403 `guest`; 409 `off` or `too-many`.
pub fn mine_make(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    if crate::guests::is_guest(&s, &dev.person)? {
        return Err(HttpError::new(403, "guest", GUEST));
    }
    if !on(&s)? {
        return Err(HttpError::new(409, "off", OFF));
    }
    let label = match c.body.get("label") {
        Some(Value::String(l)) if !l.trim().is_empty() && l.trim().chars().count() <= 60 => {
            l.trim().to_string()
        }
        _ => return Err(HttpError::new(400, "label", BAD_LABEL)),
    };
    let mut all = passwords(&s)?;
    if all
        .iter()
        .filter(|p| text(p, "person") == dev.person)
        .count()
        >= MOST
    {
        return Err(HttpError::new(409, "too-many", TOO_MANY));
    }
    let password = new_password();
    let id = crate::people::new_id("dav", 8);
    all.push(json!({ "id": id, "person": dev.person, "label": label, "hash": hash_of(&password), "made": now, "used": null }));
    s.meta_set(PASSWORDS, &Value::Array(all))?;
    s.note(
        "dav-password-made",
        &json!({ "id": id, "person": dev.person }),
    )?;
    let out = json!({ "id": id, "label": label, "password": password, "user": dev.person, "address": address(&s)? });
    Ok(Answer::Json(out))
}

/// `DELETE /api/v1/mine/dav/passwords/<id>`: removes one of the asker's own app passwords; that app stops at once.
pub fn mine_remove(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let id = c.m.first().cloned().unwrap_or_default();
    let mut s = c.app.store()?;
    let all = passwords(&s)?;
    let before = all.len();
    let keep: Vec<Value> = all
        .into_iter()
        .filter(|p| !(text(p, "id") == id && text(p, "person") == dev.person))
        .collect();
    if keep.len() == before {
        return Err(HttpError::new(404, "not-found", NO_PASSWORD));
    }
    s.meta_set(PASSWORDS, &Value::Array(keep))?;
    s.note(
        "dav-password-removed",
        &json!({ "id": id, "person": dev.person }),
    )?;
    Ok(Answer::Json(json!({ "ok": true })))
}

// ---------------------------------------------------------------- the DAV side

/// Whether a path is the DAV side's.
pub fn is_path(p: &str) -> bool {
    p == "/dav"
        || p.starts_with("/dav/")
        || p == "/.well-known/caldav"
        || p == "/.well-known/carddav"
}

/// An answer on the DAV side.
pub struct Reply {
    /// Its status.
    pub status: u16,
    /// Its headers.
    pub headers: Vec<(&'static str, String)>,
    /// Its body.
    pub body: Vec<u8>,
}

fn plain(status: u16, words: &str) -> Reply {
    Reply {
        status,
        headers: vec![("content-type", "text/plain; charset=utf-8".into())],
        body: words.as_bytes().to_vec(),
    }
}

fn empty(status: u16, headers: Vec<(&'static str, String)>) -> Reply {
    Reply {
        status,
        headers,
        body: Vec::new(),
    }
}

fn multistatus(responses: &[String]) -> Reply {
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<d:multistatus {NS}>{}</d:multistatus>",
        responses.concat()
    );
    Reply {
        status: 207,
        headers: vec![("content-type", "application/xml; charset=utf-8".into())],
        body: body.into_bytes(),
    }
}

/// Text for inside XML.
fn x(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// One `<d:response>`: the props asked for that this resource has (all of them when none were named).
fn response(href: &str, props: &[(&str, String)], asked: &[String]) -> String {
    let shown: String = props
        .iter()
        .filter(|(name, _)| asked.is_empty() || asked.iter().any(|a| a.as_str() == local(name)))
        .map(|(name, inner)| {
            if inner.is_empty() {
                format!("<{name}/>")
            } else {
                format!("<{name}>{inner}</{name}>")
            }
        })
        .collect();
    format!(
        "<d:response><d:href>{}</d:href><d:propstat><d:prop>{shown}</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
        x(href)
    )
}

fn not_found(href: &str) -> String {
    format!(
        "<d:response><d:href>{}</d:href><d:status>HTTP/1.1 404 Not Found</d:status></d:response>",
        x(href)
    )
}

/// A prop's name without its prefix.
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn re(pattern: &'static str, cell: &'static OnceLock<Option<Regex>>) -> Option<&'static Regex> {
    cell.get_or_init(|| Regex::new(pattern).ok()).as_ref()
}

/// The props a PROPFIND or REPORT names (empty: all of them, for `allprop` or no body).
fn asked_props(body: &str) -> Vec<String> {
    static PROP: OnceLock<Option<Regex>> = OnceLock::new();
    static NAME: OnceLock<Option<Regex>> = OnceLock::new();
    let (Some(prop), Some(name)) = (
        re(
            r"(?s)<(?:[A-Za-z0-9_-]+:)?prop(?:\s[^>]*)?>(.*?)</(?:[A-Za-z0-9_-]+:)?prop\s*>",
            &PROP,
        ),
        re(r"<(?:[A-Za-z0-9_-]+:)?([A-Za-z0-9_-]+)[^>]*?/?>", &NAME),
    ) else {
        return Vec::new();
    };
    let Some(inner) = prop.captures(body).and_then(|c| c.get(1)) else {
        return Vec::new();
    };
    name.captures_iter(inner.as_str())
        .filter_map(|c| c.get(1).map(|m| m.as_str().to_string()))
        .collect()
}

/// The hrefs a multiget names.
fn hrefs(body: &str) -> Vec<String> {
    static HREF: OnceLock<Option<Regex>> = OnceLock::new();
    let Some(h) = re(
        r"<(?:[A-Za-z0-9_-]+:)?href\s*>\s*([^<]*?)\s*</(?:[A-Za-z0-9_-]+:)?href\s*>",
        &HREF,
    ) else {
        return Vec::new();
    };
    h.captures_iter(body)
        .filter_map(|c| c.get(1).map(|m| decode(m.as_str())))
        .collect()
}

/// `%xx` in a path, as itself.
fn decode(p: &str) -> String {
    let b = p.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        let hex = |k: usize| b.get(k).and_then(|h| char::from(*h).to_digit(16));
        match (c, hex(i + 1), hex(i + 2)) {
            (b'%', Some(h), Some(l)) => {
                out.push(u8::try_from(h * 16 + l).unwrap_or(b'?'));
                i += 3;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Failed sign-ins per address: (how many, since when).
fn tries() -> &'static Mutex<HashMap<String, (u32, i64)>> {
    static T: OnceLock<Mutex<HashMap<String, (u32, i64)>>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(HashMap::new()))
}

fn waiting(ip: &str, now: i64) -> bool {
    let Ok(mut t) = tries().lock() else {
        return false;
    };
    t.retain(|_, (_, since)| now - *since < WAIT);
    t.get(ip).is_some_and(|(n, _)| *n >= TRIES)
}

fn failed(ip: &str, now: i64) {
    if let Ok(mut t) = tries().lock() {
        let e = t.entry(ip.to_string()).or_insert((0, now));
        e.0 += 1;
    }
}

fn ask_sign_in() -> Reply {
    let mut r = plain(
        401,
        "Sign in with your Plenty Connect user name and an app password.",
    );
    r.headers.push((
        "www-authenticate",
        "Basic realm=\"Plenty Connect\", charset=\"UTF-8\"".into(),
    ));
    r
}

/// The person an `Authorization: Basic` header signs in, with the password's id.
fn signed_in(
    s: &Store,
    header: Option<&str>,
    now: i64,
) -> Result<Option<(String, String)>, HttpError> {
    let Some(b) = header.and_then(|h| {
        h.strip_prefix("Basic ")
            .or_else(|| h.strip_prefix("basic "))
    }) else {
        return Ok(None);
    };
    let url_safe: String = b
        .trim()
        .chars()
        .filter(|c| *c != '=')
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            c => c,
        })
        .collect();
    let Ok(raw) = unb64u(&url_safe) else {
        return Ok(None);
    };
    let both = String::from_utf8_lossy(&raw).into_owned();
    let Some((user, password)) = both.split_once(':') else {
        return Ok(None);
    };
    let hash = hash_of(password);
    let mut all = passwords(s)?;
    let Some(p) = all
        .iter_mut()
        .find(|p| plenty_crypto::encoding::same(text(p, "hash").as_bytes(), hash.as_bytes()))
    else {
        return Ok(None);
    };
    let person = text(p, "person").to_string();
    let Some(who) = s.person(&person)?.filter(|w| w.gone.is_none()) else {
        return Ok(None);
    };
    let user = user.trim();
    let named = user == who.id || crate::names::name_key(user) == crate::names::name_key(&who.name);
    if !named || crate::guests::is_guest(s, &who.id)? {
        return Ok(None);
    }
    let id = text(p, "id").to_string();
    let used = p.get("used").and_then(Value::as_i64);
    if used.is_none_or(|u| now - u > USED_EVERY) {
        crate::json::set(p, "used", json!(now));
        s.meta_set(PASSWORDS, &Value::Array(all))?;
    }
    Ok(Some((person, id)))
}

/// What the DAV side was asked: its method, path, headers and body.
pub struct Asked<'a> {
    /// The method.
    pub method: &'a str,
    /// The path.
    pub path: &'a str,
    /// The headers (lower-case names).
    pub headers: &'a [(String, String)],
    /// The body.
    pub body: &'a [u8],
    /// Whether it came over https.
    pub https: bool,
}

impl Asked<'_> {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Answers a request on the DAV side (`/dav/…` and the two `/.well-known/` addresses).
pub fn serve(app: &Arc<App>, req: &Request<'_>, a: &Asked<'_>) -> Reply {
    match serve_inner(app, req, a) {
        Ok(r) => r,
        Err(e) => plain(e.status, &e.message),
    }
}

fn serve_inner(app: &Arc<App>, req: &Request<'_>, a: &Asked<'_>) -> Result<Reply, HttpError> {
    let mut s = app.store()?;
    if !on(&s)? {
        return Ok(plain(404, "Not found."));
    }
    if a.path.starts_with("/.well-known/") {
        return Ok(empty(301, vec![("location", "/dav/".into())]));
    }
    if a.method == "OPTIONS" {
        return Ok(empty(
            200,
            vec![
                ("dav", "1, 3, calendar-access, addressbook".into()),
                (
                    "allow",
                    "OPTIONS, GET, HEAD, PUT, DELETE, PROPFIND, REPORT".into(),
                ),
            ],
        ));
    }
    let ip = app.client_ip(req, a.headers);
    let now = app.clock.now();
    if !a.https && !app.at_home(req, a.headers, &ip) {
        return Ok(plain(
            403,
            "Use the server's https address for other apps away from home.",
        ));
    }
    if waiting(&ip, now) {
        return Ok(plain(
            429,
            "Too many wrong passwords. Try again in 10 minutes.",
        ));
    }
    let Some((person, pw)) = signed_in(&s, a.header("authorization"), now)? else {
        if a.header("authorization").is_some() {
            failed(&ip, now);
        }
        return Ok(ask_sign_in());
    };
    let parts: Vec<String> = a
        .path
        .trim_start_matches('/')
        .split('/')
        .filter(|p| !p.is_empty())
        .skip(1)
        .map(decode)
        .collect();
    let part = |i: usize| parts.get(i).map(String::as_str);
    if part(1).is_some_and(|p| p != person) {
        return Ok(plain(403, "That's someone else's."));
    }
    let body = String::from_utf8_lossy(a.body).into_owned();
    let depth1 = a.header("depth").is_some_and(|d| d.trim() == "1");
    let who = Who { person, pw };
    match (part(0), part(2), part(3), parts.len()) {
        (None, ..) | (Some("principals"), None, None, _) => root(&s, &who, a, &body),
        (Some("calendars"), None, None, 2) => cal_home(&s, &who, a, &body, depth1),
        (Some("calendars"), Some(cal), None, 3) => calendar(&s, &who, a, &body, depth1, cal),
        (Some("calendars"), Some(cal), Some(file), 4) => event(app, &mut s, &who, a, cal, file),
        (Some("contacts"), None, None, 2) => book_home(&s, &who, a, &body, depth1),
        (Some("contacts"), Some("all"), None, 3) => book(&s, &who, a, &body, depth1),
        (Some("contacts"), Some("all"), Some(file), 4) => contact(app, &mut s, &who, a, file),
        _ => Ok(plain(404, "Not found.")),
    }
}

/// Who signed in, and with which app password.
struct Who {
    person: String,
    pw: String,
}

fn principal(p: &str) -> String {
    format!("/dav/principals/{p}/")
}

fn only_propfind(a: &Asked<'_>) -> Option<Reply> {
    (a.method != "PROPFIND").then(|| plain(405, "Not here."))
}

fn privileges(write: bool) -> String {
    let mut p = String::from("<d:privilege><d:read/></d:privilege>");
    if write {
        p.push_str("<d:privilege><d:write/></d:privilege><d:privilege><d:write-content/></d:privilege><d:privilege><d:bind/></d:privilege><d:privilege><d:unbind/></d:privilege>");
    }
    p
}

fn root(s: &Store, who: &Who, a: &Asked<'_>, body: &str) -> Result<Reply, HttpError> {
    if let Some(r) = only_propfind(a) {
        return Ok(r);
    }
    let name = s.person(&who.person)?.map(|p| p.name).unwrap_or_default();
    let me = principal(&who.person);
    let props = vec![
        (
            "d:resourcetype",
            "<d:collection/><d:principal/>".to_string(),
        ),
        ("d:displayname", x(&name)),
        ("d:current-user-principal", format!("<d:href>{me}</d:href>")),
        ("d:principal-URL", format!("<d:href>{me}</d:href>")),
        (
            "cal:calendar-home-set",
            format!("<d:href>/dav/calendars/{}/</d:href>", who.person),
        ),
        (
            "card:addressbook-home-set",
            format!("<d:href>/dav/contacts/{}/</d:href>", who.person),
        ),
    ];
    Ok(multistatus(&[response(a.path, &props, &asked_props(body))]))
}

/// The calendars this person can see, with whether they may change what's in them.
fn calendars(s: &Store, person: &str) -> Result<Vec<(RecordRow, Value, bool)>, HttpError> {
    let mut out = Vec::new();
    for (r, d) in s.all_live("calendars")? {
        if !s.can_see_row(person, &r)? {
            continue;
        }
        let read_only = text(&d, "kind") == "link" || d.get("readOnly") == Some(&Value::Bool(true));
        let write = !read_only && s.can_edit_in(person, "calendars", &r.id, &r.owner, &r.share)?;
        out.push((r, d, write));
    }
    Ok(out)
}

fn calendar_props(
    s: &Store,
    who: &Who,
    r: &RecordRow,
    d: &Value,
    write: bool,
) -> Result<Vec<(&'static str, String)>, HttpError> {
    let name = d.get("name").and_then(Value::as_str).unwrap_or("Calendar");
    Ok(vec![
        ("d:resourcetype", "<d:collection/><cal:calendar/>".into()),
        ("d:displayname", x(name)),
        ("cal:supported-calendar-component-set", "<cal:comp name=\"VEVENT\"/>".into()),
        ("cs:getctag", s.rev()?.to_string()),
        ("d:current-user-privilege-set", privileges(write)),
        ("d:current-user-principal", format!("<d:href>{}</d:href>", principal(&who.person))),
        (
            "d:supported-report-set",
            "<d:supported-report><d:report><cal:calendar-multiget/></d:report></d:supported-report><d:supported-report><d:report><cal:calendar-query/></d:report></d:supported-report>".into(),
        ),
        ("d:getetag", format!("\"{}\"", r.rev)),
    ])
}

fn cal_home(
    s: &Store,
    who: &Who,
    a: &Asked<'_>,
    body: &str,
    depth1: bool,
) -> Result<Reply, HttpError> {
    if let Some(r) = only_propfind(a) {
        return Ok(r);
    }
    let asked = asked_props(body);
    let home = vec![
        ("d:resourcetype", "<d:collection/>".to_string()),
        ("d:displayname", "Calendars".into()),
        (
            "d:current-user-principal",
            format!("<d:href>{}</d:href>", principal(&who.person)),
        ),
    ];
    let mut out = vec![response(a.path, &home, &asked)];
    if depth1 {
        for (r, d, write) in calendars(s, &who.person)? {
            let href = format!("/dav/calendars/{}/{}/", who.person, r.id);
            out.push(response(
                &href,
                &calendar_props(s, who, &r, &d, write)?,
                &asked,
            ));
        }
    }
    Ok(multistatus(&out))
}

/// An event's data as a calendar file holds it.
fn event_ics(r: &RecordRow, d: &Value) -> Vec<u8> {
    let mut data = d.clone();
    crate::json::set(
        &mut data,
        "rrule",
        crate::publiclinks::rrule_of(d).map_or(Value::Null, Value::String),
    );
    let row = crate::download::Row {
        id: r.id.clone(),
        owner: r.owner.clone(),
        share: r.share.clone(),
        data,
    };
    crate::download::ics(&[row], None).bytes
}

/// The events in a calendar this person can see.
fn events_in(s: &Store, person: &str, cal: &str) -> Result<Vec<(RecordRow, Value)>, HttpError> {
    let mut out = Vec::new();
    for (r, d) in s.all_live("events")? {
        if text(&d, "calendar") == cal && s.can_see_row(person, &r)? {
            out.push((r, d));
        }
    }
    Ok(out)
}

fn item_props(r: &RecordRow, kind: &str, data: Option<String>) -> Vec<(&'static str, String)> {
    let mut p = vec![
        ("d:resourcetype", String::new()),
        ("d:getetag", x(&format!("\"{}\"", r.rev))),
        ("d:getcontenttype", kind.to_string()),
    ];
    if let Some(d) = data {
        p.push(if kind.starts_with("text/calendar") {
            ("cal:calendar-data", x(&d))
        } else {
            ("card:address-data", x(&d))
        });
    }
    p
}

const ICS: &str = "text/calendar; charset=utf-8; component=vevent";
const VCF: &str = "text/vcard; charset=utf-8";

fn calendar(
    s: &Store,
    who: &Who,
    a: &Asked<'_>,
    body: &str,
    depth1: bool,
    cal: &str,
) -> Result<Reply, HttpError> {
    let Some((r, d, write)) = calendars(s, &who.person)?
        .into_iter()
        .find(|(r, ..)| r.id == cal)
    else {
        return Ok(plain(404, "Not found."));
    };
    let asked = asked_props(body);
    let base = format!("/dav/calendars/{}/{}/", who.person, cal);
    match a.method {
        "PROPFIND" => {
            let mut out = vec![response(
                a.path,
                &calendar_props(s, who, &r, &d, write)?,
                &asked,
            )];
            if depth1 {
                for (e, _) in events_in(s, &who.person, cal)? {
                    out.push(response(
                        &format!("{base}{}.ics", e.id),
                        &item_props(&e, ICS, None),
                        &asked,
                    ));
                }
            }
            Ok(multistatus(&out))
        }
        "REPORT" => {
            let with_data = asked.is_empty() || asked.iter().any(|p| p == "calendar-data");
            let all = events_in(s, &who.person, cal)?;
            let wanted: Option<Vec<String>> =
                body.contains("calendar-multiget").then(|| hrefs(body));
            Ok(multistatus(&report(
                &all,
                wanted.as_deref(),
                &base,
                "ics",
                ICS,
                with_data,
                &asked,
                event_ics,
            )))
        }
        _ => Ok(plain(405, "Not here.")),
    }
}

/// A multiget's or a query's answers.
#[allow(clippy::too_many_arguments)]
fn report(
    all: &[(RecordRow, Value)],
    wanted: Option<&[String]>,
    base: &str,
    ext: &str,
    kind: &str,
    with_data: bool,
    asked: &[String],
    make: fn(&RecordRow, &Value) -> Vec<u8>,
) -> Vec<String> {
    let one = |r: &RecordRow, d: &Value| {
        let data = with_data.then(|| String::from_utf8_lossy(&make(r, d)).into_owned());
        response(
            &format!("{base}{}.{ext}", r.id),
            &item_props(r, kind, data),
            asked,
        )
    };
    match wanted {
        None => all.iter().map(|(r, d)| one(r, d)).collect(),
        Some(hrefs) => hrefs
            .iter()
            .map(|h| {
                let id = h
                    .strip_prefix(base)
                    .and_then(|f| f.strip_suffix(&format!(".{ext}")));
                match id.and_then(|id| all.iter().find(|(r, _)| r.id == id)) {
                    Some((r, d)) => one(r, d),
                    None => not_found(h),
                }
            })
            .collect(),
    }
}

/// The record id a file name stands for (`<id>.ics`), if it's a usable one.
fn id_of(file: &str, ext: &str) -> Option<String> {
    let id = file.strip_suffix(&format!(".{ext}"))?;
    let ok = (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'));
    ok.then(|| id.to_string())
}

/// How an `If-Match` or `If-None-Match` stands against the current rev.
fn preconditions(a: &Asked<'_>, cur: Option<&RecordRow>) -> Option<Reply> {
    let etag = cur.map(|r| format!("\"{}\"", r.rev));
    if let Some(m) = a.header("if-match") {
        let m = m.trim();
        if (m != "*" && etag.as_deref() != Some(m)) || (m == "*" && cur.is_none()) {
            return Some(plain(412, "It changed since you last had it."));
        }
    }
    if a.header("if-none-match").is_some_and(|m| m.trim() == "*") && cur.is_some() {
        return Some(plain(412, "That's there already."));
    }
    None
}

/// The pretend phone a change from another app is made as (it's in no list of phones).
fn device_for(who: &Who) -> Device {
    let tail: String = who.pw.trim_start_matches("dav_").chars().take(8).collect();
    Device {
        id: format!("dav_{tail}"),
        person: who.person.clone(),
        name: "Another app".into(),
        pub_key: String::new(),
        app: None,
        removed: None,
        replaced_by: None,
        sig: None,
    }
}

/// Writes one change the way a phone's sync does, and says how it went.
fn write(
    app: &Arc<App>,
    s: &mut Store,
    who: &Who,
    change: &Value,
    made: bool,
) -> Result<Reply, HttpError> {
    let r = crate::sync::change_for(app, s, &device_for(who), change)?;
    if r.get("ok") == Some(&Value::Bool(true)) {
        let etag = format!("\"{}\"", r.get("rev").and_then(Value::as_i64).unwrap_or(0));
        let status = if made { 201 } else { 204 };
        return Ok(empty(status, vec![("etag", etag)]));
    }
    if r.get("conflict") == Some(&Value::Bool(true)) {
        return Ok(plain(412, "It changed since you last had it."));
    }
    let code = text(&r, "error");
    let words = r
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("That can't be changed from here.");
    Ok(match code {
        "view-only" | "not-owner" | "taken" => plain(403, "You can see that but not change it."),
        "held" => plain(423, words),
        _ => plain(400, words),
    })
}

fn get_one(a: &Asked<'_>, r: &RecordRow, bytes: Vec<u8>, kind: &str) -> Reply {
    let headers = vec![
        ("content-type", kind.to_string()),
        ("etag", format!("\"{}\"", r.rev)),
    ];
    if a.method == "HEAD" {
        return empty(200, headers);
    }
    Reply {
        status: 200,
        headers,
        body: bytes,
    }
}

fn event(
    app: &Arc<App>,
    s: &mut Store,
    who: &Who,
    a: &Asked<'_>,
    cal: &str,
    file: &str,
) -> Result<Reply, HttpError> {
    let Some((_, _, write_ok)) = calendars(s, &who.person)?
        .into_iter()
        .find(|(r, ..)| r.id == cal)
    else {
        return Ok(plain(404, "Not found."));
    };
    let Some(id) = id_of(file, "ics") else {
        return Ok(plain(404, "Not found."));
    };
    let cur = s.get_record("events", &id)?.filter(|r| !r.deleted);
    let cur_data = cur.as_ref().and_then(|r| s.read_data(r));
    let here = cur_data
        .as_ref()
        .is_some_and(|d| text(d, "calendar") == cal);
    let visible = match &cur {
        Some(r) => here && s.can_see_row(&who.person, r)?,
        None => false,
    };
    match a.method {
        "GET" | "HEAD" => match (cur.as_ref(), cur_data.as_ref()) {
            (Some(r), Some(d)) if visible => Ok(get_one(
                a,
                r,
                event_ics(r, d),
                "text/calendar; charset=utf-8",
            )),
            _ => Ok(plain(404, "Not found.")),
        },
        "PUT" => {
            if !write_ok {
                return Ok(plain(403, "You can see this calendar but not change it."));
            }
            if cur.is_some() && !visible {
                return Ok(plain(409, "That name is taken. Save it under another."));
            }
            if let Some(r) = preconditions(a, cur.as_ref().filter(|_| visible)) {
                return Ok(r);
            }
            let text_in = String::from_utf8_lossy(a.body).into_owned();
            let Some(ev) = crate::links::parse_ics(&text_in)
                .into_iter()
                .find(|e| e.recurrence_id.is_none())
            else {
                return Ok(plain(
                    400,
                    "Send one event (VEVENT) with a UID and a start (DTSTART).",
                ));
            };
            let mut data = cur_data.unwrap_or_else(|| json!({}));
            let start = ev.start.unwrap_or(0.0);
            let all_day = ev.all_day.unwrap_or(false);
            let end = match ev.end {
                Some(e) if all_day => json!(start.max(e - crate::jsdate::DAY)),
                Some(e) => json!(e),
                None => Value::Null,
            };
            let fields = json!({
                "calendar": cal, "title": ev.title.unwrap_or_default(), "start": start, "end": end, "allDay": all_day,
                "tz": ev.tz, "location": ev.location, "notes": ev.notes, "rrule": ev.rrule, "uid": ev.uid,
            });
            if let Some(m) = fields.as_object() {
                for (k, v) in m {
                    crate::json::set(&mut data, k, v.clone());
                }
            }
            // another app's repeat rule is kept as it is: an older repeat in Plenty's own words goes
            if let Some(o) = data.as_object_mut() {
                o.shift_remove("repeatInterval");
                o.shift_remove("repeatLimit");
            }
            let data = crate::json::js_numbers(data);
            let base = cur.as_ref().map_or(0, |r| r.rev);
            let change = json!({ "c": "events", "id": id, "base": base, "data": data });
            write(app, s, who, &change, cur.is_none())
        }
        "DELETE" => {
            if !visible {
                return Ok(plain(404, "Not found."));
            }
            if let Some(r) = preconditions(a, cur.as_ref()) {
                return Ok(r);
            }
            let base = cur.as_ref().map_or(0, |r| r.rev);
            let change = json!({ "c": "events", "id": id, "base": base, "deleted": true });
            write(app, s, who, &change, false)
        }
        _ => Ok(plain(405, "Not here.")),
    }
}

fn book_props(s: &Store, who: &Who) -> Result<Vec<(&'static str, String)>, HttpError> {
    Ok(vec![
        ("d:resourcetype", "<d:collection/><card:addressbook/>".into()),
        ("d:displayname", "Contacts".into()),
        ("cs:getctag", s.rev()?.to_string()),
        ("d:current-user-privilege-set", privileges(true)),
        ("d:current-user-principal", format!("<d:href>{}</d:href>", principal(&who.person))),
        (
            "d:supported-report-set",
            "<d:supported-report><d:report><card:addressbook-multiget/></d:report></d:supported-report><d:supported-report><d:report><card:addressbook-query/></d:report></d:supported-report>".into(),
        ),
    ])
}

fn book_home(
    s: &Store,
    who: &Who,
    a: &Asked<'_>,
    body: &str,
    depth1: bool,
) -> Result<Reply, HttpError> {
    if let Some(r) = only_propfind(a) {
        return Ok(r);
    }
    let asked = asked_props(body);
    let home = vec![
        ("d:resourcetype", "<d:collection/>".to_string()),
        ("d:displayname", "Contacts".into()),
        (
            "d:current-user-principal",
            format!("<d:href>{}</d:href>", principal(&who.person)),
        ),
    ];
    let mut out = vec![response(a.path, &home, &asked)];
    if depth1 {
        let href = format!("/dav/contacts/{}/all/", who.person);
        out.push(response(&href, &book_props(s, who)?, &asked));
    }
    Ok(multistatus(&out))
}

fn contacts(s: &Store, person: &str) -> Result<Vec<(RecordRow, Value)>, HttpError> {
    let mut out = Vec::new();
    for (r, d) in s.all_live("contacts")? {
        if s.can_see_row(person, &r)? {
            out.push((r, d));
        }
    }
    Ok(out)
}

fn contact_vcf(r: &RecordRow, d: &Value) -> Vec<u8> {
    let row = crate::download::Row {
        id: r.id.clone(),
        owner: r.owner.clone(),
        share: r.share.clone(),
        data: d.clone(),
    };
    crate::download::vcf(&[row]).bytes
}

fn book(s: &Store, who: &Who, a: &Asked<'_>, body: &str, depth1: bool) -> Result<Reply, HttpError> {
    let asked = asked_props(body);
    let base = format!("/dav/contacts/{}/all/", who.person);
    match a.method {
        "PROPFIND" => {
            let mut out = vec![response(a.path, &book_props(s, who)?, &asked)];
            if depth1 {
                for (r, _) in contacts(s, &who.person)? {
                    out.push(response(
                        &format!("{base}{}.vcf", r.id),
                        &item_props(&r, VCF, None),
                        &asked,
                    ));
                }
            }
            Ok(multistatus(&out))
        }
        "REPORT" => {
            let with_data = asked.is_empty() || asked.iter().any(|p| p == "address-data");
            let all = contacts(s, &who.person)?;
            let wanted: Option<Vec<String>> =
                body.contains("addressbook-multiget").then(|| hrefs(body));
            Ok(multistatus(&report(
                &all,
                wanted.as_deref(),
                &base,
                "vcf",
                VCF,
                with_data,
                &asked,
                contact_vcf,
            )))
        }
        _ => Ok(plain(405, "Not here.")),
    }
}

/// A vCard's fields, in Plenty's words (what `download::vcf` writes, read back).
fn read_vcard(text_in: &str) -> Option<Value> {
    let lines = crate::links::lines(text_in);
    if !lines
        .iter()
        .any(|l| l.name == "BEGIN" && l.value.eq_ignore_ascii_case("VCARD"))
    {
        return None;
    }
    let kind = |l: &crate::links::Line, or: &str| {
        l.param("TYPE")
            .and_then(|t| t.split(',').next())
            .map_or_else(|| or.to_string(), str::to_lowercase)
    };
    let un = |v: &str| crate::links::unescape(v);
    let parts = |v: &str| -> Vec<String> { v.split(';').map(un).collect() };
    let mut name = json!({});
    let (mut phones, mut emails, mut addresses, mut groups) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut out = json!({});
    for l in &lines {
        match l.name.as_str() {
            "FN" => crate::json::set(&mut name, "display", json!(un(&l.value))),
            "N" => {
                let p = parts(&l.value);
                for (i, k) in ["family", "given", "middle", "prefix", "suffix"]
                    .iter()
                    .enumerate()
                {
                    if let Some(v) = p.get(i).filter(|v| !v.is_empty()) {
                        crate::json::set(&mut name, k, json!(v));
                    }
                }
            }
            "TEL" => phones.push(json!({ "number": un(&l.value), "type": kind(l, "cell") })),
            "EMAIL" => emails.push(json!({ "address": un(&l.value), "type": kind(l, "home") })),
            "ADR" => {
                let p = parts(&l.value);
                let at = |i: usize| p.get(i).cloned().unwrap_or_default();
                addresses.push(json!({ "type": kind(l, "home"), "street": at(2), "city": at(3), "region": at(4), "postcode": at(5), "country": at(6) }));
            }
            "ORG" => crate::json::set(&mut out, "org", json!(un(&l.value))),
            "BDAY" => crate::json::set(&mut out, "birthday", json!(un(&l.value))),
            "NOTE" => crate::json::set(&mut out, "notes", json!(un(&l.value))),
            "CATEGORIES" => groups.extend(l.value.split(',').map(un).filter(|g| !g.is_empty())),
            "UID" => crate::json::set(&mut out, "uid", json!(l.value.trim())),
            _ => {}
        }
    }
    crate::json::set(&mut out, "name", name);
    crate::json::set(&mut out, "phones", json!(phones));
    crate::json::set(&mut out, "emails", json!(emails));
    crate::json::set(&mut out, "addresses", json!(addresses));
    crate::json::set(&mut out, "groups", json!(groups));
    Some(out)
}

fn contact(
    app: &Arc<App>,
    s: &mut Store,
    who: &Who,
    a: &Asked<'_>,
    file: &str,
) -> Result<Reply, HttpError> {
    let Some(id) = id_of(file, "vcf") else {
        return Ok(plain(404, "Not found."));
    };
    let cur = s.get_record("contacts", &id)?.filter(|r| !r.deleted);
    let visible = match &cur {
        Some(r) => s.can_see_row(&who.person, r)?,
        None => false,
    };
    let cur_data = cur
        .as_ref()
        .filter(|_| visible)
        .and_then(|r| s.read_data(r));
    match a.method {
        "GET" | "HEAD" => match (cur.as_ref(), cur_data.as_ref()) {
            (Some(r), Some(d)) => Ok(get_one(
                a,
                r,
                contact_vcf(r, d),
                "text/vcard; charset=utf-8",
            )),
            _ => Ok(plain(404, "Not found.")),
        },
        "PUT" => {
            if cur.is_some() && !visible {
                return Ok(plain(409, "That name is taken. Save it under another."));
            }
            if let Some(r) = preconditions(a, cur.as_ref()) {
                return Ok(r);
            }
            let Some(fields) = read_vcard(&String::from_utf8_lossy(a.body)) else {
                return Ok(plain(400, "Send one contact (a vCard)."));
            };
            let mut data = cur_data.unwrap_or_else(|| json!({}));
            if let Some(m) = fields.as_object() {
                for (k, v) in m {
                    crate::json::set(&mut data, k, v.clone());
                }
            }
            let base = cur.as_ref().map_or(0, |r| r.rev);
            let change = json!({ "c": "contacts", "id": id, "base": base, "data": data });
            write(app, s, who, &change, cur.is_none())
        }
        "DELETE" => {
            if !visible {
                return Ok(plain(404, "Not found."));
            }
            if let Some(r) = preconditions(a, cur.as_ref()) {
                return Ok(r);
            }
            let base = cur.as_ref().map_or(0, |r| r.rev);
            let change = json!({ "c": "contacts", "id": id, "base": base, "deleted": true });
            write(app, s, who, &change, false)
        }
        _ => Ok(plain(405, "Not here.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_passwords_are_long_and_plain() {
        let p = new_password();
        assert_eq!(p.len(), 29);
        assert_eq!(p.split('-').count(), 6);
        assert!(p.split('-').all(|g| g.len() == 4));
        assert!(p.bytes().all(|b| b == b'-' || ALPHABET.contains(&b)));
        assert_ne!(new_password(), p);
        assert_eq!(hash_of(" ABCD-efgh "), hash_of("abcd-efgh"));
    }

    #[test]
    fn requests_are_read() {
        let body = "<?xml version=\"1.0\"?><d:propfind xmlns:d=\"DAV:\" xmlns:cs=\"http://calendarserver.org/ns/\"><d:prop><d:displayname/><cs:getctag /><d:resourcetype></d:resourcetype></d:prop></d:propfind>";
        assert_eq!(
            asked_props(body),
            ["displayname", "getctag", "resourcetype"]
        );
        assert!(asked_props("<d:propfind xmlns:d=\"DAV:\"><d:allprop/></d:propfind>").is_empty());
        let m = "<c:calendar-multiget><d:href>/dav/calendars/p/c/a%20b.ics</d:href><D:href> /x.ics </D:href></c:calendar-multiget>";
        assert_eq!(hrefs(m), ["/dav/calendars/p/c/a b.ics", "/x.ics"]);
        assert_eq!(x("a<b>&\"c\""), "a&lt;b&gt;&amp;&quot;c&quot;");
        assert_eq!(id_of("abc-123.ics", "ics").as_deref(), Some("abc-123"));
        assert_eq!(id_of("a b.ics", "ics"), None);
        assert!(is_path("/dav/") && is_path("/.well-known/caldav") && !is_path("/davx"));
    }

    #[test]
    fn a_vcard_reads_back_as_plenty_keeps_it() {
        let v = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:u-1\r\nFN:Gran Rivers\r\nN:Rivers;Gran;;;\r\nTEL;TYPE=CELL,VOICE:0400 000 000\r\nEMAIL:gran@example.com\r\nADR;TYPE=home:;;1 Main St;Townsville;QLD;4810;Australia\r\nNOTE:Likes tea\\, strong\r\nEND:VCARD\r\n";
        let d = read_vcard(v).unwrap_or_default();
        assert_eq!(d.pointer("/name/display"), Some(&json!("Gran Rivers")));
        assert_eq!(d.pointer("/name/family"), Some(&json!("Rivers")));
        assert_eq!(d.pointer("/phones/0/type"), Some(&json!("cell")));
        assert_eq!(d.pointer("/emails/0/type"), Some(&json!("home")));
        assert_eq!(d.pointer("/addresses/0/postcode"), Some(&json!("4810")));
        assert_eq!(d.get("notes"), Some(&json!("Likes tea, strong")));
        assert_eq!(d.get("uid"), Some(&json!("u-1")));
        assert!(read_vcard("BEGIN:VCALENDAR\r\nEND:VCALENDAR").is_none());
    }
}
