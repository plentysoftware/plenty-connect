//! Feature `refuel-chargers` (Declan's answer R3: show every charger location from the open sources): once a week
//! the server fetches OpenStreetMap's charging stations for all of Australia (one Overpass query, so phones never
//! ask the public Overpass server), Open Charge Map's (with the admin's key) and the QLD, NSW and VIC government
//! lists, and merges them with Refuel's own rules (same site within 50 m and the same operator; each field from the
//! most official source). Each state's list is kept with an ETag; a site near a border is in both states' lists.
//! A source that fails keeps its last good list until the next week.

use super::db::Db;
use super::fetch::get;
use super::{unseal, update, DAY};
use crate::app::App;
use refuel::chargers::{merge, Site};
use refuel::geo::State;
use refuel::sources::{gov, ocm, osm, Request};
use serde_json::{json, Map, Value};
use std::time::Duration;

/// Overpass's query for every charging station in Australia.
pub const OSM_QUERY: &str = "[out:json][timeout:300];area[\"ISO3166-1\"=\"AU\"][admin_level=2]->.a;nwr[\"amenity\"=\"charging_station\"](area.a);out center tags;";

fn user_agent() -> (String, String) {
    (
        "User-Agent".into(),
        format!(
            "PlentyConnect/{} (a household server for Plenty Refuel)",
            env!("CARGO_PKG_VERSION")
        ),
    )
}

