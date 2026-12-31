//! Sync (`src/api.mjs`, `GET` and `POST /api/v1/sync`): what a phone pulls, and what it sends, each change checked
//! as the Node server checks it, in the same order, with the same answers.

use crate::api::{Answer, Ctx};
use crate::budget::{budget_app_id, budget_key, budget_problem, is_budget_id};
use crate::error::HttpError;
use crate::join::COLLECTIONS;
use crate::records::{cascade, keep_if_left_out, parent_ref, HOUSEHOLD};
use crate::store::Store;
use plenty_model::ids::{may_make_id, Maker};
use plenty_model::share::{Kind, Share};
use serde_json::{json, Map, Value};

const RECORD_MAX: usize = 2 * 1024 * 1024;
const NOTE_MAX: usize = 6 * 1024 * 1024;
const BIG_RECORDS: [&str; 2] = ["notes", "recordings"];
const PRIVATE_ONLY: [&str; 10] = [
    "weather",
    "mailsettings",
    "budget",
    "pricetracker",
    "settings",
    "shifts",
    "health",
    "cycle",
    "scam-reports",
    "talk-extras",
];

/// One phone's last sync, for hello's `you.apps[]` (feature `sync-report`, 0.35.3; Plenty Core's
/// `client::app_reports`): the records in its last fetch (every page of it), in its last send, and how many of those
/// the server refused. Kept until the server restarts; a phone not heard since shows only when it last synced.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Report {
    /// Records in the last fetch.
    pub got: i64,
    /// Records in the last send.
    pub sent: i64,
    /// Of those, refused.
    pub refused: i64,
    /// Where the last page ended, and whether more followed (the next page of the same fetch adds to `got`).
    until: i64,
    more: bool,
}

impl Report {
    /// A fetch's page of `n` records from `since`, ending at `until` with `more` to come or not.
    pub fn fetched(&mut self, since: i64, n: i64, until: i64, more: bool) {
        self.got = if self.more && since == self.until {
            self.got + n
        } else {
            n
        };
        self.until = until;
        self.more = more;
    }

    /// A send of `sent` changes, `refused` of them refused.
    pub fn sent(&mut self, sent: i64, refused: i64) {
        self.sent = sent;
        self.refused = refused;
    }
}

fn is_collection(c: &str) -> bool {
    COLLECTIONS.contains(&c)
}

fn is_record_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'))
}

fn reserved(id: &str) -> bool {
    matches!(id, "__proto__" | "constructor" | "prototype")
}

/// A record's data as this person may have it (`dataFor`): a calendar link's address only for admins and its owner,
/// where a recording was made only for its owner.
pub fn data_for(person: &str, coll: &str, owner: &str, data: Value, admin: bool) -> Value {
    let Value::Object(mut m) = data else {
        return data;
    };
    if coll == "calendars"
        && m.get("kind").and_then(Value::as_str) == Some("link")
        && m.contains_key("url")
        && !admin
        && owner != person
    {
        m.shift_remove("url");
    }
    if coll == "recordings" && m.contains_key("place") && owner != person {
        m.shift_remove("place");
    }
    Value::Object(m)
}

/// Whether `data_for` leaves anything out for this person.
fn data_for_changes(person: &str, coll: &str, owner: &str, data: &Value, admin: bool) -> bool {
    (coll == "calendars"
        && data.get("kind").and_then(Value::as_str) == Some("link")
        && data.get("url").is_some()
        && !admin
        && owner != person)
        || (coll == "recordings" && data.get("place").is_some() && owner != person)
}

