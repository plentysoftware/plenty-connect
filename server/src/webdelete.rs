//! Deleting data from the web page (0.35.5, Declan, 24 Dec 2026: "you can download data, but you can't delete it").
//! An admin deletes their own things, or the household's, per kind ("All my contacts") or one at a time where the
//! page lists them. Never another person's: only a thing's owner deletes it (the household's things belong to every
//! admin together, as everywhere else).
//!
//! Two ways, and the person picks one each time:
//! - **Everywhere** (`where: "everywhere"`): an ordinary delete, by the web page's hand. Phones are told at their next
//!   sync and take theirs off (into the app's bin where it has one), as for a delete made on another phone.
//!   Containers take their contents with them, as a phone's delete does.
//! - **From Plenty Connect only** (`where: "connect"`): the record goes from the server (into Recently deleted for 30
//!   days, as any delete), but phones keep their copies and never send them again:
//!   - its delete is never sent to a phone that hasn't said it understands it, so no phone takes its copy off;
//!   - the record is kept on the `dropped` list, and any later send of it, from any phone and any version of Plenty
//!     Core, is answered `ok` with `dropped: true` and not stored (an older Core counts `ok` as sent, and never sends
//!     it again);
//!   - a newer Core asks with `kept=1` (feature `delete-kept`) and gets the delete as `gone: "kept"`: it keeps its
//!     copy and marks it as only on this phone;
//!   - putting it back (Recently deleted), or anything else that makes the record live again, takes it off the list.
//!
//!   Something made again later on a phone has a new id, so it is new to the server and syncs as usual.
//!
//! Routes (web, admins only): `POST /api/v1/web/delete/preview` says exactly what would go, and
//! `POST /api/v1/web/delete` deletes it. Both take `{ colls: [..], ids?: [..], whose: "mine" | "household" }`. A
//! whole kind also needs `confirm: "DELETE"`.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::records::{cascade, children, container_kind, RecordRow, HOUSEHOLD};
use crate::store::Store;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

/// What has to be typed to delete a whole kind.
pub const CONFIRM: &str = "DELETE";
/// The most single things in one go.
const MAX_IDS: usize = 1000;
/// Who the web page's deletes are by, in a record's `by` (as the web page's other changes).
const BY_WEB: &str = "web";

/// Where a delete from the web page reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// The server only: phones keep theirs and never send them again.
    Connect,
    /// The server and every phone.
    Everywhere,
}

impl Reach {
    fn word(self) -> &'static str {
        match self {
            Reach::Connect => "connect",
            Reach::Everywhere => "everywhere",
        }
    }
}

/// The `dropped` list (`DATA.md`): records deleted from Plenty Connect only. Made when the store opens.
pub const TABLE: &str = "CREATE TABLE IF NOT EXISTS dropped (coll TEXT NOT NULL, id TEXT NOT NULL, rev INTEGER NOT NULL, at INTEGER NOT NULL, by TEXT, PRIMARY KEY (coll, id));
    CREATE INDEX IF NOT EXISTS dropped_rev ON dropped (rev);";

/// The rev a record was dropped at, when it's on the list.
pub fn dropped_rev(s: &Store, coll: &str, id: &str) -> rusqlite::Result<Option<i64>> {
    s.db.query_row(
        "SELECT rev FROM dropped WHERE coll = ? AND id = ?",
        params![coll, id],
        |r| r.get(0),
    )
    .optional()
}

/// Takes a record off the list (it's live again: put back, or made again by the server's own hand).
pub fn undrop(s: &Store, coll: &str, id: &str) -> rusqlite::Result<()> {
    s.db.execute(
        "DELETE FROM dropped WHERE coll = ? AND id = ?",
        params![coll, id],
    )?;
    Ok(())
}

