//! Plenty Refuel on the household's server (design handover §12.2; Declan's answers R2, R3 and R7): an admin sets
//! each state's key **once, for the whole household** (on the web page or in the Plenty Connect app's admin pages,
//! the way Home Assistant is set up), and the server fetches prices and chargers on a schedule, so phones never
//! need a key and NSW's free calls are spent once for everyone.
//!
//! - Feature `refuel-prices`: the keys (sealed, never sent to a phone), the schedule (the admin's interval, 15
//!   minutes unless changed; WA and Victoria once a day), stations and current prices, history as **changes only**
//!   (12 months unless changed; 0 keeps it until deleted), and the NSW budget (2,400 of the 2,500 free calls a
//!   month). Phones ask `GET /api/v1/refuel/sources|stations|prices|history|area`.
//! - Feature `refuel-chargers`: every open charger list (OpenStreetMap, Open Charge Map with the admin's key, the QLD,
//!   NSW and VIC government lists) merged once a week, `GET /api/v1/refuel/chargers?state=` with an ETag.
//! - Home Assistant sensors `sensor.plenty_refuel_<place>_<fuel>_cheapest` when an admin ticks them ([`sensors`]).
//!
//! Every request to a source and every parser is Plenty Refuel's own engine (the `refuel` crate, pinned in
//! Cargo.toml), so the app and the server read each state the same way. The admin's settings are the meta entry
//! `refuel` (so `plenty.db`'s schema stays Node's); the data is `refuel.db` ([`db`]), the server's own, never
//! counted towards anyone's storage. Nothing is fetched until an admin turns a state on.

pub mod chargers;
pub mod db;
pub mod fetch;
pub mod sensors;

use crate::api::{Answer, Ctx};
use crate::app::App;
use crate::error::HttpError;
use plenty_crypto::atrest;
use plenty_crypto::encoding::{b64u, unb64u};
use refuel::geo::State;
use refuel::sources::{fuel_sources, Access, FuelSource};
use refuel::words::w;
use serde_json::{json, Map, Value};
use std::sync::Mutex;

/// A minute, an hour and a day in ms.
pub const MIN: i64 = 60_000;
/// An hour.
pub const HOUR: i64 = 60 * MIN;
/// A day.
pub const DAY: i64 = 24 * HOUR;
/// The refresh choices (minutes); 15 unless an admin changes it.
pub const INTERVALS: [i64; 3] = [15, 30, 60];
/// History kept unless an admin changes it (months; 0 = until deleted).
pub const HISTORY_MONTHS: i64 = 12;
/// A month, for history (an average one).
const MONTH: i64 = 2_629_746_000;
/// The meta entry.
const META: &str = "refuel";

/// One fetch at a time (the minute's work, Refresh now, a key just saved).
static RUNNING: Mutex<()> = Mutex::new(());

// ---------------------------------------------------------------- the admin's settings (meta `refuel`)

/// The settings as kept (`{}` before an admin has touched them).
pub fn cfg(app: &App) -> Result<Value, HttpError> {
    Ok(app
        .store()?
        .meta_get(META)?
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({})))
}

/// Changes the settings in one go, read and written under one lock (so a fetch's notes never undo an admin's change
/// made meanwhile).
pub fn update(app: &App, f: impl FnOnce(&mut Value)) -> Result<Value, HttpError> {
    let s = app.store()?;
    let mut c = s
        .meta_get(META)?
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    f(&mut c);
    s.meta_set(META, &c)?;
    Ok(c)
}

/// A state's entry in the settings (`{}` when there's none).
pub fn state_cfg<'a>(c: &'a Value, id: &str) -> Option<&'a Value> {
    c.get("states").and_then(|s| s.get(id))
}

/// A state's entry to change, made when it isn't there.
pub fn state_mut<'a>(c: &'a mut Value, id: &str) -> Option<&'a mut Map<String, Value>> {
    let root = c.as_object_mut()?;
    let states = root
        .entry("states")
        .or_insert_with(|| json!({}))
        .as_object_mut()?;
    states
        .entry(id)
        .or_insert_with(|| json!({}))
        .as_object_mut()
}

/// A number from the settings.
pub fn num(v: Option<&Value>, key: &str) -> Option<i64> {
    v.and_then(|x| x.get(key)).and_then(Value::as_i64)
}

/// The refresh interval (minutes).
pub fn interval(c: &Value) -> i64 {
    num(Some(c), "interval")
        .filter(|m| INTERVALS.contains(m))
        .unwrap_or(15)
}

