//! Updating from the web page (`server.mjs` updater; `api.mjs` web/update) and putting a server backup back from it
//! (`api.mjs` web/backups/restore). The updater container (Watchtower) does the updating; this server never touches
//! Docker.

use crate::api::{Answer, Ctx};
use crate::app::App;
use crate::error::{server_error, HttpError};
use serde_json::{json, Value};
use std::time::Duration;

const UPDATE_TOKEN_MIN: usize = 24;

/// The compose file's example token, and anything as weak, never turns the updater on (`weakUpdateToken`).
pub fn weak_update_token(t: &str) -> bool {
    let lower = t.to_lowercase();
    let examples = [
        "changeme",
        "change-me",
        "example",
        "placeholder",
        "yourtoken",
        "your-token",
    ];
    let repeated = t.chars().next().is_some_and(|f| t.chars().all(|c| c == f));
    let distinct: std::collections::BTreeSet<char> = t.chars().collect();
    crate::jsstr::js_len(t) < UPDATE_TOKEN_MIN
        || examples.iter().any(|e| lower.contains(e))
        || repeated
        || distinct.len() < 8
}

impl App {
    fn update_token(&self) -> String {
        crate::jsstr::js_trim(self.env.get("PLENTY_UPDATE_TOKEN").unwrap_or("")).to_string()
    }

    /// Whether the Update button works (a token that isn't weak).
    pub fn updater_ready(&self) -> bool {
        let t = self.update_token();
        !t.is_empty() && !weak_update_token(&t)
    }

    /// Says at start when the token is too weak to use.
    pub fn warn_weak_update_token(&self) {
        let t = self.update_token();
        if !t.is_empty() && weak_update_token(&t) {
            crate::log::line(&format!(
                "plenty-connect: PLENTY_UPDATE_TOKEN is too short or still the example, so the Update button stays off. Use {UPDATE_TOKEN_MIN}+ random letters and numbers (openssl rand -hex 24) on both containers."
            ));
        }
    }
}

/// The newest release's version (`latest`): asked of GitHub at most once an hour (`fresh`: now, skipping that hour);
/// `None` offline. Asked through the server's own way out, so the black-box tests answer for GitHub.
fn latest(app: &App, fresh: bool) -> Option<String> {
    let now = app.clock.now();
    if !fresh {
        if let Ok(c) = app.latest.lock() {
            if now - c.0 < 60 * 60 * 1000 && c.1.is_some() {
                return c.1.clone();
            }
        }
    }
    let r = app.web.fetch(
        "GET",
        "https://api.github.com/repos/plentysoftware/plenty-connect/releases/latest",
        &[
            ("accept", "application/vnd.github+json".into()),
            ("user-agent", "plenty-connect".into()),
        ],
        None,
        Duration::from_secs(6),
        &[],
    );
    if let Some(r) = r.ok().filter(crate::outside::Reply::ok) {
        let v = serde_json::from_slice::<Value>(&r.body)
            .ok()
            .map(|j| crate::jsstr::js_string(j.get("tag_name").filter(|v| !v.is_null())));
        let v = v
            .map(|t| t.strip_prefix('v').map_or(t.clone(), str::to_string))
            .filter(|t| !t.is_empty());
        if let Ok(mut c) = app.latest.lock() {
            *c = (now, v);
        }
    }
    app.latest.lock().ok().and_then(|c| c.1.clone())
}

/// The newest release, when the update check already found one newer than this server (0.36.0, Server health):
/// what was asked last, never a new request.
pub fn cached_newer(app: &App) -> Option<String> {
    let v = app.latest.lock().ok().and_then(|c| c.1.clone())?;
    newer(&v, crate::VERSION).then_some(v)
}

/// Whether version `a` is newer than `b` (`newer`); a `v` in front (a tag) is read past.
fn newer(a: &str, b: &str) -> bool {
    let parts = |s: &str| -> Vec<f64> {
        s.trim()
            .trim_start_matches('v')
            .split('.')
            .map(|x| crate::jsstr::js_number(&json!(x)))
            .map(|n| if n.is_nan() { 0.0 } else { n })
            .collect()
    };
    let (x, y) = (parts(a), parts(b));
    for i in 0..3 {
        let (p, q) = (
            x.get(i).copied().unwrap_or(0.0),
            y.get(i).copied().unwrap_or(0.0),
        );
        if p != q {
            return p > q;
        }
    }
    false
}

