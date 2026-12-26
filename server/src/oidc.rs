//! Signing in with Pocket ID (0.36.0, K9), or any OpenID Connect sign-in the household runs itself (Authelia,
//! Authentik, Keycloak). Off until an admin turns it on in Settings › Privacy and security with the issuer's
//! address, a client ID and its secret. Each admin then links their own account while signed in; after that the
//! sign-in page's "Sign in with Pocket ID" button is enough. Only a linked admin gets in: an account nobody linked,
//! or one whose admin stopped being an admin, is refused.
//!
//! The authorization code flow with PKCE (S256) and a state that lasts five minutes and works once (kept with the
//! passkeys' challenges). The server swaps the code for a token itself, with the client secret, over https, and
//! asks the issuer's userinfo for the account's `sub`, so no ID token has to be checked here.
//!
//! Kept in `meta` as `oidc`. Routes: `GET` and `PUT /api/v1/web/oidc`, `POST` and `DELETE /api/v1/web/oidc/link`
//! (admins); `POST /api/v1/web/login/oidc/start` and `POST /api/v1/web/login/oidc` (the sign-in page). The page
//! comes back to `/?signin=oidc`.

use crate::api::{Answer, Ctx};
use crate::app::App;
use crate::error::HttpError;
use crate::outside::Reply;
use crate::store::Store;
use plenty_crypto::encoding::{b64u, sha256};
use serde_json::{json, Map, Value};
use std::time::Duration;
use url::form_urlencoded::{byte_serialize, Serializer};

/// How long the issuer has to answer.
const WAIT: Duration = Duration::from_secs(8);
/// Where the issuer sends the browser back to.
const BACK: &str = "/?signin=oidc";

const OFF: &str = "Signing in with Pocket ID isn't turned on here.";
const TOO_LATE: &str = "That took too long, or was already used. Try again.";
const NOT_LINKED: &str =
    "That account isn't linked to an admin here. Sign in another way, then link it in Settings.";
const ISSUER: &str = "The issuer's address starts with https://, like https://id.example.com.";
const NEED_ID: &str = "Type the client ID and secret from Pocket ID.";
const CHECK: &str = "Check the address, and that Pocket ID is running.";
const NO: &str = "Pocket ID didn't say yes. Try again.";
const FORM: &str = "application/x-www-form-urlencoded";
const JSON: &str = "application/json";

/// A text field of `v`, or "".
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// The settings kept.
fn kept(s: &Store) -> Result<Value, HttpError> {
    let v = s.meta_get("oidc")?.filter(Value::is_object);
    Ok(v.unwrap_or_else(|| json!({ "on": false })))
}

/// One of the issuer's endpoints, as found when it was turned on.
fn endpoint<'a>(o: &'a Value, k: &str) -> &'a str {
    o.get("endpoints").map_or("", |e| text(e, k))
}

/// A form field's value, encoded.
fn enc(x: &str) -> String {
    byte_serialize(x.as_bytes()).collect()
}

/// The button's name ("Pocket ID" unless an admin named it).
fn name_of(o: &Value) -> &str {
    let n = text(o, "name");
    if n.is_empty() {
        "Pocket ID"
    } else {
        n
    }
}

fn is_on(o: &Value) -> bool {
    o.get("on").and_then(Value::as_bool) == Some(true)
}

/// Whether an address may be the issuer's or one of its endpoints: https, or http only to a server at home.
fn usable(address: &str) -> bool {
    let Ok(u) = url::Url::parse(address) else {
        return false;
    };
    let host = u.host_str().unwrap_or("");
    match u.scheme() {
        "https" => !host.is_empty(),
        "http" => crate::addr::home_name(host),
        _ => false,
    }
}

/// The links: each admin's account at the issuer (`{ person: { sub, at } }`).
fn links(o: &Value) -> Map<String, Value> {
    let l = o.get("links").and_then(Value::as_object);
    l.cloned().unwrap_or_default()
}

