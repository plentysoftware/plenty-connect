//! Plenty Find (0.33.0 draft, `find` in hello.features): the `find` collection (one collection, a `kind` in each
//! record: location, history, drive, place, visibility, pause, area, group, checkin, alertevent, look, sharelink,
//! maprequest, alert, and the server's own `watch`), with **filtering per reader** (Find handover §8.3, §12.2):
//!
//! - everyone in the household sees everything by default; each person's `<person>.vis` record turns kinds off per
//!   reader, and a phone never receives what it may not see;
//! - turning off "where" also hides history; drive events need "reports"; the battery fields need "battery";
//! - while Show only my area is on (`<person>.area`, until a time), others get the circle instead of `location`;
//! - crash and help alert events always go;
//! - `visibility` and `sharelink` records reach only their owner.
//!
//! Watching (live mode, §8.2): `POST /api/v1/find/watch {person}` keeps `watch.<person>` (until now + 10 minutes),
//! which the live channel hands to that person's phones as a nudge (`crate::live`).
//!
//! Share for a while (§5.3, Declan's R5): `POST /api/v1/find/share` makes a 128-bit link token; `GET
//! /api/v1/find/s/<token>` is a plain public page (first name, where, "Updated N sec ago", when it ends), no cookies,
//! a strict CSP; ended or stopped links say "This link has ended".

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::records::HOUSEHOLD;
use crate::store::Store;
use plenty_crypto::encoding::{b64u, sha256};
use serde_json::{json, Value};

/// The collection.
pub const COLL: &str = "find";
/// How long a watch lasts after its last renewal.
pub const WATCH_MS: i64 = 10 * 60_000;
/// The longest share-for-a-while link.
const SHARE_MAX_MIN: i64 = 24 * 60;

/// What a reader may see of an owner (`visibility`, all on by default).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sees {
    /// Where they are.
    pub where_: bool,
    /// Where they've been.
    pub history: bool,
    /// Drives.
    pub drives: bool,
    /// Drive reports.
    pub reports: bool,
    /// Battery.
    pub battery: bool,
}

impl Sees {
    const ALL: Sees = Sees {
        where_: true,
        history: true,
        drives: true,
        reports: true,
        battery: true,
    };
    const NONE: Sees = Sees {
        where_: false,
        history: false,
        drives: false,
        reports: false,
        battery: false,
    };

    fn read(v: &Value) -> Sees {
        let b = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(true);
        let where_ = b("where");
        Sees {
            where_,
            history: b("history") && where_,
            drives: b("drives"),
            reports: b("reports"),
            battery: b("battery"),
        }
    }
}

/// What `reader` may see of `owner`, from the owner's `visibility` record.
pub fn sees(vis: Option<&Value>, reader: &str) -> Sees {
    let Some(v) = vis else { return Sees::ALL };
    if let Some(p) = v.get("people").and_then(|p| p.get(reader)) {
        return Sees::read(p);
    }
    if v.get("new_people").and_then(Value::as_bool) == Some(false) {
        return Sees::NONE;
    }
    v.get("default").map(Sees::read).unwrap_or(Sees::ALL)
}

fn record_data(s: &Store, id: &str) -> Option<Value> {
    let row = s.get_record(COLL, id).ok()??;
    if row.deleted {
        return None;
    }
    s.read_data(&row)
}

/// The filter (`changes` calls it for every `find` record going to someone who doesn't own it): the data to send,
/// or `None` when the reader may not see it.
pub fn filter(s: &Store, reader: &str, owner: &str, data: Value, now: i64) -> Option<Value> {
    if reader == owner || reader == "*" {
        return Some(data);
    }
    let kind = data
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let vis = record_data(s, &format!("{owner}.vis"));
    let may = sees(vis.as_ref(), reader);
    match kind.as_str() {
        "visibility" | "sharelink" | "maprequest" => None,
        "alertevent" => {
            let t = data.get("type").and_then(Value::as_str).unwrap_or("");
            if matches!(t, "crash" | "help" | "ok") || may.where_ {
                Some(data)
            } else {
                None
            }
        }
        "location" => {
            if !may.where_ {
                return None;
            }
            let area = record_data(s, &format!("{owner}.area")).filter(|a| {
                a.get("until")
                    .and_then(Value::as_i64)
                    .is_some_and(|u| u > now)
            });
            let mut d = match area {
                Some(a) => json!({
                    "kind": "location",
                    "state": "area",
                    "centre": a.get("centre").cloned().unwrap_or(Value::Null),
                    "radius_m": a.get("radius_m").cloned().unwrap_or(Value::Null),
                    "until": a.get("until").cloned().unwrap_or(Value::Null),
                    "updated": data.get("updated").cloned().unwrap_or(Value::Null),
                }),
                None => data,
            };
            if !may.battery {
                if let Some(o) = d.as_object_mut() {
                    o.remove("battery_pct");
                    o.remove("charging");
                }
            }
            Some(d)
        }
        "history" => {
            let area_on = record_data(s, &format!("{owner}.area")).is_some_and(|a| {
                a.get("until")
                    .and_then(Value::as_i64)
                    .is_some_and(|u| u > now)
            });
            (may.history && !area_on).then_some(data)
        }
        "drive" => {
            if !may.drives {
                return None;
            }
            let mut d = data;
            if !may.reports {
                if let Some(o) = d.as_object_mut() {
                    o.insert("events".into(), json!([]));
                }
            }
            Some(d)
        }
        "area" | "pause" | "watch" => Some(data),
        _ => Some(data),
    }
}

