//! Set-up with a region and household defaults (0.36.0, K24; Declan's feedback 14). The region says which countries'
//! big data the server fetches (Plenty Maps' country maps, the country scam lists), with more countries added any
//! time. The household defaults (time and date format, units, currency, the first day of the week, theme) are each
//! "Use device default" until an admin sets one; a value set applies to people who join afterwards (their apps read
//! it once, at joining, from hello's `household`). Settings › Set-up reruns it: it changes and wipes nothing.
//!
//! Kept in `meta` as `household` (`{ region, defaults, setUp }`), so the data folder's shape doesn't change.
//! Routes: `GET` and `PUT /api/v1/web/household` (admins); phones read it in hello.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::Store;
use serde_json::{json, Map, Value};

/// Each household default and the values it takes besides "device" (Use device default).
pub const DEFAULTS: [(&str, &[&str]); 6] = [
    ("timeFormat", &["12", "24"]),
    ("dateFormat", &["dmy", "mdy", "ymd"]),
    ("units", &["metric", "imperial"]),
    ("currency", &[]),
    ("firstDay", &["monday", "sunday", "saturday"]),
    ("theme", &["black", "dark", "light"]),
];

/// The most countries in the region.
const MOST_COUNTRIES: usize = 50;

/// Whether `code` is a country the server knows (ISO 3166-1 alpha-2), or a part of one (`AU-QLD`).
fn region_code(code: &str) -> bool {
    let (country, part) = match code.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (code, None),
    };
    let part_ok = part
        .is_none_or(|p| (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()));
    part_ok && crate::countrynames::name_of(country).is_some()
}

/// Whether `v` is a currency code (three capital letters, like AUD).
fn currency_code(v: &str) -> bool {
    v.len() == 3 && v.bytes().all(|b| b.is_ascii_uppercase())
}

/// What's kept, with every default filled in ("device" for one never set).
pub fn read(s: &Store) -> Result<Value, HttpError> {
    let kept = s.meta_get("household")?.unwrap_or(Value::Null);
    let region: Vec<Value> = kept
        .get("region")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut defaults = Map::new();
    for (k, _) in DEFAULTS {
        let v = kept.pointer(&format!("/defaults/{k}")).cloned();
        let v = v
            .filter(Value::is_string)
            .unwrap_or_else(|| json!("device"));
        defaults.insert(k.to_string(), v);
    }
    let set_up = kept.get("setUp").cloned().unwrap_or(Value::Null);
    Ok(json!({ "region": region, "defaults": defaults, "setUp": set_up }))
}

/// What phones are told in hello: the region and the defaults that aren't "device".
pub fn for_phones(s: &Store) -> Result<Value, HttpError> {
    let all = read(s)?;
    let mut set = Map::new();
    if let Some(d) = all.get("defaults").and_then(Value::as_object) {
        for (k, v) in d {
            if v != "device" {
                set.insert(k.clone(), v.clone());
            }
        }
    }
    let region = all.get("region").cloned().unwrap_or(json!([]));
    Ok(json!({ "region": region, "defaults": set }))
}

/// `GET /api/v1/web/household`: the region, the defaults, and every choice there is.
pub fn web_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let mut out = read(&s)?;
    let countries: Vec<Value> = crate::countrynames::NAMES
        .iter()
        .map(|(code, name)| json!({ "code": code, "name": name }))
        .collect();
    let choices: Map<String, Value> = DEFAULTS
        .iter()
        .map(|(k, vs)| (k.to_string(), json!(vs)))
        .collect();
    crate::json::set(&mut out, "countries", Value::Array(countries));
    crate::json::set(&mut out, "choices", Value::Object(choices));
    Ok(Answer::Json(out))
}

/// The region asked for, checked: `None` when it isn't in the body.
pub fn region_in(body: &Value) -> Result<Option<Vec<Value>>, HttpError> {
    let Some(v) = body.get("region") else {
        return Ok(None);
    };
    let bad = || {
        HttpError::new(
            400,
            "region",
            "Choose countries by their two-letter codes, like AU, or a part of one, like AU-QLD.",
        )
    };
    let list = v.as_array().ok_or_else(bad)?;
    if list.len() > MOST_COUNTRIES {
        return Err(bad());
    }
    let mut out: Vec<Value> = Vec::new();
    for x in list {
        let code = x.as_str().ok_or_else(bad)?.to_ascii_uppercase();
        if !region_code(&code) {
            return Err(bad());
        }
        if !out.iter().any(|o| o == code.as_str()) {
            out.push(Value::String(code));
        }
    }
    Ok(Some(out))
}

/// `PUT /api/v1/web/household`: `{ region?, defaults?, setUp? }`; only what's sent changes.
pub fn web_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let mut kept = s.meta_get("household")?.unwrap_or(json!({}));
    if !kept.is_object() {
        kept = json!({});
    }
    let region = region_in(&c.body)?;
    if let Some(r) = &region {
        crate::json::set(&mut kept, "region", Value::Array(r.clone()));
    }
    if let Some(d) = c.body.get("defaults") {
        let Some(d) = d.as_object() else {
            return Err(HttpError::new(
                400,
                "defaults",
                "Send the defaults as an object of names and choices.",
            ));
        };
        let mut now = kept
            .get("defaults")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (k, v) in d {
            let Some((_, allowed)) = DEFAULTS.iter().find(|(n, _)| *n == k.as_str()) else {
                return Err(HttpError::new(
                    400,
                    "defaults",
                    format!("There's no household default called {k}."),
                ));
            };
            let v = v.as_str().unwrap_or("");
            let ok = v == "device" || allowed.contains(&v) || (k == "currency" && currency_code(v));
            if !ok {
                return Err(HttpError::new(
                    400,
                    "defaults",
                    format!("{v} isn't one of the choices for {k}."),
                ));
            }
            now.insert(k.clone(), Value::String(v.to_string()));
        }
        crate::json::set(&mut kept, "defaults", Value::Object(now));
    }
    if c.body.get("setUp").is_some_and(crate::web::truthy) {
        let at = app.clock.now();
        crate::json::set(&mut kept, "setUp", json!({ "done": true, "at": at }));
    }
    s.meta_set("household", &kept)?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note("household-changed", &json!({ "by": by }))?;
    Ok(Answer::Json(read(&s)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_are_countries_or_their_parts() {
        for good in ["AU", "AU-QLD", "NZ"] {
            assert!(region_code(good), "{good}");
        }
        for bad in ["XX", "AU-QUEENSLAND", "AU-"] {
            assert!(!region_code(bad), "{bad}");
        }
        assert!(currency_code("AUD"));
        assert!(!currency_code("aud") && !currency_code("AU"));
        let bad = region_in(&json!({ "region": ["AU", "ZZ"] }));
        assert!(bad.is_err());
        let good = region_in(&json!({ "region": ["au-qld", "AU-QLD", "NZ"] }));
        let good = good.ok().flatten().unwrap_or_default();
        assert_eq!(good, [json!("AU-QLD"), json!("NZ")]);
    }
}
