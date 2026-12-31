//! Records in the store (`src/store.mjs`, "records"): reading, writing with history kept, who may see and change
//! what, things inside things, files a record points at, and what a person's things take up. The same SQL as Node.

use crate::store::{seal_bytes, Store};
use plenty_crypto::atrest;
use plenty_model::share::{Right, Share};
use rusqlite::{params, OptionalExtension, Row};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

/// The household's own records' owner.
pub const HOUSEHOLD: &str = "household";
/// Collections whose old versions are kept (Notes: roll a note back).
pub const HISTORY: [&str; 1] = ["notes"];
/// Keys newer apps added that older ones leave out: kept when a change leaves them out (`KEEP_IF_LEFT_OUT`).
pub fn keep_if_left_out(coll: &str) -> &'static [&'static str] {
    match coll {
        "recordings" => &[
            "transcript",
            "markers",
            "format",
            "rate",
            "channels",
            "bitrate",
            "author",
            "device",
            "place",
        ],
        "calls" => &["note"],
        "notes" => &["files"],
        "recipes" => &["nutrition", "ownShare", "bookShares"],
        _ => &[],
    }
}
/// Containers whose leftover contents go to Recently deleted with them (`CASCADE`): their kind (None: any).
pub fn cascade(coll: &str) -> Option<Option<&'static str>> {
    match coll {
        "calendars" => Some(None),
        "todo" => Some(Some("list")),
        "notes" => Some(Some("folder")),
        "places" => Some(Some("list")),
        // 0.32.0: deleting a Little Joey child takes what's logged for it
        "littlejoey" => Some(Some("child")),
        "bookmarks" => Some(Some("folder")),
        "news" => Some(Some("folder")),
        _ => None,
    }
}
/// Things inside other things (`CHILDREN`): parent collection -> (child collection, the field naming the parent).
pub fn children(parent: &str) -> Option<(&'static str, &'static str)> {
    match parent {
        "calendars" => Some(("events", "calendar")),
        "todo" => Some(("todo", "listId")),
        "notes" => Some(("notes", "folder")),
        "places" => Some(("places", "listId")),
        "contacts" => Some(("contacts", "group")),
        // 0.32.0: everything logged for a Little Joey child follows the child's share
        "littlejoey" => Some(("littlejoey", "childId")),
        "bookmarks" => Some(("bookmarks", "folder")),
        "news" => Some(("news", "folder")),
        _ => None,
    }
}
const PARENTS: [(&str, &str, &str); 8] = [
    ("calendars", "events", "calendar"),
    ("todo", "todo", "listId"),
    ("notes", "notes", "folder"),
    ("places", "places", "listId"),
    ("contacts", "contacts", "group"),
    ("littlejoey", "littlejoey", "childId"),
    ("bookmarks", "bookmarks", "folder"),
    ("news", "news", "folder"),
];
/// The field naming the parent, for a child collection (`PARENT_FIELD`).
pub fn parent_field(child: &str) -> Option<&'static str> {
    PARENTS
        .iter()
        .find(|(_, cc, _)| *cc == child)
        .map(|(_, _, f)| *f)
}
/// The containers themselves, which aren't inside anything (`CONTAINER_KINDS`).
pub(crate) fn container_kind(coll: &str) -> Option<&'static str> {
    match coll {
        "todo" | "places" => Some("list"),
        "notes" | "bookmarks" | "news" => Some("folder"),
        "contacts" => Some("group"),
        "littlejoey" => Some("child"),
        _ => None,
    }
}

/// The parent of a child record: (collection, id) (`parentRef`).
pub fn parent_ref(coll: &str, data: Option<&Value>) -> Option<(String, String)> {
    let data = data?;
    if let Some(p) = crate::bookmarks::folder_parent(coll, data) {
        return Some(("bookmarks".into(), p));
    }
    if crate::bookmarks::in_unsorted(coll, data) {
        return None;
    }
    for (pc, cc, field) in PARENTS {
        if cc != coll {
            continue;
        }
        if let Some(p) = data
            .get(field)
            .and_then(Value::as_str)
            .filter(|p| !p.is_empty())
        {
            let is_container = container_kind(coll)
                .is_some_and(|k| data.get("kind").and_then(Value::as_str) == Some(k));
            if !is_container {
                return Some((pc.to_string(), p.to_string()));
            }
        }
    }
    None
}

