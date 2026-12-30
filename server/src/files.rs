//! Files by hash, big files in pieces, and taking things over from an old install (`src/api.mjs` files, uploads,
//! move; `src/store.mjs` putFile, readFilePart, startUpload, uploadPiece, canReadFile, moveRecord).

use crate::api::{Answer, Ctx};
use crate::error::{server_error, HttpError};
use crate::people::prefix_of;
use crate::records::refers;
use crate::store::{atomic_write, seal_bytes, Store};
use plenty_crypto::atrest;
use plenty_crypto::encoding::{b64u, sha256};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// Big files come and are kept in pieces of this size (4 MiB).
pub const PIECE: i64 = 4 * 1024 * 1024;
const BIG_PIECE_MAX: i64 = 8 * 1024 * 1024;
const WHOLE_MAX: i64 = 48 * 1024 * 1024;
const UPLOAD_MAX: i64 = 4 * 1024 * 1024 * 1024;

fn piece_name(hash: &str, i: i64) -> String {
    format!("{hash}.p{i:06}")
}

/// A file's details.
pub struct FileInfo {
    /// Its hash.
    pub hash: String,
    /// Its size.
    pub size: i64,
    /// Its type.
    pub kind: Option<String>,
    /// How many pieces (None: one sealed file).
    pub pieces: Option<i64>,
}

/// An upload under way.
pub struct Upload {
    id: String,
    device: String,
    person: String,
    sha: String,
    size: i64,
    kind: Option<String>,
    received: i64,
}

/// What a piece's arrival came to (`uploadPiece`).
enum Piece {
    WrongOffset(i64),
    WrongSize(i64, i64),
    Damaged,
    More(i64),
    Done(i64, String),
}

impl Store {
    /// Keeps a file sealed, once (`putFile`); whoever sends it may use it.
    pub fn put_file(&self, bytes: &[u8], kind: &str, owner: &str) -> Result<String, HttpError> {
        let hash = b64u(&sha256(bytes));
        let path = self.dir.join("files").join(&hash);
        let now = self.clock.now();
        if path.exists() {
            self.db.execute(
                "UPDATE files SET unused = ? WHERE hash = ? AND unused IS NOT NULL",
                params![now, hash],
            )?;
        } else {
            atomic_write(
                &path,
                &atrest::seal(self.key(), bytes, &format!("file/{hash}"))?,
                &self.dir.join("tmp"),
            )
            .map_err(|_| server_error())?;
            self.db.execute(
                "INSERT OR IGNORE INTO files (hash, size, type, owner, added, unused) VALUES (?, ?, ?, ?, ?, ?)",
                params![hash, i64::try_from(bytes.len()).unwrap_or(i64::MAX), kind, owner, now, now],
            )?;
        }
        self.db.execute(
            "INSERT OR IGNORE INTO file_people (hash, person) VALUES (?, ?)",
            params![hash, owner],
        )?;
        Ok(hash)
    }

    /// A file's details (`fileInfo`).
    pub fn file_info(&self, hash: &str) -> rusqlite::Result<Option<FileInfo>> {
        self.db
            .query_row(
                "SELECT hash, size, type, pieces FROM files WHERE hash = ?",
                params![hash],
                |r| {
                    Ok(FileInfo {
                        hash: r.get(0)?,
                        size: r.get(1)?,
                        kind: r.get(2)?,
                        pieces: r.get(3)?,
                    })
                },
            )
            .optional()
    }

