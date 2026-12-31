//! View-only calendar feeds and public links (`src/publiclinks.mjs`, and their routes in `api.mjs`): a link anyone
//! can open, to a calendar, a note or a to-do list, for reading or (0.21.0) changing. The `feeds` table keeps a
//! link's hash for finding it and the link itself sealed (`feed-token`) for showing its owner.

use crate::api::{Answer, Ctx};
use crate::app::App;
use crate::error::HttpError;
use crate::jsstr::{js_len, js_slice, js_string};
use crate::records::{parent_ref, RecordRow, HOUSEHOLD};
use crate::store::{seal_column, Store};
use plenty_crypto::atrest;
use plenty_crypto::encoding::{b64u, sha256};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

const DAY: i64 = 86_400_000;
// 0.36.3 (K16): one contact card, or a person's own card (X7), a copy taken when the link is made (`cardlinks`)
const LINKABLE: [&str; 6] = [
    "calendars",
    "notes",
    "todo",
    "bookmarks",
    "contacts",
    "mycard",
];
const FEED_DAYS: [f64; 5] = [1.0, 7.0, 30.0, 90.0, 365.0];

/// A link as its owner sees it (`feedOf`).
pub struct Feed {
    pub token: String,
    pub made: i64,
    pub used: Option<i64>,
    pub expires: Option<i64>,
    pub write: bool,
    pub off: bool,
}

/// A link as someone using it reaches it (`feed`).
pub struct Opened {
    pub coll: String,
    pub id: String,
    pub owner: String,
    pub write: bool,
}

impl Store {
    /// The link for a record, made if there isn't one yet (`feedFor`).
    pub fn feed_for(
        &self,
        coll: &str,
        id: &str,
        owner: &str,
        expires: Option<i64>,
    ) -> rusqlite::Result<String> {
        if let Some(f) = self.feed_of(coll, id)? {
            return Ok(f.token);
        }
        let token = b64u(&plenty_crypto::keys::random_bytes(24));
        let sealed = seal_column(self.key(), &token, "feed-token")?;
        self.db.execute(
            "INSERT INTO feeds (token, coll, id, owner, made, sealed, expires) VALUES (?, ?, ?, ?, ?, ?, ?)",
            params![b64u(&sha256(token.as_bytes())), coll, id, owner, self.clock.now(), sealed, expires],
        )?;
        Ok(token)
    }

    /// The link a record has (`feedOf`); one that has run out goes.
    pub fn feed_of(&self, coll: &str, id: &str) -> rusqlite::Result<Option<Feed>> {
        let f = self
            .db
            .query_row("SELECT sealed, made, used, expires, mode, off FROM feeds WHERE coll = ? AND id = ?", params![coll, id], |r| {
                Ok((r.get::<_, Option<String>>(0)?, r.get::<_, i64>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, Option<i64>>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, Option<i64>>(5)?))
            })
            .optional()?;
        let Some((sealed, made, used, expires, mode, off)) = f else {
            return Ok(None);
        };
        if expires.is_some_and(|e| e != 0 && e <= self.clock.now()) {
            self.db.execute(
                "DELETE FROM feeds WHERE coll = ? AND id = ?",
                params![coll, id],
            )?;
            self.drop_card_copy(coll, id)?;
            return Ok(None);
        }
        let token = atrest::open_text(self.key(), sealed.as_deref().unwrap_or(""), "feed-token");
        Ok(Some(Feed {
            token,
            made,
            used,
            expires,
            write: mode.as_deref() == Some("write"),
            off: off.is_some_and(|o| o != 0),
        }))
    }

    /// What a link opens (`feed`), and when it was last used noted; `None` when it's off or has run out.
    pub fn feed(&self, token: &str) -> rusqlite::Result<Option<Opened>> {
        let h = b64u(&sha256(token.as_bytes()));
        let f = self
            .db
            .query_row(
                "SELECT coll, id, owner, expires, mode, off FROM feeds WHERE token = ?",
                params![h],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<i64>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, Option<i64>>(5)?,
                    ))
                },
            )
            .optional()?;
        let Some((coll, id, owner, expires, mode, off)) = f else {
            return Ok(None);
        };
        if off.is_some_and(|o| o != 0) || expires.is_some_and(|e| e != 0 && e <= self.clock.now()) {
            return Ok(None);
        }
        self.db.execute(
            "UPDATE feeds SET used = ? WHERE token = ?",
            params![self.clock.now(), h],
        )?;
        Ok(Some(Opened {
            coll,
            id,
            owner,
            write: mode.as_deref() == Some("write"),
        }))
    }

    /// Changes a link (`setFeed`): `Some` for each part to change.
    pub fn set_feed(
        &self,
        coll: &str,
        id: &str,
        write: Option<bool>,
        off: Option<bool>,
        expires: Option<Option<i64>>,
    ) -> rusqlite::Result<()> {
        if let Some(w) = write {
            self.db.execute(
                "UPDATE feeds SET mode = ? WHERE coll = ? AND id = ?",
                params![w.then_some("write"), coll, id],
            )?;
        }
        if let Some(o) = off {
            self.db.execute(
                "UPDATE feeds SET off = ? WHERE coll = ? AND id = ?",
                params![o.then_some(1), coll, id],
            )?;
        }
        if let Some(e) = expires {
            self.db.execute(
                "UPDATE feeds SET expires = ? WHERE coll = ? AND id = ?",
                params![e, coll, id],
            )?;
        }
        Ok(())
    }

    /// A card link's copy (0.36.3, K16) goes with its link.
    fn drop_card_copy(&self, coll: &str, id: &str) -> rusqlite::Result<()> {
        if crate::cardlinks::CARDS.contains(&coll) {
            self.db.execute(
                "DELETE FROM meta WHERE k = ?",
                params![crate::cardlinks::key(coll, id)],
            )?;
        }
        Ok(())
    }

    /// Takes a link away (`dropFeed`): whether there was one.
    pub fn drop_feed(&self, coll: &str, id: &str) -> rusqlite::Result<bool> {
        self.drop_card_copy(coll, id)?;
        Ok(self.db.execute(
            "DELETE FROM feeds WHERE coll = ? AND id = ?",
            params![coll, id],
        )? > 0)
    }

    /// May this person make links (`feedsAllowed`)? On unless an admin turned it off for them.
    pub fn feeds_allowed(&self, person: &str) -> rusqlite::Result<bool> {
        Ok(self
            .person(person)?
            .is_none_or(|p| p.feeds_off.is_none_or(|f| f == 0)))
    }
}