/// `GET /api/v1/sync?c=…&since=…&limit=…`.
pub fn get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let colls: Vec<String> = c
        .q("c")
        .unwrap_or("")
        .split(',')
        .filter(|x| !x.is_empty())
        .map(str::to_string)
        .collect();
    if colls.is_empty() {
        return Err(HttpError::new(
            400,
            "collections",
            "Ask for at least one known collection.",
        ));
    }
    if !colls.iter().all(|x| is_collection(x)) {
        return Err(HttpError::new(400, "unknown-collection", "This server doesn't have one of those collections. Update it, and the app tries again later."));
    }
    let since = js_number(c.q("since").unwrap_or("0"));
    if !since.is_some_and(|f| f.fract() == 0.0 && f >= 0.0) {
        return Err(HttpError::new(
            400,
            "since",
            "since must be a whole number.",
        ));
    }
    #[allow(clippy::cast_possible_truncation)]
    let since = since.unwrap_or(0.0) as i64;
    let limit = js_number(c.q("limit").unwrap_or("500"))
        .filter(|f| *f != 0.0)
        .unwrap_or(500.0)
        .clamp(1.0, 2000.0);
    #[allow(clippy::cast_possible_truncation)]
    let limit = limit.trunc() as i64;
    // 0.35.5: `kept=1`, the phone understands a delete made from Plenty Connect only (`gone: "kept"`); `totals=1`,
    // it wants how many are coming, for "N of M"
    let kept = c.q("kept") == Some("1");
    let want_totals = c.q("totals") == Some("1");
    let s = app.store()?;
    let mut out = s.changes_with(&dev.person, &colls, since, limit, kept)?;
    if want_totals {
        let (totals, total) = s.totals(&dev.person, &colls, since, kept)?;
        crate::json::set(&mut out, "totals", Value::Object(totals));
        crate::json::set(&mut out, "total", json!(total));
    }
    let admin = s.is_admin(&dev.person)?;
    if let Some(list) = out.get_mut("changes").and_then(Value::as_array_mut) {
        for ch in list.iter_mut() {
            let coll = ch
                .get("c")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let owner = ch
                .get("owner")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if let Some(d) = ch.get_mut("data") {
                if !d.is_null() {
                    let taken = std::mem::take(d);
                    *d = data_for(&dev.person, &coll, &owner, taken, admin);
                }
            }
            if coll == "budget" {
                let id = ch
                    .get("id")
                    .and_then(Value::as_str)
                    .map(budget_app_id)
                    .unwrap_or_default();
                crate::json::set(ch, "id", Value::String(id));
            }
        }
    }
    s.touch_device(&dev.id, None, None, None, Some(app.clock.now()), None)?;
    s.note_colls(&dev.id, &colls)?;
    if let Ok(mut reports) = app.reports.lock() {
        let n = out
            .get("changes")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        let until = out.get("until").and_then(Value::as_i64).unwrap_or(since);
        let more = out.get("more") == Some(&Value::Bool(true));
        reports.entry(dev.id.clone()).or_default().fetched(
            since,
            i64::try_from(n).unwrap_or(i64::MAX),
            until,
            more,
        );
    }
    Ok(Answer::Json(out))
}

/// `Number(x)` for a query value (`None`: NaN). (Limits use `|| 500`, so 0 and NaN fall back alike.)
fn js_number(s: &str) -> Option<f64> {
    let t = crate::jsstr::js_trim(s);
    if t.is_empty() {
        return Some(0.0);
    }
    t.parse::<f64>().ok().filter(|f| f.is_finite())
}

/// Plain words for the refusals that had none (`REFUSED_WORDS`).
fn with_words(mut r: Value) -> Value {
    let words = match r.get("error").and_then(Value::as_str) {
        Some("bad") => "The server couldn't take that one: its name or kind isn't one it knows.",
        Some("taken") => "That belongs to someone else on this server, so it can't be used.",
        Some("view-only") => "That's only shared with you to look at, so it can't be changed.",
        Some("not-owner") => {
            "Only whoever made that can change who it is shared with or delete it."
        }
        Some("no-data") => "That arrived with nothing in it.",
        _ => return r,
    };
    if r.get("message").is_none_or(|m| !crate::web::truthy(m)) {
        crate::json::set(&mut r, "message", Value::String(words.into()));
    }
    r
}

/// The tidy form of a share someone asked for, its people checked (`checkShare`); the error's code on a refusal.
pub fn check_share(s: &Store, share: &Value) -> Result<String, String> {
    let text = crate::jsstr::js_string(Some(share));
    let parsed = Share::parse(Some(&text));
    if parsed.kind == Kind::People && parsed.people.is_empty() {
        return Err("share".into());
    }
    for (id, _) in &parsed.people {
        if s.person(id).map_err(|_| "server".to_string())?.is_none() {
            return Err("share".into());
        }
    }
    // 0.32.0: log only people (Little Joey's children) are kept as `=log`
    Ok(crate::logonly::with_log(
        &parsed,
        &crate::logonly::log_people(&text),
    ))
}

