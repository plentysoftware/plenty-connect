//! Map regions kept on the server for Plenty Maps (`src/maps.mjs`): CoMaps `.mwm` files, public map data, kept as
//! they are (not sealed) in `DATA_DIR/maps/`, so phones download them from home instead of CoMaps' servers.

use crate::api::{Answer, Ctx};
use crate::app::App;
use crate::error::{server_error, HttpError};
use crate::store::Store;
use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::path::PathBuf;

const MAX: i64 = 4 * 1024 * 1024 * 1024;
/// Map regions someone who isn't an admin may add.
const PER_PERSON: usize = 10;
const FULL: &str = "Your space on the server is full. Delete some recordings or pictures, or ask an admin to add the map.";

/// `MAP_NAME`: `^[A-Za-z0-9][A-Za-z0-9 _.,()'-]{0,120}\.mwm$`.
pub fn map_name(n: &str) -> bool {
    let Some(stem) = n.strip_suffix(".mwm") else {
        return false;
    };
    let mut it = stem.chars();
    it.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && stem.chars().count() <= 121
        && it.all(|c| c.is_ascii_alphanumeric() || " _.,()'-".contains(c))
}

fn info(s: &Store) -> Value {
    match s.meta_get("maps") {
        Ok(Some(v)) if v.is_object() => v,
        _ => json!({ "regions": {}, "preferServer": true }),
    }
}

fn dir_of(s: &Store) -> PathBuf {
    s.dir.join("maps")
}

/// A region as listed (`list`).
pub struct Region {
    name: String,
    size: u64,
    out: Value,
}

/// The regions on the server, by name (`list`).
pub fn list(s: &Store) -> Vec<Region> {
    let meta = info(s);
    let dir = dir_of(s);
    let _ = std::fs::create_dir_all(&dir);
    let mut out: Vec<Region> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_str()?.to_string();
                    if !map_name(&name) {
                        return None;
                    }
                    let st = e.metadata().ok()?;
                    let r = meta.get("regions").and_then(|x| x.get(&name));
                    let mtime = st.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0.0, |d| d.as_secs_f64() * 1000.0);
                    let added = r.and_then(|x| x.get("added")).filter(|v| !v.is_null()).cloned().unwrap_or_else(|| json!(mtime));
                    let get = |k: &str| r.and_then(|x| x.get(k)).filter(|v| !v.is_null()).cloned().unwrap_or(Value::Null);
                    Some(Region { size: st.len(), out: crate::json::js_numbers(json!({ "name": name, "size": st.len(), "version": get("version"), "added": added, "by": get("by") })), name })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| crate::jsstr::locale_cmp(&a.name, &b.name));
    out
}

/// The regions someone (not an admin) added (`regionsBy`): they count towards that person's space.
fn regions_by(s: &Store, person: &str) -> Vec<Region> {
    let meta = info(s);
    list(s)
        .into_iter()
        .filter(|r| {
            let m = meta.get("regions").and_then(|x| x.get(&r.name));
            m.and_then(|x| x.get("person")).and_then(Value::as_str) == Some(person)
                && !m
                    .and_then(|x| x.get("admin"))
                    .is_some_and(crate::web::truthy)
        })
        .collect()
}

/// The space someone's regions take (`bytesBy`).
pub fn bytes_by(s: &Store, person: &str) -> i64 {
    regions_by(s, person)
        .iter()
        .map(|r| i64::try_from(r.size).unwrap_or(i64::MAX))
        .sum()
}

fn name_of(c: &Ctx) -> Result<String, HttpError> {
    crate::http::percent_decode_strict(c.m.first().map_or("", String::as_str))
        .ok_or_else(server_error)
}

fn path(s: &Store, name: &str) -> Result<PathBuf, HttpError> {
    if !map_name(name) {
        return Err(HttpError::new(400, "name", "That isn't a map region file."));
    }
    Ok(dir_of(s).join(name))
}

fn regions_out(s: &Store) -> Value {
    json!({ "regions": list(s).into_iter().map(|r| r.out).collect::<Vec<_>>(), "preferServer": info(s).get("preferServer").cloned().unwrap_or(Value::Null) })
}

/// `GET /api/v1/maps` and `GET /api/v1/web/maps`.
pub fn get_list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    Ok(Answer::Json(regions_out(&s)))
}

/// `GET /api/v1/maps/:name`: a region, streamed.
pub fn send(c: &mut Ctx) -> Result<Answer, HttpError> {
    let name = name_of(c)?;
    let s = c.app.store()?;
    let p = path(&s, &name)?;
    let Ok(st) = std::fs::metadata(&p) else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That map isn't on the server.",
        ));
    };
    Ok(Answer::Stream {
        path: p,
        len: st.len(),
        headers: vec![
            ("content-type", "application/octet-stream".into()),
            ("cache-control", "no-store".into()),
            ("x-content-type-options", "nosniff".into()),
        ],
        remove: false,
    })
}

struct Who {
    by: String,
    person: String,
    limit: Option<i64>,
    admin: bool,
}

