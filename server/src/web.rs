//! The helpers `api.mjs` makes before its routes: who's asking and from where, the web page's own origin, sign-ins,
//! the brakes on wrong passphrases and codes, names, the household's addresses and join links.

use crate::api::Ctx;
use crate::error::HttpError;
use crate::jsstr::{collapse, js_len};
use crate::names::name_key;
use crate::net::is_home_address;
use crate::people::Person;
use crate::store::Store;
use plenty_crypto::encoding::{b64u, sha256};
use serde_json::{json, Value};
use std::collections::HashMap;

/// A web sign-in lasts 30 days.
pub const SESSION_TTL: i64 = 30 * 24 * 3600 * 1000;
/// A QR code's join code lasts 15 minutes.
pub const INVITE_TTL: i64 = 15 * 60 * 1000;
/// The sign-in cookie's name.
pub const COOKIE: &str = "plenty_session";
const NAME_MAX: usize = 60;
const ACCOUNT_WINDOW: i64 = 15 * 60_000;

/// A name, tidied, or Node's words for what's wrong (`cleanName`).
pub fn clean_name(n: Option<&Value>, what: &str) -> Result<String, HttpError> {
    let s = collapse(&crate::jsstr::js_string(n));
    if s.is_empty() {
        return Err(HttpError::new(400, "name", format!("Give it a {what}.")));
    }
    if js_len(&s) > NAME_MAX {
        return Err(HttpError::new(
            400,
            "name",
            format!("Keep the {what} under {NAME_MAX} characters."),
        ));
    }
    Ok(s)
}

/// The brakes on wrong tries (`fails`, `accounts`, `brake`), kept in memory as in Node (gone on a restart).
#[derive(Default)]
pub struct Brakes {
    fails: HashMap<String, (u32, i64)>,
    accounts: HashMap<String, Account>,
    brake: (u32, i64, i64),
    /// The proxy warning has been logged once.
    pub warned: bool,
}

#[derive(Clone, Copy, Default)]
struct Account {
    n: u32,
    since: i64,
    until: i64,
    level: u32,
}

impl Brakes {
    /// Refuses with 429 while a brake is on (`slowDown`).
    pub fn slow_down(
        &self,
        now: i64,
        ip: &str,
        home: bool,
        account: Option<&str>,
        brake_too: bool,
    ) -> Result<(), HttpError> {
        if self.fails.get(ip).is_some_and(|(_, until)| *until > now) {
            return Err(HttpError::new(
                429,
                "slow",
                "Too many wrong tries. Wait a minute and try again.",
            ));
        }
        if let Some(acc) = account {
            if let Some(a) = self.accounts.get(&name_key(acc)) {
                if a.until > now && (!home || a.n >= 30) {
                    return Err(HttpError::new(
                        429,
                        "slow",
                        if home {
                            "Too many wrong passphrases for that name lately. Wait a few minutes and try again."
                        } else {
                            "Too many tries for that name. Sign in at home, or with your phone."
                        },
                    ));
                }
            }
        }
        if brake_too && self.brake.2 > now && !home {
            return Err(HttpError::new(
                429,
                "slow",
                "Too many wrong tries lately. Wait a few minutes and try again.",
            ));
        }
        Ok(())
    }

