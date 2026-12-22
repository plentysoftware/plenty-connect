//! Plenty Plants on the server (`src/plants.mjs`): soil sensors from Home Assistant, the household's Pl@ntNet key
//! (sealed, never sent to a phone) and the household's own AI (Ollama's `/api/generate`). With nothing set up,
//! identify and AI answer 404, which the app reads as "not on this server".

use crate::api::{Answer, Ctx};
use crate::app::App;
use crate::error::HttpError;
use crate::jsstr::{js_len, js_slice, js_string, js_trim};
use plenty_crypto::atrest;
use plenty_crypto::encoding::{b64u, unb64u};
use serde_json::{json, Map, Value};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(30);
const AI_TIMEOUT: Duration = Duration::from_secs(120);
const UA: &str = "PlentyConnect/1 (https://github.com/plentysoftware/plenty-connect)";
const PLANTNET: &str = "https://my-api.plantnet.org/v2/identify/all";
const ORGANS: [&str; 7] = ["leaf", "flower", "fruit", "bark", "auto", "habit", "other"];
const MAX_IMAGES: usize = 5;
const MAX_IMAGE_BYTES: usize = 3 * 1024 * 1024;

/// `Buffer.from(s, 'base64')`: either alphabet, anything else skipped, stopping at padding.
fn base64_loose(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => continue,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
    }
    out
}

