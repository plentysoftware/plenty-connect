//! Plenty Budget's records (`src/budget.mjs`): always private, money as whole cents, kept under "<person id>.<id>".

use serde_json::{json, Value};

const KINDS: [&str; 7] = [
    "account", "category", "txn", "plan", "bill", "goal", "receipt",
];
const CENTS_MAX: i64 = 9_999_999_999_999;
const RECORD_MAX: usize = 16 * 1024;
const TEXT_MAX: usize = 200;
const ITEMS_MAX: usize = 200;
const PHOTOS_MAX: usize = 4;
const PHOTO_BYTES: i64 = 8 * 1024 * 1024;
const PHOTO_TYPES: [&str; 3] = ["image/jpeg", "image/png", "image/webp"];

/// The id a phone sends: 115 at most (`BUDGET_ID`).
pub fn is_budget_id(id: &str) -> bool {
    (1..=115).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'))
}

/// The id kept on the server (`budgetKey`).
pub fn budget_key(person: &str, id: &str) -> String {
    format!("{person}.{id}")
}

/// The id the phone knows (`budgetAppId`): "per_xxxxxxxx." taken off the front.
pub fn budget_app_id(id: &str) -> String {
    let p = id.get(..13);
    let is_person = p.is_some_and(|p| {
        p.starts_with("per_")
            && p.ends_with('.')
            && p.get(4..12).is_some_and(|t| {
                t.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            })
    });
    if is_person {
        id.get(13..).unwrap_or("").to_string()
    } else {
        id.to_string()
    }
}

fn cents(v: Option<&Value>) -> bool {
    v.and_then(Value::as_i64)
        .is_some_and(|n| (0..=CENTS_MAX).contains(&n))
        && v.and_then(Value::as_f64).is_some_and(|f| f.fract() == 0.0)
}

fn too_long(v: &Value, depth: usize) -> bool {
    match v {
        Value::String(s) => crate::jsstr::js_len(s) > TEXT_MAX,
        _ if depth > 4 => false,
        Value::Array(a) => a.iter().any(|x| too_long(x, depth + 1)),
        Value::Object(m) => m.values().any(|x| too_long(x, depth + 1)),
        _ => false,
    }
}

fn problem(error: &str, message: &str) -> Option<Value> {
    Some(json!({ "error": error, "message": message }))
}

/// What's wrong with a Budget record, as the answer's `{ error, message }`, or `None` (`budgetProblem`).
pub fn budget_problem(id: &str, data: &Value) -> Option<Value> {
    let Some(d) = data.as_object() else {
        return problem("no-data", "Send the record as an object.");
    };
    let Some(kind) = d
        .get("_kind")
        .and_then(Value::as_str)
        .filter(|k| KINDS.contains(k))
    else {
        return problem("bad", "That Budget record doesn't say what it is (_kind).");
    };
    if !id.starts_with(&format!("{kind}.")) {
        return problem(
            "bad",
            &format!("A Budget {kind}'s id starts with \"{kind}.\"."),
        );
    }
    let money = "Money is a whole number of cents, from 0 up to 9,999,999,999,999.";
    if kind == "receipt" {
        if ["image", "text", "hash"].iter().any(|k| d.contains_key(*k)) {
            return problem("bad", "A receipt's photos go in its files list. The picture itself and the text read off it are never kept here.");
        }
        if let Some(files) = d.get("files").filter(|f| !f.is_null()) {
            let Some(list) = files.as_array().filter(|l| l.len() <= PHOTOS_MAX) else {
                return problem(
                    "too-big",
                    &format!("A receipt can have up to {PHOTOS_MAX} photos."),
                );
            };
            for f in list {
                let ok = f.as_object().is_some_and(|f| {
                    f.get("hash")
                        .and_then(Value::as_str)
                        .is_some_and(crate::is_sha256)
                        && f.get("mime")
                            .and_then(Value::as_str)
                            .is_some_and(|m| PHOTO_TYPES.contains(&m))
                });
                if !ok {
                    return problem("bad", "A receipt's photo needs its file hash and to be a JPEG, PNG or WebP picture.");
                }
                if let Some(size) = f.get("size").filter(|s| !s.is_null()) {
                    if !size
                        .as_i64()
                        .is_some_and(|s| (0..=PHOTO_BYTES).contains(&s))
                        || size.as_f64().is_some_and(|x| x.fract() != 0.0)
                    {
                        return problem("too-big", "A receipt photo can be up to 8 MB.");
                    }
                }
            }
        }
        if let Some(items) = d.get("items").and_then(Value::as_array) {
            if items.len() > ITEMS_MAX {
                return problem(
                    "too-big",
                    &format!("A receipt can have up to {ITEMS_MAX} items."),
                );
            }
            for it in items {
                let Some(o) = it.as_object().filter(|o| {
                    !["image", "hash", "text", "files"]
                        .iter()
                        .any(|k| o.contains_key(*k))
                }) else {
                    return problem(
                        "bad",
                        "Each receipt item is just a name, an amount, a category and an account.",
                    );
                };
                if o.get("cents").is_some_and(|c| !c.is_null()) && !cents(o.get("cents")) {
                    return problem("bad", money);
                }
            }
        }
    }
    let fields: &[&str] = match kind {
        "account" => &["startCents"],
        "txn" => &["cents"],
        "plan" => &["cents", "typedSpent"],
        "bill" => &["cents"],
        "goal" => &["targetCents", "savedCents"],
        "receipt" => &["totalCents"],
        _ => &[],
    };
    for k in fields {
        if *k == "typedSpent" && d.get(*k).is_none_or(Value::is_null) {
            continue;
        }
        if d.contains_key(*k) && !cents(d.get(*k)) {
            return problem("bad", money);
        }
    }
    if too_long(data, 0) {
        return problem(
            "too-big",
            &format!("Text in Budget can be up to {TEXT_MAX} letters."),
        );
    }
    if crate::json::stringify(data).len() > RECORD_MAX {
        return problem(
            "too-big",
            "That Budget record is too big to keep (the most is 16 KB for one).",
        );
    }
    None
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn budget_records_as_budget_mjs_checks_them() {
        assert!(budget_problem(
            "account.a1",
            &json!({"_kind": "account", "startCents": 100})
        )
        .is_none());
        assert_eq!(
            budget_problem("txn.t1", &json!({"_kind": "txn", "cents": 1.5})).unwrap()["error"],
            "bad"
        );
        assert_eq!(
            budget_problem("goal.g1", &json!({"_kind": "account"})).unwrap()["error"],
            "bad"
        );
        assert!(budget_problem("plan.p1", &json!({"_kind": "plan", "typedSpent": null})).is_none());
        assert_eq!(budget_app_id("per_abcdefgh.account.a1"), "account.a1");
        assert_eq!(budget_app_id("account.a1"), "account.a1");
    }
}
