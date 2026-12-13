//! Restock inside Plenty Connect (`src/restock.mjs`), as the outline's step 13 has it: Restock's own server runs as a
//! helper program (`restock-helper.mjs`, Node, with `vendor/restock`) on a Unix socket while Restock is turned on. Phones'
//! `/api/v3` (and `/api/v2`) requests are passed through to it as they are; the web page's Restock routes ask it over
//! the same socket (with a key made at start). What it keeps in `DATA_DIR/restock` is unchanged.

use crate::api::{Answer, Ctx};
use crate::app::App;
use crate::error::{server_error, HttpError};
use crate::jsstr::js_string;
use http_body_util::BodyExt;
use hyper::body::Incoming;
use hyper::Response;
use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The helper and what's known of it.
pub struct Restock {
    /// One thing at a time: starting, stopping and moving in never overlap (`inTurn`).
    turn: Mutex<()>,
    child: Mutex<Option<Child>>,
    running: AtomicBool,
    problem: Mutex<Option<String>>,
    sock: PathBuf,
    key: String,
}

impl Default for Restock {
    fn default() -> Self {
        let tag = plenty_crypto::encoding::b64u(&plenty_crypto::keys::random_bytes(9));
        Restock {
            turn: Mutex::new(()),
            child: Mutex::new(None),
            running: AtomicBool::new(false),
            problem: Mutex::new(None),
            sock: std::env::temp_dir().join(format!("plenty-restock-{tag}.sock")),
            key: plenty_crypto::encoding::b64u(&plenty_crypto::keys::random_bytes(24)),
        }
    }
}

impl Drop for Restock {
    fn drop(&mut self) {
        if let Ok(mut c) = self.child.lock() {
            if let Some(mut ch) = c.take() {
                let _ = ch.kill();
                let _ = ch.wait();
            }
        }
        let _ = std::fs::remove_file(&self.sock);
    }
}

const OFF: &str = "Restock is turned off on this Plenty Connect server. An admin can turn it on, on its web page.";

/// Where something shipped beside the program (the Docker image) or in the repo is.
fn beside(name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(std::path::Path::to_path_buf))
        .unwrap_or_default();
    ["", "..", "../..", "../../..", "../../../.."]
        .iter()
        .map(|up| exe.join(up).join(name))
        .find(|p| p.exists())
}

/// Whether Restock is turned on (and the server set up).
pub fn is_on(app: &App) -> bool {
    app.store()
        .ok()
        .and_then(|s| s.house().ok().flatten())
        .is_some_and(|h| crate::apps::is_on(Some(&h), "restock"))
}

/// Whether the Restock inside is running (`running`).
pub fn running(app: &App) -> bool {
    app.restock.running.load(Ordering::SeqCst)
}

/// What the helper is told with each request: the household's name, addresses and Home Assistant link.
fn told(app: &App) -> Value {
    let Ok(s) = app.store() else { return json!({}) };
    let h = s.house().ok().flatten().unwrap_or(Value::Null);
    let pick = |k: &str| {
        h.get(k)
            .filter(|v| crate::web::truthy(v))
            .cloned()
            .unwrap_or(Value::Null)
    };
    json!({
        "houseName": h.get("name").filter(|v| !v.is_null()).cloned().unwrap_or(json!("Home")),
        "addresses": { "home": pick("home"), "away": pick("away") },
        "haLink": crate::ha::link_for_restock(&s).unwrap_or(Value::Null),
    })
}

