//! Each person's own card for the household (0.36.3, X7, `my-card` in hello.features): a record of kind `mycard` in
//! its own collection, `mycard`, under the id `mycard-<their person id>` (Plenty Core's ids keep
//! `<app>-per_xxxxxxxx` that person's own). Its own collection so only a phone that asks for `mycard` ever has one:
//! Talk 0.25.5 and older sync `contacts` and would take a family member's card for an ordinary contact (Android's
//! contacts, clean-ups), and neither `contacts`' changes, totals, history, downloads nor CardDAV ever carry one; a
//! `contacts` record of kind `mycard` is refused. Everyone at home reads it through the normal sync and the instant
//! sync (it's shared `household:view`, whatever the phone asks); only its owner changes or deletes it; a guest never
//! sees one, and never makes one.
//!
//! **The photo:** `photo` is the hash of a file the owner sent with `PUT /api/v1/files` (JPEG, PNG or WebP, at most
//! [`PHOTO_MAX`]), so it's read through the files path like any record's file: everyone who may read the card (never
//! a guest, never a phone that doesn't sync `mycard`). A card that drops or changes its photo, or is deleted, takes
//! the old photo's file with it at once, unless something else still uses it.
//!
//! Only what the owner turned on is ever on the server: the name always, the photo unless `show.photo` is `false`,
//! and each other field (`phones`, `emails`, `addresses`, `org`, `birthday`) only with `show.<field>: true`. A card
//! carrying a field that's off is refused (`not-shown`), so an older or wrong app can't put more out than the owner
//! chose; the phone keeps the rest of its own card to itself.

use crate::store::Store;
use serde_json::Value;

/// The collection, and the kind each card has.
pub const COLL: &str = "mycard";
/// The kind.
pub const KIND: &str = "mycard";
/// Its share, always: everyone at home may read it, nobody but its owner may change it.
pub const SHARE: &str = "household:view";
/// The fields that are off until the owner turns them on, in the vCard's names (`download::vcf`).
pub const FIELDS: [&str; 5] = ["phones", "emails", "addresses", "org", "birthday"];
/// The biggest photo a card (or a card link) carries: 1 MB.
pub const PHOTO_MAX: i64 = 1024 * 1024;
/// The photo's file types.
pub const PHOTO_TYPES: [&str; 3] = ["image/jpeg", "image/png", "image/webp"];

/// What a card always may carry besides those.
const ALWAYS: [&str; 5] = ["kind", "name", "show", "updated", "uid"];

/// A person's card's id.
pub fn id_for(person: &str) -> String {
    format!("mycard-{person}")
}

/// Whether a record is a card: anything in `mycard`.
pub fn is_card_id(coll: &str, _id: &str) -> bool {
    coll == COLL
}

fn empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        Value::Bool(_) | Value::Number(_) => false,
    }
}

fn named(v: Option<&Value>) -> bool {
    match v {
        Some(Value::String(s)) => !s.trim().is_empty(),
        Some(Value::Object(o)) => ["display", "given", "family"].iter().any(|k| {
            o.get(*k)
                .and_then(Value::as_str)
                .is_some_and(|x| !x.trim().is_empty())
        }),
        _ => false,
    }
}