/// A calendar link someone who isn't an admin adds on a phone: a web address, and not one on this network (`linkProblem`).
pub fn link_problem(data: &Value) -> Option<&'static str> {
    let raw = crate::jsstr::js_string(data.get("url"));
    let raw = crate::jsstr::js_trim(&raw);
    let lower = raw.to_ascii_lowercase();
    let fixed = if lower.starts_with("webcal://") || lower.starts_with("webcals://") {
        format!("https://{}", &raw[raw.find("://").map_or(0, |i| i + 3)..])
    } else {
        raw.to_string()
    };
    let Ok(u) = url::Url::parse(&fixed) else {
        return Some("link-url");
    };
    if u.scheme() != "https" && u.scheme() != "http" {
        return Some("link-url");
    }
    if !u.username().is_empty() || u.password().is_some() {
        return Some("link-url");
    }
    let host = u
        .host_str()
        .unwrap_or("")
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_lowercase();
    let bad = if crate::net::ip_of(&host).is_some() {
        !crate::fetchable::fetchable_address(&host, false)
    } else {
        !host.contains('.')
            || [
                ".local",
                ".localhost",
                ".internal",
                ".lan",
                ".home",
                ".arpa",
            ]
            .iter()
            .any(|s| host.ends_with(s))
    };
    bad.then_some("link-address")
}

/// `POST /api/v1/sync`: `{ lastWins, changes: [...] }`.
pub fn post(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let Some(list) = c.body.get("changes").and_then(Value::as_array).cloned() else {
        return Err(HttpError::new(400, "changes", "Send { changes: [...] }."));
    };
    if list.len() > 1000 {
        return Err(HttpError::new(
            413,
            "too-many",
            "Send at most 1000 changes at a time.",
        ));
    }
    let last_wins = c.body.get("lastWins") == Some(&Value::Bool(true));
    let mut s = app.store()?;
    let admin = s.is_admin(&dev.person)?;
    if list
        .iter()
        .any(|x| !crate::web::truthy(x.get("deleted").unwrap_or(&Value::Null)))
    {
        app.disk_room(&s.dir, 0)?;
    }
    let limit = app.limit_for(&s, &dev.person);
    let mut room: Option<i64> = if limit > 0 {
        Some(limit - app.used_now(&s, &dev.person)?)
    } else {
        None
    };
    let prefixes = s.device_prefixes_of(&dev.person)?;
    let own_prefix = crate::people::prefix_of(&dev.id);
    // 0.36.0 (ENG-10): the mass-delete brake: a kind whose deletes wait for the person's go-ahead
    let held = crate::brake::check(&mut s, &dev, &list, app.clock.now())?;
    s.db.execute_batch("BEGIN IMMEDIATE")?;
    let mut results = Vec::with_capacity(list.len());
    for change in &list {
        if let Some(r) = crate::brake::held(&held, change) {
            results.push(r);
            continue;
        }
        match one(
            &s,
            &app,
            &dev,
            change,
            admin,
            last_wins,
            &mut room,
            &prefixes,
            &own_prefix,
        ) {
            Ok(r) => results.push(r),
            Err(e) => {
                let _ = s.db.execute_batch("ROLLBACK");
                return Err(e);
            }
        }
    }
    s.db.execute_batch("COMMIT")?;
    s.touch_device(&dev.id, None, None, None, Some(app.clock.now()), None)?;
    let mut sent: Vec<String> = Vec::new();
    for x in &list {
        let c = crate::jsstr::js_string(x.get("c"));
        if !sent.contains(&c) {
            sent.push(c);
        }
    }
    s.note_colls(&dev.id, &sent)?;
    // 0.36.0: the household's other phones that listen hear a ping and sync now (instant sync)
    if !list.is_empty() {
        crate::push::changed(&app, &s, &dev.id);
    }
    let results: Vec<Value> = results
        .into_iter()
        .zip(list.iter())
        .map(|(r, sent)| {
            let r = if r.get("c").and_then(Value::as_str) == Some("budget") {
                let mut r = r;
                crate::json::set(
                    &mut r,
                    "id",
                    Value::String(crate::jsstr::js_string(sent.get("id"))),
                );
                r
            } else {
                r
            };
            with_words(r)
        })
        .collect();
    if let Ok(mut reports) = app.reports.lock() {
        let refused = results
            .iter()
            .filter(|r| r.get("ok") != Some(&Value::Bool(true)))
            .count();
        reports.entry(dev.id.clone()).or_default().sent(
            i64::try_from(results.len()).unwrap_or(i64::MAX),
            i64::try_from(refused).unwrap_or(i64::MAX),
        );
    }
    let rev = s.rev()?;
    let _ = &mut s;
    Ok(Answer::Json(json!({ "results": results, "rev": rev })))
}

