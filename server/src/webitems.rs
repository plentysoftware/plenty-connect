//! The household's own things on the web page (`src/api.mjs`): calendars, notes, to-do lists and family contacts
//! made there, Plenty Warranty's reminder settings, the share choices, the words for who something is shared with,
//! and what the web page may show (only what's for everyone).

use crate::api::{Answer, Ctx};
use crate::error::{server_error, HttpError};
use crate::jsstr::{js_len, js_slice, js_string, js_trim};
use crate::records::{parent_ref, RecordRow, HOUSEHOLD};
use crate::store::Store;
use crate::web::clean_name;
use plenty_crypto::encoding::b64u;
use plenty_model::share::{Kind, Right, Share};
use serde_json::{json, Map, Value};

/// What can have a public link (`LINKABLE`).
pub const LINKABLE: [&str; 3] = ["calendars", "notes", "todo"];
const WARRANTY_DEFAULTS: &str = "household.warranty-defaults";

fn json(v: Value) -> Result<Answer, HttpError> {
    Ok(Answer::Json(v))
}

/// "a", "a and b", "a, b and c" (`listNames`).
fn list_names(xs: &[String]) -> String {
    match xs {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Who something is shared with, in words (`shareLabel`).
pub fn share_label(s: &Store, owner: &str, share: &str) -> Result<String, HttpError> {
    let n: Map<String, Value> = s
        .people()?
        .into_iter()
        .map(|p| (p.id, Value::String(p.name)))
        .collect();
    let name = |id: &str, dflt: &str| {
        n.get(id)
            .and_then(Value::as_str)
            .unwrap_or(dflt)
            .to_string()
    };
    let sh = Share::parse(Some(share));
    Ok(match sh.kind {
        Kind::Household => {
            let base = format!(
                "Everyone in the household ({})",
                if sh.view { "view only" } else { "can edit" }
            );
            let usual = if sh.view { Right::View } else { Right::Edit };
            let ex: Vec<String> = sh
                .people
                .iter()
                .filter(|(_, r)| *r != usual)
                .map(|(p, _)| name(p, "someone"))
                .collect();
            if ex.is_empty() {
                base
            } else {
                format!(
                    "{base}, {} {}",
                    list_names(&ex),
                    if sh.view { "can edit" } else { "view only" }
                )
            }
        }
        Kind::People => {
            let edit: Vec<String> = sh
                .people
                .iter()
                .filter(|(_, r)| *r == Right::Edit)
                .map(|(p, _)| name(p, "someone"))
                .collect();
            let view: Vec<String> = sh
                .people
                .iter()
                .filter(|(_, r)| *r != Right::Edit)
                .map(|(p, _)| name(p, "someone"))
                .collect();
            let mut parts = Vec::new();
            if !edit.is_empty() {
                parts.push(format!("{} (can edit)", list_names(&edit)));
            }
            if !view.is_empty() {
                parts.push(format!("{} (view only)", list_names(&view)));
            }
            parts.join(", ")
        }
        Kind::Private => match owner {
            HOUSEHOLD => "Only admins".into(),
            "ha" => "Nobody (no one has Home Assistant)".into(),
            o => format!("Only {}", name(o, "them")),
        },
    })
}

/// Ids with a public link that works (`linkedIds`).
fn linked_ids(s: &Store, coll: &str) -> Result<Vec<String>, HttpError> {
    let mut st = s.db.prepare(
        "SELECT id FROM feeds WHERE coll = ? AND off IS NULL AND (expires IS NULL OR expires > ?)",
    )?;
    let r = st.query_map(rusqlite::params![coll, s.clock.now()], |r| r.get(0))?;
    Ok(r.collect::<rusqlite::Result<_>>()?)
}

/// The only collections the web page ever names or shows (0.35.0, Declan's web page rule: data is there to be
/// downloaded and synced, not shown, except where sharing with the family or publicly makes sense): family and
/// view-only calendars and their events, family contacts, and the household's notes and to-do lists (the four kinds
/// the web page itself makes). Every other app's records, shared with the household or not, are only counted and
/// downloaded. Public pages (Bookmarks' folders and RSS, Find's share-for-a-while link, public links) are their own.
pub const WEB_SHOWN: [&str; 5] = ["calendars", "events", "contacts", "notes", "todo"];

/// What the web page may show (`shownBy`): from an allowed collection (`WEB_SHOWN`), and shared with the household,
/// the household's own, or given a public link (and what's in those). Anything private, shared with just some people,
/// or from any other app is never named or shown.
pub fn shown(
    s: &Store,
    coll: &str,
    r: &RecordRow,
    data: Option<&Value>,
) -> Result<bool, HttpError> {
    // 0.32.0 to 0.34.0 listed what was never shown (Little Joey, Code Scanner, News, Find, Refuel, the private-only
    // collections, Wallet's ID cards); 0.35.0 turns it round: only what's allowed is shown
    if !WEB_SHOWN.contains(&coll) {
        return Ok(false);
    }
    let sh = Share::parse(Some(&r.share));
    if sh.kind == Kind::Household || (sh.kind == Kind::Private && r.owner == HOUSEHOLD) {
        return Ok(true);
    }
    if LINKABLE.contains(&coll) && linked_ids(s, coll)?.contains(&r.id) {
        return Ok(true);
    }
    match parent_ref(coll, data) {
        Some((pc, pid)) if LINKABLE.contains(&pc.as_str()) => {
            Ok(linked_ids(s, &pc)?.contains(&pid))
        }
        _ => Ok(false),
    }
}

pub fn item_of(s: &Store, coll: &str, id: &str) -> Result<RecordRow, HttpError> {
    let r = s
        .get_record(coll, id)?
        .filter(|r| !r.deleted && r.owner == HOUSEHOLD)
        .ok_or_else(|| {
            HttpError::new(
                404,
                "not-found",
                "That isn't one of the household's things.",
            )
        })?;
    if !shown(s, coll, &r, s.read_data(&r).as_ref())? {
        return Err(HttpError::new(
            403,
            "hidden",
            "That is only shared with some people, so it isn't shown here. Open it in its app.",
        ));
    }
    Ok(r)
}

/// A contact's name in words (`nameText`).
pub fn name_text(n: Option<&Value>) -> String {
    match n {
        Some(Value::Object(o)) => {
            let d = o
                .get("display")
                .map(|v| js_string(Some(v)))
                .filter(|s| !s.is_empty());
            d.unwrap_or_else(|| {
                ["given", "family"]
                    .iter()
                    .filter_map(|k| o.get(*k))
                    .filter(|v| crate::web::truthy(v))
                    .map(|v| js_string(Some(v)))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
        }
        other => js_string(other),
    }
}

/// Phone numbers or emails as words (`textsOf`).
pub fn texts_of(v: Option<&Value>, key: &str) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|x| {
                    if x.is_object() {
                        x.get(key).cloned().unwrap_or(Value::Null)
                    } else {
                        x.clone()
                    }
                })
                .filter(|x| !x.is_null() && x != &json!(""))
                .map(|x| js_string(Some(&x)))
                .collect()
        })
        .unwrap_or_default()
}

