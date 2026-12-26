//! Passkeys for the web page (0.36.0, K9): an admin adds a passkey in Settings › Privacy and security while signed
//! in, then signs in with it (Face ID, a fingerprint, a phone or a security key) instead of a name and passphrase.
//! A passkey is enough on its own: it can't be phished or guessed, so two-step sign-in isn't asked for as well.
//!
//! WebAuthn with ES256 only (P-256, the same curve as everything else here), no attestation ("none"), and
//! discoverable passkeys, so the sign-in page needs no name. The browser hands over the public key as SPKI
//! (`getPublicKey()`), so no CBOR is read. Browsers allow passkeys only on a page opened by a name over https (or
//! localhost), so a page opened by an address like 192.168.1.20 can't use them.
//!
//! Kept in `meta`: `passkeys` (each person's, by id) and `signin-waits` (the challenges handed out, five minutes
//! each, also used by Pocket ID's sign-in). Routes: `GET /api/v1/web/passkeys`, `POST /api/v1/web/passkeys/start`,
//! `POST /api/v1/web/passkeys`, `DELETE /api/v1/web/passkeys/<key>` (admins); `POST
//! /api/v1/web/login/passkey/start` and `POST /api/v1/web/login/passkey` (the sign-in page).

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::Store;
use plenty_crypto::encoding::{b64u, same, sha256, unb64u};
use serde_json::{json, Map, Value};

/// How long a challenge lasts (five minutes).
const WAIT_MS: i64 = 5 * 60_000;
/// The most challenges waiting at once.
const MOST_WAITS: usize = 50;
/// The most passkeys one person may have.
const MOST_PER_PERSON: usize = 10;
/// ES256 in COSE's numbers.
const ES256: i64 = -7;
/// The authenticator data's flags: the person was there, and the data carries a new passkey.
const PRESENT: u8 = 0x01;
const NEW_KEY: u8 = 0x40;

const NO_NAME: &str =
    "Passkeys need this page opened by a name, like connect.example.com, over https.";
const TOO_LATE: &str = "That took too long, or was already used. Try again.";
const NOT_IT: &str = "That passkey isn't one of an admin's on this server.";
const ALREADY: &str = "That passkey is already added.";
const NOT_YOURS: &str = "That passkey isn't one of yours.";
const NOT_SET_UP: &str = "This server isn't set up yet.";

fn bad(code: &str, words: &str) -> HttpError {
    HttpError::new(400, code, words)
}

/// A text field of `v`, or "".
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// A number field of `v`, or 0.
fn num(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}

/// The page's own address (`https://connect.example.com`) from the request's Origin header.
pub fn origin(c: &Ctx) -> Result<String, HttpError> {
    let o = c.header("origin").unwrap_or_default();
    let ok = url::Url::parse(&o).is_ok_and(|u| u.host_str().is_some());
    if !ok {
        return Err(bad("origin", "Open this from the Plenty Connect web page."));
    }
    Ok(o)
}

/// The passkeys' "relying party": the page's name, without its port. An address (an IP) can't have passkeys.
fn rp_id(c: &Ctx) -> Result<String, HttpError> {
    let o = origin(c)?;
    let host = url::Url::parse(&o)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_default();
    let bare = host.trim_matches(['[', ']']);
    let ip = bare.parse::<std::net::IpAddr>().is_ok();
    if host.is_empty() || ip {
        return Err(HttpError::new(409, "passkey-address", NO_NAME));
    }
    Ok(host)
}

/// Every challenge waiting, the old ones gone.
fn waits(s: &Store, now: i64) -> Result<Vec<Value>, HttpError> {
    let v = s.meta_get("signin-waits")?;
    let mut list = v.and_then(|v| v.as_array().cloned()).unwrap_or_default();
    list.retain(|w| num(w, "until") > now);
    Ok(list)
}

/// Hands out a challenge for `kind` (with what it carries), and its id.
pub fn wait_add(s: &Store, now: i64, kind: &str, extra: Value) -> Result<String, HttpError> {
    let mut list = waits(s, now)?;
    let id = b64u(&plenty_crypto::keys::random_bytes(24));
    let mut w = json!({ "id": id, "kind": kind, "until": now + WAIT_MS });
    if let (Some(m), Some(x)) = (w.as_object_mut(), extra.as_object()) {
        for (k, v) in x {
            m.insert(k.clone(), v.clone());
        }
    }
    list.push(w);
    if list.len() > MOST_WAITS {
        let extra = list.len() - MOST_WAITS;
        list = list.split_off(extra);
    }
    s.meta_set("signin-waits", &Value::Array(list))?;
    Ok(id)
}

