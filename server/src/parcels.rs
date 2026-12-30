//! Sending files through Plenty Connect (`src/parcels.mjs`, Plenty Files 0.4.0): a mailbox for handing a file to
//! someone in the household, not storage. The sending phone seals the file and its name end to end, so the server
//! keeps only sealed bytes (`DATA_DIR/parcels/<id>`) until they're picked up, turned down, cancelled, or 7 days pass.

use crate::api::{Answer, Ctx};
use crate::error::{server_error, HttpError};
use crate::jsstr::{js_len, js_string, js_trim};
use crate::store::Store;
use plenty_crypto::atrest;
use plenty_crypto::encoding::b64u;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Map, Value};
use std::io::{Read, Write};

const GB: f64 = 1_073_741_824.0;
const DAYS: i64 = 7;
const WAITING_MAX: i64 = 200;

fn not_found() -> HttpError {
    HttpError::new(
        404,
        "not-found",
        "That file isn't waiting on the server (it was picked up, cancelled or ran out of time).",
    )
}

/// `${Math.round(n / GB * 10) / 10} GB`.
fn gb_of(n: f64) -> String {
    format!(
        "{} GB",
        crate::json::js_double((n / GB * 10.0 + 0.5).floor() / 10.0)
    )
}

fn is_id(id: &str, prefix: &str, n: usize) -> bool {
    id.strip_prefix(prefix).is_some_and(|r| {
        r.len() == n
            && r.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    })
}

/// The limits (`limits`): the defaults with the web page's on top.
fn limits(s: &Store) -> Result<Value, HttpError> {
    let mut m = Map::new();
    m.insert("maxBytes".into(), json!(2_147_483_648_i64));
    m.insert("perPersonBytes".into(), json!(10_737_418_240_i64));
    if let Some(Value::Object(p)) = s.house()?.as_ref().and_then(|h| h.get("parcels")) {
        for (k, v) in p {
            m.insert(k.clone(), v.clone());
        }
    }
    Ok(Value::Object(m))
}

fn lim(l: &Value, k: &str) -> f64 {
    l.get(k).map_or(f64::NAN, crate::jsstr::js_number)
}

struct Parcel {
    id: String,
    from_person: String,
    from_device: String,
    to_person: String,
    keys: String,
    name: String,
    size: i64,
    sha: String,
    sent: i64,
    expires: i64,
    uploaded: Option<i64>,
    body: Option<String>,
}

impl Parcel {
    fn body_id(&self) -> &str {
        self.body.as_deref().unwrap_or(&self.id)
    }
}

fn row_of(s: &Store, id: &str) -> Result<Option<Parcel>, HttpError> {
    if !is_id(id, "pcl_", 16) {
        return Ok(None);
    }
    Ok(s.db
        .query_row("SELECT id, from_person, from_device, to_person, keys, name, size, sha, sent, expires, uploaded, body FROM parcels WHERE id = ?", params![id], |r| {
            Ok(Parcel {
                id: r.get(0)?,
                from_person: r.get(1)?,
                from_device: r.get(2)?,
                to_person: r.get(3)?,
                keys: r.get(4)?,
                name: r.get(5)?,
                size: r.get(6)?,
                sha: r.get(7)?,
                sent: r.get(8)?,
                expires: r.get(9)?,
                uploaded: r.get(10)?,
                body: r.get(11)?,
            })
        })
        .optional()?)
}

/// A person's devices that can be sent to: on the server, with an inbox key (`inboxesOf`).
fn inboxes_of(s: &Store, person: &str) -> Result<Vec<Value>, HttpError> {
    let mut st = s.db.prepare("SELECT k.device AS id, k.key, k.app FROM inbox_keys k JOIN devices d ON d.id = k.device WHERE d.person = ? AND d.removed IS NULL ORDER BY k.added")?;
    let it = st.query_map(params![person], |r| Ok(json!({ "id": r.get::<_, String>(0)?, "key": r.get::<_, String>(1)?, "app": r.get::<_, Option<String>>(2)? })))?;
    Ok(it.collect::<rusqlite::Result<_>>()?)
}