/// `GET /api/v1/web/update`: this version, the newest, whether the updater is set up, and how the last update went.
pub fn status(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    // ?fresh=1: the web page's Check now, past the hour's cache
    let v = latest(&app, c.q("fresh") == Some("1"));
    let ready = app.updater_ready();
    let weak = !app.update_token().is_empty() && !ready;
    let how = if ready {
        Value::Null
    } else if weak {
        json!("PLENTY_UPDATE_TOKEN is too short or still the example from the compose file. Make a long random one (openssl rand -hex 24), put it on both containers, and restart.")
    } else {
        json!("Add the updater to the stack (see the README) to update from here.")
    };
    let available = v.as_deref().is_some_and(|v| newer(v, crate::VERSION));
    let last = {
        let s = app.store()?;
        last_update(&app, &s)?
    };
    Ok(Answer::Json(
        json!({ "version": crate::VERSION, "latest": v, "available": available, "canUpdate": ready, "how": how, "started": app.started, "lastUpdate": last }),
    ))
}

/// What the updater couldn't do: the one case it can't update is a compose file that names a version.
fn not_applied_words(to: Option<&str>) -> String {
    let to = to.map_or_else(|| "the new version".to_string(), str::to_string);
    format!("The updater didn't install {to}. If your compose file names a version (like `:0.34`), change it to `:latest` or the new version, then try again.")
}

/// The last update asked for from here, and how it went: `{ from, to, result, at, message }`, or null. An update
/// still waiting in this same process after 3 minutes (no restart) counts as not applied.
fn last_update(app: &App, s: &crate::store::Store) -> Result<Value, HttpError> {
    if let Some(p) = s.meta_get(PENDING)?.filter(Value::is_object) {
        let at = p.get("at").and_then(Value::as_i64).unwrap_or(0);
        let mine = p.get("process").and_then(Value::as_i64) == Some(app.started);
        if mine {
            if app.clock.now() - at < WAIT_MS {
                return Ok(
                    json!({ "from": p.get("from"), "to": p.get("to"), "result": "waiting", "at": at, "message": null }),
                );
            }
            let to = p.get("to").and_then(Value::as_str);
            return Ok(
                json!({ "from": p.get("from"), "to": p.get("to"), "result": "update-not-applied", "at": at, "message": not_applied_words(to) }),
            );
        }
    }
    Ok(s.meta_get(LAST)?
        .filter(Value::is_object)
        .unwrap_or(Value::Null))
}

/// The update asked for and not yet seen through a restart (meta).
const PENDING: &str = "update-started";
/// How the last one went (meta).
const LAST: &str = "last-update";
/// How long an update may take before the page is told it didn't happen.
const WAIT_MS: i64 = 3 * 60 * 1000;

impl App {
    /// At start: an update was asked for before the restart. Did this version come up? Noted in meta (`last-update`,
    /// read by GET /api/v1/web/update) and in the activity log (`updated` or `update-not-applied`).
    pub fn note_update_result(&self) {
        let Ok(mut s) = self.store() else { return };
        let Ok(Some(p)) = s.meta_get(PENDING) else {
            return;
        };
        if !p.is_object() || p.get("process").and_then(Value::as_i64) == Some(self.started) {
            return;
        }
        let from = p
            .get("from")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let to = p.get("to").and_then(Value::as_str).map(str::to_string);
        let ok = match &to {
            Some(t) => !newer(t, crate::VERSION),
            None => newer(crate::VERSION, &from),
        } && crate::VERSION != from;
        let result = if ok { "updated" } else { "update-not-applied" };
        let message = if ok {
            Value::Null
        } else {
            Value::String(not_applied_words(to.as_deref()))
        };
        let at = self.clock.now();
        let last = json!({ "from": from, "to": to, "version": crate::VERSION, "result": result, "at": at, "message": message });
        let mut done = s.meta_set(LAST, &last);
        if done.is_ok() {
            done = s.meta_set(PENDING, &Value::Null);
        }
        if done.is_ok() {
            done = s.note(
                result,
                &json!({ "from": from, "to": to, "version": crate::VERSION }),
            );
        }
        if done.is_err() {
            crate::log::line("plenty-connect: couldn't note how the update went");
        }
    }
}

