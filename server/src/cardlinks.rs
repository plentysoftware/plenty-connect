//! Card links (0.36.3, K16, `card-links` in hello.features): a public link to one contact card, made from a phone
//! (`PUT /api/v1/public-links/contacts/:id`, or `mycard/:id` for the person's own card, X7), so someone without
//! Plenty can save it. The link holds a copy of the
//! card taken when it was made, so later changes never show through it; it's read only, lasts 7 days at most (1 to
//! 7, 7 unless asked), and ends early with `DELETE`. A new link (`renew`) takes a new copy and stops the old one.
//!
//! The copy keeps the name, phones, emails, addresses, organisation and birthday, never notes, groups or the
//! record's own id, and the photo only when the link's maker asks for it (`photo: true`; a JPEG, PNG or WebP of up to
//! 1 MB, copied too, so it stays the photo it was) (the vCard's UID is new for each link). It's kept sealed in `meta` (`card-link:<coll>:<id>`) beside
//! the link in `feeds`, and goes with it: ended, run out (dropped the next time it's looked at, and every night) or
//! renewed. Opening the link is limited by address like every public link, and nothing about who opened it is kept:
//! the link's last use is its date only.

use crate::error::HttpError;
use crate::jsstr::js_string;
use crate::records::RecordRow;
use crate::store::Store;
use plenty_crypto::encoding::b64u;
use rusqlite::OptionalExtension;
use serde_json::{json, Map, Value};

const DAY: i64 = 86_400_000;
/// The longest a card's link lasts, in days.
pub const MOST_DAYS: i64 = 7;
/// What the copy keeps.
const KEPT: [&str; 6] = ["name", "phones", "emails", "addresses", "org", "birthday"];

/// The collections a card link is for.
pub const CARDS: [&str; 2] = ["contacts", "mycard"];

/// The copy's meta key.
pub fn key(coll: &str, id: &str) -> String {
    format!("card-link:{coll}:{id}")
}

/// The card as the link gives it: only what's kept, and a UID of its own.
fn copy_of(d: &Value) -> Value {
    let mut m = Map::new();
    for k in KEPT {
        if let Some(v) = d.get(k).filter(|v| !v.is_null()) {
            m.insert(k.to_string(), v.clone());
        }
    }
    m.insert(
        "uid".into(),
        json!(format!(
            "plenty-card-{}",
            b64u(&plenty_crypto::keys::random_bytes(12))
        )),
    );
    Value::Object(m)
}

fn days_of(body: &Value) -> Result<i64, HttpError> {
    let bad = || HttpError::new(400, "expiresDays", "A card's link lasts 1 to 7 days.");
    let n = match body.get("expiresDays") {
        None | Some(Value::Null) => return Ok(MOST_DAYS),
        Some(v) => crate::jsstr::js_number(v),
    };
    if n.fract() != 0.0 || !(1.0..=7.0).contains(&n) {
        return Err(bad());
    }
    #[allow(clippy::cast_possible_truncation)]
    let whole = n as i64;
    Ok(whole)
}

/// Makes a card's link, or changes it: `{ on, mode: "read", expiresDays: 1–7, renew }`.
pub fn put(
    s: &mut Store,
    r: &RecordRow,
    d: &Value,
    person: &str,
    body: &Value,
) -> Result<(), HttpError> {
    match body.get("mode") {
        None => {}
        Some(Value::String(m)) if m == "read" => {}
        Some(Value::String(m)) if m == "write" => {
            return Err(HttpError::new(
                409,
                "mode",
                "A card's link is for reading only.",
            ))
        }
        Some(_) => {
            return Err(HttpError::new(
                400,
                "mode",
                "A card's link is for reading only.",
            ))
        }
    }
    let days = days_of(body)?;
    if !matches!(body.get("photo"), None | Some(Value::Bool(_))) {
        return Err(HttpError::new(400, "photo", "photo is true or false."));
    }
    if body.get("photo") == Some(&Value::Bool(true)) && crate::mycard::photo_of(Some(d)).is_none() {
        return Err(HttpError::new(404, "no-photo", "That card has no photo."));
    }
    let now = s.clock.now();
    let renew = body.get("renew").is_some_and(crate::web::truthy);
    let had = s.feed_of(&r.coll, &r.id)?;
    let fresh = had.is_none() || renew;
    if fresh {
        if had.is_some() {
            s.drop_feed(&r.coll, &r.id)?;
        }
        let until = now + days * DAY;
        s.feed_for(&r.coll, &r.id, &r.owner, Some(until))?;
        s.set_feed(&r.coll, &r.id, Some(false), Some(false), Some(Some(until)))?;
        let mut kept = json!({ "card": copy_of(d), "made": now });
        if body.get("photo") == Some(&Value::Bool(true)) {
            crate::json::set(&mut kept, "photo", photo_copy(s, &r.owner, d)?);
        }
        s.meta_set(&key(&r.coll, &r.id), &kept)?;
    } else if let Some(h) = had {
        if body.get("expiresDays").is_some() {
            // shorter or longer, never past 7 days from when it was made
            let until = (now + days * DAY).min(h.made + MOST_DAYS * DAY);
            s.set_feed(&r.coll, &r.id, None, None, Some(Some(until)))?;
        }
        if let Some(on) = body.get("on") {
            s.set_feed(&r.coll, &r.id, None, Some(!crate::web::truthy(on)), None)?;
        }
    }
    s.note(
        if fresh {
            "card-link-made"
        } else {
            "card-link-changed"
        },
        &json!({ "by": person, "days": days }),
    )?;
    Ok(())
}