/// Plenty Calendar's repeats (Fossify's interval in seconds, limit as a time or a count) as an RRULE (`rruleOf`).
pub fn rrule_of(e: &Value) -> Option<String> {
    if let Some(r) = e.get("rrule").and_then(Value::as_str) {
        return Some(r.to_string());
    }
    let iv = e
        .get("repeatInterval")
        .filter(|v| !v.is_null())
        .map_or(0.0, crate::jsstr::js_number);
    if iv == 0.0 || iv.is_nan() {
        return None;
    }
    let day = 86_400.0;
    let (freq, n) = if iv % (365.0 * day) == 0.0 {
        ("YEARLY", iv / (365.0 * day))
    } else if iv % (30.0 * day) == 0.0 {
        ("MONTHLY", iv / (30.0 * day))
    } else if iv % (7.0 * day) == 0.0 {
        ("WEEKLY", iv / (7.0 * day))
    } else if iv % day == 0.0 {
        ("DAILY", iv / day)
    } else {
        return None;
    };
    let mut r = format!("FREQ={freq}");
    if n > 1.0 {
        r.push_str(&format!(";INTERVAL={}", crate::json::js_double(n)));
    }
    let lim = e
        .get("repeatLimit")
        .filter(|v| !v.is_null())
        .map_or(0.0, crate::jsstr::js_number);
    if lim > 0.0 {
        #[allow(clippy::cast_possible_truncation)]
        let t = jiff::Timestamp::from_millisecond((lim * 1000.0) as i64)
            .map(|t| t.strftime("%Y%m%dT%H%M%SZ").to_string())
            .unwrap_or_default();
        r.push_str(&format!(";UNTIL={t}"));
    } else if lim < 0.0 {
        r.push_str(&format!(";COUNT={}", crate::json::js_double(-lim)));
    }
    Some(r)
}

/// The address people outside the house use, for a link to work anywhere ("away"), else the home one (`publicBase`).
pub(crate) fn public_base(house: Option<&Value>) -> Option<String> {
    let a = crate::web::addresses(house);
    let away = a.get("away").and_then(Value::as_str);
    let pick = away.or_else(|| a.get("home").and_then(Value::as_str))?;
    let lower = pick.to_string();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Some(pick.trim_end_matches('/').to_string())
    } else {
        Some(format!(
            "{}://{pick}",
            if away.is_some() { "https" } else { "http" }
        ))
    }
}

/// The address public links start with (Plenty Bookmarks' RSS feed names it too).
pub fn base_of(house: Option<&Value>) -> Option<String> {
    public_base(house)
}

fn outside(house: Option<&Value>) -> bool {
    crate::web::addresses(house)
        .get("away")
        .is_some_and(|a| !a.is_null())
}

fn feed_out(house: Option<&Value>, token: &str) -> Value {
    let url = public_base(house).map(|b| format!("{b}/api/v1/feed/{token}.ics"));
    let webcal = url.as_ref().map(|u| {
        if let Some(r) = u.strip_prefix("https:") {
            format!("webcal:{r}")
        } else if let Some(r) = u.strip_prefix("http:") {
            format!("webcal:{r}")
        } else {
            u.clone()
        }
    });
    json!({ "token": token, "url": url, "webcal": webcal, "outside": outside(house) })
}

/// A calendar's view-only link: made by its owner (`feedOwner`).
fn feed_owner(s: &Store, person: &str, id: &str) -> Result<RecordRow, HttpError> {
    let r = s
        .get_record("calendars", id)?
        .filter(|r| !r.deleted)
        .ok_or_else(|| {
            HttpError::new(
                404,
                "not-found",
                "That calendar isn't on the server. Sync it first.",
            )
        })?;
    if !s.owns(person, &r.owner)? {
        return Err(HttpError::new(
            403,
            "not-owner",
            "Only whoever owns a calendar can make a link to it.",
        ));
    }
    Ok(r)
}

/// How long a new link works (`feedExpiry`): `None` never; `expiresDays` 1, 7, 30, 90 or 365.
fn feed_expiry(now: i64, days: Option<&Value>) -> Result<Option<i64>, HttpError> {
    match days {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(s)) if s.is_empty() => return Ok(None),
        Some(v) if v.as_f64() == Some(0.0) => return Ok(None),
        _ => {}
    }
    let n = days.map_or(f64::NAN, crate::jsstr::js_number);
    if !FEED_DAYS.contains(&n) {
        return Err(HttpError::new(
            400,
            "expiresDays",
            "Pick 1, 7, 30, 90 or 365 days, or never.",
        ));
    }
    #[allow(clippy::cast_possible_truncation)]
    Ok(Some(now + n as i64 * DAY))
}

