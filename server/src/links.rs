//! Calendar links fetched by the server (`src/links.mjs`, and their routes in `api.mjs`): a calendar with kind
//! "link" and a url (.ics or webcal://) is fetched on its schedule, and its events become view-only event records
//! shared the same way as the calendar. Every fetch and redirect goes through the guard (`outside::guarded_get`);
//! only the household's and admins' links may reach the home network.

use crate::api::{Answer, Ctx};
use crate::app::App;
use crate::error::HttpError;
use crate::jsdate::{date_utc, wall_in, zone, DAY};
use crate::jsstr::{js_slice, js_string, js_trim};
use crate::records::HOUSEHOLD;
use crate::store::Store;
use plenty_crypto::encoding::{b64u, sha256};
use plenty_model::share::{Kind, Share};
use serde_json::{json, Map, Value};
use std::time::Duration;

const MAX_BYTES: usize = 5 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(20);
const REFRESHES: [&str; 3] = ["hourly", "daily", "weekly"];
/// Calendar links one person may have on the server (the household's don't count).
const LINKS_PER_PERSON: usize = 20;

/// What someone who isn't an admin is told when a link doesn't work: nothing about what's at the other end.
pub const PLAIN_LINK_ERROR: &str = "Couldn't get that calendar. Check the link: it has to be a public address on the internet (an admin can add links to things on your home network).";

fn refresh_every(r: Option<&Value>) -> i64 {
    match r.and_then(Value::as_str) {
        Some("hourly") => 3_600_000,
        Some("weekly") => 7 * 86_400_000,
        _ => 86_400_000,
    }
}

// ---------------------------------------------------------------- a small iCalendar reader

pub(crate) struct Line {
    pub(crate) name: String,
    pub(crate) params: Vec<(String, String)>,
    pub(crate) value: String,
}

impl Line {
    pub(crate) fn param(&self, k: &str) -> Option<&str> {
        self.params
            .iter()
            .rev()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
    }
}

/// Unfolds lines and splits each into name, params and value (`lines`).
pub(crate) fn lines(text: &str) -> Vec<Line> {
    let t = unfold_once(&text.replace("\r\n", "\n").replace('\r', "\n"));
    t.split('\n')
        .filter(|l| !l.is_empty())
        .map(|l| {
            let mut in_quote = false;
            let mut at = l.len();
            for (i, c) in l.char_indices() {
                if c == '"' {
                    in_quote = !in_quote;
                } else if c == ':' && !in_quote {
                    at = i;
                    break;
                }
            }
            let head = &l[..at];
            let value = l.get(at + 1..).unwrap_or("").to_string();
            let mut parts = head.split(';');
            let name = parts.next().unwrap_or("").to_uppercase();
            let params = parts
                .filter_map(|p| {
                    let j = p.find('=').filter(|j| *j > 0)?;
                    let v = &p[j + 1..];
                    let v = v.strip_prefix('"').unwrap_or(v);
                    let v = v.strip_suffix('"').unwrap_or(v);
                    Some((p[..j].to_uppercase(), v.to_string()))
                })
                .collect();
            Line {
                name,
                params,
                value,
            }
        })
        .collect()
}

/// `.replace(/\n[ \t]/g, '')`: one pass, what it leaves isn't looked at again.
fn unfold_once(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\n' && matches!(it.peek(), Some(' ' | '\t')) {
            it.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// `\n` and `\N` as line breaks, then `\,` `\;` `\\` as themselves (`unescape`).
pub(crate) fn unescape(s: &str) -> String {
    let mut a = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' && matches!(it.peek(), Some('n' | 'N')) {
            it.next();
            a.push('\n');
        } else {
            a.push(c);
        }
    }
    let mut b = String::new();
    let mut it = a.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' && matches!(it.peek(), Some(',' | ';' | '\\')) {
            if let Some(n) = it.next() {
                b.push(n);
            }
        } else {
            b.push(c);
        }
    }
    b
}

