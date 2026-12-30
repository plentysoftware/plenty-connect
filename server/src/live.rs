//! The family live channel (0.32.0, `live` in hello.features; Little Joey, Plenty Find later): `POST /api/v1/live`,
//! a long poll through the same signed, sealed request as every call. `{ since, c: [collections] }` is answered as
//! soon as something this person can see changes in those collections (or after about 25 seconds with nothing,
//! `PLENTY_LIVE_HOLD_MS`), with `{ changed: [collections], nudges: [{ id, data }], cursor }`: which collections
//! changed, any Need a hand? calls for them (Little Joey's `nudge` records to or from them) and where to carry on
//! from. One waiting poll per phone: a new one answers the old one at once. A phone that listens for household
//! messages (0.36.1, [`crate::messages`]) also hears `messages` here, at once, when one waits for it.
//!
//! Every record written ([`crate::records`]' `put_record`) calls [`heard`]; a waiting poll then looks again, after
//! the write's request lets go of the store. Each poll waits on its own thread of the blocking pool.

use crate::api::{Answer, Ctx};
use crate::error::{server_error, HttpError};
use crate::join::COLLECTIONS;
use crate::store::Store;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Condvar, LazyLock, Mutex};
use std::time::{Duration, Instant};

/// How long a quiet poll is held, unless `PLENTY_LIVE_HOLD_MS` says (the tests make it short).
const HOLD_MS: f64 = 25_000.0;
/// The most collections one poll may ask about.
const MAX_COLLS: usize = 20;

#[derive(Default)]
struct State {
    /// Bumped by every write.
    tick: u64,
    /// Each phone's newest poll (a newer one answers the older at once).
    polls: HashMap<String, u64>,
    /// The next poll's number.
    next: u64,
    /// The server is stopping: every poll answers now.
    stopping: bool,
}

static LIVE: LazyLock<(Mutex<State>, Condvar)> =
    LazyLock::new(|| (Mutex::new(State::default()), Condvar::new()));

/// Something was written: every waiting poll looks again.
pub fn heard() {
    let (m, cv) = &*LIVE;
    if let Ok(mut st) = m.lock() {
        st.tick = st.tick.wrapping_add(1);
    }
    cv.notify_all();
}

/// The server is stopping (SIGTERM): every waiting poll answers now, so nothing holds the stop up.
pub fn stop() {
    let (m, cv) = &*LIVE;
    if let Ok(mut st) = m.lock() {
        st.stopping = true;
    }
    cv.notify_all();
}

fn tick() -> u64 {
    LIVE.0.lock().map(|s| s.tick).unwrap_or(0)
}