/// The watches for this person (the live channel's nudges): `{ id, data: { kind: "watch", person, by, until } }`.
pub fn watches_for(change: &Value, person: &str, now: i64) -> bool {
    change.get("c").and_then(Value::as_str) == Some(COLL)
        && change.get("data").is_some_and(|d| {
            d.get("kind").and_then(Value::as_str) == Some("watch")
                && d.get("person").and_then(Value::as_str) == Some(person)
                && d.get("until")
                    .and_then(Value::as_i64)
                    .is_some_and(|u| u > now)
        })
}

/// `POST /api/v1/find/watch {person}`: someone opened this person in Find.
pub fn watch(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let person = c
        .body
        .get("person")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let s = app.store()?;
    if person.is_empty() || person == dev.person || s.person(&person)?.is_none() {
        return Err(HttpError::new(
            400,
            "person",
            "Watch someone else in your household.",
        ));
    }
    let now = app.clock.now();
    let until = now + WATCH_MS;
    let by = s.person(&dev.person)?.map(|p| p.name).unwrap_or_default();
    let data =
        json!({ "kind": "watch", "person": person, "by": by, "by_id": dev.person, "until": until });
    s.put_record(
        COLL,
        &format!("watch.{person}.{}", dev.person),
        &dev.person,
        HOUSEHOLD,
        false,
        Some(&data),
        Some(&dev.person),
        false,
        None,
    )?;
    // a look, when both people show who looked (the phones decide what to show)
    let look = json!({ "kind": "look", "t": now });
    s.put_record(
        COLL,
        &format!("{}.look.{person}", dev.person),
        &dev.person,
        HOUSEHOLD,
        false,
        Some(&look),
        Some(&dev.person),
        false,
        None,
    )?;
    Ok(Answer::Json(json!({ "ok": true, "until": until })))
}

/// `POST /api/v1/find/share {label, minutes, show}`: a share-for-a-while link for this person.
pub fn share(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let minutes = c.body.get("minutes").and_then(Value::as_i64).unwrap_or(60);
    if !(1..=SHARE_MAX_MIN).contains(&minutes) {
        return Err(HttpError::new(
            400,
            "minutes",
            "A link lasts from a minute to 24 hours.",
        ));
    }
    let show = match c.body.get("show").and_then(Value::as_str) {
        Some("area") => "area",
        _ => "spot",
    };
    let label: String = c
        .body
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .chars()
        .take(80)
        .collect();
    let token = b64u(&plenty_crypto::keys::random_bytes(16));
    let id = format!(
        "{}.share.{}",
        dev.person,
        &b64u(&sha256(token.as_bytes()))[..16]
    );
    let now = app.clock.now();
    let data = json!({ "kind": "sharelink", "label": label, "expires": now + minutes * 60_000, "show": show, "revoked": false, "token_hash": b64u(&sha256(token.as_bytes())) });
    let s = app.store()?;
    s.put_record(
        COLL,
        &id,
        &dev.person,
        "",
        false,
        Some(&data),
        Some(&dev.person),
        false,
        None,
    )?;
    Ok(Answer::Json(
        json!({ "ok": true, "id": id, "token": token, "path": format!("/api/v1/find/s/{token}"), "expires": now + minutes * 60_000 }),
    ))
}