    /// Part of a file: `length` bytes from `offset` (`readFilePart`).
    pub fn read_file_part(
        &self,
        hash: &str,
        offset: i64,
        length: i64,
    ) -> Result<Vec<u8>, HttpError> {
        let Some(f) = self.file_info(hash)? else {
            return Err(HttpError::new(
                404,
                "not-found",
                "That file isn't on the server.",
            ));
        };
        let from = offset.clamp(0, f.size);
        let to = f.size.min(from + length.max(0));
        let open = |name: &str, label: &str| -> Result<Vec<u8>, HttpError> {
            let blob =
                std::fs::read(self.dir.join("files").join(name)).map_err(|_| server_error())?;
            atrest::open(self.key(), &blob, label).map_err(|_| server_error())
        };
        let cut = |b: &[u8], a: i64, z: i64| -> Vec<u8> {
            let a = usize::try_from(a.max(0)).unwrap_or(0).min(b.len());
            let z = usize::try_from(z.max(0)).unwrap_or(0).min(b.len()).max(a);
            b.get(a..z).map(<[u8]>::to_vec).unwrap_or_default()
        };
        match f.pieces.filter(|p| *p != 0) {
            None => Ok(cut(&open(hash, &format!("file/{hash}"))?, from, to)),
            Some(_) => {
                let mut out = Vec::new();
                let mut i = from / PIECE;
                while i * PIECE < to {
                    let piece = open(&piece_name(hash, i), &format!("file/{hash}/{i}"))?;
                    let len = i64::try_from(piece.len()).unwrap_or(0);
                    out.extend(cut(
                        &piece,
                        (from - i * PIECE).max(0),
                        len.min(to - i * PIECE),
                    ));
                    i += 1;
                }
                Ok(out)
            }
        }
    }