/// One change made for a person from outside their phones (0.36.2, K2: another calendar or contacts app, signed in
/// with an app password), as `dev`, a pretend phone that's in no list: the same checks and writing as a phone's sync
/// (rights, versions, the mass-delete brake, room, instant sync). Never "last wins": a change made since is a conflict.
pub fn change_for(
    app: &std::sync::Arc<crate::app::App>,
    s: &mut Store,
    dev: &crate::store::Device,
    change: &Value,
) -> Result<Value, HttpError> {
    let admin = s.is_admin(&dev.person)?;
    if !crate::web::truthy(change.get("deleted").unwrap_or(&Value::Null)) {
        app.disk_room(&s.dir, 0)?;
    }
    let limit = app.limit_for(s, &dev.person);
    let mut room: Option<i64> = if limit > 0 {
        Some(limit - app.used_now(s, &dev.person)?)
    } else {
        None
    };
    let prefixes = s.device_prefixes_of(&dev.person)?;
    let own_prefix = crate::people::prefix_of(&dev.id);
    let list = vec![change.clone()];
    let held = crate::brake::check(s, dev, &list, app.clock.now())?;
    if let Some(r) = crate::brake::held(&held, change) {
        return Ok(r);
    }
    s.db.execute_batch("BEGIN IMMEDIATE")?;
    let r = one(
        s,
        app,
        dev,
        change,
        admin,
        false,
        &mut room,
        &prefixes,
        &own_prefix,
    );
    match &r {
        Ok(_) => s.db.execute_batch("COMMIT")?,
        Err(_) => {
            let _ = s.db.execute_batch("ROLLBACK");
        }
    }
    if r.as_ref()
        .is_ok_and(|v| v.get("ok") == Some(&Value::Bool(true)))
    {
        crate::push::changed(app, s, &dev.id);
    }
    r.map(with_words)
}

fn err(c: &str, id: &str, code: &str) -> Value {
    json!({ "c": c, "id": id, "error": code })
}

fn err_words(c: &str, id: &str, code: &str, message: &str) -> Value {
    json!({ "c": c, "id": id, "error": code, "message": message })
}