/// Takes the challenge `id` of `kind` (once: it's gone after), if it's still waiting.
pub fn wait_take(s: &Store, now: i64, id: &str, kind: &str) -> Result<Option<Value>, HttpError> {
    let mut list = waits(s, now)?;
    let at = list.iter().position(|w| {
        let same_id = same(text(w, "id").as_bytes(), id.as_bytes());
        same_id && text(w, "kind") == kind
    });
    let Some(at) = at else {
        return Ok(None);
    };
    let w = list.remove(at);
    s.meta_set("signin-waits", &Value::Array(list))?;
    Ok(Some(w))
}

/// Every person's passkeys.
fn all(s: &Store) -> Result<Map<String, Value>, HttpError> {
    let v = s.meta_get("passkeys")?;
    Ok(v.and_then(|v| v.as_object().cloned()).unwrap_or_default())
}

/// Whether a person's list has a passkey in it.
fn has_some(v: &Value) -> bool {
    v.as_array().is_some_and(|l| !l.is_empty())
}

/// Whether any admin has a passkey (the sign-in page shows its button then).
pub fn any(s: &Store) -> Result<bool, HttpError> {
    Ok(all(s)?.values().any(has_some))
}

fn mine(all: &Map<String, Value>, person: &str) -> Vec<Value> {
    let list = all.get(person).and_then(Value::as_array);
    list.cloned().unwrap_or_default()
}

/// A passkey as the page shows it (never its key).
fn shown(k: &Value) -> Value {
    json!({
        "key": k.get("key"),
        "name": k.get("name"),
        "made": k.get("made"),
        "used": k.get("used"),
    })
}

/// A base64url field of the body, read.
fn bytes_of(c: &Ctx, k: &str) -> Result<Vec<u8>, HttpError> {
    let words = format!("The passkey's {k} is missing.");
    let raw = crate::jsstr::js_string(c.body.get(k));
    unb64u(&raw).map_err(|_| bad("passkey", &words))
}

/// What the browser says it did: its type, the challenge and the page, checked.
fn client_data(c: &Ctx, kind: &str, challenge: &str) -> Result<Vec<u8>, HttpError> {
    let raw = bytes_of(c, "clientData")?;
    let cd = serde_json::from_slice::<Value>(&raw);
    let cd = cd.map_err(|_| bad("passkey", TOO_LATE))?;
    let said = |k: &str| crate::jsstr::js_string(cd.get(k));
    let page = origin(c)?;
    let ok = said("type") == kind
        && same(said("challenge").as_bytes(), challenge.as_bytes())
        && said("origin") == page;
    if !ok {
        return Err(bad("passkey", TOO_LATE));
    }
    Ok(raw)
}

/// The authenticator data's start: this page's name, and the person was there. Gives its flags and count.
fn auth_data(ad: &[u8], rp: &str) -> Result<(u8, u32), HttpError> {
    let hash = ad.get(..32).unwrap_or_default();
    let flags = ad.get(32).copied().unwrap_or(0);
    let count = ad.get(33..37).and_then(|b| <[u8; 4]>::try_from(b).ok());
    let Some(count) = count else {
        return Err(bad("passkey", TOO_LATE));
    };
    if !same(hash, &sha256(rp.as_bytes())) || flags & PRESENT == 0 {
        return Err(bad("passkey", TOO_LATE));
    }
    Ok((flags, u32::from_be_bytes(count)))
}

/// The new passkey's id, from the authenticator data (after the AAGUID).
fn new_id(ad: &[u8]) -> Option<Vec<u8>> {
    let len = ad.get(53..55)?;
    let len = usize::from(u16::from_be_bytes([*len.first()?, *len.get(1)?]));
    ad.get(55..55 + len).map(<[u8]>::to_vec)
}

/// `GET /api/v1/web/passkeys`: `{ passkeys: [{ key, name, made, used }], admins }`: yours, and how many admins
/// have one.
pub fn list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let me = c.me.clone().ok_or_else(crate::error::server_error)?;
    let every = all(&s)?;
    let keys: Vec<Value> = mine(&every, &me.id).iter().map(shown).collect();
    let admins = every.values().filter(|v| has_some(v)).count();
    Ok(Answer::Json(json!({ "passkeys": keys, "admins": admins })))
}

/// `POST /api/v1/web/passkeys/start`: what the browser needs to make a passkey for you.
pub fn add_start(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let me = c.me.clone().ok_or_else(|| bad("passkey", NO_NAME))?;
    let rp = rp_id(c)?;
    let now = app.clock.now();
    let challenge = b64u(&plenty_crypto::keys::random_bytes(32));
    let extra = json!({ "challenge": challenge, "person": me.id });
    let wait = wait_add(&s, now, "passkey-add", extra)?;
    let every = all(&s)?;
    let exclude: Vec<Value> = mine(&every, &me.id)
        .iter()
        .filter_map(|k| k.get("id").cloned())
        .collect();
    Ok(Answer::Json(json!({
        "wait": wait,
        "challenge": challenge,
        "rp": { "id": rp, "name": "Plenty Connect" },
        "user": { "id": b64u(me.id.as_bytes()), "name": me.name, "displayName": me.name },
        "exclude": exclude,
    })))
}