fn encode(q: &str) -> String {
    q.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// OpenStreetMap's call: the whole country at once.
pub fn osm_request() -> Request {
    Request::get(
        format!("{}?data={}", osm::OVERPASS, encode(OSM_QUERY)),
        vec![user_agent()],
    )
}

/// Open Charge Map's call: the whole country at once.
pub fn ocm_request(key: &str) -> Request {
    Request::get(
        format!(
            "{}?output=json&countrycode=AU&compact=true&verbose=false&maxresults=100000",
            ocm::BASE
        ),
        vec![("X-API-Key".into(), key.trim().into()), user_agent()],
    )
}

/// Each source's sites, or why it failed.
fn fetch_all(
    app: &App,
    ocm_key: &str,
    use_osm: bool,
    use_gov: bool,
) -> Vec<(&'static str, Result<Vec<Site>, String>)> {
    let long = Duration::from_secs(300);
    let mut out = Vec::new();
    if use_osm {
        let r = get(app, &osm_request(), "OpenStreetMap (Overpass)", long).and_then(|b| {
            osm::read(&b).map_err(|_| {
                "OpenStreetMap (Overpass) sent something the server couldn't read.".to_string()
            })
        });
        out.push(("osm", r));
    }
    if !ocm_key.is_empty() {
        let r = get(app, &ocm_request(ocm_key), "Open Charge Map", long).and_then(|b| {
            ocm::read(&b)
                .map_err(|_| "Open Charge Map sent something the server couldn't read.".to_string())
        });
        out.push(("ocm", r));
    }
    if use_gov {
        let mut sites = Vec::new();
        let mut errs = Vec::new();
        let short = Duration::from_secs(120);
        for r in gov::requests() {
            let got = get(app, &r, "A government charger list", short);
            match got {
                Ok(body) if r.url == gov::QLD => sites.extend(gov::qld(&body)),
                Ok(body) if r.url == gov::VIC => match gov::vic(&body) {
                    Ok(s) => sites.extend(s),
                    Err(_) => errs.push("Victoria's list couldn't be read.".to_string()),
                },
                Ok(body) => match gov::nsw_csv_url(&body) {
                    Some(csv) => {
                        match get(app, &Request::get(csv, vec![]), "NSW's charger list", short) {
                            Ok(text) => sites.extend(gov::nsw(&text)),
                            Err(e) => errs.push(e),
                        }
                    }
                    None => errs.push("NSW's charger list couldn't be found.".to_string()),
                },
                Err(e) => errs.push(e),
            }
        }
        out.push((
            "gov",
            if errs.is_empty() || !sites.is_empty() {
                Ok(sites)
            } else {
                Err(errs.join(" "))
            },
        ));
    }
    out
}

/// Every site into each state it's in (or near), merged.
pub fn by_state(all: &[Site]) -> Vec<(State, Vec<Site>)> {
    State::ALL
        .iter()
        .map(|s| {
            let here: Vec<Site> = all
                .iter()
                .filter(|x| State::near(x.lat, x.lon).contains(s))
                .cloned()
                .collect();
            (*s, merge(here))
        })
        .collect()
}

/// Fetches and merges the chargers now, and notes how it went.
pub fn refresh(app: &App) {
    let Ok(c) = super::cfg(app) else { return };
    let ch = c.get("chargers").cloned().unwrap_or_else(|| json!({}));
    let now = app.clock.now();
    let ocm_key = unseal(app, "ocm/key", ch.get("ocmKey"));
    let use_osm = ch.get("osm").and_then(Value::as_bool) != Some(false);
    let use_gov = ch.get("gov").and_then(Value::as_bool) != Some(false);
    let dir = match app.store() {
        Ok(s) => s.dir.clone(),
        Err(_) => return,
    };
    let Ok(Some(db)) = Db::open(&dir, true) else {
        return;
    };
    let got = fetch_all(app, &ocm_key, use_osm, use_gov);
    let mut notes = Map::new();
    let mut errors = Vec::new();
    for (name, r) in &got {
        match r {
            Ok(sites) => {
                if let Ok(j) = serde_json::to_string(sites) {
                    let _ = db.put(&format!("chargers-src:{name}"), &j);
                }
                notes.insert((*name).into(), json!({ "ok": now, "count": sites.len() }));
            }
            Err(e) => {
                let was = ch
                    .pointer(&format!("/sources/{name}/ok"))
                    .cloned()
                    .unwrap_or(Value::Null);
                notes.insert((*name).into(), json!({ "ok": was, "error": e }));
                errors.push(e.clone());
            }
        }
    }
    // every source in use, from this week or its last good list
    let mut all: Vec<Site> = Vec::new();
    for name in ["osm", "ocm", "gov"] {
        let used = match name {
            "osm" => use_osm,
            "ocm" => !ocm_key.is_empty(),
            _ => use_gov,
        };
        if !used {
            continue;
        }
        if let Ok(Some(j)) = db.get(&format!("chargers-src:{name}")) {
            all.extend(serde_json::from_str::<Vec<Site>>(&j).unwrap_or_default());
        }
    }
    for (state, sites) in by_state(&all) {
        if let Err(e) = db.put_chargers(state.code(), &sites, now) {
            crate::log::line(&format!("plenty-connect: refuel chargers: {e}"));
        }
    }
    let all_failed = !got.is_empty() && got.iter().all(|(_, r)| r.is_err());
    let _ = update(app, |cfg| {
        let Some(root) = cfg.as_object_mut() else {
            return;
        };
        let Some(x) = root
            .entry("chargers")
            .or_insert_with(|| json!({}))
            .as_object_mut()
        else {
            return;
        };
        x.insert("lastTry".into(), json!(now));
        x.insert("sources".into(), Value::Object(notes));
        if errors.is_empty() {
            x.remove("error");
        } else {
            x.insert("error".into(), json!(errors.join(" ")));
        }
        if all_failed {
            x.insert("next".into(), json!(now + DAY));
        } else {
            x.insert("lastOk".into(), json!(now));
            x.insert("next".into(), json!(now + 7 * DAY));
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn sample(name: &str) -> String {
        std::fs::read_to_string(format!(
            "{}/../test/refuel/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn the_whole_country_in_one_query_each() {
        let o = osm_request();
        assert!(o
            .url
            .starts_with("https://overpass-api.de/api/interpreter?data="));
        assert!(o.url.contains("ISO3166-1"));
        assert!(o.position_free(), "no one's position");
        let c = ocm_request(" made-up ");
        assert!(c.url.contains("countrycode=AU") && !c.url.contains("boundingbox"));
        assert!(c
            .headers
            .iter()
            .any(|(k, v)| k == "X-API-Key" && v == "made-up"));
    }

    #[test]
    fn every_open_list_merged_by_state() {
        let mut all = osm::read(&sample("osm-chargers.json")).unwrap();
        let ocm = ocm::read(&sample("ocm-poi.json")).unwrap();
        let mut gov_sites = gov::qld(&sample("qld-gov-chargers.csv"));
        gov_sites.extend(gov::nsw(&sample("nsw-gov-chargers.csv")));
        gov_sites.extend(gov::vic(&sample("vic-gov-chargers.json")).unwrap());
        assert!(
            !all.is_empty() && !ocm.is_empty() && !gov_sites.is_empty(),
            "each source reads"
        );
        all.extend(ocm);
        all.extend(gov_sites);
        let n = all.len();
        let states = by_state(&all);
        let total: usize = states.iter().map(|(_, s)| s.len()).sum();
        assert!(total > 0 && total <= n * 2, "{total} of {n}");
        let qld = &states.iter().find(|(s, _)| *s == State::Qld).unwrap().1;
        assert!(!qld.is_empty(), "Queensland has chargers in the samples");
        assert!(qld
            .iter()
            .all(|s| State::near(s.lat, s.lon).contains(&State::Qld)));
    }
}