/// Make (or renew) a calendar's link (`makeFeed`).
fn make_feed(
    s: &mut Store,
    house: Option<&Value>,
    person: &str,
    id: &str,
    body: &Value,
) -> Result<Value, HttpError> {
    let r = feed_owner(s, person, id)?;
    if r.owner != HOUSEHOLD && !s.feeds_allowed(person)? {
        return Err(HttpError::new(
            403,
            "share-links-off",
            "An admin has turned off sharing calendar links for you.",
        ));
    }
    let expires = feed_expiry(s.clock.now(), body.get("expiresDays"))?;
    let renew = body.get("renew").is_some_and(crate::web::truthy);
    if renew || (body.get("expiresDays").is_some() && s.feed_of("calendars", id)?.is_some()) {
        s.drop_feed("calendars", id)?;
    }
    let token = s.feed_for("calendars", id, &r.owner, expires)?;
    s.set_feed("calendars", id, None, Some(false), None)?;
    s.note(
        if renew { "feed-renewed" } else { "feed-made" },
        &json!({ "calendar": id, "by": person, "expires": expires }),
    )?;
    let mut out = feed_out(house, &token);
    crate::json::set(&mut out, "expires", json!(expires));
    Ok(out)
}

fn feed_now(s: &Store, house: Option<&Value>, id: &str) -> Result<Value, HttpError> {
    Ok(match s.feed_of("calendars", id)? {
        Some(f) if !f.off => {
            let mut out = feed_out(house, &f.token);
            crate::json::set(&mut out, "made", json!(f.made));
            crate::json::set(&mut out, "used", json!(f.used));
            crate::json::set(&mut out, "expires", json!(f.expires));
            out
        }
        _ => json!({ "token": null }),
    })
}

fn id_of(c: &Ctx, i: usize) -> String {
    c.m.get(i).cloned().unwrap_or_default()
}

/// `GET /api/v1/feeds/calendars/:id`.
pub fn phone_feed_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let person = c.device()?.person.clone();
    let s = c.app.store()?;
    let id = id_of(c, 0);
    feed_owner(&s, &person, &id)?;
    let house = s.house()?;
    Ok(Answer::Json(feed_now(&s, house.as_ref(), &id)?))
}

/// `POST /api/v1/feeds/calendars/:id`.
pub fn phone_feed_make(c: &mut Ctx) -> Result<Answer, HttpError> {
    let person = c.device()?.person.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    let house = s.house()?;
    Ok(Answer::Json(make_feed(
        &mut s,
        house.as_ref(),
        &person,
        &id_of(c, 0),
        &c.body,
    )?))
}

/// `DELETE /api/v1/feeds/calendars/:id`.
pub fn phone_feed_drop(c: &mut Ctx) -> Result<Answer, HttpError> {
    let person = c.device()?.person.clone();
    let s = c.app.store()?;
    let id = id_of(c, 0);
    feed_owner(&s, &person, &id)?;
    Ok(Answer::Json(
        json!({ "ok": s.drop_feed("calendars", &id)? }),
    ))
}

fn household_cal(s: &Store, id: &str) -> Result<RecordRow, HttpError> {
    s.get_record("calendars", id)?
        .filter(|r| !r.deleted && r.owner == HOUSEHOLD)
        .ok_or_else(|| {
            HttpError::new(
                404,
                "not-found",
                "That isn't one of the household's calendars.",
            )
        })
}

fn me_id(c: &Ctx) -> String {
    c.me.as_ref().map(|m| m.id.clone()).unwrap_or_default()
}

/// `GET /api/v1/web/feeds/calendars/:id`.
pub fn web_feed_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let id = id_of(c, 0);
    household_cal(&s, &id)?;
    let house = s.house()?;
    Ok(Answer::Json(feed_now(&s, house.as_ref(), &id)?))
}

/// `POST /api/v1/web/feeds/calendars/:id`.
pub fn web_feed_make(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let id = id_of(c, 0);
    household_cal(&s, &id)?;
    let house = s.house()?;
    Ok(Answer::Json(make_feed(
        &mut s,
        house.as_ref(),
        &me_id(c),
        &id,
        &c.body,
    )?))
}

/// `DELETE /api/v1/web/feeds/calendars/:id`.
pub fn web_feed_drop(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let id = id_of(c, 0);
    household_cal(&s, &id)?;
    s.note("feed-off", &json!({ "calendar": id, "by": me_id(c) }))?;
    Ok(Answer::Json(
        json!({ "ok": s.drop_feed("calendars", &id)? }),
    ))
}

/// The events of a calendar put there by someone who may (its owner, or someone who can change it).
fn calendar_events(s: &Store, cal: &RecordRow) -> Result<Vec<(RecordRow, Value)>, HttpError> {
    let mut out = Vec::new();
    for (e, d) in s.all_live("events")? {
        if d.get("calendar").and_then(Value::as_str) != Some(cal.id.as_str()) {
            continue;
        }
        if !(e.owner == cal.owner || s.can_edit(&e.owner, &cal.owner, &cal.share)?) {
            continue;
        }
        if parent_ref("events", Some(&d)).map(|p| p.1).as_deref() != Some(cal.id.as_str()) {
            continue;
        }
        out.push((e, d));
    }
    Ok(out)
}

/// `GET /api/v1/feed/:token.ics`: anyone with the link can see the calendar (only see), in any calendar app.
pub fn feed_ics(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let gone = || HttpError::new(404, "not-found", "This calendar link has been turned off.");
    let f = s.feed(&id_of(c, 0))?.ok_or_else(gone)?;
    let cal = s
        .get_record(&f.coll, &f.id)?
        .filter(|r| !r.deleted)
        .ok_or_else(gone)?;
    if f.owner != HOUSEHOLD && !s.feeds_allowed(&f.owner)? {
        return Err(gone());
    }
    let name = s
        .read_data(&cal)
        .and_then(|d| {
            d.get("name")
                .filter(|n| !n.is_null())
                .map(|n| js_string(Some(n)))
        })
        .unwrap_or_else(|| "Calendar".into());
    let rows: Vec<crate::download::Row> = calendar_events(&s, &cal)?
        .into_iter()
        .filter(|(_, d)| d.get("calendar").and_then(Value::as_str) == Some(f.id.as_str()))
        .map(|(e, d)| {
            let mut data = d.clone();
            crate::json::set(
                &mut data,
                "rrule",
                rrule_of(&d).map_or(Value::Null, Value::String),
            );
            crate::download::Row {
                id: e.id,
                owner: e.owner,
                share: e.share,
                data,
            }
        })
        .collect();
    let made = crate::download::ics(&rows, Some(&name));
    Ok(Answer::File {
        bytes: made.bytes,
        content_type: "text/calendar; charset=utf-8".into(),
        name: None,
    })
}