/// History kept (months; 0 = until deleted).
pub fn history_months(c: &Value) -> i64 {
    num(Some(c), "historyMonths")
        .filter(|m| (0..=120).contains(m))
        .unwrap_or(HISTORY_MONTHS)
}

/// Seals a key for the settings.
fn seal(app: &App, label: &str, plain: &str) -> Result<String, HttpError> {
    Ok(b64u(&atrest::seal(
        app.store()?.key(),
        plain.as_bytes(),
        &format!("refuel/{label}"),
    )))
}

/// Opens a sealed key (empty when there's none or it can't be read).
pub fn unseal(app: &App, label: &str, sealed: Option<&Value>) -> String {
    let Some(blob) = sealed
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .and_then(|s| unb64u(s).ok())
    else {
        return String::new();
    };
    let Ok(s) = app.store() else {
        return String::new();
    };
    atrest::open(s.key(), &blob, &format!("refuel/{label}"))
        .ok()
        .map(|p| String::from_utf8_lossy(&p).into_owned())
        .unwrap_or_default()
}

/// The key's fields for a source: `key` (QLD, SA, Victoria), `key` and `secret` (NSW), none (WA, NT).
pub fn fields(src: &FuelSource) -> Vec<(&'static str, String)> {
    match src.access {
        Access::Token => vec![("key", w("rf_field_token"))],
        Access::KeyAndSecret => vec![("key", w("rf_field_key")), ("secret", w("rf_field_secret"))],
        Access::ConsumerId => vec![("key", w("rf_field_consumer_id"))],
        Access::Open | Access::NotOffered => Vec::new(),
    }
}

/// Whether a source has every key it needs.
pub fn has_keys(src: &FuelSource, st: Option<&Value>) -> bool {
    fields(src).iter().all(|(f, _)| {
        st.and_then(|s| s.get(*f))
            .and_then(Value::as_str)
            .is_some_and(|k| !k.is_empty())
    })
}

/// Whether the server fetches a source: its keys are set and it isn't switched off (WA, with no key, is off until
/// an admin turns it on).
pub fn is_on(src: &FuelSource, st: Option<&Value>) -> bool {
    let on = st.and_then(|s| s.get("on")).and_then(Value::as_bool);
    match src.access {
        Access::NotOffered => false,
        Access::Open => on == Some(true),
        _ => has_keys(src, st) && on != Some(false),
    }
}

/// A source's status: `not-offered` (the NT), `not-set` (no key yet), `off`, `waiting` (on, not fetched yet),
/// `live`, or `error` (the last try failed; its words are beside it).
pub fn status_of(src: &FuelSource, st: Option<&Value>) -> &'static str {
    if src.access == Access::NotOffered {
        "not-offered"
    } else if src.access != Access::Open && !has_keys(src, st) {
        "not-set"
    } else if !is_on(src, st) {
        "off"
    } else if st
        .and_then(|s| s.get("error"))
        .and_then(Value::as_str)
        .is_some_and(|e| !e.is_empty())
    {
        "error"
    } else if num(st, "lastOk").is_some() {
        "live"
    } else {
        "waiting"
    }
}

/// The source with this id.
pub fn source(id: &str) -> Option<FuelSource> {
    fuel_sources().into_iter().find(|s| s.id == id)
}

/// A state from `?state=` (`QLD`, `nsw`…).
fn state_q(c: &Ctx) -> Result<State, HttpError> {
    c.q("state").and_then(State::parse).ok_or_else(|| {
        HttpError::new(
            400,
            "state",
            "Say which state: QLD, NSW, ACT, VIC, TAS, SA, WA or NT.",
        )
    })
}

fn opt_num(c: &Ctx, k: &str) -> Result<Option<f64>, HttpError> {
    match c.q(k) {
        None | Some("") => Ok(None),
        Some(v) => v
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .map(Some)
            .ok_or_else(|| HttpError::new(400, k, format!("{k} must be a number."))),
    }
}

fn open_db(app: &App) -> Result<Option<db::Db>, HttpError> {
    let dir = app.store()?.dir.clone();
    Ok(db::Db::open(&dir, false)?)
}

/// The answer's ETag; `true` when the phone already has this version (answer 304).
fn etag_matches(c: &mut Ctx, tag: &str) -> bool {
    c.set_header("etag", tag.to_string());
    c.header("if-none-match")
        .is_some_and(|h| h.split(',').any(|t| t.trim() == tag))
}

// ---------------------------------------------------------------- phones (feature `refuel-prices`)