    /// May this person download this file? Whoever sent it, and anyone who can see a record using it (`canReadFile`).
    pub fn can_read_file(&self, person: &str, hash: &str) -> rusqlite::Result<bool> {
        let owner: Option<String> = self
            .db
            .query_row(
                "SELECT owner FROM files WHERE hash = ?",
                params![hash],
                |r| r.get(0),
            )
            .optional()?;
        let Some(owner) = owner else { return Ok(false) };
        if owner == person
            || self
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
        let rows: Vec<(String, String, String, String)> = {
            let mut st = self.db.prepare("SELECT r.coll, r.id, r.owner, r.share FROM file_refs f JOIN records r ON r.coll = f.coll AND r.id = f.id WHERE f.hash = ? AND r.deleted = 0")?;
            let it = st.query_map(params![hash], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?;
            it.collect::<rusqlite::Result<_>>()?
        };
        // (0.36.2, K14: a guest sees a file of something they were given)
        for (c, i, o, s) in rows {
            if self.can_see_in(person, &c, &i, &o, &s)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn upload(&self, id: &str) -> rusqlite::Result<Option<Upload>> {
        self.db
            .query_row(
                "SELECT id, device, person, sha, size, type, received FROM uploads WHERE id = ?",
                params![id],
                |r| {
                    Ok(Upload {
                        id: r.get(0)?,
                        device: r.get(1)?,
                        person: r.get(2)?,
                        sha: r.get(3)?,
                        size: r.get(4)?,
                        kind: r.get(5)?,
                        received: r.get(6)?,
                    })
                },
            )
            .optional()
    }

    /// An upload and its pieces go (`dropUpload`).
    pub fn drop_upload(&self, id: &str) -> rusqlite::Result<()> {
        let dir = self.dir.join("uploads");
        if let Ok(it) = std::fs::read_dir(&dir) {
            for e in it.flatten() {
                if e.file_name()
                    .to_string_lossy()
                    .starts_with(&format!("{id}.p"))
                {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        self.db
            .execute("DELETE FROM uploads WHERE id = ?", params![id])?;
        Ok(())
    }

    /// Uploads nobody carried on with since `older_than` go (`dropStaleUploads`).
    pub fn drop_stale_uploads(&self, older_than: i64) -> rusqlite::Result<usize> {
        let ids: Vec<String> = {
            let mut st = self
                .db
                .prepare("SELECT id FROM uploads WHERE updated < ?")?;
            let it = st.query_map(params![older_than], |r| r.get(0))?;
            it.collect::<rusqlite::Result<_>>()?
        };
        for id in &ids {
            self.drop_upload(id)?;
        }
        Ok(ids.len())
    }

    /// Starts (or carries on with) a big file: `None` when the server has it and this person may have it (`startUpload`).
    fn start_upload(
        &self,
        device: &str,
        person: &str,
        sha: &str,
        size: i64,
        kind: &str,
    ) -> rusqlite::Result<Option<Upload>> {
        let now = self.clock.now();
        if self.file_info(sha)?.is_some() && self.can_read_file(person, sha)? {
            self.db.execute(
                "UPDATE files SET unused = ? WHERE hash = ? AND unused IS NOT NULL",
                params![now, sha],
            )?;
            return Ok(None);
        }
        let id = format!(
            "up_{}",
            b64u(&sha256(format!("{device}\n{sha}").as_bytes()))
                .chars()
                .take(16)
                .collect::<String>()
        );
        if let Some(u) = self.upload(&id)? {
            if u.size == size {
                return Ok(Some(u));
            }
            self.drop_upload(&id)?;
        }
        self.db.execute(
            "INSERT INTO uploads (id, device, person, sha, size, type, received, started, updated) VALUES (?, ?, ?, ?, ?, ?, 0, ?, ?)",
            params![id, device, person, sha, size, kind, now, now],
        )?;
        self.upload(&id)
    }

    /// The next piece of an upload (`uploadPiece`).
    fn upload_piece(
        &self,
        id: &str,
        offset: i64,
        bytes: &[u8],
    ) -> Result<Option<Piece>, HttpError> {
        let Some(u) = self.upload(id)? else {
            return Ok(None);
        };
        if offset != u.received {
            return Ok(Some(Piece::WrongOffset(u.received)));
        }
        let want = PIECE.min(u.size - u.received);
        let len = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
        if len != want {
            return Ok(Some(Piece::WrongSize(u.received, want)));
        }
        let i = u.received / PIECE;
        let tmp = self.dir.join("tmp");
        atomic_write(
            &self.dir.join("uploads").join(format!("{id}.p{i:06}")),
            &atrest::seal(self.key(), bytes, &format!("file/{}/{i}", u.sha))?,
            &tmp,
        )
        .map_err(|_| server_error())?;
        let received = u.received + len;
        self.db.execute(
            "UPDATE uploads SET received = ?, updated = ? WHERE id = ?",
            params![received, self.clock.now(), id],
        )?;
        if received < u.size {
            return Ok(Some(Piece::More(received)));
        }
        let count = (u.size + PIECE - 1) / PIECE;
        let mut h = Sha256::new();
        for k in 0..count {
            let blob = std::fs::read(self.dir.join("uploads").join(format!("{id}.p{k:06}")))
                .map_err(|_| server_error())?;
            h.update(
                atrest::open(self.key(), &blob, &format!("file/{}/{k}", u.sha))
                    .map_err(|_| server_error())?,
            );
        }
        if b64u(&h.finalize()) != u.sha {
            self.drop_upload(id)?;
            return Ok(Some(Piece::Damaged));
        }
        let now = self.clock.now();
        if self.file_info(&u.sha)?.is_none() {
            for k in 0..count {
                std::fs::rename(
                    self.dir.join("uploads").join(format!("{id}.p{k:06}")),
                    self.dir.join("files").join(piece_name(&u.sha, k)),
                )
                .map_err(|_| server_error())?;
            }
            self.db.execute(
                "INSERT OR IGNORE INTO files (hash, size, type, owner, added, unused, pieces) VALUES (?, ?, ?, ?, ?, ?, ?)",
                params![u.sha, u.size, u.kind, u.person, now, now, count],
            )?;
        } else {
            self.db.execute(
                "UPDATE files SET unused = ? WHERE hash = ? AND unused IS NOT NULL",
                params![now, u.sha],
            )?;
        }
        self.db.execute(
            "INSERT OR IGNORE INTO file_people (hash, person) VALUES (?, ?)",
            params![u.sha, u.person],
        )?;
        self.drop_upload(id)?;
        Ok(Some(Piece::Done(u.size, u.sha)))
    }

    /// A record's old versions move to its new id (`moveVersions`).
    fn move_versions(&self, coll: &str, from: &str, to: &str) -> rusqlite::Result<()> {
        let rows: Vec<(i64, i64, Option<String>, Vec<u8>)> = {
            let mut st = self
                .db
                .prepare("SELECT rev, saved, by, data FROM versions WHERE coll = ? AND id = ?")?;
            let it = st.query_map(params![coll, from], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?;
            it.collect::<rusqlite::Result<_>>()?
        };
        for (rev, saved, by, blob) in rows {
            if let Ok(plain) = atrest::open(self.key(), &blob, &format!("{coll}/{from}")) {
                let sealed = seal_bytes(self.key(), &plain, &format!("{coll}/{to}"))?;
                self.db.execute("INSERT OR IGNORE INTO versions (coll, id, rev, saved, by, data) VALUES (?, ?, ?, ?, ?, ?)", params![coll, to, rev, saved, by, sealed])?;
            }
        }
        self.db.execute(
            "DELETE FROM versions WHERE coll = ? AND id = ?",
            params![coll, from],
        )?;
        Ok(())
    }

    /// Moves a record to a new id, with its history, link and contents (`moveRecord`). Gives (rev, merged).
    pub fn move_record(
        &self,
        coll: &str,
        from: &str,
        to: &str,
        by: &str,
    ) -> Result<Option<(i64, bool)>, HttpError> {
        let Some(r) = self.get_record(coll, from)?.filter(|r| !r.deleted) else {
            return Ok(None);
        };
        let there = self.get_record(coll, to)?;
        let now = self.clock.now();
        let (rev, merged) = match there.filter(|t| !t.deleted) {
            Some(t) => {
                if let Some(plain) = r
                    .data
                    .as_ref()
                    .and_then(|b| atrest::open(self.key(), b, &format!("{coll}/{from}")).ok())
                {
                    let sealed = atrest::seal(self.key(), &plain, &format!("{coll}/{to}"))?;
                    self.db.execute("INSERT OR IGNORE INTO versions (coll, id, rev, saved, by, data) VALUES (?, ?, ?, ?, ?, ?)", params![coll, to, r.rev, now, r.by, sealed])?;
                }
                self.move_versions(coll, from, to)?;
                (t.rev, true)
            }
            None => {
                self.db.execute(
                    "DELETE FROM versions WHERE coll = ? AND id = ?",
                    params![coll, to],
                )?;
                let data = self.read_data(&r);
                let rev = self.put_record(
                    coll,
                    to,
                    &r.owner,
                    &r.share,
                    false,
                    data.as_ref(),
                    Some(by),
                    false,
                    None,
                )?;
                self.move_versions(coll, from, to)?;
                self.db.execute(
                    "UPDATE feeds SET id = ? WHERE coll = ? AND id = ?",
                    params![to, coll, from],
                )?;
                (rev, false)
            }
        };
        for (cc, field) in refers(coll) {
            let kids: Vec<crate::records::RecordRow> = if cc == "mealplan" {
                self.all_live("mealplan")?
                    .into_iter()
                    .map(|(k, _)| k)
                    .collect()
            } else {
                let mut st = self.db.prepare("SELECT r.* FROM parents p JOIN records r ON r.coll = p.coll AND r.id = p.id WHERE p.coll = ? AND p.parent = ? AND r.deleted = 0")?;
                let ids: Vec<(String, String)> = st
                    .query_map(params![cc, from], |x| Ok((x.get("coll")?, x.get("id")?)))?
                    .collect::<rusqlite::Result<_>>()?;
                let mut v = Vec::new();
                for (c, i) in ids {
                    if let Some(k) = self.get_record(&c, &i)? {
                        v.push(k);
                    }
                }
                v
            };
            for k in kids {
                if k.coll == coll && k.id == from {
                    continue;
                }
                let Some(mut kd) = self.read_data(&k) else {
                    continue;
                };
                if kd.get(field).and_then(Value::as_str) != Some(from) {
                    continue;
                }
                crate::json::set(&mut kd, field, json!(to));
                self.put_record(
                    cc,
                    &k.id,
                    &k.owner,
                    &k.share,
                    false,
                    Some(&kd),
                    k.by.as_deref(),
                    false,
                    None,
                )?;
            }
        }
        self.put_record(
            coll,
            from,
            &r.owner,
            &r.share,
            true,
            None,
            Some(by),
            false,
            None,
        )?;
        self.db.execute(
            "DELETE FROM versions WHERE coll = ? AND id = ?",
            params![coll, from],
        )?;
        self.db.execute(
            "DELETE FROM hidden WHERE coll = ? AND id = ?",
            params![coll, from],
        )?;
        Ok(Some((rev, merged)))
    }
}

/// `Number(query.get(k))`: a missing value is `Number(null)`, 0.
fn qnum(c: &Ctx, k: &str) -> f64 {
    match c.q(k) {
        None => 0.0,
        Some(v) => crate::jsstr::js_number(&json!(v)),
    }
}

/// `PUT /api/v1/files`: a file, sealed and kept once.
pub fn put(c: &mut Ctx) -> Result<Answer, HttpError> {
    if c.raw.is_empty() {
        return Err(HttpError::new(400, "empty", "That file is empty."));
    }
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let s = app.store()?;
    let len = i64::try_from(c.raw.len()).unwrap_or(i64::MAX);
    app.disk_room(&s.dir, len)?;
    app.room_for(&s, &dev.person, len)?;
    let kind = c
        .header("x-plenty-type")
        .or_else(|| c.header("content-type"))
        .unwrap_or_else(|| "application/octet-stream".into());
    let hash = s.put_file(&c.raw, &crate::jsstr::js_slice(&kind, 100), &dev.person)?;
    Ok(Answer::Json(json!({ "hash": hash, "size": len })))
}

/// `GET /api/v1/files/<hash>` (whole, or `?offset=&length=`).
pub fn get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let hash = c.m.first().cloned().unwrap_or_default();
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    let info = if s.can_read_file(&dev.person, &hash)? {
        s.file_info(&hash)?
    } else {
        None
    };
    let Some(info) = info else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That file isn't on the server.",
        ));
    };
    if c.q("offset").is_some() || c.q("length").is_some() {
        let o = qnum(c, "offset");
        let offset = if o.is_finite() && o != 0.0 {
            o.max(0.0)
        } else {
            0.0
        };
        let l = qnum(c, "length");
        #[allow(clippy::cast_precision_loss)]
        let length = (if l.is_finite() && l != 0.0 {
            l
        } else {
            PIECE as f64
        })
        .max(0.0)
        .min(BIG_PIECE_MAX as f64);
        #[allow(clippy::cast_possible_truncation)]
        let bytes = s.read_file_part(&hash, offset as i64, length as i64)?;
        return Ok(Answer::File {
            bytes,
            content_type: "application/octet-stream".into(),
            name: None,
        });
    }
    if info.size > WHOLE_MAX {
        return Err(HttpError::new(
            413,
            "too-big",
            "That file is big: ask for it in parts (offset and length), or update the app.",
        ));
    }
    let bytes = s.read_file_part(&hash, 0, info.size)?;
    Ok(Answer::File {
        bytes,
        content_type: info
            .kind
            .filter(|k| !k.is_empty())
            .unwrap_or_else(|| "application/octet-stream".into()),
        name: None,
    })
}

/// `GET /api/v1/files/<hash>/info`.
pub fn info(c: &mut Ctx) -> Result<Answer, HttpError> {
    let hash = c.m.first().cloned().unwrap_or_default();
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    let info = if s.can_read_file(&dev.person, &hash)? {
        s.file_info(&hash)?
    } else {
        None
    };
    let Some(i) = info else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That file isn't on the server.",
        ));
    };
    Ok(Answer::Json(
        json!({ "hash": i.hash, "size": i.size, "type": i.kind.filter(|k| !k.is_empty()).unwrap_or_else(|| "application/octet-stream".into()), "piece": PIECE }),
    ))
}