/// A zone's offset at a moment (`zoneOffset`), or `None` for a zone that isn't known.
fn zone_offset(tz: &str, utc: f64) -> Option<f64> {
    let z = zone(tz)?;
    Some(wall_in(utc, &z) - utc)
}

fn digits(b: &[u8], r: std::ops::Range<usize>) -> Option<f64> {
    let s = b.get(r)?;
    if !s.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(s).ok()?.parse().ok()
}

/// A DTSTART or DTEND value as (ms, all day, zone) (`icsTime`). Floating times and unknown zones are read as UTC.
fn ics_time(value: &str, l: &Line) -> Option<(f64, bool, Option<String>)> {
    let v = js_trim(value);
    let b = v.as_bytes();
    let date = |b: &[u8]| Some((digits(b, 0..4)?, digits(b, 4..6)?, digits(b, 6..8)?));
    let whole_date = b.len() == 8 && date(b).is_some();
    if whole_date || l.param("VALUE") == Some("DATE") {
        let (y, m, d) = date(b)?;
        return Some((date_utc(y, m - 1.0, d, 0.0, 0.0, 0.0), true, None));
    }
    let z = b.len() == 16 && b.get(15) == Some(&b'Z');
    if !(b.len() == 15 || z) || b.get(8) != Some(&b'T') {
        return None;
    }
    let (y, m, d) = date(b)?;
    let (h, mi, s) = (digits(b, 9..11)?, digits(b, 11..13)?, digits(b, 13..15)?);
    let wall = date_utc(y, m - 1.0, d, h, mi, s);
    let tzid = l.param("TZID").filter(|t| !t.is_empty());
    let Some(tzid) = tzid.filter(|_| !z) else {
        return Some((wall, false, None));
    };
    let Some(off) = zone_offset(tzid, wall) else {
        return Some((wall, false, None));
    };
    let mut ms = wall - off;
    if let Some(off2) = zone_offset(tzid, ms) {
        if off2 != off {
            ms = wall - off2;
        }
    }
    Some((ms, false, Some(tzid.to_string())))
}

/// One VEVENT as read.
#[derive(Default)]
pub(crate) struct Ev {
    pub(crate) uid: Option<String>,
    pub(crate) title: Option<String>,
    pub(crate) location: Option<String>,
    pub(crate) notes: Option<String>,
    pub(crate) rrule: Option<String>,
    pub(crate) recurrence_id: Option<String>,
    cancelled: bool,
    pub(crate) start: Option<f64>,
    pub(crate) all_day: Option<bool>,
    pub(crate) tz: Option<String>,
    pub(crate) end: Option<f64>,
}

/// The VEVENTs in an .ics file (`parseIcs`), cancelled ones left out.
pub(crate) fn parse_ics(text: &str) -> Vec<Ev> {
    let mut events = Vec::new();
    let mut ev: Option<Ev> = None;
    let mut depth = 0;
    for l in lines(text) {
        if l.name == "BEGIN" && l.value.to_uppercase() == "VEVENT" {
            ev = Some(Ev::default());
            depth = 0;
            continue;
        }
        let Some(e) = ev.as_mut() else { continue };
        if l.name == "BEGIN" {
            depth += 1;
            continue;
        }
        if l.name == "END" {
            if depth > 0 {
                depth -= 1;
                continue;
            }
            if l.value.to_uppercase() == "VEVENT" {
                let done = ev.take();
                if let Some(d) = done.filter(|d| {
                    d.uid.as_deref().is_some_and(|u| !u.is_empty())
                        && d.start.is_some_and(|s| s != 0.0 && !s.is_nan())
                }) {
                    events.push(d);
                }
            }
            continue;
        }
        if depth > 0 {
            continue;
        }
        match l.name.as_str() {
            "UID" => e.uid = Some(js_trim(&l.value).to_string()),
            "SUMMARY" => e.title = Some(unescape(&l.value)),
            "LOCATION" => e.location = Some(unescape(&l.value)),
            "DESCRIPTION" => e.notes = Some(js_slice(&unescape(&l.value), 5000)),
            "RRULE" => e.rrule = Some(js_trim(&l.value).to_string()),
            "RECURRENCE-ID" => e.recurrence_id = Some(js_trim(&l.value).to_string()),
            "STATUS" => {
                if l.value.to_uppercase() == "CANCELLED" {
                    e.cancelled = true;
                }
            }
            "DTSTART" => {
                if let Some((ms, all_day, tz)) = ics_time(&l.value, &l) {
                    e.start = Some(ms);
                    e.all_day = Some(all_day);
                    if tz.is_some() {
                        e.tz = tz;
                    }
                }
            }
            "DTEND" => {
                if let Some((ms, ..)) = ics_time(&l.value, &l) {
                    e.end = Some(ms);
                }
            }
            _ => {}
        }
    }
    events.into_iter().filter(|e| !e.cancelled).collect()
}