/// The NSW budget's line for this month ("NSW: slowed to save this month's calls"), and the calls used.
pub fn nsw_line(app: &App, c: &Value) -> (Option<String>, u32) {
    let key = unseal(
        app,
        "nsw/key",
        state_cfg(c, "nsw").and_then(|s| s.get("key")),
    );
    if key.is_empty() {
        return (None, 0);
    }
    let now = app.clock.now();
    let b = refuel::budget::nsw_read(c.get("nswBudget").and_then(Value::as_str).unwrap_or("{}"));
    let kid = refuel::budget::key_id(&key);
    let (month, _) = refuel::budget::month_of(now);
    let sp = refuel::budget::nsw_spacing(&b, &kid, now, interval(c) * MIN);
    (
        refuel::budget::nsw_words(&sp, &b, &kid, now),
        b.used(&kid, &month),
    )
}

/// `GET /api/v1/refuel/sources`: every state, what this server has and how it's going. Never a key.
pub fn sources(c: &mut Ctx) -> Result<Answer, HttpError> {
    let cfg = cfg(&c.app)?;
    let db = open_db(&c.app)?;
    let list: Vec<Value> = fuel_sources()
        .iter()
        .map(|src| {
            let st = state_cfg(&cfg, src.id);
            let status = status_of(src, st);
            let mut o = json!({
                "id": src.id,
                "name": w(src.name),
                "states": src.states.iter().map(|s| s.code()).collect::<Vec<_>>(),
                "status": status,
                "has": num(st, "lastOk").is_some() && is_on(src, st),
                "every": match src.id { "wa" | "vic" => 24 * 60, _ => interval(&cfg) },
                "updated": num(st, "lastOk"),
                "stations": db.as_ref().and_then(|d| d.station_count(src.id).ok()).unwrap_or(0),
                "credit": w(src.credit),
                "report": src.report,
            });
            if status == "error" {
                crate::json::set(
                    &mut o,
                    "error",
                    st.and_then(|s| s.get("error"))
                        .cloned()
                        .unwrap_or(Value::Null),
                );
            }
            o
        })
        .collect();
    let (line, used) = nsw_line(&c.app, &cfg);
    let ch = cfg.get("chargers");
    Ok(Answer::Json(json!({
        "sources": list,
        "nsw": { "used": used, "target": refuel::budget::NSW_TARGET, "limit": refuel::budget::NSW_LIMIT, "line": line },
        "chargers": {
            "on": ch.and_then(|x| x.get("on")).and_then(Value::as_bool).unwrap_or(false),
            "updated": num(ch, "lastOk"),
            "count": db.as_ref().and_then(|d| d.charger_count().ok()).unwrap_or(0),
        },
        "historyMonths": history_months(&cfg),
        "now": c.app.clock.now(),
    })))
}

/// `GET /api/v1/refuel/stations?state=`: a state's stations, with an ETag.
pub fn stations(c: &mut Ctx) -> Result<Answer, HttpError> {
    let state = state_q(c)?;
    let Some(db) = open_db(&c.app)? else {
        return Ok(Answer::Json(
            json!({ "state": state.code(), "stations": [] }),
        ));
    };
    let body = db.stations_json(state.code())?;
    let tag = db::etag(body.as_bytes());
    if etag_matches(c, &tag) {
        return Ok(Answer::NotModified);
    }
    let list: Value = serde_json::from_str(&body).unwrap_or_else(|_| json!([]));
    Ok(Answer::Json(
        json!({ "state": state.code(), "stations": list }),
    ))
}

/// `GET /api/v1/refuel/prices?state=&since=`: a state's prices that changed after `since` (the `now` of the last
/// answer; none or 0 for all of them).
pub fn prices(c: &mut Ctx) -> Result<Answer, HttpError> {
    let state = state_q(c)?;
    #[allow(clippy::cast_possible_truncation)]
    let since = opt_num(c, "since")?.unwrap_or(0.0).max(0.0) as i64;
    let now = c.app.clock.now();
    let list = match open_db(&c.app)? {
        Some(db) => db.prices_since(state.code(), since)?,
        None => Vec::new(),
    };
    Ok(Answer::Json(
        json!({ "state": state.code(), "now": now, "prices": list }),
    ))
}

fn fuel_q(c: &Ctx) -> Result<refuel::fuel::Fuel, HttpError> {
    match c.q("fuel") {
        None | Some("") => Ok(refuel::fuel::Fuel::U91),
        Some(f) => db::fuel_of(f).ok_or_else(|| {
            HttpError::new(
                400,
                "fuel",
                "That isn't a fuel: u91, u95, u98, e10, e85, diesel, premium_diesel or lpg.",
            )
        }),
    }
}

