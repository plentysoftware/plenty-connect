//! Note history for phones, Recently deleted, and the web page's lists of each kind of data (`src/api.mjs`): names
//! and who has them, never what's in them, and only what's for everyone.

use crate::api::{Answer, Ctx};
use crate::error::HttpError;
use crate::jsstr::{js_len, js_number, js_slice, js_string};
use crate::people::prefix_of;
use crate::records::HOUSEHOLD;
use crate::store::Store;
use crate::sync::data_for;
use crate::webitems::{name_text, share_label, shown, texts_of, LINKABLE};
use crate::webpeople::app_name_of;
use plenty_model::share::Share;
use serde_json::{json, Map, Value};

fn json(v: Value) -> Result<Answer, HttpError> {
    Ok(Answer::Json(v))
}

fn names(s: &Store) -> Result<Map<String, Value>, HttpError> {
    Ok(s.people()?
        .into_iter()
        .map(|p| (p.id, Value::String(p.name)))
        .collect())
}

/// A note's name as people know it (`noteLabel`): its file name without the folder or ".md", shortened at a word.
pub fn note_label(path: &str, max: usize) -> String {
    let last = path.rsplit('/').next().unwrap_or("");
    let t = if last.to_lowercase().ends_with(".md") {
        &last[..last.len() - 3]
    } else {
        last
    };
    let t = crate::jsstr::js_trim(t).to_string();
    if js_len(&t) <= max {
        return t;
    }
    let cut = js_slice(&t, max);
    let at = cut.rfind(' ').map(|b| js_len(&cut[..b]));
    #[allow(clippy::cast_precision_loss)]
    let base = match at {
        Some(a) if (a as f64) > (max as f64) * 0.6 => js_slice(&cut, a),
        _ => cut,
    };
    let trimmed =
        base.trim_end_matches(|c: char| crate::jsstr::js_space(c) || ".,;:–-".contains(c));
    format!("{trimmed}…")
}

/// Plenty Budget's record in words, never amounts (`budgetLabel`).
fn budget_label(d: &Value) -> String {
    let name = |k: &str| js_slice(&js_string(d.get(k)), 120);
    match d.get("_kind").and_then(Value::as_str) {
        Some("account") => format!("Account: {}", name("name")),
        Some("goal") => format!("Goal: {}", name("name")),
        Some("bill") => format!("Bill: {}", name("title")),
        Some("category") => format!("Category: {}", name("name")),
        Some("receipt") => "Receipt".into(),
        Some("plan") => "Budget plan".into(),
        Some("txn") => "Entry".into(),
        _ => "Budget".into(),
    }
}

/// One of Clock's things in words (`clockLine`).
fn clock_line(d: &Value) -> String {
    let kind = d.get("kind").and_then(Value::as_str);
    let hour = d.get("hour").and_then(Value::as_i64).filter(|_| {
        d.get("hour")
            .and_then(Value::as_f64)
            .is_some_and(|f| f.fract() == 0.0)
    });
    if kind == Some("alarm") || (d.get("kind").is_none_or(Value::is_null) && hour.is_some()) {
        let time = hour
            .map(|h| {
                format!(
                    " · {h}:{:0>2}",
                    js_string(Some(
                        d.get("minute")
                            .filter(|v| !v.is_null())
                            .unwrap_or(&json!(0))
                    ))
                )
            })
            .unwrap_or_default();
        let off = if d.get("on") == Some(&Value::Bool(false)) {
            " (off)"
        } else {
            ""
        };
        return format!("Alarm{time}{off}");
    }
    match kind {
        Some("timer") => {
            let s = js_number(d.get("seconds").unwrap_or(&Value::Null));
            if s.is_finite() && s != 0.0 {
                format!("Timer · {} min", crate::json::js_double((s / 60.0).round()))
            } else {
                "Timer".into()
            }
        }
        Some("city") => match d.get("zone").filter(|z| crate::web::truthy(z)) {
            Some(z) => format!("World clock · {}", js_slice(&js_string(Some(z)), 60)),
            None => "World clock".into(),
        },
        Some("group") => "Alarm group".into(),
        Some("laps") => match d.get("laps").and_then(Value::as_array) {
            Some(l) => format!(
                "Saved times · {} lap{}",
                l.len(),
                if l.len() == 1 { "" } else { "s" }
            ),
            None => "Saved times".into(),
        },
        _ => "Clock".into(),
    }
}

