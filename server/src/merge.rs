//! Move or merge one person's data into another's (0.36.2, K22, `merge-people` in hello.features), for when someone's
//! things ended up split across two people (an old account) or on the wrong person.
//!
//! - **What moves:** everything the first person owns (their deleted things too), their files and their phones, which
//!   then sync as the second person. The first person goes to People's recycle bin.
//! - **When both have the same thing** (same kind and name): keep both (the default), keep the newest, keep the
//!   target's, or pick each one. A thing not kept is deleted the usual way, into Recently deleted for 30 days.
//! - **Replace everything:** off unless chosen, and only with the typed word `REPLACE`: the target's own things are
//!   deleted first (into Recently deleted), then everything moves in.
//! - **Safety (outside review PLENTY-03):** a full snapshot of the server's data (`snapshots/merge-<time>/`, the
//!   database copied with `VACUUM INTO`, and the stored files) is made before anything changes, and kept 30 days;
//!   refused when the disk hasn't room. It's the admin's last-resort copy, never the Undo path.
//! - **Undo,** for an hour after: exactly what the merge did is reversed, so everyone else's changes since stay. A
//!   thing changed since keeps the change; each one Undo couldn't simply reverse is listed.
//!
//! Routes (admins): `GET /api/v1/web/people/<from>/merge?into=<id>` (the preview), `POST` the same path, and
//! `POST /api/v1/web/merge/undo`.

use crate::api::{Answer, Ctx};
use crate::error::{server_error, HttpError};
use crate::records::RecordRow;
use crate::store::Store;
use rusqlite::params;
use serde_json::{json, Value};

const DAY: i64 = 86_400_000;
/// What has to be typed to replace everything.
pub const CONFIRM: &str = "REPLACE";
/// How long Undo works.
const UNDO_FOR: i64 = 60 * 60_000;
/// How long a snapshot is kept.
const SNAPSHOT_DAYS: i64 = 30;
const UNDO_KEY: &str = "merge-undo";
const CHOICES: [&str; 4] = ["both", "newest", "target", "pick"];

const NO_PERSON: &str = "That person isn't on this server.";
const SAME: &str = "Pick two different people.";
const GUEST: &str = "A guest's things can't be merged.";
const BAD_DUPS: &str =
    "Say what to do when both have the same thing: both, newest, target or pick.";
const BAD_PICKS: &str = "Pick which to keep for each thing both have.";
const TYPE_IT: &str = "To replace everything, type REPLACE.";
const NO_ROOM: &str =
    "There isn't room on the server's disk for the snapshot a merge makes first. Free some space and try again.";
const NO_UNDO: &str = "There's nothing to undo (Undo works for an hour after a merge).";

fn live(s: &Store, person: &str) -> Result<Option<crate::people::Person>, HttpError> {
    Ok(s.person(person)?.filter(|p| p.gone.is_none()))
}