/// Every string anywhere in a record that is a file hash (`fileHashesIn`), in the order found, once each.
pub fn file_hashes_in(data: &Value) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>, depth: usize) {
        if depth > 20 {
            return;
        }
        match v {
            Value::String(s) if crate::is_sha256(s) => {
                if !out.contains(s) {
                    out.push(s.clone());
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out, depth + 1)),
            Value::Object(m) => m.values().for_each(|x| walk(x, out, depth + 1)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(data, &mut out, 0);
    out
}

/// A record's row as kept.
#[derive(Debug, Clone)]
pub struct RecordRow {
    /// Collection.
    pub coll: String,
    /// Id.
    pub id: String,
    /// Owner.
    pub owner: String,
    /// Share string.
    pub share: String,
    /// Its rev.
    pub rev: i64,
    /// Deleted.
    pub deleted: bool,
    /// When it last changed.
    pub updated: i64,
    /// Which phone (or the web page) last changed it.
    pub by: Option<String>,
    /// The sealed data.
    pub data: Option<Vec<u8>>,
}

fn record_row(r: &Row<'_>) -> rusqlite::Result<RecordRow> {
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

impl Store {
    /// Is this person an admin (`isAdmin`)?
    pub fn is_admin(&self, person: &str) -> rusqlite::Result<bool> {
        Ok(self
            .db
            .query_row(
                "SELECT admin FROM people WHERE id = ?",
                params![person],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .is_some_and(|a| a != 0))
    }

    /// Does this person own it (`owns`)?
    pub fn owns(&self, person: &str, owner: &str) -> rusqlite::Result<bool> {
        Ok(owner == person || (owner == HOUSEHOLD && self.is_admin(person)?))
    }

    /// Can this person see a record shared this way (`canSee`)? A guest (0.36.2, K14) never by its share: only what's
    /// on their allow list, which [`Store::can_see_in`] checks by the record's id.
    pub fn can_see(&self, person: &str, owner: &str, share: &str) -> rusqlite::Result<bool> {
        Ok(self.owns(person, owner)? || self.share_right(person, share)?.is_some())
    }

    /// Can this person change it (`canEdit`)? Never a log only person (0.32.0), whom `Share::parse` reads as its default.
    pub fn can_edit(&self, person: &str, owner: &str, share: &str) -> rusqlite::Result<bool> {
        Ok(self.owns(person, owner)?
            || (self.share_right(person, share)? == Some(Right::Edit)
                && !crate::logonly::is_log(share, person)))
    }

    /// What a share gives this person: nothing for a guest (0.36.2, K14), whatever it says.
    fn share_right(&self, person: &str, share: &str) -> rusqlite::Result<Option<Right>> {
        if crate::guests::is_guest(self, person)? {
            return Ok(None);
        }
        Ok(Share::parse(Some(share)).right_of(person))
    }

    /// `can_see` for one record, with a guest's allow list (0.36.2, K14).
    pub fn can_see_in(
        &self,
        person: &str,
        coll: &str,
        id: &str,
        owner: &str,
        share: &str,
    ) -> rusqlite::Result<bool> {
        if self.can_see(person, owner, share)? {
            return Ok(true);
        }
        Ok(crate::guests::right(self, person, coll, id)?.is_some())
    }

    /// `can_edit` for one record, with a guest's allow list (0.36.2, K14): only what was given as Can change.
    pub fn can_edit_in(
        &self,
        person: &str,
        coll: &str,
        id: &str,
        owner: &str,
        share: &str,
    ) -> rusqlite::Result<bool> {
        if self.can_edit(person, owner, share)? {
            return Ok(true);
        }
        Ok(crate::guests::right(self, person, coll, id)? == Some(Right::Edit))
    }

    /// `can_see_in` for a record's row.
    pub fn can_see_row(&self, person: &str, r: &RecordRow) -> rusqlite::Result<bool> {
        self.can_see_in(person, &r.coll, &r.id, &r.owner, &r.share)
    }

    /// A record's row (`getRecord`).
    pub fn get_record(&self, coll: &str, id: &str) -> rusqlite::Result<Option<RecordRow>> {
        self.db
            .query_row(
                "SELECT * FROM records WHERE coll = ? AND id = ?",
                params![coll, id],
                record_row,
            )
            .optional()
    }

    /// A record's data, opened (`readData`): `None` when it's deleted or has none.
    pub fn read_data(&self, row: &RecordRow) -> Option<Value> {
        if row.deleted {
            return None;
        }
        let blob = row.data.as_ref()?;
        atrest::open(self.key(), blob, &format!("{}/{}", row.coll, row.id))
            .ok()
            .and_then(|p| serde_json::from_slice::<Value>(&p).ok())
            .map(crate::json::js_numbers)
    }

    /// Bumps and gives the household's change counter (`nextRev`).
    pub fn next_rev(&self) -> rusqlite::Result<i64> {
        let r = self.rev()? + 1;
        self.meta_set("rev", &json!(r))?;
        Ok(r)
    }

    /// Whether this person may point a record at this file (`mayUseFile`).
    pub fn may_use_file(
        &self,
        person: &str,
        hash: &str,
        except: Option<(&str, &str)>,
    ) -> rusqlite::Result<bool> {
        if self
            .db
            .query_row(
                "SELECT 1 FROM file_people WHERE hash = ? AND person = ?",
                params![hash, person],
                |_| Ok(()),
            )
            .optional()?
            .is_some()
        {
            return Ok(true);
        }
        if self
            .db
            .query_row(
                "SELECT 1 FROM files WHERE hash = ? AND owner = ?",
                params![hash, person],
                |_| Ok(()),
            )
            .optional()?
            .is_some()
        {
            return Ok(true);
        }
        let rows: Vec<(String, String, String, String)> = {
            let mut st = self.db.prepare("SELECT r.coll, r.id, r.owner, r.share FROM file_refs f JOIN records r ON r.coll = f.coll AND r.id = f.id WHERE f.hash = ? AND r.deleted = 0")?;
            let it = st.query_map(params![hash], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?;
            it.collect::<rusqlite::Result<_>>()?
        };
        for (c, i, o, s) in rows {
            if except.is_some_and(|(ec, ei)| ec == c && ei == i) {
                continue;
            }
            if self.can_see_in(person, &c, &i, &o, &s)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Writes one record (the caller has checked it may); gives the new rev (`putRecord`).
    #[allow(clippy::too_many_arguments)]
    pub fn put_record(
        &self,
        coll: &str,
        id: &str,
        owner: &str,
        share: &str,
        deleted: bool,
        data: Option<&Value>,
        by: Option<&str>,
        keep: bool,
        writer: Option<&str>,
    ) -> rusqlite::Result<i64> {
        let now = self.clock.now();
        let prev = self.get_record(coll, id)?;
        // 0.35.5: live again (put back, or made again by the server's own hand): off the "deleted from Plenty Connect
        // only" list, so phones' sends of it are taken again
        if !deleted {
            crate::webdelete::undrop(self, coll, id)?;
        }
        let from_link = id.starts_with("link_");
        let other_hand = prev.as_ref().is_some_and(|p| {
            p.by.as_deref().is_some_and(|b| !b.is_empty())
                && by.is_some_and(|b| !b.is_empty())
                && p.by.as_deref() != by
        });
        if let Some(p) = &prev {
            // 0.36.2 (K7): history on the server keeps everyday things' versions too
            let everyday = !p.deleted && !from_link && crate::history::keeps(self, coll)?;
            let kept = HISTORY.contains(&coll) || keep || everyday;
            let live = p.data.is_some() && !p.deleted;
            if (kept || ((deleted || other_hand) && !from_link)) && live {
                self.db.execute("INSERT OR IGNORE INTO versions (coll, id, rev, saved, by, data) VALUES (?, ?, ?, ?, ?, ?)", params![coll, id, p.rev, now, p.by, p.data])?;
            }
            if p.deleted && !deleted && p.owner != owner {
                self.db.execute(
                    "DELETE FROM versions WHERE coll = ? AND id = ?",
                    params![coll, id],
                )?;
            }
        }
        let rev = self.next_rev()?;
        let blob = if deleted {
            None
        } else {
            let plain = crate::json::stringify(data.unwrap_or(&Value::Null));
            Some(seal_bytes(
                self.key(),
                plain.as_bytes(),
                &format!("{coll}/{id}"),
            )?)
        };
        let before: Vec<String> = {
            let mut st = self
                .db
                .prepare("SELECT hash FROM file_refs WHERE coll = ? AND id = ?")?;
            let it = st.query_map(params![coll, id], |r| r.get(0))?;
            it.collect::<rusqlite::Result<_>>()?
        };
        self.db.execute(
            "DELETE FROM file_refs WHERE coll = ? AND id = ?",
            params![coll, id],
        )?;
        if let Some(field) = parent_field(coll) {
            self.db.execute(
                "DELETE FROM parents WHERE coll = ? AND id = ?",
                params![coll, id],
            )?;
            let p = if deleted {
                None
            } else {
                data.and_then(|d| {
                    crate::bookmarks::folder_parent(coll, d)
                        .or_else(|| d.get(field).and_then(Value::as_str).map(str::to_string))
                })
                .filter(|p| !p.is_empty())
            };
            if let Some(p) = p {
                self.db.execute(
                    "INSERT INTO parents (coll, id, parent) VALUES (?, ?, ?)",
                    params![coll, id, p],
                )?;
            }
        }
        if !deleted {
            if let Some(d) = data {
                for h in file_hashes_in(d) {
                    if let Some(w) = writer {
                        if !before.contains(&h) && !self.may_use_file(w, &h, Some((coll, id)))? {
                            continue;
                        }
                    }
                    self.db.execute("INSERT OR IGNORE INTO file_refs (hash, coll, id) SELECT ?, ?, ? WHERE EXISTS (SELECT 1 FROM files WHERE hash = ?)", params![h, coll, id, h])?;
                    self.db
                        .execute("UPDATE files SET unused = NULL WHERE hash = ?", params![h])?;
                }
            }
        }
        for h in &before {
            self.db.execute("UPDATE files SET unused = ? WHERE hash = ? AND unused IS NULL AND NOT EXISTS (SELECT 1 FROM file_refs WHERE hash = ?)", params![now, h, h])?;
        }
        self.db.execute(
            "INSERT INTO records (coll, id, owner, share, rev, deleted, updated, by, data) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(coll, id) DO UPDATE SET owner = excluded.owner, share = excluded.share, rev = excluded.rev, deleted = excluded.deleted, updated = excluded.updated, by = excluded.by, data = excluded.data",
            params![coll, id, owner, share, rev, i64::from(deleted), now, by, blob],
        )?;
        if let Some(p) = &prev {
            if !p.deleted && !deleted && (p.share != share || p.owner != owner) {
                let people: Vec<String> = {
                    let mut st = self.db.prepare("SELECT id FROM people")?;
                    let it = st.query_map([], |r| r.get(0))?;
                    it.collect::<rusqlite::Result<_>>()?
                };
                for person in people {
                    if self.can_see(&person, &p.owner, &p.share)?
                        && !self.can_see(&person, owner, share)?
                    {
                        self.db.execute(
                            "INSERT INTO hidden (coll, id, person, rev) VALUES (?, ?, ?, ?) ON CONFLICT(coll, id, person) DO UPDATE SET rev = excluded.rev",
                            params![coll, id, person, rev],
                        )?;
                    }
                }
            }
            if !deleted && p.share != share {
                if let Some((cc, field)) = children(coll) {
                    let kids: Vec<RecordRow> = {
                        let mut st = self.db.prepare("SELECT r.* FROM parents p JOIN records r ON r.coll = p.coll AND r.id = p.id WHERE p.coll = ? AND p.parent = ? AND r.deleted = 0")?;
                        let it = st.query_map(params![cc, id], record_row)?;
                        it.collect::<rusqlite::Result<_>>()?
                    };
                    for k in kids {
                        if k.share == share || (cc == coll && k.id == id) {
                            continue;
                        }
                        if let Some(d) = self.read_data(&k) {
                            let held_by = crate::bookmarks::folder_parent(cc, &d).or_else(|| {
                                d.get(field).and_then(Value::as_str).map(str::to_string)
                            });
                            if held_by.as_deref() == Some(id) {
                                self.put_record(
                                    cc,
                                    &k.id,
                                    &k.owner,
                                    share,
                                    false,
                                    Some(&d),
                                    k.by.as_deref(),
                                    false,
                                    None,
                                )?;
                            }
                        }
                    }
                }
            }
        }
        let hidden: Vec<String> = {
            let mut st = self
                .db
                .prepare("SELECT person FROM hidden WHERE coll = ? AND id = ? AND rev < ?")?;
            let it = st.query_map(params![coll, id, rev], |r| r.get(0))?;
            it.collect::<rusqlite::Result<_>>()?
        };
        for person in hidden {
            if !deleted && self.can_see(&person, owner, share)? {
                self.db.execute(
                    "DELETE FROM hidden WHERE coll = ? AND id = ? AND person = ?",
                    params![coll, id, person],
                )?;
            } else {
                self.db.execute(
                    "UPDATE hidden SET rev = ? WHERE coll = ? AND id = ? AND person = ?",
                    params![rev, coll, id, person],
                )?;
            }
        }
        // 0.32.0: the live channel's waiting polls look again
        crate::live::heard();
        Ok(rev)
    }

    /// A container deleted: what's still in it goes to Recently deleted too (`deleteContents`).
    pub fn delete_contents(&self, coll: &str, id: &str, by: &str) -> rusqlite::Result<usize> {
        if cascade(coll).is_none() {
            return Ok(0);
        }
        let Some((cc, field)) = children(coll) else {
            return Ok(0);
        };
        let kids: Vec<RecordRow> = {
            let mut st = self.db.prepare("SELECT r.* FROM parents p JOIN records r ON r.coll = p.coll AND r.id = p.id WHERE p.coll = ? AND p.parent = ? AND r.deleted = 0")?;
            let it = st.query_map(params![cc, id], record_row)?;
            it.collect::<rusqlite::Result<_>>()?
        };
        let mut n = 0;
        for k in kids {
            if k.coll == coll && k.id == id {
                continue;
            }
            let Some(d) = self.read_data(&k) else {
                continue;
            };
            let is_container = container_kind(cc)
                .is_some_and(|kind| d.get("kind").and_then(Value::as_str) == Some(kind));
            if d.get(field).and_then(Value::as_str) != Some(id) || is_container {
                continue;
            }
            self.put_record(
                cc,
                &k.id,
                &k.owner,
                &k.share,
                true,
                None,
                Some(by),
                false,
                None,
            )?;
            n += 1;
        }
        Ok(n)
    }

    /// Changes after `since` this person can see, in these collections, oldest first (`changes`). A delete made
    /// from Plenty Connect only (the web page, 0.35.5) is left out: whoever reads these keeps their copy.
    pub fn changes(
        &self,
        person: &str,
        colls: &[String],
        since: i64,
        limit: i64,
    ) -> rusqlite::Result<Value> {
        self.changes_with(person, colls, since, limit, false)
    }

    /// The same, for a phone that says whether it understands a delete made from Plenty Connect only (`kept`,
    /// 0.35.5): then it gets one as `gone: "kept"`; any other phone never hears of it, so it keeps its copy.
    pub fn changes_with(
        &self,
        person: &str,
        colls: &[String],
        since: i64,
        limit: i64,
        kept: bool,
    ) -> rusqlite::Result<Value> {
        let ph = vec!["?"; colls.len()].join(",");
        let mut st = self.db.prepare(&format!(
            "SELECT * FROM records WHERE rev > ? AND coll IN ({ph}) ORDER BY rev LIMIT ?"
        ))?;
        let mut args: Vec<rusqlite::types::Value> = vec![since.into()];
        args.extend(
            colls
                .iter()
                .map(|c| rusqlite::types::Value::from(c.clone())),
        );
        args.push((limit + 1).into());
        let rows: Vec<RecordRow> = st
            .query_map(rusqlite::params_from_iter(args), record_row)?
            .collect::<rusqlite::Result<_>>()?;
        let more = i64::try_from(rows.len()).unwrap_or(0) > limit;
        let mut out = Vec::new();
        let mut last = since;
        for r in rows.into_iter().take(usize::try_from(limit).unwrap_or(0)) {
            last = r.rev;
            if r.deleted && crate::webdelete::dropped_rev(self, &r.coll, &r.id)? == Some(r.rev) {
                let sees = person == "*" || self.can_see_row(person, &r)?;
                if kept && sees {
                    out.push(json!({ "c": r.coll, "id": r.id, "rev": r.rev, "owner": r.owner, "share": r.share, "deleted": true, "updated": r.updated, "data": null, "gone": "kept" }));
                }
                continue;
            }
            if person != "*" && !self.can_see_row(person, &r)? {
                let h: Option<i64> = self
                    .db
                    .query_row(
                        "SELECT rev FROM hidden WHERE coll = ? AND id = ? AND person = ?",
                        params![r.coll, r.id, person],
                        |x| x.get(0),
                    )
                    .optional()?;
                if h == Some(r.rev) {
                    out.push(json!({ "c": r.coll, "id": r.id, "rev": r.rev, "owner": r.owner, "share": r.share, "deleted": true, "updated": r.updated, "data": null, "gone": "unshared" }));
                }
                continue;
            }
            let mut data = if r.deleted {
                Value::Null
            } else {
                self.read_data(&r).unwrap_or(Value::Null)
            };
            // Plenty Find: each person's visibility applied before anything goes to someone else
            if r.coll == crate::find::COLL && !r.deleted {
                match crate::find::filter(self, person, &r.owner, data, self.clock.now()) {
                    Some(d) => data = d,
                    None => continue,
                }
            }
            out.push(json!({ "c": r.coll, "id": r.id, "rev": r.rev, "owner": r.owner, "share": r.share, "deleted": r.deleted, "updated": r.updated, "data": data }));
        }
        Ok(json!({ "changes": out, "until": last, "more": more }))
    }

    /// How many changes after `since` this person gets in each of these collections (0.35.5, feature `sync-totals`),
    /// counted as `changes` gives them, without opening anything: every page from `since` on, so a long first sync
    /// can say "N of M". Never fewer than will come; Plenty Find's own visibility can leave out a few more.
    pub fn totals(
        &self,
        person: &str,
        colls: &[String],
        since: i64,
        kept: bool,
    ) -> rusqlite::Result<(Map<String, Value>, i64)> {
        let ph = vec!["?"; colls.len()].join(",");
        let mut st = self.db.prepare(&format!(
            "SELECT coll, id, owner, share, rev, deleted FROM records WHERE rev > ? AND coll IN ({ph})"
        ))?;
        let mut args: Vec<rusqlite::types::Value> = vec![since.into()];
        args.extend(
            colls
                .iter()
                .map(|c| rusqlite::types::Value::from(c.clone())),
        );
        let rows: Vec<(String, String, String, String, i64, i64)> = st
            .query_map(rusqlite::params_from_iter(args), |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let admin = person != "*" && self.is_admin(person)?;
        let guest = person != "*" && crate::guests::is_guest(self, person)?;
        let set_of = |sql: &str,
                      args: &[rusqlite::types::Value]|
         -> rusqlite::Result<HashSet<(String, String, i64)>> {
            let mut st = self.db.prepare(sql)?;
            let it = st.query_map(rusqlite::params_from_iter(args.iter()), |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?;
            it.collect()
        };
        let hidden = set_of(
            "SELECT coll, id, rev FROM hidden WHERE person = ? AND rev > ?",
            &[
                rusqlite::types::Value::from(person.to_string()),
                rusqlite::types::Value::from(since),
            ],
        )?;
        let dropped = set_of(
            "SELECT coll, id, rev FROM dropped WHERE rev > ?",
            &[rusqlite::types::Value::from(since)],
        )?;
        let mut rights: HashMap<String, bool> = HashMap::new();
        let mut counts: HashMap<String, i64> = HashMap::new();
        for (coll, id, owner, share, rev, deleted) in rows {
            let key = (coll, id, rev);
            if deleted != 0 && dropped.contains(&key) && !kept {
                continue;
            }
            // 0.36.2 (K14): a guest's count is what they're given, by id
            let sees = if guest {
                let given = crate::guests::right(self, person, &key.0, &key.1)?;
                owner == person || given.is_some()
            } else {
                person == "*"
                    || owner == person
                    || (owner == HOUSEHOLD && admin)
                    || *rights.entry(share.clone()).or_insert_with(|| {
                        Share::parse(Some(share.as_str()))
                            .right_of(person)
                            .is_some()
                    })
            };
            if !sees && !hidden.contains(&key) {
                continue;
            }
            *counts.entry(key.0).or_insert(0) += 1;
        }
        let mut out = Map::new();
        let mut total = 0;
        for c in colls {
            let n = counts.get(c).copied().unwrap_or(0);
            total += n;
            out.insert(c.clone(), json!(n));
        }
        Ok((out, total))
    }

    /// The starts of the ids this person's phones (any, ever) give their records (`devicePrefixesOf`).
    pub fn device_prefixes_of(&self, person: &str) -> rusqlite::Result<Vec<String>> {
        let mut st = self.db.prepare("SELECT id FROM devices WHERE person = ?")?;
        let ids: Vec<String> = st
            .query_map(params![person], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out: Vec<String> = Vec::new();
        for i in ids {
            let p = crate::people::prefix_of(&i);
            if !out.contains(&p) {
                out.push(p);
            }
        }
        Ok(out)
    }

    /// Which collections a phone syncs, for the web page (`noteColls`).
    pub fn note_colls(&self, id: &str, colls: &[String]) -> rusqlite::Result<()> {
        let have: Option<Option<String>> = self
            .db
            .query_row("SELECT colls FROM devices WHERE id = ?", params![id], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(have) = have else { return Ok(()) };
        let have: Vec<String> = have
            .and_then(|h| serde_json::from_str(&h).ok())
            .unwrap_or_default();
        let mut next: Vec<String> = have.clone();
        for c in colls
            .iter()
            .filter(|c| crate::join::COLLECTIONS.contains(&c.as_str()))
        {
            if !next.contains(c) {
                next.push(c.clone());
            }
        }
        next.sort();
        if next.len() != have.len() {
            self.db.execute(
                "UPDATE devices SET colls = ? WHERE id = ?",
                params![crate::json::stringify(&json!(next)), id],
            )?;
        }
        Ok(())
    }

    /// What a person's records take (sealed), with their kept copies (`recordBytesOf`).
    pub fn record_bytes_of(&self, person: &str) -> rusqlite::Result<i64> {
        let r: i64 = self.db.query_row(
            "SELECT COALESCE(SUM(LENGTH(data)), 0) AS n FROM records WHERE owner = ?",
            params![person],
            |x| x.get(0),
        )?;
        let v: i64 = self.db.query_row("SELECT COALESCE(SUM(LENGTH(v.data)), 0) AS n FROM versions v JOIN records r ON r.coll = v.coll AND r.id = v.id WHERE r.owner = ?", params![person], |x| x.get(0))?;
        Ok(r + v)
    }

    /// Bytes in parcels someone sent that wait to be picked up, a shared body once (`parcelBytesFrom`).
    pub fn parcel_bytes_from(&self, person: &str) -> rusqlite::Result<i64> {
        self.db.query_row("SELECT COALESCE(SUM(size), 0) AS n FROM (SELECT size FROM parcels WHERE from_person = ? GROUP BY COALESCE(body, id))", params![person], |x| x.get(0))
    }

    /// What a person has put on the server: files, phone backups, records and parcels waiting (`usedBy`).
    pub fn used_by(&self, person: &str) -> rusqlite::Result<i64> {
        let f: i64 = self.db.query_row(
            "SELECT COALESCE(SUM(size), 0) AS n FROM files WHERE owner = ?",
            params![person],
            |x| x.get(0),
        )?;
        // a big backup (0.31.0) is counted once, as its file
        let b: i64 = self.db.query_row("SELECT COALESCE(SUM(b.size), 0) AS n FROM phone_backups b JOIN devices d ON d.id = b.device WHERE d.person = ? AND ('backup-file:' || b.id) NOT IN (SELECT k FROM meta)", params![person], |x| x.get(0))?;
        Ok(f + b + self.record_bytes_of(person)? + self.parcel_bytes_from(person)?)
    }
}

/// What points at a record of each collection by its id (`REFERS`): (child collection, field).
pub fn refers(coll: &str) -> Vec<(&'static str, &'static str)> {
    let mut out: Vec<(&'static str, &'static str)> = children(coll).into_iter().collect();
    match coll {
        "recipes" => out.push(("mealplan", "recipe")),
        "planthomes" => out.push(("plants", "homeId")),
        "plants" => out.push(("plants", "parentId")),
        _ => {}
    }
    out
}

/// One kept version of a record.
pub struct Version {
    /// The rev it was.
    pub rev: i64,
    /// When it was kept.
    pub saved: i64,
    /// Who wrote it.
    pub by: Option<String>,
    /// Its data.
    pub data: Value,
}

/// Something deleted with a kept copy (`recentlyDeleted`).
pub struct Deleted {
    /// Collection.
    pub coll: String,
    /// Id.
    pub id: String,
    /// Owner.
    pub owner: String,
    /// Share.
    pub share: String,
    /// When it was deleted.
    pub deleted: i64,
    /// Who deleted it.
    pub by: Option<String>,
    /// Its last copy.
    pub data: Value,
}

impl Store {
    /// A thing's data, opened (None: no such thing, or nothing kept).
    pub fn record_data(&self, coll: &str, id: &str) -> rusqlite::Result<Option<Value>> {
        let blob = self.get_record(coll, id)?.and_then(|r| r.data);
        Ok(blob.and_then(|b| self.open_blob(coll, id, &b)))
    }

    fn open_blob(&self, coll: &str, id: &str, blob: &[u8]) -> Option<Value> {
        atrest::open(self.key(), blob, &format!("{coll}/{id}"))
            .ok()
            .and_then(|p| serde_json::from_slice::<Value>(&p).ok())
            .map(crate::json::js_numbers)
    }

    /// A record's old versions, newest first (`versions`).
    pub fn versions(&self, coll: &str, id: &str) -> rusqlite::Result<Vec<Version>> {
        let mut st = self.db.prepare(
            "SELECT rev, saved, by, data FROM versions WHERE coll = ? AND id = ? ORDER BY rev DESC",
        )?;
        let rows: Vec<(i64, i64, Option<String>, Vec<u8>)> = st
            .query_map(params![coll, id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows
            .into_iter()
            .map(|(rev, saved, by, blob)| Version {
                rev,
                saved,
                by,
                data: self.open_blob(coll, id, &blob).unwrap_or(Value::Null),
            })
            .collect())
    }

    /// Everything deleted since `since` with a kept copy, newest first (`recentlyDeleted`).
    pub fn recently_deleted(&self, since: i64, limit: i64) -> rusqlite::Result<Vec<Deleted>> {
        let mut st = self.db.prepare(
            "SELECT r.coll, r.id, r.owner, r.share, r.updated, r.by,
          (SELECT v.data FROM versions v WHERE v.coll = r.coll AND v.id = r.id ORDER BY v.rev DESC LIMIT 1) AS kept
        FROM records r WHERE r.deleted = 1 AND r.updated >= ? AND r.id NOT LIKE 'link\\_%' ESCAPE '\\'
        ORDER BY r.updated DESC LIMIT ?",
        )?;
        let rows: Vec<(
            String,
            String,
            String,
            String,
            i64,
            Option<String>,
            Option<Vec<u8>>,
        )> = st
            .query_map(params![since, limit], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|(coll, id, owner, share, deleted, by, kept)| {
                let data = self.open_blob(&coll, &id, kept.as_ref()?)?;
                Some(Deleted {
                    coll,
                    id,
                    owner,
                    share,
                    deleted,
                    by,
                    data,
                })
            })
            .collect())
    }

    /// Puts a deleted thing back from its kept copy, its parent first if that went too (`putBack`). `None`: no copy.
    pub fn put_back(
        &self,
        coll: &str,
        id: &str,
        by: &str,
        depth: u32,
    ) -> rusqlite::Result<Option<Vec<(String, String)>>> {
        let Some(r) = self.get_record(coll, id)? else {
            return Ok(None);
        };
        if !r.deleted {
            return Ok(Some(Vec::new()));
        }
        let v: Option<Vec<u8>> = self
            .db
            .query_row(
                "SELECT data FROM versions WHERE coll = ? AND id = ? ORDER BY rev DESC LIMIT 1",
                params![coll, id],
                |x| x.get(0),
            )
            .optional()?;
        let Some(v) = v else { return Ok(None) };
        let Some(data) = self.open_blob(coll, id, &v) else {
            return Ok(None);
        };
        let mut out = Vec::new();
        if let Some((pc, pid)) = parent_ref(coll, Some(&data)) {
            if depth < 3 && !(pc == coll && pid == id) {
                if self.get_record(&pc, &pid)?.is_some_and(|p| p.deleted) {
                    out.extend(self.put_back(&pc, &pid, by, depth + 1)?.unwrap_or_default());
                }
                if self.get_record(coll, id)?.is_some_and(|x| !x.deleted) {
                    return Ok(Some(out));
                }
            }
        }
        self.put_record(
            coll,
            id,
            &r.owner,
            &r.share,
            false,
            Some(&data),
            Some(by),
            false,
            None,
        )?;
        out.push((coll.to_string(), id.to_string()));
        for (cc, field) in refers(coll) {
            if cc == "mealplan" {
                continue;
            }
            let mut st = self.db.prepare(
                "SELECT r.coll, r.id, r.owner, r.share,
            (SELECT v.data FROM versions v WHERE v.coll = r.coll AND v.id = r.id ORDER BY v.rev DESC LIMIT 1) AS kept
          FROM records r WHERE r.coll = ? AND r.deleted = 1 AND r.updated BETWEEN ? AND ?",
            )?;
            let kids: Vec<(String, String, String, String, Option<Vec<u8>>)> = st
                .query_map(params![cc, r.updated - 120_000, r.updated + 120_000], |x| {
                    Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?, x.get(4)?))
                })?
                .collect::<rusqlite::Result<_>>()?;
            for (kc, kid, ko, ks, kept) in kids {
                let Some(kept) = kept else { continue };
                if kc == coll && kid == id {
                    continue;
                }
                let Some(kd) = self.open_blob(&kc, &kid, &kept) else {
                    continue;
                };
                if kd.get(field).and_then(Value::as_str) != Some(id) {
                    continue;
                }
                self.put_record(&kc, &kid, &ko, &ks, false, Some(&kd), Some(by), false, None)?;
                out.push((kc, kid));
            }
        }
        Ok(Some(out))
    }

    /// Every live record in a collection, ids in order, data opened (`allVisible('*', coll)`).
    pub fn all_live(&self, coll: &str) -> rusqlite::Result<Vec<(RecordRow, Value)>> {
        let mut st = self
            .db
            .prepare("SELECT * FROM records WHERE coll = ? AND deleted = 0 ORDER BY id")?;
        let rows: Vec<RecordRow> = st
            .query_map(params![coll], record_row)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows
            .into_iter()
            .map(|r| {
                let d = self.read_data(&r).unwrap_or(Value::Null);
                (r, d)
            })
            .collect())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn parents_and_files_as_store_mjs_finds_them() {
        assert_eq!(
            parent_ref("events", Some(&json!({"calendar": "c1"}))),
            Some(("calendars".into(), "c1".into()))
        );
        assert_eq!(
            parent_ref("todo", Some(&json!({"listId": "l1", "kind": "list"}))),
            None,
            "a list isn't inside anything"
        );
        assert_eq!(
            parent_ref("events", Some(&json!({"calendar": "c1", "kind": "list"}))),
            Some(("calendars".into(), "c1".into())),
            "an event that says it's a list is still in its calendar"
        );
        let h = "A".repeat(43);
        assert_eq!(
            file_hashes_in(&json!({"a": [h.clone(), {"b": h.clone()}], "c": "short"})),
            vec![h]
        );
    }
}
