//! Person photos (`people-photos` in hello.features; Find handover §12.2.5, decided in): one small picture per person,
//! set from their own phone, which every phone in the household gets for its people (Find's pins and panel first;
//! Calendar and Little Joey later). Without one, apps show initials on the person's colour.
//!
//! A photo is at most 64 KB (the phone makes it 256 × 256 first), JPEG, PNG or WebP, kept in the database's `meta`
//! (`photo.<person>`), so it goes into the nightly backup with everything else and never counts to anyone's storage.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use plenty_crypto::encoding::{b64u, sha256, unb64u};
use serde_json::{json, Value};

/// The feature in hello.
pub const FEATURE: &str = "people-photos";
/// The biggest photo.
pub const MAX: usize = 64 * 1024;

/// The picture's type from its first bytes.
pub fn kind_of(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if b.len() > 12 && b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

fn key(person: &str) -> String {
    format!("photo.{person}")
}

/// `PUT /api/v1/people/photo`: this person's photo (the body is the picture).
pub fn put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let person = c.device()?.person.clone();
    if c.raw.len() > MAX {
        return Err(HttpError::new(
            413,
            "too-big",
            "That photo is too big. Pick it again and the app makes it smaller.",
        ));
    }
    let Some(ty) = kind_of(&c.raw) else {
        return Err(HttpError::new(
            400,
            "type",
            "A photo must be a JPEG, PNG or WebP picture.",
        ));
    };
    let now = c.app.clock.now();
    let hash = b64u(&sha256(&c.raw));
    let s = c.app.store()?;
    s.meta_set(
        &key(&person),
        &json!({ "type": ty, "data": b64u(&c.raw), "hash": hash, "updated": now }),
    )?;
    Ok(Answer::Json(json!({ "ok": true, "hash": hash })))
}

/// `DELETE /api/v1/people/photo`: back to initials.
pub fn remove(c: &mut Ctx) -> Result<Answer, HttpError> {
    let person = c.device()?.person.clone();
    let s = c.app.store()?;
    s.meta_set(&key(&person), &Value::Null)?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `GET /api/v1/people/photos`: whose photo changed when (phones fetch only the ones they don't have).
pub fn list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    let seen = crate::guests::people_seen(&s, &dev.person)?;
    let mut out = Vec::new();
    for p in s.people()? {
        if p.gone.is_some() || !crate::guests::shown(seen.as_deref(), &p.id) {
            continue;
        }
        if let Some(m) = s.meta_get(&key(&p.id))?.filter(Value::is_object) {
            out.push(json!({ "person": p.id, "hash": m.get("hash"), "updated": m.get("updated") }));
        }
    }
    Ok(Answer::Json(json!({ "photos": out })))
}

/// `GET /api/v1/people/<id>/photo` (a phone) and `GET /api/v1/web/people/<id>/photo` (the web page).
pub fn get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    let none = || HttpError::new(404, "not-found", "No photo for them.");
    if s.person(&id)?.is_none_or(|p| p.gone.is_some()) {
        return Err(none());
    }
    // 0.36.2 (K14): a guest sees only some
    let seen = crate::guests::people_seen(&s, &dev.person)?;
    if !crate::guests::shown(seen.as_deref(), &id) {
        return Err(none());
    }
    let m = s
        .meta_get(&key(&id))?
        .filter(Value::is_object)
        .ok_or_else(none)?;
    let bytes = m
        .get("data")
        .and_then(Value::as_str)
        .and_then(|d| unb64u(d).ok())
        .ok_or_else(none)?;
    let content_type = kind_of(&bytes).ok_or_else(none)?.to_string();
    Ok(Answer::File {
        bytes,
        content_type,
        name: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picture_types() {
        assert_eq!(kind_of(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(kind_of(b"\x89PNG\r\n\x1a\n...."), Some("image/png"));
        assert_eq!(kind_of(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(
            kind_of(b"<svg>"),
            None,
            "never a picture that could carry a script"
        );
    }
}
