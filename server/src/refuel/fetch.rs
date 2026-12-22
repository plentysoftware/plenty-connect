//! Fetching one state's stations and prices, with Refuel's own requests and parsers, and noting how it went in the
//! settings (its status, the next time it's due, NSW's calls). The store is never held while a source is asked.
//!
//! - Queensland and South Australia: fuel ids, brands and the site list once a day, prices each time.
//! - NSW (with the ACT and Tasmania): a token every 12 hours, the station list once a week, all prices the first
//!   time each day and only the new ones after; every call counted against the month's 2,400, spaced to last.
//! - Victoria: once a day (its prices are a day old anyway).
//! - WA: once a day, after tomorrow's prices are out (2:30 pm in Perth), today's and tomorrow's for each fuel.

use super::db::Db;
use super::{interval, num, state_cfg, state_mut, unseal, update, DAY, HOUR, MIN};
use crate::app::App;
use plenty_crypto::atrest;
use plenty_crypto::encoding::b64u;
use refuel::fuel::Fuel;
use refuel::prices::{Price, Station};
use refuel::sources::{informed, nsw, vic, wa, Request};
use serde_json::{json, Value};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(60);

/// What a source said, or why it didn't (in plain words).
pub type Got = Result<String, String>;

fn host(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_default()
}

/// Asks a source (`""` for 304: nothing new). The key never goes into the words.
pub fn get(app: &App, r: &Request, who: &str, timeout: Duration) -> Got {
    let headers: Vec<(&str, String)> = r
        .headers
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    let got = app
        .web
        .fetch(r.method, &r.url, &headers, None, timeout, &[]);
    let reply = match got {
        Ok(x) => x,
        Err(e) if e == "timeout" => return Err(format!("{who} didn't answer in time. The server tries again soon.")),
        Err(_) => return Err(format!("Couldn't reach {} (check the server can reach the internet). The server tries again soon.", host(&r.url))),
    };
    match reply.status {
        304 => Ok(String::new()),
        401 | 403 => Err(format!("{who} didn't accept the key. Check it was copied whole, or follow the steps again for a new one.")),
        429 => Err(format!("{who} says too many requests. The server tries again later.")),
        s if !(200..300).contains(&s) => Err(format!("{who} answered {s}. The server tries again soon.")),
        _ => Ok(String::from_utf8_lossy(&reply.body).into_owned()),
    }
}

fn unread(who: &str) -> impl Fn(String) -> String + '_ {
    move |_| format!("{who} sent something the server couldn't read. The server tries again soon.")
}

/// A random transaction id (NSW and Victoria want one a call).
fn txn() -> String {
    let b = plenty_crypto::keys::random_bytes(16);
    let h = crate::hex(&b);
    let p = |a: usize, z: usize| h.get(a..z).unwrap_or("");
    format!(
        "{}-{}-{}-{}-{}",
        p(0, 8),
        p(8, 12),
        p(12, 16),
        p(16, 20),
        p(20, 32)
    )
}

/// 2:35 pm in Perth (06:35 UTC; Perth has no daylight saving) after `now`.
pub fn next_wa(now: i64) -> i64 {
    let t = now.div_euclid(DAY) * DAY + 6 * HOUR + 35 * MIN;
    if t <= now {
        t + DAY
    } else {
        t
    }
}