/// One request to the helper over its socket, read whole (`Connection: close`).
fn raw(
    app: &App,
    method: &str,
    path: &str,
    body: &[u8],
    extra: &[(&str, String)],
) -> std::io::Result<(u16, Vec<u8>)> {
    let mut s = std::os::unix::net::UnixStream::connect(&app.restock.sock)?;
    s.set_read_timeout(Some(Duration::from_secs(600)))?;
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\nX-Connect-Key: {}\r\n", body.len(), app.restock.key);
    if app.clock.is_fake() {
        head.push_str(&format!("X-Connect-Now: {}\r\n", app.clock.now()));
    }
    for (k, v) in extra {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    s.write_all(head.as_bytes())?;
    s.write_all(body)?;
    let mut all = Vec::new();
    s.read_to_end(&mut all)?;
    let split = all
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| std::io::Error::other("no answer"))?;
    let headers = String::from_utf8_lossy(all.get(..split).unwrap_or_default()).to_string();
    let status = headers
        .split(' ')
        .nth(1)
        .and_then(|x| x.parse().ok())
        .unwrap_or(500);
    let mut rest = all.get(split + 4..).unwrap_or_default().to_vec();
    if headers
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        let mut out = Vec::new();
        let mut at = 0;
        while let Some(nl) = rest
            .get(at..)
            .and_then(|r| r.windows(2).position(|w| w == b"\r\n"))
        {
            let n = usize::from_str_radix(
                String::from_utf8_lossy(rest.get(at..at + nl).unwrap_or_default()).trim(),
                16,
            )
            .unwrap_or(0);
            if n == 0 {
                break;
            }
            out.extend_from_slice(rest.get(at + nl + 2..at + nl + 2 + n).unwrap_or_default());
            at += nl + 2 + n + 2;
        }
        rest = out;
    }
    Ok((status, rest))
}

/// Asks the helper to do one thing (`/__connect/<op>`): its answer, or its refusal as Node's would be.
fn ask(app: &App, op: &str, body: Value) -> Result<Value, HttpError> {
    let mut b = body;
    crate::json::set(&mut b, "told", told(app));
    let (_, bytes) = raw(
        app,
        "POST",
        &format!("/__connect/{op}"),
        crate::json::stringify(&b).as_bytes(),
        &[],
    )
    .map_err(|_| server_error())?;
    let v: Value = serde_json::from_slice(&bytes).map_err(|_| server_error())?;
    if let Some(e) = v.get("error") {
        let status = e
            .get("status")
            .and_then(Value::as_u64)
            .and_then(|s| u16::try_from(s).ok())
            .unwrap_or(500);
        return Err(HttpError::new(
            status,
            &js_string(e.get("code")),
            js_string(e.get("message")),
        ));
    }
    Ok(v.get("value").cloned().unwrap_or(Value::Null))
}

/// Starts the helper program and waits for it to listen.
fn spawn(app: &App) -> Result<Child, String> {
    let helper = beside("restock-helper.mjs")
        .or_else(|| beside("server/restock-helper.mjs"))
        .ok_or("the Restock helper is missing")?;
    let vendor = beside("vendor/restock").ok_or("the Restock core is missing")?;
    let dir = app.store().map_err(|_| "the data folder")?.dir.clone();
    let copy = app
        .store()
        .map_err(|_| "the data folder")?
        .secret_for("restock-backup");
    let node = app.env.get("PLENTY_NODE").unwrap_or("node").to_string();
    let mut cmd = Command::new(node);
    cmd.arg(&helper)
        .env("PLENTY_RESTOCK_SOCKET", &app.restock.sock)
        .env("PLENTY_RESTOCK_KEY", &app.restock.key)
        .env("PLENTY_RESTOCK_VENDOR", &vendor)
        .env("PLENTY_DATA_DIR", &dir)
        .env("PLENTY_RESTOCK_COPY_PASS", copy)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for k in ["PLENTY_TRUST_PROXY", "PLENTY_RESTOCK_MAX_MB", "TZ"] {
        match app.env.get(k) {
            Some(v) => cmd.env(k, v),
            None => cmd.env_remove(k),
        };
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Node couldn't be started ({e})"))?;
    // what it says goes to the log, a line at a time
    if let Some(err) = child.stderr.take() {
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(err).lines().map_while(Result::ok) {
                crate::log::line(&line);
            }
        });
    }
    let out = child.stdout.take().ok_or("no answer from the helper")?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut r = std::io::BufReader::new(out);
        let mut l = String::new();
        let _ = r.read_line(&mut l);
        let _ = tx.send(l);
        // anything more it prints is left unread on purpose
        let mut sink = Vec::new();
        let _ = r.read_to_end(&mut sink);
    });
    match rx.recv_timeout(Duration::from_secs(30)) {
        Ok(l) if l.trim() == "ready" => Ok(child),
        _ => {
            let _ = child.kill();
            let _ = child.wait();
            Err("the Restock helper didn't start".into())
        }
    }
}

