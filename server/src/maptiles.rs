//! Country maps for Plenty Find and Plenty Refuel (`maps-tiles` in hello.features; Find handover §8.7 and §12.2.3):
//! one Protomaps file per country (`DATA_DIR/maps/countries/<CC>.pmtiles`), cut out of Protomaps' newest daily build
//! by Protomaps' own tool (`pmtiles extract`, go-pmtiles, BSD-3-Clause, in the image), and served to joined phones
//! with range requests.
//!
//! - **Who adds and removes:** any joined person asks for the country they're in (`POST /api/v1/maps/country`); an
//!   admin adds and removes countries on the web page (Find › Country maps). Only an admin removes one.
//! - **Kept up to date** by the server: weekly, on the day an admin picks (any day by default). The new file replaces
//!   the old one in one swap, only once it's checked; until then phones keep using the old one.
//! - **Storage:** country maps don't count to anyone's storage (decided on the card); a new country is refused with
//!   `full` when the disk would have under 10 GB free.
//! - **The map token:** MapLibre can't sign each tile request, so the signed list (`GET /api/v1/maps/countries`)
//!   gives a day-long token, and the files and fonts are served under `/api/v1/maps/t/<token>/`. Only its hash is
//!   kept; it works only while the phone is still joined.
//! - **The one new outside address** is Protomaps' build server (`build.protomaps.com`), reached by the server only,
//!   never by phones (docs/api.md and the privacy wording say so).
//!
//! The cut is the country's own cells (1° by 1°, from `country-boundaries`' raster of OpenStreetMap's borders, ODbL)
//! as a GeoJSON MultiPolygon, so a country across the 180th meridian (Fiji, New Zealand's islands, Russia, the United
//! States with Alaska) is one tight region, not a band around the world.