/// `POST /api/v1/web/passkeys`: `{ wait, id, clientData, authData, publicKey, alg, name? }`: keeps the new passkey.
pub fn add(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let me = c.me.clone().ok_or_else(|| bad("passkey", NO_NAME))?;
    let rp = rp_id(c)?;
    let now = app.clock.now();
    let wait_id = crate::jsstr::js_string(c.body.get("wait"));
    let w = wait_take(&s, now, &wait_id, "passkey-add")?;
    let w = w.filter(|w| text(w, "person") == me.id);
    let Some(w) = w else {
        return Err(bad("wait", TOO_LATE));
    };
    client_data(c, "webauthn.create", text(&w, "challenge"))?;
    let ad = bytes_of(c, "authData")?;
    let (flags, count) = auth_data(&ad, &rp)?;
    let id = bytes_of(c, "id")?;
    if flags & NEW_KEY == 0 || new_id(&ad).as_deref() != Some(id.as_slice()) {
        return Err(bad("passkey", TOO_LATE));
    }
    let spki = bytes_of(c, "publicKey")?;
    let es256 = c.body.get("alg").and_then(Value::as_i64) == Some(ES256);
    if !es256 || plenty_crypto::keys::public_from_spki(&spki).is_err() {
        let words = "That passkey's kind isn't one this server takes. Try another device or key.";
        return Err(bad("passkey", words));
    }
    let mut every = all(&s)?;
    let id_text = b64u(&id);
    let in_use = every
        .values()
        .filter_map(Value::as_array)
        .flatten()
        .any(|k| text(k, "id") == id_text);
    if in_use {
        return Err(HttpError::new(409, "passkey", ALREADY));
    }
    let mut keys = mine(&every, &me.id);
    if keys.len() >= MOST_PER_PERSON {
        let words = "You have 10 passkeys already. Remove one first.";
        return Err(HttpError::new(409, "passkey", words));
    }
    let given = crate::jsstr::js_string(c.body.get("name"));
    let name = crate::jsstr::js_slice(crate::jsstr::js_trim(&given), 60);
    let name = if name.is_empty() {
        format!("Passkey {}", keys.len() + 1)
    } else {
        name
    };
    let key = crate::people::new_id("key", 6);
    keys.push(json!({
        "key": key,
        "id": id_text,
        "spki": b64u(&spki),
        "count": count,
        "name": name,
        "made": now,
        "used": null,
    }));
    every.insert(me.id.clone(), Value::Array(keys));
    s.meta_set("passkeys", &Value::Object(every))?;
    s.note("passkey-added", &json!({ "person": me.id, "key": key }))?;
    let made = json!({ "key": key, "name": name, "made": now, "used": null });
    Ok(Answer::Json(json!({ "ok": true, "passkey": made })))
}