// ---------------------------------------------------------------- 0.21.0: public links

fn app_key(coll: &str) -> &str {
    match coll {
        "calendars" => "calendar",
        "contacts" | "mycard" => "talk",
        _ => coll,
    }
}

/// What a record is to a link (`problemOf`): `None` when it may have one.
fn problem_of(coll: &str, d: Option<&Value>) -> Option<&'static str> {
    let Some(d) = d.filter(|_| LINKABLE.contains(&coll)) else {
        return Some("not-found");
    };
    let kind = d.get("kind").and_then(Value::as_str);
    if coll == "bookmarks" {
        return crate::bookmarks::public_problem("", d);
    }
    if coll == "contacts" && kind == Some("group") {
        return Some("not-found");
    }
    if coll == "todo" && kind != Some("list") {
        return Some("not-found");
    }
    if coll == "notes" && (kind == Some("folder") || kind == Some("template")) {
        return Some("not-found");
    }
    if coll == "notes" && d.get("locked").is_some_and(crate::web::truthy) {
        return Some("locked");
    }
    None
}

/// A calendar that comes from somewhere else (a link, Home Assistant) can't be changed through a link (`fixed`).
fn fixed(coll: &str, d: &Value) -> bool {
    coll == "calendars" && matches!(d.get("kind").and_then(Value::as_str), Some("link" | "ha"))
}

struct Open {
    f: Opened,
    r: RecordRow,
    d: Value,
    write: bool,
}

/// The thing a token opens, or 404, the same whether it never was, is off, or has ended (`openLink`).
fn open_link(s: &Store, token: &str) -> Result<Open, HttpError> {
    let gone = || {
        HttpError::new(
            404,
            "gone",
            "This link has been turned off, or has run out.",
        )
    };
    if token.len() != 32
        || !token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(gone());
    }
    let f = s.feed(token)?.ok_or_else(gone)?;
    let r = s
        .get_record(&f.coll, &f.id)?
        .filter(|r| !r.deleted)
        .ok_or_else(gone)?;
    let house = s.house()?;
    if !crate::apps::is_on(house.as_ref(), app_key(&f.coll))
        || (f.owner != HOUSEHOLD && !s.feeds_allowed(&f.owner)?)
    {
        return Err(gone());
    }
    let d = s.read_data(&r);
    if problem_of(&f.coll, d.as_ref()).is_some() {
        return Err(gone());
    }
    let d = d.unwrap_or(Value::Null);
    let write = f.write && !fixed(&f.coll, &d);
    Ok(Open { f, r, d, write })
}

/// What's in a calendar or list, put there by someone who may (`inside`).
fn inside(s: &Store, coll: &str, r: &RecordRow) -> Result<Vec<(RecordRow, Value)>, HttpError> {
    let cc = if coll == "calendars" {
        "events"
    } else {
        "todo"
    };
    let mut out = Vec::new();
    for (x, d) in s.all_live(cc)? {
        if x.id == r.id
            || parent_ref(cc, Some(&d)).map(|p| p.1).as_deref() != Some(r.id.as_str())
            || d.get("kind").and_then(Value::as_str) == Some("list")
        {
            continue;
        }
        if x.owner == r.owner || s.can_edit(&x.owner, &r.owner, &r.share)? {
            out.push((x, d));
        }
    }
    Ok(out)
}

fn text_cut(v: Option<&Value>, n: usize) -> String {
    js_slice(&js_string(v), n)
}