// ---------------------------------------------------------------- fetching

/// May this calendar's link reach the home network? The household's (made on the web page) and admins' may.
fn may_reach_home(s: &Store, owner: &str) -> Result<bool, HttpError> {
    Ok(owner == HOUSEHOLD || s.is_admin(owner)?)
}

/// Fetches a calendar link the guarded way and gives its text (`fetchIcs`). Never holds the store.
pub fn fetch_ics(app: &App, url: &str, home: bool) -> Result<String, HttpError> {
    let t = js_trim(url);
    let lower = t.to_ascii_lowercase();
    let fixed = if lower.starts_with("webcal://") || lower.starts_with("webcals://") {
        format!("https://{}", &t[t.find("://").map_or(0, |i| i + 3)..])
    } else {
        t.to_string()
    };
    let u = url::Url::parse(&fixed)
        .map_err(|_| HttpError::new(400, "url", "That doesn't look like a calendar link."))?;
    if u.scheme() != "https" && u.scheme() != "http" {
        return Err(HttpError::new(
            400,
            "url",
            "Use an https://, http:// or webcal:// link.",
        ));
    }
    if !u.username().is_empty() || u.password().is_some() {
        return Err(HttpError::new(
            400,
            "url",
            "Leave the sign-in out of the link.",
        ));
    }
    use crate::outside::Refused;
    match app.web.guarded_get(
        u.as_str(),
        home,
        TIMEOUT,
        MAX_BYTES,
        &[("accept", "text/calendar, */*".into())],
    ) {
        Ok(r) => {
            if !(200..=299).contains(&r.status) {
                return Err(HttpError::new(
                    502,
                    "link",
                    format!("The calendar link answered {}.", r.status),
                ));
            }
            let text = String::from_utf8_lossy(&r.body).into_owned();
            if !text.to_ascii_lowercase().contains("begin:vcalendar") {
                return Err(HttpError::new(
                    422,
                    "link",
                    "That link isn't a calendar (.ics).",
                ));
            }
            Ok(text)
        }
        Err(Refused::TooBig) => Err(HttpError::new(
            413,
            "link",
            "That calendar is too big (over 5 MB).",
        )),
        Err(Refused::Blocked(why)) => Err(HttpError::new(
            400,
            "link-address",
            if home {
                format!("That link can't be used: {why}")
            } else {
                "That link is on a private network or this server, which only an admin can add."
                    .into()
            },
        )),
        Err(Refused::Timeout) => Err(HttpError::new(
            502,
            "link",
            "The calendar link didn't answer in time.",
        )),
        Err(Refused::Net) => Err(HttpError::new(
            502,
            "link",
            "Couldn't reach that calendar link.",
        )),
    }
}

fn state_of(s: &Store) -> Map<String, Value> {
    match s.meta_get("links") {
        Ok(Some(Value::Object(m))) => m,
        _ => Map::new(),
    }
}

