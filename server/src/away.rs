//! Away from home, made easy (0.36.2, K6, `away-guide` in hello.features): three ways for phones to reach the server
//! when they're out, each with plain trade-offs and its steps, and Test from outside.
//!
//! - **Tailscale:** a private network app on each phone (free). No router change.
//! - **Cloudflare Tunnel:** a web address through Cloudflare (free). No router change.
//! - **A port on your router:** forwarded to the server, with a free certificate.
//!
//! A phone's test (`GET /api/v1/away/check`) says how it reached the server: through Tailscale (an address in
//! 100.64.0.0/10), Cloudflare (its `cf-connecting-ip` header), from away another way, or from home. Each phone's last
//! answer is kept, so the Tailscale steps can say "4 of 6 phones". The steps the server can see tick themselves (the
//! away address set; phones through Tailscale); the admin ticks the rest.
//!
//! Kept in `meta` as `away-guide` (`{ method, done }`) and `away-seen:<device>`. Routes: `GET` and `PUT
//! /api/v1/web/away` (admins), `GET /api/v1/away/check` (phones).

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::Store;
use serde_json::{json, Value};

const KEY: &str = "away-guide";
/// The ways, in the order the page offers them: (id, its name, what it is, its steps as (id, words)).
type Method = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);
const METHODS: [Method; 3] = [
    (
        "tailscale",
        "Tailscale",
        "A private network app on each phone · free",
        &[
            (
                "server",
                "Install Tailscale on the server (tailscale.com/download), and sign in",
            ),
            (
                "phones",
                "Install Tailscale on each phone and sign in to the same account",
            ),
            (
                "address",
                "Put the server's Tailscale name in Addresses, as the away address",
            ),
        ],
    ),
    (
        "cloudflare",
        "Cloudflare Tunnel",
        "A web address, no router change · free",
        &[
            ("account", "Add your domain to a free Cloudflare account"),
            (
                "tunnel",
                "Run cloudflared beside the server and point a tunnel at it",
            ),
            (
                "address",
                "Put the tunnel's address in Addresses, as the away address",
            ),
        ],
    ),
    (
        "router",
        "A port on your router",
        "With a free certificate",
        &[
            ("port", "Forward port 443 on your router to the server"),
            (
                "certificate",
                "Get a free certificate for your address (for example with Caddy)",
            ),
            (
                "address",
                "Put that address in Addresses, as the away address",
            ),
        ],
    ),
];

const BAD_METHOD: &str = "Choose tailscale, cloudflare or router.";

/// How a request reached the server.
fn via(c: &Ctx) -> &'static str {
    let tailnet = c.ip.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| {
        let o = ip.octets();
        o[0] == 100 && (64..128).contains(&o[1])
    });
    if tailnet {
        "tailscale"
    } else if c.header("cf-connecting-ip").is_some() {
        "cloudflare"
    } else if c.home {
        "home"
    } else {
        "away"
    }
}

fn chosen(s: &Store) -> Result<Value, HttpError> {
    Ok(s.meta_get(KEY)?
        .unwrap_or_else(|| json!({ "method": null, "done": [] })))
}

/// How many phones last reached the server this way, of all the phones.
fn phones_via(s: &Store, how: &str) -> Result<(usize, usize), HttpError> {
    let devices = s.devices(false)?;
    let mut n = 0;
    for d in &devices {
        let seen = s.meta_get(&format!("away-seen:{}", d.id))?;
        if seen
            .and_then(|v| v.get("via").and_then(Value::as_str).map(str::to_string))
            .as_deref()
            == Some(how)
        {
            n += 1;
        }
    }
    Ok((n, devices.len()))
}