fn stop_child(app: &App) {
    let child = app.restock.child.lock().ok().and_then(|mut c| c.take());
    if let Some(mut ch) = child {
        let _ = ask(app, "stop", json!({}));
        drop(ch.stdin.take());
        for _ in 0..30 {
            if ch.try_wait().ok().flatten().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = ch.kill();
        let _ = ch.wait();
    }
    app.restock.running.store(false, Ordering::SeqCst);
}

/// Starts or stops to match the switch (`apply`).
pub fn apply(app: &App) {
    let Ok(_turn) = app.restock.turn.lock() else {
        return;
    };
    apply_in_turn(app);
}

fn apply_in_turn(app: &App) {
    if !is_on(app) {
        stop_child(app);
        return;
    }
    let have = app.restock.child.lock().ok().is_some_and(|c| c.is_some());
    if !have {
        match spawn(app) {
            Ok(ch) => {
                if let Ok(mut c) = app.restock.child.lock() {
                    *c = Some(ch);
                }
            }
            Err(e) => {
                crate::log::line(&format!("plenty-connect: Restock could not start: {e}"));
                if let Ok(mut p) = app.restock.problem.lock() {
                    *p = Some(e);
                }
                app.restock.running.store(false, Ordering::SeqCst);
                return;
            }
        }
    }
    match ask(app, "start", json!({})) {
        Ok(v) => {
            app.restock.running.store(
                v.get("running").is_some_and(crate::web::truthy),
                Ordering::SeqCst,
            );
            if let Ok(mut p) = app.restock.problem.lock() {
                *p = v.get("problem").and_then(Value::as_str).map(str::to_string);
            }
        }
        Err(e) => {
            app.restock.running.store(false, Ordering::SeqCst);
            if let Ok(mut p) = app.restock.problem.lock() {
                *p = Some(e.message);
            }
        }
    }
}

/// Stops the helper (the server is stopping).
pub fn close(app: &App) {
    if let Ok(_turn) = app.restock.turn.lock() {
        stop_child(app);
    }
}

/// Fire and forget, as Node's `void restock.…()`.
fn later(app: &Arc<App>, f: impl FnOnce(&App) + Send + 'static) {
    let a = Arc::clone(app);
    std::thread::spawn(move || f(&a));
}

/// Starts or stops in the background (at start, and when the server is set up).
pub fn apply_later(app: &Arc<App>) {
    later(app, apply);
}

/// Home and away as Plenty Connect has them (`syncAddresses`), in the background.
pub fn sync_addresses_later(app: &Arc<App>) {
    if running(app) {
        later(app, |a| {
            let _ = ask(a, "syncAddresses", json!({}));
        });
    }
}

/// The household's Home Assistant for Restock (`shareHa`), in the background.
pub fn share_ha_later(app: &Arc<App>) {
    if running(app) {
        later(app, |a| {
            let _ = ask(a, "shareHa", json!({}));
        });
    }
}

/// With the nightly backup: one locked file (`backUp`).
pub fn back_up(app: &App, date: &str) {
    if !running(app) {
        return;
    }
    if let Err(e) = ask(app, "backUp", json!({ "date": date })) {
        crate::log::line(&format!(
            "plenty-connect: Restock's backup failed {}",
            e.message
        ));
    }
}

/// The Restock phones tied to Plenty Connect devices that went (`onDeviceRemoved`), in the background.
pub fn devices_removed(app: &Arc<App>, removed: Vec<(String, Option<String>)>) {
    let gone: Vec<String> = removed
        .into_iter()
        .filter(|(_, a)| {
            a.as_deref()
                .and_then(crate::apps::entry_for)
                .is_some_and(|e| e.key == "restock")
        })
        .map(|(d, _)| d)
        .collect();
    if gone.is_empty() || !running(app) {
        return;
    }
    later(app, move |a| {
        for d in gone {
            match ask(a, "dropPhonesOf", json!({ "device": d })) {
                Ok(v) if v.get("n").and_then(Value::as_i64).unwrap_or(0) > 0 => {
                    if let Ok(mut s) = a.store() {
                        let _ = s.note("restock-phone-gone", &json!({ "device": d }));
                    }
                }
                Ok(_) => {}
                Err(e) => crate::log::line(&format!(
                    "plenty-connect: Restock's phone didn't go {}",
                    e.message
                )),
            }
        }
    });
}

/// For a Restock joining: refused in words unless Restock is on and running.
pub fn check_join(app: &App) -> Result<(), HttpError> {
    if !is_on(app) {
        return Err(HttpError::new(
            403,
            "app-off",
            "Restock is turned off on your Plenty Connect server. An admin can turn it on.",
        ));
    }
    if !running(app) {
        return Err(HttpError::new(
            409,
            "no-restock",
            "Restock isn't running on your Plenty Connect server. An admin can check its page.",
        ));
    }
    Ok(())
}

/// A one-time Add a phone code for the Restock inside, tied to a joining device (`phoneCode`); a phone back again
/// gets a fresh Restock phone first.
pub fn join_code(app: &App, name: &str, device: &str, back: bool) -> Result<String, HttpError> {
    if back {
        let _ = ask(app, "dropPhonesOf", json!({ "device": device }));
    }
    let v = ask(app, "phoneCode", json!({ "label": name, "device": device }))?;
    Ok(js_string(v.get("code")))
}

fn need(app: &App) -> Result<(), HttpError> {
    if running(app) {
        return Ok(());
    }
    let problem = app.restock.problem.lock().ok().and_then(|p| p.clone());
    Err(HttpError::new(
        409,
        "off",
        if is_on(app) {
            format!(
                "Restock could not start{}.",
                problem.map(|p| format!(": {p}")).unwrap_or_default()
            )
        } else {
            "Turn Restock on first.".into()
        },
    ))
}

/// Moving in needs only the helper (it starts Restock again itself), as Node's `moveIn` needs only the module.
fn helper_up(app: &App) -> Result<(), HttpError> {
    if app.restock.child.lock().ok().is_some_and(|c| c.is_some()) {
        Ok(())
    } else {
        need(app)
    }
}

// ---------------------------------------------------------------- phones, passed through

fn say(status: u16, body: &Value) -> Response<crate::stream::Body> {
    let b = crate::json::stringify(body).into_bytes();
    let len = b.len();
    let mut r = Response::new(crate::stream::full(b));
    *r.status_mut() =
        hyper::StatusCode::from_u16(status).unwrap_or(hyper::StatusCode::INTERNAL_SERVER_ERROR);
    let h = r.headers_mut();
    for (k, v) in [
        (
            "content-type",
            "application/json; charset=utf-8".to_string(),
        ),
        ("content-length", len.to_string()),
        ("cache-control", "no-store".into()),
        ("x-content-type-options", "nosniff".into()),
    ] {
        if let Ok(v) = hyper::header::HeaderValue::from_str(&v) {
            h.insert(hyper::header::HeaderName::from_static(k), v);
        }
    }
    r
}

/// Is this Restock's (`isPath`)?
pub fn is_path(p: &str) -> bool {
    p.starts_with("/api/v3/") || p.starts_with("/api/v2/")
}

/// Never reachable here: Restock's own sign-in, setup, first password and the like (`CLOSED`).
fn closed(p: &str) -> bool {
    let Some(rest) = p.strip_prefix("/api/v3/") else {
        return false;
    };
    let first = rest.split('/').next().unwrap_or("");
    let whole = !rest.contains('/');
    [
        "account",
        "login",
        "logout",
        "setup",
        "session",
        "browsers",
        "qrlogin",
        "server",
        "phone-backup",
    ]
    .contains(&first)
        || (first == "backup" && whole)
}

/// A phone's request, handed to the Restock server's own code (`serve`).
pub async fn serve(
    app: Arc<App>,
    mut parts: hyper::http::request::Parts,
    body: Incoming,
    direct: String,
) -> Response<crate::stream::Body> {
    if !is_on(&app) {
        return say(503, &json!({ "error": "off", "message": OFF }));
    }
    if !running(&app) {
        let a = Arc::clone(&app);
        let _ = tokio::task::spawn_blocking(move || drop(a.restock.turn.lock())).await;
    }
    if !running(&app) {
        let problem = app.restock.problem.lock().ok().is_some_and(|p| p.is_some());
        return say(
            503,
            &json!({ "error": "starting", "message": if problem { "Restock could not start on this server. An admin can see why on its web page." } else { "Restock is starting. Try again in a minute." } }),
        );
    }
    if closed(parts.uri.path()) {
        return say(
            404,
            &json!({ "error": "not-found", "message": "Not found. Look after Restock on Plenty Connect's web page." }),
        );
    }
    let names: Vec<hyper::header::HeaderName> = parts
        .headers
        .keys()
        .filter(|k| k.as_str().starts_with("x-connect-"))
        .cloned()
        .collect();
    for n in names {
        parts.headers.remove(n);
    }
    if let Ok(v) = hyper::header::HeaderValue::from_str(&direct) {
        parts.headers.insert("x-connect-ip", v);
    }
    if app.clock.is_fake() {
        if let Ok(v) = hyper::header::HeaderValue::from_str(&app.clock.now().to_string()) {
            parts.headers.insert("x-connect-now", v);
        }
    }
    let req = hyper::Request::from_parts(parts, body);
    let sent = async {
        let stream = tokio::net::UnixStream::connect(&app.restock.sock)
            .await
            .ok()?;
        let (mut sender, conn) =
            hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(stream))
                .await
                .ok()?;
        tokio::spawn(conn);
        sender.send_request(req).await.ok()
    }
    .await;
    match sent {
        Some(resp) => resp.map(|b| b.map_err(std::io::Error::other).boxed()),
        None => say(
            500,
            &json!({ "error": "server", "message": "Something went wrong on the server." }),
        ),
    }
}