fn days_q(c: &Ctx, max: f64) -> Result<i64, HttpError> {
    let d = opt_num(c, "days")?.unwrap_or(30.0);
    if !(1.0..=max).contains(&d) {
        return Err(HttpError::new(400, "days", format!("days is 1 to {max}.")));
    }
    #[allow(clippy::cast_possible_truncation)]
    Ok(d.round() as i64)
}

/// `GET /api/v1/refuel/history?station=&fuel=&days=`: one station's changes for a fuel (the one in effect at the
/// start first).
pub fn history(c: &mut Ctx) -> Result<Answer, HttpError> {
    let station = c.q("station").unwrap_or("").to_string();
    if station.is_empty() || station.len() > 200 {
        return Err(HttpError::new(
            400,
            "station",
            "Say which station (its id, like qld:61401234).",
        ));
    }
    let fuel = fuel_q(c)?;
    let days = days_q(c, 3660.0)?;
    let now = c.app.clock.now();
    let rows = match open_db(&c.app)? {
        Some(db) => db.history(&station, fuel, now - days * DAY)?,
        None => Vec::new(),
    };
    Ok(Answer::Json(json!({
        "station": station,
        "fuel": db::fuel_id(fuel),
        "changes": rows.iter().map(|(at, p)| json!({ "at": at, "price": p })).collect::<Vec<_>>(),
    })))
}

/// `GET /api/v1/refuel/area?lat=&lon=&km=&fuel=&days=`: each day's average, lowest, highest and cheapest station
/// around a place (Trends). It's the household's own server, so a position is fine here; it's never kept.
pub fn area(c: &mut Ctx) -> Result<Answer, HttpError> {
    let (Some(lat), Some(lon)) = (opt_num(c, "lat")?, opt_num(c, "lon")?) else {
        return Err(HttpError::new(400, "lat", "Say where: lat and lon."));
    };
    if !(-45.0..=-9.0).contains(&lat) || !(112.0..=155.0).contains(&lon) {
        return Err(HttpError::new(400, "lat", "That place isn't in Australia."));
    }
    let km = opt_num(c, "km")?.unwrap_or(5.0);
    if !(0.5..=50.0).contains(&km) {
        return Err(HttpError::new(400, "km", "km is 0.5 to 50."));
    }
    let fuel = fuel_q(c)?;
    let days = days_q(c, 366.0)?;
    let now = c.app.clock.now();
    let near = State::near(lat, lon);
    let zone = near.first().map_or("Australia/Sydney", |s| s.zone());
    let Some(db) = open_db(&c.app)? else {
        return Ok(Answer::Json(
            json!({ "fuel": db::fuel_id(fuel), "km": km, "stations": 0, "days": [] }),
        ));
    };
    let mut around = Vec::new();
    for s in &near {
        for st in db.stations(s.code())? {
            if refuel::geo::km(lat, lon, st.lat, st.lon) <= km
                && !around
                    .iter()
                    .any(|x: &refuel::prices::Station| x.id == st.id)
            {
                around.push(st);
            }
        }
    }
    let ends = day_ends(now, days, zone);
    let from = ends.first().map_or(now, |(_, e)| e - DAY);
    let mut changes = Vec::new();
    for st in &around {
        for (at, price) in db.history(&st.id, fuel, from)? {
            changes.push(refuel::history::Change {
                station: st.id.clone(),
                fuel,
                price,
                from: at,
            });
        }
    }
    let h = refuel::history::History::from_rows(&changes);
    let ids: Vec<String> = around.iter().map(|s| s.id.clone()).collect();
    let out: Vec<Value> = ends
        .iter()
        .filter_map(|(date, end)| {
            let d = h.day(&ids, fuel, (*end).min(now))?;
            let st = around.iter().find(|s| s.id == d.cheapest);
            Some(json!({
                "date": date,
                "average": d.average,
                "low": d.low,
                "high": d.high,
                "cheapest": { "id": d.cheapest, "name": st.map(|s| s.name.clone()), "brand": st.map(|s| s.brand.clone()) },
            }))
        })
        .collect();
    Ok(Answer::Json(
        json!({ "fuel": db::fuel_id(fuel), "km": km, "stations": around.len(), "days": out }),
    ))
}

/// The last `days` days in a zone, oldest first: (date, the ms its day ends).
fn day_ends(now: i64, days: i64, zone: &str) -> Vec<(String, i64)> {
    let tz = jiff::tz::TimeZone::get(zone).unwrap_or(jiff::tz::TimeZone::UTC);
    let Ok(ts) = jiff::Timestamp::from_millisecond(now) else {
        return Vec::new();
    };
    let today = ts.to_zoned(tz.clone()).date();
    (0..days)
        .rev()
        .filter_map(|i| {
            let d = today.checked_sub(jiff::Span::new().days(i)).ok()?;
            let next = d.tomorrow().ok()?;
            let end = next.to_zoned(tz.clone()).ok()?.timestamp().as_millisecond();
            Some((d.to_string(), end))
        })
        .collect()
}