/// Refreshes one link calendar (`refresh`): writes its events, removes ones that are gone. `None` when it isn't one.
pub fn refresh(app: &App, cal_id: &str) -> Result<Option<Value>, HttpError> {
    let (url, owner, share, home) = {
        let s = app.store()?;
        let Some(row) = s.get_record("calendars", cal_id)?.filter(|r| !r.deleted) else {
            return Ok(None);
        };
        let cal = s.read_data(&row).unwrap_or(Value::Null);
        let url = cal
            .get("url")
            .filter(|u| crate::web::truthy(u))
            .map(|u| js_string(Some(u)));
        let (Some("link"), Some(url)) = (cal.get("kind").and_then(Value::as_str), url) else {
            return Ok(None);
        };
        let home = may_reach_home(&s, &row.owner)?;
        (
            url,
            row.owner,
            Share::parse(Some(&row.share)).view_only().format(),
            home,
        )
    };
    let base = format!("link_{}_", js_slice(&b64u(&sha256(cal_id.as_bytes())), 10));
    let fetched = fetch_ics(app, &url, home);
    let s = app.store()?;
    let now = app.clock.now();
    let result = fetched.and_then(|text| {
        let events = parse_ics(&text);
        let mut keep: Vec<String> = Vec::new();
        s.db.execute_batch("BEGIN IMMEDIATE")?;
        let written = (|| -> Result<(), HttpError> {
            for e in events.iter().take(20_000) {
                let id = format!("{base}{}", js_slice(&b64u(&sha256(format!("{}\n{}", e.uid.as_deref().unwrap_or(""), e.recurrence_id.as_deref().unwrap_or("")).as_bytes())), 20));
                keep.push(id.clone());
                let start = e.start.unwrap_or(0.0);
                let all_day = e.all_day.unwrap_or(false);
                // an all-day event's DTEND is the day after it ends; Plenty keeps the day it ends on
                let end = match e.end {
                    Some(x) if all_day => json!(start.max(x - DAY)),
                    Some(x) => json!(x),
                    None => Value::Null,
                };
                let data = crate::json::js_numbers(json!({
                    "calendar": cal_id, "title": e.title.clone().unwrap_or_default(), "start": start, "end": end, "allDay": all_day,
                    "tz": e.tz, "location": e.location, "notes": e.notes, "rrule": e.rrule, "readOnly": true,
                }));
                let cur = s.get_record("events", &id)?;
                let cur_data = cur.as_ref().filter(|c| !c.deleted).and_then(|c| s.read_data(c));
                let same = cur_data.is_some_and(|d| crate::json::stringify(&d) == crate::json::stringify(&data)) && cur.as_ref().is_some_and(|c| c.share == share);
                if !same {
                    s.put_record("events", &id, &owner, &share, false, Some(&data), Some("link"), false, None)?;
                }
            }
            let old: Vec<String> = {
                let mut st = s.db.prepare("SELECT id FROM records WHERE coll = 'events' AND id LIKE ? AND deleted = 0")?;
                let it = st.query_map([format!("{base}%")], |r| r.get(0))?;
                it.collect::<rusqlite::Result<_>>()?
            };
            for o in old {
                if !keep.contains(&o) {
                    s.put_record("events", &o, &owner, &share, true, None, Some("link"), false, None)?;
                }
            }
            Ok(())
        })();
        match written {
            Ok(()) => s.db.execute_batch("COMMIT")?,
            Err(e) => {
                let _ = s.db.execute_batch("ROLLBACK");
                return Err(e);
            }
        }
        Ok(keep.len())
    });
    let mut state = state_of(&s);
    let (entry, out) = match result {
        Ok(count) => (
            json!({ "at": now, "ok": true, "count": count }),
            json!({ "ok": true, "count": count }),
        ),
        Err(e) => {
            if e.status >= 500 && e.code == "server" {
                crate::log::line("plenty-connect: calendar link failed");
            }
            (
                json!({ "at": now, "ok": false, "error": e.message }),
                json!({ "ok": false, "error": e.message }),
            )
        }
    };
    state.insert(cal_id.to_string(), entry);
    s.meta_set("links", &Value::Object(state))?;
    Ok(Some(out))
}

