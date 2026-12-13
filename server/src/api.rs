//! Every route, matched as the Node server matches them (`src/api.mjs` `handle`): in the order they're added, by
//! pattern, the whole path. A path some route has but not with this method is 405; none at all, 404.

use crate::app::App;
use crate::error::HttpError;
use crate::json;
use crate::store::Device;
use regex::Regex;
use serde_json::{json, Value};
use std::sync::Arc;

/// Who may call a route (`api.mjs` route kinds).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Anyone.
    Open,
    /// A joined phone, JSON body.
    Phone,
    /// A joined phone, raw body (up to 50 MB).
    PhoneRaw,
    /// A joined phone; the answer is a file sent as it is.
    PhoneOut,
    /// A joined phone, a big body streamed to disk.
    PhoneStream,
    /// The web page (an admin), or an admin's phone.
    Web,
    /// The web page, a big body streamed.
    WebStream,
}

impl Kind {
    fn phone(self) -> bool {
        matches!(
            self,
            Kind::Phone | Kind::PhoneRaw | Kind::PhoneOut | Kind::PhoneStream
        )
    }
    fn streaming(self) -> bool {
        matches!(self, Kind::PhoneStream | Kind::WebStream)
    }
}

/// What a route gives back.
pub enum Answer {
    /// JSON (the usual).
    Json(Value),
    /// A file: its bytes, type and (for a download) name.
    File {
        bytes: Vec<u8>,
        content_type: String,
        name: Option<String>,
    },
}

/// One request, as a route sees it.
pub struct Ctx {
    /// The server.
    pub app: Arc<App>,
    /// The pattern's groups (`m`).
    pub m: Vec<String>,
    /// The JSON body (`{}` when there's none).
    pub body: Value,
    /// The body as it came (opened, when boxed).
    pub raw: Vec<u8>,
    /// The query.
    pub query: Vec<(String, String)>,
    /// Who's asking (address).
    pub ip: String,
    /// Whether it came over the encrypted link.
    pub boxed: bool,
    /// The phone, for phone routes (and an admin's phone on web routes).
    pub dev: Option<Device>,
}

type Handler = fn(&mut Ctx) -> Result<Answer, HttpError>;

/// A route.
pub struct Route {
    method: &'static str,
    re: Regex,
    kind: Kind,
    /// Only a version 2 signature may use it.
    v2: bool,
    handler: Handler,
}

/// The routes, in the Node server's order.
pub struct Routes(Vec<Route>);

/// The request as the dispatcher needs it.
pub struct Request<'a> {
    /// The method.
    pub method: &'a str,
    /// The path, without the query.
    pub path: &'a str,
    /// The path and query as sent (what a phone signs).
    pub path_and_query: &'a str,
    /// The query, decoded.
    pub query: Vec<(String, String)>,
    /// Header lookup (lower-case names).
    pub headers: &'a dyn Fn(&str) -> Option<String>,
    /// Who's asking.
    pub ip: String,
    /// Whether the request was boxed, and the header as sent.
    pub boxed: bool,
    /// The X-Plenty-Box header as a phone signs it.
    pub box_header: Option<String>,
    /// PLENTY_REQUIRE_ENCRYPTION.
    pub require_box: bool,
}

const NEED_BOX: &str = "This server only takes encrypted requests. Update the app, or join the server again with a new QR code.";

impl Routes {
    /// Every route, in the Node server's order.
    pub fn new() -> Routes {
        let mut r = Routes(Vec::new());
        // ---- anyone ----
        r.on("GET", "/api/v1/health", Kind::Open, health);
        r.on("GET", "/api/v1/box", Kind::Open, box_key);
        r
    }

    fn on(&mut self, method: &'static str, pattern: &str, kind: Kind, handler: Handler) {
        self.add(method, pattern, kind, false, handler);
    }

    fn add(&mut self, method: &'static str, pattern: &str, kind: Kind, v2: bool, handler: Handler) {
        // a pattern that doesn't compile is a mistake in this file, found by the tests (`every_route_compiles`)
        if let Ok(re) = Regex::new(&format!("^(?:{pattern})$")) {
            self.0.push(Route {
                method,
                re,
                kind,
                v2,
                handler,
            });
        }
    }

    /// The route for this request, or Node's 404 / 405.
    fn find(&self, method: &str, path: &str) -> Result<&Route, HttpError> {
        if let Some(r) = self
            .0
            .iter()
            .find(|r| r.method == method && r.re.is_match(path))
        {
            return Ok(r);
        }
        if self.0.iter().any(|r| r.re.is_match(path)) {
            Err(HttpError::new(405, "method", "Not allowed."))
        } else {
            Err(HttpError::new(404, "not-found", "Nothing here."))
        }
    }