/// A record's name in words (`recordLabel`).
pub fn record_label(coll: &str, d: &Value) -> String {
    if !d.is_object() && !d.is_array() {
        return String::new();
    }
    let s = |k: &str| d.get(k).filter(|v| !v.is_null());
    match coll {
        "mailsettings" => {
            let dev = d
                .get("device")
                .and_then(Value::as_str)
                .filter(|x| !x.is_empty());
            return format!(
                "Mail settings backup{}",
                dev.map(|x| format!(" ({})", js_slice(x, 60)))
                    .unwrap_or_default()
            );
        }
        "budget" => return budget_label(d),
        "refuel" => {
            let name = js_slice(&js_string(s("name")), 120);
            return if name.is_empty() {
                js_slice(&js_string(s("place_name")), 120)
            } else {
                name
            };
        }
        "pricetracker" => {
            return if d.get("kind").and_then(Value::as_str) == Some("settings") {
                "Price Tracker settings".into()
            } else {
                js_slice(&js_string(s("name")), 120)
            }
        }
        "settings" => {
            let app = s("app")
                .filter(|v| crate::web::truthy(v))
                .map(|a| app_name_of(Some(&js_string(Some(a)))));
            return format!(
                "{} settings",
                app.and_then(|a| a.as_str().map(str::to_string))
                    .unwrap_or_else(|| "App".into())
            );
        }
        "weather" => {
            return if d.get("kind").and_then(Value::as_str) == Some("places") {
                format!(
                    "Weather places ({})",
                    d.get("places")
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len)
                )
            } else {
                "Weather settings".into()
            }
        }
        "notes" if d.get("kind").and_then(Value::as_str) != Some("folder") => {
            let pick = ["title", "path", "name"]
                .iter()
                .filter_map(|k| d.get(*k))
                .find(|v| crate::web::truthy(v))
                .map(|v| js_string(Some(v)))
                .unwrap_or_default();
            return note_label(&pick, 90);
        }
        "alarms" => {
            let l = ["label", "name", "zone"]
                .iter()
                .filter_map(|k| d.get(*k))
                .find(|v| crate::web::truthy(v))
                .map(|v| js_string(Some(v)))
                .unwrap_or_default();
            let l = js_slice(&l, 120);
            return if l.is_empty() { clock_line(d) } else { l };
        }
        _ => {}
    }
    let n = name_text(d.get("name"));
    let text = if !n.is_empty() {
        n
    } else {
        let first = ["title", "path", "label", "list", "number"]
            .iter()
            .find_map(|k| s(k))
            .map(|v| js_string(Some(v)))
            .unwrap_or_default();
        if !first.is_empty() {
            first
        } else {
            d.get("addresses")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default()
        }
    };
    js_slice(&text, 120)
}

/// `GET /api/v1/history/<coll>/<id>`: a record's old versions, and who made each.
pub fn history(c: &mut Ctx) -> Result<Answer, HttpError> {
    let coll = c.m.first().cloned().unwrap_or_default();
    let id = c.m.get(1).cloned().unwrap_or_default();
    let dev = c.device()?.clone();
    let s = c.app.store()?;
    let cur = s.get_record(&coll, &id)?;
    // (0.36.2, K14: a guest's allow list by the record's id)
    let cur = match cur {
        Some(r) if s.can_see_row(&dev.person, &r)? => r,
        _ => {
            return Err(HttpError::new(
                404,
                "not-found",
                "That isn't on the server.",
            ))
        }
    };
    let admin = s.is_admin(&dev.person)?;
    let n = names(&s)?;
    let mut out = Vec::new();
    for v in s.versions(&coll, &id)? {
        let (by_name, device_name, app) = match v.by.as_deref() {
            Some("web") => (json!("the web page"), Value::Null, Value::Null),
            Some("ha") => (json!("Home Assistant"), Value::Null, Value::Null),
            Some("link") => (json!("a calendar link"), Value::Null, Value::Null),
            Some(b) if !b.is_empty() => match s.device_full(b)? {
                Some(d) => (
                    n.get(&d.person)
                        .cloned()
                        .unwrap_or(json!("Someone who left")),
                    json!(d.name),
                    app_name_of(d.app.as_deref()),
                ),
                None => (Value::Null, Value::Null, Value::Null),
            },
            _ => (Value::Null, Value::Null, Value::Null),
        };
        out.push(json!({
            // (`{ ...v, ...who, data }`: data keeps its place after by, as JavaScript keeps a key's place)
            "rev": v.rev, "saved": v.saved, "by": v.by,
            "data": data_for(&dev.person, &coll, &cur.owner, v.data, admin),
            "byName": by_name, "deviceName": device_name, "app": app,
        }));
    }
    json(json!({ "versions": out }))
}