/// `GET /api/v1/refuel/chargers?state=` (feature `refuel-chargers`): the state's merged charger list, with an ETag.
pub fn chargers_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let state = state_q(c)?;
    let got = match open_db(&c.app)? {
        Some(db) => db.chargers(state.code())?,
        None => None,
    };
    let Some((data, tag, at)) = got else {
        return Ok(Answer::Json(
            json!({ "state": state.code(), "updated": null, "chargers": [] }),
        ));
    };
    if etag_matches(c, &tag) {
        return Ok(Answer::NotModified);
    }
    let list: Value = serde_json::from_str(&data).unwrap_or_else(|_| json!([]));
    Ok(Answer::Json(
        json!({ "state": state.code(), "updated": at, "chargers": list }),
    ))
}

// ---------------------------------------------------------------- the web page and the app's admin pages

/// What an admin sees: a row a state with its how-to (the words are Refuel's own, so they match the app), the
/// chargers, Home Assistant's sensors and the NSW counter. Whether a key is set, never the key.
pub fn web_status(app: &App) -> Result<Value, HttpError> {
    let c = cfg(app)?;
    let db = {
        let dir = app.store()?.dir.clone();
        db::Db::open(&dir, false)?
    };
    let states: Vec<Value> = fuel_sources()
        .iter()
        .map(|src| {
            let st = state_cfg(&c, src.id);
            let status = status_of(src, st);
            json!({
                "id": src.id,
                "name": w(src.name),
                "states": src.states.iter().map(|s| s.code()).collect::<Vec<_>>(),
                "status": status,
                "statusWords": status_words(status),
                "line": row_line(src.id),
                "error": if status == "error" { st.and_then(|s| s.get("error")).cloned().unwrap_or(Value::Null) } else { Value::Null },
                "on": is_on(src, st),
                "set": has_keys(src, st),
                "fields": fields(src).iter().map(|(n, l)| json!({ "name": n, "label": l })).collect::<Vec<_>>(),
                "every": match src.id { "wa" | "vic" => 24 * 60, _ => interval(&c) },
                "lastOk": num(st, "lastOk"),
                "lastTry": num(st, "lastTry"),
                "stations": db.as_ref().and_then(|d| d.station_count(src.id).ok()).unwrap_or(0),
                "outline": src.outline.iter().map(|k| w(k)).collect::<Vec<_>>(),
                "steps": src.steps.iter().map(|k| w(k)).collect::<Vec<_>>(),
                "signup": src.signup,
                "signupWords": w(if src.access == Access::NotOffered { "rf_open_myfuel" } else { "rf_open_signup" }),
                "credit": w(src.credit),
                "report": src.report,
            })
        })
        .collect();
    let (line, used) = nsw_line(app, &c);
    let ch = c.get("chargers");
    let ha = c.get("ha");
    let ha_linked = crate::ha::connected(&*app.store()?)?;
    Ok(json!({
        "states": states,
        "interval": interval(&c),
        "intervals": INTERVALS,
        "historyMonths": history_months(&c),
        "historyRows": db.as_ref().and_then(|d| d.history_count().ok()).unwrap_or(0),
        "nsw": { "used": used, "target": refuel::budget::NSW_TARGET, "limit": refuel::budget::NSW_LIMIT, "line": line },
        "chargers": {
            "on": ch.and_then(|x| x.get("on")).and_then(Value::as_bool).unwrap_or(false),
            "osm": ch.and_then(|x| x.get("osm")).and_then(Value::as_bool).unwrap_or(true),
            "gov": ch.and_then(|x| x.get("gov")).and_then(Value::as_bool).unwrap_or(true),
            "ocmKeySet": ch.and_then(|x| x.get("ocmKey")).and_then(Value::as_str).is_some_and(|k| !k.is_empty()),
            "lastOk": num(ch, "lastOk"),
            "error": ch.and_then(|x| x.get("error")).cloned().unwrap_or(Value::Null),
            "count": db.as_ref().and_then(|d| d.charger_count().ok()).unwrap_or(0),
            "sources": ch.and_then(|x| x.get("sources")).cloned().unwrap_or_else(|| json!({})),
            "ocmSignup": OCM_SIGNUP,
            "ocmSteps": OCM_STEPS,
        },
        "ha": {
            "on": ha.and_then(|x| x.get("on")).and_then(Value::as_bool).unwrap_or(false),
            "linked": ha_linked,
            "fuels": sensors::fuels(&c).iter().map(|f| db::fuel_id(*f)).collect::<Vec<_>>(),
            "km": sensors::km(&c),
        },
        "footer": WEB_FOOTER,
    }))
}