// ---------------------------------------------------------------- the web page's Restock routes

/// `GET /api/v1/web/restock`: phones and settings, never a list, a pantry or a price.
pub fn view(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    if !running(&app) {
        let problem = app.restock.problem.lock().ok().and_then(|p| p.clone());
        return Ok(Answer::Json(
            json!({ "on": is_on(&app), "running": false, "problem": problem }),
        ));
    }
    Ok(Answer::Json(ask(&app, "view", json!({}))?))
}

/// The admin's Plenty Connect passphrase again, for what can't be undone (`passAgain`).
fn pass_again(c: &Ctx) -> Result<(), HttpError> {
    let app = c.app.clone();
    let me = c.me.as_ref().ok_or_else(server_error)?;
    let stored = app.store()?.pass_of(&me.id)?;
    let Some(stored) = stored.filter(|_| c.dev.is_none()) else {
        return Ok(());
    };
    let now = app.clock.now();
    app.brakes.lock().map_err(|_| server_error())?.slow_down(
        now,
        &c.ip,
        c.home,
        Some(&me.name),
        false,
    )?;
    let given = c.body.get("connectPass");
    if given.is_some_and(|g| !g.is_null()) && crate::pass::check(&js_string(given), &stored) {
        return Ok(());
    }
    let said = given.is_some_and(crate::web::truthy);
    if said {
        if let Ok(mut b) = app.brakes.lock() {
            b.failed(now, &c.ip, c.home, Some(&me.name), false);
        }
    }
    Err(HttpError::new(
        403,
        "connectPass",
        if said {
            "That isn't your Plenty Connect passphrase."
        } else {
            "Type your Plenty Connect passphrase to do that."
        },
    ))
}