/// What a fetch found.
struct Found {
    stations: Vec<Station>,
    prices: Vec<Price>,
    /// Settings to keep for next time (`sitesAt`, `token`…).
    notes: Vec<(&'static str, Value)>,
    /// NSW calls made.
    calls: u32,
}

/// Fetches one state now and notes how it went. Gives how many prices changed.
pub fn state(app: &App, id: &str, force: bool) -> usize {
    let Ok(c) = super::cfg(app) else { return 0 };
    let st = state_cfg(&c, id).cloned().unwrap_or_else(|| json!({}));
    let now = app.clock.now();
    let key = unseal(app, &format!("{id}/key"), st.get("key"));
    let dir = match app.store() {
        Ok(s) => s.dir.clone(),
        Err(_) => return 0,
    };
    let mut db = match Db::open(&dir, true) {
        Ok(Some(d)) => d,
        _ => return 0,
    };
    let every = interval(&c) * MIN;
    // NSW waits for its budget
    let mut nsw_next = None;
    let result = match id {
        "qld" => informed_state(
            app,
            &db,
            informed::QLD,
            "Fuel Prices Queensland",
            &key,
            &st,
            now,
        ),
        "sa" => informed_state(app, &db, informed::SA, "SA Fuel Pricing", &key, &st, now),
        "vic" => vic_state(app, &key),
        "wa" => wa_state(app, now),
        "nsw" => {
            let secret = unseal(app, "nsw/secret", st.get("secret"));
            let b = refuel::budget::nsw_read(
                c.get("nswBudget").and_then(Value::as_str).unwrap_or("{}"),
            );
            let kid = refuel::budget::key_id(&key);
            let sp = refuel::budget::nsw_spacing(&b, &kid, now, every);
            nsw_next = Some(now + sp.every_ms.max(every));
            if sp.stopped && !force {
                Err((
                    refuel::budget::nsw_words(&sp, &b, &kid, now).unwrap_or_default(),
                    0,
                ))
            } else {
                nsw_state(app, &db, &key, &secret, &st, now)
            }
        }
        _ => return 0,
    };
    let (outcome, calls) = match result {
        Ok(found) => {
            let mut n = 0;
            let ok = (|| -> rusqlite::Result<()> {
                if !found.stations.is_empty() {
                    db.put_stations(id, &found.stations, now)?;
                }
                n = db.put_prices(&found.prices, now)?;
                Ok(())
            })();
            match ok {
                Ok(()) => (Ok((found.notes, n)), found.calls),
                Err(e) => {
                    crate::log::line(&format!("plenty-connect: refuel {id}: {e}"));
                    (
                        Err("The server couldn't keep the prices. Check its log.".to_string()),
                        found.calls,
                    )
                }
            }
        }
        Err((e, calls)) => (Err(e), calls),
    };
    let _ = update(app, |cfg| {
        if calls > 0 {
            let mut b = refuel::budget::nsw_read(
                cfg.get("nswBudget").and_then(Value::as_str).unwrap_or("{}"),
            );
            let (month, _) = refuel::budget::month_of(now);
            b.spend(&refuel::budget::key_id(&key), &month, calls);
            crate::json::set(cfg, "nswBudget", json!(b.to_json()));
        }
        let Some(s) = state_mut(cfg, id) else { return };
        // a key changed or taken off while this ran: what was found is kept, the notes aren't
        if s.get("key") != st.get("key") {
            return;
        }
        s.insert("lastTry".into(), json!(now));
        match &outcome {
            Ok((notes, _)) => {
                s.remove("error");
                s.insert("lastOk".into(), json!(now));
                for (k, v) in notes {
                    s.insert((*k).into(), v.clone());
                }
                let next = match id {
                    "wa" => next_wa(now),
                    "vic" => now + DAY,
                    "nsw" => nsw_next.unwrap_or(now + every),
                    _ => now + every,
                };
                s.insert("next".into(), json!(next));
            }
            Err(e) => {
                s.insert("error".into(), json!(e));
                let wait = match id {
                    "wa" | "vic" => HOUR,
                    _ => every.max(15 * MIN),
                };
                s.insert("next".into(), json!(now + wait));
            }
        }
    });
    if let Err(e) = &outcome {
        crate::log::line(&format!("plenty-connect: Refuel couldn't fetch {id}: {e}"));
    }
    outcome.map(|(_, n)| n).unwrap_or(0)
}

type Step = Result<Found, (String, u32)>;

fn plain(e: String) -> (String, u32) {
    (e, 0)
}

/// Queensland and South Australia (the same API).
fn informed_state(
    app: &App,
    db: &Db,
    s: informed::Scheme,
    who: &str,
    token: &str,
    st: &Value,
    now: i64,
) -> Step {
    let reqs = informed::requests(s, token);
    let fuels_key = format!("fuels:{}", s.id);
    let mut fuels: Vec<(String, Fuel)> = db
        .get(&fuels_key)
        .ok()
        .flatten()
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default();
    let mut stations = Vec::new();
    let mut notes = Vec::new();
    let daily = num(Some(st), "sitesAt").unwrap_or(0) + DAY <= now
        || fuels.is_empty()
        || db.station_count(s.id).unwrap_or(0) == 0;
    if daily {
        let ask = |i: usize| -> Got {
            reqs.get(i)
                .map_or_else(|| Err(String::new()), |r| get(app, r, who, TIMEOUT))
        };
        fuels = informed::fuel_types(&ask(0).map_err(plain)?)
            .map_err(unread(who))
            .map_err(plain)?;
        let brands = informed::brands(&ask(1).map_err(plain)?)
            .map_err(unread(who))
            .map_err(plain)?;
        stations = informed::sites(s, &ask(2).map_err(plain)?, &brands)
            .map_err(unread(who))
            .map_err(plain)?;
        if let Ok(j) = serde_json::to_string(&fuels) {
            let _ = db.put(&fuels_key, &j);
        }
        notes.push(("sitesAt", json!(now)));
    }
    let body = reqs
        .get(3)
        .map_or_else(|| Err(String::new()), |r| get(app, r, who, TIMEOUT))
        .map_err(plain)?;
    let prices = informed::prices(s, &body, &fuels)
        .map_err(unread(who))
        .map_err(plain)?;
    Ok(Found {
        stations,
        prices,
        notes,
        calls: 0,
    })
}

/// Victoria: brands, then every station with its prices.
fn vic_state(app: &App, id: &str) -> Step {
    let who = "Service Victoria";
    let reqs = vic::requests(id, &txn());
    let ask = |i: usize| -> Got {
        reqs.get(i)
            .map_or_else(|| Err(String::new()), |r| get(app, r, who, TIMEOUT))
    };
    let brands = vic::brands(&ask(0).map_err(plain)?)
        .map_err(unread(who))
        .map_err(plain)?;
    let (stations, prices) = vic::read(&ask(1).map_err(plain)?, &brands)
        .map_err(unread(who))
        .map_err(plain)?;
    Ok(Found {
        stations,
        prices,
        notes: Vec::new(),
        calls: 0,
    })
}

/// WA: today's prices for each fuel, and tomorrow's once they're out. A feed that fails fails the lot (the server
/// tries again in an hour), so a half list never looks whole.
fn wa_state(app: &App, now: i64) -> Step {
    let who = "FuelWatch";
    let tomorrow = wa::tomorrow_out(now);
    let mut stations: Vec<Station> = Vec::new();
    let mut prices = Vec::new();
    for (product, fuel) in wa::PRODUCTS {
        for day in [false, true] {
            if day && !tomorrow {
                continue;
            }
            let body = get(app, &wa::request(product, day), who, TIMEOUT).map_err(plain)?;
            let (s, p) = wa::read(&body, fuel, day)
                .map_err(unread(who))
                .map_err(plain)?;
            for x in s {
                if !stations.iter().any(|y| y.id == x.id) {
                    stations.push(x);
                }
            }
            prices.extend(p);
        }
    }
    Ok(Found {
        stations,
        prices,
        notes: Vec::new(),
        calls: 0,
    })
}

/// NSW: a token when it's run out, the station list weekly, then the prices (all of them the first time each day).
fn nsw_state(app: &App, db: &Db, key: &str, secret: &str, st: &Value, now: i64) -> Step {
    let who = "The NSW Fuel API";
    let mut calls = 0u32;
    let mut notes = Vec::new();
    let mut token = unseal(app, "nsw/token", st.get("token"));
    if token.is_empty() || num(Some(st), "tokenUntil").unwrap_or(0) <= now + 5 * MIN {
        calls += 1;
        let body =
            get(app, &nsw::token_request(key, secret), who, TIMEOUT).map_err(|e| (e, calls))?;
        let (t, ms) = nsw::token(&body).map_err(|_| {
            (
                format!("{who} didn't give a token. Check the API Key and API Secret."),
                calls,
            )
        })?;
        token = t;
        // a token that can't be sealed isn't kept (NSW is asked for a new one next time), never kept unsealed
        let sealed = match app.store() {
            Ok(s) => match atrest::seal(s.key(), token.as_bytes(), "refuel/nsw/token") {
                Ok(b) => b64u(&b),
                Err(_) => String::new(),
            },
            Err(_) => String::new(),
        };
        notes.push(("token", json!(sealed)));
        notes.push(("tokenUntil", json!(now + ms)));
    }
    let full = num(Some(st), "fullAt").unwrap_or(0) + DAY <= now;
    let stamp = nsw::stamp(now);
    let mut reqs = nsw::requests(key, &token, &stamp, &txn(), full).into_iter();
    let (Some(mut lovs), Some(prices_req)) = (reqs.next(), reqs.next()) else {
        return Err((String::new(), calls));
    };
    let mut stations = Vec::new();
    let lovs_at = num(Some(st), "lovsAt").unwrap_or(0);
    if lovs_at + 7 * DAY <= now || db.station_count("nsw").unwrap_or(0) == 0 {
        // the list changed since we last had it (all of it the first time)
        let since = if db.station_count("nsw").unwrap_or(0) == 0 {
            nsw::stamp(0)
        } else {
            nsw::stamp(lovs_at)
        };
        for h in &mut lovs.headers {
            if h.0 == "if-modified-since" {
                h.1.clone_from(&since);
            }
        }
        calls += 1;
        let body = get(app, &lovs, who, TIMEOUT).map_err(|e| (e, calls))?;
        if !body.is_empty() {
            stations = nsw::stations(&body).map_err(|_| (unread(who)(String::new()), calls))?;
        }
        notes.push(("lovsAt", json!(now)));
    }
    calls += 1;
    let body = get(app, &prices_req, who, TIMEOUT).map_err(|e| (e, calls))?;
    let prices = if body.is_empty() {
        Vec::new()
    } else {
        nsw::prices(&body).map_err(|_| (unread(who)(String::new()), calls))?
    };
    if full {
        notes.push(("fullAt", json!(now)));
    }
    Ok(Found {
        stations,
        prices,
        notes,
        calls,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wa_waits_for_tomorrows_prices() {
        // 06:00 UTC (2 pm in Perth): later today; 07:00 UTC: tomorrow
        let day = 20_000 * DAY;
        assert_eq!(next_wa(day + 6 * HOUR), day + 6 * HOUR + 35 * MIN);
        assert_eq!(next_wa(day + 7 * HOUR), day + DAY + 6 * HOUR + 35 * MIN);
    }

    #[test]
    fn transaction_ids_look_like_uuids() {
        let t = txn();
        assert_eq!(t.len(), 36);
        assert_eq!(t.matches('-').count(), 4);
    }
}
