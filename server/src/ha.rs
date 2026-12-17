//! Home Assistant, done once for the whole household (`src/ha.mjs`): the server holds the address and a long-lived
//! token (sealed), keeps Home Assistant's to-do lists and Plenty To Do in step both ways, shows its calendars (and
//! changes the ones it allows, through its WebSocket API), and lets apps switch only what an admin ticked.
//! Kept in the house's `ha` entry, as Node keeps it. The store is never held during a request to Home Assistant.

use crate::api::{Answer, Ctx};
use crate::app::App;
use crate::error::HttpError;
use crate::jsstr::{js_slice, js_string, js_trim};
use crate::store::Store;
use plenty_crypto::atrest;
use plenty_crypto::encoding::{b64u, sha256, unb64u};
use plenty_model::share::{Kind, Share};
use serde_json::{json, Map, Value};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(15);
const HA_OWNER: &str = "ha";
const DAY: f64 = 86_400_000.0;
const CONTROL_DOMAINS: [&str; 4] = ["light", "scene", "script", "switch"];

fn text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => js_string(Some(x)),
    }
}

/// `${v}` in a JavaScript template: "undefined" and "null" spelt out.
fn tmpl(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(x) => js_string(Some(x)),
    }
}

fn nn(v: Option<&Value>) -> Value {
    v.filter(|x| !x.is_null()).cloned().unwrap_or(Value::Null)
}

/// Sets `k` only when `v` is there (JavaScript leaves out `undefined`).
fn put_if(o: &mut Value, k: &str, v: Option<&Value>) {
    if let Some(v) = v {
        crate::json::set(o, k, v.clone());
    }
}

// ---------------------------------------------------------------- the house's `ha` entry (store only)

fn cfg_s(s: &Store) -> Result<Option<Value>, HttpError> {
    Ok(s.house()?
        .and_then(|h| h.get("ha").filter(|v| crate::web::truthy(v)).cloned()))
}

fn save_s(s: &Store, ha: Option<&Value>) -> Result<(), HttpError> {
    let mut h = s.house()?.unwrap_or_else(|| json!({}));
    crate::json::set(&mut h, "ha", ha.cloned().unwrap_or(Value::Null));
    s.meta_set("house", &h)?;
    Ok(())
}

fn cfg(app: &App) -> Result<Option<Value>, HttpError> {
    cfg_s(&*app.store()?)
}

fn save(app: &App, ha: Option<&Value>) -> Result<(), HttpError> {
    save_s(&*app.store()?, ha)
}

fn token(s: &Store, ha: &Value) -> Option<String> {
    let t = ha
        .get("token")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())?;
    let blob = unb64u(t).ok()?;
    atrest::open(s.key(), &blob, "ha-token")
        .ok()
        .map(|p| String::from_utf8_lossy(&p).into_owned())
}

fn token_of(app: &App, ha: &Value) -> Result<String, HttpError> {
    Ok(token(&*app.store()?, ha).unwrap_or_default())
}

/// access: `{ everyone, people, newUsers }` (`accessOf`).
fn access_of(ha: Option<&Value>) -> Value {
    let a = ha.and_then(|h| h.get("access"));
    json!({
        "everyone": a.and_then(|x| x.get("everyone")).filter(|v| !v.is_null()).cloned().unwrap_or(json!(true)),
        "people": a.and_then(|x| x.get("people")).filter(|v| !v.is_null()).cloned().unwrap_or_else(|| json!([])),
        "newUsers": a.and_then(|x| x.get("newUsers")).filter(|v| !v.is_null()).cloned().unwrap_or(json!(true)),
    })
}

fn people_of(a: &Value) -> Vec<String> {
    a.get("people")
        .and_then(Value::as_array)
        .map(|p| p.iter().map(|x| tmpl(Some(x))).collect())
        .unwrap_or_default()
}

/// Who things from Home Assistant are shared with (`shareFor`): everyone, the people picked, or nobody.
fn share_for(s: &Store, ha: Option<&Value>, view: bool) -> Result<String, HttpError> {
    let a = access_of(ha);
    let mut live = Vec::new();
    for id in people_of(&a) {
        if s.person(&id)?.is_some() {
            live.push(id);
        }
    }
    let base = if a.get("everyone").is_some_and(crate::web::truthy) {
        "household".to_string()
    } else if !live.is_empty() {
        format!("people:{}", live.join(","))
    } else {
        "private".to_string()
    };
    Ok(if view && base != "private" {
        format!("{base}:view")
    } else {
        base
    })
}

/// Can this person use Home Assistant (`canUse`)?
pub fn can_use(s: &Store, person: &str) -> Result<bool, HttpError> {
    let a = access_of(cfg_s(s)?.as_ref());
    Ok(a.get("everyone").is_some_and(crate::web::truthy)
        || people_of(&a).iter().any(|p| p == person))
}

/// Shares a record another way, same data (`reshare`).
fn reshare(
    s: &Store,
    coll: &str,
    id: &str,
    share: &str,
    owner: Option<&str>,
) -> Result<(), HttpError> {
    let Some(r) = s.get_record(coll, id)?.filter(|r| !r.deleted) else {
        return Ok(());
    };
    if r.share == share && owner.is_none_or(|o| o == r.owner) {
        return Ok(());
    }
    let data = s.read_data(&r);
    s.put_record(
        coll,
        id,
        owner.unwrap_or(&r.owner),
        share,
        false,
        data.as_ref(),
        r.by.as_deref(),
        false,
        None,
    )?;
    Ok(())
}

/// Shares everything from Home Assistant with whoever has access now (`applyAccess`).
pub fn apply_access(s: &Store) -> Result<(), HttpError> {
    let ha = cfg_s(s)?;
    let rows: Vec<(String, String)> = {
        let mut st =
            s.db.prepare("SELECT coll, id FROM records WHERE owner = 'ha' AND deleted = 0")?;
        let it = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        it.collect::<rusqlite::Result<_>>()?
    };
    for (coll, id) in rows {
        let sh = share_for(s, ha.as_ref(), coll != "todo")?;
        reshare(s, &coll, &id, &sh, None)?;
    }
    // to-dos Home Assistant made before 0.6 were owned by whoever connected it: they're Home Assistant's now
    if let Some(mut h) = ha.filter(|h| {
        !h.get("access")
            .and_then(|a| a.get("moved"))
            .is_some_and(crate::web::truthy)
    }) {
        let owner = text(h.get("owner"));
        let ids: Vec<String> = h
            .get("map")
            .and_then(Value::as_object)
            .map(|m| m.values().map(|v| text(Some(v))).collect())
            .unwrap_or_default();
        for id in ids {
            if let Some(cur) = s
                .get_record("todo", &id)?
                .filter(|c| !c.deleted && c.owner == owner && c.by.as_deref() == Some("ha"))
            {
                let sh = share_for(s, Some(&h), false)?;
                reshare(s, "todo", &cur.id, &sh, Some(HA_OWNER))?;
            }
        }
        let mut a = access_of(Some(&h));
        crate::json::set(&mut a, "moved", json!(true));
        crate::json::set(&mut h, "access", a);
        save_s(s, Some(&h))?;
    }
    Ok(())
}

/// Someone new gets Home Assistant if "new people get it" is on (`personAdded`).
pub fn person_added(s: &Store, id: &str) -> Result<(), HttpError> {
    let Some(mut ha) = cfg_s(s)? else {
        return Ok(());
    };
    let mut a = access_of(Some(&ha));
    let mut people = people_of(&a);
    if a.get("everyone").is_some_and(crate::web::truthy)
        || !a.get("newUsers").is_some_and(crate::web::truthy)
        || people.iter().any(|p| p == id)
    {
        return Ok(());
    }
    people.push(id.to_string());
    crate::json::set(&mut a, "people", json!(people));
    let moved = ha
        .get("access")
        .and_then(|x| x.get("moved"))
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(json!(false));
    crate::json::set(&mut a, "moved", moved);
    crate::json::set(&mut ha, "access", a);
    save_s(s, Some(&ha))?;
    apply_access(s)
}

/// Someone left or was removed (`personRemoved`).
pub fn person_removed(s: &Store, id: &str) -> Result<(), HttpError> {
    let Some(mut ha) = cfg_s(s)? else {
        return Ok(());
    };
    let Some(Value::Array(people)) = ha.get_mut("access").and_then(|a| a.get_mut("people")) else {
        return Ok(());
    };
    if !people.iter().any(|p| p.as_str() == Some(id)) {
        return Ok(());
    }
    people.retain(|p| p.as_str() != Some(id));
    save_s(s, Some(&ha))?;
    apply_access(s)
}