fn row_of(r: &rusqlite::Row<'_>) -> rusqlite::Result<RecordRow> {
    Ok(RecordRow {
        coll: r.get("coll")?,
        id: r.get("id")?,
        owner: r.get("owner")?,
        share: r.get("share")?,
        rev: r.get("rev")?,
        deleted: r.get::<_, i64>("deleted")? != 0,
        updated: r.get("updated")?,
        by: r.get("by")?,
        data: r.get("data")?,
    })
}

/// What a delete asks for, checked.
struct Ask {
    colls: Vec<String>,
    ids: Option<Vec<String>>,
    owner: String,
}

fn strings(
    v: Option<&Value>,
    max: usize,
    code: &str,
    words: &str,
) -> Result<Option<Vec<String>>, HttpError> {
    let Some(v) = v.filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let Some(list) = v.as_array() else {
        return Err(HttpError::new(400, code, words));
    };
    if list.is_empty() || list.len() > max {
        return Err(HttpError::new(400, code, words));
    }
    let mut out = Vec::with_capacity(list.len());
    for x in list {
        let Some(t) = x.as_str() else {
            return Err(HttpError::new(400, code, words));
        };
        if !out.iter().any(|o: &String| o == t) {
            out.push(t.to_string());
        }
    }
    Ok(Some(out))
}

fn is_record_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'))
}

fn ask_of(c: &Ctx, s: &Store) -> Result<Ask, HttpError> {
    let me =
        c.me.as_ref()
            .map(|m| m.id.clone())
            .ok_or_else(|| HttpError::new(401, "auth", "Sign in again."))?;
    let colls = strings(
        c.body.get("colls"),
        crate::join::COLLECTIONS.len(),
        "colls",
        "Say which kinds of data to delete.",
    )?
    .unwrap_or_default();
    if colls.is_empty() {
        return Err(HttpError::new(
            400,
            "colls",
            "Say which kinds of data to delete.",
        ));
    }
    if !colls
        .iter()
        .all(|x| crate::join::COLLECTIONS.contains(&x.as_str()))
    {
        return Err(HttpError::new(
            404,
            "not-found",
            "There is no data of that kind.",
        ));
    }
    let ids = strings(
        c.body.get("ids"),
        MAX_IDS,
        "ids",
        "Pick up to 1000 things at a time.",
    )?;
    if let Some(ids) = &ids {
        if colls.len() != 1 || !ids.iter().all(|i| is_record_id(i)) {
            return Err(HttpError::new(
                400,
                "ids",
                "Pick things of one kind at a time.",
            ));
        }
    }
    let owner = match c.body.get("whose").and_then(Value::as_str) {
        None | Some("mine") => me,
        Some("household") if s.is_admin(&me)? => HOUSEHOLD.to_string(),
        Some("household") => {
            return Err(HttpError::new(
                403,
                "not-owner",
                "Only admins can delete the household's things.",
            ))
        }
        Some(_) => {
            return Err(HttpError::new(
                400,
                "whose",
                "Say whose data: yours, or the household's.",
            ))
        }
    };
    Ok(Ask { colls, ids, owner })
}

/// Whether the signed-in admin may delete this one: their own, or the household's.
fn may_delete(s: &Store, me: &str, r: &RecordRow) -> rusqlite::Result<bool> {
    Ok(r.owner == me || (r.owner == HOUSEHOLD && s.is_admin(me)?))
}

/// What's still inside a container that goes with it (as `Store::delete_contents` finds it).
fn contents_of(s: &Store, r: &RecordRow) -> rusqlite::Result<Vec<RecordRow>> {
    let Some(want) = cascade(&r.coll) else {
        return Ok(Vec::new());
    };
    let kind = s
        .read_data(r)
        .and_then(|d| d.get("kind").and_then(Value::as_str).map(str::to_string));
    if want.is_some() && kind.as_deref() != want {
        return Ok(Vec::new());
    }
    let Some((cc, field)) = children(&r.coll) else {
        return Ok(Vec::new());
    };
    let mut st = s.db.prepare("SELECT r.* FROM parents p JOIN records r ON r.coll = p.coll AND r.id = p.id WHERE p.coll = ? AND p.parent = ? AND r.deleted = 0")?;
    let kids: Vec<RecordRow> = st
        .query_map(params![cc, r.id], row_of)?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::new();
    for k in kids {
        if k.coll == r.coll && k.id == r.id {
            continue;
        }
        let Some(d) = s.read_data(&k) else { continue };
        let is_container =
            container_kind(cc).is_some_and(|ck| d.get("kind").and_then(Value::as_str) == Some(ck));
        if d.get(field).and_then(Value::as_str) != Some(r.id.as_str()) || is_container {
            continue;
        }
        out.push(k);
    }
    Ok(out)
}

