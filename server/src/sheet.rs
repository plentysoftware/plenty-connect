//! The family emergency sheet (0.36.3, K15, `emergency-sheet` in hello.features; the redesign's page 39): one page
//! with who to call first, the doctor, each person's allergies and where the water main is, printed or saved as a
//! PDF on the phone (Plenty Core's `plenty_ui::printed`). Admins keep the household's lines; each person picks their
//! own lines (an allergy, a medicine), shown with their name. Everyone at home reads it, and a guest only once an
//! admin gives it to them.
//!
//! - **Offline copy, on by default:** the Plenty Connect app keeps the last sheet it read on the phone, so it opens
//!   with no internet. Turned off, phones drop their copy at their next look.
//! - **Public link, off by default:** turned on, anyone with the link reads the sheet in a browser (the same page as
//!   other public links, `/link#…`), read only. Turned off, the link stops at once; a new link replaces the old one.
//!
//! Kept in `meta`, sealed like every meta value: `emergency-sheet` (the household's groups and the two switches),
//! `emergency-sheet-link` (the link, when on) and `sheet-mine:<person>` (a person's own lines), so the data folder's
//! shape doesn't change. Routes: everyone `GET` and `PUT /api/v1/mine/sheet`; admins `GET` and `PUT
//! /api/v1/web/sheet` and `PUT /api/v1/web/sheet/settings`; the link through `GET /api/v1/public`.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::jsstr::{collapse, js_len, js_string};
use crate::store::Store;
use plenty_crypto::encoding::{b64u, same, sha256};
use serde_json::{json, Value};

const KEY: &str = "emergency-sheet";
const LINK: &str = "emergency-sheet-link";
/// The most groups on a sheet.
const MOST_GROUPS: usize = 12;
/// The most household lines in one group.
const MOST_LINES: usize = 30;
/// The most lines one person adds.
const MOST_MINE: usize = 10;
/// The longest a heading or a line's side may be.
const MOST_CHARS: usize = 120;
/// The four groups every sheet starts with (Plenty Core's `printed::starting_groups`, in the same words).
const STARTING: [(&str, &str, &str); 4] = [
    ("call", "CALL FIRST", ""),
    ("doctor", "DOCTOR", ""),
    ("allergies", "ALLERGIES", "each person chose"),
    ("water", "WATER MAIN", ""),
];

const BAD_GROUPS: &str = "Send the sheet's groups as a list, up to 12, each with a heading.";
const BAD_LINES: &str = "A group can have up to 30 lines.";
const BAD_MINE: &str = "You can add up to 10 lines of your own.";
const BAD_GROUP: &str = "Pick one of the sheet's groups for each line.";
const NOT_GIVEN: &str = "The emergency sheet hasn't been given to you.";
const GUESTS_READ: &str = "Guests can read the sheet but can't add to it.";

fn too_long() -> HttpError {
    HttpError::new(
        400,
        "too-long",
        format!("Keep each line under {MOST_CHARS} characters."),
    )
}

/// One side of a line, or a heading: one line of words, trimmed.
fn words(v: Option<&Value>) -> Result<String, HttpError> {
    let t = collapse(&js_string(v));
    if js_len(&t) > MOST_CHARS {
        return Err(too_long());
    }
    Ok(t)
}

/// The household's part, with the starting groups when nothing is kept yet.
fn kept(s: &Store) -> Result<Value, HttpError> {
    let k = s.meta_get(KEY)?.filter(Value::is_object);
    Ok(k.unwrap_or_else(|| {
        let groups: Vec<Value> = STARTING
            .iter()
            .map(|(id, h, n)| json!({ "id": id, "heading": h, "note": n, "lines": [] }))
            .collect();
        json!({ "groups": groups })
    }))
}

fn flag_or(v: &Value, name: &str, or: bool) -> bool {
    v.get(name).and_then(Value::as_bool).unwrap_or(or)
}

/// Whether phones keep a copy (on unless turned off).
fn offline(k: &Value) -> bool {
    flag_or(k, "offline", true)
}