/// From the every-minute work: refreshes each link calendar when it's due (`tick`).
pub fn tick(app: &App) -> Result<(), HttpError> {
    let due: Vec<String> = {
        let s = app.store()?;
        let state = state_of(&s);
        let now = app.clock.now();
        s.all_live("calendars")?
            .into_iter()
            .filter(|(_, d)| {
                d.get("kind").and_then(Value::as_str) == Some("link")
                    && d.get("url").is_some_and(crate::web::truthy)
            })
            .filter(|(r, d)| {
                let last = state
                    .get(&r.id)
                    .and_then(|x| x.get("at"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                now - last >= refresh_every(d.get("refresh"))
            })
            .map(|(r, _)| r.id)
            .collect()
    };
    for id in due {
        refresh(app, &id)?;
    }
    Ok(())
}

fn forget(s: &Store, cal_id: &str) -> Result<(), HttpError> {
    let mut state = state_of(s);
    state.remove(cal_id);
    s.meta_set("links", &Value::Object(state))?;
    Ok(())
}

/// `checkShare` with its words.
fn check_share(s: &Store, v: &Value) -> Result<String, HttpError> {
    match crate::sync::check_share(s, v) {
        Ok(f) => Ok(f),
        Err(_) => {
            let p = Share::parse(Some(&js_string(Some(v))));
            if p.kind == Kind::People && p.people.is_empty() {
                Err(HttpError::new(
                    400,
                    "share",
                    "Pick at least one person to share with.",
                ))
            } else {
                Err(HttpError::new(
                    400,
                    "share",
                    "One of those people isn't on this server any more.",
                ))
            }
        }
    }
}

fn view_only(share: &str) -> String {
    Share::parse(Some(share)).view_only().format()
}

fn new_id() -> String {
    format!("cal_{}", b64u(&plenty_crypto::keys::random_bytes(9)))
}

// ---------------------------------------------------------------- the phones' routes

/// `POST /api/v1/links/refresh` `{ calendar }`.
pub fn phone_refresh(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let id = js_string(c.body.get("calendar"));
    let admin = {
        let s = app.store()?;
        let row = s.get_record("calendars", &id)?;
        match row {
            Some(r) if s.can_see_row(&dev.person, &r)? => {}
            _ => {
                return Err(HttpError::new(
                    404,
                    "not-found",
                    "That calendar isn't on the server.",
                ))
            }
        }
        s.is_admin(&dev.person)?
    };
    app.per_person(&dev.person, "link-refresh", 10, 3_600_000)?;
    let out = refresh(&app, &id)?;
    // what the far end said is for admins: anyone else just hears it didn't work (0.20.0)
    if out
        .as_ref()
        .is_some_and(|o| o.get("ok") == Some(&Value::Bool(false)))
        && !admin
    {
        return Ok(Answer::Json(
            json!({ "ok": false, "error": PLAIN_LINK_ERROR }),
        ));
    }
    Ok(Answer::Json(out.unwrap_or(Value::Null)))
}

/// `POST /api/v1/links`: someone adds a calendar link from their phone; the server fetches it, view only for others.
pub fn phone_add(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let body = c.body.clone();
    let (admin, owner, name, url, refresh_word, share) = {
        let s = app.store()?;
        let admin = s.is_admin(&dev.person)?;
        app.per_person(&dev.person, "link-add", 10, 3_600_000)?;
        let owner = if body.get("owner") == Some(&json!(HOUSEHOLD)) && admin {
            HOUSEHOLD.to_string()
        } else {
            dev.person.clone()
        };
        if owner != HOUSEHOLD {
            let mine = s
                .all_live("calendars")?
                .iter()
                .filter(|(r, d)| {
                    r.owner == dev.person && d.get("kind").and_then(Value::as_str) == Some("link")
                })
                .count();
            if mine >= LINKS_PER_PERSON {
                return Err(HttpError::new(409, "too-many", format!("You have {LINKS_PER_PERSON} calendar links on the server already. Remove one to add another.")));
            }
        }
        let name = crate::web::clean_name(body.get("name"), "calendar name")?;
        let url = js_trim(&js_string(body.get("url"))).to_string();
        if !admin {
            if let Some(p) = crate::sync::link_problem(&json!({ "url": url })) {
                return Err(HttpError::new(
                    400,
                    p,
                    if p == "link-url" {
                        "Use an https://, http:// or webcal:// link to a calendar."
                    } else {
                        PLAIN_LINK_ERROR
                    },
                ));
            }
        }
        let refresh_word = match body.get("refresh") {
            None | Some(Value::Null) => "daily".to_string(),
            Some(v) => js_string(Some(v)),
        };
        if !REFRESHES.contains(&refresh_word.as_str()) {
            return Err(HttpError::new(
                400,
                "refresh",
                "Pick hourly, daily or weekly.",
            ));
        }
        let asked = match body.get("share") {
            None | Some(Value::Null) => json!("household:view"),
            Some(v) => json!(js_string(Some(v))),
        };
        let share = view_only(&check_share(&s, &asked)?);
        let home = may_reach_home(&s, &owner)?;
        drop(s);
        // checked before it's kept: someone who isn't an admin hears only that it didn't work
        if let Err(e) = fetch_ics(&app, &url, home) {
            if admin {
                return Err(e);
            }
            let code = match e.code.as_str() {
                "url" => "link-url",
                "link-address" => "link-address",
                _ => "link",
            };
            return Err(HttpError::new(
                if e.status == 400 { 400 } else { 422 },
                code,
                PLAIN_LINK_ERROR,
            ));
        }
        (admin, owner, name, url, refresh_word, share)
    };
    let id = new_id();
    {
        let mut s = app.store()?;
        let color =
            crate::webitems::color_of(body.get("color")).unwrap_or_else(|| "#F2B53A".into());
        let data = json!({ "name": name, "color": color, "kind": "link", "url": url, "refresh": refresh_word });
        s.put_record(
            "calendars",
            &id,
            &owner,
            &share,
            false,
            Some(&data),
            Some(&dev.id),
            false,
            None,
        )?;
        s.note("link-added", &json!({ "calendar": id, "by": dev.person }))?;
    }
    let r = refresh(&app, &id)?;
    let mut out = json!({ "id": id, "share": share, "owner": owner });
    let failed = r
        .as_ref()
        .is_some_and(|o| o.get("ok") == Some(&Value::Bool(false)));
    if failed && !admin {
        crate::json::set(&mut out, "ok", json!(false));
        crate::json::set(&mut out, "error", json!(PLAIN_LINK_ERROR));
    } else if let Some(Value::Object(m)) = r {
        for (k, v) in m {
            crate::json::set(&mut out, &k, v);
        }
    }
    Ok(Answer::Json(out))
}

/// A link calendar the phone's person may change (`myLink`).
fn my_link(
    s: &Store,
    person: &str,
    id: &str,
) -> Result<(crate::records::RecordRow, Value), HttpError> {
    let r = s.get_record("calendars", id)?.filter(|r| !r.deleted);
    let d = r.as_ref().and_then(|r| s.read_data(r));
    let (Some(r), Some(d)) = (r, d) else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That calendar link isn't on this server.",
        ));
    };
    if d.get("kind").and_then(Value::as_str) != Some("link") || !s.can_see_row(person, &r)? {
        return Err(HttpError::new(
            404,
            "not-found",
            "That calendar link isn't on this server.",
        ));
    }
    if !s.owns(person, &r.owner)? {
        return Err(HttpError::new(
            403,
            "not-owner",
            "Only whoever added a calendar link can change or remove it.",
        ));
    }
    Ok((r, d))
}

