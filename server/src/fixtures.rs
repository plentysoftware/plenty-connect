//! The black-box tests' fixtures (`test/blackbox/README.md`): only in `plenty-connect test-server`, which refuses to
//! run in production or inside a container, exactly as `test/blackbox/start-node.mjs` does. The real server never
//! has them. From 0.36.0 (PLENTY-04) they are only built with the `test-fixtures` feature: on by default, so CI's
//! builds and tests have them, and off in the release image (`Dockerfile.rust` builds `--no-default-features`).

use crate::app::App;
#[cfg(feature = "test-fixtures")]
use crate::clock::Clock;
#[cfg(feature = "test-fixtures")]
use crate::config::Env;

#[cfg(feature = "test-fixtures")]
use http_body_util::BodyExt;
use hyper::body::Incoming;
#[cfg(feature = "test-fixtures")]
use hyper::StatusCode;
#[cfg(feature = "test-fixtures")]
use serde_json::{json, Value};
#[cfg(feature = "test-fixtures")]
use std::path::PathBuf;
#[cfg(feature = "test-fixtures")]
use std::sync::Mutex;
use std::sync::{Arc, RwLock};

/// The server now, swapped by a reset or a restart.
pub struct Holder {
    app: RwLock<Arc<App>>,
    #[cfg(feature = "test-fixtures")]
    test: Option<Test>,
}

/// The test server's own state.
#[cfg(feature = "test-fixtures")]
struct Test {
    dir: Mutex<PathBuf>,
    env: Mutex<Env>,
    clock: Clock,
    /// Where outgoing web requests go (the suite's pretend web); `None`: no network.
    pub web: std::sync::Arc<Mutex<Option<String>>>,
}

impl Holder {
    /// The real server: one App, no fixtures.
    pub fn real(app: App) -> Holder {
        let app = Arc::new(app);
        // Restock inside starts with the server when it's turned on (`void restock.apply()`)
        crate::restock::apply_later(&app);
        Holder {
            app: RwLock::new(app),
            #[cfg(feature = "test-fixtures")]
            test: None,
        }
    }

    /// The tests' server: a fresh data folder, the setup code ABCD-EFGH-IJKL.
    #[cfg(feature = "test-fixtures")]
    pub fn test() -> Result<Holder, String> {
        crate::log::keep();
        let clock = Clock::default();
        let dir = new_dir().map_err(|e| e.to_string())?;
        let env = test_env(&Value::Null);
        let web = std::sync::Arc::new(Mutex::new(None));
        let app = App::start_with(
            &dir,
            env.clone(),
            clock.clone(),
            crate::outside::Web::Pretend(std::sync::Arc::clone(&web)),
            false,
        )
        .map_err(|e| e.to_string())?;
        Ok(Holder {
            app: RwLock::new(Arc::new(app)),
            test: Some(Test {
                dir: Mutex::new(dir),
                env: Mutex::new(env),
                clock,
                web,
            }),
        })
    }

    /// The server for this request.
    pub fn app(&self) -> Option<Arc<App>> {
        self.app.read().ok().map(|a| Arc::clone(&a))
    }

    #[cfg(feature = "test-fixtures")]
    fn swap(&self, app: App) {
        let app = Arc::new(app);
        crate::restock::apply_later(&app);
        if let Ok(mut a) = self.app.write() {
            *a = app;
        }
    }
}

#[cfg(feature = "test-fixtures")]
fn new_dir() -> std::io::Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let d = std::env::temp_dir().join(format!(
        "pc-blackbox-{}",
        crate::hex(&plenty_crypto::keys::random_bytes(4))
    ));
    std::fs::DirBuilder::new().mode(0o700).create(&d)?;
    Ok(d)
}

#[cfg(feature = "test-fixtures")]
fn test_env(extra: &Value) -> Env {
    let mut env = Env::default();
    env.set("PLENTY_SETUP_CODE", "ABCD-EFGH-IJKL");
    if let Some(m) = extra.as_object() {
        for (k, v) in m {
            let s = match v {
                Value::String(s) => s.clone(),
                Value::Null => continue,
                other => crate::json::stringify(other),
            };
            env.set(k, &s);
        }
    }
    env
}

type Out = hyper::Response<crate::stream::Body>;

#[cfg(feature = "test-fixtures")]
fn answer(status: u16, body: &Value) -> Out {
    let mut r = hyper::Response::new(crate::stream::full(crate::json::stringify(body)));
    *r.status_mut() = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    if let Ok(v) = "application/json".parse() {
        r.headers_mut().insert(hyper::header::CONTENT_TYPE, v);
    }
    r
}

#[cfg(feature = "test-fixtures")]
async fn read_json(body: Incoming) -> Value {
    let bytes = body
        .collect()
        .await
        .map(|c| c.to_bytes())
        .unwrap_or_default();
    if bytes.is_empty() {
        return json!({});
    }
    serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}))
}

