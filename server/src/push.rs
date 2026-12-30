//! Instant sync (0.36.0, K1; on by default): a phone gives the server its UnifiedPush address (from the push
//! service on the phone, no Google), and when anything changes the server sends every other listening phone a tiny
//! ping with nothing in it, so its apps sync within seconds. Phones that don't listen keep syncing every 15 minutes.
//!
//! Kept in `meta` (`push`: each phone's address and when it was given; `push-on`: the household's switch), so the
//! data folder's shape doesn't change. Routes: `PUT` and `DELETE /api/v1/push` (a phone), `GET` and
//! `PUT /api/v1/web/push` (admins: on or off, and who listens).

use crate::api::{Answer, Ctx};
use crate::app::App;
use crate::error::HttpError;
use crate::people::DeviceRow;
use crate::store::Store;
use serde_json::{json, Map, Value};
use std::sync::Arc;
use std::time::Duration;

/// The longest push address taken.
const MOST: usize = 2048;
/// What the ping says: nothing about what changed.
const PING: &[u8] = b"sync";

/// Every phone's push address, by phone id.
fn addresses(s: &Store) -> Result<Map<String, Value>, HttpError> {
    let v = s.meta_get("push")?;
    Ok(v.and_then(|v| v.as_object().cloned()).unwrap_or_default())
}

/// Whether instant sync is on for the household (on unless an admin turned it off).
pub fn on(s: &Store) -> Result<bool, HttpError> {
    Ok(s.meta_get("push-on")? != Some(Value::Bool(false)))
}

/// Whether `url` may be a push address: https, or http only to a name or address at home (a push service on the
/// home network, like ntfy on the same box).
fn usable(url: &str) -> bool {
    if url.len() > MOST {
        return false;
    }
    let Ok(u) = url::Url::parse(url) else {
        return false;
    };
    let host = u.host_str().unwrap_or("");
    if host.is_empty() || !u.username().is_empty() || u.password().is_some() {
        return false;
    }
    match u.scheme() {
        "https" => true,
        "http" => crate::addr::home_name(host),
        _ => false,
    }
}

/// `PUT /api/v1/push`: this phone's push address (`{ endpoint }`), or none (`{ endpoint: null }`).
pub fn put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let s = app.store()?;
    let bad = || {
        HttpError::new(
            400,
            "endpoint",
            "That isn't a push address the server can use: it starts with https://.",
        )
    };
    let mut all = addresses(&s)?;
    match c.body.get("endpoint") {
        None | Some(Value::Null) => {
            all.shift_remove(&dev.id);
        }
        Some(Value::String(url)) if usable(url) => {
            let now = app.clock.now();
            all.insert(dev.id.clone(), json!({ "endpoint": url, "at": now }));
        }
        _ => return Err(bad()),
    }
    s.meta_set("push", &Value::Object(all))?;
    Ok(Answer::Json(json!({ "ok": true, "on": on(&s)? })))
}

/// `DELETE /api/v1/push`: this phone stops listening (it syncs every 15 minutes again).
pub fn remove(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let s = app.store()?;
    let mut all = addresses(&s)?;
    all.shift_remove(&dev.id);
    s.meta_set("push", &Value::Object(all))?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// Who listens: `{ on, listening, devices, quiet: [{ id, name, person }] }`.
pub fn summary(s: &Store, devices: &[DeviceRow]) -> Result<Value, HttpError> {
    let all = addresses(s)?;
    let mut listening = 0;
    let mut quiet = Vec::new();
    for d in devices {
        if all.contains_key(&d.id) {
            listening += 1;
        } else {
            quiet.push(json!({ "id": d.id, "name": d.name, "person": d.person }));
        }
    }
    Ok(json!({
        "on": on(s)?,
        "listening": listening,
        "devices": devices.len(),
        "quiet": quiet,
    }))
}

/// `GET /api/v1/web/push`: instant sync for the household, and who listens.
pub fn web_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let devices = s.devices(false)?;
    Ok(Answer::Json(summary(&s, &devices)?))
}

/// `PUT /api/v1/web/push`: `{ on }`, instant sync on or off for the household.
pub fn web_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let Some(want) = c.body.get("on").and_then(Value::as_bool) else {
        return Err(HttpError::new(400, "on", "Say on: true or on: false."));
    };
    s.meta_set("push-on", &Value::Bool(want))?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note("push-switched", &json!({ "on": want, "by": by }))?;
    let devices = s.devices(false)?;
    Ok(Answer::Json(summary(&s, &devices)?))
}

/// Something changed from phone `from`: ping every other listening phone, off the request's thread.
pub fn changed(app: &Arc<App>, s: &Store, from: &str) {
    if !matches!(on(s), Ok(true)) {
        return;
    }
    let (Ok(all), Ok(devices)) = (addresses(s), s.devices(false)) else {
        return;
    };
    ping(app, &all, devices.iter().filter(|d| d.id != from));
}

/// Something for `person` only (a household message, 0.36.1): ping their listening phones, off the request's thread.
pub fn to_person(app: &Arc<App>, s: &Store, person: &str) {
    if !matches!(on(s), Ok(true)) {
        return;
    }
    let (Ok(all), Ok(devices)) = (addresses(s), s.devices(false)) else {
        return;
    };
    ping(app, &all, devices.iter().filter(|d| d.person == person));
}

/// Sends each of these phones that has a push address the empty ping.
fn ping<'a>(
    app: &Arc<App>,
    all: &Map<String, Value>,
    devices: impl Iterator<Item = &'a DeviceRow>,
) {
    let mut to: Vec<String> = Vec::new();
    for d in devices {
        let url = all.get(&d.id).and_then(|x| x.get("endpoint"));
        if let Some(url) = url.and_then(Value::as_str) {
            to.push(url.to_string());
        }
    }
    to.sort();
    to.dedup();
    if to.is_empty() {
        return;
    }
    let web = app.web.clone();
    std::thread::spawn(move || {
        for url in to {
            let headers = [
                ("content-type", "text/plain".to_string()),
                ("ttl", "3600".to_string()),
                ("urgency", "high".to_string()),
            ];
            let wait = Duration::from_secs(10);
            let _ = web.fetch("POST", &url, &headers, Some(PING), wait, &[]);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_or_home_push_addresses() {
        assert!(usable("https://ntfy.sh/upAbC123?up=1"));
        assert!(usable("http://192.168.1.20:8080/upAbC"));
        assert!(usable("http://nas.local/upAbC"));
        assert!(!usable("http://ntfy.example.org/upAbC"));
        assert!(!usable("ftp://192.168.1.20/up"));
        assert!(!usable("https://user:pass@ntfy.sh/up"));
        assert!(!usable("not a link"));
        assert!(!usable(&format!("https://ntfy.sh/{}", "a".repeat(MOST))));
    }
}
