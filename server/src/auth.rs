//! Who is asking (`src/auth.mjs`): a phone's signed request, version 2 (covering the box header) or version 1 (apps
//! from before 0.20.0, until they're updated), the 10-minute clock rule and nonces kept on disk.

use crate::error::HttpError;
use crate::store::{Device, Store};
use plenty_crypto::encoding::{b64u, unb64u};
use plenty_crypto::signing::verify;
use regex::Regex;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

const SKEW_MS: i64 = 10 * 60 * 1000;
static DEVICE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^dev_[A-Za-z0-9_-]{12}$").ok());
static T: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"^\d{10,16}$").ok());
static N: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{16,48}$").ok());

/// What a guest's phone hears once their time is over (0.36.2, K14).
const GUEST_ENDED: &str = "Your time as a guest on this server is over.";

fn matches(re: &LazyLock<Option<Regex>>, s: &str) -> bool {
    re.as_ref().is_some_and(|r| r.is_match(s))
}

/// The Authorization header's fields (`parseAuthorization`): `PlentyConnect1 d=…, t=…, n=…, s=…, v=2`.
pub fn parse_authorization(h: &str) -> Option<HashMap<String, String>> {
    let h = h.trim();
    let rest = h.strip_prefix("PlentyConnect1")?;
    if !rest.starts_with(|c: char| c.is_whitespace()) {
        return None;
    }
    let rest = rest.trim_start();
    if rest.is_empty() {
        return None;
    }
    let mut f = HashMap::new();
    for part in rest.split(',') {
        if let Some(i) = part.find('=') {
            if i > 0 {
                f.insert(
                    part[..i].trim().to_string(),
                    part[i + 1..].trim().to_string(),
                );
            }
        }
    }
    Some(f)
}

/// base64url(sha256(body)), or the X-Content-SHA256 a big upload signs instead.
fn hash_line(body: &[u8], body_hash: Option<&str>) -> String {
    body_hash.map_or_else(
        || b64u(&plenty_crypto::encoding::sha256(body)),
        str::to_string,
    )
}

/// Version 1's signing string.
pub fn signing_string(
    method: &str,
    path: &str,
    t: &str,
    n: &str,
    body: &[u8],
    body_hash: Option<&str>,
) -> String {
    format!(
        "plenty-connect-v1\n{}\n{path}\n{t}\n{n}\n{}",
        method.to_uppercase(),
        hash_line(body, body_hash)
    )
}

/// Version 2's: version 1's lines with "v2", and the X-Plenty-Box header as sent (trimmed), or "-".
pub fn signing_string_v2(
    method: &str,
    path: &str,
    t: &str,
    n: &str,
    body: &[u8],
    body_hash: Option<&str>,
    box_header: Option<&str>,
) -> String {
    let b = box_header
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("-");
    format!(
        "plenty-connect-v2\n{}\n{path}\n{t}\n{n}\n{}\n{b}",
        method.to_uppercase(),
        hash_line(body, body_hash)
    )
}

/// Checks phones' requests. Nonces seen are kept in memory and on disk.
#[derive(Default)]
pub struct PhoneAuth {
    seen: Mutex<HashMap<String, i64>>,
    /// When each removed or replaced phone's refusal was last written in the activity log (at most once an hour).
    refused: Mutex<HashMap<String, i64>>,
    /// PLENTY_ALLOW_OLD_SIGNATURES (on by default).
    pub allow_v1: bool,
}

/// A phone id this server has never had (moved, or put back from an older backup).
pub const UNKNOWN_PHONE: &str = "This server doesn't recognise this phone. If the server was moved or put back from an older backup, join it again.";

/// One request to check.
pub struct Signed<'a> {
    /// The Authorization header.
    pub authorization: Option<&'a str>,
    /// The method.
    pub method: &'a str,
    /// The path with its query, as sent.
    pub path: &'a str,
    /// The body as it came (opened, when boxed).
    pub body: &'a [u8],
    /// For streamed uploads: the X-Content-SHA256 signed instead of the body.
    pub body_hash: Option<&'a str>,
    /// The X-Plenty-Box header as sent, if any.
    pub box_header: Option<&'a str>,
    /// A route only version 2 may use.
    pub need_v2: bool,
}

impl PhoneAuth {
    /// A checker; `allow_v1` from PLENTY_ALLOW_OLD_SIGNATURES.
    pub fn new(allow_v1: bool) -> PhoneAuth {
        PhoneAuth {
            seen: Mutex::new(HashMap::new()),
            refused: Mutex::new(HashMap::new()),
            allow_v1,
        }
    }