/// The button's words for the sign-in page (`None`: off).
pub fn button(s: &Store) -> Result<Option<String>, HttpError> {
    let o = kept(s)?;
    if !is_on(&o) || links(&o).is_empty() {
        return Ok(None);
    }
    Ok(Some(name_of(&o).to_string()))
}

/// Forgets a person's link (they stopped being an admin, or left).
pub fn forget(s: &Store, person: &str) -> Result<(), HttpError> {
    let mut o = kept(s)?;
    let mut l = links(&o);
    if l.shift_remove(person).is_some() {
        crate::json::set(&mut o, "links", Value::Object(l));
        s.meta_set("oidc", &o)?;
    }
    Ok(())
}

/// `GET /api/v1/web/oidc`: `{ on, name, issuer, clientId, hasSecret, linked, linkedAdmins, back }` (never the secret).
pub fn web_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let me = c.me.clone().ok_or_else(crate::error::server_error)?;
    let o = kept(&s)?;
    let l = links(&o);
    Ok(Answer::Json(json!({
        "on": is_on(&o),
        "name": name_of(&o),
        "issuer": text(&o, "issuer"),
        "clientId": text(&o, "clientId"),
        "hasSecret": !text(&o, "clientSecret").is_empty(),
        "linked": l.contains_key(&me.id),
        "linkedAdmins": l.len(),
        "back": BACK,
        "default": "off",
    })))
}

/// The issuer's endpoints, from its `/.well-known/openid-configuration`.
fn discover(app: &App, issuer: &str) -> Result<Value, HttpError> {
    let base = issuer.trim_end_matches('/');
    let address = format!("{base}/.well-known/openid-configuration");
    let unreachable = || {
        let words = format!("Couldn't reach {issuer}. {CHECK}");
        HttpError::new(502, "oidc", words)
    };
    let headers = [("accept", JSON.to_string())];
    let r = app.web.fetch("GET", &address, &headers, None, WAIT, &[]);
    let r = r.ok().filter(Reply::ok).ok_or_else(unreachable)?;
    let v: Value = serde_json::from_slice(&r.body).map_err(|_| unreachable())?;
    let mut out = Map::new();
    for k in [
        "authorization_endpoint",
        "token_endpoint",
        "userinfo_endpoint",
    ] {
        let e = text(&v, k);
        if !usable(e) {
            return Err(unreachable());
        }
        out.insert(k.to_string(), Value::String(e.to_string()));
    }
    Ok(Value::Object(out))
}

/// `PUT /api/v1/web/oidc`: `{ on, name?, issuer, clientId, clientSecret? }`. Turning it on finds the issuer's
/// endpoints first, so a wrong address is said now. A secret left out keeps the one saved.
pub fn web_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut o = kept(&*app.store()?)?;
    let b = c.body.clone();
    for k in ["issuer", "clientId", "clientSecret", "name"] {
        if let Some(v) = b.get(k).and_then(Value::as_str) {
            let v = crate::jsstr::js_slice(crate::jsstr::js_trim(v), 500);
            crate::json::set(&mut o, k, Value::String(v));
        }
    }
    let on = b.get("on").and_then(Value::as_bool).unwrap_or(is_on(&o));
    crate::json::set(&mut o, "on", Value::Bool(on));
    if on {
        let issuer = text(&o, "issuer").trim_end_matches('/').to_string();
        if !usable(&issuer) {
            return Err(HttpError::new(400, "issuer", ISSUER));
        }
        if text(&o, "clientId").is_empty() || text(&o, "clientSecret").is_empty() {
            return Err(HttpError::new(400, "clientId", NEED_ID));
        }
        let found = discover(&app, &issuer)?;
        crate::json::set(&mut o, "issuer", Value::String(issuer));
        crate::json::set(&mut o, "endpoints", found);
    }
    let mut s = app.store()?;
    s.meta_set("oidc", &o)?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note("oidc-changed", &json!({ "on": on, "by": by }))?;
    drop(s);
    web_get(c)
}