/// A calendar's events between two times, ready to draw (`eventsOf`).
fn events_of(
    s: &Store,
    r: &RecordRow,
    from: f64,
    to: f64,
    label: Option<(&str, &str)>,
) -> Result<Vec<Value>, HttpError> {
    let mut out: Vec<(f64, Value)> = Vec::new();
    for (e, d) in inside(s, "calendars", r)? {
        let rrule = rrule_of(&d);
        let mut with = d.clone();
        crate::json::set(
            &mut with,
            "rrule",
            rrule.clone().map_or(Value::Null, Value::String),
        );
        for (start, end) in crate::repeat::occurrences(&with, from, to) {
            let mut v = json!({
                "id": e.id, "title": text_cut(d.get("title"), 300), "start": start, "end": end, "allDay": d.get("allDay").is_some_and(crate::web::truthy),
                "repeats": rrule.is_some(), "location": text_cut(d.get("location"), 300), "notes": text_cut(d.get("notes"), 5000),
            });
            if let Some((cal, color)) = label {
                crate::json::set(&mut v, "calendar", json!(cal));
                crate::json::set(&mut v, "color", json!(color));
            }
            out.push((start, crate::json::js_numbers(v)));
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    Ok(out.into_iter().take(3000).map(|x| x.1).collect())
}

/// Up to 100 days asked for (`windowOf`).
fn window_of(from: Option<&str>, to: Option<&str>) -> Result<(f64, f64), HttpError> {
    let n = |v: Option<&str>| {
        v.map_or(0.0, |x| {
            crate::jsstr::js_number(&Value::String(x.to_string()))
        })
    };
    // (`Number(null)` is 0: a missing one reads as 0, as in Node)
    let (a, b) = (n(from), n(to));
    if !a.is_finite() || !b.is_finite() || b <= a || b - a > 100.0 * 86_400_000.0 {
        return Err(HttpError::new(400, "when", "Ask for up to 100 days."));
    }
    Ok((a, b))
}

fn color_or_green(v: Option<&Value>) -> String {
    v.and_then(Value::as_str)
        .filter(|c| {
            c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
        })
        .unwrap_or("#16804A")
        .to_string()
}

/// 0.30: the household's name goes with what's shared ("A calendar shared by The Testers"), and nothing else of theirs.
fn read(s: &Store, token: &str, from: Option<&str>, to: Option<&str>) -> Result<Value, HttpError> {
    let mut out = read_thing(s, token, from, to)?;
    let house = s
        .house()?
        .and_then(|h| h.get("name").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| "Home".into());
    if let Some(o) = out.as_object_mut() {
        o.insert("house".into(), json!(js_slice(&house, 200)));
    }
    Ok(out)
}

fn read_thing(
    s: &Store,
    token: &str,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<Value, HttpError> {
    if crate::sheet::is_link(s, token)? {
        return crate::sheet::public_view(s);
    }
    let o = open_link(s, token)?;
    let d = &o.d;
    if crate::cardlinks::CARDS.contains(&o.f.coll.as_str()) {
        return crate::cardlinks::public_view(s, &o.r);
    }
    if o.f.coll == "bookmarks" {
        return crate::bookmarks::public_view(s, &o.r, d);
    }
    if o.f.coll == "notes" {
        let title = d
            .get("title")
            .filter(|t| crate::web::truthy(t))
            .map(|t| js_string(Some(t)));
        let from_path = || {
            let p = d
                .get("path")
                .filter(|p| !p.is_null())
                .map(|p| js_string(Some(p)))?;
            let last = p.rsplit('/').next().unwrap_or("").to_string();
            let cut = if last.len() >= 3
                && last
                    .get(last.len() - 3..)
                    .is_some_and(|e| e.eq_ignore_ascii_case(".md"))
            {
                last.get(..last.len() - 3).unwrap_or("").to_string()
            } else {
                last
            };
            Some(cut).filter(|c| !c.is_empty())
        };
        let name = title.or_else(from_path).unwrap_or_else(|| "Note".into());
        return Ok(
            json!({ "kind": "note", "name": js_slice(&name, 200), "text": js_string(d.get("text")), "rev": o.r.rev, "write": o.write }),
        );
    }
    if o.f.coll == "todo" {
        let mut items = inside(s, "todo", &o.r)?;
        items.sort_by(|a, b| {
            let n = |d: &Value| {
                d.get("order")
                    .filter(|v| !v.is_null())
                    .map_or(0.0, crate::jsstr::js_number)
            };
            n(&a.1)
                .partial_cmp(&n(&b.1))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let items: Vec<Value> = items
            .into_iter()
            .take(2000)
            .map(|(x, d)| json!({ "id": x.id, "title": text_cut(d.get("title"), 500), "done": d.get("done").is_some_and(crate::web::truthy), "notes": text_cut(d.get("notes"), 2000) }))
            .collect();
        let name = d
            .get("name")
            .filter(|v| !v.is_null())
            .map_or_else(|| "List".into(), |v| js_string(Some(v)));
        return Ok(
            json!({ "kind": "list", "name": js_slice(&name, 200), "write": o.write, "items": items }),
        );
    }
    let (a, b) = window_of(from, to)?;
    let name = d
        .get("name")
        .filter(|v| !v.is_null())
        .map_or_else(|| "Calendar".into(), |v| js_string(Some(v)));
    Ok(
        json!({ "kind": "calendar", "name": js_slice(&name, 200), "color": color_or_green(d.get("color")), "write": o.write, "events": events_of(s, &o.r, a, b, None)? }),
    )
}

/// A line of words: control characters as spaces, spaces run together, trimmed, and not too long (`line`).
fn line(v: Option<&Value>, max: usize, what: &str) -> Result<String, HttpError> {
    let raw: String = js_string(v)
        .chars()
        .map(|c| {
            if (c as u32) < 0x20 || c == '\u{7f}' || c == '\u{2028}' || c == '\u{2029}' {
                ' '
            } else {
                c
            }
        })
        .collect();
    let s = crate::jsstr::collapse(&raw);
    if s.is_empty() {
        return Err(HttpError::new(400, "title", format!("Type {what}.")));
    }
    if js_len(&s) > max {
        return Err(HttpError::new(
            400,
            "title",
            format!("Keep {what} under {max} characters."),
        ));
    }
    Ok(s)
}

/// Text that may have lines, not too long, control characters other than tab and line breaks gone (`block`).
fn block(v: Option<&Value>, max: usize) -> Result<String, HttpError> {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => js_string(Some(x)),
    };
    if js_len(&s) > max {
        return Err(HttpError::new(413, "text", "That is too long."));
    }
    Ok(s.chars()
        .filter(|c| !matches!(*c as u32, 0..=8 | 0x0b | 0x0c | 0x0e..=0x1f | 0x7f))
        .collect())
}

fn null_if_empty(s: String) -> Value {
    if s.is_empty() {
        Value::Null
    } else {
        Value::String(s)
    }
}

/// A change through a link or by an admin on the web page (`apply`).
fn apply(
    s: &mut Store,
    coll: &str,
    r: &RecordRow,
    d: &Value,
    body: &Value,
    by: &str,
) -> Result<Value, HttpError> {
    let op = body.get("op").and_then(Value::as_str).unwrap_or("");
    let noted = |s: &mut Store| -> Result<(), HttpError> {
        if by == "public" {
            s.note(
                "public-change",
                &json!({ "coll": coll, "id": r.id, "op": js_string(body.get("op")) }),
            )?;
        }
        Ok(())
    };
    if coll == "notes" {
        if op != "save" {
            return Err(HttpError::new(400, "op", "That can't be done here."));
        }
        #[allow(clippy::cast_precision_loss)]
        if body.get("rev").map_or(f64::NAN, crate::jsstr::js_number) != r.rev as f64 {
            return Err(HttpError::new(409, "changed", "Someone else changed this note while you were writing. Copy what you wrote, then load theirs."));
        }
        let mut data = d.clone();
        crate::json::set(&mut data, "text", json!(block(body.get("text"), 200_000)?));
        s.put_record(
            "notes",
            &r.id,
            &r.owner,
            &r.share,
            false,
            Some(&data),
            Some(by),
            true,
            None,
        )?;
        noted(s)?;
        let rev = s.get_record("notes", &r.id)?.map_or(0, |x| x.rev);
        return Ok(json!({ "ok": true, "rev": rev }));
    }
    let cc = if coll == "calendars" {
        "events"
    } else {
        "todo"
    };
    let all = inside(s, coll, r)?;
    let want = js_string(body.get("id"));
    let mine = || {
        all.iter()
            .find(|(x, _)| x.id == want)
            .cloned()
            .ok_or_else(|| HttpError::new(404, "not-found", "That was already removed."))
    };
    let repeats = || {
        HttpError::new(
            409,
            "repeats",
            "Repeating events can only be changed in Plenty Calendar.",
        )
    };
    if op == "remove" {
        let (x, xd) = mine()?;
        if cc == "events" && rrule_of(&xd).is_some() {
            return Err(repeats());
        }
        s.put_record(
            cc,
            &x.id,
            &x.owner,
            &r.share,
            true,
            None,
            Some(by),
            true,
            None,
        )?;
        noted(s)?;
        return Ok(json!({ "ok": true }));
    }
    let old = if op == "set" { Some(mine()?) } else { None };
    if old.is_none() && op != "add" {
        return Err(HttpError::new(400, "op", "That can't be done here."));
    }
    if old.is_none() && all.len() >= 2000 {
        let word = match coll {
            "calendars" => "calendar",
            "notes" => "note",
            _ => "list",
        };
        return Err(HttpError::new(409, "full", format!("This {word} is full.")));
    }
    let data = if cc == "todo" {
        let mut data = match &old {
            Some((_, od)) => od.clone(),
            None => {
                let top = all
                    .iter()
                    .map(|(_, x)| x.get("order").map_or(f64::NAN, crate::jsstr::js_number))
                    .map(|n| if n.is_nan() { 0.0 } else { n })
                    .fold(0.0, f64::max);
                let mut fresh = json!({ "listId": r.id, "title": "", "done": false, "due": null, "notes": null, "order": top + 1.0 });
                // a list with no name: "list" left out, as JavaScript leaves out undefined
                if let Some(n) = d.get("name") {
                    fresh = crate::json::with_first("list", n.clone(), &fresh);
                }
                crate::json::js_numbers(fresh)
            }
        };
        if old.is_none() || body.get("title").is_some_and(|t| !t.is_null()) {
            crate::json::set(
                &mut data,
                "title",
                json!(line(body.get("title"), 300, "what to do")?),
            );
        }
        if body.get("done").is_some_and(|t| !t.is_null()) {
            crate::json::set(
                &mut data,
                "done",
                json!(body.get("done") == Some(&Value::Bool(true))),
            );
        }
        data
    } else {
        if old.as_ref().is_some_and(|(_, od)| rrule_of(od).is_some()) {
            return Err(repeats());
        }
        let start = body.get("start").map_or(f64::NAN, crate::jsstr::js_number);
        let end = body
            .get("end")
            .filter(|v| !v.is_null())
            .or_else(|| body.get("start"))
            .map_or(f64::NAN, crate::jsstr::js_number);
        let all_day = body.get("allDay") == Some(&Value::Bool(true));
        let whole = |n: f64| n.is_finite() && n.fract() == 0.0;
        if !whole(start)
            || !whole(end)
            || start.abs() > 4e12
            || end < start
            || end - start > 60.0 * 86_400_000.0
        {
            return Err(HttpError::new(
                400,
                "start",
                "Check the times: it ends before it starts, or it is too long.",
            ));
        }
        if all_day && (start % 86_400_000.0 != 0.0 || end % 86_400_000.0 != 0.0) {
            return Err(HttpError::new(400, "start", "Pick a day."));
        }
        let mut data = match &old {
            Some((_, od)) => od.clone(),
            None => json!({ "calendar": r.id, "tz": null }),
        };
        crate::json::set(
            &mut data,
            "title",
            json!(line(body.get("title"), 200, "a name for it")?),
        );
        crate::json::set(&mut data, "start", json!(start));
        crate::json::set(&mut data, "end", json!(end));
        crate::json::set(&mut data, "allDay", json!(all_day));
        crate::json::set(
            &mut data,
            "location",
            null_if_empty(block(body.get("location"), 300)?),
        );
        crate::json::set(
            &mut data,
            "notes",
            null_if_empty(block(body.get("notes"), 5000)?),
        );
        if all_day {
            crate::json::set(&mut data, "tz", Value::Null);
        }
        crate::json::js_numbers(data)
    };
    let (id, owner) = match &old {
        Some((x, _)) => (x.id.clone(), x.owner.clone()),
        None => (
            format!("pub_{}", b64u(&plenty_crypto::keys::random_bytes(12))),
            r.owner.clone(),
        ),
    };
    s.put_record(
        cc,
        &id,
        &owner,
        &r.share,
        false,
        Some(&data),
        Some(by),
        true,
        None,
    )?;
    noted(s)?;
    Ok(json!({ "ok": true, "id": id }))
}

/// The output for a record's public link (`linkOut`).
fn link_out(s: &Store, coll: &str, id: &str) -> Result<Value, HttpError> {
    let Some(f) = s.feed_of(coll, id)? else {
        return Ok(json!({ "link": null }));
    };
    let house = s.house()?;
    let b = public_base(house.as_ref());
    let url = b.as_ref().map(|b| format!("{b}/link#{}", f.token));
    let subscribe = b.as_ref().and_then(|b| match coll {
        "calendars" => Some(format!("{b}/api/v1/feed/{}.ics", f.token)),
        "bookmarks" => Some(format!("{b}/api/v1/feed/{}.rss", f.token)),
        _ => None,
    });
    Ok(
        json!({ "link": { "url": url, "subscribe": subscribe, "mode": if f.write { "write" } else { "read" }, "on": !f.off, "made": f.made, "used": f.used, "expires": f.expires, "outside": outside(house.as_ref()) } }),
    )
}

/// A record its owner may give a link (`linkable`).
fn linkable(
    s: &Store,
    coll: &str,
    id: &str,
    person: &str,
) -> Result<(RecordRow, Value), HttpError> {
    let r = if LINKABLE.contains(&coll) {
        s.get_record(coll, id)?
    } else {
        None
    };
    // 0.36.3 (K16): a card the phone hasn't sent yet says so, so the app can say exactly that
    if crate::cardlinks::CARDS.contains(&coll) && r.is_none() {
        return Err(HttpError::new(
            404,
            "not-synced",
            "That card isn't on the server yet. Let it sync, then try again.",
        ));
    }
    let d = r
        .as_ref()
        .filter(|r| !r.deleted)
        .and_then(|r| s.read_data(r));
    match problem_of(coll, d.as_ref()) {
        Some("locked") if coll == "bookmarks" => {
            return Err(HttpError::new(
                409,
                "locked",
                "That folder is locked, so it can't have a public link.",
            ))
        }
        Some("locked") => {
            return Err(HttpError::new(
                409,
                "locked",
                "That note is locked, so it can't have a public link.",
            ))
        }
        Some(_) => {
            return Err(HttpError::new(
                404,
                "not-found",
                "That isn't on this server, or can't have a public link.",
            ))
        }
        None => {}
    }
    let (Some(r), Some(d)) = (r, d) else {
        return Err(crate::error::server_error());
    };
    if !s.owns(person, &r.owner)? {
        return Err(HttpError::new(
            403,
            "not-owner",
            "Only whoever owns that can give it a public link.",
        ));
    }
    if r.owner != HOUSEHOLD && !s.feeds_allowed(person)? {
        return Err(HttpError::new(
            403,
            "share-links-off",
            "An admin has turned off sharing links for you.",
        ));
    }
    Ok((r, d))
}

/// Make a link, or change it (`putLink`): `{ on, mode: read|write, expiresDays, renew }`.
fn put_link(
    s: &mut Store,
    coll: &str,
    id: &str,
    person: &str,
    body: &Value,
) -> Result<Value, HttpError> {
    let (r, d) = linkable(s, coll, id, person)?;
    if crate::cardlinks::CARDS.contains(&coll) {
        crate::cardlinks::put(s, &r, &d, person, body)?;
        return link_out(s, coll, id);
    }
    let mode = match body.get("mode") {
        None => None,
        Some(Value::String(m)) if m == "write" => Some(true),
        Some(Value::String(m)) if m == "read" => Some(false),
        Some(_) => {
            return Err(HttpError::new(
                400,
                "mode",
                "Pick read only, or read and write.",
            ))
        }
    };
    if mode == Some(true) && coll == "bookmarks" {
        return Err(HttpError::new(
            409,
            "mode",
            "A folder's public link is for reading only.",
        ));
    }
    if mode == Some(true) && fixed(coll, &d) {
        return Err(HttpError::new(
            409,
            "mode",
            "That calendar comes from somewhere else, so its link can only be for reading.",
        ));
    }
    let expires = match body.get("expiresDays") {
        None => None,
        v => Some(feed_expiry(s.clock.now(), v)?),
    };
    let renew = body.get("renew") == Some(&Value::Bool(true));
    let had = s.feed_of(coll, id)?;
    if renew && had.is_some() {
        s.drop_feed(coll, id)?;
    }
    let keep_expiry = if body.get("renew").is_some_and(crate::web::truthy) {
        had.as_ref().and_then(|h| h.expires)
    } else {
        None
    };
    // (`expires ?? (renew ? had.expires : null)`: "never" asked for with a renew keeps the end it had)
    s.feed_for(coll, id, &r.owner, expires.flatten().or(keep_expiry))?;
    let write = mode
        .or_else(|| had.as_ref().map(|h| h.write))
        .unwrap_or(false);
    let off = match body.get("on") {
        None => had
            .as_ref()
            .is_some_and(|h| !body.get("renew").is_some_and(crate::web::truthy) && h.off),
        Some(on) => !crate::web::truthy(on),
    };
    s.set_feed(coll, id, Some(write), Some(off), expires)?;
    let now = s.feed_of(coll, id)?;
    let (m, on) = now.as_ref().map_or(("read", false), |f| {
        (if f.write { "write" } else { "read" }, !f.off)
    });
    s.note(
        if had.is_some() && !renew {
            "public-link-changed"
        } else {
            "public-link-made"
        },
        &json!({ "coll": coll, "id": id, "by": person, "mode": m, "on": on }),
    )?;
    link_out(s, coll, id)
}

/// `GET /api/v1/web/public/:coll/:id`.
pub fn web_link_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let (coll, id) = (id_of(c, 0), id_of(c, 1));
    linkable(&s, &coll, &id, &me_id(c))?;
    Ok(Answer::Json(link_out(&s, &coll, &id)?))
}

/// `PUT /api/v1/web/public/:coll/:id`.
pub fn web_link_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    Ok(Answer::Json(put_link(
        &mut s,
        &id_of(c, 0),
        &id_of(c, 1),
        &me_id(c),
        &c.body,
    )?))
}

/// `DELETE /api/v1/web/public/:coll/:id`: any admin may turn off any link.
pub fn web_link_drop(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let (coll, id) = (id_of(c, 0), id_of(c, 1));
    s.note(
        "public-link-off",
        &json!({ "coll": coll, "id": id, "by": me_id(c) }),
    )?;
    Ok(Answer::Json(json!({ "ok": s.drop_feed(&coll, &id)? })))
}

/// `GET /api/v1/public-links/:coll/:id`.
pub fn phone_link_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let person = c.device()?.person.clone();
    let s = c.app.store()?;
    let (coll, id) = (id_of(c, 0), id_of(c, 1));
    linkable(&s, &coll, &id, &person)?;
    Ok(Answer::Json(link_out(&s, &coll, &id)?))
}

/// `PUT /api/v1/public-links/:coll/:id`.
pub fn phone_link_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let person = c.device()?.person.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    Ok(Answer::Json(put_link(
        &mut s,
        &id_of(c, 0),
        &id_of(c, 1),
        &person,
        &c.body,
    )?))
}