use crate::api::{Answer, Ctx};
use crate::app::App;
use crate::countrynames::name_of;
use crate::error::HttpError;
use crate::outside::Web;
use crate::store::Store;
use plenty_crypto::encoding::{b64u, sha256};
use serde_json::{json, Map, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// The feature in hello.
pub const FEATURE: &str = "maps-tiles";
/// Protomaps' daily builds.
pub const BUILDS: &str = "https://build.protomaps.com";
const DAY: i64 = 86_400_000;
const WEEK: i64 = 7 * DAY;
/// How long a map token works.
pub const TOKEN_MS: i64 = DAY;
/// Tokens kept per phone (a phone asks each time Find or Refuel opens its map).
const TOKENS_PER_PHONE: usize = 4;
/// The disk keeps this much free after a new country.
const KEEP_FREE: u64 = 10 * 1024 * 1024 * 1024;
/// A failed cut is tried again after an hour.
const RETRY_MS: i64 = 60 * 60_000;
/// The fonts the style asks for (Protomaps' basemaps-assets, OFL-1.1, in the image).
const FONTS: [&str; 2] = ["Noto Sans Regular", "Noto Sans Medium"];

/// The cut running now (one at a time): its country, how far, and when it's done, how it went.
struct Job {
    code: String,
    percent: Option<u8>,
    done: Option<Result<String, String>>,
}

static JOB: Mutex<Option<Job>> = Mutex::new(None);

fn info(s: &Store) -> Value {
    match s.meta_get("maptiles") {
        Ok(Some(v)) if v.is_object() => v,
        _ => json!({ "countries": {}, "day": null }),
    }
}

fn countries_mut(m: &mut Value) -> Option<&mut Map<String, Value>> {
    if !m.get("countries").is_some_and(Value::is_object) {
        crate::json::set(m, "countries", json!({}));
    }
    m.get_mut("countries").and_then(Value::as_object_mut)
}

/// The folder (beside Plenty Maps' `.mwm` regions, which `maps.rs` keeps in `maps/`).
pub fn dir_of(s: &Store) -> PathBuf {
    s.dir.join("maps").join("countries")
}

fn file_of(dir: &Path, code: &str) -> PathBuf {
    dir.join(format!("{code}.pmtiles"))
}

/// A country code the server knows ("AU").
pub fn code_ok(c: &str) -> bool {
    c.len() == 2 && c.chars().all(|x| x.is_ascii_uppercase()) && name_of(c).is_some()
}

fn code_from(v: Option<&Value>) -> Result<String, HttpError> {
    let c = v
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    if code_ok(&c) {
        Ok(c)
    } else {
        Err(HttpError::new(
            400,
            "code",
            "That isn't a country code (two letters, like AU).",
        ))
    }
}

fn job_now() -> Option<(String, Option<u8>)> {
    JOB.lock()
        .ok()
        .and_then(|j| j.as_ref().map(|j| (j.code.clone(), j.percent)))
}

/// Every country on the server or being got, by name.
fn countries_out(s: &Store) -> Vec<Value> {
    let m = info(s);
    let dir = dir_of(s);
    let job = job_now();
    let mut out: Vec<(String, Value)> = m
        .get("countries")
        .and_then(Value::as_object)
        .map(|cs| {
            cs.iter()
                .filter(|(code, _)| code_ok(code))
                .map(|(code, e)| {
                    let name = name_of(code).unwrap_or(code.as_str());
                    let bytes = std::fs::metadata(file_of(&dir, code)).map_or(0, |x| x.len());
                    let running = job.as_ref().filter(|(c, _)| c == code);
                    let error = e.get("error").filter(|x| x.is_string()).cloned();
                    let status = if bytes > 0 {
                        "ready"
                    } else if running.is_some() || error.is_none() {
                        "downloading"
                    } else {
                        "waiting"
                    };
                    let mut o = json!({
                        "code": code, "name": name, "bytes": bytes,
                        "updated": e.get("updated").and_then(Value::as_i64).unwrap_or(0),
                        "status": status, "updating": bytes > 0 && running.is_some(),
                        "added": e.get("added").cloned().unwrap_or(Value::Null),
                        "by": e.get("by").cloned().unwrap_or(Value::Null),
                    });
                    if let Some(p) = running.and_then(|(_, p)| *p) {
                        crate::json::set(&mut o, "percent", json!(p));
                    }
                    if let Some(x) = error {
                        crate::json::set(&mut o, "error", x);
                    }
                    (name.to_string(), o)
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| crate::jsstr::locale_cmp(&a.0, &b.0));
    out.into_iter().map(|(_, o)| o).collect()
}

fn free_bytes(dir: &Path) -> u64 {
    rustix::fs::statvfs(dir).map_or(u64::MAX, |st| st.f_bavail.saturating_mul(st.f_bsize))
}

// ---------------------------------------------------------------- the map token

fn token_hash(t: &str) -> String {
    b64u(&sha256(t.as_bytes()))
}

/// A new day-long token for this phone (older ones stay until they end; four per phone at most).
fn new_token(s: &Store, dev: &str, now: i64) -> Result<(String, i64), HttpError> {
    let mut all = match s.meta_get("maptokens")? {
        Some(Value::Object(o)) => o,
        _ => Map::new(),
    };
    all.retain(|_, v| v.get("expires").and_then(Value::as_i64).unwrap_or(0) > now);
    let mut mine: Vec<(String, i64)> = all
        .iter()
        .filter(|(_, v)| v.get("dev").and_then(Value::as_str) == Some(dev))
        .map(|(k, v)| {
            (
                k.clone(),
                v.get("expires").and_then(Value::as_i64).unwrap_or(0),
            )
        })
        .collect();
    mine.sort_by_key(|(_, e)| *e);
    while mine.len() >= TOKENS_PER_PHONE {
        let (k, _) = mine.remove(0);
        all.shift_remove(&k);
    }
    let token = b64u(&plenty_crypto::keys::random_bytes(16));
    let expires = now + TOKEN_MS;
    all.insert(
        token_hash(&token),
        json!({ "dev": dev, "expires": expires }),
    );
    s.meta_set("maptokens", &Value::Object(all))?;
    Ok((token, expires))
}

fn gone() -> HttpError {
    HttpError::new(
        404,
        "not-found",
        "That map link has ended. Open the map again.",
    )
}

/// Whether a token still works: not ended, and its phone still joined.
fn check_token(s: &Store, token: &str, now: i64) -> Result<(), HttpError> {
    let all = s.meta_get("maptokens")?.unwrap_or(Value::Null);
    let Some(t) = all.get(token_hash(token)) else {
        return Err(gone());
    };
    if t.get("expires").and_then(Value::as_i64).unwrap_or(0) <= now {
        return Err(gone());
    }
    let dev = t.get("dev").and_then(Value::as_str).unwrap_or("");
    match s.device(dev)? {
        Some(d) if d.removed.is_none() => Ok(()),
        _ => Err(gone()),
    }
}

// ---------------------------------------------------------------- phones

/// `GET /api/v1/maps/countries`: the countries and a fresh map token.
pub fn list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.id.clone();
    let now = c.app.clock.now();
    let s = c.app.store()?;
    let (token, expires) = new_token(&s, &dev, now)?;
    Ok(Answer::Json(json!({
        "countries": countries_out(&s),
        "token": token,
        "expires": expires,
        "base": "/api/v1/maps/t",
    })))
}

/// Adds a country (asked for by `who`): `ready`, `getting` or `full`.
fn add(app: &App, code: &str, who: &str, person: &str) -> Result<&'static str, HttpError> {
    {
        let mut s = app.store()?;
        let mut m = info(&s);
        let known = m
            .get("countries")
            .and_then(|cs| cs.get(code))
            .map(|e| e.get("error").is_some_and(Value::is_string));
        if let Some(failed) = known {
            let dir = dir_of(&s);
            let ready = std::fs::metadata(file_of(&dir, code)).is_ok_and(|x| x.len() > 0);
            if !ready && failed {
                // asked again after it failed: try now rather than in an hour
                if let Some(cs) = countries_mut(&mut m) {
                    if let Some(Value::Object(o)) = cs.get_mut(code) {
                        o.remove("error");
                        o.remove("failed");
                    }
                }
                s.meta_set("maptiles", &m)?;
            }
            drop(s);
            tick(app);
            return Ok(if ready { "ready" } else { "getting" });
        }
        let dir = dir_of(&s);
        let _ = std::fs::create_dir_all(&dir);
        if free_bytes(&dir) < KEEP_FREE {
            return Ok("full");
        }
        let now = app.clock.now();
        if let Some(cs) = countries_mut(&mut m) {
            cs.insert(
                code.to_string(),
                json!({ "added": now, "by": who, "person": person, "updated": 0 }),
            );
        }
        s.meta_set("maptiles", &m)?;
        let _ = s.note("map-country-added", &json!({ "code": code, "by": person }));
    }
    tick(app);
    Ok("getting")
}

const FULL_WORDS: &str = "The server's disk is too full for another country's map (it keeps 10 GB free). An admin can free some space on the Plenty Connect web page.";

/// `POST /api/v1/maps/country {code}`: anyone joined asks for the country they're in.
pub fn ask(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    let code = code_from(c.body.get("code"))?;
    app.per_person(&person, "map-country", 10, 60 * 60_000)?;
    let name = app
        .store()?
        .person(&person)?
        .map_or_else(String::new, |p| p.name);
    let status = add(&app, &code, &name, &person)?;
    let mut out = json!({ "status": status, "code": code });
    if status == "full" {
        crate::json::set(&mut out, "message", json!(FULL_WORDS));
    }
    Ok(Answer::Json(out))
}

/// One byte range asked for (`Range: bytes=a-b`, `a-` or `-n`): `Ok(None)` for the whole file.
pub fn range_of(h: Option<&str>, len: u64) -> Result<Option<(u64, u64)>, ()> {
    let Some(h) = h.map(str::trim).filter(|x| !x.is_empty()) else {
        return Ok(None);
    };
    let spec = h.strip_prefix("bytes=").ok_or(())?;
    if spec.contains(',') {
        return Err(());
    }
    let (a, b) = spec.split_once('-').ok_or(())?;
    let (a, b) = (a.trim(), b.trim());
    let (start, end) = if a.is_empty() {
        let n: u64 = b.parse().map_err(|_| ())?;
        if n == 0 {
            return Err(());
        }
        (len.saturating_sub(n), len.saturating_sub(1))
    } else {
        let start: u64 = a.parse().map_err(|_| ())?;
        let end = if b.is_empty() {
            len.saturating_sub(1)
        } else {
            b.parse::<u64>().map_err(|_| ())?.min(len.saturating_sub(1))
        };
        (start, end)
    };
    if len == 0 || start >= len || end < start {
        return Err(());
    }
    Ok(Some((start, end - start + 1)))
}

fn serve(c: &Ctx, path: PathBuf, content_type: &str) -> Result<Answer, HttpError> {
    let Ok(st) = std::fs::metadata(&path) else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That map isn't on the server.",
        ));
    };
    let total = st.len();
    let headers = vec![
        ("content-type", content_type.to_string()),
        ("cache-control", "private, max-age=3600".into()),
        ("accept-ranges", "bytes".into()),
        ("cross-origin-resource-policy", "cross-origin".into()),
    ];
    match range_of(c.header("range").as_deref(), total) {
        Ok(None) => Ok(Answer::Stream {
            path,
            len: total,
            headers,
            remove: false,
        }),
        Ok(Some((start, len))) => Ok(Answer::Range {
            path,
            start,
            len,
            total,
            headers,
        }),
        Err(()) => Err(HttpError::new(
            416,
            "range",
            "That part of the map isn't in the file.",
        )),
    }
}

