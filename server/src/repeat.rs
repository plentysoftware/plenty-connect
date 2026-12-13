//! A calendar's events between two times with repeating ones written out (`src/repeat.mjs`), for the web page's
//! month view and public links. FREQ, INTERVAL, UNTIL, COUNT and weekly BYDAY; anything fancier shows its first day.
//! Days are counted in the event's own time zone, so a 9 am event stays at 9 am when daylight saving changes.

use crate::jsdate::{date_utc, parts, wall_in, with_ymd, ymd_compact, zone, DAY};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const WEEK: [&str; 7] = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];

/// `Math.max` (NaN wins).
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

/// `Math.min` (NaN wins).
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

/// A wall-clock time (as if it were UTC) in `tz`, as a real time (`fromWall`).
fn from_wall(wall: f64, tz: &jiff::tz::TimeZone) -> f64 {
    let t = wall - (wall_in(wall, tz) - wall);
    wall - (wall_in(t, tz) - t)
}

/// `zoneOf`: the event's zone, else the server's (TZ), else UTC (`None`).
fn zone_of(tz: Option<&Value>) -> Option<jiff::tz::TimeZone> {
    let given = tz
        .filter(|v| crate::web::truthy(v))
        .map(|v| crate::jsstr::js_string(Some(v)));
    let env = std::env::var("TZ").ok().filter(|t| !t.is_empty());
    for z in [given, env].into_iter().flatten() {
        if let Some(t) = zone(&z) {
            if t.iana_name() == Some("UTC") || t.iana_name() == Some("Etc/UTC") {
                return None;
            }
            return Some(t);
        }
    }
    None
}