pub fn color_of(c: Option<&Value>) -> Option<String> {
    let s = c?.as_str()?;
    (s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| s.to_uppercase())
}

fn kind_prefix(coll: &str) -> Result<&'static str, HttpError> {
    match coll {
        "calendars" => Ok("cal"),
        "notes" => Ok("note"),
        "todo" => Ok("list"),
        "contacts" => Ok("fam"),
        _ => Err(HttpError::new(
            404,
            "not-found",
            "The household can make calendars, notes, to-do lists and contacts.",
        )),
    }
}

fn pick<'a>(b: &'a Value, k: &str, old: Option<&'a Value>, ok: &str) -> Option<&'a Value> {
    b.get(k)
        .filter(|v| !v.is_null())
        .or_else(|| old.and_then(|o| o.get(ok)).filter(|v| !v.is_null()))
}

/// Each kind's record as the web page makes or changes it (`ITEM_KINDS[...].make`).
fn make(coll: &str, b: &Value, old: Option<&Value>) -> Result<Value, HttpError> {
    let mut d = old.and_then(Value::as_object).cloned().unwrap_or_default();
    match coll {
        "calendars" => {
            d.insert(
                "name".into(),
                json!(clean_name(pick(b, "name", old, "name"), "calendar name")?),
            );
            let color = color_of(b.get("color"))
                .map(Value::String)
                .or_else(|| {
                    old.and_then(|o| o.get("color"))
                        .filter(|v| !v.is_null())
                        .cloned()
                })
                .unwrap_or(json!("#3A8F5C"));
            d.insert("color".into(), color);
            d.insert("kind".into(), json!("household"));
        }
        "notes" => {
            let t = b
                .get("title")
                .filter(|v| !v.is_null())
                .or_else(|| b.get("name").filter(|v| !v.is_null()))
                .or_else(|| old.and_then(|o| o.get("title")).filter(|v| !v.is_null()));
            let title: String = clean_name(t, "note title")?
                .chars()
                .map(|c| if "\\/:*?\"<>|".contains(c) { '-' } else { c })
                .collect();
            let text = js_string(pick(b, "text", old, "text"));
            if js_len(&text) > 500_000 {
                return Err(HttpError::new(413, "text", "That note is too long."));
            }
            let tags = match b.get("tags").and_then(Value::as_array) {
                Some(a) => json!(a
                    .iter()
                    .map(|x| js_string(Some(x)))
                    .take(30)
                    .collect::<Vec<_>>()),
                None => old
                    .and_then(|o| o.get("tags"))
                    .filter(|v| !v.is_null())
                    .cloned()
                    .unwrap_or(json!([])),
            };
            d.insert("title".into(), json!(title));
            d.insert("path".into(), json!(format!("Household/{title}.md")));
            d.insert("text".into(), json!(text));
            d.insert("tags".into(), tags);
            d.insert("household".into(), json!(true));
        }
        "todo" => {
            let name = clean_name(pick(b, "name", old, "name"), "list name")?;
            d.insert("kind".into(), json!("list"));
            d.insert("name".into(), json!(name));
            d.insert("list".into(), json!(name));
            let color = color_of(b.get("color"))
                .map(Value::String)
                .or_else(|| {
                    old.and_then(|o| o.get("color"))
                        .filter(|v| !v.is_null())
                        .cloned()
                })
                .unwrap_or(Value::Null);
            d.insert("color".into(), color);
            if let Some(sh) = b.get("shopping").filter(|v| !v.is_null()) {
                d.insert("shopping".into(), json!(sh == &json!(true)));
            }
        }
        "contacts" => {
            let strs = |v: Option<&Value>, max: usize| -> Option<Vec<String>> {
                v.and_then(Value::as_array).map(|a| {
                    a.iter()
                        .map(|x| js_trim(&js_string(Some(x))).to_string())
                        .filter(|x| !x.is_empty())
                        .take(10)
                        .map(|x| js_slice(&x, max))
                        .collect()
                })
            };
            let given_name = b
                .get("name")
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or_else(|| json!(name_text(old.and_then(|o| o.get("name")))));
            let display = clean_name(Some(&given_name), "name")?;
            let (given, family) = display
                .split_once(' ')
                .map_or((display.clone(), String::new()), |(g, f)| {
                    (g.to_string(), f.to_string())
                });
            let phones = strs(b.get("phones"), 40)
                .unwrap_or_else(|| texts_of(old.and_then(|o| o.get("phones")), "number"));
            let emails = strs(b.get("emails"), 120)
                .unwrap_or_else(|| texts_of(old.and_then(|o| o.get("emails")), "address"));
            d.insert(
                "name".into(),
                json!({ "display": display, "given": given, "family": family }),
            );
            d.insert(
                "phones".into(),
                json!(phones
                    .iter()
                    .map(|n| json!({ "type": "mobile", "number": n }))
                    .collect::<Vec<_>>()),
            );
            d.insert(
                "emails".into(),
                json!(emails
                    .iter()
                    .map(|a| json!({ "type": "home", "address": a }))
                    .collect::<Vec<_>>()),
            );
            let notes = match b.get("notes").filter(|v| !v.is_null()) {
                Some(n) => json!(js_slice(&js_string(Some(n)), 5000)),
                None => old
                    .and_then(|o| o.get("notes"))
                    .filter(|v| !v.is_null())
                    .cloned()
                    .unwrap_or(json!("")),
            };
            d.insert("notes".into(), notes);
            d.insert("family".into(), json!(true));
        }
        _ => return Err(server_error()),
    }
    Ok(Value::Object(d))
}