/// `GET /api/v1/maps/t/<token>/<CC>.pmtiles`: a country's file, with range requests (MapLibre reads pieces).
pub fn tiles(c: &mut Ctx) -> Result<Answer, HttpError> {
    let token = c.m.first().cloned().unwrap_or_default();
    let code = c.m.get(1).cloned().unwrap_or_default();
    let now = c.app.clock.now();
    let path = {
        let s = c.app.store()?;
        check_token(&s, &token, now)?;
        if !code_ok(&code) {
            return Err(gone());
        }
        file_of(&dir_of(&s), &code)
    };
    serve(c, path, "application/vnd.pmtiles")
}

/// Where the fonts are in the image (`PLENTY_MAP_FONTS` for a server run some other way).
fn fonts_dir() -> PathBuf {
    std::env::var_os("PLENTY_MAP_FONTS")
        .map_or_else(|| PathBuf::from("/app/map-fonts"), PathBuf::from)
}

/// `GET /api/v1/maps/t/<token>/fonts/<fontstack>/<range>.pbf`: the map's label fonts.
pub fn font(c: &mut Ctx) -> Result<Answer, HttpError> {
    let token = c.m.first().cloned().unwrap_or_default();
    let stack = crate::http::percent_decode_strict(c.m.get(1).map_or("", String::as_str))
        .unwrap_or_default();
    let range = c.m.get(2).cloned().unwrap_or_default();
    {
        let s = c.app.store()?;
        check_token(&s, &token, c.app.clock.now())?;
    }
    // a stack of several fonts is served from its first one we have
    let Some(face) = stack.split(',').map(str::trim).find(|f| FONTS.contains(f)) else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That font isn't on the server.",
        ));
    };
    serve(
        c,
        fonts_dir().join(face).join(format!("{range}.pbf")),
        "application/x-protobuf",
    )
}