/// `POST /api/v1/uploads`: starts (or finds) a big file's upload.
pub fn upload_start(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let size = crate::jsstr::js_number(c.body.get("size").unwrap_or(&Value::Null));
    let sha = crate::jsstr::js_string(c.body.get("sha"));
    #[allow(clippy::cast_precision_loss)]
    if !(size.fract() == 0.0 && size >= 1.0 && size <= UPLOAD_MAX as f64) {
        return Err(HttpError::new(
            400,
            "size",
            "Say how big the file is (up to 4 GB).",
        ));
    }
    #[allow(clippy::cast_possible_truncation)]
    let size = size as i64;
    if !crate::is_sha256(&sha) {
        return Err(HttpError::new(
            400,
            "sha",
            "Say the file's SHA-256 (base64url).",
        ));
    }
    let kind = crate::jsstr::js_slice(
        &crate::jsstr::js_string(Some(
            c.body
                .get("type")
                .filter(|v| !v.is_null())
                .unwrap_or(&json!("application/octet-stream")),
        )),
        100,
    );
    let s = app.store()?;
    let Some(u) = s.start_upload(&dev.id, &dev.person, &sha, size, &kind)? else {
        return Ok(Answer::Json(
            json!({ "done": true, "hash": sha, "size": size }),
        ));
    };
    if u.received == 0 {
        app.disk_room(&s.dir, size)?;
        let uploading: i64 = s.db.query_row(
            "SELECT COALESCE(SUM(size), 0) AS n FROM uploads WHERE person = ?",
            params![dev.person],
            |r| r.get(0),
        )?;
        if let Err(e) = app.room_for(&s, &dev.person, uploading) {
            s.drop_upload(&u.id)?;
            return Err(e);
        }
    }
    Ok(Answer::Json(
        json!({ "id": u.id, "offset": u.received, "size": u.size, "piece": PIECE }),
    ))
}