/// Only plain names inside the data folder (the same check as start-node.mjs).
#[cfg(feature = "test-fixtures")]
fn plain_name(name: &str, allow_empty: bool) -> bool {
    if name.is_empty() {
        return allow_empty;
    }
    let ok_part = |p: &str| {
        let mut c = p.chars();
        c.next()
            .is_some_and(|f| f.is_ascii_alphanumeric() || f == '_' || f == '-')
            && p.chars()
                .all(|x| x.is_ascii_alphanumeric() || "._-".contains(x))
    };
    name.split('/').all(|p| ok_part(p) && p != "..")
}

#[cfg(feature = "test-fixtures")]
fn query_name(query: Option<&str>) -> String {
    query
        .unwrap_or("")
        .split('&')
        .find_map(|p| p.strip_prefix("name="))
        .map(|v| {
            let v = v.replace('+', " ");
            percent(&v)
        })
        .unwrap_or_default()
}

#[cfg(feature = "test-fixtures")]
fn percent(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match (
            b.get(i),
            b.get(i + 1).and_then(|c| (*c as char).to_digit(16)),
            b.get(i + 2).and_then(|c| (*c as char).to_digit(16)),
        ) {
            (Some(b'%'), Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (Some(c), _, _) => {
                out.push(*c);
                i += 1;
            }
            _ => break,
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Without the `test-fixtures` feature (the release image) there are none: every request goes on as any other.
#[cfg(not(feature = "test-fixtures"))]
pub async fn handle(
    _holder: &Holder,
    _method: &str,
    _path: &str,
    _query: Option<&str>,
    _body: Incoming,
) -> Option<Out> {
    None
}

/// A fixture's answer, or `None` when this isn't the tests' server (the request then goes on as any other).
#[cfg(feature = "test-fixtures")]
pub async fn handle(
    holder: &Holder,
    method: &str,
    path: &str,
    query: Option<&str>,
    body: Incoming,
) -> Option<Out> {
    let t = holder.test.as_ref()?;
    let bad_name = || {
        answer(
            400,
            &json!({ "error": "name", "message": "A plain name inside the data folder." }),
        )
    };
    Some(match (method, path) {
        ("POST", "/__test/reset") => {
            let b = read_json(body).await;
            let env = test_env(b.get("env").unwrap_or(&Value::Null));
            let old = t.dir.lock().ok().map(|d| d.clone());
            let dir = match new_dir() {
                Ok(d) => d,
                Err(e) => {
                    return Some(answer(
                        500,
                        &json!({ "error": "reset", "message": e.to_string() }),
                    ))
                }
            };
            crate::log::keep();
            t.clock.reset();
            if let Ok(mut w) = t.web.lock() {
                *w = None;
            }
            match App::start_with(
                &dir,
                env.clone(),
                t.clock.clone(),
                crate::outside::Web::Pretend(std::sync::Arc::clone(&t.web)),
                false,
            ) {
                Ok(app) => {
                    holder.swap(app);
                    if let Some(old) = old {
                        let _ = std::fs::remove_dir_all(old);
                    }
                    if let (Ok(mut d), Ok(mut e)) = (t.dir.lock(), t.env.lock()) {
                        *d = dir;
                        *e = env;
                    }
                    answer(200, &json!({ "ok": true }))
                }
                Err(e) => answer(500, &json!({ "error": "reset", "message": e.to_string() })),
            }
        }
        ("POST", "/__test/restart") => {
            let b = read_json(body).await;
            let dir = t.dir.lock().map(|d| d.clone()).unwrap_or_default();
            let before = t.env.lock().map(|e| e.clone()).unwrap_or_default();
            let env = match b.get("env") {
                Some(e) if !e.is_null() => test_env(e),
                _ => before.clone(),
            };
            match App::start_with(
                &dir,
                env.clone(),
                t.clock.clone(),
                crate::outside::Web::Pretend(std::sync::Arc::clone(&t.web)),
                false,
            ) {
                Ok(app) => {
                    holder.swap(app);
                    if let Ok(mut e) = t.env.lock() {
                        *e = env;
                    }
                    answer(200, &json!({ "ok": true }))
                }
                Err(e) => {
                    // it refused to start with those settings: say why, and come back up as it was
                    if let Ok(app) = App::start_with(
                        &dir,
                        before,
                        t.clock.clone(),
                        crate::outside::Web::Pretend(std::sync::Arc::clone(&t.web)),
                        false,
                    ) {
                        holder.swap(app);
                    }
                    answer(409, &json!({ "error": "start", "message": e.to_string() }))
                }
            }
        }
        ("GET", "/__test/clock") => answer(200, &json!({ "now": t.clock.now() })),
        ("POST", "/__test/clock") => {
            let b = read_json(body).await;
            if let Some(n) = b.get("now").and_then(Value::as_f64) {
                #[allow(clippy::cast_possible_truncation)]
                t.clock.set(n as i64);
            }
            if let Some(a) = b.get("advance").and_then(Value::as_f64) {
                #[allow(clippy::cast_possible_truncation)]
                t.clock.advance(a as i64);
            }
            answer(200, &json!({ "now": t.clock.now() }))
        }
        ("POST", "/__test/web") => {
            let b = read_json(body).await;
            if let Ok(mut w) = t.web.lock() {
                *w = b.get("url").and_then(Value::as_str).map(str::to_string);
            }
            answer(200, &json!({ "ok": true }))
        }
        ("POST", "/__test/work") => {
            if let Some(app) = holder.app() {
                let _ = tokio::task::spawn_blocking(move || app.work()).await;
            }
            answer(200, &json!({ "ok": true }))
        }
        ("POST", "/__test/tidy") => {
            if let Some(app) = holder.app() {
                if let Ok(mut s) = app.store() {
                    let _ = s.prune();
                }
            }
            answer(200, &json!({ "ok": true }))
        }
        ("POST", "/__test/record") => {
            let b = read_json(body).await;
            let g = |k: &str| crate::jsstr::js_string(b.get(k).filter(|v| !v.is_null()));
            let share = b.get("share").filter(|v| !v.is_null()).map_or_else(
                || "private".to_string(),
                |v| crate::jsstr::js_string(Some(v)),
            );
            let deleted = b.get("deleted").is_some_and(crate::web::truthy);
            let data = b
                .get("data")
                .filter(|v| !v.is_null())
                .map(|d| crate::json::js_numbers(d.clone()));
            let by = b
                .get("by")
                .filter(|v| !v.is_null())
                .map(|v| crate::jsstr::js_string(Some(v)));
            let Some(app) = holder.app() else {
                return Some(answer(500, &json!({ "error": "server" })));
            };
            let r = app.store().ok().map(|s| {
                s.put_record(
                    &g("coll"),
                    &g("id"),
                    &g("owner"),
                    &share,
                    deleted,
                    data.as_ref(),
                    by.as_deref(),
                    false,
                    None,
                )
            });
            match r {
                Some(Ok(rev)) => answer(200, &json!({ "ok": true, "rev": rev })),
                _ => answer(500, &json!({ "error": "record" })),
            }
        }
        ("GET", "/__test/logs") => answer(200, &json!({ "logs": crate::log::kept() })),
        // 0.36.1: every household message kept right now (to, id, kind, from), so a check sees what stays
        ("GET", "/__test/household-messages") => {
            let Some(app) = holder.app() else {
                return Some(answer(500, &json!({ "error": "server" })));
            };
            let s = app.store();
            let kept = s.and_then(|s| crate::messages::everything_kept(&s));
            match kept {
                Ok(v) => answer(200, &v),
                Err(_) => answer(500, &json!({ "error": "store" })),
            }
        }
        ("GET" | "PUT", "/__test/data-file") => {
            let name = query_name(query);
            if !plain_name(&name, false) {
                return Some(bad_name());
            }
            let file = t.dir.lock().map(|d| d.join(&name)).unwrap_or_default();
            if method == "PUT" {
                let bytes = body
                    .collect()
                    .await
                    .map(|c| c.to_bytes())
                    .unwrap_or_default();
                return Some(match std::fs::write(&file, &bytes) {
                    Ok(()) => answer(200, &json!({ "ok": true })),
                    Err(e) => answer(500, &json!({ "error": "write", "message": e.to_string() })),
                });
            }
            match std::fs::read(&file) {
                Ok(bytes) if file.is_file() => {
                    let mut r = hyper::Response::new(crate::stream::full(bytes));
                    if let Ok(v) = "application/octet-stream".parse() {
                        r.headers_mut().insert(hyper::header::CONTENT_TYPE, v);
                    }
                    r
                }
                _ => answer(
                    404,
                    &json!({ "error": "not-found", "message": "No such file." }),
                ),
            }
        }
        ("GET", "/__test/data-list") => {
            let name = query_name(query);
            if !plain_name(&name, true) {
                return Some(bad_name());
            }
            let dir = t.dir.lock().map(|d| d.join(&name)).unwrap_or_default();
            let mut names: Vec<String> = std::fs::read_dir(&dir)
                .map(|it| {
                    it.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
                        .collect()
                })
                .unwrap_or_default();
            names.sort();
            answer(200, &json!({ "names": names }))
        }
        ("GET", "/__test/data-mode") => {
            use std::os::unix::fs::PermissionsExt;
            let name = query_name(query);
            if !plain_name(&name, false) {
                return Some(bad_name());
            }
            let file = t.dir.lock().map(|d| d.join(&name)).unwrap_or_default();
            match std::fs::metadata(&file) {
                Ok(m) => answer(200, &json!({ "mode": m.permissions().mode() & 0o777 })),
                Err(_) => answer(
                    404,
                    &json!({ "error": "not-found", "message": "No such file." }),
                ),
            }
        }
        _ => answer(
            404,
            &json!({ "error": "fixture", "message": "The Rust server doesn't have this fixture yet." }),
        ),
    })
}