/// `DELETE /api/v1/public-links/:coll/:id`.
pub fn phone_link_drop(c: &mut Ctx) -> Result<Answer, HttpError> {
    let person = c.device()?.person.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    let (coll, id) = (id_of(c, 0), id_of(c, 1));
    linkable(&s, &coll, &id, &person)?;
    s.note(
        "public-link-off",
        &json!({ "coll": coll, "id": id, "by": person }),
    )?;
    Ok(Answer::Json(json!({ "ok": s.drop_feed(&coll, &id)? })))
}

impl App {
    /// Wrong tokens, reading and changing are each limited by address; changing by link too (`limit`).
    fn limit(&self, what: &str, who: &str, max: u32, ms: i64) -> Result<(), HttpError> {
        let k = format!("{what}\n{who}");
        let t = self.clock.now();
        let mut hits = self.hits.lock().map_err(|_| crate::error::server_error())?;
        match hits.get_mut(&k) {
            Some(h) if t - h.1 <= ms => {
                h.0 += 1;
                if h.0 > max {
                    return Err(HttpError::new(
                        429,
                        "slow",
                        "Too many requests. Wait a few minutes and try again.",
                    ));
                }
            }
            _ => {
                hits.insert(k, (1, t));
            }
        }
        if hits.len() > 20_000 {
            hits.retain(|_, v| t - v.1 <= 3_600_000);
        }
        Ok(())
    }

