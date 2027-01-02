//! The new family member pack (0.36.2, X18, `member-pack` in hello.features): an admin prepares someone once, in
//! three steps, and one QR code sets up their phone.
//!
//! 1. Name and role (Admin, Adult, Teen, Child or Carer, F1's presets).
//! 2. Simple mode on their phone (off by default), what of the admin's to share with them (each calendar or list
//!    with View only or Can change; something already shared with the household needs nothing), and the apps to
//!    offer.
//! 3. The QR code: an invite link for that person (K13: works once, ends in 48 hours).
//!
//! The person's phone hears its pack in hello's `you.pack` (`{ simple, apps }`), so it can turn on Simple mode and
//! offer those apps when it joins. Kept in `meta` as `pack:<person>`. Routes (admins): `GET` and
//! `POST /api/v1/web/member-pack`. 0.36.7 (`member-pack-person`): `person` makes a pack for someone already on the
//! server (their name and role stay theirs), so they get the same welcome and QR code.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::Store;
use plenty_model::share::{Kind, Right, Share};
use rusqlite::params;
use serde_json::{json, Value};

/// What can be shared from the pack: calendars and lists (as the approved page draws).
pub const KINDS: [&str; 2] = ["calendars", "todo"];
/// The most things shared from one pack.
const MOST: usize = 100;

const BAD_ROLE: &str = "Choose Admin, Adult, Teen, Child or Carer for them.";
const BAD_SIMPLE: &str = "Send simple: true or simple: false.";
const BAD_APPS: &str =
    "Send apps as a list of the apps to offer, from GET /api/v1/web/member-pack.";
const BAD_SHARE: &str =
    "Send share as a list of { c, id, right }: a calendar or list of yours, with view or edit.";
const NOT_YOURS: &str = "You can only share your own calendars and lists from here.";
const NO_PERSON: &str =
    "That person isn't on this server, or has been removed. Pick someone from People.";
const TAKEN: &str =
    "Someone on this server already has that name (or one that looks the same). Use another, like \
adding an initial.";

/// One thing to share, checked.
struct Give {
    c: String,
    id: String,
    right: Right,
    share: Share,
    household: bool,
}

/// A person's pack (`{ simple, apps, byName, shared }`), or null. `byName` is the admin who made it, `shared` the
/// names of what it gave them (0.36.4, A15: the welcome their phone shows; null and [] for a pack made before).
pub fn of(s: &Store, person: &str) -> Result<Value, HttpError> {
    let kept = s.meta_get(&format!("pack:{person}"))?;
    Ok(kept.map_or(Value::Null, |p| {
        json!({
            "simple": p.get("simple").cloned().unwrap_or(Value::Bool(false)),
            "apps": p.get("apps").cloned().unwrap_or(json!([])),
            "byName": p.get("byName").cloned().unwrap_or(Value::Null),
            "shared": p.get("shared").cloned().unwrap_or(json!([])),
        })
    }))
}

/// `GET /api/v1/web/member-pack`: what step 1 and 2 offer: `{ roles: [{ key, name, line }], apps: [{ key, name }],
/// kinds, hours }` (only the apps that are on).
pub fn get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let h = s.house()?;
    let roles: Vec<Value> = crate::roles::ROLES
        .iter()
        .map(|(k, n, l)| json!({ "key": k, "name": n, "line": l }))
        .collect();
    let apps: Vec<Value> = crate::apps::APPS
        .iter()
        .filter(|a| crate::apps::is_on(h.as_ref(), a.key))
        .map(|a| json!({ "key": a.key, "name": a.name }))
        .collect();
    let out = json!({ "roles": roles, "apps": apps, "kinds": KINDS, "hours": crate::invites::LASTS / 3_600_000 });
    Ok(Answer::Json(out))
}

/// Reads and checks what to share, all before anything changes.
fn gives(s: &Store, me: &str, v: Option<&Value>) -> Result<Vec<Give>, HttpError> {
    let items = match v {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(a)) if a.len() <= MOST => a,
        _ => return Err(HttpError::new(400, "share", BAD_SHARE)),
    };
    let mut out: Vec<Give> = Vec::new();
    for x in items {
        let c = x.get("c").and_then(Value::as_str).unwrap_or("");
        let id = x.get("id").and_then(Value::as_str).unwrap_or("");
        let right = match x.get("right").and_then(Value::as_str) {
            Some("edit") => Right::Edit,
            Some("view") => Right::View,
            _ => return Err(HttpError::new(400, "share", BAD_SHARE)),
        };
        if !KINDS.contains(&c) || id.is_empty() {
            return Err(HttpError::new(400, "share", BAD_SHARE));
        }
        if out.iter().any(|g| g.c == c && g.id == id) {
            continue;
        }
        let Some(r) = s.get_record(c, id)?.filter(|r| !r.deleted) else {
            return Err(HttpError::new(403, "not-yours", NOT_YOURS));
        };
        let share = Share::parse(Some(r.share.as_str()));
        // something shared with the household they see already (as it is: a household share is never narrowed here)
        let household = share.kind == Kind::Household;
        if r.owner != me && !household {
            return Err(HttpError::new(403, "not-yours", NOT_YOURS));
        }
        out.push(Give {
            c: c.into(),
            id: id.into(),
            right,
            share,
            household,
        });
    }
    Ok(out)
}