/// `buf.toString('base64')`.
fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for ch in b.chunks(3) {
        let n = (u32::from(ch.first().copied().unwrap_or(0)) << 16)
            | (u32::from(ch.get(1).copied().unwrap_or(0)) << 8)
            | u32::from(ch.get(2).copied().unwrap_or(0));
        for i in 0..4 {
            if i <= ch.len() {
                out.push(char::from(
                    A.get(((n >> (18 - 6 * i)) & 63) as usize)
                        .copied()
                        .unwrap_or(b'A'),
                ));
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn cfg(app: &App) -> Result<Value, HttpError> {
    let s = app.store()?;
    Ok(s.house()?
        .and_then(|h| h.get("plants").filter(|p| !p.is_null()).cloned())
        .unwrap_or_else(|| json!({})))
}

fn save(app: &App, p: Value) -> Result<(), HttpError> {
    let s = app.store()?;
    let mut h = s.house()?.unwrap_or_else(|| json!({}));
    crate::json::set(&mut h, "plants", p);
    s.meta_set("house", &h)?;
    Ok(())
}

fn secret(app: &App, sealed: Option<&Value>, label: &str) -> Result<Option<String>, HttpError> {
    let Some(text) = sealed.and_then(Value::as_str).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    let s = app.store()?;
    let blob = unb64u(text).map_err(|_| crate::error::server_error())?;
    let plain = atrest::open(s.key(), &blob, label).map_err(|_| crate::error::server_error())?;
    Ok(Some(String::from_utf8_lossy(&plain).into_owned()))
}

fn seal_it(app: &App, v: &str, label: &str) -> Result<String, HttpError> {
    let s = app.store()?;
    Ok(b64u(&atrest::seal(s.key(), v.as_bytes(), label)?))
}

struct Got {
    status: u16,
    json: Option<Value>,
}

impl Got {
    fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// A request to Pl@ntNet or the AI (`fetchIt`): its status and JSON, or 502 in plain words.
fn fetch_it(
    app: &App,
    method: &str,
    url: &str,
    mut headers: Vec<(&str, String)>,
    body: Option<&[u8]>,
    timeout: Duration,
) -> Result<Got, HttpError> {
    headers.insert(0, ("user-agent", UA.into()));
    match app.web.fetch(method, url, &headers, body, timeout, &[]) {
        Ok(r) => {
            let text = String::from_utf8_lossy(&r.body).into_owned();
            let json = if text.is_empty() {
                None
            } else {
                serde_json::from_str(&text).ok()
            };
            Ok(Got {
                status: r.status,
                json,
            })
        }
        Err(e) => Err(HttpError::new(
            502,
            "unreachable",
            if e == "timeout" {
                "It didn't answer in time."
            } else {
                "Couldn't reach it."
            },
        )),
    }
}

/// `GET /api/v1/plants/sensors`: the household's soil moisture sensors (moisture, in %), for people with Home Assistant.
pub fn sensors(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    {
        let s = app.store()?;
        if !crate::ha::connected(&s)? {
            return Ok(Answer::Json(json!({ "sensors": [] })));
        }
        if !crate::ha::can_use(&s, &person)? {
            return Err(HttpError::new(
                403,
                "ha-access",
                "An admin hasn't given you Home Assistant on this server.",
            ));
        }
    }
    let all = crate::ha::states(&app)?.unwrap_or_default();
    let mut out: Vec<Value> = Vec::new();
    for e in &all {
        let Some(id) = e
            .get("entity_id")
            .and_then(Value::as_str)
            .filter(|i| i.starts_with("sensor."))
        else {
            continue;
        };
        let a = e.get("attributes").cloned().unwrap_or_else(|| json!({}));
        if a.get("device_class").and_then(Value::as_str) != Some("moisture")
            || js_trim(&js_string(a.get("unit_of_measurement"))) != "%"
        {
            continue;
        }
        let v = e.get("state").map_or(f64::NAN, crate::jsstr::js_number);
        let name = a
            .get("friendly_name")
            .filter(|n| !n.is_null())
            .map_or_else(|| id.to_string(), |n| js_string(Some(n)));
        out.push(crate::json::js_numbers(json!({ "entity": id, "name": js_slice(&name, 120), "value": if v.is_finite() { json!(v) } else { Value::Null } })));
    }
    out.sort_by(|x, y| {
        crate::jsstr::locale_cmp(
            x.get("name").and_then(Value::as_str).unwrap_or(""),
            y.get("name").and_then(Value::as_str).unwrap_or(""),
        )
    });
    Ok(Answer::Json(json!({ "sensors": out })))
}

/// The photos sent (`images`): 1 to 5 JPEGs of up to 3 MB.
fn images(list: Option<&Value>) -> Result<Vec<Vec<u8>>, HttpError> {
    let list = match list {
        Some(Value::Array(a)) => a.clone(),
        _ => Vec::new(),
    };
    if list.is_empty() {
        return Err(HttpError::new(400, "images", "Send at least one photo."));
    }
    if list.len() > MAX_IMAGES {
        return Err(HttpError::new(
            400,
            "images",
            format!("Send at most {MAX_IMAGES} photos."),
        ));
    }
    list.iter()
        .map(|b| {
            let bytes = base64_loose(&js_string(Some(b)));
            if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
                return Err(HttpError::new(
                    400,
                    "images",
                    "One of the photos is empty or too big.",
                ));
            }
            if bytes.first() != Some(&0xff) || bytes.get(1) != Some(&0xd8) {
                return Err(HttpError::new(400, "images", "Photos have to be JPEGs."));
            }
            Ok(bytes)
        })
        .collect()
}

/// `POST /api/v1/plants/identify` `{ images, organs }`: asked of Pl@ntNet with the household's key.
pub fn identify(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    app.per_person(&person, "plants-identify", 30, 86_400_000)?;
    let conf = cfg(&app)?;
    let Some(key) = secret(&app, conf.get("plantnet"), "plantnet-key")? else {
        return Err(HttpError::new(
            404,
            "not-set-up",
            "Plant identification isn't set up on this server.",
        ));
    };
    let pics = images(c.body.get("images"))?;
    let organs: Vec<String> = match c.body.get("organs") {
        Some(Value::Array(a)) => a
            .iter()
            .map(|o| {
                if o.is_null() {
                    "null".into()
                } else {
                    js_string(Some(o))
                }
            })
            .collect(),
        _ => Vec::new(),
    };
    let boundary = format!(
        "----formdata-plenty-{}",
        b64u(&plenty_crypto::keys::random_bytes(9))
    );
    let mut form: Vec<u8> = Vec::new();
    for (i, bytes) in pics.iter().enumerate() {
        form.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"images\"; filename=\"photo{}.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n", i + 1).as_bytes());
        form.extend_from_slice(bytes);
        let organ = organs
            .get(i)
            .filter(|o| ORGANS.contains(&o.as_str()))
            .map_or("auto", String::as_str);
        form.extend_from_slice(format!("\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"organs\"\r\n\r\n{organ}\r\n").as_bytes());
    }
    form.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    let url = format!(
        "{PLANTNET}?api-key={}&lang=en&nb-results=10",
        crate::web::uri_component(&key)
    );
    let r = fetch_it(
        &app,
        "POST",
        &url,
        vec![(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )],
        Some(&form),
        TIMEOUT,
    )?;
    match r.status {
        404 => return Ok(Answer::Json(json!({ "results": [] }))),
        401 | 403 => {
            return Err(HttpError::new(
                502,
                "plantnet-key",
                "Pl@ntNet didn't accept the server's key.",
            ))
        }
        429 => {
            return Err(HttpError::new(
                503,
                "plantnet-limit",
                "The server has used up today's Pl@ntNet identifications.",
            ))
        }
        _ if !r.ok() => {
            return Err(HttpError::new(
                502,
                "plantnet",
                format!("Pl@ntNet answered {}.", r.status),
            ))
        }
        _ => {}
    }
    let list = r
        .json
        .as_ref()
        .and_then(|j| j.get("results"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let text = |v: Option<&Value>| match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => js_string(Some(x)),
    };
    let results: Vec<Value> = list
        .iter()
        .map(|x| {
            let sp = x.get("species");
            let common = match sp.and_then(|s| s.get("commonNames")) {
                Some(Value::Array(a)) => text(a.first()),
                Some(Value::String(s)) => s.chars().next().map(String::from).unwrap_or_default(),
                _ => String::new(),
            };
            let score = x.get("score").map_or(0.0, crate::jsstr::js_number);
            json!({
                "scientific": text(sp.and_then(|s| s.get("scientificNameWithoutAuthor"))),
                "common": common,
                "family": text(sp.and_then(|s| s.get("family")).and_then(|f| f.get("scientificNameWithoutAuthor"))),
                "score": if score.is_nan() { 0.0 } else { score },
            })
        })
        .filter(|x| x.get("scientific").and_then(Value::as_str).is_some_and(|s| !s.is_empty()))
        .map(crate::json::js_numbers)
        .collect();
    Ok(Answer::Json(json!({ "results": results })))
}

/// `POST /api/v1/plants/ai` `{ prompt, image? }`: the household's AI.
pub fn ai(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    app.per_person(&person, "plants-ai", 20, 3_600_000)?;
    let conf = cfg(&app)?;
    let a = conf
        .get("ai")
        .filter(|a| !a.is_null())
        .cloned()
        .unwrap_or(Value::Null);
    let (url, model) = (
        a.get("url").filter(|v| crate::web::truthy(v)),
        a.get("model").filter(|v| crate::web::truthy(v)),
    );
    let (Some(url), Some(model)) = (url.map(|v| js_string(Some(v))), model.cloned()) else {
        return Err(HttpError::new(
            404,
            "not-set-up",
            "There's no AI set up on this server.",
        ));
    };
    let prompt = js_trim(&js_string(c.body.get("prompt"))).to_string();
    if prompt.is_empty() {
        return Err(HttpError::new(400, "prompt", "Ask something."));
    }
    if js_len(&prompt) > 8000 {
        return Err(HttpError::new(400, "prompt", "That question is too long."));
    }
    let mut req = json!({ "model": model, "prompt": prompt, "stream": false });
    if let Some(img) = c.body.get("image").filter(|v| crate::web::truthy(v)) {
        let pics = images(Some(&json!([img])))?;
        crate::json::set(
            &mut req,
            "images",
            json!([base64(pics.first().map_or(&[][..], Vec::as_slice))]),
        );
    }
    let mut headers = vec![("content-type", "application/json".to_string())];
    if let Some(k) = secret(&app, a.get("key"), "plants-ai-key")? {
        headers.push(("authorization", format!("Bearer {k}")));
    }
    let r = fetch_it(
        &app,
        "POST",
        &format!("{url}/api/generate"),
        headers,
        Some(crate::json::stringify(&req).as_bytes()),
        AI_TIMEOUT,
    )?;
    if !r.ok() {
        let err = r
            .json
            .as_ref()
            .and_then(|j| j.get("error"))
            .filter(|e| crate::web::truthy(e))
            .map(|e| format!(": {}", js_slice(&js_string(Some(e)), 200)))
            .unwrap_or_default();
        return Err(HttpError::new(
            502,
            "ai",
            format!("The AI answered {}{err}.", r.status),
        ));
    }
    let text = js_trim(
        &r.json
            .as_ref()
            .and_then(|j| j.get("response"))
            .filter(|v| !v.is_null())
            .map(|v| js_string(Some(v)))
            .unwrap_or_default(),
    )
    .to_string();
    if text.is_empty() {
        return Err(HttpError::new(502, "ai", "The AI didn't answer."));
    }
    Ok(Answer::Json(json!({ "text": text })))
}

fn status_of(conf: &Value, ha: bool) -> Value {
    let ai = match conf.get("ai").filter(|a| crate::web::truthy(a)) {
        Some(a) => {
            json!({ "set": true, "url": a.get("url"), "model": a.get("model"), "key": a.get("key").is_some_and(crate::web::truthy) })
        }
        None => json!({ "set": false }),
    };
    json!({
        "identify": { "set": conf.get("plantnet").is_some_and(crate::web::truthy) },
        "ai": ai,
        "sensors": { "haConnected": ha },
    })
}

/// `GET /api/v1/web/plants`.
pub fn web_status(c: &mut Ctx) -> Result<Answer, HttpError> {
    let ha = crate::ha::connected(&*c.app.store()?)?;
    Ok(Answer::Json(status_of(&cfg(&c.app)?, ha)))
}

/// `PUT /api/v1/web/plants/identify` `{ plantnetKey }`: sets or replaces the key; an empty one takes it off.
pub fn web_identify(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut conf = cfg(&app)?;
    let k = js_trim(&js_string(c.body.get("plantnetKey"))).to_string();
    if !k.is_empty() && !(10..=100).contains(&k.len())
        || !k
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(HttpError::new(
            400,
            "plantnet-key",
            "That doesn't look like a Pl@ntNet API key (my.plantnet.org › Settings).",
        ));
    }
    if k.is_empty() {
        if let Value::Object(m) = &mut conf {
            m.shift_remove("plantnet");
        }
    } else {
        crate::json::set(
            &mut conf,
            "plantnet",
            json!(seal_it(&app, &k, "plantnet-key")?),
        );
    }
    save(&app, conf.clone())?;
    crate::log::line("plants: identify");
    let ha = crate::ha::connected(&*app.store()?)?;
    Ok(Answer::Json(status_of(&conf, ha)))
}

/// `cleanUrl`: `protocol//host` and the path, trailing slashes gone.
fn clean_url(v: Option<&Value>) -> Result<String, HttpError> {
    let bad = || {
        HttpError::new(
            400,
            "url",
            "Use your AI's address, like http://192.168.1.10:11434.",
        )
    };
    let t = js_trim(&js_string(v)).trim_end_matches('/').to_string();
    let x = url::Url::parse(&t).map_err(|_| bad())?;
    if x.scheme() != "http" && x.scheme() != "https" {
        return Err(bad());
    }
    let host = match (x.host_str(), x.port()) {
        (Some(h), Some(p)) => format!("{h}:{p}"),
        (Some(h), None) => h.to_string(),
        _ => return Err(bad()),
    };
    Ok(format!(
        "{}://{host}{}",
        x.scheme(),
        x.path().trim_end_matches('/')
    ))
}

/// `PUT /api/v1/web/plants/ai` `{ url, model, key? }`: checks the AI answers and has that model; an empty url takes it off.
pub fn web_ai(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let mut conf = cfg(&app)?;
    if js_trim(&js_string(c.body.get("url"))).is_empty() {
        if let Value::Object(m) = &mut conf {
            m.shift_remove("ai");
        }
        save(&app, conf.clone())?;
        return Ok(Answer::Json(status_of(
            &conf,
            crate::ha::connected(&*app.store()?)?,
        )));
    }
    let url = clean_url(c.body.get("url"))?;
    let model = js_trim(&js_string(c.body.get("model"))).to_string();
    if model.is_empty()
        || model.len() > 100
        || !model
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.:/-".contains(&b))
    {
        return Err(HttpError::new(
            400,
            "model",
            "Type the model's name, like llava or gemma3.",
        ));
    }
    let key_in = js_trim(&js_string(c.body.get("key"))).to_string();
    let old = conf.get("ai").cloned().unwrap_or(Value::Null);
    let key = if key_in.is_empty() {
        if old.get("url").and_then(Value::as_str) == Some(url.as_str()) {
            secret(&app, old.get("key"), "plants-ai-key")?
        } else {
            None
        }
    } else {
        Some(key_in)
    };
    let headers = key
        .as_ref()
        .map(|k| vec![("authorization", format!("Bearer {k}"))])
        .unwrap_or_default();
    let r = fetch_it(
        &app,
        "GET",
        &format!("{url}/api/tags"),
        headers,
        None,
        TIMEOUT,
    )?;
    if !r.ok() {
        return Err(HttpError::new(400, "ai", format!("That address answered {}. It needs to be an Ollama server (or one that works like it).", r.status)));
    }
    let names: Vec<String> = r
        .json
        .as_ref()
        .and_then(|j| j.get("models"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|m| {
                    m.get("name")
                        .filter(|n| !n.is_null())
                        .map(|n| js_string(Some(n)))
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default();
    if !names.iter().any(|n| {
        *n == model
            || *n == format!("{model}:latest")
            || n.split(':').next() == Some(model.as_str())
    }) {
        let has = if names.is_empty() {
            "no models".to_string()
        } else {
            names
                .iter()
                .take(12)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        };
        return Err(HttpError::new(
            400,
            "model",
            format!("That AI doesn't have {model}. It has: {has}."),
        ));
    }
    let mut a = Map::new();
    a.insert("url".into(), json!(url));
    a.insert("model".into(), json!(model));
    if let Some(k) = key {
        a.insert("key".into(), json!(seal_it(&app, &k, "plants-ai-key")?));
    }
    crate::json::set(&mut conf, "ai", Value::Object(a));
    save(&app, conf.clone())?;
    crate::log::line("plants: ai");
    let ha = crate::ha::connected(&*app.store()?)?;
    Ok(Answer::Json(status_of(&conf, ha)))
}