/// `shareIn`: the share asked for (checked), or the default.
fn share_in(s: &Store, share: Option<&Value>, dflt: &str) -> Result<String, HttpError> {
    match share.filter(|v| !v.is_null()) {
        None => Ok(dflt.to_string()),
        Some(v) => {
            let parsed = Share::parse(Some(&js_string(Some(v))));
            if parsed.kind == Kind::People && parsed.people.is_empty() {
                return Err(HttpError::new(
                    400,
                    "share",
                    "Pick at least one person to share with.",
                ));
            }
            for (id, _) in &parsed.people {
                if s.person(id)?.is_none() {
                    return Err(HttpError::new(
                        400,
                        "share",
                        "One of those people isn't on this server any more.",
                    ));
                }
            }
            Ok(parsed.format())
        }
    }
}

fn by(c: &Ctx) -> String {
    c.dev
        .as_ref()
        .map_or_else(|| "web".to_string(), |d| d.id.clone())
}

/// `POST /api/v1/web/items/<coll>`: a new household calendar, note, list or contact.
pub fn create(c: &mut Ctx) -> Result<Answer, HttpError> {
    let coll = c.m.first().cloned().unwrap_or_default();
    let prefix = kind_prefix(&coll)?;
    let app = c.app.clone();
    let mut s = app.store()?;
    let data = make(&coll, &c.body, None)?;
    let id = format!("{prefix}_{}", b64u(&plenty_crypto::keys::random_bytes(9)));
    let share = share_in(&s, c.body.get("share"), "household")?;
    let rev = s.put_record(
        &coll,
        &id,
        HOUSEHOLD,
        &share,
        false,
        Some(&data),
        Some(&by(c)),
        false,
        None,
    )?;
    let me = c.me.as_ref().map(|m| m.id.clone()).unwrap_or_default();
    s.note(
        "household-item",
        &json!({ "coll": coll, "id": id, "by": me }),
    )?;
    let label = share_label(&s, HOUSEHOLD, &share)?;
    json(json!({ "id": id, "rev": rev, "share": share, "label": label }))
}