    /// Counts a wrong try (`failed`).
    pub fn failed(
        &mut self,
        now: i64,
        ip: &str,
        home: bool,
        account: Option<&str>,
        brake_too: bool,
    ) {
        let f = self.fails.entry(ip.to_string()).or_insert((0, 0));
        f.0 += 1;
        if f.0 >= 5 {
            let wait = 60_000f64 * 2f64.powi(i32::try_from(f.0 - 5).unwrap_or(30));
            #[allow(clippy::cast_possible_truncation)]
            {
                f.1 = now + wait.min(3_600_000.0) as i64;
            }
        }
        if self.fails.len() > 10_000 {
            self.fails.retain(|_, v| v.1 >= now);
        }
        if let Some(acc) = account {
            let a = self.accounts.entry(name_key(acc)).or_insert(Account {
                n: 0,
                since: now,
                until: 0,
                level: 0,
            });
            if now - a.since > ACCOUNT_WINDOW && a.until < now {
                a.n = 0;
                a.since = now;
            }
            a.n += 1;
            if a.n >= 10 {
                let wait = ACCOUNT_WINDOW as f64 * 2f64.powi(i32::try_from(a.level).unwrap_or(7));
                #[allow(clippy::cast_possible_truncation)]
                {
                    a.until = now + wait.min(86_400_000.0) as i64;
                }
                a.level = (a.level + 1).min(7);
            }
            if self.accounts.len() > 10_000 {
                self.accounts
                    .retain(|_, v| !(v.until < now && now - v.since > ACCOUNT_WINDOW));
            }
        }
        if !brake_too || home {
            return;
        }
        if now - self.brake.1 > 600_000 {
            self.brake.0 = 0;
            self.brake.1 = now;
        }
        self.brake.0 += 1;
        if self.brake.0 > 30 {
            self.brake.2 = now + 300_000;
        }
    }

    /// A right passphrase from this address clears its count (`fails.delete(ip)`).
    pub fn clear(&mut self, ip: &str) {
        self.fails.remove(ip);
    }
}

/// The cookie's token from the request (`cookieOf`).
pub fn cookie_of(c: &Ctx) -> Option<String> {
    let h = c.header("cookie")?;
    let at = format!("{COOKIE}=");
    let mut rest = h.as_str();
    loop {
        let i = rest.find(&at)?;
        let before_ok = i == 0
            || rest[..i]
                .trim_end_matches(char::is_whitespace)
                .ends_with(';');
        let after = &rest[i + at.len()..];
        if before_ok {
            let token: String = after
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-')
                .collect();
            return if token.is_empty() { None } else { Some(token) };
        }
        rest = after;
    }
}

/// The web page's admin, signed in (`needWeb`).
pub fn need_web(c: &Ctx, s: &Store) -> Result<(String, Person), HttpError> {
    let denied = || {
        HttpError::new(
            401,
            "signin",
            "Sign in with your name and passphrase (admins only).",
        )
    };
    let t = cookie_of(c).ok_or_else(denied)?;
    let person = s.session(&t)?.flatten().ok_or_else(denied)?;
    let p = s.person(&person)?.filter(|p| p.admin).ok_or_else(denied)?;
    Ok((t, p))
}

/// A new sign-in and its cookie (`newSession`).
pub fn new_session(c: &mut Ctx, s: &Store, person: &str) -> Result<(), HttpError> {
    let token = b64u(&plenty_crypto::keys::random_bytes(32));
    let ua = crate::jsstr::js_slice(&c.header("user-agent").unwrap_or_default(), 120);
    s.add_session(&token, SESSION_TTL, Some(&ua), Some(person))?;
    let secure = if c
        .header("x-forwarded-proto")
        .is_some_and(|p| p.to_ascii_lowercase().contains("https"))
    {
        "; Secure"
    } else {
        ""
    };
    c.set_header(
        "set-cookie",
        format!(
            "{COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}{secure}",
            SESSION_TTL / 1000
        ),
    );
    Ok(())
}