/// The person and their link for a token, when it's still on.
fn link_for(s: &Store, token: &str, now: i64) -> Option<(String, Value)> {
    let hash = b64u(&sha256(token.as_bytes()));
    let short = hash.get(..16)?;
    for (row, data) in s.all_live(COLL).ok()? {
        if row.id.ends_with(&format!(".share.{short}"))
            && data.get("token_hash").and_then(Value::as_str) == Some(hash.as_str())
            && data.get("revoked") != Some(&Value::Bool(true))
            && data
                .get("expires")
                .and_then(Value::as_i64)
                .is_some_and(|e| e > now)
        {
            return Some((row.owner.clone(), data));
        }
    }
    None
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn ago(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    match s {
        0..=59 => format!("{} sec ago", s.max(1)),
        60..=3599 => format!("{} min ago", s / 60),
        _ => format!("{} h ago", s / 3600),
    }
}

/// `GET /api/v1/find/s/<token>`: the public page. No cookies, no scripts from anywhere, a strict CSP.
pub fn page(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let token = c.m.first().cloned().unwrap_or_default();
    let now = app.clock.now();
    let s = app.store()?;
    c.out_headers.push((
        "content-security-policy",
        "default-src 'none'; style-src 'unsafe-inline'; img-src 'self'".into(),
    ));
    c.out_headers.push(("cache-control", "no-store".into()));
    c.out_headers
        .push(("referrer-policy", "no-referrer".into()));
    let body = match link_for(&s, &token, now) {
        None => "<h1>This link has ended</h1><p>Ask them for a new one if you still need it.</p>"
            .to_string(),
        Some((owner, link)) => {
            let first = s.person(&owner)?.map(|p| p.name).unwrap_or_default();
            let first = first.split_whitespace().next().unwrap_or("").to_string();
            let loc = record_data(&s, &format!("{owner}.now"));
            let ends = link.get("expires").and_then(Value::as_i64).unwrap_or(now);
            let mins = ((ends - now) / 60_000).max(1);
            let place = match (&loc, link.get("show").and_then(Value::as_str)) {
                (Some(l), _) if l.get("state").and_then(Value::as_str) == Some("area") => {
                    "Showing an area".to_string()
                }
                (Some(l), Some("area")) => {
                    let lat = l.get("lat").and_then(Value::as_f64).unwrap_or(0.0);
                    let lon = l.get("lon").and_then(Value::as_f64).unwrap_or(0.0);
                    format!("Near {:.2}, {:.2}", lat, lon)
                }
                (Some(l), _) => {
                    let lat = l.get("lat").and_then(Value::as_f64).unwrap_or(0.0);
                    let lon = l.get("lon").and_then(Value::as_f64).unwrap_or(0.0);
                    format!("<a href=\"geo:{lat:.6},{lon:.6}\">{lat:.5}, {lon:.5}</a>")
                }
                (None, _) => "Not known yet".to_string(),
            };
            let updated = loc
                .as_ref()
                .and_then(|l| l.get("updated"))
                .and_then(Value::as_i64)
                .map(|u| ago(now - u))
                .unwrap_or_default();
            format!(
                "<h1>{}</h1><p class=\"where\">{place}</p><p>Updated {}</p><p>This link ends in {mins} min.</p>",
                esc(&first),
                esc(&updated)
            )
        }
    };
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta http-equiv=\"refresh\" content=\"15\"><title>Plenty Find</title><style>body{{font-family:sans-serif;margin:24px;background:#16191d;color:#fff}}a{{color:#5CC8FF}}.where{{font-size:1.4em}}</style></head><body>{body}<p><small>Shared with Plenty Find. Nothing else about them is here.</small></p></body></html>"
    );
    Ok(Answer::File {
        bytes: html.into_bytes(),
        content_type: "text/html; charset=utf-8".into(),
        name: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_sees_what() {
        assert_eq!(sees(None, "b"), Sees::ALL);
        let v = json!({"default": {"where": true}, "people": {"b": {"where": false, "history": true}}, "new_people": true});
        let b = sees(Some(&v), "b");
        assert!(!b.where_ && !b.history, "no history without the present");
        assert_eq!(sees(Some(&v), "c"), Sees::ALL);
        let closed = json!({"new_people": false});
        assert_eq!(sees(Some(&closed), "d"), Sees::NONE);
        let w = json!({"c": "find", "data": {"kind": "watch", "person": "p1", "until": 10}});
        assert!(watches_for(&w, "p1", 5));
        assert!(!watches_for(&w, "p1", 10));
        assert!(!watches_for(&w, "p2", 5));
        assert_eq!(ago(4_000), "4 sec ago");
        assert_eq!(esc("<b>"), "&lt;b&gt;");
    }
}