/// `GET /api/v1/web/items/<coll>/<id>`.
pub fn read(c: &mut Ctx) -> Result<Answer, HttpError> {
    let coll = c.m.first().cloned().unwrap_or_default();
    let id = c.m.get(1).cloned().unwrap_or_default();
    kind_prefix(&coll)?;
    let s = c.app.store()?;
    let r = item_of(&s, &coll, &id)?;
    let d = s.read_data(&r).unwrap_or(json!({}));
    let mut data = d.clone();
    if coll == "contacts" {
        crate::json::set(&mut data, "name", json!(name_text(d.get("name"))));
        crate::json::set(
            &mut data,
            "phones",
            json!(texts_of(d.get("phones"), "number")),
        );
        crate::json::set(
            &mut data,
            "emails",
            json!(texts_of(d.get("emails"), "address")),
        );
    }
    let label = share_label(&s, &r.owner, &r.share)?;
    if coll == "notes" && d.get("locked").is_some_and(crate::web::truthy) {
        crate::json::set(&mut data, "text", Value::Null);
        return json(
            json!({ "id": r.id, "share": r.share, "label": label, "data": data, "locked": true, "updated": r.updated }),
        );
    }
    json(
        json!({ "id": r.id, "share": r.share, "label": label, "data": data, "updated": r.updated }),
    )
}