/// Web routes only answer the server's own page (`sameOrigin`).
pub fn same_origin(c: &Ctx, house: Option<&Value>) -> Result<(), HttpError> {
    let Some(origin) = c.header("origin") else {
        return Ok(());
    };
    let o = url::Url::parse(&origin).ok().and_then(|u| {
        u.host_str().map(|h| match u.port() {
            Some(p) => format!("{h}:{p}"),
            None => h.to_string(),
        })
    });
    let host_of = |u: &str| {
        url::Url::parse(u).ok().and_then(|u| {
            u.host_str().map(|h| match u.port() {
                Some(p) => format!("{h}:{p}"),
                None => h.to_string(),
            })
        })
    };
    let mut allowed: Vec<String> = Vec::new();
    for x in [c.header("host"), c.header("x-forwarded-host")]
        .into_iter()
        .flatten()
    {
        allowed.push(x);
    }
    for k in ["home", "away"] {
        if let Some(h) = house
            .and_then(|h| h.get(k))
            .and_then(Value::as_str)
            .and_then(host_of)
        {
            allowed.push(h);
        }
    }
    let allowed: Vec<String> = allowed
        .iter()
        .map(|x| x.split(',').next().unwrap_or("").trim().to_lowercase())
        .collect();
    match o {
        Some(o) if allowed.contains(&o.to_lowercase()) => Ok(()),
        _ => Err(HttpError::new(
            403,
            "origin",
            "That request came from another web page, so it was refused.",
        )),
    }
}

/// The household's two addresses (`addresses`).
pub fn addresses(house: Option<&Value>) -> Value {
    let get = |k: &str| {
        house
            .and_then(|h| h.get(k))
            .filter(|v| v.as_str().is_some_and(|s| !s.is_empty()))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let mut out = json!({ "home": get("home"), "away": get("away") });
    // 0.36.0 (SEC-09): the home server's own certificate, when it has one (only there when set)
    let cert = get("homeCert");
    if !cert.is_null() {
        crate::json::set(&mut out, "homeCert", cert);
    }
    out
}

/// A certificate's SHA-256 fingerprint as people copy it (with colons or spaces, any case), as 64 lowercase hex
/// letters; `None` if it isn't one.
pub fn cert_fingerprint(given: &str) -> Option<String> {
    let hex: String = given
        .chars()
        .filter(|c| !matches!(c, ':' | ' '))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let ok = hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit());
    ok.then_some(hex)
}

/// The link a phone gets from a QR code (`joinLink`).
pub fn join_link(s: &Store, house: Option<&Value>, code: &str) -> String {
    let fp = plenty_crypto::boxv1::fingerprint(&s.box_key.spki);
    let mut q = vec![
        ("s", s.server_id.clone()),
        ("c", code.to_string()),
        ("k", fp),
    ];
    let a = addresses(house);
    if let Some(h) = a.get("home").and_then(Value::as_str) {
        q.push(("h", h.to_string()));
    }
    if let Some(w) = a.get("away").and_then(Value::as_str) {
        q.push(("a", w.to_string()));
    }
    // 0.36.0 (SEC-09): the phone pins the home server's own certificate, as it pins the box key
    if let Some(t) = a.get("homeCert").and_then(Value::as_str) {
        q.push(("t", t.to_string()));
    }
    let enc: Vec<String> = q
        .iter()
        .map(|(k, v)| format!("{k}={}", form_encode(v)))
        .collect();
    format!("plentyconnect://join?{}", enc.join("&"))
}

