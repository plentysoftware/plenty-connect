//! The admin's letter (0.36.2, K18, `admin-letter` in hello.features): a short summary of the server for admins,
//! read in the Plenty Connect app. **Off** by default, and silent until an admin turns it on (Declan's redesign
//! feedback 12): nothing is made, kept or sent before then. How often is chosen: every week, month or 3 months. Each
//! letter covers the whole period before (the week from Monday, the calendar month or quarter, in UTC): who joined,
//! the night's backups, updates, room on the disk, web sign-ins and deletes held by the brake. The last 12 are kept.
//!
//! Kept in `meta` as `admin-letter` (the choice, and since when it's on) and `admin-letters` (the letters), so the
//! data folder's shape doesn't change. Routes (admins): `GET` and `PUT /api/v1/web/letter`.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::Store;
use rusqlite::params;
use serde_json::{json, Value};

const DAY: i64 = 86_400_000;
const KEY: &str = "admin-letter";
const LETTERS: &str = "admin-letters";
/// How many letters are kept.
const KEEP: usize = 12;
/// How often, in the order the app offers them.
pub const EVERY: [&str; 3] = ["week", "month", "quarter"];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const BAD_ON: &str = "Send on: true or on: false.";
const BAD_EVERY: &str = "Choose week, month or quarter.";

/// Days since 1970-01-01 of a calendar day (proleptic Gregorian).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The calendar day of days since 1970-01-01: (year, month 1–12, day).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// When the period that `now` is in began (UTC).
fn period_start(every: &str, now: i64) -> i64 {
    let days = now.div_euclid(DAY);
    let (y, m, _) = civil_from_days(days);
    match every {
        // 1 Jan 1970 was a Thursday: Monday is 3 days before
        "week" => (days - (days + 3).rem_euclid(7)) * DAY,
        "quarter" => days_from_civil(y, (m - 1) / 3 * 3 + 1, 1) * DAY,
        _ => days_from_civil(y, m, 1) * DAY,
    }
}

fn month_name(m: i64) -> &'static str {
    usize::try_from(m - 1)
        .ok()
        .and_then(|i| MONTHS.get(i))
        .copied()
        .unwrap_or("")
}

/// A letter's title: "December 2026", "Week of 21 December 2026", "October to December 2026".
fn title(every: &str, from: i64) -> String {
    let (y, m, d) = civil_from_days(from.div_euclid(DAY));
    match every {
        "week" => format!("Week of {d} {} {y}", month_name(m)),
        "quarter" => format!("{} to {} {y}", month_name(m), month_name(m + 2)),
        _ => format!("{} {y}", month_name(m)),
    }
}

/// The choice: `{ on, every, since }`.
fn choice(s: &Store) -> Result<Value, HttpError> {
    let kept = s.meta_get(KEY)?.unwrap_or(Value::Null);
    let on = kept.get("on").and_then(Value::as_bool) == Some(true);
    let every = kept
        .get("every")
        .and_then(Value::as_str)
        .filter(|e| EVERY.contains(e))
        .unwrap_or("month");
    Ok(json!({ "on": on, "every": every, "since": kept.get("since") }))
}

fn letters(s: &Store) -> Result<Vec<Value>, HttpError> {
    let kept = s.meta_get(LETTERS)?;
    Ok(kept.and_then(|v| v.as_array().cloned()).unwrap_or_default())
}

fn count(s: &Store, kind: &str, from: i64, to: i64) -> Result<i64, HttpError> {
    let n = s.db.query_row(
        "SELECT COUNT(*) FROM log WHERE kind = ? AND ts >= ? AND ts < ?",
        params![kind, from, to],
        |r| r.get(0),
    )?;
    Ok(n)
}

/// One letter, for the period from `from` to `to`.
fn write(s: &Store, every: &str, from: i64, to: i64, now: i64) -> Result<Value, HttpError> {
    let mut joined = Vec::new();
    for p in s.people()? {
        if p.added >= from && p.added < to {
            let guest = s.meta_get(&format!("guest:{}", p.id))?;
            let ends = guest.and_then(|g| g.get("ends").and_then(Value::as_i64));
            joined.push(json!({ "name": p.name, "guestEnds": ends }));
        }
    }
    let disk = crate::health::disk(s);
    let storage =
        disk.map(|(total, free)| json!({ "used": total.saturating_sub(free), "free": free }));
    Ok(json!({
        "title": title(every, from), "every": every, "from": from, "to": to, "made": now,
        "joined": joined,
        "backups": { "ok": count(s, "backed-up", from, to)?, "failed": count(s, "backup-failed", from, to)? },
        "updates": count(s, "update", from, to)?,
        "version": env!("CARGO_PKG_VERSION"),
        "storage": storage,
        "signIns": count(s, "signed-in", from, to)?,
        "held": count(s, "delete-held", from, to)?,
        // 0.36.3 (K3): friends silent for 14 days whose copy is kept here, and copies of ours behind
        "friends": crate::friend::needs(s, now)?,
    }))
}