/// `PUT /api/v1/inbox-key` `{ key, app }`.
pub fn set_inbox_key(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let k = js_trim(&js_string(c.body.get("key"))).to_string();
    if js_len(&k) > 400 {
        return Err(HttpError::new(
            400,
            "key",
            "That inbox key isn't one Plenty Connect can use.",
        ));
    }
    crate::join::check_public_key(&k)?;
    let a = match c.body.get("app") {
        None | Some(Value::Null) => "files".to_string(),
        Some(v) => js_string(Some(v)),
    };
    let a: String = crate::jsstr::js_slice(&a, 40)
        .chars()
        .filter(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || *ch == '.')
        .collect();
    let a = if a.is_empty() { "files".to_string() } else { a };
    let s = c.app.store()?;
    s.db.execute(
        "INSERT INTO inbox_keys (device, key, app, added) VALUES (?, ?, ?, ?) ON CONFLICT(device) DO UPDATE SET key = excluded.key, app = excluded.app, added = excluded.added",
        params![dev.id, k, a, s.clock.now()],
    )?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `GET /api/v1/people`: everyone still on the server, with the devices that can take files.
pub fn people(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    // 0.36.2 (K14): a guest sees only some
    let seen = crate::guests::people_seen(&s, &dev.person)?;
    let mut out = Vec::new();
    for p in s
        .people()?
        .into_iter()
        .filter(|p| p.gone.is_none_or(|g| g == 0))
        .filter(|p| crate::guests::shown(seen.as_deref(), &p.id))
    {
        out.push(json!({ "id": p.id, "name": p.name, "devices": inboxes_of(&s, &p.id)? }));
    }
    Ok(Answer::Json(json!({ "people": out })))
}

/// `POST /api/v1/parcels` `{ to, keys, name, size, sha256, sameBodyAs? }`: a new parcel, before its body comes.
#[allow(clippy::too_many_lines)]
pub fn create(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    app.per_person(&dev.person, "parcels", 60, 3_600_000)?;
    let s = app.store()?;
    let body = &c.body;
    let to = js_string(body.get("to"));
    let them = s
        .person(&to)?
        .filter(|p| p.gone.is_none_or(|g| g == 0))
        .ok_or_else(|| HttpError::new(404, "person", "That person isn't on this server."))?;
    let size = body.get("size").map_or(f64::NAN, crate::jsstr::js_number);
    if !(size.is_finite() && size.fract() == 0.0 && size.abs() <= 9_007_199_254_740_991.0)
        || size < 1.0
    {
        return Err(HttpError::new(
            400,
            "size",
            "Say how big the sealed file is, in bytes.",
        ));
    }
    #[allow(clippy::cast_possible_truncation)]
    let size_i = size as i64;
    let sha = js_string(body.get("sha256"));
    if !crate::is_sha256(&sha) {
        return Err(HttpError::new(
            400,
            "sha256",
            "Say the sealed file's SHA-256 (base64url, 43 characters).",
        ));
    }
    let name = js_string(body.get("name"));
    if name.is_empty() || js_len(&name) > 1024 {
        return Err(HttpError::new(
            400,
            "name",
            "Send the sealed name (up to 1 KB).",
        ));
    }
    let keys = match body.get("keys") {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    if keys.is_empty() {
        return Err(HttpError::new(
            400,
            "keys",
            "Wrap the file's key for at least one of their devices.",
        ));
    }
    let theirs: Vec<String> = inboxes_of(&s, &to)?
        .iter()
        .filter_map(|d| d.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();
    for (d, k) in &keys {
        if !is_id(d, "dev_", 12) || !theirs.contains(d) {
            return Err(HttpError::new(
                400,
                "keys",
                format!(
                    "That isn't one of {}'s devices that can take files.",
                    them.name
                ),
            ));
        }
        if !k
            .as_str()
            .is_some_and(|k| !k.is_empty() && js_len(k) <= 1024)
        {
            return Err(HttpError::new(
                400,
                "keys",
                "Each wrapped key is a string (up to 1 KB).",
            ));
        }
    }
    let now = s.clock.now();
    // 0.20.3: the same sealed bytes as one of the sender's other waiting parcels (kept once, however many people)
    let mut same_body: Option<String> = None;
    if let Some(other_id) = body.get("sameBodyAs").filter(|v| !v.is_null()) {
        let other = row_of(&s, &js_string(Some(other_id)))?;
        match other {
            Some(o) if o.from_person == dev.person && o.expires > now && o.sha == sha && o.size == size_i => same_body = Some(o.body_id().to_string()),
            _ => return Err(HttpError::new(409, "body-gone", "That earlier file isn't waiting any more, or isn't these bytes. Send this one with its own body.")),
        }
    }
    let l = limits(&s)?;
    let (max, per) = (lim(&l, "maxBytes"), lim(&l, "perPersonBytes"));
    if size > max {
        return Err(HttpError::new(
            413,
            "too-big",
            format!(
                "That file is too big to send through Plenty Connect (the most is {}).",
                gb_of(max)
            ),
        ));
    }
    let waiting_for: i64 = s.db.query_row(
        "SELECT COALESCE(SUM(size), 0) AS n FROM parcels WHERE to_person = ?",
        params![to],
        |r| r.get(0),
    )?;
    #[allow(clippy::cast_precision_loss)]
    if waiting_for as f64 + size > per {
        return Err(HttpError::new(413, "too-much-waiting", format!("{} has too many files waiting already (up to {}). Try again once they've picked some up.", them.name, gb_of(per))));
    }
    let from_bytes = s.parcel_bytes_from(&dev.person)?;
    let from_count: i64 = s.db.query_row(
        "SELECT COUNT(*) AS c FROM parcels WHERE from_person = ?",
        params![dev.person],
        |r| r.get(0),
    )?;
    #[allow(clippy::cast_precision_loss)]
    if from_bytes as f64 + if same_body.is_some() { 0.0 } else { size } > per
        || from_count >= WAITING_MAX
    {
        return Err(HttpError::new(413, "too-much-sent", format!("You have too many files waiting to be picked up already (up to {}). Cancel some, or wait until they're picked up.", gb_of(per))));
    }
    let more = if same_body.is_some() { 0 } else { size_i };
    app.disk_room(&s.dir, more)?;
    app.room_for(&s, &dev.person, more)?;
    let id = format!("pcl_{}", b64u(&plenty_crypto::keys::random_bytes(12)));
    let there = same_body
        .as_ref()
        .is_some_and(|b| s.dir.join("parcels").join(b).exists());
    let expires = now + DAYS * 86_400_000;
    let sealed_keys = atrest::seal_text(
        s.key(),
        &crate::json::stringify(&Value::Object(keys)),
        &format!("parcel-keys/{id}"),
    )?;
    let sealed_name = atrest::seal_text(s.key(), &name, &format!("parcel-name/{id}"))?;
    s.db.execute(
        "INSERT INTO parcels (id, from_person, from_device, to_person, keys, name, size, sha, sent, expires, uploaded, body) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            id,
            dev.person,
            dev.id,
            to,
            sealed_keys,
            sealed_name,
            size_i,
            sha,
            now,
            expires,
            there.then_some(now),
            same_body
        ],
    )?;
    drop(s);
    let mut s = app.store()?;
    // (never the name, nor who it's for: only that one was sent)
    s.note(
        "parcel-sent",
        &json!({ "device": dev.id, "size": size_i, "shared": same_body.is_some() }),
    )?;
    let mut out = json!({ "id": id, "expires": expires });
    if there {
        crate::json::set(&mut out, "uploaded", json!(true));
    }
    Ok(Answer::Json(out))
}

/// `PUT /api/v1/parcels/:id/body`: the sealed bytes from the sending device, once, checked against what it said.
pub fn receive(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let declared = c
        .header("content-length")
        .map(|v| crate::jsstr::js_number(&Value::String(v)));
    let sha = c.header("x-content-sha256").unwrap_or_default();
    let id = c.m.first().cloned().unwrap_or_default();
    let (p, dir) = {
        let s = app.store()?;
        #[allow(clippy::cast_possible_truncation)]
        let room = declared
            .filter(|n| n.is_finite() && *n > 0.0)
            .map_or(0, |n| n as i64);
        app.disk_room(&s.dir, room)?;
        let p = row_of(&s, &id)?
            .filter(|p| p.from_device == dev.id)
            .ok_or_else(not_found)?;
        (p, s.dir.join("parcels"))
    };
    if p.uploaded.is_some() {
        return Err(HttpError::new(
            409,
            "uploaded",
            "That file is already on the server.",
        ));
    }
    if sha != p.sha {
        return Err(HttpError::new(
            400,
            "checksum",
            "That isn't the file this was for (its SHA-256 is different).",
        ));
    }
    #[allow(clippy::cast_precision_loss)]
    if declared.is_some_and(|n| n.is_finite() && n != p.size as f64) {
        return Err(HttpError::new(
            400,
            "size",
            format!("Send exactly {} bytes for this file.", p.size),
        ));
    }
    let mut input = c.stream.take().ok_or_else(server_error)?;
    let part = dir.join(format!("{id}.part"));
    let got = (|| -> Result<(), HttpError> {
        use sha2::Digest;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&part)
            .map_err(|_| server_error())?;
        let mut h = sha2::Sha256::new();
        let mut size: i64 = 0;
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = input.read(&mut buf).map_err(|_| server_error())?;
            if n == 0 {
                break;
            }
            size += i64::try_from(n).unwrap_or(i64::MAX);
            if size > p.size {
                return Err(HttpError::new(
                    400,
                    "size",
                    format!("Send exactly {} bytes for this file.", p.size),
                ));
            }
            let chunk = buf.get(..n).unwrap_or_default();
            h.update(chunk);
            f.write_all(chunk).map_err(|_| server_error())?;
        }
        f.flush().map_err(|_| server_error())?;
        if size != p.size {
            return Err(HttpError::new(
                400,
                "size",
                format!(
                    "That was {size} bytes; this file is {}. Send it again.",
                    p.size
                ),
            ));
        }
        if b64u(&h.finalize()) != p.sha {
            return Err(HttpError::new(
                400,
                "checksum",
                "The file arrived damaged (its SHA-256 doesn't match). Send it again.",
            ));
        }
        std::fs::rename(&part, dir.join(p.body_id())).map_err(|_| server_error())
    })();
    if let Err(e) = got {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    // every parcel sharing these bytes is ready now (0.20.3)
    let s = app.store()?;
    s.db.execute(
        "UPDATE parcels SET uploaded = ? WHERE id = ? OR body = ?",
        params![s.clock.now(), p.body_id(), p.body_id()],
    )?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `GET /api/v1/parcels`: what's waiting for this device (only ones whose body is here, with a key for it).
pub fn list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    let names: Vec<(String, String)> = s.people()?.into_iter().map(|p| (p.id, p.name)).collect();
    let ids: Vec<String> = {
        let mut st = s.db.prepare("SELECT id FROM parcels WHERE to_person = ? AND uploaded IS NOT NULL AND expires > ? ORDER BY sent")?;
        let it = st.query_map(params![dev.person, s.clock.now()], |r| r.get(0))?;
        it.collect::<rusqlite::Result<_>>()?
    };
    let mut out = Vec::new();
    for id in ids {
        let Some(p) = row_of(&s, &id)? else { continue };
        let k: Map<String, Value> = serde_json::from_str(&atrest::open_text(
            s.key(),
            &p.keys,
            &format!("parcel-keys/{}", p.id),
        ))
        .ok()
        .and_then(|v: Value| v.as_object().cloned())
        .unwrap_or_default();
        let Some(key) = k.get(&dev.id) else { continue };
        let from_name = names
            .iter()
            .find(|(i, _)| *i == p.from_person)
            .map_or_else(|| "Someone".to_string(), |(_, n)| n.clone());
        out.push(json!({
            "id": p.id, "from": p.from_person, "fromName": from_name, "size": p.size, "sent": p.sent, "expires": p.expires,
            "key": key, "name": atrest::open_text(s.key(), &p.name, &format!("parcel-name/{}", p.id)),
        }));
    }
    Ok(Answer::Json(json!({ "parcels": out })))
}

/// `GET /api/v1/parcels/limits`.
pub fn limits_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    Ok(Answer::Json(limits(&s)?))
}