/// `PATCH /api/v1/links/:id`.
pub fn phone_patch(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let id = c.m.first().cloned().unwrap_or_default();
    let s = app.store()?;
    let (r, d) = my_link(&s, &dev.person, &id)?;
    let mut next = d.clone();
    if c.body.get("name").is_some_and(|v| !v.is_null()) {
        crate::json::set(
            &mut next,
            "name",
            json!(crate::web::clean_name(c.body.get("name"), "calendar name")?),
        );
    }
    if c.body.get("color").is_some_and(|v| !v.is_null()) {
        // (no colour of its own and none that works: left out, as JavaScript leaves out undefined)
        match crate::webitems::color_of(c.body.get("color"))
            .map(Value::String)
            .or_else(|| d.get("color").cloned())
        {
            Some(col) => crate::json::set(&mut next, "color", col),
            None => {
                if let Value::Object(m) = &mut next {
                    m.shift_remove("color");
                }
            }
        }
    }
    if let Some(rf) = c.body.get("refresh").filter(|v| !v.is_null()) {
        if !rf.as_str().is_some_and(|x| REFRESHES.contains(&x)) {
            return Err(HttpError::new(
                400,
                "refresh",
                "Pick hourly, daily or weekly.",
            ));
        }
        crate::json::set(&mut next, "refresh", rf.clone());
    }
    let share = match c.body.get("share").filter(|v| !v.is_null()) {
        Some(v) => view_only(&check_share(&s, &json!(js_string(Some(v))))?),
        None => r.share.clone(),
    };
    let rev = s.put_record(
        "calendars",
        &r.id,
        &r.owner,
        &share,
        false,
        Some(&next),
        Some(&dev.id),
        false,
        None,
    )?;
    Ok(Answer::Json(
        json!({ "ok": true, "rev": rev, "share": share }),
    ))
}

