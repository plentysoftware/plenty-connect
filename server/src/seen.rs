//! Who saw what (0.36.0, F3): each person can see when someone else downloaded their things (an admin's download of
//! one kind, or of everyone's), from the activity log's `downloaded` lines of the last 90 days. Never what was in
//! it: only the kind, who, when and whether it had a password. `GET /api/v1/mine/seen`.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use plenty_crypto::atrest;
use serde_json::{json, Value};

/// How far back Who saw what goes (the activity log keeps 90 days).
const DAYS: i64 = 90;
/// What Who saw what can't see (0.36.0, PRIV-07; the same line is in SECURITY.md).
const LIMIT: &str =
    "Shows downloads made in Plenty, not someone opening the server's files directly.";

/// The downloads since a time, newest first.
const DOWNLOADS: &str =
    "SELECT ts, detail FROM log WHERE kind = 'downloaded' AND ts >= ? ORDER BY ts DESC, rowid DESC";

/// `GET /api/v1/mine/seen`: `{ seen: [{ at, kind, name, by, byName, everyone, password }], days }`, newest first.
pub fn mine(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let s = app.store()?;
    let oldest = app.clock.now() - DAYS * 86_400_000;
    let rows: Vec<(i64, Option<String>)> = {
        let mut st = s.db.prepare(DOWNLOADS)?;
        let r = st.query_map([oldest], |r| Ok((r.get(0)?, r.get(1)?)))?;
        r.collect::<rusqlite::Result<_>>()?
    };
    let mut seen = Vec::new();
    for (at, detail) in rows {
        let d = detail
            .map(|x| atrest::open_text(s.key(), &x, "log"))
            .and_then(|x| serde_json::from_str::<Value>(&x).ok())
            .unwrap_or(Value::Null);
        let person = crate::jsstr::js_string(d.get("person"));
        let by = crate::jsstr::js_string(d.get("by"));
        let everyone = person == "*";
        if (person != dev.person && !everyone) || by.is_empty() || by == dev.person {
            continue;
        }
        let kind = crate::jsstr::js_string(d.get("coll"));
        let name = crate::webpeople::COLLECTION_NAMES
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, v)| *v);
        let name = name.unwrap_or(if kind == "all" { "Everything" } else { "Data" });
        let by_name = s.person(&by)?.map(|p| p.name);
        let password = d.get("password") == Some(&Value::Bool(true));
        seen.push(json!({
            "at": at,
            "kind": kind,
            "name": name,
            "by": by,
            "byName": by_name,
            "everyone": everyone,
            "password": password,
        }));
    }
    // 0.36.0 (PRIV-07): what it can't see, in one line
    let out = json!({ "seen": seen, "days": DAYS, "limit": LIMIT });
    Ok(Answer::Json(out))
}
