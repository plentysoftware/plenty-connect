//! JavaScript's `Date` arithmetic on milliseconds (as `f64`, as JavaScript holds them): `Date.UTC` with its
//! overflowing months and days, the UTC parts of a time, and a time's wall clock in a time zone (`Intl`).

/// A day in milliseconds.
pub const DAY: f64 = 86_400_000.0;

pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `MakeDay(year, month, date)` (month from 0, overflowing into years; date from 1, overflowing).
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn make_day(year: f64, month: f64, date: f64) -> f64 {
    if !year.is_finite() || !month.is_finite() || !date.is_finite() {
        return f64::NAN;
    }
    let (y, m, dt) = (year.trunc(), month.trunc(), date.trunc());
    let ym = y + (m / 12.0).floor();
    let mn = m.rem_euclid(12.0);
    if ym.abs() > 400_000.0 {
        return f64::NAN;
    }
    days_from_civil(ym as i64, mn as i64 + 1, 1) as f64 + dt - 1.0
}

/// `Date.UTC(y, m, d, h, mi, s)` (two-digit years are 1900s, as JavaScript has them).
pub fn date_utc(y: f64, m: f64, d: f64, h: f64, mi: f64, s: f64) -> f64 {
    let y = if y.is_finite() && (0.0..=99.0).contains(&y.trunc()) {
        1900.0 + y.trunc()
    } else {
        y
    };
    let t = make_day(y, m, d) * DAY
        + h.trunc() * 3_600_000.0
        + mi.trunc() * 60_000.0
        + s.trunc() * 1000.0;
    if t.is_finite() && t.abs() <= 8.64e15 {
        t
    } else {
        f64::NAN
    }
}

/// The UTC parts of a time: (year, month from 0, date, weekday from Sunday, milliseconds into the day).
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub fn parts(t: f64) -> (i64, i64, i64, i64, f64) {
    let day = (t / DAY).floor();
    let tod = t - day * DAY;
    let (y, m, d) = civil_from_days(day as i64);
    (y, m - 1, d, (day as i64 + 4).rem_euclid(7), tod)
}

/// `setUTCMonth` then `setUTCDate` on a time: the same time of day, in another year, month and date.
#[allow(clippy::cast_precision_loss)]
pub fn with_ymd(t: f64, y: f64, m: f64, d: f64) -> f64 {
    let (.., tod) = parts(t);
    let v = make_day(y, m, d) * DAY + tod;
    if v.is_finite() && v.abs() <= 8.64e15 {
        v
    } else {
        f64::NAN
    }
}

/// `toISOString().slice(0, 10)` with the dashes left out: `20261213`.
pub fn ymd_compact(t: f64) -> String {
    let (y, m, d, ..) = parts(t);
    if (0..=9999).contains(&y) {
        format!("{y:04}{:02}{d:02}", m + 1)
    } else {
        let sign = if y < 0 { '-' } else { '+' };
        // "+010000-01" with the dash gone
        format!("{sign}{:06}{:02}", y.abs(), m + 1)
    }
}

/// The time zone's name if JavaScript's `Intl` knows it.
pub fn zone(name: &str) -> Option<jiff::tz::TimeZone> {
    if name.is_empty() {
        return None;
    }
    jiff::tz::TimeZone::get(name).ok()
}

/// A time's wall clock in a zone, as if it were UTC, to the second (`partsIn` from `Intl.DateTimeFormat`).
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub fn wall_in(ms: f64, tz: &jiff::tz::TimeZone) -> f64 {
    let Ok(t) = jiff::Timestamp::from_millisecond(ms.floor() as i64) else {
        return f64::NAN;
    };
    let dt = t.to_zoned(tz.clone()).datetime();
    date_utc(
        f64::from(dt.year()),
        f64::from(dt.month()) - 1.0,
        f64::from(dt.day()),
        f64::from(dt.hour()),
        f64::from(dt.minute()),
        f64::from(dt.second()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_as_javascript_makes_them() {
        assert_eq!(
            date_utc(2026.0, 11.0, 13.0, 0.0, 0.0, 0.0),
            1_797_120_000_000.0
        );
        // month 12 is next January; day 0 is the last of the month before
        assert_eq!(
            date_utc(2026.0, 12.0, 1.0, 0.0, 0.0, 0.0),
            date_utc(2027.0, 0.0, 1.0, 0.0, 0.0, 0.0)
        );
        assert_eq!(
            date_utc(2027.0, 2.0, 0.0, 0.0, 0.0, 0.0),
            date_utc(2027.0, 1.0, 28.0, 0.0, 0.0, 0.0)
        );
        assert_eq!(
            date_utc(50.0, 0.0, 1.0, 0.0, 0.0, 0.0),
            date_utc(1950.0, 0.0, 1.0, 0.0, 0.0, 0.0)
        );
        assert_eq!(parts(0.0).3, 4);
        assert_eq!(ymd_compact(1_797_120_000_000.0), "20261213");
    }
}
