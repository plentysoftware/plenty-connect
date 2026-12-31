//! Each person's own card for the household (0.36.3, X7, `my-card` in hello.features): a record in `contacts` of
//! kind `mycard`, under the id `mycard-<their person id>` (Plenty Core's ids keep `<app>-per_xxxxxxxx` that person's
//! own). Everyone at home reads it through the normal sync and the instant sync (it's shared `household:view`,
//! whatever the phone asks); only its owner changes or deletes it; a guest never sees one, and never makes one.
//!
//! Only what the owner turned on is ever on the server: the name always, the photo unless `show.photo` is `false`,
//! and each other field (`phones`, `emails`, `addresses`, `org`, `birthday`) only with `show.<field>: true`. A card
//! carrying a field that's off is refused (`not-shown`), so an older or wrong app can't put more out than the owner
//! chose; the phone keeps the rest of its own card to itself.

use crate::store::Store;
use serde_json::Value;

/// The kind.
pub const KIND: &str = "mycard";
/// Its share, always: everyone at home may read it, nobody but its owner may change it.
pub const SHARE: &str = "household:view";
/// The fields that are off until the owner turns them on, in the vCard's names (`download::vcf`).
pub const FIELDS: [&str; 5] = ["phones", "emails", "addresses", "org", "birthday"];
/// What a card always may carry besides those.
const ALWAYS: [&str; 5] = ["kind", "name", "show", "updated", "uid"];

/// A person's card's id.
pub fn id_for(person: &str) -> String {
    format!("mycard-{person}")
}

/// Whether a contacts id is a card's (`mycard-per_xxxxxxxx`).
pub fn is_card_id(coll: &str, id: &str) -> bool {
    coll == "contacts" && id.starts_with("mycard-per_")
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
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_s_id_is_its_owner_s() {
        assert_eq!(id_for("per_abcdefgh"), "mycard-per_abcdefgh");
        assert!(is_card_id("contacts", "mycard-per_abcdefgh"));
        assert!(!is_card_id("notes", "mycard-per_abcdefgh"));
        assert!(!is_card_id("contacts", "dev_abcdefgh.c1"));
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