fn out(s: &Store) -> Result<Value, HttpError> {
    let c = chosen(s)?;
    let done: Vec<String> = c
        .get("done")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let house = s.house()?;
    let away = crate::web::addresses(house.as_ref())
        .get("away")
        .cloned()
        .unwrap_or(Value::Null);
    let (ts, all) = phones_via(s, "tailscale")?;
    let methods: Vec<Value> = METHODS
        .iter()
        .map(|(id, name, what, steps)| {
            let steps: Vec<Value> = steps
                .iter()
                .map(|(sid, words)| {
                    let key = format!("{id}:{sid}");
                    let by_itself = match *sid {
                        "address" => Some(!away.is_null()),
                        "phones" => Some(all > 0 && ts == all),
                        _ => None,
                    };
                    let line = (*sid == "phones").then(|| format!("{ts} of {all} phones"));
                    json!({ "id": sid, "words": words, "done": by_itself.unwrap_or(done.contains(&key)),
                        "byItself": by_itself.is_some(), "line": line })
                })
                .collect();
            json!({ "id": id, "name": name, "what": what, "steps": steps })
        })
        .collect();
    Ok(json!({ "method": c.get("method"), "methods": methods, "away": away }))
}

/// Server health's Away address row (0.36.4, K5): `{ method, name, set }`, the way chosen (null before one is)
/// and whether the away address is set.
pub(crate) fn summary(s: &Store) -> Result<Value, HttpError> {
    let c = chosen(s)?;
    let method = c.get("method").and_then(Value::as_str);
    let name = METHODS.iter().find(|m| Some(m.0) == method).map(|m| m.1);
    let house = s.house()?;
    let set = crate::web::addresses(house.as_ref())
        .get("away")
        .is_some_and(|v| !v.is_null());
    Ok(json!({ "method": method, "name": name, "set": set }))
}

/// `GET /api/v1/web/away`: `{ method, methods: [{ id, name, what, steps: [{ id, words, done, byItself, line }] }],
/// away }`; `method` is null until one is picked.
pub fn get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    Ok(Answer::Json(out(&s)?))
}

/// `PUT /api/v1/web/away`: `{ method?, step?, done? }`: picks a way, or ticks one of its steps (`step` with
/// `done: true` or `false`). 400 `method` or `step`.
pub fn put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let mut s = c.app.store()?;
    let mut kept = chosen(&s)?;
    if let Some(m) = c.body.get("method") {
        let m = m.as_str().filter(|m| METHODS.iter().any(|x| x.0 == *m));
        let Some(m) = m else {
            return Err(HttpError::new(400, "method", BAD_METHOD));
        };
        crate::json::set(&mut kept, "method", json!(m));
    }
    if let Some(step) = c.body.get("step").and_then(Value::as_str) {
        let method = kept.get("method").and_then(Value::as_str).unwrap_or("");
        let known = METHODS
            .iter()
            .find(|x| x.0 == method)
            .is_some_and(|x| x.3.iter().any(|(sid, _)| *sid == step));
        if !known {
            return Err(HttpError::new(
                400,
                "step",
                "Pick a way first, then one of its steps.",
            ));
        }
        let key = format!("{method}:{step}");
        let mut done: Vec<String> = kept
            .get("done")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        done.retain(|k| *k != key);
        if c.body.get("done").and_then(Value::as_bool) == Some(true) {
            done.push(key);
        }
        crate::json::set(&mut kept, "done", json!(done));
    }
    s.meta_set(KEY, &kept)?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note(
        "away-guide-changed",
        &json!({ "method": kept.get("method"), "by": by }),
    )?;
    Ok(Answer::Json(out(&s)?))
}

/// `GET /api/v1/away/check` (phones): Test from outside. `{ ok, via, home, at }`: `via` is `tailscale`,
/// `cloudflare`, `away` or `home`. The phone's answer is kept for the guide.
pub fn check(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let how = via(c);
    let app = c.app.clone();
    let s = app.store()?;
    let now = app.clock.now();
    s.meta_set(
        &format!("away-seen:{}", dev.id),
        &json!({ "via": how, "at": now }),
    )?;
    let out = json!({ "ok": true, "via": how, "home": c.home, "at": now });
    Ok(Answer::Json(out))
}