fn control_of(ha: &Value) -> Map<String, Value> {
    ha.get("control")
        .and_then(|c| c.get("entities"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

fn status_of(ha: Option<&Value>) -> Value {
    let Some(ha) = ha else {
        return json!({ "connected": false });
    };
    let lists: Vec<Value> = ha
        .get("lists")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(e, l)| json!({ "entity": e, "name": l.get("name"), "on": l.get("on") }))
                .collect()
        })
        .unwrap_or_default();
    let cals: Vec<Value> = ha.get("calendars").and_then(Value::as_object).map(|m| m.iter().map(|(e, c)| json!({ "entity": e, "name": c.get("name"), "on": c.get("on"), "count": c.get("count").filter(|v| !v.is_null()).cloned().unwrap_or(json!(0)) })).collect()).unwrap_or_default();
    let mut control: Vec<String> = control_of(ha).keys().cloned().collect();
    control.sort();
    let mut o = json!({ "access": access_of(Some(ha)), "connected": true });
    put_if(&mut o, "url", ha.get("url"));
    put_if(&mut o, "auto", ha.get("auto"));
    crate::json::set(&mut o, "lists", json!(lists));
    crate::json::set(
        &mut o,
        "calendarSync",
        json!(ha.get("calendarSync").is_some_and(crate::web::truthy)),
    );
    crate::json::set(&mut o, "calendars", json!(cals));
    put_if(&mut o, "lastOk", ha.get("lastOk"));
    put_if(&mut o, "error", ha.get("error"));
    crate::json::set(&mut o, "control", json!(control));
    // 0.34.0: "Allow tag scans" (Plenty Code Scanner's Home Assistant tags), off until an admin ticks it
    crate::json::set(&mut o, "tags", json!(tags_on(Some(ha))));
    o
}

/// Has an admin ticked "Allow tag scans" (`ha-tags`)? Off by default.
pub fn tags_on(ha: Option<&Value>) -> bool {
    ha.and_then(|h| h.get("tags"))
        .is_some_and(crate::web::truthy)
}

/// The same, from the household's settings (hello tells a phone, 0.34.0).
pub fn tags_allowed(s: &Store) -> Result<bool, HttpError> {
    Ok(tags_on(cfg_s(s)?.as_ref()))
}

/// The status as hello and the users list need it: connected, and the lists that are on.
pub fn status(s: &Store) -> Result<Value, HttpError> {
    Ok(status_of(cfg_s(s)?.as_ref()))
}

// ---------------------------------------------------------------- talking to Home Assistant

/// One request to Home Assistant (`call`): its JSON, or the refusal in plain words.
fn call(
    app: &App,
    ha: &Value,
    method: &str,
    path: &str,
    body: Option<&Value>,
    tok: Option<String>,
) -> Result<Value, HttpError> {
    let tok = match tok {
        Some(t) => t,
        None => token_of(app, ha)?,
    };
    let url = format!("{}{path}", text(ha.get("url")));
    let b = body.map(crate::json::stringify);
    let r = app.web.fetch(
        method,
        &url,
        &[
            ("authorization", format!("Bearer {tok}")),
            ("content-type", "application/json".into()),
        ],
        b.as_deref().map(str::as_bytes),
        TIMEOUT,
        &[],
    );
    let r = match r {
        Ok(r) => r,
        Err(e) => {
            return Err(HttpError::new(
                502,
                "ha",
                if e == "timeout" {
                    "Home Assistant didn't answer in time."
                } else {
                    "Couldn't reach Home Assistant at that address."
                },
            ))
        }
    };
    if r.status == 401 {
        return Err(HttpError::new(400, "ha-token", "Home Assistant didn't accept that token. Make a new long-lived access token in your Home Assistant profile."));
    }
    if !r.ok() {
        return Err(HttpError::new(
            502,
            "ha",
            format!("Home Assistant answered {}.", r.status),
        ));
    }
    if r.body.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_slice(&r.body)
        .map_err(|_| HttpError::new(502, "ha", "Couldn't reach Home Assistant at that address."))
}