/// `GET /api/v1/web/deleted`: Recently deleted (30 days), something private put back without being named.
pub fn deleted(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let n = names(&s)?;
    let phones = s.devices(true)?;
    let since = app.clock.now() - 30 * 86_400_000;
    let mut items = Vec::new();
    for r in s.recently_deleted(since, 2000)? {
        let row = crate::records::RecordRow {
            coll: r.coll.clone(),
            id: r.id.clone(),
            owner: r.owner.clone(),
            share: r.share.clone(),
            rev: 0,
            deleted: true,
            updated: r.deleted,
            by: r.by.clone(),
            data: None,
        };
        let open = shown(&s, &r.coll, &row, Some(&r.data))?;
        let label = if open {
            record_label(&r.coll, &r.data)
        } else {
            String::new()
        };
        let ph = if r.id.chars().nth(12) == Some('.') {
            let p: String = r.id.chars().take(13).collect();
            phones.iter().find(|d| prefix_of(&d.id) == p)
        } else {
            None
        };
        let by_who = match r.by.as_deref() {
            None | Some("") => Value::Null,
            Some(b) => match s.device_full(b)? {
                Some(d) => {
                    let app_name = d.app.as_deref().map(|a| app_name_of(Some(a)));
                    match app_name.and_then(|a| a.as_str().map(str::to_string)) {
                        Some(a) => json!(format!("{} ({a})", d.name)),
                        None => json!(d.name),
                    }
                }
                None if b == "web" => json!("the web page"),
                None if b == "ha" => json!("Home Assistant"),
                None => Value::Null,
            },
        };
        let kind = crate::webpeople::COLLECTION_NAMES
            .iter()
            .find(|(k, _)| *k == r.coll)
            .map_or_else(|| json!(r.coll), |(_, v)| json!(v));
        items.push(json!({
            "c": r.coll, "id": r.id,
            "name": if open { if label.is_empty() { "(no name)".to_string() } else { label } } else { "Private".to_string() },
            "hidden": !open, "kind": kind,
            "owner": if r.owner == HOUSEHOLD { json!("The household") } else { n.get(&r.owner).cloned().unwrap_or(json!("Someone")) },
            "deleted": r.deleted, "by": by_who,
            "phone": ph.map_or(Value::Null, |p| json!(p.name)),
            "oldInstall": ph.is_some_and(|p| p.removed.is_some()),
        }));
    }
    json(json!({ "items": items, "days": 30 }))
}