fn my_upload(s: &Store, id: &str, dev: &crate::store::Device) -> Result<Upload, HttpError> {
    s.upload(id)?.filter(|u| u.device == dev.id).ok_or_else(|| {
        HttpError::new(
            404,
            "not-found",
            "That upload isn't on the server any more. Start again.",
        )
    })
}

/// `GET /api/v1/uploads/<id>`: how far it got.
pub fn upload_where(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    let u = my_upload(&s, &id, &dev)?;
    Ok(Answer::Json(
        json!({ "id": u.id, "offset": u.received, "size": u.size, "piece": PIECE }),
    ))
}

/// `PUT /api/v1/uploads/<id>?offset=`: the next piece.
pub fn upload_piece(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    my_upload(&s, &id, &dev)?;
    let offset = qnum(c, "offset");
    if !(offset.fract() == 0.0 && offset.abs() <= 9_007_199_254_740_991.0) {
        return Err(HttpError::new(
            400,
            "offset",
            "Say where this piece starts (?offset=).",
        ));
    }
    #[allow(clippy::cast_possible_truncation)]
    let r = s
        .upload_piece(&id, offset as i64, &c.raw)?
        .ok_or_else(server_error)?;
    let with_offset = |status: u16, code: &str, words: String, at: i64| {
        let mut e = HttpError::new(status, code, words);
        let mut m = serde_json::Map::new();
        m.insert("offset".into(), json!(at));
        e.extra = Some(Box::new(m));
        e
    };
    match r {
        Piece::WrongOffset(at) => Err(with_offset(
            409,
            "offset",
            format!("The server has {at} bytes of this file: carry on from there."),
            at,
        )),
        Piece::WrongSize(at, want) => Err(with_offset(
            400,
            "piece",
            format!("Send pieces of {want} bytes here."),
            at,
        )),
        Piece::Damaged => Err(HttpError::new(
            400,
            "checksum",
            "The file arrived damaged (its SHA-256 doesn't match). Start again.",
        )),
        Piece::More(at) => Ok(Answer::Json(json!({ "offset": at, "done": false }))),
        Piece::Done(at, hash) => Ok(Answer::Json(
            json!({ "offset": at, "done": true, "hash": hash }),
        )),
    }
}

