//! Each request, as the Node server wraps it (`server.mjs`): `/api/` over the encrypted link when the phone uses it
//! (the answer, refusals included, encrypted too), bodies read only up to the route's limit (413 `too-big`, not a
//! dropped connection), the same headers, and the web page's own files.

use crate::api::{Answer, Request};
use crate::app::App;
use crate::error::{server_error, HttpError};
use crate::json;

use http_body_util::BodyExt;
use hyper::body::Incoming;
use hyper::header::{HeaderName, HeaderValue};
use hyper::{Response, StatusCode};
use plenty_crypto::boxv1;
use plenty_crypto::keys::Key;
use serde_json::Value;
use std::net::SocketAddr;
use std::sync::Arc;

/// The headers on every answer (`server.mjs` `SECURITY`).
const SECURITY: [(&str, &str); 8] = [
    ("x-content-type-options", "nosniff"),
    ("referrer-policy", "no-referrer"),
    ("x-robots-tag", "noindex, nofollow"),
    ("x-frame-options", "DENY"),
    ("cross-origin-opener-policy", "same-origin"),
    ("cross-origin-resource-policy", "same-origin"),
    ("permissions-policy", "camera=(), microphone=(), geolocation=(), payment=(), usb=(), interest-cohort=()"),
    ("content-security-policy", "default-src 'self'; img-src 'self' data: blob:; style-src 'self'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"),
];

const BOX_WORDS: &str =
    "That request's encryption couldn't be read. Update the app, or join the server again.";

type Out = Response<crate::stream::Body>;

/// The most a calendar or contacts app may send at once (one event or contact, or a report).
const DAV_LIMIT: usize = 2 * 1024 * 1024;

/// The most a friend's server sends at once: one piece of a copy (4 MB, sealed).
const FRIEND_LIMIT: usize = 5 * 1024 * 1024;

fn plain_type() -> Vec<(&'static str, String)> {
    vec![("content-type", "text/plain; charset=utf-8".into())]
}