    /// The link a request carries, checked (`tokenOf`).
    fn token_of(&self, c: &Ctx, s: &Store) -> Result<String, HttpError> {
        self.limit("public", &c.ip, 240, 600_000)?;
        let t = c.header("x-plenty-link").unwrap_or_default();
        let bad = self
            .hits
            .lock()
            .ok()
            .and_then(|h| h.get(&format!("public-bad\n{}", c.ip)).copied());
        if bad.is_some_and(|b| b.0 > 20 && self.clock.now() - b.1 < 600_000) {
            return Err(HttpError::new(
                429,
                "slow",
                "Too many wrong links. Wait a few minutes and try again.",
            ));
        }
        // the emergency sheet's link (0.36.3, K15) is kept by the sheet, not in feeds
        if crate::sheet::is_link(s, &t)? {
            return Ok(t);
        }
        if let Err(e) = open_link(s, &t) {
            self.limit("public-bad", &c.ip, 1000, 600_000)?;
            return Err(e);
        }
        Ok(t)
    }
}

/// `GET /api/v1/public`: what anyone with a link reaches.
pub fn public_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let t = app.token_of(c, &s)?;
    Ok(Answer::Json(read(&s, &t, c.q("from"), c.q("to"))?))
}

/// `POST /api/v1/public`: a change through a link that may change.
pub fn public_post(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let house = s.house()?;
    crate::web::same_origin(c, house.as_ref())?;
    let t = app.token_of(c, &s)?;
    app.limit("public-write", &c.ip, 60, 600_000)?;
    app.limit(
        "public-write-link",
        &b64u(&sha256(t.as_bytes())),
        200,
        3_600_000,
    )?;
    if c.body.get("op").and_then(Value::as_str) != Some("remove") {
        app.disk_room(&s.dir, 0)?;
    }
    let o = open_link(&s, &t)?;
    if !o.write {
        return Err(HttpError::new(
            403,
            "read-only",
            "This link is for reading only.",
        ));
    }
    Ok(Answer::Json(apply(
        &mut s, &o.f.coll, &o.r, &o.d, &c.body, "public",
    )?))
}