/// The card's photo, copied for the link: `{ type, data }` (standard base64).
fn photo_copy(s: &Store, owner: &str, d: &Value) -> Result<Value, HttpError> {
    let none = || HttpError::new(404, "no-photo", "That card has no photo.");
    let hash = crate::mycard::photo_of(Some(d)).ok_or_else(none)?;
    let info = s.file_info(&hash)?.ok_or_else(none)?;
    if !s.can_read_file(owner, &hash)? {
        return Err(none());
    }
    let kind = info.kind.unwrap_or_default();
    if !crate::mycard::PHOTO_TYPES.contains(&kind.as_str()) {
        return Err(HttpError::new(
            409,
            "photo-type",
            "Only a JPEG, PNG or WebP photo goes on a card's link.",
        ));
    }
    if info.size > crate::mycard::PHOTO_MAX {
        return Err(HttpError::new(
            413,
            "photo-too-big",
            "A card link's photo can be up to 1 MB.",
        ));
    }
    let bytes = s.read_file_part(&hash, 0, info.size)?;
    Ok(json!({ "type": kind, "data": std_b64(&bytes) }))
}

/// Standard base64 with padding, for a data address and the vCard's PHOTO.
fn std_b64(bytes: &[u8]) -> String {
    let mut out: String = b64u(bytes)
        .chars()
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            x => x,
        })
        .collect();
    while !out.len().is_multiple_of(4) {
        out.push('=');
    }
    out
}

/// The vCard's PHOTO line, folded at 75 octets (base64 is all ASCII).
fn photo_line(kind: &str, data: &str) -> String {
    let t = kind.trim_start_matches("image/").to_ascii_uppercase();
    let line = format!("PHOTO;ENCODING=b;TYPE={t}:{data}");
    let mut out: Vec<String> = Vec::new();
    let mut rest = line.as_str();
    let mut first = true;
    while !rest.is_empty() {
        let n = (if first { 75 } else { 74 }).min(rest.len());
        let (a, b) = rest.split_at(n);
        out.push(if first {
            a.to_string()
        } else {
            format!(" {a}")
        });
        rest = b;
        first = false;
    }
    out.join("\r\n")
}

fn text(v: Option<&Value>) -> String {
    js_string(v).trim().to_string()
}

fn name_of(card: &Value) -> String {
    match card.get("name") {
        Some(Value::String(n)) => n.trim().to_string(),
        Some(Value::Object(o)) => {
            let d = text(o.get("display"));
            if d.is_empty() {
                ["given", "family"]
                    .iter()
                    .map(|k| text(o.get(*k)))
                    .filter(|x| !x.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                d
            }
        }
        _ => String::new(),
    }
}

fn list<'a>(card: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> {
    card.get(k).and_then(Value::as_array).into_iter().flatten()
}