/// `[{ start, end }]` of one event between `from` and `to` (ms), at most 800 (`occurrences`).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::too_many_lines
)]
pub fn occurrences(e: &Value, from: f64, to: f64) -> Vec<(f64, f64)> {
    let all_day = e.get("allDay").is_some_and(crate::web::truthy);
    let num = |k: &str| e.get(k).map_or(f64::NAN, crate::jsstr::js_number);
    let tz_text = e
        .get("tz")
        .filter(|v| crate::web::truthy(v))
        .map(|v| crate::jsstr::js_string(Some(v)));
    let start = if all_day {
        crate::download::all_day_day(num("start"), tz_text.as_deref())
    } else {
        num("start")
    };
    if !start.is_finite() {
        return Vec::new();
    }
    let last = if all_day {
        let end = e
            .get("end")
            .filter(|v| !v.is_null())
            .or_else(|| e.get("start"));
        js_max(
            crate::download::all_day_day(
                end.map_or(f64::NAN, crate::jsstr::js_number),
                tz_text.as_deref(),
            ),
            start,
        )
    } else {
        let end = num("end");
        js_max(
            if end.is_nan() || end == 0.0 {
                start
            } else {
                end
            },
            start,
        )
    };
    let length = last - start;
    let inside = |s: f64| s <= to && s + length + if all_day { DAY - 1.0 } else { 0.0 } >= from;
    let text = crate::jsstr::js_string(e.get("rrule"));
    let text = if text.len() >= 6
        && text
            .get(..6)
            .is_some_and(|p| p.eq_ignore_ascii_case("RRULE:"))
    {
        text.get(6..).unwrap_or("").to_string()
    } else {
        text
    };
    let mut rule: BTreeMap<String, String> = BTreeMap::new();
    for x in text.to_uppercase().split(';') {
        let p: Vec<&str> = x.split('=').collect();
        if let [k, v] = p.as_slice() {
            rule.insert((*k).to_string(), (*v).to_string());
        }
    }
    let freq = rule.get("FREQ").map_or("", String::as_str);
    if !["DAILY", "WEEKLY", "MONTHLY", "YEARLY"].contains(&freq) {
        return if inside(start) {
            vec![(start, last)]
        } else {
            Vec::new()
        };
    }
    let tz = if all_day { None } else { zone_of(e.get("tz")) };
    let n_of = |k: &str| {
        rule.get(k).map_or(f64::NAN, |v| {
            crate::jsstr::js_number(&Value::String(v.clone()))
        })
    };
    let interval = n_of("INTERVAL");
    let step = 1f64.max(js_min(
        if interval.is_nan() || interval == 0.0 {
            1.0
        } else {
            interval
        },
        1000.0,
    ));
    let step = if step.is_nan() { 1.0 } else { step };
    let mut until = to;
    if let Some(u) = rule.get("UNTIL") {
        let b = u.as_bytes();
        let digits = |r: std::ops::Range<usize>| {
            b.get(r.clone())
                .filter(|s| s.iter().all(u8::is_ascii_digit))
                .and_then(|s| std::str::from_utf8(s).ok())
                .and_then(|s| s.parse::<f64>().ok())
        };
        if let (Some(y), Some(m), Some(d)) = (digits(0..4), digits(4..6), digits(6..8)) {
            let time = if b.get(8) == Some(&b'T') {
                (digits(9..11), digits(11..13), digits(13..15))
            } else {
                (None, None, None)
            };
            let (h, mi, s) = match time {
                (Some(h), Some(mi), Some(s)) => (h, mi, s),
                _ => (23.0, 59.0, 59.0),
            };
            until = js_min(until, date_utc(y, m - 1.0, d, h, mi, s));
        }
    }
    let count = {
        let c = n_of("COUNT");
        if c.is_nan() || c == 0.0 {
            f64::INFINITY
        } else {
            c
        }
    };
    let skip: BTreeSet<String> = match e.get("exceptions") {
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| {
                if x.is_null() {
                    "null".to_string()
                } else {
                    crate::jsstr::js_string(Some(x))
                }
            })
            .collect(),
        _ => BTreeSet::new(),
    };
    let wall = tz.as_ref().map_or(start, |z| wall_in(start, z));
    let (wy, wm, wd, wday, _) = parts(wall);
    let days: Option<Vec<i64>> = if freq == "WEEKLY" {
        rule.get("BYDAY").filter(|b| !b.is_empty()).map(|b| {
            b.split(',')
                .filter_map(|d| WEEK.iter().position(|w| *w == d))
                .map(|d| d as i64)
                .collect()
        })
    } else {
        None
    };
    let mut out: Vec<(f64, f64)> = Vec::new();
    let mut n = 0f64;
    let mut take = |at: f64, out: &mut Vec<(f64, f64)>| -> bool {
        let s = tz.as_ref().map_or(at, |z| from_wall(at, z));
        if s < start {
            return true;
        }
        if s > until || n >= count {
            return false;
        }
        n += 1.0;
        if inside(s) && !skip.contains(&ymd_compact(at)) {
            out.push((s, s + length));
        }
        out.len() < 800
    };
    let unit = match freq {
        "DAILY" => step * DAY,
        "WEEKLY" => step * 7.0 * DAY,
        _ => 0.0,
    };
    let mut i = 0f64;
    if unit != 0.0 && count == f64::INFINITY {
        i = 0f64.max(((from - length - start) / unit).floor() - 1.0);
        if i.is_nan() {
            i = 0.0;
        }
    }
    for _ in 0..20_000 {
        match freq {
            "DAILY" => {
                if !take(wall + i * unit, &mut out) {
                    break;
                }
            }
            "WEEKLY" => {
                let week = wall - ((wday + 6) % 7) as f64 * DAY + i * unit;
                let mut which: Vec<i64> = match &days {
                    Some(d) if !d.is_empty() => d.iter().map(|d| (d + 6) % 7).collect(),
                    _ => vec![(wday + 6) % 7],
                };
                which.sort_unstable();
                if !which.iter().all(|d| take(week + *d as f64 * DAY, &mut out)) {
                    break;
                }
            }
            _ => {
                let months = if freq == "YEARLY" { 12.0 } else { 1.0 } * step * i;
                // setUTCDate(1), setUTCMonth(month + months), then setUTCDate(the day it started on)
                let first = with_ymd(wall, wy as f64, (wm as f64 + months).trunc(), 1.0);
                if first.is_nan() {
                    break;
                }
                let (fy, fm, ..) = parts(first);
                let at = with_ymd(first, fy as f64, fm as f64, wd as f64);
                if at.is_nan() {
                    break;
                }
                if parts(at).1 == fm {
                    if !take(at, &mut out) {
                        break;
                    }
                } else if at > until {
                    break;
                }
            }
        }
        i += 1.0;
    }
    out
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn repeats_as_repeat_mjs_writes_them_out() {
        let cases: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../tests/repeat-cases.json")).unwrap();
        let mut wrong = 0;
        for c in &cases {
            let want: Vec<(f64, f64)> = c["out"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap()))
                .collect();
            let got = occurrences(
                &c["e"],
                c["from"].as_f64().unwrap(),
                c["to"].as_f64().unwrap(),
            );
            if got != want {
                wrong += 1;
                if wrong < 4 {
                    eprintln!("{}: want {} got {}", c["e"], want.len(), got.len());
                }
            }
        }
        assert_eq!(wrong, 0, "of {}", cases.len());
    }
}