/// `POST /api/v1/move`: a new install takes over what an old install of the same person sent.
pub fn move_records(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let Some(list) = c.body.get("moves").and_then(Value::as_array).cloned() else {
        return Err(HttpError::new(400, "moves", "Send { moves: [...] }."));
    };
    if list.len() > 1000 {
        return Err(HttpError::new(
            413,
            "too-many",
            "Send at most 1000 moves at a time.",
        ));
    }
    let mut s = app.store()?;
    let own = prefix_of(&dev.id);
    let mine: Vec<String> = s
        .restore_out(&dev.id)?
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.get("prefix").and_then(Value::as_str).map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let ok_id = |id: &str| {
        (1..=128).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'))
    };
    s.db.execute_batch("BEGIN IMMEDIATE")?;
    let mut results = Vec::new();
    for mv in &list {
        let c_ = crate::jsstr::js_string(mv.get("c"));
        let from = crate::jsstr::js_string(mv.get("from"));
        let to = crate::jsstr::js_string(mv.get("to"));
        let r = (|| -> Result<Value, HttpError> {
            let base = json!({ "c": c_, "from": from, "to": to });
            let err = |code: &str| {
                let mut b = base.clone();
                crate::json::set(&mut b, "error", json!(code));
                b
            };
            if !crate::join::COLLECTIONS.contains(&c_.as_str())
                || !ok_id(&from)
                || !ok_id(&to)
                || !to.starts_with(&own)
            {
                return Ok(err("bad"));
            }
            let from_mine = from.starts_with(&own)
                || (from.chars().nth(12) == Some('.') && mine.contains(&prefix_of(&from)));
            if !from_mine {
                return Ok(err("not-yours"));
            }
            let Some(r) = s.get_record(&c_, &from)?.filter(|r| !r.deleted) else {
                return Ok(err("gone"));
            };
            if r.owner != dev.person {
                return Ok(err("not-yours"));
            }
            let mut ok = base.clone();
            crate::json::set(&mut ok, "ok", json!(true));
            if from == to {
                crate::json::set(&mut ok, "rev", json!(r.rev));
                crate::json::set(&mut ok, "merged", json!(false));
                return Ok(ok);
            }
            if s.get_record(&c_, &to)?
                .is_some_and(|t| !t.deleted && t.owner != dev.person)
            {
                return Ok(err("taken"));
            }
            let (rev, merged) = s
                .move_record(&c_, &from, &to, &dev.id)?
                .ok_or_else(server_error)?;
            crate::json::set(&mut ok, "rev", json!(rev));
            crate::json::set(&mut ok, "merged", json!(merged));
            Ok(ok)
        })();
        match r {
            Ok(v) => results.push(v),
            Err(e) => {
                let _ = s.db.execute_batch("ROLLBACK");
                return Err(e);
            }
        }
    }
    s.db.execute_batch("COMMIT")?;
    let moved = results
        .iter()
        .filter(|x| x.get("ok").is_some() && x.get("from") != x.get("to"))
        .count();
    if moved > 0 {
        s.note(
            "records-moved",
            &json!({ "device": dev.id, "moved": moved }),
        )?;
    }
    s.touch_device(&dev.id, None, None, None, Some(app.clock.now()), None)?;
    let rev = s.rev()?;
    Ok(Answer::Json(json!({ "results": results, "rev": rev })))
}
