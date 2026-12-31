//! Guests with an end date (0.36.2, K14, `guests` in hello.features). A guest is someone on the server for a while:
//! a babysitter, a house-sitter, a visiting relative. They never see household shares. They see their own things and
//! the things on their allow list, each with the right it was given (View only or Can change), and nothing else.
//!
//! - **The allow list** is kept per guest, `{ c, id, right }`. Only someone who can change a thing may put it on, and
//!   the server checks that when it's added. A calendar on it covers that calendar's events, those added later too
//!   (and a list its items, a folder what's in it). It's checked by record id wherever a guest reads or writes:
//!   sync, the totals, history, calendar links and files. A guest's download is only ever their own things.
//! - **The end date:** once it passes, every request from the guest's phones is refused (even where something still
//!   names them), and in the same step the allow list is deleted, the phones are disconnected and the guest goes to
//!   People's bin (their own things stay until an admin deletes them). Admins hear of it in the log, as
//!   `guest-ended`.
//! - **People:** a guest sees only themselves, whoever made them a guest and the owners of what they've been given.
//!   Guests take no part in household messages.
//!
//! Kept in `meta` as `guest:<person>` (`{ ends, made, by, sees, sheet }`), so the data folder's shape doesn't change.
//! Routes: admins `GET` and `POST /api/v1/web/guests`, `POST /api/v1/web/guests/<id>/end` and (0.36.3, the emergency
//! sheet) `PUT /api/v1/web/guests/<id>/sheet`; anyone who can change a thing `GET /api/v1/guests/on?c=&id=`, `POST
//! /api/v1/guests/<id>/sees` and `DELETE /api/v1/guests/<id>/sees?c=&id=`.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::records::children;
use crate::store::Store;
use crate::weblists::record_label;
use plenty_model::share::Right;
use rusqlite::params;
use serde_json::{json, Value};

/// The longest a guest can be given (a year).
const MOST_DAYS: i64 = 366;
const DAY: i64 = 86_400_000;
/// The most things on one guest's list.
const MOST_SEES: usize = 100;
/// Things a guest can never be given: they're only ever their owner's.
const PRIVATE_ONLY: [&str; 4] = ["budget", "mailsettings", "health", "cycle"];

const BAD_ENDS: &str = "Choose an end date from tomorrow to a year away.";
const BAD_RIGHT: &str = "Give each thing View only (view) or Can change (edit).";
const NOT_YOURS: &str = "You can only give a guest something you can change.";
const NO_GUEST: &str = "That person isn't a guest on this server.";
const GUEST_OVER: &str = "That guest's time is over.";
const TOO_MANY: &str = "A guest can be given up to 100 things.";
const NAME_TAKEN: &str =
    "Someone on this server already has that name. Use another, like adding an initial.";
const NOT_SHAREABLE: &str = "That's only ever its owner's: it can't be given to a guest.";

/// The meta key of a guest's details.
fn key(person: &str) -> String {
    format!("guest:{person}")
}