/// Everything the delete takes: what was asked for, then what's inside it, each once.
fn targets(s: &Store, me: &str, ask: &Ask) -> Result<Vec<RecordRow>, HttpError> {
    let mut top: Vec<RecordRow> = Vec::new();
    match &ask.ids {
        Some(ids) => {
            let coll = ask.colls.first().cloned().unwrap_or_default();
            for id in ids {
                let Some(r) = s.get_record(&coll, id)?.filter(|r| !r.deleted) else {
                    return Err(HttpError::new(
                        404,
                        "not-found",
                        "One of those isn't on the server any more.",
                    ));
                };
                if !may_delete(s, me, &r)? {
                    return Err(HttpError::new(
                        403,
                        "not-owner",
                        "Only whoever it belongs to can delete it. Ask them to delete it in its app.",
                    ));
                }
                top.push(r);
            }
        }
        None => {
            for coll in &ask.colls {
                let mut st = s.db.prepare(
                    "SELECT * FROM records WHERE coll = ? AND owner = ? AND deleted = 0 ORDER BY rev",
                )?;
                let rows: Vec<RecordRow> = st
                    .query_map(params![coll, ask.owner], row_of)?
                    .collect::<rusqlite::Result<_>>()?;
                top.extend(rows);
            }
        }
    }
    let mut out: Vec<RecordRow> = Vec::with_capacity(top.len());
    let mut seen = std::collections::HashSet::new();
    for r in top {
        let inside = contents_of(s, &r)?;
        if seen.insert((r.coll.clone(), r.id.clone())) {
            out.push(r);
        }
        for k in inside {
            if seen.insert((k.coll.clone(), k.id.clone())) {
                out.push(k);
            }
        }
    }
    Ok(out)
}

/// Each kind's name and how many of it go, in the order asked, then what goes with them.
fn counts(ask: &Ask, rows: &[RecordRow]) -> (Vec<Value>, usize) {
    let mut order: Vec<String> = ask.colls.clone();
    for r in rows {
        if !order.contains(&r.coll) {
            order.push(r.coll.clone());
        }
    }
    let kinds = order
        .iter()
        .map(|c| {
            let n = rows.iter().filter(|r| r.coll == *c).count();
            let name = crate::webpeople::COLLECTION_NAMES
                .iter()
                .find(|(k, _)| *k == c.as_str())
                .map_or(c.as_str(), |(_, v)| *v);
            json!({ "c": c, "name": name, "count": n, "asked": ask.colls.contains(c) })
        })
        .collect();
    (kinds, rows.len())
}

/// `POST /api/v1/web/delete/preview`: exactly what a delete would take, nothing changed.
pub fn preview(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let ask = ask_of(c, &s)?;
    let me = c.me.as_ref().map(|m| m.id.clone()).unwrap_or_default();
    let rows = targets(&s, &me, &ask)?;
    let (kinds, total) = counts(&ask, &rows);
    let confirm = if ask.ids.is_none() {
        Value::String(CONFIRM.into())
    } else {
        Value::Null
    };
    Ok(Answer::Json(
        json!({ "kinds": kinds, "total": total, "confirm": confirm }),
    ))
}

