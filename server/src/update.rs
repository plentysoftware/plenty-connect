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

/// The newest release's version (`latest`): asked of GitHub at most once an hour; `None` offline.
fn latest(app: &App) -> Option<String> {
    let now = app.clock.now();
    if let Ok(c) = app.latest.lock() {
        if now - c.0 < 60 * 60 * 1000 && c.1.is_some() {
            return c.1.clone();
        }
    }
    let r = crate::outside::Web::Real.fetch(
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

/// Whether version `a` is newer than `b` (`newer`).
fn newer(a: &str, b: &str) -> bool {
    let parts = |s: &str| -> Vec<f64> {
        s.split('.')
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

/// `GET /api/v1/web/update`.
pub fn status(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let v = latest(&app);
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
    Ok(Answer::Json(
        json!({ "version": crate::VERSION, "latest": v, "available": available, "canUpdate": ready, "how": how }),
    ))
}

/// `POST /api/v1/web/update`: asks the updater to update this container.
pub fn start(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    if !app.updater_ready() {
        return Err(HttpError::new(409, "no-updater", "The updater isn't set up. Add it to the stack (see the README), then this button updates the server."));
    }
    {
        let mut s = app.store()?;
        let by = c.me.as_ref().map(|m| m.id.clone());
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
    Ok(Answer::Json(
        json!({ "started": true, "version": crate::VERSION }),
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
}