/// `POST /api/v1/web/update`: asks the updater to update this container.
pub fn start(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    if !app.updater_ready() {
        return Err(HttpError::new(409, "no-updater", "The updater isn't set up. Add it to the stack (see the README), then this button updates the server."));
    }
    // asked again now, past the hour's cache: with nothing newer the updater isn't called at all (it would only
    // answer "updated 0" and the page would wait for a restart that never comes)
    let newest = latest(&app, true);
    if let Some(v) = newest.as_deref().filter(|v| !newer(v, crate::VERSION)) {
        return Ok(Answer::Json(
            json!({ "upToDate": true, "version": crate::VERSION, "latest": v }),
        ));
    }
    let by = c.me.as_ref().map(|m| m.id.clone());
    {
        let mut s = app.store()?;
        s.note("update", &json!({ "by": by, "from": crate::VERSION }))?;
    }
    let base = app
        .env
        .get("PLENTY_UPDATE_URL")
        .unwrap_or("http://plenty-updater:8080")
        .trim_end_matches('/')
        .to_string();
    let container = app
        .env
        .get("PLENTY_CONTAINER_NAME")
        .unwrap_or("plenty-connect")
        .to_string();
    let u = format!(
        "{base}/v1/update?container={}&async=true",
        crate::web::uri_component(&container)
    );
    let r = app
        .web
        .fetch(
            "POST",
            &u,
            &[("authorization", format!("Bearer {}", app.update_token()))],
            None,
            Duration::from_secs(15),
            &[],
        )
        .map_err(|e| {
            // Node's words from fetch: "fetch failed", or AbortSignal.timeout's "The operation was aborted due to timeout"
            let why = if e == "timeout" {
                "The operation was aborted due to timeout".to_string()
            } else {
                e
            };
            HttpError::new(
                502,
                "updater",
                format!("The updater didn't answer ({why}). Is it running in the same stack?"),
            )
        })?;
    if r.status == 401 || r.status == 403 {
        return Err(HttpError::new(
            502,
            "updater",
            "The updater turned the request down: its token doesn't match PLENTY_UPDATE_TOKEN.",
        ));
    }
    if !r.ok() {
        return Err(HttpError::new(
            502,
            "updater",
            format!("The updater answered {}.", r.status),
        ));
    }
    {
        // seen through at the next start (note_update_result), or, with no restart in 3 minutes, said not applied
        let mut s = app.store()?;
        let at = app.clock.now();
        s.meta_set(
            PENDING,
            &json!({ "from": crate::VERSION, "to": newest, "at": at, "process": app.started, "by": by }),
        )?;
        s.note(
            "update-started",
            &json!({ "from": crate::VERSION, "to": newest, "by": by }),
        )?;
    }
    Ok(Answer::Json(
        json!({ "started": true, "version": crate::VERSION, "to": newest }),
    ))
}

/// `POST /api/v1/web/backups/restore` `{ date, confirm }`: puts a backup back (the server restarts to do it).
pub fn restore(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let date = crate::jsstr::js_string(c.body.get("date").filter(|v| !v.is_null()));
    if !s.backups().iter().any(|b| b.date == date) {
        return Err(HttpError::new(
            404,
            "not-found",
            "There's no backup from that day.",
        ));
    }
    if c.body.get("confirm") != Some(&Value::String(date.clone())) {
        return Err(HttpError::new(
            400,
            "confirm",
            "Say the same date in \"confirm\" to put it back.",
        ));
    }
    let me = c.me.as_ref().map(|m| m.id.clone()).unwrap_or_default();
    s.note("restore-asked", &json!({ "date": date, "by": me }))?;
    crate::restore::ask_restore(&s.dir, &date).map_err(|_| server_error())?;
    if app.exits_to_restore {
        // Docker (restart: unless-stopped) starts it again straight away, and the backup goes back first
        let a = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            // Restock inside is closed first (its last changes written), as Node's stop(75) does
            crate::restock::close(&a);
            std::process::exit(75);
        });
    }
    Ok(Answer::Json(json!({ "ok": true, "restarting": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weak_tokens_as_server_mjs_says() {
        for t in [
            "change-me-to-a-long-random-token",
            "short",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "your-token-goes-here-please-1234",
        ] {
            assert!(weak_update_token(t), "{t}");
        }
        assert!(!weak_update_token(
            "3f9c1a7e5b2d4c6e8a0b1d3f5e7c9a2b4d6f8e0a"
        ));
        assert!(
            newer("0.30.0", "0.22.0") && !newer("0.22.0", "0.22.0") && !newer("0.9.9", "0.22.0")
        );
    }

    #[test]
    fn newer_reads_tags_and_equal_versions() {
        assert!(!newer("v0.35.0", "0.35.0"), "the same version, one a tag");
        assert!(!newer("0.35.0", "v0.35.0"));
        assert!(newer("v0.35.1", "0.35.0"));
        assert!(newer("0.36.0", "v0.35.9"));
        assert!(
            !newer("0.34.0", crate::VERSION),
            "0.34.0 is never offered to this server"
        );
        assert!(!newer(crate::VERSION, crate::VERSION));
        assert!(newer("1.0.0", "0.99.99"));
    }

    #[test]
    fn not_applied_says_what_to_change() {
        assert!(not_applied_words(Some("0.35.0")).starts_with("The updater didn't install 0.35.0."));
        assert!(not_applied_words(None).contains(":latest"));
    }
}