/// `PATCH /api/v1/web/items/<coll>/<id>`.
pub fn update(c: &mut Ctx) -> Result<Answer, HttpError> {
    let coll = c.m.first().cloned().unwrap_or_default();
    let id = c.m.get(1).cloned().unwrap_or_default();
    kind_prefix(&coll)?;
    let app = c.app.clone();
    let s = app.store()?;
    let r = item_of(&s, &coll, &id)?;
    let old = s.read_data(&r);
    if coll == "notes"
        && old
            .as_ref()
            .and_then(|o| o.get("locked"))
            .is_some_and(crate::web::truthy)
    {
        return Err(HttpError::new(
            409,
            "locked",
            "That note is locked in Plenty Notes, so it can only be changed there.",
        ));
    }
    let data = make(&coll, &c.body, old.as_ref())?;
    let share = share_in(&s, c.body.get("share"), &r.share)?;
    let rev = s.put_record(
        &coll,
        &r.id,
        HOUSEHOLD,
        &share,
        false,
        Some(&data),
        Some(&by(c)),
        false,
        None,
    )?;
    let label = share_label(&s, HOUSEHOLD, &share)?;
    json(json!({ "ok": true, "rev": rev, "share": share, "label": label }))
}

/// `DELETE /api/v1/web/items/<coll>/<id>`: a calendar takes its events, a list its to-dos.
pub fn remove(c: &mut Ctx) -> Result<Answer, HttpError> {
    let coll = c.m.first().cloned().unwrap_or_default();
    let id = c.m.get(1).cloned().unwrap_or_default();
    kind_prefix(&coll)?;
    let app = c.app.clone();
    let s = app.store()?;
    let r = item_of(&s, &coll, &id)?;
    let who = by(c);
    let mut n = 0;
    if coll == "calendars" {
        n += s.delete_contents("calendars", &r.id, &who)?;
    }
    if coll == "todo" {
        let d = s.read_data(&r).unwrap_or(json!({}));
        let list_name = d.get("name").cloned().unwrap_or(Value::Null);
        let rows: Vec<RecordRow> = {
            let mut st = s
                .db
                .prepare("SELECT * FROM records WHERE coll = 'todo' AND deleted = 0 ORDER BY id")?;
            let it = st.query_map([], |row| {
                Ok(RecordRow {
                    coll: row.get("coll")?,
                    id: row.get("id")?,
                    owner: row.get("owner")?,
                    share: row.get("share")?,
                    rev: row.get("rev")?,
                    deleted: row.get::<_, i64>("deleted")? != 0,
                    updated: row.get("updated")?,
                    by: row.get("by")?,
                    data: row.get("data")?,
                })
            })?;
            it.collect::<rusqlite::Result<_>>()?
        };
        for t in rows {
            let td = s.read_data(&t).unwrap_or(Value::Null);
            let in_it = td.get("listId").and_then(Value::as_str) == Some(r.id.as_str())
                || (t.owner == HOUSEHOLD
                    && td.get("list").is_some()
                    && td.get("list") == Some(&list_name));
            if t.id != r.id && td.get("kind").and_then(Value::as_str) != Some("list") && in_it {
                s.put_record(
                    "todo",
                    &t.id,
                    &t.owner,
                    &t.share,
                    true,
                    None,
                    Some(&who),
                    false,
                    None,
                )?;
                n += 1;
            }
        }
    }
    s.put_record(
        &coll,
        &r.id,
        HOUSEHOLD,
        &r.share,
        true,
        None,
        Some(&who),
        false,
        None,
    )?;
    json(json!({ "ok": true, "removed": n }))
}