// ---------------------------------------------------------------- the web page (admins)

fn web_out(s: &Store) -> Value {
    let m = info(s);
    let list = countries_out(s);
    let total: u64 = list
        .iter()
        .filter_map(|c| c.get("bytes").and_then(Value::as_u64))
        .sum();
    let dir = dir_of(s);
    let _ = std::fs::create_dir_all(&dir);
    let free = free_bytes(&dir);
    json!({
        "countries": list,
        "total": total,
        "free": if free == u64::MAX { Value::Null } else { json!(free) },
        "day": m.get("day").cloned().unwrap_or(Value::Null),
        "tool": tool().is_file(),
        "source": BUILDS,
    })
}

/// `GET /api/v1/web/maps/countries`.
pub fn web_list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    Ok(Answer::Json(web_out(&s)))
}

/// `POST /api/v1/web/maps/countries {code}`: an admin adds a country.
pub fn web_add(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let code = code_from(c.body.get("code"))?;
    let (id, name) =
        c.me.as_ref()
            .map(|m| (m.id.clone(), m.name.clone()))
            .unwrap_or_default();
    match add(&app, &code, &name, &id)? {
        "full" => Err(HttpError::new(507, "full", FULL_WORDS)),
        st => Ok(Answer::Json(json!({ "ok": true, "status": st }))),
    }
}

