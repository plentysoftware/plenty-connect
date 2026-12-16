//! Home Assistant sensors (handover §12.2 item 4): when an admin ticks them, the server sets
//! `sensor.plenty_refuel_<place>_<fuel>_cheapest` in Home Assistant (through its link, so no new token) for the Home
//! and Work of each person who allows it, for the fuels the admin picks: the cheapest price within the admin's
//! distance, with the station in its attributes. `<place>` is the person's name and the place's label
//! (`alice_home`), so two people's Homes never share a sensor.
//!
//! **A person allows it** on their own place: a `refuel` record of kind `place`, labelled `home` or `work`, with
//! `ha: true` (Plenty Refuel's place page, "Show in Home Assistant"). Nothing is sent for anyone else. A sensor is
//! only sent again when its price or station changes (and at least once an hour, as Home Assistant forgets states
//! set this way when it restarts).

use super::db::{fuel_id, Db};
use super::{num, update, HOUR};
use crate::app::App;
use refuel::fuel::Fuel;
use refuel::geo::State;
use serde_json::{json, Value};

/// The fuels the admin picked (U91 unless changed).
pub fn fuels(c: &Value) -> Vec<Fuel> {
    let f: Vec<Fuel> = c
        .pointer("/ha/fuels")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().and_then(super::db::fuel_of))
                .collect()
        })
        .unwrap_or_default();
    if f.is_empty() && c.pointer("/ha/fuels").is_none() {
        vec![Fuel::U91]
    } else {
        f
    }
}

/// How far from a place a station may be (km; 5 unless changed).
pub fn km(c: &Value) -> f64 {
    c.pointer("/ha/km")
        .and_then(Value::as_f64)
        .filter(|k| (0.5..=50.0).contains(k))
        .unwrap_or(5.0)
}

/// A name as part of an entity id: lower case letters, digits and single underscores.
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    out.trim_end_matches('_').to_string()
}

/// A price in tenths of a cent as Home Assistant shows it ("196.9").
pub fn cents(p: i64) -> String {
    format!("{}.{}", p / 10, (p % 10).abs())
}

/// A place a person allows: (entity's place part, its name, lat, lon).
pub fn places(app: &App) -> Vec<(String, String, f64, f64)> {
    let Ok(s) = app.store() else {
        return Vec::new();
    };
    let Ok(rows) = s.all_live("refuel") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (row, d) in rows {
        let label = d.get("label").and_then(Value::as_str).unwrap_or("");
        if d.get("kind").and_then(Value::as_str) != Some("place")
            || !matches!(label, "home" | "work")
            || d.get("ha").and_then(Value::as_bool) != Some(true)
        {
            continue;
        }
        let (Some(lat), Some(lon)) = (
            d.get("lat").and_then(Value::as_f64),
            d.get("lon").and_then(Value::as_f64),
        ) else {
            continue;
        };
        let Ok(Some(p)) = s.person(&row.owner) else {
            continue;
        };
        let who = slug(&p.name);
        let name = format!(
            "{}'s {}",
            p.name,
            if label == "home" { "Home" } else { "Work" }
        );
        out.push((
            format!("{}_{label}", if who.is_empty() { "someone" } else { &who }),
            name,
            lat,
            lon,
        ));
    }
    out
}

/// What one sensor says now.
pub fn reading(db: &Db, lat: f64, lon: f64, km: f64, fuel: Fuel) -> Value {
    let mut near = Vec::new();
    for st in State::near(lat, lon) {
        for s in db.stations(st.code()).unwrap_or_default() {
            if refuel::geo::km(lat, lon, s.lat, s.lon) <= km
                && !near.iter().any(|x: &refuel::prices::Station| x.id == s.id)
            {
                near.push(s);
            }
        }
    }
    let ids: Vec<String> = near.iter().map(|s| s.id.clone()).collect();
    let best = db
        .current(&ids, fuel)
        .unwrap_or_default()
        .into_iter()
        .min_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    match best.and_then(|(id, p, at)| near.iter().find(|s| s.id == id).map(|s| (s, p, at))) {
        Some((s, p, at)) => json!({
            "state": cents(p),
            "station": s.name,
            "brand": s.brand,
            "address": s.address,
            "station_id": s.id,
            "price_at": at,
            "stations_within": near.len(),
        }),
        None => json!({ "state": "unknown", "stations_within": near.len() }),
    }
}

/// Sends every sensor that changed (or all of them once an hour).
pub fn send(app: &App) {
    let Ok(c) = super::cfg(app) else { return };
    match app.store().map(|s| crate::ha::connected(&s)) {
        Ok(Ok(true)) => {}
        _ => return,
    }
    let now = app.clock.now();
    let every = num(c.get("ha"), "at").unwrap_or(0) + HOUR <= now;
    let dir = match app.store() {
        Ok(s) => s.dir.clone(),
        Err(_) => return,
    };
    let Ok(Some(db)) = Db::open(&dir, false) else {
        return;
    };
    let (fuels, km) = (fuels(&c), km(&c));
    let mut sent = c.pointer("/ha/sent").cloned().unwrap_or_else(|| json!({}));
    let mut failed = None;
    for (place, name, lat, lon) in places(app) {
        for fuel in &fuels {
            let r = reading(&db, lat, lon, km, *fuel);
            let entity = format!("sensor.plenty_refuel_{place}_{}_cheapest", fuel_id(*fuel));
            let mark = format!(
                "{}|{}",
                r.get("state").and_then(Value::as_str).unwrap_or(""),
                r.get("station_id").and_then(Value::as_str).unwrap_or("")
            );
            if !every && sent.get(&entity).and_then(Value::as_str) == Some(mark.as_str()) {
                continue;
            }
            let mut attrs = r.clone();
            if let Some(o) = attrs.as_object_mut() {
                o.remove("state");
                o.insert(
                    "friendly_name".into(),
                    json!(format!("{name} {} cheapest", fuel.name())),
                );
                o.insert("unit_of_measurement".into(), json!("c/L"));
                o.insert("icon".into(), json!("mdi:gas-station"));
                o.insert(
                    "attribution".into(),
                    json!("Plenty Refuel, through Plenty Connect"),
                );
            }
            let body = json!({ "state": r.get("state").cloned().unwrap_or(Value::Null), "attributes": attrs });
            match crate::ha::set_state(app, &entity, &body) {
                Ok(_) => crate::json::set(&mut sent, &entity, json!(mark)),
                Err(e) => {
                    failed = Some(e.message);
                    break;
                }
            }
        }
    }
    let _ = update(app, |cfg| {
        let Some(root) = cfg.as_object_mut() else {
            return;
        };
        let Some(h) = root
            .entry("ha")
            .or_insert_with(|| json!({}))
            .as_object_mut()
        else {
            return;
        };
        h.insert("sent".into(), sent);
        if every {
            h.insert("at".into(), json!(now));
        }
        match failed {
            Some(e) => h.insert("error".into(), json!(e)),
            None => h.remove("error"),
        };
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_names_and_prices() {
        assert_eq!(slug("Mary-Jane O'Brien"), "mary_jane_o_brien");
        assert_eq!(slug("  Zoë "), "zo");
        assert_eq!(cents(1969), "196.9");
        assert_eq!(cents(2000), "200.0");
        assert_eq!(fuels(&json!({})), vec![Fuel::U91]);
        assert_eq!(
            fuels(&json!({ "ha": { "fuels": ["diesel", "nope"] } })),
            vec![Fuel::Diesel]
        );
        assert!((km(&json!({ "ha": { "km": 99 } })) - 5.0).abs() < 1e-9);
    }
}