/// What may be passed on to Restock's own API (`RESTOCK_API`).
fn allowed(what: &str) -> bool {
    let get = [
        "phones",
        "backupkey",
        "settings",
        "activity",
        "logs",
        "recovery",
        "homeassistant",
        "server/log",
        "data/summary",
        "data/autodelete",
        "data/export",
        "data/export/prices",
        "data/export/ticked",
    ];
    let post = [
        "phones",
        "addresses/test",
        "recovery",
        "homeassistant/test",
        "homeassistant/sync",
        "data/delete",
        "data/delete-everything",
        "data/resend",
        "data/recount",
        "data/import/check",
        "data/import/start",
        "data/import/chunk",
        "data/import/finish",
    ];
    let put = ["backupkey", "settings", "homeassistant", "data/autodelete"];
    let Some((m, p)) = what.split_once(' ') else {
        return false;
    };
    let phone = p.strip_prefix("phones/").is_some_and(|d| {
        !d.is_empty()
            && d.len() <= 64
            && d.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    });
    match m {
        "GET" => get.contains(&p),
        "POST" => post.contains(&p),
        "PUT" => put.contains(&p),
        "PATCH" | "DELETE" => phone,
        _ => false,
    }
}

/// `RISKY`: deleting data, removing a phone, the recovery key and importing.
fn risky(what: &str) -> bool {
    what.starts_with("DELETE phones")
        || [
            "POST data/delete",
            "POST data/delete-everything",
            "POST data/import/start",
            "PUT backupkey",
            "PUT data/autodelete",
        ]
        .contains(&what)
}