/// Open Charge Map's page about its API and keys.
pub const OCM_SIGNUP: &str = "https://openchargemap.org/site/develop/api";
/// Open Charge Map's how-to (Refuel's words have none yet: its phone key box is on Charger maps).
pub const OCM_STEPS: [&str; 3] = [
    "Open Open Charge Map (the button below) and sign in, or make a free account.",
    "Go to My Profile, then My Apps, and register an app. Give it any name (for example \"Plenty Connect\").",
    "Copy its API key, paste it in the box below and select Save.",
];

/// Under the states, on the web page and in the app.
pub const WEB_FOOTER: &str = "Keys stay on this server and are never sent to phones. Phones with Plenty Refuel get every state's prices from here, so nobody in the household needs a key of their own.";

/// A status's words, as Refuel says them.
pub fn status_words(status: &str) -> String {
    match status {
        "live" => w("rf_status_live"),
        "not-set" => w("rf_status_add_key"),
        "off" => w("rf_status_off"),
        "not-offered" => w("rf_status_not_offered"),
        "error" => w("rf_status_problem"),
        _ => "Starting".into(),
    }
}

/// The line under a state's row: its limits said plainly (Refuel's own words).
pub fn row_line(id: &str) -> String {
    match id {
        "vic" => w("rf_fuel_data_vic_line"),
        "nt" => w("rf_fuel_data_nt_line"),
        "wa" => w("rf_fuel_data_wa_line"),
        "nsw" => w("rf_fuel_data_nsw_line"),
        _ => w("rf_fuel_data_add_line"),
    }
}

/// `GET /api/v1/web/refuel`.
pub fn web_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    Ok(Answer::Json(web_status(&c.app)?))
}

fn key_text(v: Option<&Value>, what: &str) -> Result<Option<String>, HttpError> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.len() > 300 || t.chars().any(char::is_control) {
                return Err(HttpError::new(
                    400,
                    what,
                    "That doesn't look like a key. Copy it again from the email or the website.",
                ));
            }
            Ok(Some(t.to_string()))
        }
        Some(_) => Err(HttpError::new(400, what, "Paste the key as text.")),
    }
}

/// `PUT /api/v1/web/refuel/states/<id>`: a state's keys (`key`, and `secret` for NSW; empty takes them off) and
/// whether it's on. A state just set is fetched straight away, so its status says whether the key works.
pub fn web_put_state(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let Some(src) = source(&id) else {
        return Err(HttpError::new(404, "not-found", "There's no such state."));
    };
    if src.access == Access::NotOffered {
        return Err(HttpError::new(400, "not-offered", w("rf_nt_gives")));
    }
    let key = key_text(c.body.get("key"), "key")?;
    let secret = key_text(c.body.get("secret"), "secret")?;
    if src.access == Access::KeyAndSecret {
        if let (Some(k), Some(s)) = (&key, &secret) {
            if k.is_empty() != s.is_empty() {
                return Err(HttpError::new(
                    400,
                    if k.is_empty() { "key" } else { "secret" },
                    "NSW needs both the API Key and the API Secret.",
                ));
            }
        } else if key.as_deref().is_some_and(|k| !k.is_empty())
            != secret.as_deref().is_some_and(|s| !s.is_empty())
        {
            return Err(HttpError::new(
                400,
                if key.is_some() { "secret" } else { "key" },
                "NSW needs both the API Key and the API Secret.",
            ));
        }
    }
    let on = c.body.get("on").and_then(Value::as_bool);
    let sealed_key = match &key {
        Some(k) if !k.is_empty() => Some(seal(&c.app, &format!("{id}/key"), k)?),
        _ => None,
    };
    let sealed_secret = match &secret {
        Some(s) if !s.is_empty() => Some(seal(&c.app, &format!("{id}/secret"), s)?),
        _ => None,
    };
    let fresh = key.as_deref().is_some_and(|k| !k.is_empty()) || on == Some(true);
    update(&c.app, |cfg| {
        if let Some(st) = state_mut(cfg, &id) {
            if let Some(k) = &key {
                // a new key starts again: its status, its token and NSW's call counting
                for f in ["error", "lastOk", "token", "tokenUntil", "next"] {
                    st.remove(f);
                }
                match &sealed_key {
                    Some(sk) => st.insert("key".into(), json!(sk)),
                    None if k.is_empty() => st.remove("key"),
                    None => None,
                };
            }
            if let Some(s) = &secret {
                match &sealed_secret {
                    Some(ss) => st.insert("secret".into(), json!(ss)),
                    None if s.is_empty() => st.remove("secret"),
                    None => None,
                };
            }
            if let Some(o) = on {
                st.insert("on".into(), json!(o));
                if o {
                    st.remove("next");
                }
            }
        }
    })?;
    {
        let mut s = c.app.store()?;
        let by = c.me.as_ref().map(|p| p.id.clone());
        s.note(
            "refuel-state",
            &json!({ "state": id, "by": by, "keySet": sealed_key.is_some(), "on": on }),
        )?;
    }
    if fresh {
        let cfg = cfg(&c.app)?;
        if is_on(&src, state_cfg(&cfg, &id)) {
            let _g = RUNNING
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            fetch::state(&c.app, &id, true);
        }
    }
    Ok(Answer::Json(web_status(&c.app)?))
}