/// `DELETE /api/v1/web/maps/countries/<CC>`: only an admin removes a country.
pub fn web_remove(c: &mut Ctx) -> Result<Answer, HttpError> {
    let code = c.m.first().cloned().unwrap_or_default();
    if !code_ok(&code) {
        return Err(HttpError::new(
            404,
            "not-found",
            "That country isn't on the server.",
        ));
    }
    let mut s = c.app.store()?;
    let mut m = info(&s);
    let had = countries_mut(&mut m)
        .and_then(|cs| cs.shift_remove(&code))
        .is_some();
    if !had {
        return Err(HttpError::new(
            404,
            "not-found",
            "That country isn't on the server.",
        ));
    }
    s.meta_set("maptiles", &m)?;
    let _ = std::fs::remove_file(file_of(&dir_of(&s), &code));
    let me = c.me.as_ref().map(|m| m.id.clone()).unwrap_or_default();
    s.note("map-country-removed", &json!({ "code": code, "by": me }))?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `PUT /api/v1/web/maps/countries {day}`: the update day (0 Sunday to 6 Saturday, or null for any day).
pub fn web_day(c: &mut Ctx) -> Result<Answer, HttpError> {
    let day = match c.body.get("day") {
        None | Some(Value::Null) => Value::Null,
        Some(v) => match v.as_i64() {
            Some(d) if (0..=6).contains(&d) => json!(d),
            _ => {
                return Err(HttpError::new(
                    400,
                    "day",
                    "Pick a day of the week, or any day.",
                ))
            }
        },
    };
    let s = c.app.store()?;
    let mut m = info(&s);
    crate::json::set(&mut m, "day", day);
    s.meta_set("maptiles", &m)?;
    Ok(Answer::Json(json!({ "ok": true })))
}

// ---------------------------------------------------------------- cutting countries

/// Where `pmtiles` is in the image (`PLENTY_PMTILES` for a server run some other way).
fn tool() -> PathBuf {
    std::env::var_os("PLENTY_PMTILES").map_or_else(|| PathBuf::from("/app/pmtiles"), PathBuf::from)
}

/// The local weekday (0 Sunday) of a time.
fn weekday(ms: i64) -> i64 {
    jiff::Timestamp::from_millisecond(ms).map_or(0, |t| {
        i64::from(
            t.to_zoned(jiff::tz::TimeZone::system())
                .weekday()
                .to_sunday_zero_offset(),
        )
    })
}

/// Whether a country wants a cut now: never cut, or a week old (on the update day when one is picked); a failed one
/// waits an hour.
pub fn due(e: &Value, now: i64, day: Option<i64>, ready: bool) -> bool {
    if e.get("failed")
        .and_then(Value::as_i64)
        .is_some_and(|f| now - f < RETRY_MS)
    {
        return false;
    }
    if !ready {
        return true;
    }
    let updated = e.get("updated").and_then(Value::as_i64).unwrap_or(0);
    match day {
        Some(d) => now - updated >= WEEK - DAY && weekday(now) == d,
        None => now - updated >= WEEK,
    }
}

/// The every-minute work: takes in a finished cut, then starts the next one that's due.
pub fn tick(app: &App) {
    // always the store first, then the job (the lists take them in that order too)
    let Ok(s) = app.store() else { return };
    let Ok(mut job) = JOB.lock() else { return };
    let dir = dir_of(&s);
    let now = app.clock.now();
    let mut m = info(&s);
    if let Some(done) = job.as_ref().and_then(|j| j.done.clone()) {
        let code = job.as_ref().map(|j| j.code.clone()).unwrap_or_default();
        let tmp = dir.join(format!(".{code}.pmtiles.new"));
        let still_wanted = m.get("countries").and_then(|cs| cs.get(&code)).is_some();
        let result = match done {
            Ok(build) if still_wanted => std::fs::rename(&tmp, file_of(&dir, &code))
                .map(|()| build)
                .map_err(|_| "The new map couldn't be put in place.".to_string()),
            Ok(_) => Err(String::new()),
            Err(e) => Err(e),
        };
        let _ = std::fs::remove_file(&tmp);
        if let Some(Value::Object(e)) = countries_mut(&mut m).and_then(|cs| cs.get_mut(&code)) {
            match &result {
                Ok(build) => {
                    e.insert("updated".into(), json!(now));
                    e.insert("build".into(), json!(build));
                    e.remove("error");
                    e.remove("failed");
                }
                Err(words) => {
                    e.insert("error".into(), json!(words));
                    e.insert("failed".into(), json!(now));
                }
            }
        }
        let _ = s.meta_set("maptiles", &m);
        if let Ok(build) = &result {
            crate::log::line(&format!(
                "plenty-connect: the map of {code} is ready (Protomaps build {build})"
            ));
        }
        *job = None;
    }
    if job.is_some() {
        return;
    }
    let day = m.get("day").and_then(Value::as_i64);
    let next = m
        .get("countries")
        .and_then(Value::as_object)
        .and_then(|cs| {
            cs.iter()
                .find(|(code, e)| {
                    let ready = std::fs::metadata(file_of(&dir, code)).is_ok_and(|x| x.len() > 0);
                    code_ok(code) && due(e, now, day, ready)
                })
                .map(|(code, _)| code.clone())
        });
    let Some(code) = next else { return };
    drop(s);
    let _ = std::fs::create_dir_all(&dir);
    *job = Some(Job {
        code: code.clone(),
        percent: None,
        done: None,
    });
    let web = app.web.clone();
    let spawned = std::thread::Builder::new()
        .name("map-cut".into())
        .spawn(move || {
            let r = cut(&web, &dir, &code, now);
            if let Ok(mut j) = JOB.lock() {
                if let Some(j) = j.as_mut() {
                    j.done = Some(r);
                }
            }
        });
    if spawned.is_err() {
        *job = None;
    }
}

/// Protomaps' newest daily build ("20261216"), from today back a week.
fn newest_build(web: &Web, now: i64) -> Result<String, String> {
    for back in 0..8 {
        let day = crate::nightly::stamp(now - back * DAY).replace('-', "");
        let url = format!("{BUILDS}/{day}.pmtiles");
        if let Ok(r) = web.fetch("HEAD", &url, &[], None, Duration::from_secs(30), &[]) {
            if (200..400).contains(&r.status) {
                return Ok(day);
            }
        }
    }
    Err("Couldn't reach Protomaps' build server. It's tried again in an hour.".into())
}

/// The last "NN%" in the tool's progress output.
pub fn percent_in(text: &str) -> Option<u8> {
    let at = text.rfind('%')?;
    let digits: String = text
        .get(..at)?
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse::<u8>().ok().filter(|p| *p <= 100)
}

/// Cuts one country out of the newest build into `.<CC>.pmtiles.new`, checked; gives the build's day.
fn cut(web: &Web, dir: &Path, code: &str, now: i64) -> Result<String, String> {
    let build = newest_build(web, now)?;
    let region =
        region_of(code).ok_or_else(|| "There's no border for that country.".to_string())?;
    let area = dir.join(format!(".{code}.geojson"));
    let tmp = dir.join(format!(".{code}.pmtiles.new"));
    std::fs::write(&area, region.to_string())
        .map_err(|_| "The server couldn't write to its disk.".to_string())?;
    let mut child = std::process::Command::new(tool())
        .arg("extract")
        .arg(format!("{BUILDS}/{build}.pmtiles"))
        .arg(&tmp)
        .arg(format!("--region={}", area.display()))
        .arg("--download-threads=4")
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|_| {
            let _ = std::fs::remove_file(&area);
            "The map tool (pmtiles) isn't in this server's image. Update Plenty Connect."
                .to_string()
        })?;
    if let Some(mut err) = child.stderr.take() {
        let mut buf = [0u8; 4096];
        let mut tail = String::new();
        while let Ok(n) = err.read(&mut buf) {
            if n == 0 {
                break;
            }
            tail.push_str(&String::from_utf8_lossy(buf.get(..n).unwrap_or_default()));
            if tail.len() > 8192 {
                tail = tail
                    .chars()
                    .rev()
                    .take(1024)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
            }
            if let Some(p) = percent_in(&tail) {
                if let Ok(mut j) = JOB.lock() {
                    if let Some(j) = j.as_mut() {
                        j.percent = Some(p);
                    }
                }
            }
        }
    }
    let ok = child.wait().is_ok_and(|s| s.success());
    let _ = std::fs::remove_file(&area);
    let mut magic = [0u8; 8];
    let good = ok
        && std::fs::File::open(&tmp)
            .and_then(|mut f| f.read_exact(&mut magic))
            .is_ok()
        && magic.starts_with(b"PMTiles")
        && magic.get(7) == Some(&3);
    if !good {
        let _ = std::fs::remove_file(&tmp);
        return Err("Protomaps' build couldn't be read. It's tried again in an hour.".into());
    }
    Ok(build)
}