/// Whether this person is a guest (has been, even if their time is over).
pub fn is_guest(s: &Store, person: &str) -> rusqlite::Result<bool> {
    let n: i64 = s.db.query_row(
        "SELECT COUNT(*) FROM meta WHERE k = ?",
        params![key(person)],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// A guest's details, or `None` for someone who isn't one.
fn kept(s: &Store, person: &str) -> rusqlite::Result<Option<Value>> {
    if !is_guest(s, person)? {
        return Ok(None);
    }
    Ok(Some(s.meta_get(&key(person))?.unwrap_or(Value::Null)))
}

/// Whether a guest's time is over (no end date kept counts as over).
fn over(g: &Value, now: i64) -> bool {
    g.get("ends")
        .and_then(Value::as_i64)
        .is_none_or(|e| e <= now)
}

/// Whether this person is a guest whose time is over: then everything they ask is refused.
pub fn ended(s: &Store, person: &str, now: i64) -> rusqlite::Result<bool> {
    Ok(kept(s, person)?.is_some_and(|g| over(&g, now)))
}

/// Whether a guest was given the emergency sheet (K15) and their time isn't over; `None` for someone who isn't a
/// guest (everyone else reads it).
pub fn sheet_given(s: &Store, person: &str, now: i64) -> rusqlite::Result<Option<bool>> {
    Ok(kept(s, person)?.map(|g| !over(&g, now) && g.get("sheet") == Some(&Value::Bool(true))))
}

/// A right from its word.
fn right_of(w: &str) -> Option<Right> {
    match w {
        "view" => Some(Right::View),
        "edit" => Some(Right::Edit),
        _ => None,
    }
}

/// A guest's allow list: (collection, id, right).
fn sees_of(g: &Value) -> Vec<(String, String, Right)> {
    let empty = Vec::new();
    let list = g.get("sees").and_then(Value::as_array).unwrap_or(&empty);
    let mut out = Vec::new();
    for x in list {
        let c = x.get("c").and_then(Value::as_str).unwrap_or("");
        let id = x.get("id").and_then(Value::as_str).unwrap_or("");
        let r = x.get("right").and_then(Value::as_str).and_then(right_of);
        if let Some(r) = r {
            out.push((c.to_string(), id.to_string(), r));
        }
    }
    out
}

/// What a guest may do with one thing: the right it was given, the right of the calendar, list or folder it's in
/// if that was given, or `None` (also for anyone who isn't a guest, and for a guest whose time is over).
pub fn right(s: &Store, person: &str, coll: &str, id: &str) -> rusqlite::Result<Option<Right>> {
    // 0.36.3 (X7): a person's own card is never a guest's, whatever their list says
    if crate::mycard::is_card_id(coll, id) {
        return Ok(None);
    }
    let Some(g) = kept(s, person)? else {
        return Ok(None);
    };
    if over(&g, s.clock.now()) {
        return Ok(None);
    }
    let sees = sees_of(&g);
    if let Some((_, _, r)) = sees.iter().find(|(c, i, _)| c == coll && i == id) {
        return Ok(Some(*r));
    }
    // a thing inside one on the list: a calendar's events, a list's items, a folder's notes
    let inside = |c: &String| children(c).is_some_and(|(cc, _)| cc == coll);
    let holders: Vec<_> = sees.iter().filter(|(c, _, _)| inside(c)).collect();
    if holders.is_empty() {
        return Ok(None);
    }
    let Some(row) = s.get_record(coll, id)? else {
        return Ok(None);
    };
    // (something deleted is read from the copy kept of it, so a guest's phone hears it went)
    let data = match s.read_data(&row) {
        Some(d) => d,
        None => {
            let last = s.versions(coll, id)?.into_iter().next();
            last.map_or(Value::Null, |v| v.data)
        }
    };
    for (pc, pid, r) in holders {
        let field = children(pc).map_or("", |(_, f)| f);
        let folder = crate::bookmarks::folder_parent(coll, &data);
        let named = data.get(field).and_then(Value::as_str).map(str::to_string);
        if folder.or(named).as_deref() == Some(pid.as_str()) {
            return Ok(Some(*r));
        }
    }
    Ok(None)
}

/// Who a guest sees on the server: themselves, whoever made them a guest and the owners of what they've been given.
/// `None` for someone who isn't a guest (they see everyone).
pub fn people_seen(s: &Store, person: &str) -> rusqlite::Result<Option<Vec<String>>> {
    let Some(g) = kept(s, person)? else {
        return Ok(None);
    };
    let mut out = vec![person.to_string()];
    if let Some(by) = g.get("by").and_then(Value::as_str) {
        out.push(by.to_string());
    }
    for (c, id, _) in sees_of(&g) {
        if let Some(r) = s.get_record(&c, &id)? {
            out.push(r.owner);
        }
    }
    out.sort_unstable();
    out.dedup();
    Ok(Some(out))
}

/// A thing given to a guest or taken back, and what's inside it (a calendar's events…): each gets a new change
/// number, so the guest's phone hears of it on its next sync. Taken back, the guest's phone is told it's gone
/// (`gone: "unshared"`); given again, it isn't.
fn touch(s: &Store, guest: &str, coll: &str, id: &str, taken: bool) -> rusqlite::Result<()> {
    let mut all = vec![(coll.to_string(), id.to_string())];
    if let Some((cc, _)) = children(coll) {
        let mut st =
            s.db.prepare("SELECT id FROM parents WHERE coll = ? AND parent = ?")?;
        let it = st.query_map(params![cc, id], |r| r.get::<_, String>(0))?;
        for k in it {
            all.push((cc.to_string(), k?));
        }
    }
    for (c, i) in all {
        let rev = s.next_rev()?;
        let n = s.db.execute(
            "UPDATE records SET rev = ? WHERE coll = ? AND id = ?",
            params![rev, c, i],
        )?;
        if n == 0 {
            continue;
        }
        if taken {
            s.db.execute(
                "INSERT INTO hidden (coll, id, person, rev) VALUES (?, ?, ?, ?) ON CONFLICT(coll, id, person) DO UPDATE SET rev = excluded.rev",
                params![c, i, guest, rev],
            )?;
        } else {
            s.db.execute(
                "DELETE FROM hidden WHERE coll = ? AND id = ? AND person = ?",
                params![c, i, guest],
            )?;
        }
    }
    Ok(())
}

/// Whether someone is shown to a person who sees only `seen` (`None`: everyone).
pub fn shown(seen: Option<&[String]>, id: &str) -> bool {
    seen.is_none_or(|s| s.iter().any(|x| x == id))
}

/// One thing someone asked to give a guest, checked: it's there, they can change it and it can be shared.
fn checked(s: &Store, me: &str, x: &Value) -> Result<(String, String, Right), HttpError> {
    let c = crate::jsstr::js_string(x.get("c"));
    let id = crate::jsstr::js_string(x.get("id"));
    let words = crate::jsstr::js_string(x.get("right"));
    let r = right_of(&words).ok_or_else(|| HttpError::new(400, "right", BAD_RIGHT))?;
    if PRIVATE_ONLY.contains(&c.as_str()) {
        return Err(HttpError::new(400, "private-only", NOT_SHAREABLE));
    }
    // 0.36.3 (X7): a person's own card is for the household only
    if crate::mycard::is_card_id(&c, &id) {
        return Err(HttpError::new(
            400,
            "mycard",
            "A card is only for the people at home, never a guest.",
        ));
    }
    let row = s.get_record(&c, &id)?.filter(|r| !r.deleted);
    let Some(row) = row else {
        return Err(HttpError::new(403, "not-yours", NOT_YOURS));
    };
    if is_guest(s, me)? || !s.can_edit(me, &row.owner, &row.share)? {
        return Err(HttpError::new(403, "not-yours", NOT_YOURS));
    }
    Ok((c, id, r))
}

/// Puts a guest's list back, tidy.
fn keep_sees(
    s: &Store,
    person: &str,
    mut g: Value,
    sees: &[(String, String, Right)],
) -> rusqlite::Result<()> {
    let list: Vec<Value> = sees
        .iter()
        .map(|(c, id, r)| json!({ "c": c, "id": id, "right": r.as_str() }))
        .collect();
    crate::json::set(&mut g, "sees", Value::Array(list));
    s.meta_set(&key(person), &g)
}

/// A guest as the admins see them.
fn out(s: &Store, person: &str, g: &Value, now: i64) -> Result<Value, HttpError> {
    let p = s.person(person)?;
    let name = p.as_ref().map(|p| p.name.clone());
    let by = g.get("by").and_then(Value::as_str).unwrap_or("");
    let by_name = s.person(by)?.map(|p| p.name);
    let mut sees = Vec::new();
    for (c, id, r) in sees_of(g) {
        let label = match s.get_record(&c, &id)? {
            Some(row) => s.read_data(&row).map(|d| record_label(&c, &d)),
            None => None,
        };
        sees.push(json!({ "c": c, "id": id, "right": r.as_str(), "label": label }));
    }
    let ends = g.get("ends").and_then(Value::as_i64);
    Ok(json!({
        "id": person, "name": name, "ends": ends, "ended": over(g, now), "made": g.get("made"),
        "by": by, "byName": by_name, "sees": sees, "gone": p.and_then(|p| p.gone),
        "sheet": g.get("sheet") == Some(&Value::Bool(true)),
    }))
}

/// `GET /api/v1/web/guests` (admins): `{ guests }`, each with their end date and what they've been given.
pub fn list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let now = app.clock.now();
    let mut guests = Vec::new();
    for p in s.people()? {
        if let Some(g) = kept(&s, &p.id)? {
            guests.push(out(&s, &p.id, &g, now)?);
        }
    }
    Ok(Answer::Json(
        json!({ "guests": guests, "mostDays": MOST_DAYS }),
    ))
}

/// `POST /api/v1/web/guests` (admins): `{ name, ends, sees: [{ c, id, right }], sheet? }` (`sheet`: the emergency
/// sheet, K15, off unless ticked). Someone new on the server as a
/// guest until `ends` (ms, from a day to a year away), given only what's listed (each something the admin can
/// change). `{ guest, code, link, expires }`: the code joins their phone (the QR code), for 15 minutes.
pub fn make(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    let me = c.me.clone().ok_or_else(crate::error::server_error)?;
    let name = crate::web::clean_name(c.body.get("name"), "name")?;
    let ends = c.body.get("ends").and_then(Value::as_i64);
    let soonest = now + DAY;
    let latest = now + MOST_DAYS * DAY;
    let Some(ends) = ends.filter(|e| (soonest..=latest).contains(e)) else {
        return Err(HttpError::new(400, "ends", BAD_ENDS));
    };
    let empty = Vec::new();
    let asked = c.body.get("sees").and_then(Value::as_array);
    let asked = asked.unwrap_or(&empty);
    if asked.len() > MOST_SEES {
        return Err(HttpError::new(400, "sees", TOO_MANY));
    }
    let mut sees: Vec<(String, String, Right)> = Vec::new();
    for x in asked {
        let one = checked(&s, &me.id, x)?;
        if !sees.iter().any(|x| x.0 == one.0 && x.1 == one.1) {
            sees.push(one);
        }
    }
    if s.name_taken(&name, None)? {
        return Err(HttpError::new(409, "name-taken", NAME_TAKEN));
    }
    let p = s.add_person(&name, false)?;
    let p = p.ok_or_else(crate::error::server_error)?;
    s.meta_set(&format!("role:{}", p.id), &json!("guest"))?;
    let sheet = c.body.get("sheet") == Some(&Value::Bool(true));
    let g = json!({ "ends": ends, "made": now, "by": me.id, "sheet": sheet });
    keep_sees(&s, &p.id, g, &sees)?;
    crate::ha::person_added(&s, &p.id)?;
    let detail = json!({ "person": p.id, "ends": ends, "things": sees.len(), "by": me.id });
    s.note("guest-added", &detail)?;
    // the owners of what she was given hear of it, as with any share
    for (c, id, _) in &sees {
        let owner = s.get_record(c, id)?.map(|r| r.owner);
        if let Some(o) = owner.filter(|o| *o != me.id) {
            crate::push::to_person(&app, &s, &o);
        }
    }
    let code = plenty_crypto::encoding::b64u(&plenty_crypto::keys::random_bytes(18));
    s.add_invite(&code, Some(p.id.as_str()), crate::web::INVITE_TTL)?;
    let h = s.house()?;
    let link = crate::web::join_link(&s, h.as_ref(), &code);
    let g = kept(&s, &p.id)?.unwrap_or(Value::Null);
    let guest = out(&s, &p.id, &g, now)?;
    let expires = now + crate::web::INVITE_TTL;
    Ok(Answer::Json(
        json!({ "guest": guest, "code": code, "link": link, "expires": expires }),
    ))
}

/// Ends a guest now: their list goes, their phones are disconnected and they go to People's bin.
fn end_now(s: &mut Store, person: &str, by: &str) -> Result<(), HttpError> {
    let Some(mut g) = kept(s, person)? else {
        return Ok(());
    };
    let now = s.clock.now();
    if !over(&g, now) {
        crate::json::set(&mut g, "ends", json!(now));
    }
    keep_sees(s, person, g, &[])?;
    if s.person(person)?.is_some_and(|p| p.gone.is_none()) {
        s.set_gone(person, None)?;
    }
    s.note("guest-ended", &json!({ "person": person, "by": by }))?;
    Ok(())
}

/// `POST /api/v1/web/guests/<id>/end` (admins): ends a guest's time now.
pub fn end(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    if !is_guest(&s, &id)? {
        return Err(HttpError::new(404, "not-found", NO_GUEST));
    }
    let me = c.me.clone().ok_or_else(crate::error::server_error)?;
    end_now(&mut s, &id, &me.id)?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `PUT /api/v1/web/guests/<id>/sheet` (admins): `{ on }`, gives a guest the emergency sheet (K15) or takes it back.
pub fn sheet(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    let Some(on) = c.body.get("on").and_then(Value::as_bool) else {
        return Err(HttpError::new(400, "on", "Send on: true or on: false."));
    };
    let mut g = guest_of(&s, &id, app.clock.now())?;
    crate::json::set(&mut g, "sheet", json!(on));
    s.meta_set(&key(&id), &g)?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note("guest-sheet", &json!({ "person": id, "on": on, "by": by }))?;
    let now = app.clock.now();
    Ok(Answer::Json(json!({ "guest": out(&s, &id, &g, now)? })))
}

/// The every-minute part: guests whose end date has passed are ended.
pub fn tick(s: &mut Store, now: i64) -> Result<usize, HttpError> {
    let mut due = Vec::new();
    for p in s.people()? {
        let Some(g) = kept(s, &p.id)? else {
            continue;
        };
        let open = !sees_of(&g).is_empty() || p.gone.is_none();
        if over(&g, now) && open {
            due.push(p.id);
        }
    }
    for p in &due {
        end_now(s, p, "the end date")?;
    }
    Ok(due.len())
}

/// The thing a phone asked about (`?c=&id=`), if they can change it.
fn thing(s: &Store, c: &Ctx, person: &str) -> Result<(String, String), HttpError> {
    let coll = c.q("c").unwrap_or("").to_string();
    let id = c.q("id").unwrap_or("").to_string();
    let row = s.get_record(&coll, &id)?.filter(|r| !r.deleted);
    let Some(row) = row else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That isn't on the server.",
        ));
    };
    if is_guest(s, person)? || !s.can_edit(person, &row.owner, &row.share)? {
        return Err(HttpError::new(403, "not-yours", NOT_YOURS));
    }
    Ok((coll, id))
}