/// The issuer's sign-in page for a new state of `kind`.
fn start(c: &Ctx, kind: &str, person: Option<&str>) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let o = kept(&s)?;
    if !is_on(&o) {
        return Err(HttpError::new(409, "oidc", OFF));
    }
    let back = format!("{}{BACK}", crate::passkeys::origin(c)?);
    let verifier = b64u(&plenty_crypto::keys::random_bytes(32));
    let challenge = b64u(&sha256(verifier.as_bytes()));
    let now = app.clock.now();
    let extra = json!({ "verifier": verifier, "back": back, "person": person });
    let state = crate::passkeys::wait_add(&s, now, kind, extra)?;
    let off = || HttpError::new(409, "oidc", OFF);
    let at = endpoint(&o, "authorization_endpoint");
    let mut u = url::Url::parse(at).map_err(|_| off())?;
    u.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", text(&o, "clientId"))
        .append_pair("redirect_uri", &back)
        .append_pair("scope", "openid profile email")
        .append_pair("state", &state)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256");
    Ok(Answer::Json(json!({ "url": u.as_str() })))
}

/// `POST /api/v1/web/oidc/link`: the issuer's page, to link your own account.
pub fn link_start(c: &mut Ctx) -> Result<Answer, HttpError> {
    let me = c.me.clone().ok_or_else(crate::error::server_error)?;
    start(c, "oidc-link", Some(&me.id))
}