/// Streams an upload to disk, its sha256 checked against what was signed (`receive`). Never holds the store while reading.
fn receive(app: &App, c: &mut Ctx, name: &str, who: Who) -> Result<Answer, HttpError> {
    let (target, tmp) = {
        let s = app.store()?;
        let target = path(&s, name)?;
        let tmp = s.dir.join("tmp").join(format!(
            "map-{}",
            hex(&plenty_crypto::keys::random_bytes(6))
        ));
        (target, tmp)
    };
    let len = c
        .header("content-length")
        .map_or(0.0, |v| crate::jsstr::js_number(&Value::String(v)));
    #[allow(clippy::cast_precision_loss)]
    let max = who.limit.map_or(MAX, |l| l.min(MAX)) as f64;
    #[allow(clippy::cast_precision_loss)]
    if len > MAX as f64 {
        return Err(HttpError::new(
            413,
            "too-big",
            "That map is bigger than 4 GB.",
        ));
    }
    if len > max {
        return Err(HttpError::new(507, "full", FULL));
    }
    let sha = c.header("x-content-sha256").filter(|x| !x.is_empty());
    let version = c.q("version").map(str::to_string);
    let mut input = c.stream.take().ok_or_else(server_error)?;
    let got = (|| -> Result<i64, HttpError> {
        use sha2::Digest;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)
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
            if size > MAX {
                return Err(HttpError::new(
                    413,
                    "too-big",
                    "That map is bigger than 4 GB.",
                ));
            }
            #[allow(clippy::cast_precision_loss)]
            if size as f64 > max {
                return Err(HttpError::new(507, "full", FULL));
            }
            let chunk = buf.get(..n).unwrap_or_default();
            h.update(chunk);
            f.write_all(chunk).map_err(|_| server_error())?;
        }
        f.flush().map_err(|_| server_error())?;
        if sha
            .as_ref()
            .is_some_and(|x| *x != plenty_crypto::encoding::b64u(&h.finalize()))
        {
            return Err(HttpError::new(
                400,
                "checksum",
                "The map file arrived damaged. Try again.",
            ));
        }
        std::fs::rename(&tmp, &target).map_err(|_| server_error())?;
        Ok(size)
    })();
    let size = match got {
        Ok(n) => n,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    };
    let s = app.store()?;
    let mut m = info(&s);
    let entry = json!({ "version": version, "added": s.clock.now(), "by": who.by, "person": who.person, "admin": who.admin });
    if let Some(Value::Object(r)) = m.get_mut("regions") {
        r.insert(name.to_string(), entry);
    } else {
        let mut r = Map::new();
        r.insert(name.to_string(), entry);
        crate::json::set(&mut m, "regions", Value::Object(r));
    }
    s.meta_set("maps", &m)?;
    Ok(Answer::Json(json!({ "name": name, "size": size })))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `PUT /api/v1/maps/:name` (a phone): only an admin replaces one already here; others add a few, on their space.
pub fn phone_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let dev = c.device()?.clone();
    let name = name_of(c)?;
    let len = c
        .header("content-length")
        .map_or(0.0, |v| crate::jsstr::js_number(&Value::String(v)));
    #[allow(clippy::cast_possible_truncation)]
    let len_i = if len.is_finite() { len as i64 } else { 0 };
    let (admin, limit) = {
        let s = app.store()?;
        let admin = s.is_admin(&dev.person)?;
        if !admin && list(&s).iter().any(|r| r.name == name) {
            return Err(HttpError::new(
                409,
                "map-exists",
                "That map region is already on the server. An admin can replace it.",
            ));
        }
        app.disk_room(&s.dir, len_i)?;
        let mut limit = None;
        if !admin {
            if regions_by(&s, &dev.person).len() >= PER_PERSON {
                return Err(HttpError::new(
                    409,
                    "too-many",
                    format!(
                        "You've added {PER_PERSON} map regions already. An admin can add more."
                    ),
                ));
            }
            let mine = app.limit_for(&s, &dev.person);
            if mine != 0 {
                app.room_for(&s, &dev.person, len_i)?;
                limit = Some(0.max(mine - app.used_now(&s, &dev.person)?));
            }
        }
        (admin, limit)
    };
    receive(
        &app,
        c,
        &name,
        Who {
            by: dev.id.clone(),
            person: dev.person.clone(),
            limit,
            admin,
        },
    )
}

/// `PUT /api/v1/web/maps` `{ preferServer }`.
pub fn web_prefer(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let mut m = info(&s);
    crate::json::set(
        &mut m,
        "preferServer",
        json!(c.body.get("preferServer").is_some_and(crate::web::truthy)),
    );
    s.meta_set("maps", &m)?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `PUT /api/v1/web/maps/:name`: an admin adds a region from the web page or the app.
pub fn web_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let name = name_of(c)?;
    let me = c.me.as_ref().map(|m| m.id.clone()).unwrap_or_default();
    receive(
        &app,
        c,
        &name,
        Who {
            by: me.clone(),
            person: me,
            limit: None,
            admin: true,
        },
    )
}

/// `DELETE /api/v1/web/maps/:name`.
pub fn web_delete(c: &mut Ctx) -> Result<Answer, HttpError> {
    let name = name_of(c)?;
    let s = c.app.store()?;
    let _ = std::fs::remove_file(path(&s, &name)?);
    let mut m = info(&s);
    if let Some(Value::Object(r)) = m.get_mut("regions") {
        r.shift_remove(&name);
    }
    s.meta_set("maps", &m)?;
    Ok(Answer::Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_names_as_maps_mjs_takes_them() {
        assert!(map_name("Australia_Victoria.mwm") && map_name("A (b), c's-d.mwm"));
        assert!(
            !map_name("../keys.mwm")
                && !map_name(".mwm")
                && !map_name("_x.mwm")
                && !map_name("x.txt")
        );
    }
}
