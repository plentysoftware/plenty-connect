//! Smaller web page routes (`src/api.mjs`): a note's file, a recording's transcript and the search through them,
//! deleting a Mail settings backup, and where the web page is signed in.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::jsstr::{js_len, js_number, js_slice, js_string};
use crate::records::{RecordRow, HOUSEHOLD};
use crate::webitems::shown;
use plenty_crypto::encoding::{b64u, sha256};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Map, Value};

const WHOLE_MAX: i64 = 48 * 1024 * 1024;

/// `GET /api/v1/web/files/<hash>?name=`: a file a note shown on the page uses.
pub fn file(c: &mut Ctx) -> Result<Answer, HttpError> {
    let hash = c.m.first().cloned().unwrap_or_default();
    let s = c.app.store()?;
    let ids: Vec<String> = {
        let mut st = s.db.prepare("SELECT r.id FROM file_refs f JOIN records r ON r.coll = f.coll AND r.id = f.id WHERE f.hash = ? AND f.coll = 'notes' AND r.deleted = 0")?;
        let it = st.query_map(params![hash], |r| r.get(0))?;
        it.collect::<rusqlite::Result<_>>()?
    };
    let mut usable: Option<Value> = None;
    for id in ids {
        let Some(r) = s.get_record("notes", &id)? else {
            continue;
        };
        let d = s.read_data(&r);
        if shown(&s, "notes", &r, d.as_ref())? {
            if let Some(d) = d.filter(|d| !d.get("locked").is_some_and(crate::web::truthy)) {
                usable = Some(d);
                break;
            }
        }
    }
    let info = if usable.is_some() {
        s.file_info(&hash)?
    } else {
        None
    };
    let (Some(info), Some(usable)) = (info, usable) else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That file isn't in a note on this server.",
        ));
    };
    if info.size > WHOLE_MAX {
        return Err(HttpError::new(
            413,
            "too-big",
            "That file is too big to download here. Get it in Plenty Notes.",
        ));
    }
    let named = usable
        .get("files")
        .and_then(Value::as_array)
        .and_then(|a| {
            a.iter()
                .find(|f| f.get("hash").and_then(Value::as_str) == Some(hash.as_str()))
        })
        .and_then(|f| f.get("name"))
        .filter(|n| crate::web::truthy(n))
        .map(|n| js_string(Some(n)));
    let name = c
        .q("name")
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .or(named)
        .unwrap_or_else(|| "file".into());
    let bytes = s.read_file_part(&hash, 0, info.size)?;
    Ok(Answer::File {
        bytes,
        content_type: "application/octet-stream".into(),
        name: Some(js_slice(&name, 120)),
    })
}

struct Line {
    from: f64,
    to: f64,
    text: String,
}

fn transcript_of(c: &Ctx, id: &str) -> Result<(Value, Vec<Line>), HttpError> {
    let s = c.app.store()?;
    let r = s.get_record("recordings", id)?.filter(|r| !r.deleted);
    let d = r.as_ref().and_then(|r| s.read_data(r));
    let ok = match (&r, &d) {
        (Some(r), Some(d)) => shown(&s, "recordings", r, Some(d))?,
        _ => false,
    };
    let (true, Some(d)) = (ok, d) else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That recording isn't on this server, or isn't shared with everyone.",
        ));
    };
    let num = |v: Option<&Value>| {
        let n = js_number(v.unwrap_or(&Value::Null));
        if n.is_finite() && n != 0.0 {
            Some(n)
        } else {
            None
        }
    };
    let lines = d
        .get("transcript")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_array)
        .filter(|x| x.len() >= 3)
        .map(|x| {
            let from = num(x.first()).unwrap_or(0.0);
            Line {
                from,
                to: num(x.get(1)).or_else(|| num(x.first())).unwrap_or(0.0),
                text: crate::jsstr::js_trim(&js_string(x.get(2).filter(|v| !v.is_null())))
                    .to_string(),
            }
        })
        .filter(|l| !l.text.is_empty())
        .collect();
    Ok((d, lines))
}

fn srt_time(ms: f64) -> String {
    #[allow(clippy::cast_possible_truncation)]
    let t = ms.round().max(0.0) as i64;
    format!(
        "{:02}:{:02}:{:02},{:03}",
        t / 3_600_000,
        (t / 60_000) % 60,
        (t / 1000) % 60,
        t % 1000
    )
}