/// `/api/v1/web/restock/api/…`: everything else the Restock server's own page does, for an admin signed in here.
pub fn api(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let sub = c.m.first().cloned().unwrap_or_default();
    let what = format!("{} {sub}", c.method);
    if !allowed(&what) {
        return Err(HttpError::new(404, "not-found", "Nothing here."));
    }
    let is_risky = (risky(&what)
        && !(sub == "data/delete" && c.body.get("dryRun") == Some(&Value::Bool(true))))
        || (what == "POST recovery" && c.body.get("confirm").is_some());
    if is_risky {
        pass_again(c)?;
    }
    let mut rest = c.body.clone();
    if let Value::Object(m) = &mut rest {
        m.shift_remove("connectPass");
        m.shift_remove("connect");
    }
    if is_risky {
        crate::json::set(&mut rest, "confirm", json!({}));
    }
    if what == "POST phones" {
        let a = crate::web::addresses(app.store()?.house()?.as_ref());
        if a.get("home").is_some_and(Value::is_null) && a.get("away").is_some_and(Value::is_null) {
            return Err(HttpError::new(
                409,
                "address",
                "Add the server's address in Settings first, so the phone can find it.",
            ));
        }
        if running(&app) {
            ask(&app, "syncAddresses", json!({}))?;
        }
    }
    need(&app)?;
    let q: Vec<String> = c
        .query
        .iter()
        .map(|(k, v)| {
            format!(
                "{}={}",
                crate::web::form_encode(k),
                crate::web::form_encode(v)
            )
        })
        .collect();
    let path = format!(
        "/api/v3/{sub}{}",
        if q.is_empty() {
            String::new()
        } else {
            format!("?{}", q.join("&"))
        }
    );
    let me = c.me.as_ref().map(|m| m.id.clone()).unwrap_or_default();
    let body = if c.method == "GET" { Value::Null } else { rest };
    let out = ask(
        &app,
        "call",
        json!({ "method": c.method, "path": path, "body": body, "by": me }),
    )?;
    if c.method != "GET"
        && !(sub.starts_with("addresses")
            || sub.starts_with("homeassistant")
            || sub.starts_with("data/import"))
    {
        app.store()?
            .note("restock", &json!({ "what": what, "by": me }))?;
    }
    // a new, empty household straight away (everything deleted): phones are added again
    if what == "POST data/delete-everything" {
        if let Ok(_turn) = app.restock.turn.lock() {
            let _ = ask(&app, "start", json!({}));
        }
    }
    Ok(Answer::Json(out))
}