/// `POST /api/v1/web/deleted/restore`: puts something back from its kept copy.
pub fn restore(c: &mut Ctx) -> Result<Answer, HttpError> {
    let coll = js_string(c.body.get("c"));
    let id = js_string(c.body.get("id"));
    let id_ok = (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'));
    if !crate::join::COLLECTIONS.contains(&coll.as_str()) || !id_ok {
        return Err(HttpError::new(
            400,
            "bad",
            "That isn't something that was deleted.",
        ));
    }
    let app = c.app.clone();
    let mut s = app.store()?;
    s.db.execute_batch("BEGIN IMMEDIATE")?;
    let back = match s.put_back(&coll, &id, "web", 0) {
        Ok(b) => {
            s.db.execute_batch("COMMIT")?;
            b
        }
        Err(e) => {
            let _ = s.db.execute_batch("ROLLBACK");
            return Err(e.into());
        }
    };
    let Some(back) = back else {
        return Err(HttpError::new(
            404,
            "not-kept",
            "There's no copy of that to put back (copies are kept for 30 days).",
        ));
    };
    if !back.is_empty() {
        s.note(
            "put-back",
            &json!({ "c": coll, "id": id, "with": back.len() - 1 }),
        )?;
    }
    json(
        json!({ "ok": true, "back": back.iter().map(|(c, i)| json!({ "c": c, "id": i })).collect::<Vec<_>>() }),
    )
}

fn str_of(d: &Value, k: &str, max: usize) -> String {
    js_slice(&js_string(d.get(k)), max)
}

/// `GET /api/v1/web/list/<coll>`: what's for everyone in one kind of data (names only), and how many others.
#[allow(clippy::too_many_lines)]
pub fn list(c: &mut Ctx) -> Result<Answer, HttpError> {
    let coll = c.m.first().cloned().unwrap_or_default();
    if !crate::join::COLLECTIONS.contains(&coll.as_str()) {
        return Err(HttpError::new(
            404,
            "not-found",
            "There is no data of that kind.",
        ));
    }
    let app = c.app.clone();
    let s = app.store()?;
    let now = app.clock.now();
    let n = names(&s)?;
    let phones = s.devices(true)?;
    let all = s.all_live(&coll)?;
    let kind_of = |d: &Value| d.get("kind").and_then(Value::as_str).map(str::to_string);
    let hidden = |d: &Value| {
        (coll == "notes" && kind_of(d).as_deref() == Some("template"))
            || (coll == "alarms" && kind_of(d).as_deref() == Some("settings"))
            || (coll == "budget"
                && d.get("_kind")
                    .and_then(Value::as_str)
                    .is_some_and(|k| ["txn", "plan", "receipt", "category"].contains(&k)))
    };
    let feeds: Option<
        Vec<(
            String,
            i64,
            Option<i64>,
            Option<i64>,
            Option<String>,
            Option<i64>,
        )>,
    > = if LINKABLE.contains(&coll.as_str()) {
        let mut st =
            s.db.prepare("SELECT id, made, used, expires, mode, off FROM feeds WHERE coll = ?")?;
        let rows: Vec<(
            String,
            i64,
            Option<i64>,
            Option<i64>,
            Option<String>,
            Option<i64>,
        )> = st
            .query_map(rusqlite::params![coll], |r| {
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
        Some(
            rows.into_iter()
                .filter(|f| f.3.is_none_or(|e| e == 0 || e > now))
                .collect(),
        )
    } else {
        None
    };
    let mut items = Vec::new();
    let mut private = 0;
    for (r, d) in &all {
        if hidden(d) {
            continue;
        }
        if !shown(&s, &coll, r, Some(d))? {
            private += 1;
            continue;
        }
        let sh = Share::parse(Some(&r.share));
        let ph = if r.id.chars().nth(12) == Some('.') {
            let p: String = r.id.chars().take(13).collect();
            phones.iter().find(|x| prefix_of(&x.id) == p)
        } else {
            None
        };
        let group_src = ["list", "calendar"]
            .iter()
            .find_map(|k| d.get(*k).filter(|v| !v.is_null()).cloned())
            .unwrap_or_else(|| match d.get("path").filter(|v| crate::web::truthy(v)) {
                Some(p) => {
                    let p = js_string(Some(p));
                    let parts: Vec<&str> = p.split('/').collect();
                    json!(parts
                        .get(..parts.len().saturating_sub(1))
                        .unwrap_or(&[])
                        .join("/"))
                }
                None => json!(""),
            });
        let color = d.get("color").and_then(Value::as_str).filter(|c| {
            c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
        });
        let mut o = json!({
            "id": r.id,
            "phone": ph.map_or(Value::Null, |p| json!(p.name)),
            "phoneGone": ph.map_or(Value::Null, |p| if p.replaced_by.is_some() { json!("replaced") } else if p.removed.is_some() { json!("removed") } else { Value::Null }),
            "label": record_label(&coll, d),
            "group": js_slice(&js_string(Some(&group_src)), 120),
            "color": color,
            "kind": d.get("kind").cloned().filter(|v| !v.is_null()).unwrap_or(Value::Null),
        });
        if d.get("kind").and_then(Value::as_str) == Some("link") {
            crate::json::set(
                &mut o,
                "refresh",
                d.get("refresh")
                    .filter(|v| !v.is_null())
                    .cloned()
                    .unwrap_or(json!("daily")),
            );
        }
        let owner_name = match r.owner.as_str() {
            HOUSEHOLD => json!("The household"),
            "ha" => json!("Home Assistant"),
            other => n.get(other).cloned().unwrap_or(json!("Someone")),
        };
        for (k, v) in [
            (
                "locked",
                json!(d.get("locked").is_some_and(crate::web::truthy)),
            ),
            ("owner", owner_name),
            ("ownerId", json!(r.owner)),
            ("household", json!(r.owner == HOUSEHOLD)),
            ("share", json!(share_label(&s, &r.owner, &r.share)?)),
            ("shareRaw", json!(r.share)),
            ("view", json!(sh.view)),
            ("updated", json!(r.updated)),
        ] {
            crate::json::set(&mut o, k, v);
        }
        match coll.as_str() {
            "plants" => {
                crate::json::set(&mut o, "sub", json!(str_of(d, "scientific", 120)));
                crate::json::set(&mut o, "status", json!(str_of(d, "status", 30)));
            }
            "planthomes" => {
                let place = str_of(d, "place", 120);
                let spots = d
                    .get("spots")
                    .and_then(Value::as_array)
                    .filter(|a| !a.is_empty())
                    .map(|a| format!("{} spot{}", a.len(), if a.len() == 1 { "" } else { "s" }))
                    .unwrap_or_default();
                let sub: Vec<String> = [place, spots]
                    .into_iter()
                    .filter(|x| !x.is_empty())
                    .collect();
                crate::json::set(&mut o, "sub", json!(sub.join(" · ")));
            }
            "notes" => {
                let locked = d.get("locked").is_some_and(crate::web::truthy);
                let files: Vec<Value> = d.get("files").and_then(Value::as_array).map(|a| {
                    a.iter().filter(|f| f.is_object()).take(200).map(|f| {
                        let hash = f.get("hash").and_then(Value::as_str).filter(|h| crate::is_sha256(h) && !locked);
                        let size = js_number(f.get("size").unwrap_or(&Value::Null));
                        json!({
                            "name": js_slice(&js_string(Some(f.get("name").filter(|v| !v.is_null()).unwrap_or(&json!("file")))), 120),
                            "hash": hash,
                            "size": crate::json::js_numbers(json!(if size.is_finite() { size } else { 0.0 })),
                            "type": js_slice(&js_string(f.get("type").filter(|v| !v.is_null())), 60),
                        })
                    }).collect()
                }).unwrap_or_default();
                crate::json::set(&mut o, "files", json!(files));
            }
            "recordings" => {
                let sub = ["note", "description"]
                    .iter()
                    .find_map(|k| d.get(*k).filter(|v| !v.is_null()))
                    .map(|v| js_slice(&js_string(Some(v)), 200))
                    .unwrap_or_default();
                let format = ["format", "ext"]
                    .iter()
                    .find_map(|k| d.get(*k).filter(|v| !v.is_null()))
                    .map(|v| js_slice(&js_string(Some(v)), 10))
                    .unwrap_or_default();
                let secs = js_number(d.get("seconds").unwrap_or(&Value::Null));
                crate::json::set(&mut o, "sub", json!(sub));
                crate::json::set(&mut o, "format", json!(format));
                crate::json::set(
                    &mut o,
                    "seconds",
                    if secs.is_finite() && secs != 0.0 {
                        crate::json::js_numbers(json!(secs))
                    } else {
                        Value::Null
                    },
                );
                crate::json::set(
                    &mut o,
                    "hasTranscript",
                    json!(d
                        .get("transcript")
                        .and_then(Value::as_array)
                        .is_some_and(|a| !a.is_empty())),
                );
                crate::json::set(
                    &mut o,
                    "markers",
                    json!(d
                        .get("markers")
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len)),
                );
            }
            "alarms" => crate::json::set(&mut o, "sub", json!(clock_line(d))),
            "settings" => {
                if let Some(a) = d.get("app").filter(|v| crate::web::truthy(v)) {
                    crate::json::set(&mut o, "sub", app_name_of(Some(&js_string(Some(a)))));
                }
            }
            "todo" => {
                let shop_id = r.id.len() > 21
                    && r.id[r.id.len() - 21..].starts_with(".shop")
                    && r.id[r.id.len() - 16..]
                        .chars()
                        .all(|x| x.is_ascii_digit() || ('a'..='f').contains(&x));
                crate::json::set(
                    &mut o,
                    "shopping",
                    json!(d.get("shopping") == Some(&Value::Bool(true)) || shop_id),
                );
                crate::json::set(
                    &mut o,
                    "done",
                    json!(d.get("done").is_some_and(crate::web::truthy)),
                );
                crate::json::set(
                    &mut o,
                    "listId",
                    d.get("listId")
                        .filter(|v| v.is_string())
                        .cloned()
                        .unwrap_or(Value::Null),
                );
            }
            "recipes" => {
                if let Some(nu) = d.get("nutrition").and_then(Value::as_object) {
                    let m: Map<String, Value> = nu
                        .iter()
                        .filter(|(_, v)| v.is_string() || v.is_number())
                        .take(12)
                        .map(|(k, v)| (js_slice(k, 30), json!(js_slice(&js_string(Some(v)), 30))))
                        .collect();
                    crate::json::set(&mut o, "nutrition", Value::Object(m));
                }
            }
            "contacts" => {
                let ph: Vec<String> = texts_of(d.get("phones"), "number")
                    .into_iter()
                    .take(10)
                    .collect();
                let em: Vec<String> = texts_of(d.get("emails"), "address")
                    .into_iter()
                    .take(10)
                    .collect();
                crate::json::set(&mut o, "phones", json!(ph));
                crate::json::set(&mut o, "emails", json!(em));
            }
            "warranties" => {
                let ends = d.get("expires").and_then(Value::as_str).filter(|e| {
                    *e == "lifetime"
                        || (e.len() == 10
                            && e.chars().enumerate().all(|(i, c)| {
                                if i == 4 || i == 7 {
                                    c == '-'
                                } else {
                                    c.is_ascii_digit()
                                }
                            }))
                });
                crate::json::set(&mut o, "vendor", json!(str_of(d, "vendor", 120)));
                crate::json::set(&mut o, "ends", json!(ends.unwrap_or("")));
                crate::json::set(
                    &mut o,
                    "archived",
                    json!(d.get("archived").is_some_and(crate::web::truthy)),
                );
                crate::json::set(
                    &mut o,
                    "files",
                    json!(d.get("files").and_then(Value::as_array).map_or(0, Vec::len)),
                );
                let open_claims = d.get("claims").and_then(Value::as_array).map_or(0, |a| {
                    a.iter()
                        .filter(|c| {
                            matches!(
                                c.get("status").and_then(Value::as_str),
                                Some("Submitted" | "In Progress")
                            )
                        })
                        .count()
                });
                crate::json::set(&mut o, "openClaims", json!(open_claims));
            }
            _ => {}
        }
        if let Some(fs) = &feeds {
            let f = fs.iter().find(|f| f.0 == r.id);
            crate::json::set(
                &mut o,
                "feed",
                f.map_or(Value::Null, |f| json!({ "made": f.1, "used": f.2, "expires": f.3, "mode": if f.4.as_deref() == Some("write") { "write" } else { "read" }, "on": f.5.is_none_or(|x| x == 0) })),
            );
        }
        items.push(o);
    }
    let mut out = json!({ "items": items, "private": private });
    if coll == "notes" {
        crate::json::set(
            &mut out,
            "templates",
            json!(all
                .iter()
                .filter(|(_, d)| kind_of(d).as_deref() == Some("template"))
                .count()),
        );
    }
    if coll == "budget" {
        crate::json::set(
            &mut out,
            "entries",
            json!(all.iter().filter(|(_, d)| hidden(d)).count()),
        );
    }
    json(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_as_api_mjs_writes_them() {
        assert_eq!(note_label("Household/Shopping.md", 90), "Shopping");
        assert_eq!(
            clock_line(&json!({"kind": "alarm", "hour": 6, "minute": 5})),
            "Alarm · 6:05"
        );
        assert_eq!(
            clock_line(&json!({"kind": "timer", "seconds": 300})),
            "Timer · 5 min"
        );
        assert_eq!(
            record_label("contacts", &json!({"name": {"display": "Ann"}})),
            "Ann"
        );
        assert_eq!(
            record_label("mailsettings", &json!({"device": "Pixel"})),
            "Mail settings backup (Pixel)"
        );
    }
}