fn groups(k: &Value) -> Vec<Value> {
    k.get("groups")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn mine_key(person: &str) -> String {
    format!("sheet-mine:{person}")
}

/// A person's own lines: `[{ group, left, right }]`.
fn mine_of(s: &Store, person: &str) -> Result<Vec<Value>, HttpError> {
    let m = s.meta_get(&mine_key(person))?;
    Ok(
        m.and_then(|m| m.get("lines").and_then(Value::as_array).cloned())
            .unwrap_or_default(),
    )
}

/// The whole sheet as it prints: the household's lines, then each person's own under the group they picked
/// ("Leo: peanuts"), people in name order. Someone who left is never on it.
fn assembled(s: &Store) -> Result<Value, HttpError> {
    let k = kept(s)?;
    let mut gs = groups(&k);
    let mut people = s.people()?;
    people.retain(|p| p.gone.is_none());
    people.sort_by_key(|p| p.name.to_lowercase());
    for p in &people {
        for l in mine_of(s, &p.id)? {
            let group = js_string(l.get("group"));
            let Some(g) = gs
                .iter_mut()
                .find(|g| g.get("id").and_then(Value::as_str) == Some(group.as_str()))
            else {
                continue;
            };
            let left = js_string(l.get("left"));
            let line = json!({
                "left": if left.is_empty() { p.name.clone() } else { format!("{}: {left}", p.name) },
                "right": js_string(l.get("right")),
                "who": p.id,
            });
            if let Some(list) = g.get_mut("lines").and_then(Value::as_array_mut) {
                list.push(line);
            }
        }
    }
    let house = s
        .house()?
        .and_then(|h| h.get("name").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| "Home".into());
    Ok(json!({ "household": house, "groups": gs, "changed": k.get("changed") }))
}

/// The link, when it's on.
fn link_token(s: &Store) -> Result<Option<String>, HttpError> {
    let l = s.meta_get(LINK)?;
    Ok(l.and_then(|l| l.get("token").and_then(Value::as_str).map(str::to_string)))
}

/// Whether a public link's token is the sheet's (compared by hash).
pub fn is_link(s: &Store, token: &str) -> Result<bool, HttpError> {
    let Some(t) = link_token(s)? else {
        return Ok(false);
    };
    Ok(same(&sha256(t.as_bytes()), &sha256(token.as_bytes())))
}

/// What the public link shows: the sheet, read only.
pub fn public_view(s: &Store) -> Result<Value, HttpError> {
    let mut a = assembled(s)?;
    if let Some(gs) = a.get_mut("groups").and_then(Value::as_array_mut) {
        for g in gs {
            if let Some(lines) = g.get_mut("lines").and_then(Value::as_array_mut) {
                for l in lines {
                    if let Some(o) = l.as_object_mut() {
                        o.remove("who");
                    }
                }
            }
        }
    }
    let name = format!(
        "{} · emergency sheet",
        a.get("household").and_then(Value::as_str).unwrap_or("Home")
    );
    if let Some(o) = a.as_object_mut() {
        o.insert("kind".into(), json!("sheet"));
        o.insert("name".into(), json!(name));
        o.insert("write".into(), json!(false));
    }
    Ok(a)
}

/// Whether this person may read the sheet: everyone, and a guest it was given to.
fn may_read(s: &Store, person: &str) -> Result<bool, HttpError> {
    Ok(crate::guests::sheet_given(s, person, s.clock.now())?.unwrap_or(true))
}

/// `GET /api/v1/mine/sheet`: `{ household, groups, changed, offline, public, mine, admin }`. `mine` is this person's
/// own lines, to change them.
pub fn mine_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let person = c.device()?.person.clone();
    let s = c.app.store()?;
    if !may_read(&s, &person)? {
        return Err(HttpError::new(403, "not-given", NOT_GIVEN));
    }
    let k = kept(&s)?;
    let mut out = assembled(&s)?;
    let guest = crate::guests::is_guest(&s, &person)?;
    if let Some(o) = out.as_object_mut() {
        o.insert("offline".into(), json!(offline(&k)));
        o.insert("public".into(), json!(link_token(&s)?.is_some()));
        o.insert("mine".into(), json!(mine_of(&s, &person)?));
        o.insert("admin".into(), json!(s.is_admin(&person)?));
        o.insert("guest".into(), json!(guest));
    }
    Ok(Answer::Json(out))
}

/// `PUT /api/v1/mine/sheet`: `{ lines: [{ group, left, right }] }`, this person's own lines (up to 10), each under
/// one of the sheet's groups. An empty list takes them all off.
pub fn mine_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let person = c.device()?.person.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    if crate::guests::is_guest(&s, &person)? {
        return Err(HttpError::new(403, "guest", GUESTS_READ));
    }
    let empty = Vec::new();
    let asked = c
        .body
        .get("lines")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    if asked.len() > MOST_MINE {
        return Err(HttpError::new(400, "lines", BAD_MINE));
    }
    let ids: Vec<String> = groups(&kept(&s)?)
        .iter()
        .filter_map(|g| g.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();
    let mut lines = Vec::new();
    for l in asked {
        let group = js_string(l.get("group"));
        if !ids.contains(&group) {
            return Err(HttpError::new(400, "group", BAD_GROUP));
        }
        let (left, right) = (words(l.get("left"))?, words(l.get("right"))?);
        if left.is_empty() && right.is_empty() {
            continue;
        }
        lines.push(json!({ "group": group, "left": left, "right": right }));
    }
    let n = lines.len();
    s.meta_set(
        &mine_key(&person),
        &json!({ "lines": lines, "changed": app.clock.now() }),
    )?;
    s.note("sheet-mine", &json!({ "person": person, "lines": n }))?;
    drop(s);
    mine_get(c)
}