/// Why this card can't be kept, as (code, words); `None` when it can.
pub fn problem(
    s: &Store,
    person: &str,
    owner: &str,
    id: &str,
    data: &Value,
) -> rusqlite::Result<Option<(&'static str, String)>> {
    if crate::guests::is_guest(s, person)? {
        return Ok(Some((
            "guest",
            "A guest can't put a card out for the household.".into(),
        )));
    }
    if id != id_for(person) || owner != person {
        return Ok(Some((
            "mycard",
            "Your card is yours: its id is mycard- and your own person id.".into(),
        )));
    }
    let Some(m) = data.as_object() else {
        return Ok(Some(("mycard", "A card is a set of fields.".into())));
    };
    if m.get("kind").and_then(Value::as_str) != Some(KIND) {
        return Ok(Some(("mycard", "A card's kind is mycard.".into())));
    }
    if !named(m.get("name")) {
        return Ok(Some(("name", "Your card needs a name.".into())));
    }
    let show = match m.get("show") {
        None | Some(Value::Null) => serde_json::Map::new(),
        Some(Value::Object(o)) => o.clone(),
        Some(_) => {
            return Ok(Some((
                "mycard-show",
                "show says, for each field, true or false.".into(),
            )))
        }
    };
    for (k, v) in &show {
        if !(k == "photo" || FIELDS.contains(&k.as_str())) || !v.is_boolean() {
            return Ok(Some((
                "mycard-show",
                format!(
                    "show can't have {k}: only photo and the card's fields, each true or false."
                ),
            )));
        }
    }
    for (k, v) in m {
        if ALWAYS.contains(&k.as_str()) {
            continue;
        }
        let on = if k == "photo" {
            show.get("photo") != Some(&Value::Bool(false))
        } else if FIELDS.contains(&k.as_str()) {
            show.get(k) == Some(&Value::Bool(true))
        } else {
            return Ok(Some(("mycard-field", format!("A card can't have {k}."))));
        };
        if !on && !empty(v) {
            return Ok(Some((
                "not-shown",
                format!("Only what you turned on goes on your card, and {k} is off."),
            )));
        }
        if k == "photo" && !empty(v) {
            if let Some(p) = photo_problem(s, person, id, v)? {
                return Ok(Some(p));
            }
        }
    }
    Ok(None)
}

/// Why a card's photo can't be used: it must be a file the person sent, an image, and small.
fn photo_problem(
    s: &Store,
    person: &str,
    id: &str,
    v: &Value,
) -> rusqlite::Result<Option<(&'static str, String)>> {
    let missing = || {
        Some((
            "photo-missing",
            "Send the photo first (PUT /api/v1/files), then the card with its hash.".to_string(),
        ))
    };
    let Some(hash) = v.as_str().filter(|h| crate::is_sha256(h)) else {
        return Ok(missing());
    };
    let Some(info) = s.file_info(hash)? else {
        return Ok(missing());
    };
    if !s.may_use_file(person, hash, Some((COLL, id)))? {
        return Ok(missing());
    }
    if !info
        .kind
        .as_deref()
        .is_some_and(|k| PHOTO_TYPES.contains(&k))
    {
        return Ok(Some((
            "photo-type",
            "A card's photo is a JPEG, PNG or WebP picture.".into(),
        )));
    }
    if info.size > PHOTO_MAX {
        return Ok(Some((
            "photo-too-big",
            "A card's photo can be up to 1 MB.".into(),
        )));
    }
    Ok(None)
}

/// The photo a card had, read before a change.
pub fn photo_of(d: Option<&Value>) -> Option<String> {
    d.and_then(|d| d.get("photo"))
        .and_then(Value::as_str)
        .filter(|h| crate::is_sha256(h))
        .map(str::to_string)
}

/// After a card changed: its old photo goes at once when the card dropped or changed it (or went), unless
/// something else still uses that file or it's someone else's.
pub fn photo_gone(
    s: &Store,
    person: &str,
    before: Option<&str>,
    now: Option<&str>,
) -> rusqlite::Result<bool> {
    let Some(old) = before.filter(|b| Some(*b) != now) else {
        return Ok(false);
    };
    let still: i64 = s.db.query_row(
        "SELECT (SELECT COUNT(*) FROM file_refs WHERE hash = ?1)
          + (SELECT COUNT(*) FROM file_people WHERE hash = ?1 AND person != ?2)
          + (SELECT COUNT(*) FROM files WHERE hash = ?1 AND owner != ?2)",
        rusqlite::params![old, person],
        |r| r.get(0),
    )?;
    if still > 0 {
        return Ok(false);
    }
    s.drop_file(old)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_s_id_is_its_owner_s() {
        assert_eq!(id_for("per_abcdefgh"), "mycard-per_abcdefgh");
        assert!(is_card_id("mycard", "mycard-per_abcdefgh"));
        assert!(!is_card_id("contacts", "mycard-per_abcdefgh"));
        assert!(crate::join::COLLECTIONS.contains(&COLL));
    }

    #[test]
    fn only_name_and_photo_are_on_by_themselves() {
        assert!(
            empty(&Value::Null) && empty(&serde_json::json!([])) && empty(&serde_json::json!(" "))
        );
        assert!(!empty(&serde_json::json!([{ "number": "0491 570 006" }])));
        assert!(named(Some(&serde_json::json!({ "given": "Alex" }))));
        assert!(!named(Some(&serde_json::json!({ "given": "" }))));
    }
}