/// Plenty Warranty's reminder settings for everyone, tidied (`warrantyDefaults`).
fn warranty_defaults(b: &Value) -> Value {
    let int = |k: &str, lo: f64, hi: f64, d: i64| {
        let n = crate::jsstr::js_number(b.get(k).unwrap_or(&Value::Null));
        let n = if b.get(k).is_none() { f64::NAN } else { n };
        #[allow(clippy::cast_possible_truncation)]
        if n.fract() == 0.0 && n >= lo && n <= hi {
            json!(n as i64)
        } else {
            json!(d)
        }
    };
    let remind = match b.get("remind").and_then(Value::as_array) {
        Some(a) => {
            let mut v: Vec<i64> = Vec::new();
            for x in a {
                let n = crate::jsstr::js_number(x);
                #[allow(clippy::cast_possible_truncation)]
                if n.fract() == 0.0 && (0.0..=365.0).contains(&n) && !v.contains(&(n as i64)) {
                    v.push(n as i64);
                }
            }
            v.sort_by(|x, y| y.cmp(x));
            v.truncate(6);
            json!(v)
        }
        None => json!([30, 7]),
    };
    json!({
        "kind": "defaults", "name": "Reminder settings for everyone", "remind": remind,
        "hour": int("hour", 0.0, 23.0, 9), "soonDays": int("soonDays", 1.0, 365.0, 30), "expired": b.get("expired") != Some(&Value::Bool(false)),
        "claimDays": int("claimDays", 0.0, 365.0, 14), "newPlace": if b.get("newPlace") == Some(&json!("household")) { "household" } else { "private" },
        "defaultMonths": int("defaultMonths", 1.0, 1200.0, 12),
    })
}

/// `GET /api/v1/web/warranty-defaults`.
pub fn warranty_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let r = s
        .get_record("warranties", WARRANTY_DEFAULTS)?
        .filter(|r| !r.deleted);
    let data = r.as_ref().and_then(|r| s.read_data(r)).unwrap_or(json!({}));
    json(json!({ "defaults": warranty_defaults(&data), "set": r.is_some() }))
}

/// `PUT /api/v1/web/warranty-defaults`.
pub fn warranty_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let data = warranty_defaults(&c.body);
    let rev = s.put_record(
        "warranties",
        WARRANTY_DEFAULTS,
        HOUSEHOLD,
        "household:view",
        false,
        Some(&data),
        Some(&by(c)),
        false,
        None,
    )?;
    json(json!({ "defaults": data, "rev": rev }))
}

/// `GET /api/v1/web/shares`: who can be picked, and the words for each choice.
pub fn shares(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let people: Vec<Value> = s
        .people()?
        .iter()
        .filter(|p| p.gone.is_none())
        .map(crate::people::Person::out)
        .collect();
    json(json!({
        "people": people,
        "choices": [
            { "share": "private", "label": "Only admins" },
            { "share": "household:view", "label": "Everyone in the household (view only)" },
            { "share": "household", "label": "Everyone in the household (can change)" },
        ],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_listed_as_people_say_them() {
        assert_eq!(list_names(&["a".into()]), "a");
        assert_eq!(
            list_names(&["a".into(), "b".into(), "c".into()]),
            "a, b and c"
        );
        assert_eq!(
            name_text(Some(&json!({"given": "Ann", "family": "Lee"}))),
            "Ann Lee"
        );
        assert_eq!(
            texts_of(Some(&json!([{"number": "1"}, "2", "", null])), "number"),
            vec!["1".to_string(), "2".to_string()]
        );
    }
}