/// What admins see: the household's groups (to change), the switches and the link.
fn web_out(s: &Store) -> Result<Value, HttpError> {
    let k = kept(s)?;
    let house = s.house()?;
    let link = link_token(s)?.and_then(|t| {
        crate::publiclinks::public_base(house.as_ref()).map(|b| format!("{b}/link#{t}"))
    });
    let mut people = Vec::new();
    for p in s.people()?.into_iter().filter(|p| p.gone.is_none()) {
        let n = mine_of(s, &p.id)?.len();
        if n > 0 {
            people.push(json!({ "id": p.id, "name": p.name, "lines": n }));
        }
    }
    Ok(json!({
        "groups": groups(&k),
        "offline": offline(&k),
        "public": link_token(s)?.is_some(),
        "link": link,
        "people": people,
        "sheet": assembled(s)?,
        "most": { "groups": MOST_GROUPS, "lines": MOST_LINES, "mine": MOST_MINE, "chars": MOST_CHARS },
    }))
}

/// `GET /api/v1/web/sheet` (admins).
pub fn web_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    Ok(Answer::Json(web_out(&s)?))
}

/// `PUT /api/v1/web/sheet` (admins): `{ groups: [{ id?, heading, note?, lines: [{ left, right }] }] }`, the
/// household's groups in order (up to 12, 30 lines each). A group without an id is new. A group taken off takes
/// everyone's own lines under it off the sheet too (they're kept, and come back if a group with its id does).
pub fn web_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let asked = c.body.get("groups").and_then(Value::as_array);
    let Some(asked) = asked.filter(|a| a.len() <= MOST_GROUPS) else {
        return Err(HttpError::new(400, "groups", BAD_GROUPS));
    };
    let mut gs: Vec<Value> = Vec::new();
    for g in asked {
        let heading = words(g.get("heading"))?;
        if heading.is_empty() {
            return Err(HttpError::new(400, "groups", BAD_GROUPS));
        }
        let given = js_string(g.get("id"));
        let ok_id = !given.is_empty()
            && given.len() <= 24
            && given
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        let id = if ok_id {
            given
        } else {
            format!("grp_{}", b64u(&plenty_crypto::keys::random_bytes(6)))
        };
        if gs
            .iter()
            .any(|x| x.get("id").and_then(Value::as_str) == Some(id.as_str()))
        {
            return Err(HttpError::new(400, "groups", BAD_GROUPS));
        }
        let empty = Vec::new();
        let ls = g.get("lines").and_then(Value::as_array).unwrap_or(&empty);
        if ls.len() > MOST_LINES {
            return Err(HttpError::new(400, "lines", BAD_LINES));
        }
        let mut lines = Vec::new();
        for l in ls {
            let (left, right) = (words(l.get("left"))?, words(l.get("right"))?);
            if !left.is_empty() || !right.is_empty() {
                lines.push(json!({ "left": left, "right": right }));
            }
        }
        gs.push(
            json!({ "id": id, "heading": heading, "note": words(g.get("note"))?, "lines": lines }),
        );
    }
    let mut k = kept(&s)?;
    let n = gs.len();
    crate::json::set(&mut k, "groups", Value::Array(gs));
    crate::json::set(&mut k, "changed", json!(app.clock.now()));
    s.meta_set(KEY, &k)?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note("sheet-changed", &json!({ "groups": n, "by": by }))?;
    Ok(Answer::Json(web_out(&s)?))
}

/// `PUT /api/v1/web/sheet/settings` (admins): `{ offline?, public?, newLink? }`. The offline copy is on unless
/// turned off; the public link is off unless turned on, and `newLink` replaces it (the old one stops at once).
pub fn web_settings(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let mut k = kept(&s)?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    if let Some(on) = c.body.get("offline").and_then(Value::as_bool) {
        crate::json::set(&mut k, "offline", json!(on));
        s.meta_set(KEY, &k)?;
        s.note("sheet-offline", &json!({ "on": on, "by": by }))?;
    }
    let public = c.body.get("public").and_then(Value::as_bool);
    let new_link = c.body.get("newLink").and_then(Value::as_bool) == Some(true);
    let has = link_token(&s)?.is_some();
    if public == Some(false) && has {
        s.db.execute("DELETE FROM meta WHERE k = ?", rusqlite::params![LINK])?;
        s.note("sheet-link-off", &json!({ "by": by }))?;
    } else if (public == Some(true) && !has) || (new_link && public != Some(false)) {
        let token = b64u(&plenty_crypto::keys::random_bytes(24));
        s.meta_set(LINK, &json!({ "token": token, "made": app.clock.now() }))?;
        s.note("sheet-link-on", &json!({ "by": by, "new": has }))?;
    }
    Ok(Answer::Json(web_out(&s)?))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_starts_with_core_s_four_groups() {
        let heads: Vec<&str> = STARTING.iter().map(|(_, h, _)| *h).collect();
        assert_eq!(heads, ["CALL FIRST", "DOCTOR", "ALLERGIES", "WATER MAIN"]);
        assert_eq!(STARTING[2].2, "each person chose");
        let long = "x".repeat(MOST_CHARS + 1);
        assert!(words(Some(&json!(long))).is_err());
        assert_eq!(
            words(Some(&json!("  Front  garden "))).unwrap(),
            "Front garden"
        );
        assert!(offline(&json!({})));
        assert!(!offline(&json!({ "offline": false })));
    }
}