/// `DELETE /api/v1/web/oidc/link`: unlinks your own account.
pub fn unlink(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let me = c.me.clone().ok_or_else(crate::error::server_error)?;
    forget(&s, &me.id)?;
    s.note("oidc-unlinked", &json!({ "person": me.id }))?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `POST /api/v1/web/login/oidc/start`: the issuer's page, to sign in.
pub fn login_start(c: &mut Ctx) -> Result<Answer, HttpError> {
    {
        let s = c.app.store()?;
        crate::web::same_origin(c, s.house()?.as_ref())?;
    }
    start(c, "oidc-login", None)
}

/// Swaps the code for the account's `sub` at the issuer.
fn account(app: &App, o: &Value, w: &Value, code: &str) -> Result<String, HttpError> {
    let refused = || HttpError::new(401, "oidc", NO);
    let form = Serializer::new(String::new())
        .append_pair("grant_type", "authorization_code")
        .append_pair("code", code)
        .append_pair("redirect_uri", text(w, "back"))
        .append_pair("code_verifier", text(w, "verifier"))
        .append_pair("client_id", text(o, "clientId"))
        .finish();
    let id = enc(text(o, "clientId"));
    let secret = enc(text(o, "clientSecret"));
    let basic = crate::mail::base64(format!("{id}:{secret}").as_bytes());
    let headers = [
        ("content-type", FORM.to_string()),
        ("accept", JSON.to_string()),
        ("authorization", format!("Basic {basic}")),
    ];
    let token_at = endpoint(o, "token_endpoint");
    let body = Some(form.as_bytes());
    let r = app.web.fetch("POST", token_at, &headers, body, WAIT, &[]);
    let r = r.ok().filter(Reply::ok).ok_or_else(refused)?;
    let t: Value = serde_json::from_slice(&r.body).map_err(|_| refused())?;
    let token = text(&t, "access_token");
    if token.is_empty() {
        return Err(refused());
    }
    let headers = [
        ("accept", JSON.to_string()),
        ("authorization", format!("Bearer {token}")),
    ];
    let info_at = endpoint(o, "userinfo_endpoint");
    let r = app.web.fetch("GET", info_at, &headers, None, WAIT, &[]);
    let r = r.ok().filter(Reply::ok).ok_or_else(refused)?;
    let u: Value = serde_json::from_slice(&r.body).map_err(|_| refused())?;
    let sub = text(&u, "sub");
    if sub.is_empty() {
        return Err(refused());
    }
    Ok(sub.to_string())
}

/// `POST /api/v1/web/login/oidc`: `{ code, state }`, as the issuer sent the browser back. Links your account (when
/// you started a link, signed in), or signs a linked admin in.
pub fn finish(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let now = app.clock.now();
    let state = crate::jsstr::js_string(c.body.get("state"));
    let code = crate::jsstr::js_string(c.body.get("code"));
    let (o, w, kind) = {
        let s = app.store()?;
        crate::web::same_origin(c, s.house()?.as_ref())?;
        let b = app
            .brakes
            .lock()
            .map_err(|_| crate::error::server_error())?;
        b.slow_down(now, &c.ip, c.home, None, false)?;
        drop(b);
        let o = kept(&s)?;
        let mut kind = "oidc-link";
        let mut w = crate::passkeys::wait_take(&s, now, &state, kind)?;
        if w.is_none() {
            kind = "oidc-login";
            w = crate::passkeys::wait_take(&s, now, &state, kind)?;
        }
        let Some(w) = w.filter(|_| is_on(&o) && !code.is_empty()) else {
            return Err(HttpError::new(400, "state", TOO_LATE));
        };
        (o, w, kind)
    };
    let sub = account(&app, &o, &w, &code);
    let mut s = app.store()?;
    let sub = match sub {
        Ok(x) => x,
        Err(e) => {
            if let Ok(mut b) = app.brakes.lock() {
                b.failed(now, &c.ip, c.home, None, false);
            }
            let detail = json!({ "ip": c.ip, "how": "oidc" });
            s.note("sign-in-failed", &detail)?;
            return Err(e);
        }
    };
    if kind == "oidc-link" {
        let (_, me) = crate::web::need_web(c, &s)?;
        if text(&w, "person") != me.id {
            return Err(HttpError::new(400, "state", TOO_LATE));
        }
        let mut o = kept(&s)?;
        let mut l = links(&o);
        l.retain(|_, v| text(v, "sub") != sub);
        l.insert(me.id.clone(), json!({ "sub": sub, "at": now }));
        crate::json::set(&mut o, "links", Value::Object(l));
        s.meta_set("oidc", &o)?;
        s.note("oidc-linked", &json!({ "person": me.id }))?;
        return Ok(Answer::Json(json!({ "ok": true, "linked": true })));
    }
    let l = links(&kept(&s)?);
    let who = l.iter().find(|(_, v)| text(v, "sub") == sub);
    let who = who.map(|(p, _)| p.clone());
    let admin = match &who {
        Some(p) => s.person(p)?.filter(|p| p.admin),
        None => None,
    };
    let Some(me) = admin else {
        if let Ok(mut b) = app.brakes.lock() {
            b.failed(now, &c.ip, c.home, None, false);
        }
        let detail = json!({ "ip": c.ip, "how": "oidc" });
        s.note("sign-in-failed", &detail)?;
        return Err(HttpError::new(401, "oidc", NOT_LINKED));
    };
    if let Ok(mut b) = app.brakes.lock() {
        b.clear(&c.ip);
    }
    crate::web::learn_address(c, &s)?;
    crate::web::new_session(c, &s, &me.id)?;
    let detail = json!({ "ip": c.ip, "person": me.id, "how": "oidc" });
    s.note("signed-in", &detail)?;
    Ok(Answer::Json(json!({ "ok": true, "person": me.out() })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_issuer_is_https_or_a_server_at_home() {
        assert!(usable("https://id.example.com"));
        assert!(usable("http://192.168.1.30:1411"));
        assert!(!usable("http://id.example.com"));
        assert!(!usable("ftp://id.example.com"));
        assert!(!usable("id.example.com"));
    }
}