/// `POST /api/v1/web/restock/passphrase`: Restock's own passphrase, made and changed here.
pub fn passphrase(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let now = app.clock.now();
    app.brakes
        .lock()
        .map_err(|_| server_error())?
        .slow_down(now, &c.ip, c.home, None, false)?;
    if c.body.get("reset") == Some(&Value::Bool(true))
        && c.body.get("check") != Some(&Value::Bool(true))
    {
        pass_again(c)?;
    }
    need(&app)?;
    let out = ask(&app, "passphrase", json!({ "body": c.body })).inspect_err(|e| {
        if e.code == "current" {
            if let Ok(mut b) = app.brakes.lock() {
                b.failed(now, &c.ip, c.home, None, false);
            }
        }
    })?;
    if c.body.get("salt").is_some_and(crate::web::truthy) {
        let mut d = json!({ "by": c.me.as_ref().map(|m| m.id.clone()) });
        if c.body.get("reset") == Some(&Value::Bool(true)) {
            crate::json::set(&mut d, "reset", json!(true));
        }
        app.store()?.note("restock-passphrase", &d)?;
    }
    Ok(Answer::Json(out))
}

/// `POST /api/v1/web/restock/phone-backup/:device`: a phone's locked backup.
pub fn phone_backup(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    pass_again(c)?;
    app.store()?.note(
        "restock-phone-backup",
        &json!({ "by": c.me.as_ref().map(|m| m.id.clone()) }),
    )?;
    need(&app)?;
    let v = ask(&app, "phoneBackup", json!({ "device": c.m.first() }))?;
    let bytes = std::fs::read(js_string(v.get("path"))).map_err(|_| server_error())?;
    Ok(Answer::File {
        bytes,
        content_type: "application/octet-stream".into(),
        name: Some("restock-phone.bin".into()),
    })
}

/// `POST /api/v1/web/restock/backup`: everything Restock keeps, in one file locked with a passphrase of its own.
pub fn backup_file(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    pass_again(c)?;
    need(&app)?;
    let to = app.store()?.dir.join("tmp").join(format!(
        "restock-{}.rsb",
        plenty_crypto::encoding::b64u(&plenty_crypto::keys::random_bytes(6))
    ));
    let made = ask(
        &app,
        "backupFile",
        json!({ "pass": js_string(c.body.get("passphrase")), "to": to }),
    );
    if let Err(e) = made {
        let _ = std::fs::remove_file(&to);
        return Err(e);
    }
    app.store()?.note(
        "restock-backup",
        &json!({ "by": c.me.as_ref().map(|m| m.id.clone()) }),
    )?;
    let len = std::fs::metadata(&to).map_err(|_| server_error())?.len();
    #[allow(clippy::cast_possible_truncation)]
    let day = jiff::Timestamp::from_millisecond(app.clock.now())
        .map(|t| t.strftime("%Y-%m-%d").to_string())
        .unwrap_or_default();
    Ok(Answer::Stream {
        path: to,
        len,
        headers: vec![
            ("content-type", "application/octet-stream".into()),
            ("cache-control", "no-store".into()),
            ("x-content-type-options", "nosniff".into()),
            (
                "content-disposition",
                format!("attachment; filename=\"restock-server-{day}.rsb\""),
            ),
        ],
        remove: true,
    })
}