/// The apps to offer, checked against the ones that are on.
fn apps(s: &Store, v: Option<&Value>) -> Result<Vec<String>, HttpError> {
    let h = s.house()?;
    let list = match v {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(a)) => a,
        _ => return Err(HttpError::new(400, "apps", BAD_APPS)),
    };
    let mut out: Vec<String> = Vec::new();
    for a in list {
        let k = a.as_str().unwrap_or("");
        let known = crate::apps::APPS
            .iter()
            .any(|x| x.key == k && crate::apps::is_on(h.as_ref(), k));
        if !known {
            return Err(HttpError::new(400, "apps", BAD_APPS));
        }
        if !out.iter().any(|x| x == k) {
            out.push(k.to_string());
        }
    }
    Ok(out)
}

/// Someone already on the server to make a pack for (0.36.7): `None` without `person`; 400 `person` for someone
/// not on the server or removed.
fn existing(s: &Store, v: Option<&Value>) -> Result<Option<crate::people::Person>, HttpError> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let id = crate::jsstr::js_string(Some(v));
            match s.person(&id)? {
                Some(p) if p.gone.is_none() => Ok(Some(p)),
                _ => Err(HttpError::new(400, "person", NO_PERSON)),
            }
        }
    }
}

/// `POST /api/v1/web/member-pack`: `{ name, role, simple?, share?: [{ c, id, right }], apps?: [key] }`. Makes the
/// person, gives them what was ticked and makes their QR code: `{ person, role, shared, already, link, code, url }`
/// (`already`: things the household already sees). With `person` (0.36.7), the pack is for someone already on the
/// server: no `name` or `role` is read, and theirs stay as they are. Everything is checked first: 400 `name`,
/// `role`, `person`, `simple`, `share` or `apps`; 403 `not-yours`; 409 `name-taken` or `address`. Nothing changes
/// when any is refused.
pub fn make(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let me = c.me.clone().ok_or_else(crate::error::server_error)?;
    let mut s = app.store()?;
    let now = app.clock.now();
    let known = existing(&s, c.body.get("person"))?;
    let (name, role) = match &known {
        Some(p) => (p.name.clone(), crate::roles::of(&s, p)?),
        None => {
            let name = crate::web::clean_name(c.body.get("name"), "name")?;
            let role = crate::jsstr::js_string(c.body.get("role"));
            if !crate::roles::ROLES.iter().any(|(k, _, _)| *k == role) {
                return Err(HttpError::new(400, "role", BAD_ROLE));
            }
            (name, role)
        }
    };
    let simple = match c.body.get("simple") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        _ => return Err(HttpError::new(400, "simple", BAD_SIMPLE)),
    };
    let offer = apps(&s, c.body.get("apps"))?;
    let gives = gives(&s, &me.id, c.body.get("share"))?;
    if known.is_none() && s.name_taken(&name, None)? {
        return Err(HttpError::new(409, "name-taken", TAKEN));
    }
    crate::invites::has_address(&s)?;
    let p = match known {
        Some(p) => p,
        None => {
            let p = s
                .add_person(&name, role == "admin")?
                .ok_or_else(crate::error::server_error)?;
            crate::ha::person_added(&s, &p.id)?;
            if role != "admin" && role != "adult" {
                s.meta_set(&format!("role:{}", p.id), &Value::String(role.clone()))?;
            }
            p
        }
    };
    let mut shared = Vec::new();
    let mut already = Vec::new();
    // what the welcome on their phone names: everything they'll see from this pack
    let mut names: Vec<String> = Vec::new();
    for g in &gives {
        if let Some(d) = s.record_data(&g.c, &g.id)? {
            let label = crate::weblists::record_label(&g.c, &d);
            if !label.is_empty() {
                names.push(label);
            }
        }
    }
    for g in gives {
        if g.household {
            already.push(json!({ "c": g.c, "id": g.id }));
            continue;
        }
        let mut share = g.share;
        if share.kind != Kind::People {
            share = Share {
                kind: Kind::People,
                view: false,
                people: Vec::new(),
            };
        }
        share.people.retain(|(who, _)| *who != p.id);
        share.people.push((p.id.clone(), g.right));
        let rev = s.next_rev()?;
        s.db.execute(
            "UPDATE records SET share = ?, rev = ?, updated = ? WHERE coll = ? AND id = ?",
            params![share.format(), rev, now, g.c, g.id],
        )?;
        shared.push(json!({ "c": g.c, "id": g.id, "right": g.right.as_str() }));
    }
    s.meta_set(
        &format!("pack:{}", p.id),
        &json!({ "simple": simple, "apps": offer, "made": now, "by": me.id, "byName": me.name, "shared": names }),
    )?;
    s.note(
        "member-pack-made",
        &json!({ "person": p.id, "role": role, "shared": shared.len(), "by": me.id }),
    )?;
    // a link's role is only for someone new; an admin's or a guest's pack link says adult
    let link_role = if role == "admin" || role == "guest" {
        "adult"
    } else {
        role.as_str()
    };
    let link = crate::invites::new_link(
        &mut s,
        &name,
        link_role,
        Some(p.id.as_str()),
        Some(me.id.clone()),
        now,
    )?;
    if !shared.is_empty() {
        crate::push::changed(&app, &s, "");
    }
    let mut out = json!({ "person": p.out(), "role": role, "shared": shared, "already": already });
    for k in ["link", "code", "url"] {
        crate::json::set(&mut out, k, link.get(k).cloned().unwrap_or(Value::Null));
    }
    Ok(Answer::Json(out))
}