/// `GET /api/v1/guests/on?c=&id=`: the guests given this thing (`{ guests: [{ id, name, ends, right }] }`), for its
/// share sheet ("Guest: Priya, until 12 Jan"), to someone who can change it.
pub fn on(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let s = app.store()?;
    let now = app.clock.now();
    let (coll, id) = thing(&s, c, &dev.person)?;
    let mut out = Vec::new();
    for p in s.people()? {
        let Some(g) = kept(&s, &p.id)? else {
            continue;
        };
        if over(&g, now) {
            continue;
        }
        let sees = sees_of(&g);
        let given = sees.iter().find(|(gc, gi, _)| *gc == coll && *gi == id);
        if let Some((_, _, r)) = given {
            let ends = g.get("ends").and_then(Value::as_i64);
            out.push(json!({ "id": p.id, "name": p.name, "ends": ends, "right": r.as_str() }));
        }
    }
    Ok(Answer::Json(json!({ "guests": out })))
}

/// The guest a phone named (`/api/v1/guests/<id>/…`), still a guest whose time isn't over.
fn guest_of(s: &Store, id: &str, now: i64) -> Result<Value, HttpError> {
    let Some(g) = kept(s, id)? else {
        return Err(HttpError::new(404, "not-found", NO_GUEST));
    };
    if over(&g, now) {
        return Err(HttpError::new(409, "ended", GUEST_OVER));
    }
    Ok(g)
}

