//! The off-site copy (0.36.2, K3, `offsite` in hello.features): where the night's backup is also copied, outside the
//! server's own disk. **None** unless one is chosen, as the approvals say. This round has the USB drive on the server:
//! the folder given as `PLENTY_BACKUP_COPY_DIR` (SYNC-12), copied to after each night's backup. A server that already
//! had that folder set before 0.36.2 keeps copying there (its choice reads "usb" until an admin changes it). A
//! friend's Plenty Connect comes in a later round.
//!
//! Kept in `meta` as `offsite` (`{ kind }`); how the last copy went stays in `backup-copy`. Routes (admins): `GET`
//! and `PUT /api/v1/web/offsite`.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::store::Store;
use serde_json::{json, Value};

/// The choices, in the order the page offers them (a friend's server comes later).
pub const KINDS: [&str; 2] = ["none", "usb"];
const KEY: &str = "offsite";

const BAD_KIND: &str = "Choose none or usb.";
const NO_DRIVE: &str =
    "There's no drive folder yet. Add the drive to the server's compose.yaml as a volume and set \
PLENTY_BACKUP_COPY_DIR to its folder, then restart Plenty Connect and choose it again.";

/// What's chosen: "none" unless an admin chose otherwise (or the drive folder was already set before there was a
/// choice).
pub fn kind(s: &Store) -> Result<String, rusqlite::Error> {
    let kept = s.meta_get(KEY)?;
    let chosen = kept
        .as_ref()
        .and_then(|v| v.get("kind"))
        .and_then(Value::as_str)
        .filter(|k| KINDS.contains(k))
        .map(str::to_string);
    Ok(chosen.unwrap_or_else(|| {
        if s.copy_dir.is_some() {
            "usb".into()
        } else {
            "none".into()
        }
    }))
}

/// Whether the night's backup is copied to the drive.
pub fn to_drive(s: &Store) -> bool {
    s.copy_dir.is_some() && kind(s).is_ok_and(|k| k == "usb")
}

fn out(s: &Store) -> Result<Value, HttpError> {
    let drive = s.copy_dir.as_ref().map(|d| d.display().to_string());
    let last = s.meta_get("backup-copy")?.unwrap_or(Value::Null);
    Ok(json!({ "kind": kind(s)?, "kinds": KINDS, "drive": drive, "last": last }))
}

/// `GET /api/v1/web/offsite`: `{ kind, kinds, drive, last }`; `drive` is the drive's folder (null: none set) and
/// `last` how the last copy went (`{ dir, last, ok, files, message }`).
pub fn get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    Ok(Answer::Json(out(&s)?))
}

/// `PUT /api/v1/web/offsite`: `{ kind }`. 400 `kind`; 409 `no-drive` for the drive with no folder set.
pub fn put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let want = crate::jsstr::js_string(c.body.get("kind"));
    if !KINDS.contains(&want.as_str()) {
        return Err(HttpError::new(400, "kind", BAD_KIND));
    }
    let mut s = c.app.store()?;
    if want == "usb" && s.copy_dir.is_none() {
        return Err(HttpError::new(409, "no-drive", NO_DRIVE));
    }
    s.meta_set(KEY, &json!({ "kind": want }))?;
    let by = c.me.as_ref().map(|p| p.id.clone());
    s.note("offsite-changed", &json!({ "kind": want, "by": by }))?;
    Ok(Answer::Json(out(&s)?))
}
