//! The switching guide (0.36.2, X14, `switching-guide` in hello.features): "Switching from Google or Microsoft", a
//! step list that ticks itself as each part comes in. The words live in the app (and in `docs/switching.md`, which
//! the website's Q&A and the GitHub page use); the server says, for the person asking, how many of their own things
//! of each step's kinds it holds, so a step is ticked once something came in.
//!
//! Photos stay on the phone (only photos sent to family pass through the server), so that step is ticked on the
//! phone. Route (phones): `GET /api/v1/switching`.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use rusqlite::params;
use serde_json::{json, Value};

/// The steps, in order: (id, the kinds that tick it). An empty list: ticked on the phone.
pub const STEPS: [(&str, &[&str]); 5] = [
    ("contacts", &["contacts"]),
    ("calendar", &["calendars", "events"]),
    ("texts", &["messages", "calls"]),
    ("photos", &[]),
    ("notes", &["notes", "todo"]),
];

/// `GET /api/v1/switching`: `{ steps: [{ id, kinds, count, done }] }` for the person asking (`done`: null when the
/// phone ticks it).
pub fn get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    let mut steps = Vec::new();
    for (id, kinds) in STEPS {
        let mut count: i64 = 0;
        for k in kinds {
            let n: i64 = s.db.query_row(
                "SELECT COUNT(*) FROM records WHERE coll = ? AND owner = ? AND deleted = 0",
                params![k, dev.person],
                |r| r.get(0),
            )?;
            count += n;
        }
        let done = if kinds.is_empty() {
            Value::Null
        } else {
            Value::Bool(count > 0)
        };
        steps.push(json!({ "id": id, "kinds": kinds, "count": count, "done": done }));
    }
    Ok(Answer::Json(json!({ "steps": steps })))
}
