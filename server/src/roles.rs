//! Roles with clear presets (0.36.0, F1; Adult by default): Admin, Adult, Teen, Child and Carer. Admin is the
//! person's admin flag as before (someone always has to be one); the others are kept in `meta` as `role:<person>`,
//! so the data folder's shape doesn't change and an older server just sees adults. A guest (with an end date) comes
//! with Add a guest (bundle 6), not from here.
//!
//! Routes: `PUT /api/v1/web/people/<id>/role` (admins), `GET /api/v1/web/roles` (admins: every person's role and
//! what each role means), and every phone hears its own in hello's `you.role`.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::people::Person;
use crate::store::Store;
use serde_json::{json, Map, Value};

/// The roles, in the order the pick-one list shows them, each with its line.
pub const ROLES: [(&str, &str, &str); 5] = [
    ("admin", "Admin", "Runs the server and the web page"),
    ("adult", "Adult", "Their own things; shares as they like"),
    ("teen", "Teen", "Like an adult; admins see their devices"),
    (
        "child",
        "Child",
        "Calls and texts family and an allowed list",
    ),
    ("carer", "Carer", "Helps one person with what they share"),
];

/// Whether someone in this role asks an adult before some things (a teen or a child: F6's requests).
pub fn needs_ok(role: &str) -> bool {
    role == "teen" || role == "child"
}

/// A guest's role can't be changed (0.36.2, K14): it comes with Add a guest and ends with its end date.
pub const GUEST_ROLE: &str =
    "A guest stays a guest until their end date. End it early, then add them again as someone new.";

/// A person's role: Guest for a guest (0.36.2, K14), Admin for an admin, else what an admin chose, else Adult.
pub fn of(s: &Store, p: &Person) -> Result<String, HttpError> {
    if crate::guests::is_guest(s, &p.id)? {
        return Ok("guest".into());
    }
    if p.admin {
        return Ok("admin".into());
    }
    let kept = s.meta_get(&format!("role:{}", p.id))?;
    let kept = kept.and_then(|v| v.as_str().map(str::to_string));
    Ok(match kept {
        Some(r) if ROLES.iter().any(|(k, _, _)| *k == r && r != "admin") => r,
        _ => "adult".into(),
    })
}

/// A person's role by their id ("adult" for someone not on the server).
pub fn of_id(s: &Store, id: &str) -> Result<String, HttpError> {
    match s.person(id)? {
        Some(p) => of(s, &p),
        None => Ok("adult".into()),
    }
}

/// `GET /api/v1/web/roles`: every person's role, and the roles with their lines.
pub fn list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let mut people = Map::new();
    for p in s.people()? {
        let r = of(&s, &p)?;
        people.insert(p.id.clone(), Value::String(r));
    }
    let roles: Vec<Value> = ROLES
        .iter()
        .map(|(k, name, line)| json!({ "id": k, "name": name, "line": line }))
        .collect();
    Ok(Answer::Json(
        json!({ "people": people, "roles": roles, "default": "adult" }),
    ))
}

/// `PUT /api/v1/web/people/<id>/role`: `{ role }`. Making someone Admin makes them an admin; any other role takes
/// admin away (never from the last admin).
pub fn put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    let me = c.me.clone().ok_or_else(crate::error::server_error)?;
    let Some(p) = s.person(&id)? else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That person isn't on this server any more.",
        ));
    };
    if crate::guests::is_guest(&s, &p.id)? {
        return Err(HttpError::new(409, "guest", GUEST_ROLE));
    }
    let want = crate::jsstr::js_string(c.body.get("role"));
    if !ROLES.iter().any(|(k, _, _)| *k == want) {
        return Err(HttpError::new(
            400,
            "role",
            "Choose Admin, Adult, Teen, Child or Carer for them.",
        ));
    }
    let was = of(&s, &p)?;
    if was == "admin" && want != "admin" && s.admins()?.len() <= 1 {
        return Err(HttpError::new(
            409,
            "last-admin",
            "Someone has to be an admin. Make someone else an admin first.",
        ));
    }
    if want == "admin" {
        if !p.admin {
            s.set_admin(&p.id, true)?;
            s.note("admin-added", &json!({ "person": p.id, "by": me.id }))?;
        }
        s.meta_set(&format!("role:{}", p.id), &Value::Null)?;
    } else {
        if p.admin {
            s.set_admin(&p.id, false)?;
            s.drop_sessions_of(&p.id)?;
            crate::passkeys::forget(&s, &p.id)?;
            crate::oidc::forget(&s, &p.id)?;
            s.note("admin-removed", &json!({ "person": p.id, "by": me.id }))?;
        }
        s.meta_set(&format!("role:{}", p.id), &Value::String(want.clone()))?;
    }
    if was != want {
        let detail = json!({ "person": p.id, "role": want, "by": me.id });
        s.note("role-changed", &detail)?;
    }
    Ok(Answer::Json(
        json!({ "ok": true, "person": p.id, "role": want }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_role_has_a_name_and_a_line() {
        for (k, name, line) in ROLES {
            assert!(!k.is_empty() && !name.is_empty() && !line.is_empty());
            assert!(!line.ends_with('.'), "{line}");
        }
        assert!(needs_ok("teen") && needs_ok("child"));
        for r in ["adult", "admin", "carer"] {
            assert!(!needs_ok(r), "{r}");
        }
    }
}