/// `POST /api/v1/guests/<id>/sees`: `{ c, id, right }`: gives a guest one more thing, from someone who can change it
/// (the share sheet). `{ ok }`; giving it again changes the right.
pub fn give(c: &mut Ctx) -> Result<Answer, HttpError> {
    let gid = c.m.first().cloned().unwrap_or_default();
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    let g = guest_of(&s, &gid, app.clock.now())?;
    let (coll, id, r) = checked(&s, &dev.person, &c.body)?;
    let mut sees = sees_of(&g);
    sees.retain(|(gc, gi, _)| !(*gc == coll && *gi == id));
    if sees.len() >= MOST_SEES {
        return Err(HttpError::new(400, "sees", TOO_MANY));
    }
    sees.push((coll.clone(), id.clone(), r));
    keep_sees(&s, &gid, g, &sees)?;
    touch(&s, &gid, &coll, &id, false)?;
    let w = r.as_str();
    let detail = json!({ "person": gid, "c": coll, "id": id, "right": w, "by": dev.person });
    s.note("guest-given", &detail)?;
    crate::push::to_person(&app, &s, &gid);
    let owner = s.get_record(&coll, &id)?.map(|r| r.owner);
    if let Some(o) = owner.filter(|o| *o != dev.person) {
        crate::push::to_person(&app, &s, &o);
    }
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `DELETE /api/v1/guests/<id>/sees?c=&id=`: takes one thing off a guest's list, from someone who can change it.
pub fn take_back(c: &mut Ctx) -> Result<Answer, HttpError> {
    let gid = c.m.first().cloned().unwrap_or_default();
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    let g = guest_of(&s, &gid, app.clock.now())?;
    let (coll, id) = thing(&s, c, &dev.person)?;
    let mut sees = sees_of(&g);
    let before = sees.len();
    sees.retain(|(gc, gi, _)| !(*gc == coll && *gi == id));
    let taken = before - sees.len();
    keep_sees(&s, &gid, g, &sees)?;
    if taken > 0 {
        touch(&s, &gid, &coll, &id, true)?;
        let detail = json!({ "person": gid, "c": coll, "id": id, "by": dev.person });
        s.note("guest-taken-back", &detail)?;
    }
    Ok(Answer::Json(json!({ "ok": true, "taken": taken })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guest_list_keeps_only_view_or_change() {
        let g = json!({ "ends": 10, "sees": [
            { "c": "calendars", "id": "cal1", "right": "view" },
            { "c": "todo", "id": "l1", "right": "edit" },
            { "c": "todo", "id": "l2", "right": "admin" },
        ] });
        let sees = sees_of(&g);
        assert_eq!(sees.len(), 2);
        assert!(matches!(sees.first(), Some((_, _, Right::View))));
        assert!(over(&g, 10) && !over(&g, 9));
        assert!(over(&json!({}), 0), "no end date counts as over");
        assert!(right_of("admin").is_none());
    }
}