/// What the link's page shows: `{ kind: "card", name, lines: [{ label, value }], vcf, write: false }`.
pub fn public_view(s: &Store, r: &RecordRow) -> Result<Value, HttpError> {
    let gone = || {
        HttpError::new(
            404,
            "gone",
            "This link has been turned off, or has run out.",
        )
    };
    let kept = s.meta_get(&key(&r.coll, &r.id))?.ok_or_else(gone)?;
    let card = kept.get("card").cloned().ok_or_else(gone)?;
    let mut lines: Vec<Value> = Vec::new();
    for p in list(&card, "phones") {
        let n = if p.is_string() {
            text(Some(p))
        } else {
            text(p.get("number"))
        };
        if !n.is_empty() {
            lines.push(json!({ "label": "Phone", "value": n }));
        }
    }
    for e in list(&card, "emails") {
        let a = if e.is_string() {
            text(Some(e))
        } else {
            text(e.get("address"))
        };
        if !a.is_empty() {
            lines.push(json!({ "label": "Email", "value": a }));
        }
    }
    for a in list(&card, "addresses") {
        let parts: Vec<String> = ["street", "city", "region", "postcode", "country"]
            .iter()
            .map(|k| text(a.get(*k)))
            .filter(|x| !x.is_empty())
            .collect();
        if !parts.is_empty() {
            lines.push(json!({ "label": "Address", "value": parts.join(", ") }));
        }
    }
    for (k, label) in [("org", "Organisation"), ("birthday", "Birthday")] {
        let v = text(card.get(k));
        if !v.is_empty() {
            lines.push(json!({ "label": label, "value": v }));
        }
    }
    let uid = text(card.get("uid"));
    let made = crate::download::vcf(&[crate::download::Row {
        id: uid,
        owner: String::new(),
        share: String::new(),
        data: card.clone(),
    }]);
    let name = name_of(&card);
    let mut vcf = String::from_utf8_lossy(&made.bytes).into_owned();
    let photo = kept.get("photo").and_then(|p| {
        let t = p.get("type").and_then(Value::as_str)?;
        let d = p.get("data").and_then(Value::as_str)?;
        crate::mycard::PHOTO_TYPES
            .contains(&t)
            .then(|| (t.to_string(), d.to_string()))
    });
    if let Some((t, d)) = &photo {
        if let Some(at) = vcf.rfind("END:VCARD") {
            vcf.insert_str(at, &format!("{}\r\n", photo_line(t, d)));
        }
    }
    Ok(json!({
        "kind": "card",
        "name": crate::jsstr::js_slice(if name.is_empty() { "Contact" } else { &name }, 200),
        "lines": lines,
        "photo": photo.map(|(t, d)| format!("data:{t};base64,{d}")),
        "vcf": vcf,
        "made": kept.get("made").cloned().unwrap_or(Value::Null),
        "write": false,
    }))
}

/// Every night: copies whose link has gone (ended, run out or its card deleted).
pub fn tidy(s: &Store, now: i64) -> rusqlite::Result<usize> {
    let keys: Vec<String> = {
        let mut q =
            s.db.prepare("SELECT k FROM meta WHERE k LIKE 'card-link:%'")?;
        let rows = q.query_map([], |r| r.get::<_, String>(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let mut dropped = 0;
    for k in keys {
        let (coll, id) = k
            .trim_start_matches("card-link:")
            .split_once(':')
            .unwrap_or(("", ""));
        let live: Option<Option<i64>> =
            s.db.query_row(
                "SELECT expires FROM feeds WHERE coll = ? AND id = ?",
                [coll, id],
                |r| r.get(0),
            )
            .optional()?;
        let card = if CARDS.contains(&coll) {
            s.get_record(coll, id)?.filter(|r| !r.deleted)
        } else {
            None
        };
        let over = live.is_none_or(|e| e.is_some_and(|e| e <= now)) || card.is_none();
        if over {
            s.db.execute("DELETE FROM feeds WHERE coll = ? AND id = ?", [coll, id])?;
            s.db.execute("DELETE FROM meta WHERE k = ?", [&k])?;
            dropped += 1;
        }
    }
    Ok(dropped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_keeps_only_what_a_card_shows() {
        let c = copy_of(&json!({
            "name": { "given": "Alex", "family": "Sample" },
            "phones": [{ "number": "0491 570 006" }],
            "notes": "not for the link",
            "groups": ["Family"],
            "photo": "a".repeat(64),
            "uid": "dev_aaaaaaaa.c1",
        }));
        assert!(c.get("notes").is_none() && c.get("groups").is_none() && c.get("photo").is_none());
        assert_eq!(
            c.pointer("/phones/0/number").and_then(Value::as_str),
            Some("0491 570 006")
        );
        assert!(c
            .get("uid")
            .and_then(Value::as_str)
            .is_some_and(|u| u.starts_with("plenty-card-")));
        assert_eq!(name_of(&c), "Alex Sample");
    }

    #[test]
    fn a_link_lasts_one_to_seven_days() {
        assert_eq!(days_of(&json!({})).ok(), Some(7));
        assert_eq!(std_b64(b"ab"), "YWI=");
        assert_eq!(std_b64(&[0xfb, 0xff]), "+/8=");
        let l = photo_line("image/png", &"A".repeat(200));
        assert!(l.starts_with("PHOTO;ENCODING=b;TYPE=PNG:"));
        assert!(l.split("\r\n").all(|x| x.len() <= 75));
        assert_eq!(days_of(&json!({ "expiresDays": 1 })).ok(), Some(1));
        assert!(days_of(&json!({ "expiresDays": 8 })).is_err());
        assert!(days_of(&json!({ "expiresDays": 0 })).is_err());
        assert!(days_of(&json!({ "expiresDays": 2.5 })).is_err());
    }
}