/// The every-minute part: with the letter on, once a period is over its letter is written (only periods that began
/// after it was turned on, so turning it on never brings a pile of old letters).
pub fn tick(s: &mut Store, now: i64) -> Result<bool, HttpError> {
    let c = choice(s)?;
    if c.get("on").and_then(Value::as_bool) != Some(true) {
        return Ok(false);
    }
    let every = c.get("every").and_then(Value::as_str).unwrap_or("month");
    let since = c.get("since").and_then(Value::as_i64).unwrap_or(now);
    let to = period_start(every, now);
    let from = period_start(every, to - 1);
    if since > from {
        return Ok(false);
    }
    let mut all = letters(s)?;
    let done = all
        .first()
        .and_then(|l| l.get("to").and_then(Value::as_i64))
        .is_some_and(|t| t >= to);
    if done {
        return Ok(false);
    }
    let letter = write(s, every, from, to, now)?;
    all.insert(0, letter);
    all.truncate(KEEP);
    s.meta_set(LETTERS, &json!(all))?;
    s.note(
        "admin-letter-written",
        &json!({ "every": every, "from": from }),
    )?;
    Ok(true)
}

fn out(s: &Store) -> Result<Value, HttpError> {
    let mut c = choice(s)?;
    crate::json::set(&mut c, "letters", json!(letters(s)?));
    crate::json::set(&mut c, "choices", json!(EVERY));
    Ok(c)
}

/// `GET /api/v1/web/letter`: `{ on, every, since, letters, choices }`, the newest letter first.
pub fn get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    Ok(Answer::Json(out(&s)?))
}

/// `PUT /api/v1/web/letter`: `{ on?, every? }`; what isn't sent stays. Turning it off keeps no more letters.
pub fn put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let on = match c.body.get("on") {
        None => None,
        Some(Value::Bool(b)) => Some(*b),
        Some(_) => return Err(HttpError::new(400, "on", BAD_ON)),
    };
    let every = match c.body.get("every") {
        None => None,
        Some(Value::String(e)) if EVERY.contains(&e.as_str()) => Some(e.clone()),
        Some(_) => return Err(HttpError::new(400, "every", BAD_EVERY)),
    };
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    let was = choice(&s)?;
    let was_on = was.get("on").and_then(Value::as_bool) == Some(true);
    let now_on = on.unwrap_or(was_on);
    let every = every.unwrap_or_else(|| {
        let e = was.get("every").and_then(Value::as_str);
        e.unwrap_or("month").to_string()
    });
    let since = if now_on && !was_on {
        json!(now)
    } else {
        was.get("since").cloned().unwrap_or(Value::Null)
    };
    let kept = json!({ "on": now_on, "every": every, "since": since });
    s.meta_set(KEY, &kept)?;
    if !now_on {
        s.meta_set(LETTERS, &json!([]))?;
    }
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note(
        "admin-letter-changed",
        &json!({ "on": now_on, "every": every, "by": by }),
    )?;
    Ok(Answer::Json(out(&s)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_periods_and_titles() {
        // 30 Dec 2026, a Wednesday
        let d = days_from_civil(2026, 12, 30);
        assert_eq!(civil_from_days(d), (2026, 12, 30));
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        let now = d * DAY + 5 * 3_600_000;
        assert_eq!(
            period_start("month", now),
            days_from_civil(2026, 12, 1) * DAY
        );
        assert_eq!(
            period_start("quarter", now),
            days_from_civil(2026, 10, 1) * DAY
        );
        assert_eq!(
            period_start("week", now),
            days_from_civil(2026, 12, 28) * DAY
        );
        let m = period_start("month", now);
        assert_eq!(
            period_start("month", m - 1),
            days_from_civil(2026, 11, 1) * DAY
        );
        assert_eq!(title("month", m), "December 2026");
        assert_eq!(
            title("quarter", period_start("quarter", now)),
            "October to December 2026"
        );
        assert_eq!(
            title("week", period_start("week", now)),
            "Week of 28 December 2026"
        );
    }
}