    /// The phone, or the refusal the Node server gives (`makePhoneAuth` `check`).
    pub fn check(&self, s: &Store, r: &Signed<'_>) -> Result<Device, HttpError> {
        let f = r
            .authorization
            .and_then(parse_authorization)
            .ok_or_else(|| {
                HttpError::new(
                    401,
                    "auth",
                    "This needs a phone that has joined the server.",
                )
            })?;
        let get = |k: &str| f.get(k).map(String::as_str).unwrap_or("");
        let bad = || HttpError::new(401, "auth", "That request isn't signed properly.");
        if !matches(&DEVICE, get("d"))
            || !matches(&T, get("t"))
            || !matches(&N, get("n"))
            || get("s").is_empty()
            || f.get("v").is_some_and(|v| v != "2")
        {
            return Err(bad());
        }
        let v2 = f.get("v").is_some_and(|v| v == "2");
        let t: i64 = get("t").parse().map_err(|_| bad())?;
        let now = s.clock.now();
        if (now - t).abs() > SKEW_MS {
            return Err(HttpError::new(
                401,
                "clock",
                "This phone's clock is more than 10 minutes out. Check its date and time.",
            ));
        }
        // 0.35.0 (SYNC-13): a phone this server never had is told so in its own words, and only a request signed by
        // the phone's own key ever hears "removed" or "replaced"
        let Some(d) = s.device(get("d"))? else {
            return Err(HttpError::new(401, "auth", UNKNOWN_PHONE));
        };
        if !v2 {
            if !self.allow_v1 || r.need_v2 {
                return Err(HttpError::new(
                    426,
                    "update-app",
                    "Update the app: this server needs Plenty apps 0.20.0 or newer for that.",
                ));
            }
            if d.sig.is_some_and(|x| x >= 2) {
                return Err(HttpError::new(
                    401,
                    "auth",
                    "That request isn't signed the way this phone signs, so it was refused.",
                ));
            }
        }
        let text = if v2 {
            signing_string_v2(
                r.method,
                r.path,
                get("t"),
                get("n"),
                r.body,
                r.body_hash,
                r.box_header,
            )
        } else {
            signing_string(r.method, r.path, get("t"), get("n"), r.body, r.body_hash)
        };
        let ok = match (unb64u(&d.pub_key), unb64u(get("s"))) {
            (Ok(spki), Ok(sig)) => verify(&spki, text.as_bytes(), &sig),
            _ => false,
        };
        if !ok {
            return Err(bad());
        }
        let replaced = d.replaced_by.as_deref().is_some_and(|x| !x.is_empty());
        if replaced || d.removed.is_some_and(|x| x != 0) {
            self.note_refused(s, &d, now, if replaced { "replaced" } else { "removed" });
            if replaced {
                return Err(HttpError::new(401, "replaced", "A newer copy of this app on this phone took over from this one. Use the newer one, or join this one again."));
            }
            return Err(HttpError::new(
                401,
                "removed",
                "This phone was removed from the server. Join it again to keep syncing.",
            ));
        }
        // 0.36.2 (K14): a guest whose time is over is refused everything, wherever something still names them
        if crate::guests::ended(s, &d.person, now)? {
            self.note_refused(s, &d, now, "guest-ended");
            return Err(HttpError::new(401, "guest-ended", GUEST_ENDED));
        }
        let nk = format!("{}:{}", d.id, get("n"));
        let expires = t + SKEW_MS * 2;
        {
            let mut seen = self.seen.lock().map_err(|_| crate::error::server_error())?;
            seen.retain(|_, v| *v >= now);
            if seen.contains_key(&nk) || !s.use_nonce(&nk, expires)? {
                return Err(HttpError::new(
                    401,
                    "replay",
                    "That request was already used.",
                ));
            }
            seen.insert(nk, expires);
        }
        if v2 && !d.sig.is_some_and(|x| x >= 2) {
            s.set_signature_version(&d.id, 2)?;
            return Ok(Device { sig: Some(2), ..d });
        }
        Ok(d)
    }
}

impl PhoneAuth {
    /// A correctly signed request from a removed or replaced phone, in the activity log (`refused-removed`), at most
    /// once an hour per phone: which app on which phone still thinks it's joined can then be read from the log.
    fn note_refused(&self, s: &Store, d: &Device, now: i64, why: &str) {
        let Ok(mut seen) = self.refused.lock() else {
            return;
        };
        if seen.get(&d.id).is_some_and(|at| now - at < 60 * 60 * 1000) {
            return;
        }
        seen.retain(|_, at| now - *at < 60 * 60 * 1000);
        seen.insert(d.id.clone(), now);
        let detail =
            serde_json::json!({ "device": d.id, "app": d.app, "person": d.person, "why": why });
        if s.note_shared("refused-removed", &detail).is_err() {
            crate::log::line("plenty-connect: couldn't write a refused phone in the activity log");
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn the_header_is_read_as_the_node_server_reads_it() {
        let f = parse_authorization("  PlentyConnect1 d=dev_x, t=1, n=abc, s=sig==, v=2 ").unwrap();
        assert_eq!(f["d"], "dev_x");
        assert_eq!(f["s"], "sig==");
        assert_eq!(f["v"], "2");
        assert!(parse_authorization("Bearer x").is_none());
        assert!(parse_authorization("PlentyConnect1").is_none());
    }

    #[test]
    fn signing_strings_as_auth_mjs_writes_them() {
        assert_eq!(
            signing_string_v2("get", "/api/v1/hello", "1", "n", b"", None, None),
            "plenty-connect-v2\nGET\n/api/v1/hello\n1\nn\n47DEQpj8HBSa-_TImW-5JCeuQeRkm5NMpJWZG3hSuFU\n-"
        );
        assert!(signing_string("POST", "/p", "1", "n", b"", Some("H")).ends_with("\nH"));
    }
}