/// `GET /api/v1/web/recordings/<id>/transcript?as=srt`: a transcript as text or subtitles.
pub fn transcript(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let (d, lines) = transcript_of(c, &id)?;
    if lines.is_empty() {
        return Err(HttpError::new(
            404,
            "no-transcript",
            "That recording hasn't been transcribed.",
        ));
    }
    let raw = js_string(Some(
        d.get("name")
            .filter(|v| !v.is_null())
            .unwrap_or(&json!("recording")),
    ));
    let mut cleaned = String::new();
    let mut bad = false;
    for ch in raw.chars() {
        if ch.is_alphanumeric() || " ._-".contains(ch) {
            cleaned.push(ch);
            bad = false;
        } else if !bad {
            cleaned.push('_');
            bad = true;
        }
    }
    let base = js_slice(crate::jsstr::js_trim(&cleaned), 80);
    let base = if base.is_empty() {
        "recording".to_string()
    } else {
        base
    };
    if c.q("as") == Some("srt") {
        let srt: Vec<String> = lines
            .iter()
            .enumerate()
            .map(|(i, l)| {
                format!(
                    "{}\r\n{} --> {}\r\n{}\r\n",
                    i + 1,
                    srt_time(l.from),
                    srt_time(l.to.max(l.from)),
                    l.text
                )
            })
            .collect();
        return Ok(Answer::File {
            bytes: srt.join("\r\n").into_bytes(),
            content_type: "application/x-subrip; charset=utf-8".into(),
            name: Some(format!("{base}.srt")),
        });
    }
    let text = format!(
        "{}\n",
        lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
    Ok(Answer::File {
        bytes: text.into_bytes(),
        content_type: "text/plain; charset=utf-8".into(),
        name: Some(format!("{base}.txt")),
    })
}

/// `GET /api/v1/web/recordings/search?q=`: words in recordings' names, notes and transcripts.
pub fn search(c: &mut Ctx) -> Result<Answer, HttpError> {
    let q = crate::jsstr::js_trim(c.q("q").unwrap_or("")).to_lowercase();
    if js_len(&q) < 2 || js_len(&q) > 100 {
        return Err(HttpError::new(400, "q", "Search for 2 to 100 characters."));
    }
    let s = c.app.store()?;
    let n: Map<String, Value> = s
        .people()?
        .into_iter()
        .map(|p| (p.id, Value::String(p.name)))
        .collect();
    let mut out = Vec::new();
    for (r, d) in s.all_live("recordings")? {
        if !shown(&s, "recordings", &r, Some(&d))? {
            continue;
        }
        let lines: Vec<Value> = d
            .get("transcript")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_array)
            .filter(|x| js_string(x.get(2).filter(|v| !v.is_null())).to_lowercase().contains(&q))
            .take(5)
            .map(|x| {
                let at = js_number(x.first().unwrap_or(&Value::Null));
                json!({ "at": crate::json::js_numbers(json!(if at.is_finite() { at } else { 0.0 })), "text": js_slice(&js_string(x.get(2)), 300) })
            })
            .collect();
        let g = |k: &str| {
            d.get(k)
                .filter(|v| !v.is_null())
                .map(|v| js_string(Some(v)))
                .unwrap_or_default()
        };
        let in_name = format!("{} {} {}", g("name"), g("note"), g("description"))
            .to_lowercase()
            .contains(&q);
        if !lines.is_empty() || in_name {
            let owner = match r.owner.as_str() {
                HOUSEHOLD => json!("The household"),
                "ha" => json!("Home Assistant"),
                o => n.get(o).cloned().unwrap_or(json!("Someone")),
            };
            out.push(json!({ "id": r.id, "label": js_slice(&g("name"), 120), "owner": owner, "matches": lines }));
        }
        if out.len() >= 50 {
            break;
        }
    }
    Ok(Answer::Json(json!({ "items": out })))
}

/// `DELETE /api/v1/web/records/<coll>/<id>`: an admin deletes a Mail settings backup (to Recently deleted).
pub fn record_delete(c: &mut Ctx) -> Result<Answer, HttpError> {
    let coll = c.m.first().cloned().unwrap_or_default();
    let id = c.m.get(1).cloned().unwrap_or_default();
    if coll != "mailsettings" {
        return Err(HttpError::new(
            404,
            "not-found",
            "Those can't be deleted one by one here.",
        ));
    }
    let app = c.app.clone();
    let mut s = app.store()?;
    let r: RecordRow = s
        .get_record(&coll, &id)?
        .filter(|r| !r.deleted)
        .ok_or_else(|| HttpError::new(404, "not-found", "That isn't on the server."))?;
    let by = c
        .dev
        .as_ref()
        .map_or_else(|| "web".to_string(), |d| d.id.clone());
    s.put_record(
        &coll,
        &r.id,
        &r.owner,
        &r.share,
        true,
        None,
        Some(&by),
        false,
        None,
    )?;
    let me = c.me.as_ref().map(|m| m.id.clone()).unwrap_or_default();
    s.note(
        "record-deleted",
        &json!({ "coll": coll, "id": r.id, "by": me }),
    )?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `GET /api/v1/web/sessions`: where the web page is signed in.
pub fn sessions(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let mine = c.token.as_ref().map(|t| b64u(&sha256(t.as_bytes())));
    let n: Map<String, Value> = s
        .people()?
        .into_iter()
        .map(|p| (p.id, Value::String(p.name)))
        .collect();
    let mut st = s.db.prepare("SELECT hash, made, expires, label, person, seen FROM sessions WHERE expires > ? ORDER BY COALESCE(seen, made) DESC")?;
    let rows: Vec<(
        String,
        i64,
        i64,
        Option<String>,
        Option<String>,
        Option<i64>,
    )> = st
        .query_map(params![app.clock.now()], |r| {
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
    let list: Vec<Value> = rows
        .into_iter()
        .map(|(hash, made, expires, label, person, seen)| {
            json!({
                "id": hash.chars().take(16).collect::<String>(),
                "person": person.and_then(|p| n.get(&p).cloned()).unwrap_or(json!("Someone")),
                "browser": crate::signin::browser_of(&label.unwrap_or_default()),
                "made": made, "seen": seen.unwrap_or(made), "expires": expires,
                "current": Some(&hash) == mine.as_ref(),
            })
        })
        .collect();
    Ok(Answer::Json(json!({ "sessions": list })))
}

/// `DELETE /api/v1/web/sessions/<id>`: signs one out.
pub fn session_end(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    let hash: Option<String> =
        s.db.query_row(
            "SELECT hash FROM sessions WHERE substr(hash, 1, 16) = ?",
            params![id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(hash) = hash else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That sign-in has already ended.",
        ));
    };
    s.db.execute("DELETE FROM sessions WHERE hash = ?", params![hash])?;
    let me = c.me.as_ref().map(|m| m.id.clone()).unwrap_or_default();
    s.note("signed-out", &json!({ "by": me, "other": true }))?;
    Ok(Answer::Json(json!({ "ok": true })))
}