/// `PATCH /api/v1/web/refuel`: the refresh interval, history kept, chargers and Home Assistant's sensors.
pub fn web_patch(c: &mut Ctx) -> Result<Answer, HttpError> {
    let b = c.body.clone();
    if let Some(i) = b.get("interval") {
        if !i.as_i64().is_some_and(|m| INTERVALS.contains(&m)) {
            return Err(HttpError::new(
                400,
                "interval",
                "Every 15, 30 or 60 minutes.",
            ));
        }
    }
    if let Some(m) = b.get("historyMonths") {
        if !m.as_i64().is_some_and(|m| (0..=120).contains(&m)) {
            return Err(HttpError::new(
                400,
                "historyMonths",
                "Keep history for 1 to 120 months, or 0 to keep it until it's deleted.",
            ));
        }
    }
    let ocm = key_text(b.pointer("/chargers/ocmKey"), "ocmKey")?;
    let sealed_ocm = match &ocm {
        Some(k) if !k.is_empty() => Some(seal(&c.app, "ocm/key", k)?),
        _ => None,
    };
    let fuels: Option<Vec<String>> = match b.pointer("/ha/fuels") {
        None => None,
        Some(Value::Array(a)) => {
            let mut out = Vec::new();
            for f in a {
                let Some(fuel) = f.as_str().and_then(db::fuel_of) else {
                    return Err(HttpError::new(400, "fuels", "That isn't a fuel: u91, u95, u98, e10, e85, diesel, premium_diesel or lpg."));
                };
                out.push(db::fuel_id(fuel));
            }
            Some(out)
        }
        Some(_) => return Err(HttpError::new(400, "fuels", "Fuels are a list.")),
    };
    if let Some(k) = b.pointer("/ha/km") {
        if !k.as_f64().is_some_and(|k| (0.5..=50.0).contains(&k)) {
            return Err(HttpError::new(400, "km", "Within 0.5 to 50 km."));
        }
    }
    let charger_on = b.pointer("/chargers/on").and_then(Value::as_bool);
    update(&c.app, |cfg| {
        let Some(root) = cfg.as_object_mut() else {
            return;
        };
        for k in ["interval", "historyMonths"] {
            if let Some(v) = b.get(k) {
                root.insert(k.into(), v.clone());
            }
        }
        if b.get("chargers").is_some() {
            let ch = root.entry("chargers").or_insert_with(|| json!({}));
            if let Some(ch) = ch.as_object_mut() {
                for k in ["on", "osm", "gov"] {
                    if let Some(v) = b
                        .pointer(&format!("/chargers/{k}"))
                        .filter(|v| v.is_boolean())
                    {
                        ch.insert(k.into(), v.clone());
                    }
                }
                if charger_on == Some(true) {
                    ch.remove("next");
                }
                match (&ocm, &sealed_ocm) {
                    (_, Some(s)) => {
                        ch.insert("ocmKey".into(), json!(s));
                        ch.remove("next");
                    }
                    (Some(k), None) if k.is_empty() => {
                        ch.remove("ocmKey");
                    }
                    _ => {}
                }
            }
        }
        if b.get("ha").is_some() {
            let ha = root.entry("ha").or_insert_with(|| json!({}));
            if let Some(ha) = ha.as_object_mut() {
                if let Some(v) = b.pointer("/ha/on").filter(|v| v.is_boolean()) {
                    ha.insert("on".into(), v.clone());
                }
                if let Some(f) = &fuels {
                    ha.insert("fuels".into(), json!(f));
                }
                if let Some(k) = b.pointer("/ha/km") {
                    ha.insert("km".into(), k.clone());
                }
                ha.remove("sent");
            }
        }
    })?;
    Ok(Answer::Json(web_status(&c.app)?))
}