/// What's new for this person since `since` (`liveNews`).
fn news(s: &Store, person: &str, colls: &[String], since: i64) -> Result<Value, HttpError> {
    let out = s.changes(person, colls, since, 200)?;
    let list = out
        .get("changes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut changed: Vec<String> = Vec::new();
    for ch in &list {
        if let Some(c) = ch.get("c").and_then(Value::as_str) {
            if !changed.iter().any(|x| x == c) {
                changed.push(c.to_string());
            }
        }
    }
    let nudges: Vec<Value> = list
        .iter()
        .filter(|ch| {
            let d = ch.get("data").unwrap_or(&Value::Null);
            ch.get("c").and_then(Value::as_str) == Some(crate::logonly::COLL)
                && d.get("kind").and_then(Value::as_str) == Some("nudge")
                && (d.get("from").and_then(Value::as_str) == Some(person)
                    || d.get("to")
                        .and_then(Value::as_array)
                        .is_some_and(|to| to.iter().any(|t| t.as_str() == Some(person))))
        })
        .map(|ch| json!({ "id": ch.get("id").cloned().unwrap_or(Value::Null), "data": ch.get("data").cloned().unwrap_or(Value::Null) }))
        .collect();
    // Plenty Find: someone opened this person (live mode), until a time
    let now = s.clock.now();
    let mut nudges = nudges;
    nudges.extend(
        list.iter()
            .filter(|ch| crate::find::watches_for(ch, person, now))
            .map(|ch| json!({ "id": ch.get("id").cloned().unwrap_or(Value::Null), "data": ch.get("data").cloned().unwrap_or(Value::Null) })),
    );
    let until = out.get("until").and_then(Value::as_i64).unwrap_or(since);
    let more = out.get("more") == Some(&Value::Bool(true));
    let cursor = if more { until } else { until.max(s.rev()?) };
    Ok(json!({ "changed": changed, "nudges": nudges, "cursor": cursor }))
}

fn changed_any(v: &Value) -> bool {
    v.get("changed")
        .and_then(Value::as_array)
        .is_some_and(|a| !a.is_empty())
}

/// `POST /api/v1/live`.
pub fn poll(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let mut colls: Vec<String> = Vec::new();
    if let Some(list) = c.body.get("c").and_then(Value::as_array) {
        for x in list {
            if let Some(x) = x.as_str().filter(|x| COLLECTIONS.contains(x)) {
                if !colls.iter().any(|y| y == x) {
                    colls.push(x.to_string());
                }
            }
        }
    }
    colls.truncate(MAX_COLLS);
    if colls.is_empty() {
        return Err(HttpError::new(
            400,
            "collections",
            "Ask for at least one known collection.",
        ));
    }
    let since = match c.body.get("since") {
        None | Some(Value::Null) => Some(0.0),
        Some(v) => Some(crate::jsstr::js_number(v)),
    }
    .filter(|f| f.is_finite() && f.fract() == 0.0 && *f >= 0.0);
    let Some(since) = since else {
        return Err(HttpError::new(
            400,
            "since",
            "since must be a whole number.",
        ));
    };
    #[allow(clippy::cast_possible_truncation)]
    let since = since as i64;
    let hold = app
        .env
        .number("PLENTY_LIVE_HOLD_MS", HOLD_MS)
        .filter(|n| n.is_finite() && *n > 0.0)
        .unwrap_or(HOLD_MS)
        .max(50.0);
    let mut seen = {
        let s = app.store()?;
        s.touch_device(&dev.id, None, None, None, Some(app.clock.now()), None)?;
        // read under the store's lock: a write after this bumps the tick
        let t = tick();
        let mut first = news(&s, &dev.person, &colls, since)?;
        crate::messages::on_live(&s, &dev.person, &dev.id, &mut first)?;
        if changed_any(&first) || crate::messages::any(&first) {
            return Ok(Answer::Json(first));
        }
        t
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let until = Instant::now() + Duration::from_millis(hold as u64);
    let (m, cv) = &*LIVE;
    let me = {
        let mut st = m.lock().map_err(|_| server_error())?;
        st.next += 1;
        let n = st.next;
        st.polls.insert(dev.id.clone(), n);
        n
    };
    // an older poll from this phone answers now
    cv.notify_all();
    loop {
        let mut st = m.lock().map_err(|_| server_error())?;
        loop {
            let now = Instant::now();
            if st.stopping || st.polls.get(&dev.id) != Some(&me) || now >= until {
                break;
            }
            if st.tick != seen {
                break;
            }
            st = cv
                .wait_timeout(st, until - now)
                .map_err(|_| server_error())?
                .0;
        }
        let done = st.stopping || st.polls.get(&dev.id) != Some(&me) || Instant::now() >= until;
        if done && st.polls.get(&dev.id) == Some(&me) {
            st.polls.remove(&dev.id);
        }
        drop(st);
        let s = app.store()?;
        seen = tick();
        let mut out = news(&s, &dev.person, &colls, since)?;
        crate::messages::on_live(&s, &dev.person, &dev.id, &mut out)?;
        if done || changed_any(&out) || crate::messages::any(&out) {
            if !done {
                if let Ok(mut st) = m.lock() {
                    if st.polls.get(&dev.id) == Some(&me) {
                        st.polls.remove(&dev.id);
                    }
                }
            }
            return Ok(Answer::Json(out));
        }
    }
}