/// `DELETE /api/v1/links/:id`: the calendar and what's in it go to Recently deleted.
pub fn phone_delete(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let id = c.m.first().cloned().unwrap_or_default();
    let s = app.store()?;
    let (r, _) = my_link(&s, &dev.person, &id)?;
    s.db.execute_batch("BEGIN IMMEDIATE")?;
    let done = (|| -> Result<usize, HttpError> {
        let n = s.delete_contents("calendars", &r.id, &dev.id)?;
        s.put_record(
            "calendars",
            &r.id,
            &r.owner,
            &r.share,
            true,
            None,
            Some(&dev.id),
            false,
            None,
        )?;
        Ok(n)
    })();
    let n = match done {
        Ok(n) => {
            s.db.execute_batch("COMMIT")?;
            n
        }
        Err(e) => {
            let _ = s.db.execute_batch("ROLLBACK");
            return Err(e);
        }
    };
    forget(&s, &r.id)?;
    Ok(Answer::Json(json!({ "ok": true, "events": n })))
}

// ---------------------------------------------------------------- the web page's routes

/// `POST /api/v1/web/links`: an admin adds a link for the household.
pub fn web_add(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let body = c.body.clone();
    let name = crate::web::clean_name(body.get("name"), "calendar name")?;
    let url_v = body
        .get("url")
        .filter(|v| !v.is_null())
        .map_or_else(|| "undefined".into(), |v| js_string(Some(v)));
    fetch_ics(&app, &url_v, true)?;
    let id = new_id();
    {
        let s = app.store()?;
        let color = body
            .get("color")
            .and_then(Value::as_str)
            .filter(|c| {
                c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
            })
            .unwrap_or("#F2B53A");
        let refresh_word = body
            .get("refresh")
            .and_then(Value::as_str)
            .filter(|r| REFRESHES.contains(r))
            .unwrap_or("daily");
        let data = json!({ "name": name, "color": color, "kind": "link", "url": js_trim(&url_v), "refresh": refresh_word });
        s.put_record(
            "calendars",
            &id,
            HOUSEHOLD,
            "household:view",
            false,
            Some(&data),
            Some("web"),
            false,
            None,
        )?;
    }
    let r = refresh(&app, &id)?;
    let mut out = json!({ "id": id });
    if let Some(Value::Object(m)) = r {
        for (k, v) in m {
            crate::json::set(&mut out, &k, v);
        }
    }
    Ok(Answer::Json(out))
}