/// `POST /api/v1/web/refuel/refresh`: fetches every state that's on now (and the chargers with `{chargers: true}`),
/// whatever the schedule says.
pub fn web_refresh(c: &mut Ctx) -> Result<Answer, HttpError> {
    let chargers = c.body.get("chargers").and_then(Value::as_bool) == Some(true);
    {
        let _g = RUNNING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        run(&c.app, true, chargers);
    }
    Ok(Answer::Json(web_status(&c.app)?))
}

// ---------------------------------------------------------------- the schedule

/// The minute's work: every state that's due, the history's pruning once a day, the chargers once a week, then
/// Home Assistant's sensors. Waits for a fetch already running (Refresh now, a key just saved), then sees what's
/// still due.
pub fn tick(app: &App) {
    let _g = RUNNING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run(app, false, false);
}

fn run(app: &App, force: bool, force_chargers: bool) {
    let Ok(c) = cfg(app) else { return };
    if c.as_object().is_none_or(Map::is_empty) {
        return;
    }
    let now = app.clock.now();
    let mut changed = false;
    for src in fuel_sources() {
        let st = state_cfg(&c, src.id);
        if !is_on(&src, st) {
            continue;
        }
        if force || num(st, "next").unwrap_or(0) <= now {
            changed |= fetch::state(app, src.id, force) > 0;
        }
    }
    let ch = c.get("chargers");
    if ch.and_then(|x| x.get("on")).and_then(Value::as_bool) == Some(true)
        && (force_chargers || num(ch, "next").unwrap_or(0) <= now)
    {
        chargers::refresh(app);
    }
    let months = history_months(&c);
    if months > 0 && num(Some(&c), "prunedAt").unwrap_or(0) + DAY <= now {
        if let Ok(Some(db)) = open_db(app) {
            let _ = db.prune(now - months * MONTH);
        }
        let _ = update(app, |cfg| crate::json::set(cfg, "prunedAt", json!(now)));
    }
    let ha_on = c.pointer("/ha/on").and_then(Value::as_bool) == Some(true);
    if ha_on && (changed || force || num(c.get("ha"), "at").unwrap_or(0) + HOUR <= now) {
        sensors::send(app);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn statuses_say_what_a_state_needs() {
        let qld = source("qld").unwrap();
        let wa = source("wa").unwrap();
        let nt = source("nt").unwrap();
        let nsw = source("nsw").unwrap();
        assert_eq!(status_of(&qld, None), "not-set");
        assert_eq!(status_of(&qld, Some(&json!({ "key": "x" }))), "waiting");
        assert_eq!(
            status_of(&qld, Some(&json!({ "key": "x", "lastOk": 1 }))),
            "live"
        );
        assert_eq!(
            status_of(
                &qld,
                Some(&json!({ "key": "x", "lastOk": 1, "error": "no" }))
            ),
            "error"
        );
        assert_eq!(
            status_of(&qld, Some(&json!({ "key": "x", "on": false }))),
            "off"
        );
        assert_eq!(
            status_of(&nsw, Some(&json!({ "key": "x" }))),
            "not-set",
            "NSW needs its secret too"
        );
        assert_eq!(
            status_of(&wa, None),
            "off",
            "WA is off until an admin turns it on"
        );
        assert_eq!(status_of(&wa, Some(&json!({ "on": true }))), "waiting");
        assert_eq!(status_of(&nt, Some(&json!({ "on": true }))), "not-offered");
        assert_eq!(status_words("not-set"), "Add a key");
    }

    #[test]
    fn days_end_at_local_midnight() {
        // 16 December 2026, 10 am in Brisbane
        let now = 1_765_843_200_000 + 345 * DAY;
        let d = day_ends(now, 2, "Australia/Brisbane");
        assert_eq!(d.len(), 2);
        assert!(d[1].1 > now && d[1].1 - now <= DAY);
        assert_eq!(d[1].1 - d[0].1, DAY);
    }

    #[test]
    fn the_how_tos_are_refuels_own_words() {
        for src in fuel_sources() {
            for k in src.outline.iter().chain(src.steps) {
                assert!(refuel::words::has(k), "{k}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// The engine is Refuel's released v0.1.0, the one the app reads prices with (its place search is new there).
    #[test]
    fn engine_is_refuels_release() {
        let saved = [("Home".to_string(), -35.3, 149.1)];
        let found = refuel::find::place("home", &saved, &[]).map(|f| f.name);
        assert_eq!(found.as_deref(), Some("Home"));
    }
}