fn arr(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

fn is_entity(e: &str, domain: &str) -> bool {
    e.strip_prefix(domain)
        .and_then(|r| r.strip_prefix('.'))
        .is_some_and(|r| {
            !r.is_empty()
                && r.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        })
}

fn lists_of(app: &App, ha: &Value, tok: Option<String>) -> Result<Vec<(String, Value)>, HttpError> {
    let states = call(app, ha, "GET", "/api/states", None, tok)?;
    Ok(arr(&states)
        .into_iter()
        .filter(|s| {
            s.get("entity_id")
                .and_then(Value::as_str)
                .is_some_and(|e| is_entity(e, "todo"))
        })
        .map(|s| {
            let e = text(s.get("entity_id"));
            let name = s
                .get("attributes")
                .and_then(|a| a.get("friendly_name"))
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or_else(|| json!(e));
            (e, name)
        })
        .collect())
}

fn items_of(app: &App, ha: &Value, entity: &str) -> Result<Vec<Value>, HttpError> {
    let r = call(
        app,
        ha,
        "POST",
        "/api/services/todo/get_items?return_response",
        Some(&json!({ "entity_id": entity })),
        None,
    )?;
    let resp = r
        .get("service_response")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(r);
    Ok(resp
        .get(entity)
        .and_then(|x| x.get("items"))
        .map(arr)
        .unwrap_or_default())
}

fn clean_url(v: Option<&Value>) -> Result<String, HttpError> {
    let bad = || {
        HttpError::new(
            400,
            "ha-url",
            "Use your Home Assistant address, like http://homeassistant.local:8123.",
        )
    };
    let t = js_trim(&text(v)).trim_end_matches('/').to_string();
    let x = url::Url::parse(&t).map_err(|_| bad())?;
    if x.scheme() != "http" && x.scheme() != "https" {
        return Err(bad());
    }
    let host = match (x.host_str(), x.port()) {
        (Some(h), Some(p)) => format!("{h}:{p}"),
        (Some(h), None) => h.to_string(),
        _ => return Err(bad()),
    };
    Ok(format!(
        "{}://{host}{}",
        x.scheme(),
        x.path().trim_end_matches('/')
    ))
}

/// `PUT /api/v1/web/ha` `{ url, token, auto }`: checks the address and token, finds the to-do lists, keeps them.
pub fn connect(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let b = c.body.clone();
    let u = clean_url(b.get("url"))?;
    let old = cfg(&app)?;
    let t_in = js_trim(&text(b.get("token"))).to_string();
    let old_url = old.as_ref().map(|o| text(o.get("url")));
    let t = if t_in.is_empty() {
        match &old {
            Some(o) if old_url.as_deref() == Some(u.as_str()) => token(&*app.store()?, o),
            _ => None,
        }
    } else {
        Some(t_in.clone())
    };
    if t_in.is_empty()
        && old
            .as_ref()
            .is_some_and(|o| o.get("token").is_some_and(crate::web::truthy))
        && old_url.as_deref() != Some(u.as_str())
    {
        return Err(HttpError::new(
            400,
            "ha-token",
            "That's a new Home Assistant address: paste the long-lived access token again.",
        ));
    }
    let Some(t) = t.filter(|t| !t.is_empty()) else {
        return Err(HttpError::new(
            400,
            "ha-token",
            "Paste a long-lived access token from your Home Assistant profile.",
        ));
    };
    let found = lists_of(&app, &json!({ "url": u }), Some(t.clone()))?;
    let mut lists = Map::new();
    for (e, name) in &found {
        let on = old
            .as_ref()
            .and_then(|o| o.get("lists"))
            .and_then(|l| l.get(e))
            .and_then(|l| l.get("on"))
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or(json!(true));
        lists.insert(e.clone(), json!({ "name": name, "on": on }));
    }
    let auto = b
        .get("auto")
        .filter(|v| !v.is_null())
        .is_none_or(crate::web::truthy);
    let s = app.store()?;
    let mut next = old.clone().unwrap_or_else(|| json!({}));
    crate::json::set(&mut next, "url", json!(u));
    crate::json::set(
        &mut next,
        "token",
        json!(b64u(&atrest::seal(s.key(), t.as_bytes(), "ha-token"))),
    );
    crate::json::set(&mut next, "auto", json!(auto));
    let owner = old
        .as_ref()
        .and_then(|o| o.get("owner"))
        .filter(|v| !v.is_null())
        .cloned()
        .or_else(|| s.people().ok().and_then(|p| p.first().map(|x| json!(x.id))));
    match owner {
        Some(o) => crate::json::set(&mut next, "owner", o),
        None => {
            if let Value::Object(m) = &mut next {
                m.shift_remove("owner");
            }
        }
    }
    crate::json::set(&mut next, "lists", Value::Object(lists));
    crate::json::set(
        &mut next,
        "map",
        old.as_ref()
            .and_then(|o| o.get("map"))
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or_else(|| json!({})),
    );
    let rev = match old
        .as_ref()
        .and_then(|o| o.get("rev"))
        .filter(|v| !v.is_null())
    {
        Some(r) => r.clone(),
        None => json!(s.rev()?),
    };
    crate::json::set(&mut next, "rev", rev);
    crate::json::set(&mut next, "lastOk", json!(app.clock.now()));
    crate::json::set(&mut next, "error", Value::Null);
    save_s(&s, Some(&next))?;
    drop(s);
    let mut s = app.store()?;
    s.note("ha-connected", &json!({ "lists": found.len() }))?;
    apply_access(&s)?;
    let out = status(&s)?;
    drop(s);
    // Restock (inside) uses the household's Home Assistant too, unless it has its own
    crate::restock::share_ha_later(&app);
    Ok(Answer::Json(out))
}

/// `DELETE /api/v1/web/ha`.
pub fn disconnect(c: &mut Ctx) -> Result<Answer, HttpError> {
    let mut s = c.app.store()?;
    save_s(&s, None)?;
    s.note("ha-disconnected", &json!({}))?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `GET /api/v1/web/ha`.
pub fn web_status(c: &mut Ctx) -> Result<Answer, HttpError> {
    Ok(Answer::Json(status(&*c.app.store()?)?))
}

// ---------------------------------------------------------------- calendars

fn cal_key(entity: &str) -> String {
    format!(
        "c{}",
        js_slice(&b64u(&sha256(format!("cal\n{entity}").as_bytes())), 14)
    )
}

fn cal_record(entity: &str) -> String {
    format!("ha.{}", cal_key(entity))
}

fn event_prefix(entity: &str) -> String {
    format!("ha.e{}", cal_key(entity).get(1..9).unwrap_or(""))
}

fn drop_calendar(s: &Store, entity: &str) -> Result<(), HttpError> {
    let sh = share_for(s, cfg_s(s)?.as_ref(), true)?;
    let id = cal_record(entity);
    if s.get_record("calendars", &id)?.is_some_and(|c| !c.deleted) {
        s.put_record(
            "calendars",
            &id,
            HA_OWNER,
            &sh,
            true,
            None,
            Some("ha"),
            false,
            None,
        )?;
    }
    let old: Vec<String> = {
        let mut st = s.db.prepare(
            "SELECT id FROM records WHERE coll = 'events' AND id LIKE ? AND deleted = 0",
        )?;
        let it = st.query_map([format!("{}%", event_prefix(entity))], |r| r.get(0))?;
        it.collect::<rusqlite::Result<_>>()?
    };
    for o in old {
        s.put_record(
            "events",
            &o,
            HA_OWNER,
            &sh,
            true,
            None,
            Some("ha"),
            false,
            None,
        )?;
    }
    Ok(())
}

/// `Date.parse` for what Home Assistant sends: an ISO time with its offset, or (as JavaScript reads it) local time.
fn date_parse(x: &str) -> f64 {
    if let Ok(t) = x.parse::<jiff::Timestamp>() {
        #[allow(clippy::cast_precision_loss)]
        return t.as_millisecond() as f64;
    }
    if x.len() == 10 {
        // a date alone is UTC midnight
        if let Ok(d) = x.parse::<jiff::civil::Date>() {
            #[allow(clippy::cast_precision_loss)]
            return d
                .to_zoned(jiff::tz::TimeZone::UTC)
                .map_or(f64::NAN, |z| z.timestamp().as_millisecond() as f64);
        }
        return f64::NAN;
    }
    match x.parse::<jiff::civil::DateTime>() {
        Ok(dt) => {
            let tz = std::env::var("TZ")
                .ok()
                .and_then(|z| jiff::tz::TimeZone::get(&z).ok())
                .unwrap_or_else(jiff::tz::TimeZone::system);
            #[allow(clippy::cast_precision_loss)]
            dt.to_zoned(tz)
                .map_or(f64::NAN, |z| z.timestamp().as_millisecond() as f64)
        }
        Err(_) => f64::NAN,
    }
}

/// An event's start or end (`when`): (ms, all day).
fn when(x: Option<&Value>) -> (f64, bool) {
    match x {
        Some(Value::String(s)) if !s.is_empty() => {
            if crate::jsstr::js_len(s) == 10 {
                (date_parse(&format!("{s}T00:00:00Z")), true)
            } else {
                (date_parse(s), false)
            }
        }
        Some(v) if crate::web::truthy(v) => {
            if let Some(d) = v.get("date").filter(|d| crate::web::truthy(d)) {
                (date_parse(&format!("{}T00:00:00Z", text(Some(d)))), true)
            } else if let Some(d) = v.get("dateTime").filter(|d| crate::web::truthy(d)) {
                (date_parse(&text(Some(d))), false)
            } else {
                (f64::NAN, false)
            }
        }
        _ => (f64::NAN, false),
    }
}

fn iso(ms: f64) -> String {
    #[allow(clippy::cast_possible_truncation)]
    jiff::Timestamp::from_millisecond(ms as i64)
        .map(|t| t.strftime("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
        .unwrap_or_default()
}

/// Sets an entity's state in Home Assistant (`POST /api/states/<entity>`; Plenty Refuel's cheapest-price sensors).
/// `Ok(false)` when Home Assistant isn't linked.
pub fn set_state(app: &App, entity: &str, body: &Value) -> Result<bool, HttpError> {
    let Some(ha) = cfg(app)? else {
        return Ok(false);
    };
    call(
        app,
        &ha,
        "POST",
        &format!("/api/states/{entity}"),
        Some(body),
        None,
    )?;
    Ok(true)
}

/// Reads Home Assistant's calendars into household calendars (`syncCalendars`); `ha` is changed (names, features, counts).
fn sync_calendars(app: &App, ha: &mut Value, did: &mut i64) -> Result<(), HttpError> {
    let found = arr(&call(app, ha, "GET", "/api/calendars", None, None)?);
    if !ha.get("calendars").is_some_and(Value::is_object) {
        crate::json::set(ha, "calendars", json!({}));
    }
    for c in &found {
        let e = text(c.get("entity_id"));
        if !is_entity(&e, "calendar") {
            continue;
        }
        if let Some(Value::Object(cals)) = ha.get_mut("calendars") {
            let name = nn(c.get("name"));
            let entry = cals.entry(e.clone()).or_insert_with(|| json!({ "name": if name.is_null() { json!(e) } else { name.clone() }, "on": true }));
            if !name.is_null() {
                crate::json::set(entry, "name", name);
            }
        }
    }
    // what Home Assistant lets each calendar do: 1 add, 2 delete, 4 change
    if let Ok(states) = call(app, ha, "GET", "/api/states", None, None) {
        for st in arr(&states) {
            let e = text(st.get("entity_id"));
            if let Some(entry) = ha.get_mut("calendars").and_then(|c| c.get_mut(&e)) {
                let f = st
                    .get("attributes")
                    .and_then(|a| a.get("supported_features"))
                    .filter(|v| !v.is_null())
                    .map_or(0.0, crate::jsstr::js_number);
                #[allow(clippy::cast_possible_truncation)]
                let f = if f.is_finite() {
                    (f.trunc() as i64) as i32
                } else {
                    0
                };
                crate::json::set(entry, "features", json!(f));
            }
        }
    }
    let now = app.clock.now() as f64;
    let (from, to) = (iso(now - 31.0 * DAY), iso(now + 366.0 * DAY));
    let entities: Vec<(String, Value)> = ha
        .get("calendars")
        .and_then(Value::as_object)
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    for (entity, c) in entities {
        if !c.get("on").is_some_and(crate::web::truthy)
            || !found.iter().any(|f| text(f.get("entity_id")) == entity)
        {
            drop_calendar(&*app.store()?, &entity)?;
            continue;
        }
        let cal_id = cal_record(&entity);
        let f = c.get("features").and_then(Value::as_i64).unwrap_or(0);
        let cal_data = json!({ "name": c.get("name"), "color": nn(c.get("color")), "kind": "ha", "entity": entity, "canAdd": f & 1 != 0, "canDelete": f & 2 != 0, "canChange": f & 4 != 0 });
        {
            let s = app.store()?;
            let sh = share_for(&s, cfg_s(&s)?.as_ref(), true)?;
            let cur = s.get_record("calendars", &cal_id)?.filter(|r| !r.deleted);
            let cur_data = cur.as_ref().and_then(|r| s.read_data(r));
            if cur_data
                .is_none_or(|d| crate::json::stringify(&d) != crate::json::stringify(&cal_data))
            {
                s.put_record(
                    "calendars",
                    &cal_id,
                    HA_OWNER,
                    &sh,
                    false,
                    Some(&cal_data),
                    Some("ha"),
                    false,
                    None,
                )?;
            }
        }
        let enc = crate::web::uri_component;
        let events = arr(&call(
            app,
            ha,
            "GET",
            &format!(
                "/api/calendars/{}?start={}&end={}",
                enc(&entity),
                enc(&from),
                enc(&to)
            ),
            None,
            None,
        )?);
        let s = app.store()?;
        let sh = share_for(&s, cfg_s(&s)?.as_ref(), true)?;
        let prefix = event_prefix(&entity);
        let mut keep: Vec<String> = Vec::new();
        for ev in events.iter().take(20_000) {
            let (sm, all_day) = when(ev.get("start"));
            let (em, _) = when(ev.get("end"));
            if sm.is_nan() {
                continue;
            }
            let uid = ev.get("uid").filter(|v| !v.is_null());
            let first = tmpl(uid.or_else(|| ev.get("summary")));
            let third = if uid.is_some_and(crate::web::truthy) {
                String::new()
            } else {
                crate::json::js_double(sm)
            };
            let id = format!(
                "{prefix}{}",
                js_slice(
                    &b64u(&sha256(
                        format!("{first}\n{}\n{third}", text(ev.get("recurrence_id"))).as_bytes()
                    )),
                    20
                )
            );
            keep.push(id.clone());
            let end = if em.is_nan() {
                sm
            } else if all_day {
                sm.max(em - DAY)
            } else {
                em
            };
            let data = crate::json::js_numbers(json!({
                "calendar": cal_key(&entity), "title": text(ev.get("summary")), "start": sm, "end": end, "allDay": all_day, "tz": null,
                "location": nn(ev.get("location")), "notes": nn(ev.get("description")), "readOnly": f & 4 == 0 && f & 2 == 0,
                "uid": nn(ev.get("uid")), "recurrenceId": nn(ev.get("recurrence_id")), "rrule": nn(ev.get("rrule")),
            }));
            let old = s.get_record("events", &id)?.filter(|r| !r.deleted);
            let old_data = old.as_ref().and_then(|r| s.read_data(r));
            if old_data.is_none_or(|d| crate::json::stringify(&d) != crate::json::stringify(&data))
            {
                s.put_record(
                    "events",
                    &id,
                    HA_OWNER,
                    &sh,
                    false,
                    Some(&data),
                    Some("ha"),
                    false,
                    None,
                )?;
                *did += 1;
            }
        }
        let gone: Vec<String> = {
            let mut st = s.db.prepare(
                "SELECT id FROM records WHERE coll = 'events' AND id LIKE ? AND deleted = 0",
            )?;
            let it = st.query_map([format!("{prefix}%")], |r| r.get(0))?;
            it.collect::<rusqlite::Result<_>>()?
        };
        for o in gone {
            if !keep.contains(&o) {
                s.put_record(
                    "events",
                    &o,
                    HA_OWNER,
                    &sh,
                    true,
                    None,
                    Some("ha"),
                    false,
                    None,
                )?;
                *did += 1;
            }
        }
        if let Some(entry) = ha.get_mut("calendars").and_then(|m| m.get_mut(&entity)) {
            crate::json::set(entry, "count", json!(keep.len()));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- to-do lists, both ways

fn record_id(entity: &str, uid: Option<&Value>) -> String {
    format!(
        "ha_{}",
        js_slice(
            &b64u(&sha256(format!("{entity}\n{}", tmpl(uid)).as_bytes())),
            22
        )
    )
}

fn to_data(entity: &str, name: &Value, it: &Value) -> Value {
    let due = it
        .get("due")
        .filter(|v| crate::web::truthy(v))
        .map(|v| text(Some(v)));
    let due_ms = due.as_ref().map(|d| {
        date_parse(&if crate::jsstr::js_len(d) == 10 {
            format!("{d}T00:00:00")
        } else {
            d.clone()
        })
    });
    let mut o = json!({
        "list": name, "title": text(it.get("summary")), "done": it.get("status").and_then(Value::as_str) == Some("completed"),
        "due": match due_ms { Some(ms) if !ms.is_nan() && ms != 0.0 => json!(ms), _ => Value::Null },
        "dueDate": match &due { Some(d) if crate::jsstr::js_len(d) == 10 => json!(d), _ => Value::Null },
        "notes": nn(it.get("description")),
    });
    put_if(&mut o, "ha", it.get("uid"));
    crate::json::set(&mut o, "haList", json!(entity));
    crate::json::js_numbers(o)
}

fn same(a: &Value, b: &Value) -> bool {
    let g = |v: &Value, k: &str| nn(v.get(k));
    a.get("title") == b.get("title")
        && a.get("done").is_some_and(crate::web::truthy)
            == b.get("done").is_some_and(crate::web::truthy)
        && g(a, "notes") == g(b, "notes")
        && g(a, "due") == g(b, "due")
}

/// One sync cycle (`cycle`), from the every-minute work and "Sync now": what it did, or `None` (not connected or busy).
pub fn cycle(app: &App) -> Result<Option<Value>, HttpError> {
    use std::sync::atomic::Ordering;
    let Some(ha) = cfg(app)? else { return Ok(None) };
    if app.ha_running.swap(true, Ordering::SeqCst) {
        return Ok(None);
    }
    let r = cycle_inner(app, ha);
    app.ha_running.store(false, Ordering::SeqCst);
    match r {
        Ok(did) => Ok(Some(did)),
        Err(e) => {
            if let Some(mut h) = cfg(app)? {
                crate::json::set(&mut h, "error", json!(e.message));
                save(app, Some(&h))?;
            }
            Ok(Some(json!({ "error": e.message })))
        }
    }
}

#[allow(clippy::too_many_lines)]
fn cycle_inner(app: &App, mut ha: Value) -> Result<Value, HttpError> {
    let (mut sent, mut read, mut calendar) = (0i64, 0i64, 0i64);
    // 0. new lists in Home Assistant
    if ha.get("auto").is_some_and(crate::web::truthy) {
        for (e, name) in lists_of(app, &ha, None)? {
            if let Some(Value::Object(l)) = ha.get_mut("lists") {
                if !l.contains_key(&e) {
                    l.insert(e, json!({ "name": name, "on": true }));
                }
            }
        }
    }
    let on: Vec<(String, Value)> = ha
        .get("lists")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter(|(_, l)| l.get("on").is_some_and(crate::web::truthy))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
        .unwrap_or_default();
    let by_name = |n: &str| -> Option<String> {
        on.iter()
            .rev()
            .find(|(_, l)| text(l.get("name")).to_lowercase() == n)
            .map(|(e, _)| e.clone())
    };
    if !ha.get("map").is_some_and(Value::is_object) {
        crate::json::set(&mut ha, "map", json!({}));
    }
    let map_get = |ha: &Value| -> Map<String, Value> {
        ha.get("map")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    };
    // 1. phone changes -> Home Assistant
    let mut since = ha.get("rev").and_then(Value::as_i64).unwrap_or(0);
    loop {
        let page = app
            .store()?
            .changes("*", &["todo".to_string()], since, 500)?;
        for ch in arr(page.get("changes").unwrap_or(&Value::Null)) {
            let id = text(ch.get("id"));
            let (row, goes) = {
                let s = app.store()?;
                let row = s.get_record("todo", &id)?;
                let goes = match &row {
                    Some(r) => {
                        r.owner == HA_OWNER
                            || ((r.owner == crate::records::HOUSEHOLD || can_use(&s, &r.owner)?)
                                && Share::parse(Some(&r.share)).kind == Kind::Household)
                    }
                    None => false,
                };
                (row, goes)
            };
            if row.as_ref().is_some_and(|r| r.by.as_deref() == Some("ha")) {
                continue;
            }
            let prev = map_get(&ha)
                .into_iter()
                .find(|(_, v)| text(Some(v)) == id)
                .map(|(k, _)| k);
            let (prev_entity, prev_uid) = match &prev {
                Some(k) => {
                    let mut p = k.splitn(2, '\n');
                    (p.next().map(str::to_string), p.next().map(str::to_string))
                }
                None => (None, None),
            };
            let remove = |ha: &mut Value| -> Result<(), HttpError> {
                call(
                    app,
                    ha,
                    "POST",
                    "/api/services/todo/remove_item",
                    Some(&json!({ "entity_id": prev_entity, "item": [prev_uid] })),
                    None,
                )?;
                if let (Some(Value::Object(m)), Some(k)) = (ha.get_mut("map"), &prev) {
                    m.shift_remove(k);
                }
                Ok(())
            };
            if ch.get("deleted").is_some_and(crate::web::truthy) {
                if prev_uid.as_ref().is_some_and(|u| !u.is_empty()) {
                    remove(&mut ha)?;
                    sent += 1;
                }
                continue;
            }
            let d = ch.get("data").cloned().unwrap_or(Value::Null);
            if !goes {
                if prev_uid.as_ref().is_some_and(|u| !u.is_empty())
                    && Share::parse(row.as_ref().map(|r| r.share.as_str())).kind != Kind::Household
                {
                    remove(&mut ha)?;
                    sent += 1;
                }
                continue;
            }
            let hl = text(d.get("haList"));
            let list_on = ha
                .get("lists")
                .and_then(|l| l.get(&hl))
                .and_then(|l| l.get("on"))
                .is_some_and(crate::web::truthy);
            let entity = if !hl.is_empty() && list_on {
                Some(hl)
            } else {
                by_name(&text(d.get("list")).to_lowercase())
            };
            let Some(entity) = entity else { continue };
            let mut due = json!({});
            if let Some(dd) = d.get("dueDate").filter(|v| crate::web::truthy(v)) {
                crate::json::set(&mut due, "due_date", dd.clone());
            } else if let Some(dm) = d.get("due").filter(|v| crate::web::truthy(v)) {
                crate::json::set(
                    &mut due,
                    "due_datetime",
                    json!(iso(crate::jsstr::js_number(dm))),
                );
            }
            let with_due = |mut o: Value| {
                if let Value::Object(m) = &due {
                    for (k, v) in m {
                        crate::json::set(&mut o, k, v.clone());
                    }
                }
                o
            };
            if prev_uid.as_ref().is_some_and(|u| !u.is_empty())
                && prev_entity.as_deref() == Some(entity.as_str())
            {
                let mut body = json!({ "entity_id": entity, "item": prev_uid });
                put_if(&mut body, "rename", d.get("title"));
                crate::json::set(
                    &mut body,
                    "status",
                    json!(if d.get("done").is_some_and(crate::web::truthy) {
                        "completed"
                    } else {
                        "needs_action"
                    }),
                );
                crate::json::set(
                    &mut body,
                    "description",
                    d.get("notes")
                        .filter(|v| !v.is_null())
                        .cloned()
                        .unwrap_or(json!("")),
                );
                call(
                    app,
                    &ha,
                    "POST",
                    "/api/services/todo/update_item",
                    Some(&with_due(body)),
                    None,
                )?;
            } else {
                if prev_uid.as_ref().is_some_and(|u| !u.is_empty()) {
                    remove(&mut ha)?;
                }
                let mut body = json!({ "entity_id": entity });
                put_if(&mut body, "item", d.get("title"));
                if let Some(n) = d.get("notes").filter(|v| crate::web::truthy(v)) {
                    crate::json::set(&mut body, "description", n.clone());
                }
                call(
                    app,
                    &ha,
                    "POST",
                    "/api/services/todo/add_item",
                    Some(&with_due(body)),
                    None,
                )?;
                // Home Assistant doesn't say the new item's uid: the newest one with this title not known yet
                let items = items_of(app, &ha, &entity)?;
                let known = map_get(&ha);
                let it = items
                    .iter()
                    .rev()
                    .find(|x| {
                        x.get("summary") == d.get("title")
                            && !known.contains_key(&format!("{entity}\n{}", tmpl(x.get("uid"))))
                    })
                    .cloned();
                if let Some(it) = it {
                    if let Some(Value::Object(m)) = ha.get_mut("map") {
                        m.insert(format!("{entity}\n{}", tmpl(it.get("uid"))), json!(id));
                    }
                    if d.get("done").is_some_and(crate::web::truthy) {
                        call(
                            app,
                            &ha,
                            "POST",
                            "/api/services/todo/update_item",
                            Some(
                                &json!({ "entity_id": entity, "item": it.get("uid"), "status": "completed" }),
                            ),
                            None,
                        )?;
                    }
                }
            }
            sent += 1;
        }
        since = page.get("until").and_then(Value::as_i64).unwrap_or(since);
        if !page.get("more").is_some_and(crate::web::truthy) {
            break;
        }
    }
    // 2. Home Assistant -> records
    for (entity, l) in &on {
        let items = items_of(app, &ha, entity)?;
        let mut seen: Vec<String> = Vec::new();
        let s = app.store()?;
        let sh = share_for(&s, cfg_s(&s)?.as_ref(), false)?;
        for it in &items {
            let key = format!("{entity}\n{}", tmpl(it.get("uid")));
            seen.push(key.clone());
            let id = map_get(&ha)
                .get(&key)
                .map_or_else(|| record_id(entity, it.get("uid")), |v| text(Some(v)));
            if let Some(Value::Object(m)) = ha.get_mut("map") {
                m.insert(key, json!(id));
            }
            let cur = s.get_record("todo", &id)?;
            let cur_data = cur
                .as_ref()
                .filter(|c| !c.deleted)
                .and_then(|c| s.read_data(c));
            let mut data = cur_data
                .clone()
                .filter(Value::is_object)
                .unwrap_or_else(|| json!({}));
            if let Value::Object(m) = to_data(entity, l.get("name").unwrap_or(&Value::Null), it) {
                for (k, v) in m {
                    crate::json::set(&mut data, &k, v);
                }
            }
            if cur_data.as_ref().is_none_or(|c| {
                !same(c, &data) || c.get("haList").and_then(Value::as_str) != Some(entity.as_str())
            }) {
                let owner = cur.as_ref().map_or(HA_OWNER, |c| c.owner.as_str());
                let share = cur.as_ref().map_or(sh.as_str(), |c| c.share.as_str());
                s.put_record(
                    "todo",
                    &id,
                    owner,
                    share,
                    false,
                    Some(&data),
                    Some("ha"),
                    false,
                    None,
                )?;
                read += 1;
            }
        }
        for (key, id) in map_get(&ha) {
            if !key.starts_with(&format!("{entity}\n")) || seen.contains(&key) {
                continue;
            }
            if let Some(cur) = s
                .get_record("todo", &text(Some(&id)))?
                .filter(|c| !c.deleted)
            {
                s.put_record(
                    "todo",
                    &cur.id,
                    &cur.owner,
                    &cur.share,
                    true,
                    None,
                    Some("ha"),
                    false,
                    None,
                )?;
                read += 1;
            }
            if let Some(Value::Object(m)) = ha.get_mut("map") {
                m.shift_remove(&key);
            }
        }
    }
    // 3. Home Assistant calendars -> household calendars (view-only)
    if !ha.get("calendars").is_some_and(Value::is_object) {
        crate::json::set(&mut ha, "calendars", json!({}));
    }
    if ha.get("calendarSync").is_some_and(crate::web::truthy) {
        sync_calendars(app, &mut ha, &mut calendar)?;
    }
    let s = app.store()?;
    crate::json::set(&mut ha, "rev", json!(s.rev()?));
    crate::json::set(&mut ha, "lastOk", json!(app.clock.now()));
    crate::json::set(&mut ha, "error", Value::Null);
    save_s(&s, Some(&ha))?;
    Ok(json!({ "sent": sent, "read": read, "calendar": calendar }))
}

/// `POST /api/v1/web/ha/sync`.
pub fn sync_now(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let result = cycle(&app)?;
    Ok(Answer::Json(
        json!({ "result": result, "status": status(&*app.store()?)? }),
    ))
}

/// `PATCH /api/v1/web/ha` `{ access, control, lists, auto, calendars, calendarSync, tags }`.
pub fn patch(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let b = c.body.clone();
    let s = app.store()?;
    if let Some(access) = b.get("access").filter(|v| crate::web::truthy(v)) {
        let Some(mut ha) = cfg_s(&s)? else {
            return Err(HttpError::new(
                409,
                "ha-off",
                "Connect Home Assistant first.",
            ));
        };
        let mut a = access_of(Some(&ha));
        if let Some(e) = access.get("everyone").filter(|v| !v.is_null()) {
            crate::json::set(&mut a, "everyone", json!(crate::web::truthy(e)));
        }
        if let Some(Value::Array(people)) = access.get("people") {
            let ids: Vec<String> = people.iter().map(|x| tmpl(Some(x))).collect();
            for id in &ids {
                if s.person(id)?.is_none() {
                    return Err(HttpError::new(
                        400,
                        "person",
                        "One of those people isn't on this server any more.",
                    ));
                }
            }
            let mut seen: Vec<String> = Vec::new();
            for id in ids {
                if !seen.contains(&id) {
                    seen.push(id);
                }
            }
            crate::json::set(&mut a, "people", json!(seen));
        }
        if let Some(n) = access.get("newUsers").filter(|v| !v.is_null()) {
            crate::json::set(&mut a, "newUsers", json!(crate::web::truthy(n)));
        }
        let moved = ha
            .get("access")
            .and_then(|x| x.get("moved"))
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or(json!(false));
        crate::json::set(&mut a, "moved", moved);
        crate::json::set(&mut ha, "access", a);
        save_s(&s, Some(&ha))?;
        apply_access(&s)?;
    }
    if let Some(Value::Object(control)) = b.get("control") {
        let Some(mut ha) = cfg_s(&s)? else {
            return Err(HttpError::new(
                409,
                "ha-off",
                "Connect Home Assistant first.",
            ));
        };
        let mut next = control_of(&ha);
        for (entity, on) in control {
            if !CONTROL_DOMAINS.iter().any(|d| is_entity(entity, d))
                || entity.len() > entity.find('.').unwrap_or(0) + 101
            {
                return Err(HttpError::new(
                    400,
                    "entity",
                    "Only lights, scenes, scripts and switches can be used by apps.",
                ));
            }
            if crate::web::truthy(on) {
                next.insert(entity.clone(), json!(true));
            } else {
                next.shift_remove(entity);
            }
        }
        crate::json::set(&mut ha, "control", json!({ "entities": next }));
        save_s(&s, Some(&ha))?;
    }
    // 0.34.0: "Allow tag scans"
    if let Some(t) = b.get("tags").filter(|v| !v.is_null()) {
        let Some(mut ha) = cfg_s(&s)? else {
            return Err(HttpError::new(
                409,
                "ha-off",
                "Connect Home Assistant first.",
            ));
        };
        let on = crate::web::truthy(t);
        crate::json::set(&mut ha, "tags", json!(on));
        save_s(&s, Some(&ha))?;
    }
    let lists = b.get("lists").filter(|v| crate::web::truthy(v));
    let cals = b.get("calendars").filter(|v| crate::web::truthy(v));
    let auto = b.get("auto").filter(|v| !v.is_null());
    let csync = b.get("calendarSync").filter(|v| !v.is_null());
    if lists.is_some() || auto.is_some() || cals.is_some() || csync.is_some() {
        let Some(mut ha) = cfg_s(&s)? else {
            return Err(HttpError::new(
                409,
                "ha-off",
                "Connect Home Assistant first.",
            ));
        };
        // only lists and calendars Home Assistant has
        if let Some(Value::Object(l)) = lists {
            for (e, on) in l {
                if let Some(entry) = ha.get_mut("lists").and_then(|x| x.get_mut(e)) {
                    crate::json::set(entry, "on", json!(crate::web::truthy(on)));
                }
            }
        }
        if let Some(a) = auto {
            crate::json::set(&mut ha, "auto", json!(crate::web::truthy(a)));
        }
        if !ha.get("calendars").is_some_and(|v| !v.is_null()) {
            crate::json::set(&mut ha, "calendars", json!({}));
        }
        if let Some(Value::Object(cl)) = cals {
            for (e, on) in cl {
                if let Some(entry) = ha.get_mut("calendars").and_then(|x| x.get_mut(e)) {
                    crate::json::set(entry, "on", json!(crate::web::truthy(on)));
                }
            }
        }
        let entries: Vec<(String, Value)> = ha
            .get("calendars")
            .and_then(Value::as_object)
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        if let Some(cs) = csync {
            let on = crate::web::truthy(cs);
            crate::json::set(&mut ha, "calendarSync", json!(on));
            // turning it off takes the calendars off the phones
            if !on {
                for (e, _) in &entries {
                    drop_calendar(&s, e)?;
                }
            }
        }
        for (e, cal) in &entries {
            if !cal.get("on").is_some_and(crate::web::truthy) {
                drop_calendar(&s, e)?;
            }
        }
        save_s(&s, Some(&ha))?;
    }
    Ok(Answer::Json(status(&s)?))
}

// ---------------------------------------------------------------- changing Home Assistant calendars from a phone

/// Home Assistant's WebSocket API, for what its REST API can't do (changing and deleting calendar events).
fn ws(app: &App, ha: &Value, message: Value) -> Result<Value, HttpError> {
    use tungstenite::Message;
    let unreachable =
        || HttpError::new(502, "ha", "Couldn't reach Home Assistant at that address.");
    let late = || HttpError::new(502, "ha", "Home Assistant didn't answer in time.");
    let base = text(ha.get("url"));
    let url = format!(
        "{}/api/websocket",
        base.strip_prefix("http")
            .map_or(base.clone(), |r| format!("ws{r}"))
    );
    let u = url::Url::parse(&url).map_err(|_| unreachable())?;
    let host = u
        .host_str()
        .ok_or_else(unreachable)?
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_string();
    let port = u.port_or_known_default().ok_or_else(unreachable)?;
    let deadline = std::time::Instant::now() + TIMEOUT;
    let addr = std::net::ToSocketAddrs::to_socket_addrs(&(host.as_str(), port))
        .map_err(|_| unreachable())?
        .next()
        .ok_or_else(unreachable)?;
    let tcp = std::net::TcpStream::connect_timeout(&addr, TIMEOUT).map_err(|_| unreachable())?;
    let _ = tcp.set_read_timeout(Some(TIMEOUT));
    let _ = tcp.set_write_timeout(Some(TIMEOUT));
    let (mut sock, _) = tungstenite::client_tls(url.as_str(), tcp).map_err(|_| unreachable())?;
    let tok = token_of(app, ha)?;
    loop {
        if std::time::Instant::now() >= deadline {
            let _ = sock.close(None);
            return Err(late());
        }
        let msg = match sock.read() {
            Ok(m) => m,
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                return Err(late())
            }
            Err(_) => return Err(unreachable()),
        };
        let Message::Text(t) = msg else { continue };
        let Ok(m) = serde_json::from_str::<Value>(t.as_str()) else {
            continue;
        };
        let send = |sock: &mut tungstenite::WebSocket<_>, v: Value| {
            sock.send(Message::text(crate::json::stringify(&v)))
                .map_err(|_| unreachable())
        };
        match m.get("type").and_then(Value::as_str) {
            Some("auth_required") => {
                send(&mut sock, json!({ "type": "auth", "access_token": tok }))?
            }
            Some("auth_invalid") => {
                let _ = sock.close(None);
                return Err(HttpError::new(
                    400,
                    "ha-token",
                    "Home Assistant didn't accept that token.",
                ));
            }
            Some("auth_ok") => send(&mut sock, crate::json::with_first("id", json!(1), &message))?,
            Some("result") if m.get("id") == Some(&json!(1)) => {
                let _ = sock.close(None);
                if m.get("success").is_some_and(crate::web::truthy) {
                    return Ok(nn(m.get("result")));
                }
                let why = m
                    .get("error")
                    .and_then(|e| e.get("message"))
                    .filter(|v| crate::web::truthy(v));
                return Err(HttpError::new(
                    422,
                    "ha-calendar",
                    why.map_or_else(
                        || "Home Assistant wouldn't make that change.".to_string(),
                        |w| format!("Home Assistant said: {}", text(Some(w))),
                    ),
                ));
            }
            _ => {}
        }
    }
}

/// An event's times as Home Assistant takes them (`timesOf`).
fn times_of(d: &Value) -> Result<(String, String), HttpError> {
    let start = d.get("start").map_or(f64::NAN, crate::jsstr::js_number);
    let end = d
        .get("end")
        .filter(|v| !v.is_null())
        .or_else(|| d.get("start"))
        .map_or(f64::NAN, crate::jsstr::js_number);
    if !start.is_finite() || !end.is_finite() || end < start {
        return Err(HttpError::new(
            400,
            "times",
            "An event needs a start before its end.",
        ));
    }
    if d.get("allDay").is_some_and(crate::web::truthy) {
        let tz = d
            .get("tz")
            .filter(|v| crate::web::truthy(v))
            .map(|v| text(Some(v)));
        let first = crate::download::all_day_day(start, tz.as_deref());
        let last = crate::download::all_day_day(end, tz.as_deref()).max(first) + DAY;
        let day = |ms: f64| iso(ms).get(..10).unwrap_or("").to_string();
        return Ok((day(first), day(last)));
    }
    Ok((iso(start), iso(end)))
}

fn cut(v: Option<&Value>, max: usize) -> Option<Value> {
    v.filter(|x| !x.is_null())
        .map(|x| json!(js_slice(&js_string(Some(x)), max)))
}

/// `POST /api/v1/ha/calendar` `{ op, calendar, id, event }`: a phone adds, changes or deletes an event where allowed.
pub fn edit_calendar_event(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    app.per_person(&person, "ha", 30, 60_000)?;
    let b = c.body.clone();
    let op = text(b.get("op"));
    let calendar = text(b.get("calendar"));
    let mut ha = match cfg(&app)? {
        Some(h) if h.get("calendarSync").is_some_and(crate::web::truthy) => h,
        _ => {
            return Err(HttpError::new(
                409,
                "ha-off",
                "Home Assistant calendars aren't turned on.",
            ))
        }
    };
    if !can_use(&*app.store()?, &person)? {
        return Err(HttpError::new(
            403,
            "ha-access",
            "An admin hasn't given you Home Assistant on this server.",
        ));
    }
    let entity = ha
        .get("calendars")
        .and_then(Value::as_object)
        .and_then(|m| {
            m.iter()
                .find(|(e, cal)| {
                    cal_record(e) == calendar && cal.get("on").is_some_and(crate::web::truthy)
                })
                .map(|(e, _)| e.clone())
        });
    let Some(entity) = entity else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That isn't a Home Assistant calendar on this server.",
        ));
    };
    let f = ha
        .get("calendars")
        .and_then(|m| m.get(&entity))
        .and_then(|x| x.get("features"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let why = "Home Assistant can only read this calendar, so it can't be changed from here.";
    let d = b
        .get("event")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));
    let title = cut(d.get("title"), 500)
        .filter(|t| t.as_str().is_some_and(|s| !s.is_empty()))
        .unwrap_or(json!("Event"));
    if op == "create" {
        if f & 1 == 0 {
            return Err(HttpError::new(403, "ha-read-only", why));
        }
        let (st, en) = times_of(&d)?;
        let mut body = json!({ "entity_id": entity, "summary": title });
        put_if(
            &mut body,
            "description",
            cut(d.get("notes"), 20000).as_ref(),
        );
        put_if(&mut body, "location", cut(d.get("location"), 500).as_ref());
        if d.get("allDay").is_some_and(crate::web::truthy) {
            crate::json::set(&mut body, "start_date", json!(st));
            crate::json::set(&mut body, "end_date", json!(en));
        } else {
            crate::json::set(&mut body, "start_date_time", json!(st));
            crate::json::set(&mut body, "end_date_time", json!(en));
        }
        call(
            &app,
            &ha,
            "POST",
            "/api/services/calendar/create_event",
            Some(&body),
            None,
        )?;
    } else {
        let id = b
            .get("id")
            .map_or_else(|| "undefined".to_string(), |v| tmpl(Some(v)));
        let id = if b.get("id").is_none_or(Value::is_null) {
            String::new()
        } else {
            id
        };
        let data = {
            let s = app.store()?;
            s.get_record("events", &id)?
                .filter(|r| !r.deleted)
                .and_then(|r| s.read_data(&r))
        };
        let Some(data) = data.filter(|x| {
            id.starts_with(&event_prefix(&entity)) && x.get("uid").is_some_and(crate::web::truthy)
        }) else {
            return Err(HttpError::new(
                404,
                "not-found",
                "That event isn't in Home Assistant any more.",
            ));
        };
        let mut which = json!({ "entity_id": entity, "uid": data.get("uid") });
        if let Some(r) = data.get("recurrenceId").filter(|v| crate::web::truthy(v)) {
            crate::json::set(&mut which, "recurrence_id", r.clone());
        }
        let msg = |ty: &str, extra: Option<Value>| {
            let mut m = json!({ "type": ty });
            if let Value::Object(w) = &which {
                for (k, v) in w {
                    crate::json::set(&mut m, k, v.clone());
                }
            }
            if let Some(e) = extra {
                crate::json::set(&mut m, "event", e);
            }
            m
        };
        if op == "delete" {
            if f & 2 == 0 {
                return Err(HttpError::new(403, "ha-read-only", why));
            }
            ws(&app, &ha, msg("calendar/event/delete", None))?;
        } else if op == "update" {
            if f & 4 == 0 {
                return Err(HttpError::new(403, "ha-read-only", why));
            }
            let (st, en) = times_of(&d)?;
            let ev = json!({ "summary": title, "dtstart": st, "dtend": en, "description": cut(d.get("notes"), 20000).unwrap_or(json!("")), "location": cut(d.get("location"), 500).unwrap_or(json!("")) });
            ws(&app, &ha, msg("calendar/event/update", Some(ev)))?;
        } else {
            return Err(HttpError::new(400, "op", "Say create, update or delete."));
        }
    }
    let mut did = 0;
    sync_calendars(&app, &mut ha, &mut did)?;
    save(&app, Some(&ha))?;
    Ok(Answer::Json(json!({ "ok": true })))
}

// ---------------------------------------------------------------- Home Assistant for apps (Plenty Clock)

fn control_entity(e: &str) -> bool {
    CONTROL_DOMAINS
        .iter()
        .any(|d| is_entity(e, d) && e.len() <= d.len() + 101)
}

fn domain_of(e: &str) -> &str {
    e.split('.').next().unwrap_or("")
}

fn name_of(x: &Value) -> String {
    let e = text(x.get("entity_id"));
    js_slice(
        &x.get("attributes")
            .and_then(|a| a.get("friendly_name"))
            .filter(|v| !v.is_null())
            .map_or(e, |v| js_string(Some(v))),
        100,
    )
}

/// `GET /api/v1/web/ha/entities`: everything an admin could tick, and which are ticked.
pub fn controllable(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let Some(ha) = cfg(&app)? else {
        return Err(HttpError::new(
            409,
            "ha-off",
            "Connect Home Assistant first.",
        ));
    };
    let ticked = control_of(&ha);
    let all = arr(&call(&app, &ha, "GET", "/api/states", None, None)?);
    let mut out: Vec<Value> = all
        .iter()
        .filter(|x| x.get("entity_id").and_then(Value::as_str).is_some_and(control_entity))
        .map(|x| {
            let e = text(x.get("entity_id"));
            json!({ "entity": e, "name": name_of(x), "domain": domain_of(&e), "on": ticked.get(&e).is_some_and(crate::web::truthy) })
        })
        .collect();
    let idx = |v: &Value| {
        CONTROL_DOMAINS
            .iter()
            .position(|d| v.get("domain").and_then(Value::as_str) == Some(d))
            .unwrap_or(9)
    };
    out.sort_by(|a, b| {
        idx(a)
            .cmp(&idx(b))
            .then_with(|| crate::jsstr::locale_cmp(&text(a.get("name")), &text(b.get("name"))))
    });
    Ok(Answer::Json(json!({ "entities": out })))
}

fn for_phone(app: &App, person: &str) -> Result<Value, HttpError> {
    let s = app.store()?;
    let Some(ha) = cfg_s(&s)? else {
        return Err(HttpError::new(409, "ha-off", "Home Assistant isn't connected to Plenty Connect. An admin connects it on the server's Home Assistant tab."));
    };
    if !can_use(&s, person)? {
        return Err(HttpError::new(
            403,
            "ha-access",
            "An admin hasn't given you Home Assistant on this server.",
        ));
    }
    Ok(ha)
}

/// `GET /api/v1/ha/entities?domains=`: the ticked entities of the domains asked for.
pub fn app_entities(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    let ha = for_phone(&app, &person)?;
    let want: Vec<String> = match c.q("domains") {
        None | Some("") => CONTROL_DOMAINS.iter().map(|d| (*d).to_string()).collect(),
        Some(d) => d
            .split(',')
            .map(|x| js_trim(x).to_string())
            .filter(|x| !x.is_empty())
            .collect(),
    };
    if want.iter().any(|d| !CONTROL_DOMAINS.contains(&d.as_str())) {
        return Err(HttpError::new(
            400,
            "domains",
            "Ask for light, scene, script or switch.",
        ));
    }
    let ticked = control_of(&ha);
    let all = arr(&call(&app, &ha, "GET", "/api/states", None, None)?);
    let out: Vec<Value> = all
        .iter()
        .filter(|x| {
            let e = text(x.get("entity_id"));
            x.get("entity_id").is_some_and(Value::is_string)
                && control_entity(&e)
                && ticked.get(&e).is_some_and(crate::web::truthy)
                && want.iter().any(|d| d == domain_of(&e))
        })
        .map(|x| {
            let e = text(x.get("entity_id"));
            json!({ "entity": e, "name": name_of(x), "domain": domain_of(&e) })
        })
        .collect();
    Ok(Answer::Json(json!({ "entities": out })))
}

/// `POST /api/v1/ha/service`: turn a ticked light, scene, script or switch on (or off).
pub fn app_service(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    app.per_person(&person, "ha-control", 30, 60_000)?;
    let ha = for_phone(&app, &person)?;
    let b = c.body.clone();
    let domain = text(b.get("domain"));
    let service = text(b.get("service"));
    if !CONTROL_DOMAINS.contains(&domain.as_str()) {
        return Err(HttpError::new(
            400,
            "domain",
            "Only light, scene, script or switch.",
        ));
    }
    if !(service == "turn_on" || (service == "turn_off" && domain != "scene")) {
        return Err(HttpError::new(
            400,
            "service",
            if domain == "scene" {
                "A scene can only be turned on."
            } else {
                "Only turn_on or turn_off."
            },
        ));
    }
    let Some(Value::Object(data)) = b.get("data") else {
        return Err(HttpError::new(400, "data", "Send data: { entity_id }."));
    };
    let entity = data
        .get("entity_id")
        .and_then(Value::as_str)
        .filter(|e| e.starts_with(&format!("{domain}.")) && control_entity(e))
        .map(str::to_string);
    let Some(entity) = entity else {
        return Err(HttpError::new(
            400,
            "entity_id",
            format!("entity_id must be one {domain}."),
        ));
    };
    if !control_of(&ha).get(&entity).is_some_and(crate::web::truthy) {
        return Err(HttpError::new(403, "not-allowed", "An admin hasn't let apps use that. They can tick it on the server's Home Assistant tab."));
    }
    let mut out = json!({ "entity_id": entity });
    for (k, v) in data {
        if k == "entity_id" {
            continue;
        }
        if domain != "light"
            || service != "turn_on"
            || !(k == "brightness_pct" || k == "transition")
        {
            return Err(HttpError::new(
                400,
                "data",
                format!("{k} can't be sent here."),
            ));
        }
        let Some(n) = v.as_f64().filter(|n| n.is_finite()) else {
            return Err(HttpError::new(
                400,
                k.as_str(),
                format!("{k} must be a number."),
            ));
        };
        if k == "brightness_pct" && (n.fract() != 0.0 || !(0.0..=100.0).contains(&n)) {
            return Err(HttpError::new(
                400,
                k.as_str(),
                "brightness_pct is a whole number from 0 to 100.",
            ));
        }
        if k == "transition" && !(0.0..=7200.0).contains(&n) {
            return Err(HttpError::new(
                400,
                k.as_str(),
                "transition is 0 to 7200 seconds.",
            ));
        }
        crate::json::set(&mut out, k, crate::json::js_numbers(json!(n)));
    }
    call(
        &app,
        &ha,
        "POST",
        &format!("/api/services/{domain}/{service}"),
        Some(&out),
        None,
    )?;
    app.store()?.note(
        "ha-control",
        &json!({ "person": person, "entity": entity, "service": service }),
    )?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `POST /api/v1/ha/event`: fire a `plenty_*` event with flat data; the server says whose it is.
pub fn app_event(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    app.per_person(&person, "ha-control", 30, 60_000)?;
    let ha = for_phone(&app, &person)?;
    let b = c.body.clone();
    let ty = text(b.get("type"));
    let tail = ty.strip_prefix("plenty_").unwrap_or("");
    if !ty.starts_with("plenty_")
        || tail.is_empty()
        || tail.len() > 40
        || !tail.bytes().all(|x| x.is_ascii_lowercase() || x == b'_')
    {
        return Err(HttpError::new(
            400,
            "type",
            "The event type must start with plenty_ (lower-case letters and _).",
        ));
    }
    let data = b
        .get("data")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));
    let Value::Object(fields) = &data else {
        return Err(HttpError::new(400, "data", "Event data is a flat object."));
    };
    let mut out = json!({});
    for (k, v) in fields {
        if k.is_empty()
            || k.len() > 40
            || !k.bytes().all(|x| x.is_ascii_alphanumeric() || x == b'_')
        {
            return Err(HttpError::new(
                400,
                "data",
                "Event data names are letters, digits and _ (up to 40).",
            ));
        }
        if !(v.is_string() || v.is_boolean() || v.as_f64().is_some_and(f64::is_finite)) {
            return Err(HttpError::new(
                400,
                "data",
                "Event data values are words, numbers or true/false (nothing inside them).",
            ));
        }
        if k != "person" {
            crate::json::set(&mut out, k, v.clone());
        }
    }
    if crate::json::stringify(&data).len() >= 2048 {
        return Err(HttpError::new(
            413,
            "too-big",
            "Event data must be under 2 KB.",
        ));
    }
    let name = app
        .store()?
        .person(&person)?
        .map_or_else(|| "Someone".to_string(), |p| p.name);
    crate::json::set(&mut out, "person", json!(name));
    call(
        &app,
        &ha,
        "POST",
        &format!("/api/events/{ty}"),
        Some(&out),
        None,
    )?;
    app.store()?
        .note("ha-event", &json!({ "person": person, "type": ty }))?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// What a phone is told when tag scans aren't allowed (`ha-tags-off`).
const TAGS_OFF: &str = "Tag scans through Plenty Connect are off. An admin can turn them on in Plenty Connect's Home Assistant settings.";

/// `POST /api/v1/ha/tag` `{ tag }` (0.34.0, feature `ha-tags`, Plenty Code Scanner): a Home Assistant tag read on a
/// phone, passed on to Home Assistant as a tag scan (its `tag_scanned` event, which tag automations listen for), with
/// whose phone read it. Only when an admin has ticked "Allow tag scans"; otherwise 403 `ha-tags-off`.
pub fn app_tag(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let person = dev.person.clone();
    app.per_person(&person, "ha-control", 30, 60_000)?;
    if !tags_on(cfg(&app)?.as_ref()) {
        return Err(HttpError::new(403, "ha-tags-off", TAGS_OFF));
    }
    let ha = for_phone(&app, &person)?;
    let tag = match c.body.get("tag") {
        Some(Value::String(t)) => js_trim(t).to_string(),
        _ => String::new(),
    };
    if tag.is_empty() || tag.chars().count() > 200 || tag.chars().any(char::is_control) {
        return Err(HttpError::new(
            400,
            "tag",
            "That isn't a Home Assistant tag: its id is missing or too long.",
        ));
    }
    let name = app
        .store()?
        .person(&person)?
        .map_or_else(|| "Someone".to_string(), |p| p.name);
    call(
        &app,
        &ha,
        "POST",
        "/api/events/tag_scanned",
        Some(&json!({ "tag_id": tag, "person": name, "device": dev.name })),
        None,
    )?;
    app.store()?
        .note("ha-tag", &json!({ "person": person, "device": dev.id }))?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// A POST to Home Assistant for another part of the server (Plenty Find's presence and events): `Ok(false)` when
/// Home Assistant isn't connected. The store isn't held while Home Assistant answers.
pub fn post(app: &App, path: &str, body: &Value) -> Result<bool, HttpError> {
    let Some(ha) = cfg(app)? else {
        return Ok(false);
    };
    if !ha.get("url").is_some_and(crate::web::truthy)
        || !ha.get("token").is_some_and(crate::web::truthy)
    {
        return Ok(false);
    }
    call(app, &ha, "POST", path, Some(body), None)?;
    Ok(true)
}

/// Every entity's state, for Plants' soil sensors (`states`): `None` when Home Assistant isn't connected.
pub fn states(app: &App) -> Result<Option<Vec<Value>>, HttpError> {
    let Some(ha) = cfg(app)? else { return Ok(None) };
    if !ha.get("url").is_some_and(crate::web::truthy)
        || !ha.get("token").is_some_and(crate::web::truthy)
    {
        return Ok(None);
    }
    Ok(Some(arr(&call(
        app,
        &ha,
        "GET",
        "/api/states",
        None,
        None,
    )?)))
}

/// The address and token, for the Restock inside (`linkForRestock`): never sent anywhere else.
pub fn link_for_restock(s: &Store) -> Option<Value> {
    let ha = cfg_s(s).ok().flatten()?;
    let url = ha.get("url").filter(|v| crate::web::truthy(v))?.clone();
    let t = token(s, &ha).filter(|t| !t.is_empty())?;
    Some(json!({ "url": url, "token": t }))
}

/// Whether Home Assistant is connected (`status().connected`).
pub fn connected(s: &Store) -> Result<bool, HttpError> {
    Ok(cfg_s(s)?.is_some())
}