/// `DELETE /api/v1/web/passkeys/<key>`: removes one of your own passkeys.
pub fn remove(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let me = c.me.clone().ok_or_else(crate::error::server_error)?;
    let key = c.m.first().cloned().unwrap_or_default();
    let mut every = all(&s)?;
    let mut keys = mine(&every, &me.id);
    let before = keys.len();
    keys.retain(|k| text(k, "key") != key);
    if keys.len() == before {
        return Err(HttpError::new(404, "passkey", NOT_YOURS));
    }
    every.insert(me.id.clone(), Value::Array(keys));
    s.meta_set("passkeys", &Value::Object(every))?;
    s.note("passkey-removed", &json!({ "person": me.id, "key": key }))?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// Forgets a person's passkeys (they stopped being an admin, or left).
pub fn forget(s: &Store, person: &str) -> Result<(), HttpError> {
    let mut every = all(s)?;
    if every.shift_remove(person).is_some() {
        s.meta_set("passkeys", &Value::Object(every))?;
    }
    Ok(())
}

/// `POST /api/v1/web/login/passkey/start`: a challenge for the sign-in page (`{ wait, challenge, rpId }`).
pub fn login_start(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    crate::web::same_origin(c, s.house()?.as_ref())?;
    if s.house()?.is_none() {
        return Err(HttpError::new(409, "not-set-up", NOT_SET_UP));
    }
    let rp = rp_id(c)?;
    let now = app.clock.now();
    let challenge = b64u(&plenty_crypto::keys::random_bytes(32));
    let extra = json!({ "challenge": challenge });
    let wait = wait_add(&s, now, "passkey-login", extra)?;
    let out = json!({ "wait": wait, "challenge": challenge, "rpId": rp });
    Ok(Answer::Json(out))
}

/// The admin and passkey a sign-in names, if it's an admin's.
fn find(s: &Store, id: &str) -> Result<Option<(String, Value)>, HttpError> {
    for (person, keys) in all(s)? {
        let hit = keys
            .as_array()
            .and_then(|l| l.iter().find(|k| text(k, "id") == id).cloned());
        if let Some(k) = hit {
            let admin = s.person(&person)?.is_some_and(|p| p.admin);
            return Ok(admin.then_some((person, k)));
        }
    }
    Ok(None)
}

/// `POST /api/v1/web/login/passkey`: `{ wait, id, clientData, authData, signature }`: signs an admin in.
pub fn login(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    crate::web::same_origin(c, s.house()?.as_ref())?;
    let now = app.clock.now();
    {
        let b = app
            .brakes
            .lock()
            .map_err(|_| crate::error::server_error())?;
        b.slow_down(now, &c.ip, c.home, None, false)?;
    }
    let tried = check(c, &s, now);
    let (person, key, count) = match tried {
        Ok(x) => x,
        Err(e) => {
            if let Ok(mut b) = app.brakes.lock() {
                b.failed(now, &c.ip, c.home, None, false);
            }
            let detail = json!({ "ip": c.ip, "how": "passkey" });
            s.note("sign-in-failed", &detail)?;
            return Err(e);
        }
    };
    let mut every = all(&s)?;
    let mut keys = mine(&every, &person);
    for k in &mut keys {
        if text(k, "key") == key {
            crate::json::set(k, "count", json!(count));
            crate::json::set(k, "used", json!(now));
        }
    }
    every.insert(person.clone(), Value::Array(keys));
    s.meta_set("passkeys", &Value::Object(every))?;
    if let Ok(mut b) = app.brakes.lock() {
        b.clear(&c.ip);
    }
    crate::web::learn_address(c, &s)?;
    crate::web::new_session(c, &s, &person)?;
    let detail = json!({ "ip": c.ip, "person": person, "how": "passkey" });
    s.note("signed-in", &detail)?;
    let me = s.person(&person)?.ok_or_else(crate::error::server_error)?;
    Ok(Answer::Json(json!({ "ok": true, "person": me.out() })))
}

/// Checks a passkey sign-in: gives the admin, the passkey and its new count.
fn check(c: &Ctx, s: &Store, now: i64) -> Result<(String, String, u32), HttpError> {
    let rp = rp_id(c)?;
    let wait_id = crate::jsstr::js_string(c.body.get("wait"));
    let Some(w) = wait_take(s, now, &wait_id, "passkey-login")? else {
        return Err(bad("wait", TOO_LATE));
    };
    let cd = client_data(c, "webauthn.get", text(&w, "challenge"))?;
    let ad = bytes_of(c, "authData")?;
    let (_, count) = auth_data(&ad, &rp)?;
    let id = b64u(&bytes_of(c, "id")?);
    let Some((person, k)) = find(s, &id)? else {
        return Err(HttpError::new(401, "passkey", NOT_IT));
    };
    let spki = unb64u(text(&k, "spki")).unwrap_or_default();
    let sig = bytes_of(c, "signature")?;
    let mut signed = ad;
    signed.extend_from_slice(&sha256(&cd));
    if !plenty_crypto::signing::verify(&spki, &signed, &sig) {
        return Err(HttpError::new(401, "passkey", NOT_IT));
    }
    // a passkey that counts its uses must count up: one that goes back was copied
    let was = k.get("count").and_then(Value::as_u64).unwrap_or(0);
    if (was > 0 || count > 0) && u64::from(count) <= was {
        let words = "That passkey looks copied. Sign in another way, and remove it in Settings.";
        return Err(HttpError::new(401, "passkey", words));
    }
    Ok((person, text(&k, "key").to_string(), count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_new_passkeys_id_is_read_after_the_aaguid() {
        let mut ad = vec![0u8; 53];
        ad.extend_from_slice(&[0, 3, 7, 8, 9, 1, 2]);
        assert_eq!(new_id(&ad), Some(vec![7, 8, 9]));
        ad.truncate(54);
        assert_eq!(new_id(&ad), None);
    }

    #[test]
    fn authenticator_data_names_this_page_and_the_person_was_there() {
        let mut ad = sha256(b"connect.example.com").to_vec();
        ad.push(PRESENT);
        ad.extend_from_slice(&[0, 0, 0, 5]);
        let got = auth_data(&ad, "connect.example.com").ok();
        assert_eq!(got, Some((PRESENT, 5)));
        assert!(auth_data(&ad, "other.example.com").is_err());
        if let Some(f) = ad.get_mut(32) {
            *f = 0;
        }
        assert!(auth_data(&ad, "connect.example.com").is_err());
    }
}