/// URLSearchParams' encoding: letters, digits and `*-._` as they are, space as `+`, the rest %XX.
pub fn form_encode(v: &str) -> String {
    let mut out = String::new();
    for b in v.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// `encodeURIComponent`: letters, digits and `-_.!~*'()` as they are, the rest %XX (UTF-8).
pub fn uri_component(v: &str) -> String {
    let mut out = String::new();
    for b in v.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A phone's group: its Android ID, hashed with this server's id (`groupOf`).
pub fn group_of(server_id: &str, g: Option<&Value>) -> Option<String> {
    let x = crate::jsstr::js_string(g);
    let x = crate::jsstr::js_trim(&x);
    let ok = (8..=128).contains(&x.len())
        && x.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    ok.then(|| {
        b64u(&sha256(format!("{server_id}\n{x}").as_bytes()))
            .chars()
            .take(22)
            .collect()
    })
}

/// Which install of an app a phone is (`installOf`).
pub fn install_of(x: Option<&Value>) -> Option<String> {
    let v = crate::jsstr::js_string(x);
    let v = crate::jsstr::js_trim(&v).to_string();
    let ok = (16..=64).contains(&v.len())
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    ok.then_some(v)
}

/// Learns a home or away address from how the page was opened, if there isn't one (`learnAddress`).
pub fn learn_address(c: &Ctx, s: &Store) -> Result<(), HttpError> {
    let Some(host) = c.header("x-forwarded-host").or_else(|| c.header("host")) else {
        return Ok(());
    };
    let proto = if c
        .header("x-forwarded-proto")
        .is_some_and(|p| p.to_ascii_lowercase().contains("https"))
    {
        "https"
    } else {
        "http"
    };
    let Some(place) = crate::addr::place_of(&format!("{proto}://{host}")) else {
        return Ok(());
    };
    let Some(mut h) = s.house()? else {
        return Ok(());
    };
    let empty = |h: &Value, k: &str| {
        h.get(k)
            .is_none_or(|v| v.is_null() || v.as_str() == Some(""))
    };
    match place {
        crate::addr::Place::Home { addr, .. } => {
            if empty(&h, "home") {
                crate::json::set(&mut h, "home", Value::String(addr));
            }
        }
        crate::addr::Place::Away(addr) => {
            if empty(&h, "away") {
                crate::json::set(&mut h, "away", Value::String(addr));
            }
        }
    }
    s.meta_set("house", &h)?;
    Ok(())
}

/// Whether two-step sign-in is needed from here (`twoStepOf`, `needed`).
pub fn two_step_needed(house: Option<&Value>, home: bool) -> bool {
    let t = house.and_then(|h| h.get("twoStep"));
    let flag = |k: &str| t.and_then(|t| t.get(k));
    let truthy = |v: Option<&Value>| {
        v.is_some_and(|v| {
            !matches!(v, Value::Null | Value::Bool(false)) && v != &json!(0) && v != &json!("")
        })
    };
    let on = truthy(flag("on"));
    let at_home = truthy(flag("home"));
    let away = flag("away") != Some(&Value::Bool(false));
    on && if home { at_home } else { away }
}

/// JavaScript's truthiness for a JSON value.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// Is this request from home? One that came through a proxy the server doesn't trust never is (`atHome`).
pub fn at_home(forwarded: bool, via_proxy: bool, ip: &str) -> bool {
    if forwarded && !via_proxy {
        return false;
    }
    is_home_address(ip)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn names_and_codes_as_api_mjs_reads_them() {
        assert_eq!(
            clean_name(Some(&json!("  Big   Kitchen ")), "name").unwrap(),
            "Big Kitchen"
        );
        assert!(clean_name(Some(&json!("")), "phone name")
            .err()
            .unwrap()
            .message
            .contains("Give it a phone name."));
        assert!(clean_name(Some(&json!("x".repeat(61))), "name").is_err());
        assert_eq!(
            form_encode("http://192.168.1.20:8787"),
            "http%3A%2F%2F192.168.1.20%3A8787"
        );
        assert_eq!(install_of(Some(&json!("short"))), None);
        assert!(
            group_of("srv_x", Some(&json!("android-id-of-phone-1"))).is_some_and(|g| g.len() == 22)
        );
    }

    #[test]
    fn brakes_after_five_wrong_tries() {
        let mut b = Brakes::default();
        for _ in 0..5 {
            assert!(b.slow_down(0, "1.2.3.4", false, None, false).is_ok());
            b.failed(0, "1.2.3.4", false, None, false);
        }
        assert_eq!(
            b.slow_down(1, "1.2.3.4", false, None, false)
                .err()
                .map(|e| e.status),
            Some(429)
        );
        assert!(b.slow_down(1, "5.6.7.8", false, None, false).is_ok());
    }
}