    /// The body limit for this request's route (8 MB, 50 MB for raw phone bodies; 0 for streamed ones), or the
    /// 404 / 405 before any body is read.
    pub fn body_limit(&self, method: &str, path: &str) -> Result<usize, HttpError> {
        let r = self.find(method, path)?;
        Ok(if r.kind.streaming() {
            0
        } else if r.kind == Kind::PhoneRaw {
            50 * 1024 * 1024
        } else {
            8 * 1024 * 1024
        })
    }

    /// Runs the request (`handle`), its body already read (and opened).
    pub fn handle(
        &self,
        app: &Arc<App>,
        req: &Request<'_>,
        raw: Vec<u8>,
    ) -> Result<Answer, HttpError> {
        let route = self.find(req.method, req.path)?;
        let m: Vec<String> = route
            .re
            .captures(req.path)
            .map(|c| {
                c.iter()
                    .skip(1)
                    .map(|g| g.map(|g| g.as_str().to_string()).unwrap_or_default())
                    .collect()
            })
            .unwrap_or_default();
        let streaming = route.kind.streaming();
        let mut body = Value::Object(serde_json::Map::new());
        if route.kind != Kind::PhoneRaw && !streaming && !raw.is_empty() {
            body = json::parse_body(&raw).map_err(|p| match p {
                json::BodyProblem::NotJson => HttpError::new(400, "json", "That isn't valid JSON."),
                json::BodyProblem::BadKey => HttpError::new(400, "json", "That has a name in it the server never takes (__proto__, constructor or prototype)."),
            })?;
        }
        if streaming && req.boxed {
            return Err(HttpError::new(
                400,
                "box",
                "Send big files without the encrypted link: they are checked by their sha256.",
            ));
        }
        let mut ctx = Ctx {
            app: Arc::clone(app),
            m,
            body,
            raw,
            query: req.query.clone(),
            ip: req.ip.clone(),
            boxed: req.boxed,
            dev: None,
        };
        if route.kind.phone() {
            let s = app.store()?;
            if s.house()?.is_none() {
                return Err(HttpError::new(
                    409,
                    "not-set-up",
                    "This server isn't set up yet.",
                ));
            }
            let mut sha = None;
            if streaming {
                let x = (req.headers)("x-content-sha256").unwrap_or_default();
                if !crate::is_sha256(&x) {
                    return Err(HttpError::new(
                        400,
                        "checksum",
                        "Send the file's sha256 in X-Content-SHA256.",
                    ));
                }
                sha = Some(x);
            }
            if req.require_box && !req.boxed && !streaming && route.kind != Kind::PhoneOut {
                return Err(HttpError::new(400, "box", NEED_BOX));
            }
            let auth = (req.headers)("authorization");
            let dev = app.auth.check(
                &s,
                &crate::auth::Signed {
                    authorization: auth.as_deref(),
                    method: req.method,
                    path: req.path_and_query,
                    body: &ctx.raw,
                    body_hash: sha.as_deref(),
                    box_header: req.box_header.as_deref(),
                    need_v2: route.v2,
                },
            )?;
            ctx.dev = Some(dev);
            // touching the device and app switches come with joining (step 3)
        } else if matches!(route.kind, Kind::Web | Kind::WebStream) {
            // the web page's sign-in comes with step 6
            return Err(HttpError::new(
                401,
                "signin",
                "Sign in with your name and passphrase (admins only).",
            ));
        }
        (route.handler)(&mut ctx)
    }
}

impl Default for Routes {
    fn default() -> Self {
        Routes::new()
    }
}

fn health(_: &mut Ctx) -> Result<Answer, HttpError> {
    Ok(Answer::Json(
        json!({ "ok": true, "version": crate::VERSION }),
    ))
}

/// The server's key for the encrypted link; phones check it against the fingerprint in the QR code.
fn box_key(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let signing = if c.app.auth.allow_v1 {
        json!([1, 2])
    } else {
        json!([2])
    };
    Ok(Answer::Json(json!({
        "serverId": s.server_id,
        "key": s.box_key.pub_b64u,
        "fingerprint": plenty_crypto::boxv1::fingerprint(&s.box_key.spki),
        "signing": signing,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_route_compiles() {
        let r = Routes::new();
        assert_eq!(r.0.len(), 2);
    }

    #[test]
    fn unknown_paths_are_404_and_known_ones_with_another_method_405() {
        let r = Routes::new();
        assert_eq!(
            r.find("GET", "/api/v1/nope").err().map(|e| e.status),
            Some(404)
        );
        assert_eq!(
            r.find("POST", "/api/v1/health").err().map(|e| e.status),
            Some(405)
        );
        assert!(
            r.find("GET", "/api/v1/health/").is_err(),
            "the whole path, as Node's ^…$"
        );
    }
}