/// `GET /api/v1/web/calendar?from&to`: the shared calendars' events for the month view. Never a private calendar's.
pub fn web_calendar(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let (from, to) = window_of(c.q("from"), c.q("to"))?;
    let mut all: Vec<Value> = Vec::new();
    for (cal, d) in s.all_live("calendars")? {
        if !crate::webitems::shown(&s, "calendars", &cal, Some(&d))? {
            continue;
        }
        let name = text_cut(d.get("name"), 120);
        let color = color_or_green(d.get("color"));
        all.extend(events_of(&s, &cal, from, to, Some((&name, &color)))?);
    }
    all.sort_by(|a, b| {
        let n = |v: &Value| v.get("start").and_then(Value::as_f64).unwrap_or(0.0);
        n(a).partial_cmp(&n(b)).unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(Answer::Json(json!({ "events": all })))
}

/// `POST /api/v1/web/inside/:coll/:id`: an admin changes an event or to-do in one of the household's own.
pub fn web_inside(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let (coll, id) = (id_of(c, 0), id_of(c, 1));
    let r = crate::webitems::item_of(&s, &coll, &id)?;
    let d = s.read_data(&r);
    if problem_of(&coll, d.as_ref()).is_some() {
        return Err(HttpError::new(
            404,
            "not-found",
            "That isn't a calendar or a list.",
        ));
    }
    let d = d.unwrap_or(Value::Null);
    if fixed(&coll, &d) {
        return Err(HttpError::new(
            409,
            "mode",
            "That calendar comes from somewhere else, so it can only be changed there.",
        ));
    }
    Ok(Answer::Json(apply(&mut s, &coll, &r, &d, &c.body, "web")?))
}