fn respond(status: u16, headers: Vec<(&'static str, String)>, body: Vec<u8>, https: bool) -> Out {
    let mut r = Response::new(crate::stream::full(body));
    *r.status_mut() = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let h = r.headers_mut();
    for (k, v) in SECURITY {
        h.insert(HeaderName::from_static(k), HeaderValue::from_static(v));
    }
    if https {
        h.insert(
            HeaderName::from_static("strict-transport-security"),
            HeaderValue::from_static("max-age=31536000"),
        );
    }
    for (k, v) in headers {
        if let Ok(v) = HeaderValue::from_str(&v) {
            h.insert(HeaderName::from_static(k), v);
        }
    }
    r
}

/// A JSON answer, encrypted with `box_key` when the request was (`send`).
fn send(
    status: u16,
    obj: &Value,
    extra: Vec<(&'static str, String)>,
    box_key: Option<&Key>,
    https: bool,
) -> Out {
    let mut body = json::stringify(obj).into_bytes();
    let mut headers = vec![
        (
            "content-type",
            "application/json; charset=utf-8".to_string(),
        ),
        ("cache-control", "no-store".to_string()),
    ];
    headers.extend(extra);
    if let Some(k) = box_key {
        match boxv1::seal(k, &body) {
            Ok(sealed) => body = sealed,
            // never sent unlocked: the answer becomes the server's plain 500, with nothing of what it held
            Err(e) => {
                crate::log::line(&format!("plenty-connect: couldn't lock an answer: {e}"));
                return send(500, &server_error().body(), Vec::new(), None, https);
            }
        }
        headers.push(("x-plenty-box", "v1".into()));
        headers.retain(|(n, _)| *n != "content-type");
        headers.insert(0, ("content-type", "application/octet-stream".into()));
    }
    headers.push(("content-length", body.len().to_string()));
    respond(status, headers, body, https)
}

fn refusal(e: &HttpError, box_key: Option<&Key>, https: bool) -> Out {
    let extra = if e.code == "too-big" {
        vec![("connection", "close".to_string())]
    } else {
        vec![]
    };
    send(e.status, &e.body(), extra, box_key, https)
}

/// Reads a body up to `limit` bytes; over it, Node's 413 `too-big`. What's still coming is read and thrown away
/// first, up to 64 MB more, so the phone gets the answer instead of a dropped connection (`readBody`'s `tooBig`).
async fn read_body(
    mut body: Incoming,
    declared: Option<usize>,
    limit: usize,
) -> Result<Vec<u8>, HttpError> {
    let too_big = || HttpError::new(413, "too-big", "That is too big to send in one go.");
    let mut over = declared.is_some_and(|d| d > limit);
    let mut size: usize = 0;
    let mut out = Vec::new();
    loop {
        match body.frame().await {
            None => break,
            Some(Err(_)) if over => return Err(too_big()),
            Some(Err(_)) => {
                return Err(HttpError::new(
                    400,
                    "body",
                    "The request didn't arrive whole.",
                ))
            }
            Some(Ok(f)) => {
                let Ok(d) = f.into_data() else { continue };
                size += d.len();
                if over {
                    if size > limit + 64 * 1024 * 1024 {
                        return Err(too_big());
                    }
                    continue;
                }
                if size > limit {
                    over = true;
                    out = Vec::new();
                    continue;
                }
                out.extend_from_slice(&d);
            }
        }
    }
    if over {
        return Err(too_big());
    }
    Ok(out)
}

/// One request.
pub async fn serve(
    holder: Arc<crate::fixtures::Holder>,
    req: hyper::Request<Incoming>,
    peer: SocketAddr,
) -> Result<Out, std::convert::Infallible> {
    let (parts, body) = req.into_parts();
    let Some(app) = holder.app() else {
        return Ok(send(500, &server_error().body(), vec![], None, false));
    };
    let header = |name: &str| {
        parts
            .headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    let https = header("x-forwarded-proto").is_some_and(|p| p.eq_ignore_ascii_case("https"));
    let path = parts.uri.path().to_string();
    let path_and_query = parts
        .uri
        .path_and_query()
        .map(|p| p.as_str().to_string())
        .unwrap_or_else(|| path.clone());
    let method = parts.method.as_str().to_string();

    if path.starts_with("/__test/") {
        if let Some(out) =
            crate::fixtures::handle(&holder, &method, &path, parts.uri.query(), body).await
        {
            return Ok(out);
        }
        // (a real server has no fixtures: it carries on and answers as for any other path)
        return Ok(page(&app, &method, &path, https));
    }
    // Restock's phones (their own protocol, at this same address)
    if crate::restock::is_path(&path) {
        let direct = peer
            .ip()
            .to_string()
            .trim_start_matches("::ffff:")
            .to_string();
        return Ok(crate::restock::serve(app, parts, body, direct).await);
    }
    // 0.36.2 (K2): CalDAV and CardDAV for other apps (off unless an admin turns it on); 0.36.3 (K3): the calls
    // between friends' servers (raw pieces of a copy, signed with the pairing's secret)
    let friend = crate::friend::is_path(&path);
    if friend || crate::dav::is_path(&path) {
        let direct = peer
            .ip()
            .to_string()
            .trim_start_matches("::ffff:")
            .to_string();
        let headers: Vec<(String, String)> = parts
            .headers
            .iter()
            .filter_map(|(k, v)| {
                v.to_str()
                    .ok()
                    .map(|v| (k.as_str().to_string(), v.to_string()))
            })
            .collect();
        let declared = header("content-length").and_then(|v| v.parse().ok());
        let limit = if friend { FRIEND_LIMIT } else { DAV_LIMIT };
        let raw = match read_body(body, declared, limit).await {
            Ok(r) => r,
            Err(e) => {
                return Ok(respond(
                    e.status,
                    plain_type(),
                    e.message.into_bytes(),
                    https,
                ))
            }
        };
        let app2 = Arc::clone(&app);
        let (m2, p2, pq2) = (method.clone(), path.clone(), path_and_query.clone());
        let reply = tokio::task::spawn_blocking(move || {
            let r = Request {
                method: &m2,
                path: &p2,
                path_and_query: &pq2,
                query: Vec::new(),
                headers: headers.clone(),
                direct,
                boxed: false,
                box_header: None,
            };
            let asked = crate::dav::Asked {
                method: &m2,
                path: &p2,
                headers: &headers,
                body: &raw,
                https,
            };
            if friend {
                crate::friend::serve(&app2, &r, &asked)
            } else {
                crate::dav::serve(&app2, &r, &asked)
            }
        })
        .await;
        return Ok(match reply {
            Ok(r) => respond(r.status, r.headers, r.body, https),
            Err(_) => respond(500, plain_type(), Vec::new(), https),
        });
    }
    if path.starts_with("/api/") {
        // an encrypted request: open the body, and encrypt the answer
        let (keys, box_header) = match boxv1::parse_box_header(header("x-plenty-box").as_deref()) {
            Ok(None) => (None, None),
            Ok(Some(phone_key)) => match app
                .store()
                .map(|s| boxv1::server_keys(&s.box_key.secret, &s.box_key.spki, &phone_key))
            {
                Ok(Ok(k)) => (Some(k), Some(format!("v1 {phone_key}"))),
                _ => {
                    return Ok(send(
                        400,
                        &serde_json::json!({ "error": "box", "message": BOX_WORDS }),
                        vec![],
                        None,
                        https,
                    ))
                }
            },
            Err(_) => {
                return Ok(send(
                    400,
                    &serde_json::json!({ "error": "box", "message": BOX_WORDS }),
                    vec![],
                    None,
                    https,
                ))
            }
        };
        let answer_key = keys.as_ref().map(|k| k.answer.clone());
        let query: Vec<(String, String)> = parts.uri.query().map(url_pairs).unwrap_or_default();
        let direct = peer
            .ip()
            .to_string()
            .trim_start_matches("::ffff:")
            .to_string();
        let headers: Vec<(String, String)> = parts
            .headers
            .iter()
            .filter_map(|(k, v)| {
                v.to_str()
                    .ok()
                    .map(|v| (k.as_str().to_string(), v.to_string()))
            })
            .fold(Vec::new(), |mut acc: Vec<(String, String)>, (k, v)| {
                // repeated headers are joined as Node joins them
                match acc.iter_mut().find(|(n, _)| *n == k) {
                    Some((_, old)) => {
                        old.push_str(if k == "cookie" { "; " } else { ", " });
                        old.push_str(&v);
                    }
                    None => acc.push((k, v)),
                }
                acc
            });
        let (result, set) = match async {
            let limit = app.routes.body_limit(&method, &path)?;
            let declared = header("content-length").and_then(|v| v.parse().ok());
            let mut stream = None;
            let mut raw = if limit == 0 {
                // a big body the route reads as it comes (streaming routes)
                stream = Some(crate::stream::BodyIn::pump(body));
                Vec::new()
            } else {
                read_body(
                    body,
                    declared,
                    if keys.is_some() { limit + 28 } else { limit },
                )
                .await?
            };
            if let (Some(k), false) = (&keys, raw.is_empty()) {
                raw = boxv1::open(&k.request, &raw)
                    .map_err(|_| HttpError::new(400, "box", BOX_WORDS))?;
            }
            Ok::<_, HttpError>((raw, stream))
        }
        .await
        {
            Err(e) => (Err(e), Vec::new()),
            Ok((raw, stream)) => {
                // each route's work (the database, files, requests to the world) runs on the blocking pool
                let app2 = Arc::clone(&app);
                let (m2, p2, pq2) = (method.clone(), path.clone(), path_and_query.clone());
                let boxed = keys.is_some();
                tokio::task::spawn_blocking(move || {
                    let r = Request {
                        method: &m2,
                        path: &p2,
                        path_and_query: &pq2,
                        query,
                        headers,
                        direct,
                        boxed,
                        box_header,
                    };
                    app2.routes.handle(&app2, r, raw, stream)
                })
                .await
                .unwrap_or_else(|_| (Err(server_error()), Vec::new()))
            }
        };
        return Ok(match result {
            // a route that answers nothing says ok (`out ?? { ok: true }`)
            Ok(Answer::Json(Value::Null)) => send(
                200,
                &serde_json::json!({ "ok": true }),
                set,
                answer_key.as_ref(),
                https,
            ),
            Ok(Answer::Json(v)) => send(200, &v, set, answer_key.as_ref(), https),
            // Plenty Refuel's lists: nothing to send, the phone's copy is current (the ETag is in `set`)
            Ok(Answer::NotModified) => respond(304, set, Vec::new(), https),
            // a file sent as it is, never boxed (it's checked by its sha256)
            Ok(Answer::Stream {
                path: file,
                len,
                headers: mut hs,
                remove,
            }) => match tokio::fs::File::open(&file).await {
                Ok(f) => {
                    // a file made for this answer goes now (it stays readable while it's open)
                    if remove {
                        let _ = std::fs::remove_file(&file);
                    }
                    hs.extend(set);
                    hs.push(("content-length", len.to_string()));
                    let mut r = respond(200, hs, Vec::new(), https);
                    *r.body_mut() = crate::stream::FileBody::body(f, len);
                    r
                }
                Err(_) => refusal(&server_error(), answer_key.as_ref(), https),
            },
            // a piece of a file (country maps: MapLibre reads them by range)
            Ok(Answer::Range {
                path: file,
                start,
                len,
                total,
                headers: mut hs,
            }) => match tokio::fs::File::open(&file).await {
                Ok(mut f) => {
                    use tokio::io::AsyncSeekExt;
                    if f.seek(std::io::SeekFrom::Start(start)).await.is_err() {
                        return Ok(refusal(&server_error(), answer_key.as_ref(), https));
                    }
                    hs.extend(set);
                    hs.push(("content-length", len.to_string()));
                    hs.push((
                        "content-range",
                        format!("bytes {start}-{}/{total}", start + len.saturating_sub(1)),
                    ));
                    let mut r = respond(206, hs, Vec::new(), https);
                    *r.body_mut() = crate::stream::FileBody::body(f, len);
                    r
                }
                Err(_) => refusal(&server_error(), answer_key.as_ref(), https),
            },
            Ok(Answer::File {
                bytes,
                content_type,
                name,
            }) => {
                let (body, ty) = match &answer_key {
                    Some(k) => match boxv1::seal(k, &bytes) {
                        Ok(sealed) => (sealed, "application/octet-stream".to_string()),
                        // never sent unlocked: the server's plain 500 instead
                        Err(e) => {
                            crate::log::line(&format!(
                                "plenty-connect: couldn't lock a file answer: {e}"
                            ));
                            return Ok(send(500, &server_error().body(), Vec::new(), None, https));
                        }
                    },
                    None => (bytes, content_type),
                };
                let mut h = vec![
                    ("content-type", ty),
                    ("content-length", body.len().to_string()),
                    ("cache-control", "no-store".to_string()),
                ];
                if answer_key.is_some() {
                    h.push(("x-plenty-box", "v1".into()));
                }
                if let Some(n) = name {
                    let safe: String = n
                        .chars()
                        .map(|c| {
                            if c.is_ascii_alphanumeric() || "._-".contains(c) {
                                c
                            } else {
                                '_'
                            }
                        })
                        .collect();
                    h.push((
                        "content-disposition",
                        format!("attachment; filename=\"{safe}\""),
                    ));
                }
                respond(200, h, body, https)
            }
            Err(e) => refusal(&e, answer_key.as_ref(), https),
        });
    }
    Ok(page(&app, &method, &path, https))
}

/// `a=1&b=x%20y` as URLSearchParams reads it.
fn url_pairs(q: &str) -> Vec<(String, String)> {
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (decode(k), decode(v))
        })
        .collect()
}

/// Percent-decoding with `+` as a space (URLSearchParams); bytes that aren't UTF-8 become U+FFFD.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b.get(i) {
            Some(b'+') => out.push(b' '),
            Some(b'%') => match (
                b.get(i + 1).and_then(|c| (*c as char).to_digit(16)),
                b.get(i + 2).and_then(|c| (*c as char).to_digit(16)),
            ) {
                (Some(h), Some(l)) => {
                    out.push((h * 16 + l) as u8);
                    i += 2;
                }
                _ => out.push(b'%'),
            },
            Some(c) => out.push(*c),
            None => {}
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The web page: files from `public/`, and index.html for everything else.
fn page(app: &App, method: &str, path: &str, https: bool) -> Out {
    if method != "GET" && method != "HEAD" {
        return send(
            405,
            &serde_json::json!({ "error": "method", "message": "Not allowed." }),
            vec![],
            None,
            https,
        );
    }
    let Some(decoded) = percent_decode_strict(path) else {
        return send(
            400,
            &serde_json::json!({ "error": "bad-url", "message": "That address isn't valid." }),
            vec![],
            None,
            https,
        );
    };
    let public = &app.public;
    let wanted = if decoded == "/link" || decoded == "/link/" {
        "/link.html".to_string()
    } else {
        decoded
    };
    let mut file = safe_join(public, &wanted);
    if !file.as_ref().is_some_and(|f| f.is_file()) {
        file = Some(public.join("index.html"));
    }
    let Some(file) = file.filter(|f| f.is_file()) else {
        return send(
            404,
            &serde_json::json!({ "error": "not-found", "message": "Nothing here." }),
            vec![],
            None,
            https,
        );
    };
    let Ok(mut body) = std::fs::read(&file) else {
        return send(500, &server_error().body(), vec![], None, https);
    };
    let ext = file
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    let version = crate::VERSION;
    if ext == ".html" {
        let text = String::from_utf8_lossy(&body).into_owned();
        body = crate::page_versions(&text, version).into_bytes();
    }
    if file == public.join("app.js") {
        let text = String::from_utf8_lossy(&body).into_owned();
        body = text
            .replace("'./qr.js'", &format!("'./qr.js?v={version}'"))
            .replace("'./restock.js'", &format!("'./restock.js?v={version}'"))
            .into_bytes();
    }
    let ty = match ext.as_str() {
        ".html" => "text/html; charset=utf-8",
        ".js" | ".mjs" => "text/javascript; charset=utf-8",
        ".css" => "text/css; charset=utf-8",
        ".svg" => "image/svg+xml",
        ".png" => "image/png",
        ".json" => "application/json",
        ".webmanifest" => "application/manifest+json",
        ".woff2" => "font/woff2",
        _ => "application/octet-stream",
    };
    let cache = if ext == ".html" {
        "no-cache"
    } else {
        "public, max-age=3600"
    };
    let len = body.len();
    respond(
        200,
        vec![
            ("content-type", ty.into()),
            ("content-length", len.to_string()),
            ("cache-control", cache.into()),
        ],
        if method == "HEAD" { Vec::new() } else { body },
        https,
    )
}

/// `decodeURIComponent`: `None` where it would throw (a bad `%` or bytes that aren't UTF-8).
pub fn percent_decode_strict(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let c = *b.get(i)?;
        if c == b'%' {
            let h = (*b.get(i + 1)? as char).to_digit(16)?;
            let l = (*b.get(i + 2)? as char).to_digit(16)?;
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(c);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// `public/` + the path, never outside it (`normalize` then the `startsWith(PUBLIC + '/')` check).
fn safe_join(public: &std::path::Path, path: &str) -> Option<std::path::PathBuf> {
    let mut parts: Vec<&str> = Vec::new();
    for p in path.split(['/', '\\']) {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            x => parts.push(x),
        }
    }
    if parts.is_empty() {
        return None;
    }
    Some(
        parts
            .iter()
            .fold(public.to_path_buf(), |acc, p| acc.join(p)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_decode_as_url_search_params() {
        assert_eq!(
            url_pairs("c=notes,todo&since=0&x=a+b%2Fc&e"),
            vec![
                ("c".into(), "notes,todo".into()),
                ("since".into(), "0".into()),
                ("x".into(), "a b/c".into()),
                ("e".into(), String::new())
            ]
        );
        assert_eq!(percent_decode_strict("/a%2"), None);
        assert_eq!(
            percent_decode_strict("/caf%C3%A9").as_deref(),
            Some("/café")
        );
    }

    #[test]
    fn the_web_page_never_reaches_outside_public() {
        let p = std::path::Path::new("/srv/public");
        assert_eq!(
            safe_join(p, "/../../etc/passwd"),
            Some(p.join("etc").join("passwd"))
        );
        assert_eq!(safe_join(p, "/"), None);
    }
}