fn owned(s: &Store, person: &str) -> Result<Vec<RecordRow>, HttpError> {
    let mut st =
        s.db.prepare("SELECT * FROM records WHERE owner = ? ORDER BY coll, id")?;
    let ids = st
        .query_map(params![person], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<(String, String)>>>()?;
    let mut out = Vec::new();
    for (c, id) in ids {
        if let Some(r) = s.get_record(&c, &id)? {
            out.push(r);
        }
    }
    Ok(out)
}

fn devices_of(s: &Store, person: &str) -> Result<Vec<String>, HttpError> {
    let mut st =
        s.db.prepare("SELECT id FROM devices WHERE person = ? AND removed IS NULL")?;
    let ids = st
        .query_map(params![person], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    Ok(ids)
}

/// A live thing's kind and name, to find the ones both have.
fn named(s: &Store, r: &RecordRow) -> Option<(String, String)> {
    let d = s.read_data(r)?;
    let label = crate::weblists::record_label(&r.coll, &d);
    let label = label.trim().to_lowercase();
    (!label.is_empty()).then(|| (r.coll.clone(), label))
}

/// The things both have: (from's, into's, the name).
fn duplicates<'a>(
    s: &Store,
    from: &'a [RecordRow],
    into: &'a [RecordRow],
) -> Vec<(&'a RecordRow, &'a RecordRow, String)> {
    let theirs: Vec<(&RecordRow, (String, String))> = into
        .iter()
        .filter_map(|r| named(s, r).map(|n| (r, n)))
        .collect();
    let mut out = Vec::new();
    for r in from {
        let Some(n) = named(s, r) else { continue };
        if let Some((t, _)) = theirs.iter().find(|(_, m)| *m == n) {
            let label = s
                .read_data(r)
                .map(|d| crate::weblists::record_label(&r.coll, &d))
                .unwrap_or_default();
            out.push((r, *t, label));
        }
    }
    out
}

fn one(s: &Store, id: &str, rows: &[RecordRow]) -> Result<Value, HttpError> {
    let p = s.person(id)?;
    let name = p.map(|p| p.name);
    let things = rows.iter().filter(|r| !r.deleted).count();
    Ok(json!({ "id": id, "name": name, "things": things, "devices": devices_of(s, id)?.len() }))
}

/// The two people, checked.
fn pair(s: &Store, from: &str, into: &str) -> Result<(), HttpError> {
    if from == into {
        return Err(HttpError::new(400, "into", SAME));
    }
    if live(s, from)?.is_none() || live(s, into)?.is_none() {
        return Err(HttpError::new(404, "not-found", NO_PERSON));
    }
    if crate::guests::is_guest(s, from)? || crate::guests::is_guest(s, into)? {
        return Err(HttpError::new(409, "guest", GUEST));
    }
    Ok(())
}

/// `GET /api/v1/web/people/<from>/merge?into=<id>`: `{ from, into, duplicates: [{ c, name, from, into, fromUpdated,
/// intoUpdated }], confirm }`, each person with their name, things and devices.
pub fn preview(c: &mut Ctx) -> Result<Answer, HttpError> {
    let from = c.m.first().cloned().unwrap_or_default();
    let into = c.q("into").unwrap_or("").to_string();
    let s = c.app.store()?;
    pair(&s, &from, &into)?;
    let a = owned(&s, &from)?;
    let b = owned(&s, &into)?;
    let dups: Vec<Value> = duplicates(&s, &a, &b)
        .into_iter()
        .map(|(f, t, name)| {
            json!({ "c": f.coll, "name": name, "from": f.id, "into": t.id,
                "fromUpdated": f.updated, "intoUpdated": t.updated })
        })
        .collect();
    let out = json!({ "from": one(&s, &from, &a)?, "into": one(&s, &into, &b)?, "duplicates": dups,
        "confirm": CONFIRM });
    Ok(Answer::Json(out))
}

/// A full snapshot of the data before a merge: a copy of the database (`VACUUM INTO`, a new file of its own, never a
/// link to the live one) and its stored files. A stored file is never changed in place (it's written aside and put in
/// place under its hash, and one already there is left as it is), so those are hard-linked where the disk allows,
/// as the nightly backups do. Refused when the disk hasn't room for the copy. Gives its folder's name.
fn snapshot(s: &Store, now: i64) -> Result<String, HttpError> {
    let pages: i64 = s.db.query_row("PRAGMA page_count", [], |r| r.get(0))?;
    let size: i64 = s.db.query_row("PRAGMA page_size", [], |r| r.get(0))?;
    let need = u64::try_from(pages.saturating_mul(size)).unwrap_or(u64::MAX);
    // room for the copy, and as much again to spare
    let room = crate::health::disk(s).is_some_and(|(_, free)| free / 2 > need);
    if !room {
        return Err(HttpError::new(507, "no-room", NO_ROOM));
    }
    let name = format!("merge-{now}");
    let dir = s.dir.join("snapshots").join(&name);
    std::fs::create_dir_all(dir.join("files")).map_err(|_| server_error())?;
    let into = dir
        .join("plenty.db")
        .display()
        .to_string()
        .replace('\'', "''");
    s.db.execute_batch(&format!("VACUUM INTO '{into}'"))?;
    if let Ok(it) = std::fs::read_dir(s.dir.join("files")) {
        for e in it.flatten() {
            let to = dir.join("files").join(e.file_name());
            if std::fs::hard_link(e.path(), &to).is_err() {
                let _ = std::fs::copy(e.path(), &to);
            }
        }
    }
    Ok(name)
}

/// Snapshots older than 30 days go (with the nightly clean-up).
pub fn prune_snapshots(s: &Store, now: i64) {
    let Ok(it) = std::fs::read_dir(s.dir.join("snapshots")) else {
        return;
    };
    for e in it.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let made = name
            .strip_prefix("merge-")
            .and_then(|t| t.parse::<i64>().ok());
        if made.is_some_and(|t| t < now - SNAPSHOT_DAYS * DAY) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Which of the things both have go: from's ids and into's ids.
fn losers(
    c: &Ctx,
    how: &str,
    dups: &[(&RecordRow, &RecordRow, String)],
) -> Result<Vec<RecordRow>, HttpError> {
    let mut out = Vec::new();
    for (f, t, _) in dups {
        let keep = match how {
            "newest" if f.updated >= t.updated => "from",
            "newest" | "target" => "into",
            "pick" => {
                let picks = c.body.get("picks").and_then(Value::as_array);
                let pick = picks.and_then(|p| {
                    p.iter().find(|x| {
                        x.get("c").and_then(Value::as_str) == Some(f.coll.as_str())
                            && x.get("from").and_then(Value::as_str) == Some(f.id.as_str())
                    })
                });
                match pick.and_then(|x| x.get("keep")).and_then(Value::as_str) {
                    Some(k @ ("from" | "into" | "both")) => k,
                    _ => return Err(HttpError::new(400, "picks", BAD_PICKS)),
                }
            }
            _ => "both",
        };
        match keep {
            "from" => out.push((*t).clone()),
            "into" => out.push((*f).clone()),
            _ => {}
        }
    }
    Ok(out)
}

/// `POST /api/v1/web/people/<from>/merge`: `{ into, duplicates?, picks?: [{ c, from, keep }], replace?, confirm? }`.
/// `{ ok, moved, deleted, devices, snapshot, undoUntil }`.
pub fn merge(c: &mut Ctx) -> Result<Answer, HttpError> {
    let from = c.m.first().cloned().unwrap_or_default();
    let into = crate::jsstr::js_string(c.body.get("into"));
    let how = match c.body.get("duplicates") {
        None | Some(Value::Null) => "both".to_string(),
        Some(Value::String(h)) if CHOICES.contains(&h.as_str()) => h.clone(),
        _ => return Err(HttpError::new(400, "duplicates", BAD_DUPS)),
    };
    let replace = c.body.get("replace").and_then(Value::as_bool) == Some(true);
    if replace && c.body.get("confirm").and_then(Value::as_str) != Some(CONFIRM) {
        return Err(HttpError::new(400, "confirm", TYPE_IT));
    }
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    pair(&s, &from, &into)?;
    let a = owned(&s, &from)?;
    let b = owned(&s, &into)?;
    let gone: Vec<RecordRow> = if replace {
        b.iter().filter(|r| !r.deleted).cloned().collect()
    } else {
        let dups = duplicates(&s, &a, &b);
        losers(c, &how, &dups)?
    };
    // the snapshot first, before anything changes (PLENTY-03)
    let snap = snapshot(&s, now)?;
    let devices = devices_of(&s, &from)?;
    let files: Vec<String> = {
        let mut st = s.db.prepare("SELECT hash FROM files WHERE owner = ?")?;
        let r = st.query_map(params![from], |r| r.get(0))?;
        r.collect::<rusqlite::Result<_>>()?
    };
    s.db.execute_batch("BEGIN IMMEDIATE")?;
    let done = (|| -> Result<(usize, Vec<Value>), HttpError> {
        let deleted =
            crate::webdelete::delete_rows(&s, &gone, crate::webdelete::Reach::Everywhere, "web")?;
        let mut moved = Vec::new();
        for r in &a {
            let rev = s.next_rev()?;
            s.db.execute(
                "UPDATE records SET owner = ?, rev = ? WHERE coll = ? AND id = ?",
                params![into, rev, r.coll, r.id],
            )?;
            moved.push(json!([r.coll, r.id, rev]));
        }
        // the moved phones see everything of the target's again
        for r in &b {
            let rev = s.next_rev()?;
            s.db.execute(
                "UPDATE records SET rev = ? WHERE coll = ? AND id = ?",
                params![rev, r.coll, r.id],
            )?;
        }
        s.db.execute(
            "UPDATE files SET owner = ? WHERE owner = ?",
            params![into, from],
        )?;
        s.db.execute(
            "UPDATE devices SET person = ? WHERE person = ? AND removed IS NULL",
            params![into, from],
        )?;
        Ok((deleted, moved))
    })();
    let (deleted, moved) = match done {
        Ok(x) => {
            s.db.execute_batch("COMMIT")?;
            x
        }
        Err(e) => {
            let _ = s.db.execute_batch("ROLLBACK");
            return Err(e);
        }
    };
    s.set_gone(&from, None)?;
    let gone_ids: Vec<Value> = gone.iter().map(|r| json!([r.coll, r.id])).collect();
    // the target's own things, which the moved phones were given: on Undo they're taken off those phones again
    let theirs: Vec<Value> = b.iter().map(|r| json!([r.coll, r.id])).collect();
    let until = now + UNDO_FOR;
    let undo = json!({ "at": now, "until": until, "from": from, "into": into, "moved": moved,
        "deleted": gone_ids, "theirs": theirs, "devices": devices, "files": files, "snapshot": snap });
    s.meta_set(UNDO_KEY, &undo)?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    let detail = json!({ "from": from, "into": into, "moved": moved.len(), "deleted": deleted,
        "replace": replace, "duplicates": how, "snapshot": snap, "by": by });
    s.note("people-merged", &detail)?;
    crate::push::changed(&app, &s, "");
    let out = json!({ "ok": true, "moved": moved.len(), "deleted": deleted, "devices": devices.len(),
        "snapshot": snap, "undoUntil": until });
    Ok(Answer::Json(out))
}

fn pairs(v: &Value, k: &str) -> Vec<(String, String)> {
    v.get(k)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    let c = x.get(0).and_then(Value::as_str)?;
                    let id = x.get(1).and_then(Value::as_str)?;
                    Some((c.to_string(), id.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What a merge moved, with the rev each was given then.
fn moved_of(v: &Value) -> Vec<(String, String, i64)> {
    v.get("moved")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    let c = x.get(0).and_then(Value::as_str)?;
                    let id = x.get(1).and_then(Value::as_str)?;
                    let rev = x.get(2).and_then(Value::as_i64)?;
                    Some((c.to_string(), id.to_string(), rev))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn texts(v: &Value, k: &str) -> Vec<String> {
    v.get(k)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// `POST /api/v1/web/merge/undo`: within an hour of a merge, exactly what it did is undone (never the snapshot, which
/// would lose everyone else's changes since): what moved goes back, what it deleted is put back, and the phones and
/// files return. A thing changed since keeps the change (only its owner goes back), and one given away or made live
/// again since is left as it is; each is listed in `changedSince`. `{ ok, back, changedSince }`.
pub fn undo(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    let u = s.meta_get(UNDO_KEY)?.unwrap_or(Value::Null);
    let until = u.get("until").and_then(Value::as_i64).unwrap_or(0);
    let from = u
        .get("from")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if until < now || from.is_empty() {
        return Err(HttpError::new(409, "no-undo", NO_UNDO));
    }
    let into = u
        .get("into")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let moved = moved_of(&u);
    let deleted = pairs(&u, "deleted");
    let theirs = pairs(&u, "theirs");
    s.db.execute_batch("BEGIN IMMEDIATE")?;
    let done = (|| -> Result<(usize, Vec<Value>), HttpError> {
        let mut back = 0;
        let mut changed = Vec::new();
        for (coll, id, rev) in &moved {
            // only what the merge did: a thing someone has given to another person since stays where it is
            let Some(now_row) = s.get_record(coll, id)? else {
                continue;
            };
            if now_row.owner != into {
                changed.push(json!({ "c": coll, "id": id, "kept": "owner" }));
                continue;
            }
            // changed since the merge: the change is kept, and only the owner goes back
            if now_row.rev != *rev {
                changed.push(json!({ "c": coll, "id": id, "kept": "change" }));
            }
            let next = s.next_rev()?;
            s.db.execute(
                "UPDATE records SET owner = ?, rev = ? WHERE coll = ? AND id = ?",
                params![from, next, coll, id],
            )?;
            back += 1;
        }
        for (coll, id) in &deleted {
            // put back only what's still deleted (something made live again since is left as it is)
            if s.get_record(coll, id)?.is_some_and(|r| r.deleted) {
                s.put_back(coll, id, "web", 0)?;
            } else {
                changed.push(json!({ "c": coll, "id": id, "kept": "live" }));
            }
        }
        for d in texts(&u, "devices") {
            s.db.execute(
                "UPDATE devices SET person = ? WHERE id = ? AND person = ?",
                params![from, d, into],
            )?;
        }
        for f in texts(&u, "files") {
            s.db.execute(
                "UPDATE files SET owner = ? WHERE hash = ? AND owner = ?",
                params![from, f, into],
            )?;
        }
        // the target's things go off the phones that move back, unless they could see them anyway
        for (coll, id) in &theirs {
            let Some(row) = s.get_record(coll, id)? else {
                continue;
            };
            if !s.can_see_row(&from, &row)? {
                let next = s.next_rev()?;
                s.db.execute(
                    "INSERT INTO hidden (coll, id, person, rev) VALUES (?, ?, ?, ?) ON CONFLICT(coll, id, person) DO UPDATE SET rev = excluded.rev",
                    params![coll, id, from, next],
                )?;
            }
        }
        Ok((back, changed))
    })();
    let (back, changed) = match done {
        Ok(x) => {
            s.db.execute_batch("COMMIT")?;
            x
        }
        Err(e) => {
            let _ = s.db.execute_batch("ROLLBACK");
            return Err(e);
        }
    };
    s.bring_back(&from)?;
    s.meta_set(UNDO_KEY, &Value::Null)?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note("people-merge-undone", &json!({ "from": from, "by": by }))?;
    crate::push::changed(&app, &s, "");
    let out = json!({ "ok": true, "back": back, "changedSince": changed });
    Ok(Answer::Json(out))
}
