//! Safety reset (0.36.0, F4): when someone you shared with shouldn't see your things any more. One request stops
//! all your sharing (each thing you shared goes back to only you, and your public and calendar links are switched
//! off) and signs out your other phones (this phone's apps stay). Nothing is deleted: you share again one thing at
//! a time. The admins see only that a reset happened, in the activity log, never what was shared.
//!
//! Routes (a phone, for its own person): `GET /api/v1/mine/safety-reset` (what it would do, with numbers, for the
//! confirm dialog) and `POST /api/v1/mine/safety-reset` `{ sharing?, phones? }` (both on unless sent as false).

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::Store;
use plenty_model::share::{Kind, Share};
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// My live things shared with anyone.
const SHARED: &str =
    "SELECT coll, id, share FROM records WHERE owner = ? AND deleted = 0 AND share != 'private'";
/// My links that are on.
const LINKS_ON: &str = "SELECT COUNT(*) FROM feeds WHERE owner = ? AND (off IS NULL OR off = 0)";
/// Switches my links off.
const LINKS_OFF: &str = "UPDATE feeds SET off = 1 WHERE owner = ? AND (off IS NULL OR off = 0)";

/// What a reset would do.
struct Plan {
    /// My shared things (collection, id).
    things: Vec<(String, String)>,
    /// The people who'd lose access.
    people: BTreeSet<String>,
    /// My links that are on.
    links: i64,
    /// My other phones' devices (each app on a phone is one).
    devices: Vec<String>,
    /// How many other phones.
    phones: usize,
}

fn row3(r: &rusqlite::Row<'_>) -> rusqlite::Result<(String, String, String)> {
    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
}

fn plan(s: &Store, me: &str, this: &str) -> Result<Plan, HttpError> {
    let rows: Vec<(String, String, String)> = {
        let mut st = s.db.prepare(SHARED)?;
        let r = st.query_map([me], row3)?;
        r.collect::<rusqlite::Result<_>>()?
    };
    let others: Vec<String> = s
        .people()?
        .into_iter()
        .map(|p| p.id)
        .filter(|p| p != me)
        .collect();
    let mut things = Vec::new();
    let mut people = BTreeSet::new();
    for (coll, id, share) in rows {
        let sh = Share::parse(Some(&share));
        if !sh.is_shared() {
            continue;
        }
        if sh.kind == Kind::Household {
            people.extend(others.iter().cloned());
        } else {
            let named = sh.people.iter().map(|(p, _)| p.clone());
            people.extend(named.filter(|p| p != me));
        }
        things.push((coll, id));
    }
    let links: i64 = s.db.query_row(LINKS_ON, params![me], |r| r.get(0))?;
    let here: BTreeSet<String> = s.same_device(this)?.into_iter().map(|d| d.id).collect();
    let mut devices = Vec::new();
    let mut groups = BTreeSet::new();
    for d in s.devices(false)? {
        if d.person != me || d.id == this || here.contains(&d.id) {
            continue;
        }
        groups.insert(d.grp.clone().unwrap_or_else(|| d.id.clone()));
        devices.push(d.id);
    }
    let phones = groups.len();
    Ok(Plan {
        things,
        people,
        links,
        devices,
        phones,
    })
}

/// What a safety reset can't do, said on its page (0.36.0, PRIV-02).
pub const LIMIT: &str = "This doesn't stop an admin. To be safe from an admin, leave this server.";

/// `GET /api/v1/mine/safety-reset`: `{ things, people, links, phones, limit }`, what a reset would do now, and
/// what it can't.
pub fn preview(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let s = app.store()?;
    let p = plan(&s, &dev.person, &dev.id)?;
    Ok(Answer::Json(json!({
        "things": p.things.len(),
        "people": p.people.len(),
        "links": p.links,
        "phones": p.phones,
        "limit": LIMIT,
    })))
}

/// `POST /api/v1/mine/safety-reset`: `{ sharing?, phones? }`. Gives what it did, in the same numbers.
pub fn reset(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let mut s = app.store()?;
    let sharing = c.body.get("sharing").and_then(Value::as_bool) != Some(false);
    let phones = c.body.get("phones").and_then(Value::as_bool) != Some(false);
    let p = plan(&s, &dev.person, &dev.id)?;
    let mut stopped = 0;
    let mut links = 0;
    if sharing {
        for (coll, id) in &p.things {
            let Some(row) = s.get_record(coll, id)? else {
                continue;
            };
            let data = s.read_data(&row);
            s.put_record(
                coll,
                id,
                &row.owner,
                "private",
                false,
                data.as_ref(),
                Some("safety-reset"),
                false,
                None,
            )?;
            stopped += 1;
        }
        links = s.db.execute(LINKS_OFF, params![dev.person])?;
    }
    let mut signed_out = 0;
    let mut other_apps = 0;
    if phones {
        for d in &p.devices {
            if s.remove_device(d)? {
                signed_out += 1;
            }
        }
        // 0.36.2 (K2): other calendar and contacts apps are signed out too (their app passwords go)
        other_apps = crate::dav::forget(&s, &dev.person)?;
    }
    let detail = json!({
        "person": dev.person,
        "things": stopped,
        "links": links,
        "devices": signed_out,
        "otherApps": other_apps,
    });
    s.note("safety-reset", &detail)?;
    if stopped > 0 {
        crate::push::changed(&app, &s, &dev.id);
    }
    Ok(Answer::Json(json!({
        "ok": true,
        "things": stopped,
        "people": if sharing { p.people.len() } else { 0 },
        "links": links,
        "phones": if phones { p.phones } else { 0 },
        "otherApps": other_apps,
    })))
}

/// `GET /api/v1/mine/phones` (0.36.0, PRIV-02): `{ phones: [{ id, name, app, added, this }] }`, every phone on the
/// server in this person's name, newest first, so they're told about each one joined as them.
pub fn phones(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let s = app.store()?;
    let mut out = Vec::new();
    for d in s.devices(false)?.into_iter().rev() {
        if d.person == dev.person {
            let mut row = json!({ "id": d.id, "name": d.name, "app": d.app, "added": d.added });
            crate::json::set(&mut row, "this", Value::Bool(d.id == dev.id));
            out.push(row);
        }
    }
    Ok(Answer::Json(json!({ "phones": out })))
}