/// `GET /api/v1/parcels/:id/body`: the sealed bytes, streamed to the recipient (and only them).
pub fn send(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    let id = c.m.first().cloned().unwrap_or_default();
    let p = row_of(&s, &id)?;
    let path = s
        .dir
        .join("parcels")
        .join(p.as_ref().map_or(id.as_str(), Parcel::body_id));
    let Some(p) = p.filter(|p| {
        p.to_person == dev.person
            && p.uploaded.is_some()
            && p.expires > s.clock.now()
            && path.exists()
    }) else {
        return Err(not_found());
    };
    let len = std::fs::metadata(&path).map_err(|_| server_error())?.len();
    Ok(Answer::Stream {
        path,
        len,
        headers: vec![
            ("content-type", "application/octet-stream".into()),
            ("cache-control", "no-store".into()),
            ("x-content-type-options", "nosniff".into()),
            ("x-content-sha256", p.sha),
        ],
        remove: false,
    })
}

/// `DELETE /api/v1/parcels/:id`: picked up or turned down (the recipient), or cancelled (whoever sent it).
pub fn remove(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    let p = row_of(&s, &c.m.first().cloned().unwrap_or_default())?
        .filter(|p| p.to_person == dev.person || p.from_person == dev.person)
        .ok_or_else(not_found)?;
    s.drop_parcel(&p.id)?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `GET /api/v1/web/parcels`.
pub fn web_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    Ok(Answer::Json(json!({ "limits": limits(&s)? })))
}