/// `GET /api/v1/web/links`.
pub fn web_status(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    Ok(Answer::Json(
        json!({ "status": Value::Object(state_of(&s)) }),
    ))
}

fn link_of(s: &Store, id: &str) -> Result<(crate::records::RecordRow, Value), HttpError> {
    let r = s.get_record("calendars", id)?.filter(|r| !r.deleted);
    let d = r.as_ref().and_then(|r| s.read_data(r));
    match (r, d) {
        (Some(r), Some(d)) if d.get("kind").and_then(Value::as_str) == Some("link") => Ok((r, d)),
        _ => Err(HttpError::new(
            404,
            "not-found",
            "That calendar link isn't on this server.",
        )),
    }
}

/// `POST /api/v1/web/links/:id/refresh`.
pub fn web_refresh(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let id = c.m.first().cloned().unwrap_or_default();
    link_of(&*app.store()?, &id)?;
    Ok(Answer::Json(refresh(&app, &id)?.unwrap_or(Value::Null)))
}

/// `PATCH /api/v1/web/links/:id`.
pub fn web_patch(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let id = c.m.first().cloned().unwrap_or_default();
    let s = app.store()?;
    let (r, d) = link_of(&s, &id)?;
    let mut next = d;
    if c.body.get("name").is_some_and(|v| !v.is_null()) {
        crate::json::set(
            &mut next,
            "name",
            json!(crate::web::clean_name(c.body.get("name"), "calendar name")?),
        );
    }
    if let Some(rf) = c.body.get("refresh").filter(|v| !v.is_null()) {
        if !rf.as_str().is_some_and(|x| REFRESHES.contains(&x)) {
            return Err(HttpError::new(
                400,
                "refresh",
                "Pick hourly, daily or weekly.",
            ));
        }
        crate::json::set(&mut next, "refresh", rf.clone());
    }
    let share = match c.body.get("share").filter(|v| !v.is_null()) {
        Some(v) => view_only(&check_share(&s, v)?),
        None => r.share.clone(),
    };
    s.put_record(
        "calendars",
        &r.id,
        &r.owner,
        &share,
        false,
        Some(&next),
        Some("web"),
        false,
        None,
    )?;
    Ok(Answer::Json(json!({ "ok": true, "share": share })))
}

/// `DELETE /api/v1/web/links/:id`: the calendar and its events go from every phone.
pub fn web_delete(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let id = c.m.first().cloned().unwrap_or_default();
    let s = app.store()?;
    let (r, _) = link_of(&s, &id)?;
    let prefix = format!("{id}.");
    let mut n = 0;
    for (e, d) in s.all_live("events")? {
        if d.get("calendar").and_then(Value::as_str) == Some(id.as_str())
            || e.id.starts_with(&prefix)
        {
            s.put_record(
                "events",
                &e.id,
                &e.owner,
                &e.share,
                true,
                None,
                Some("web"),
                false,
                None,
            )?;
            n += 1;
        }
    }
    s.put_record(
        "calendars",
        &r.id,
        &r.owner,
        &r.share,
        true,
        None,
        Some("web"),
        false,
        None,
    )?;
    forget(&s, &id)?;
    Ok(Answer::Json(json!({ "ok": true, "events": n })))
}
