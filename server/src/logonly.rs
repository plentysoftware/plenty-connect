//! Log only (0.32.0, `log-only` in hello.features): Little Joey's daycare, on their own phone, for one child. A child
//! (`littlejoey` record `{ kind: "child" }`) shared with `<person>=log` lets that person see the child and what's
//! logged for it, add records under it as themselves (`by` is them), and change or delete only what they logged.
//! Anything else is `view-only`. Only Little Joey's children have the level.
//!
//! Plenty Core's `Share::parse` reads `=log` as the share's own default (as the server always read a word it didn't
//! know), so it's read here first: [`log_people`] and [`with_log`] follow Plenty Core 0.28.0's functions of the same
//! names (the server keeps its own pin of Plenty Core). [`crate::records`]' `can_edit` never says yes to a log only
//! person, and [`crate::sync`] lets them add and change their own entries.

use crate::records::{parent_ref, RecordRow};
use crate::store::Store;
use plenty_model::share::{Kind, Share};
use serde_json::Value;

/// The collection the level belongs to.
pub const COLL: &str = "littlejoey";

/// A person id the server takes inside a share string (`^[A-Za-z0-9_-]{1,64}$`).
fn valid_person(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The people a share names as log only (`<person>=log`), the last word for each person winning.
pub fn log_people(share: &str) -> Vec<String> {
    if !share.contains("=log") {
        return Vec::new();
    }
    let mut parts = share.split(';');
    let base = parts.next().unwrap_or("");
    let extra = parts.next().unwrap_or("");
    let base = base.strip_suffix(":view").unwrap_or(base);
    let list = if base == "household" {
        extra
    } else if let Some(l) = base.strip_prefix("people:") {
        l
    } else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for part in list.split(',').filter(|p| !p.is_empty()) {
        let mut bits = part.split('=');
        let id = bits.next().unwrap_or("");
        let is_log = bits.next() == Some("log");
        if !valid_person(id) {
            continue;
        }
        out.retain(|p| p != id);
        if is_log {
            out.push(id.to_string());
        }
    }
    out
}

/// Whether this person is log only on something shared this way (`rightOf(share, person) === 'log'`).
pub fn is_log(share: &str, person: &str) -> bool {
    log_people(share).iter().any(|p| p == person)
}

/// The tidy form of a share someone asked for, its log only people kept as `=log` (after the others).
pub fn tidy(share: &str) -> String {
    let parsed = Share::parse(Some(share));
    with_log(&parsed, &log_people(share))
}

/// A share written with some people as log only: `share`'s own form, then each of `log` as `<person>=log`.
pub fn with_log(share: &Share, log: &[String]) -> String {
    let log: Vec<&String> = log.iter().filter(|p| valid_person(p)).collect();
    let mut rest = share.clone();
    rest.people.retain(|(p, _)| !log.iter().any(|l| *l == p));
    if log.is_empty() {
        return rest.format();
    }
    let tail = log
        .iter()
        .map(|p| format!("{p}=log"))
        .collect::<Vec<_>>()
        .join(",");
    let f = rest.format();
    match rest.kind {
        Kind::Household if f.contains(';') => format!("{f},{tail}"),
        Kind::Household => format!("{f};{tail}"),
        _ => match f.strip_prefix("people:") {
            Some(list) => format!("people:{list},{tail}"),
            None => format!("people:{tail}"),
        },
    }
}

/// The child a record is logged under, when `person` is log only on it (`logChild`).
pub fn log_child(
    s: &Store,
    person: &str,
    coll: &str,
    data: Option<&Value>,
) -> rusqlite::Result<Option<RecordRow>> {
    if coll != COLL || !data.is_some_and(Value::is_object) {
        return Ok(None);
    }
    let Some((pc, pid)) = parent_ref(coll, data) else {
        return Ok(None);
    };
    Ok(s.get_record(&pc, &pid)?
        .filter(|p| !p.deleted && is_log(&p.share, person)))
}

/// Something a log only person logged themselves: they may change or delete it, and nothing else (`ownLog`).
pub fn own_log(
    s: &Store,
    person: &str,
    coll: &str,
    live: Option<&RecordRow>,
) -> rusqlite::Result<bool> {
    let Some(live) = live.filter(|_| coll == COLL) else {
        return Ok(false);
    };
    let d = s.read_data(live);
    if d.as_ref().and_then(|d| d.get("by")).and_then(Value::as_str) != Some(person) {
        return Ok(false);
    }
    Ok(log_child(s, person, coll, d.as_ref())?.is_some())
}

/// Whether a change says it was logged by this person (`ch.data?.by === person`).
pub fn by_is(data: &Value, person: &str) -> bool {
    data.get("by").and_then(Value::as_str) == Some(person)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn log_people_are_read_and_kept() {
        assert_eq!(
            log_people("people:per_sarah0001=edit,per_daycare01=log"),
            vec!["per_daycare01".to_string()]
        );
        assert_eq!(
            log_people("household;per_daycare01=log"),
            vec!["per_daycare01".to_string()]
        );
        assert!(log_people("private").is_empty());
        assert!(
            log_people("people:a=log,a=view").is_empty(),
            "the last word wins"
        );
        assert_eq!(
            tidy("people:per_sarah0001=edit,per_daycare01=log"),
            "people:per_sarah0001=edit,per_daycare01=log"
        );
        assert_eq!(tidy("people:per_daycare01=log"), "people:per_daycare01=log");
        assert_eq!(
            tidy("household;per_daycare01=log"),
            "household;per_daycare01=log"
        );
        assert_eq!(
            tidy("household:view;per_a=edit,per_b=log"),
            "household:view;per_a=edit,per_b=log"
        );
        assert_eq!(tidy("people:a,b:view"), "people:a=view,b=view");
        assert!(is_log("people:x=edit,d=log", "d") && !is_log("people:x=edit,d=log", "x"));
    }
}