/// `PUT /api/v1/web/parcels` `{ maxBytes, perPersonBytes }` (`setLimits`).
pub fn web_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut s = app.store()?;
    let cur = limits(&s)?;
    let check = |v: Option<&Value>, what: &str| -> Result<Value, HttpError> {
        match v {
            None | Some(Value::Null) => Ok(cur.get(what).cloned().unwrap_or(Value::Null)),
            Some(x) => {
                let n = crate::jsstr::js_number(x);
                if !(n.is_finite() && n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0)
                    || n < 1_048_576.0
                    || n > 1024.0 * GB
                {
                    return Err(HttpError::new(
                        400,
                        what,
                        "Pick a size between 1 MB and 1024 GB.",
                    ));
                }
                Ok(crate::json::js_numbers(json!(n)))
            }
        }
    };
    let max = check(c.body.get("maxBytes"), "maxBytes")?;
    let per = check(c.body.get("perPersonBytes"), "perPersonBytes")?;
    if crate::jsstr::js_number(&max) > crate::jsstr::js_number(&per) {
        return Err(HttpError::new(
            400,
            "maxBytes",
            "The biggest file can't be more than what may wait for one person.",
        ));
    }
    let next = json!({ "maxBytes": max, "perPersonBytes": per });
    let mut h = s.house()?.unwrap_or_else(|| json!({}));
    crate::json::set(&mut h, "parcels", next.clone());
    s.meta_set("house", &h)?;
    let by = c.me.as_ref().map(|m| m.id.clone());
    s.note(
        "parcel-limits",
        &json!({ "maxBytes": max, "perPersonBytes": per, "by": by }),
    )?;
    Ok(Answer::Json(json!({ "limits": next })))
}