/// `PUT /api/v1/web/restock/move`: a Restock server's backup file, as it arrives (nothing is opened yet).
pub fn receive(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dir = app.store()?.dir.clone();
    let len = c
        .header("content-length")
        .map_or(0.0, |v| crate::jsstr::js_number(&Value::String(v)));
    #[allow(clippy::cast_possible_truncation)]
    app.disk_room(&dir, if len.is_finite() { len as i64 } else { 0 })?;
    let waiting = dir.join("restock-moving.rsb");
    let tmp = dir.join(format!(
        "restock-moving.rsb.{}",
        plenty_crypto::encoding::b64u(&plenty_crypto::keys::random_bytes(6))
    ));
    let mut input = c.stream.take().ok_or_else(server_error)?;
    let got = (|| -> Result<u64, HttpError> {
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|_| server_error())?;
        let mut n: u64 = 0;
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let k = input.read(&mut buf).map_err(|_| server_error())?;
            if k == 0 {
                break;
            }
            n += k as u64;
            if n > 4 * 1024 * 1024 * 1024 {
                return Err(HttpError::new(
                    413,
                    "too-big",
                    "That backup is too big (the most is 4 GB).",
                ));
            }
            f.write_all(buf.get(..k).unwrap_or_default())
                .map_err(|_| server_error())?;
        }
        std::fs::rename(&tmp, &waiting).map_err(|_| server_error())?;
        Ok(n)
    })();
    match got {
        Ok(n) => Ok(Answer::Json(json!({ "size": n }))),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// `POST /api/v1/web/restock/move` `{ passphrase }`: opens the file that came and moves it in.
pub fn finish_move(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    pass_again(c)?;
    if !is_on(&app) {
        let s = app.store()?;
        let mut h = s.house()?.unwrap_or_else(|| json!({}));
        let mut apps = h
            .get("apps")
            .filter(|a| a.is_object())
            .cloned()
            .unwrap_or_else(|| json!({}));
        crate::json::set(&mut apps, "restock", json!(true));
        crate::json::set(&mut h, "apps", apps);
        s.meta_set("house", &h)?;
        drop(s);
        apply(&app);
    }
    helper_up(&app)?;
    let out = {
        let _turn = app.restock.turn.lock().map_err(|_| server_error())?;
        let r = ask(
            &app,
            "finishMove",
            json!({ "pass": js_string(c.body.get("passphrase")) }),
        );
        refresh(&app);
        r?
    };
    app.store()?.note(
        "restock-moved-in",
        &json!({ "by": c.me.as_ref().map(|m| m.id.clone()), "phones": out.get("phones") }),
    )?;
    Ok(Answer::Json(out))
}

/// `POST /api/v1/web/restock/put-back` `{ date }`: last night's copy goes back.
pub fn put_back(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    pass_again(c)?;
    helper_up(&app)?;
    let out = {
        let _turn = app.restock.turn.lock().map_err(|_| server_error())?;
        let r = ask(
            &app,
            "putBack",
            json!({ "date": js_string(c.body.get("date")) }),
        );
        refresh(&app);
        r?
    };
    app.store()?.note(
        "restock-put-back",
        &json!({ "by": c.me.as_ref().map(|m| m.id.clone()), "date": c.body.get("date") }),
    )?;
    Ok(Answer::Json(out))
}

/// Whether it's running, as the helper says (after a move, which stops and starts it).
fn refresh(app: &App) {
    if let Ok(v) = ask(app, "state", json!({})) {
        app.restock.running.store(
            v.get("running").is_some_and(crate::web::truthy),
            Ordering::SeqCst,
        );
        if let Ok(mut p) = app.restock.problem.lock() {
            *p = v.get("problem").and_then(Value::as_str).map(str::to_string);
        }
    }
}