/// Deletes these rows, one way or the other; gives how many went.
pub fn delete_rows(
    s: &Store,
    rows: &[RecordRow],
    reach: Reach,
    by: &str,
) -> rusqlite::Result<usize> {
    let now = s.clock.now();
    let mut n = 0;
    for r in rows {
        let rev = s.put_record(
            &r.coll,
            &r.id,
            &r.owner,
            &r.share,
            true,
            None,
            Some(by),
            false,
            None,
        )?;
        if reach == Reach::Connect {
            s.db.execute(
                "INSERT INTO dropped (coll, id, rev, at, by) VALUES (?, ?, ?, ?, ?)
                 ON CONFLICT(coll, id) DO UPDATE SET rev = excluded.rev, at = excluded.at, by = excluded.by",
                params![r.coll, r.id, rev, now, by],
            )?;
        }
        n += 1;
    }
    Ok(n)
}

/// Finds and deletes, inside the caller's transaction.
fn take(
    s: &Store,
    me: &str,
    ask: &Ask,
    reach: Reach,
) -> Result<(Vec<RecordRow>, usize), HttpError> {
    let rows = targets(s, me, ask)?;
    let n = delete_rows(s, &rows, reach, BY_WEB)?;
    Ok((rows, n))
}

/// `POST /api/v1/web/delete`: `{ colls, ids?, whose, where: "connect" | "everywhere", confirm }`.
pub fn delete(c: &mut Ctx) -> Result<Answer, HttpError> {
    let reach = match c.body.get("where").and_then(Value::as_str) {
        Some("connect") => Reach::Connect,
        Some("everywhere") => Reach::Everywhere,
        _ => {
            return Err(HttpError::new(
                400,
                "where",
                "Choose: delete from Plenty Connect only, or everywhere.",
            ))
        }
    };
    let app = c.app.clone();
    let mut s = app.store()?;
    let ask = ask_of(c, &s)?;
    if ask.ids.is_none() && c.body.get("confirm").and_then(Value::as_str) != Some(CONFIRM) {
        return Err(HttpError::new(
            400,
            "confirm",
            format!("Type {CONFIRM} to delete all of it."),
        ));
    }
    let me = c.me.as_ref().map(|m| m.id.clone()).unwrap_or_default();
    s.db.execute_batch("BEGIN IMMEDIATE")?;
    let done = take(&s, &me, &ask, reach);
    let (rows, n) = match done {
        Ok(x) => {
            s.db.execute_batch("COMMIT")?;
            x
        }
        Err(e) => {
            let _ = s.db.execute_batch("ROLLBACK");
            return Err(e);
        }
    };
    let (kinds, _) = counts(&ask, &rows);
    let whose = if ask.owner == HOUSEHOLD {
        "household"
    } else {
        "mine"
    };
    for k in &kinds {
        let count = k.get("count").and_then(Value::as_u64).unwrap_or(0);
        if count == 0 {
            continue;
        }
        s.note(
            "data-deleted",
            &json!({ "coll": k.get("c"), "count": count, "where": reach.word(), "whose": whose, "by": me }),
        )?;
    }
    Ok(Answer::Json(
        json!({ "ok": true, "deleted": n, "where": reach.word(), "kinds": kinds }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_confirm_word_and_the_two_ways() {
        assert_eq!(CONFIRM, "DELETE");
        assert_eq!(Reach::Connect.word(), "connect");
        assert_eq!(Reach::Everywhere.word(), "everywhere");
    }

    #[test]
    fn ids_are_checked_like_a_phones() {
        assert!(is_record_id("dev_abcdefgh.12"));
        assert!(!is_record_id(""));
        assert!(!is_record_id("a/b"));
        assert!(!is_record_id(&"x".repeat(129)));
    }

    #[test]
    fn the_list_table_is_one_row_per_record() {
        assert!(TABLE.contains("PRIMARY KEY (coll, id)"));
        assert!(TABLE.contains("CREATE TABLE IF NOT EXISTS dropped"));
    }
}