/// A country's cells as a GeoJSON MultiPolygon: every 1° cell its border touches, joined along each row.
pub fn region_of(code: &str) -> Option<Value> {
    use country_boundaries::{BoundingBox, CountryBoundaries, BOUNDARIES_ODBL_360X180};
    if !code_ok(code) {
        return None;
    }
    let b = CountryBoundaries::from_reader(BOUNDARIES_ODBL_360X180).ok()?;
    let mut polygons = Vec::new();
    for lat in -90..90_i32 {
        let mut run: Option<i32> = None;
        for lon in -180..=180_i32 {
            let inside = lon < 180
                && BoundingBox::new(
                    f64::from(lat) + 0.01,
                    f64::from(lon) + 0.01,
                    f64::from(lat) + 0.99,
                    f64::from(lon) + 0.99,
                )
                .is_ok_and(|bb| b.intersecting_ids(bb).contains(code));
            match (inside, run) {
                (true, None) => run = Some(lon),
                (false, Some(start)) => {
                    let (w, e, s, n) = (
                        f64::from(start),
                        f64::from(lon),
                        f64::from(lat),
                        f64::from(lat + 1),
                    );
                    polygons.push(json!([[[w, s], [e, s], [e, n], [w, n], [w, s]]]));
                    run = None;
                }
                _ => {}
            }
        }
    }
    if polygons.is_empty() {
        return None;
    }
    Some(json!({ "type": "MultiPolygon", "coordinates": polygons }))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn ranges_as_maplibre_asks() {
        assert_eq!(range_of(None, 100), Ok(None));
        assert_eq!(range_of(Some("bytes=0-15"), 100), Ok(Some((0, 16))));
        assert_eq!(range_of(Some("bytes=90-"), 100), Ok(Some((90, 10))));
        assert_eq!(range_of(Some("bytes=-10"), 100), Ok(Some((90, 10))));
        assert_eq!(
            range_of(Some("bytes=50-500"), 100),
            Ok(Some((50, 50))),
            "cut to the end"
        );
        assert_eq!(range_of(Some("bytes=100-"), 100), Err(()));
        assert_eq!(
            range_of(Some("bytes=0-1,4-5"), 100),
            Err(()),
            "one range only"
        );
        assert_eq!(range_of(Some("items=0-1"), 100), Err(()));
        assert_eq!(range_of(Some("bytes=5-1"), 100), Err(()));
    }

    #[test]
    fn countries_and_progress() {
        assert!(
            code_ok("AU") && code_ok("ID") && !code_ok("au") && !code_ok("ZZ") && !code_ok("../")
        );
        assert_eq!(name_of("AU"), Some("Australia"));
        assert_eq!(
            percent_in("fetching 1200 tiles\r 12% |##   |\r 47% |####  |"),
            Some(47)
        );
        assert_eq!(percent_in("no progress yet"), None);
    }

    #[test]
    fn when_a_country_is_cut() {
        let e = json!({ "updated": 0 });
        assert!(due(&e, 1_000, None, false), "never cut");
        assert!(
            !due(&json!({ "failed": 1_000 }), 2_000, None, false),
            "a failed one waits an hour"
        );
        assert!(due(
            &json!({ "failed": 1_000 }),
            1_000 + RETRY_MS,
            None,
            false
        ));
        let week_old = json!({ "updated": 1_000 });
        assert!(!due(&week_old, 1_000 + WEEK - 1, None, true));
        assert!(due(&week_old, 1_000 + WEEK, None, true), "weekly");
    }

    #[test]
    fn regions_are_the_country_cells() {
        let au = region_of("AU").unwrap();
        let polys = au["coordinates"].as_array().unwrap();
        assert!(!polys.is_empty());
        for p in polys {
            let ring = p[0].as_array().unwrap();
            let lat = ring[0][1].as_f64().unwrap();
            let lon = ring[0][0].as_f64().unwrap();
            assert!(
                (-60.0..=0.0).contains(&lat) && (70.0..=180.0).contains(&lon),
                "{lat} {lon}"
            );
        }
        // Fiji crosses the 180th meridian: cells on both sides, never a band across the world
        let fj = region_of("FJ").unwrap();
        let widths: Vec<f64> = fj["coordinates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p[0][1][0].as_f64().unwrap() - p[0][0][0].as_f64().unwrap())
            .collect();
        assert!(widths.iter().all(|w| *w <= 10.0), "{widths:?}");
        assert!(region_of("ZZ").is_none());
    }
}