/// One change (the body of `list.map` in `POST /api/v1/sync`).
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn one(
    s: &Store,
    app: &crate::app::App,
    dev: &crate::store::Device,
    change: &Value,
    admin: bool,
    last_wins: bool,
    room: &mut Option<i64>,
    prefixes: &[String],
    own_prefix: &str,
) -> Result<Value, HttpError> {
    let mut ch = change.clone();
    let get = |v: &Value, k: &str| v.get(k).cloned().unwrap_or(Value::Null);
    let c = crate::jsstr::js_string(ch.get("c"));
    let app_id = crate::jsstr::js_string(ch.get("id"));
    if c == "budget" && (!is_budget_id(&app_id) || reserved(&app_id)) {
        return Ok(err(&c, &app_id, "bad"));
    }
    let id = if c == "budget" {
        budget_key(&dev.person, &app_id)
    } else {
        app_id.clone()
    };
    let lower_name = c.chars().next().is_some_and(|f| f.is_ascii_lowercase())
        && c.len() <= 31
        && c.chars()
            .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit());
    if !is_collection(&c) && lower_name {
        return Ok(err_words(&c, &app_id, "unknown-collection", "This server doesn't have that collection yet. Update it, and the app tries again later."));
    }
    if !is_collection(&c) || !is_record_id(&id) || reserved(&id) {
        return Ok(err(&c, &id, "bad"));
    }
    // 0.35.5: deleted from Plenty Connect only (the web page): whoever could have it is told it's sent, so their
    // phone keeps its copy and never sends it again; nothing is stored. Anyone else: someone else's.
    if let Some(dropped) = crate::webdelete::dropped_rev(s, &c, &id)? {
        let cur = s.get_record(&c, &id)?;
        let (rev, owner, share) = cur.as_ref().map_or_else(
            || (dropped, dev.person.clone(), "private".to_string()),
            |r| (r.rev, r.owner.clone(), r.share.clone()),
        );
        if s.can_see_in(&dev.person, &c, &id, &owner, &share)? {
            return Ok(
                json!({ "c": c, "id": id, "ok": true, "rev": rev, "owner": owner, "share": share, "dropped": true }),
            );
        }
        return Ok(err(&c, &id, "taken"));
    }
    let deleted = crate::web::truthy(&get(&ch, "deleted"));
    let share_asked = get(&ch, "share");
    if c == "mailsettings" && !deleted && !share_asked.is_null() && share_asked != json!("private")
    {
        return Ok(err_words(
            &c,
            &id,
            "private-only",
            "Mail settings backups are only ever yours: they can't be shared.",
        ));
    }
    if c == "budget" && !deleted && !share_asked.is_null() && share_asked != json!("private") {
        return Ok(err_words(
            &c,
            &id,
            "private-only",
            "Budget is only ever yours: it can't be shared.",
        ));
    }
    let cur = s.get_record(&c, &id)?;
    if deleted {
        if let Some(cur) = cur.as_ref().filter(|r| r.deleted) {
            if s.can_see_row(&dev.person, cur)? || cur.owner == dev.person {
                return Ok(
                    json!({ "c": c, "id": id, "ok": true, "rev": cur.rev, "owner": cur.owner, "share": cur.share }),
                );
            }
        }
    }
    let base_v = get(&ch, "base");
    let base: f64 = if base_v.is_null() {
        0.0
    } else {
        crate::jsstr::js_number(&base_v)
    };
    let live = cur.as_ref().filter(|r| !r.deleted);
    let mut won = false;
    if let Some(cur) = &cur {
        #[allow(clippy::cast_precision_loss)]
        if cur.rev as f64 != base {
            if live.is_some() && !s.can_see_row(&dev.person, cur)? {
                return Ok(err(&c, &id, "taken"));
            }
            let may = s.can_edit_in(&dev.person, &c, &id, &cur.owner, &cur.share)?;
            if !last_wins || (live.is_some() && !may) {
                let data = s.read_data(cur).map_or(Value::Null, |d| {
                    data_for(&dev.person, &c, &cur.owner, d, admin)
                });
                return Ok(
                    json!({ "c": c, "id": id, "conflict": true, "current": { "rev": cur.rev, "deleted": cur.deleted, "share": cur.share, "owner": cur.owner, "data": data } }),
                );
            }
            won = live.is_some();
        }
    }
    if cur.is_none() && base != 0.0 && !last_wins {
        return Ok(json!({ "c": c, "id": id, "conflict": true, "current": null }));
    }
    // 0.32.0: a log only person changes only what they logged themselves, and keeps it theirs
    let mine = crate::logonly::own_log(s, &dev.person, &c, live)?;
    if mine && !deleted && !crate::logonly::by_is(&get(&ch, "data"), &dev.person) {
        return Ok(err(&c, &id, "view-only"));
    }
    if let Some(l) = live {
        if !s.can_edit_in(&dev.person, &c, &id, &l.owner, &l.share)? && !mine {
            return Ok(err(&c, &id, "view-only"));
        }
    }
    let maker = Maker {
        device_prefix: own_prefix,
        person: &dev.person,
        admin,
        own_device_prefixes: prefixes,
    };
    if live.is_none() && !deleted && !may_make_id(&id, &c, &maker) {
        return Ok(err(&c, &id, "taken"));
    }
    let data_in = get(&ch, "data");
    let mut owner: String = match live {
        Some(l) => l.owner.clone(),
        None if cur.as_ref().is_some_and(|r| r.owner == HOUSEHOLD)
            || get(&ch, "owner") == json!(HOUSEHOLD) =>
        {
            HOUSEHOLD.into()
        }
        None => dev.person.clone(),
    };
    if live.is_none()
        && owner == HOUSEHOLD
        && !admin
        && !in_household_parent(s, &dev.person, &c, &data_in)?
    {
        owner.clone_from(&dev.person);
    }
    let manage = match live {
        None => true,
        Some(l) => may_manage(s, &dev.person, &l.owner, &l.share)?,
    };
    let mut share: String = match (live, &cur) {
        (Some(l), _) => l.share.clone(),
        (None, Some(r)) if owner == HOUSEHOLD => r.share.clone(),
        _ => "private".into(),
    };
    let pr = if deleted {
        None
    } else {
        parent_ref(&c, Some(&data_in))
    };
    let parent = match &pr {
        Some((pc, pid)) => s.get_record(pc, pid)?,
        None => None,
    };
    if let (Some(parent), Some((pc, pid))) = (parent.as_ref().filter(|p| !p.deleted), &pr) {
        if !(pc == &c && pid == &id) {
            if !s.owns(&dev.person, &parent.owner)? {
                // 0.32.0: log only adds under the child (as themselves), or changes what they logged
                let logs = c == crate::logonly::COLL
                    && crate::logonly::is_log(&parent.share, &dev.person)
                    && crate::logonly::by_is(&data_in, &dev.person)
                    && (live.is_none() || mine);
                let may = s.can_edit_in(&dev.person, pc, pid, &parent.owner, &parent.share)?;
                if !may && !logs {
                    return Ok(err(&c, &id, "view-only"));
                }
                if live.is_none() {
                    owner.clone_from(&parent.owner);
                }
            }
            if live.is_none_or(|l| l.owner == parent.owner) {
                share.clone_from(&parent.share);
                crate::json::set(&mut ch, "share", Value::Null);
            }
        }
    }
    let share_asked = get(&ch, "share");
    if !share_asked.is_null() && share_asked != Value::String(share.clone()) {
        if !manage {
            return Ok(err(&c, &id, "not-owner"));
        }
        match check_share(s, &share_asked) {
            Ok(x) => share = x,
            Err(code) => return Ok(err(&c, &id, &code)),
        }
    }
    if deleted {
        if let Some(l) = live.filter(|_| !manage) {
            let lp = parent_ref(&c, s.read_data(l).as_ref());
            let holder = match lp.filter(|(pc, pid)| !(pc == &c && pid == &id)) {
                Some((pc, pid)) => s.get_record(&pc, &pid)?,
                None => None,
            };
            let ok = match holder.filter(|h| !h.deleted) {
                Some(h) => s.can_edit_in(&dev.person, &h.coll, &h.id, &h.owner, &h.share)? || mine,
                None => false,
            };
            if !ok {
                return Ok(err(&c, &id, "not-owner"));
            }
        }
    }
    if !deleted && !data_in.is_object() && !data_in.is_array() {
        return Ok(err(&c, &id, "no-data"));
    }
    if c == "budget" && !deleted {
        if let Some(p) = budget_problem(&app_id, &data_in) {
            let mut out = json!({ "c": c, "id": id });
            if let Some(m) = p.as_object() {
                for (k, v) in m {
                    crate::json::set(&mut out, k, v.clone());
                }
            }
            return Ok(out);
        }
    }
    let kind = data_in.get("kind").and_then(Value::as_str);
    // 0.36.3 (X7): a person's own card, for everyone at home to read; only what its owner turned on. Only ever in
    // its own collection, so Talk 0.25.5 and older (which sync contacts) never have one
    if c == "contacts" && !deleted && kind == Some(crate::mycard::KIND) {
        return Ok(err_words(
            &c,
            &id,
            "mycard",
            "A card goes in the mycard collection, never in contacts.",
        ));
    }
    let card_photo = crate::mycard::is_card_id(&c, &id)
        .then(|| crate::mycard::photo_of(live.and_then(|l| s.read_data(l)).as_ref()))
        .flatten();
    if crate::mycard::is_card_id(&c, &id) {
        if !deleted {
            if let Some((code, words)) =
                crate::mycard::problem(s, &dev.person, &owner, &id, &data_in)?
            {
                return Ok(err_words(&c, &id, code, &words));
            }
        }
        share = crate::mycard::SHARE.into();
    }
    if (c == "wallet" && kind == Some("id"))
        || PRIVATE_ONLY.contains(&c.as_str())
        || (c == "notes" && kind == Some("template"))
        || crate::bookmarks::always_private(&c, kind)
        || crate::news::always_private(&c, kind)
    {
        share = "private".into();
    }
    if !deleted && c == "calls" {
        if let Some(note) = data_in.get("note").filter(|n| !n.is_null()) {
            if !note
                .as_str()
                .is_some_and(|n| crate::jsstr::js_len(n) <= 1000)
            {
                return Ok(err_words(
                    &c,
                    &id,
                    "note-too-long",
                    "A call's note can be up to 1000 characters.",
                ));
            }
        }
    }
    if !deleted
        && c == "calendars"
        && kind == Some("link")
        && data_in.get("url").is_some_and(|u| !u.is_null())
        && !admin
    {
        let keeps_url = live.is_some_and(|l| {
            s.read_data(l).and_then(|d| d.get("url").cloned()) == data_in.get("url").cloned()
        });
        if !keeps_url {
            if let Some(p) = link_problem(&data_in) {
                return Ok(err(&c, &id, p));
            }
        }
    }
    let mut data = if deleted { None } else { Some(data_in.clone()) };
    if let (Some(d), Some(l)) = (data.as_mut(), live) {
        if c == "calendars"
            && d.get("kind").and_then(Value::as_str) == Some("link")
            && d.get("url").is_none()
        {
            if let Some(old) = s.read_data(l) {
                if old.get("kind").and_then(Value::as_str) == Some("link")
                    && old.get("url").is_some_and(crate::web::truthy)
                    && data_for_changes(&dev.person, &c, &l.owner, &old, admin)
                {
                    crate::json::set(d, "url", old.get("url").cloned().unwrap_or(Value::Null));
                }
            }
        }
        let keep = keep_if_left_out(&c);
        if !keep.is_empty() {
            if let (Some(old), Some(dm)) = (s.read_data(l), d.as_object_mut()) {
                for k in keep {
                    if !dm.contains_key(*k) {
                        if let Some(v) = old.get(*k) {
                            dm.insert((*k).to_string(), v.clone());
                        }
                    }
                }
            }
        }
    }
    if let Some(d) = &data {
        let size = crate::json::stringify(d).len();
        let big = BIG_RECORDS.contains(&c.as_str());
        if size > if big { NOTE_MAX } else { RECORD_MAX } {
            return Ok(err_words(
                &c,
                &id,
                "too-big",
                &format!(
                    "That's too big to keep on the server (the most is {} MB for one).",
                    if big { 6 } else { 2 }
                ),
            ));
        }
        if owner == dev.person {
            if let Some(r) = room.as_mut() {
                let had = live.and_then(|l| l.data.as_ref()).map_or(0, Vec::len);
                let grows =
                    i64::try_from(size).unwrap_or(i64::MAX) - i64::try_from(had).unwrap_or(0);
                if grows > 0 && grows > *r {
                    return Ok(err_words(
                        &c,
                        &id,
                        "full",
                        &app.full_words_of(
                            app.used_now(s, &dev.person)?,
                            app.limit_for(s, &dev.person),
                        ),
                    ));
                }
                *r -= grows;
            }
        }
    }
    let was_kind: Option<Option<String>> = if deleted && cascade(&c).is_some() {
        live.map(|l| {
            s.read_data(l)
                .and_then(|d| d.get("kind").and_then(Value::as_str).map(str::to_string))
        })
    } else {
        None
    };
    let rev = s.put_record(
        &c,
        &id,
        &owner,
        &share,
        deleted,
        data.as_ref(),
        Some(&dev.id),
        won,
        Some(&dev.person),
    )?;
    // 0.36.3 (X7): a card's old photo goes with it
    if crate::mycard::is_card_id(&c, &id) {
        let now = if deleted {
            None
        } else {
            crate::mycard::photo_of(data.as_ref())
        };
        crate::mycard::photo_gone(s, &owner, card_photo.as_deref(), now.as_deref())?;
    }
    if let Some(wk) = was_kind {
        if let Some(want) = cascade(&c) {
            if want.is_none() || wk.as_deref() == want {
                s.delete_contents(&c, &id, &dev.id)?;
            }
        }
    }
    let mut out =
        json!({ "c": c, "id": id, "ok": true, "rev": rev, "owner": owner, "share": share });
    if won {
        crate::json::set(&mut out, "replaced", Value::Bool(true));
    }
    let _ = Map::<String, Value>::new();
    Ok(out)
}

/// A to-do on the household's list, or an event in its calendar, is the household's too when whoever adds it can
/// change that list or calendar (`inHouseholdParent`).
fn in_household_parent(
    s: &Store,
    person: &str,
    coll: &str,
    data: &Value,
) -> Result<bool, HttpError> {
    let parent = match coll {
        "todo" => ("todo", data.get("listId")),
        "events" => ("calendars", data.get("calendar")),
        _ => return Ok(false),
    };
    let Some(pid) = parent.1.and_then(Value::as_str) else {
        return Ok(false);
    };
    let Some(r) = s.get_record(parent.0, pid)? else {
        return Ok(false);
    };
    Ok(!r.deleted && r.owner == HOUSEHOLD && s.can_edit(person, &r.owner, &r.share)?)
}

/// Deleting and re-sharing: the owner, or anyone who can change a household or Home Assistant thing (`mayManage`).
pub fn may_manage(s: &Store, person: &str, owner: &str, share: &str) -> Result<bool, HttpError> {
    Ok(s.owns(person, owner)?
        || ((owner == HOUSEHOLD || owner == "ha") && s.can_edit(person, owner, share)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::webitems::WEB_SHOWN;

    /// Plenty Talk's scam reports (0.35.0): a collection phones sync, private only (a share asked for is kept
    /// private), and never named or shown on the web page; Download data has them.
    #[test]
    fn scam_reports_are_private_and_never_on_the_web_page() {
        assert!(is_collection("scam-reports"));
        assert!(PRIVATE_ONLY.contains(&"scam-reports"));
        assert!(!WEB_SHOWN.contains(&"scam-reports"));
    }

    /// The sync report (0.35.3): every page of one fetch counts, a new fetch starts again, a send says what was refused.
    #[test]
    fn a_report_counts_every_page_of_one_fetch() {
        let mut r = Report::default();
        r.fetched(0, 500, 10, true);
        r.fetched(10, 14, 20, false);
        assert_eq!(r.got, 514);
        r.fetched(20, 3, 25, false);
        assert_eq!(r.got, 3, "the next round's fetch starts again");
        r.fetched(25, 0, 25, false);
        assert_eq!(r.got, 0);
        r.sent(4, 1);
        assert_eq!((r.sent, r.refused, r.got), (4, 1, 0));
    }

    /// Plenty Talk's colours and call notes (0.35.3, Plenty Core 0.34.3's family store): a collection phones sync,
    /// under Talk's switch, private only, never named or shown on the web page; Download data has them.
    #[test]
    fn talk_extras_are_private_and_never_on_the_web_page() {
        assert!(is_collection("talk-extras"));
        assert!(PRIVATE_ONLY.contains(&"talk-extras"));
        assert!(!WEB_SHOWN.contains(&"talk-extras"));
        assert!(crate::join::FEATURES.contains(&"talk-extras"));
    }

    /// The household's scam list (0.36.0, X4): a collection phones sync under Talk's switch, shared with the household
    /// ("Warn my household"), never named or shown on the web page; Download data has it.
    #[test]
    fn the_household_scam_list_is_shared_but_never_on_the_web_page() {
        assert!(is_collection("scam-list"));
        assert!(!PRIVATE_ONLY.contains(&"scam-list"));
        assert!(!WEB_SHOWN.contains(&"scam-list"));
        assert!(crate::join::FEATURES.contains(&"scam-list"));
    }

    /// The web page's allow-list (Declan's web page rule): only family and view-only calendars and their events,
    /// family contacts, and the household's notes and lists; each is a collection phones sync, and nothing private
    /// only is ever on it. Every other collection is counted and downloaded, never shown (test/weballow.test.mjs).
    #[test]
    fn web_allow_list_is_the_shared_kinds_only() {
        assert_eq!(
            WEB_SHOWN,
            ["calendars", "events", "contacts", "notes", "todo"]
        );
        for c in WEB_SHOWN {
            assert!(is_collection(c), "{c} is not a collection");
            assert!(!PRIVATE_ONLY.contains(&c), "{c} is private only");
        }
    }
}
