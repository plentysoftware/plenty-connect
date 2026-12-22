//! Plenty Music's part of the household server (`src/music.mjs`), set up once by an admin on the Music tab: requests
//! through Lidarr (found on MusicBrainz), Music Assistant's address and token for the speakers, "open in" links from
//! Odesli, song finds per person, the household's Jellyfin or Emby (Quick Connect approved with an admin key that
//! never leaves the server), and "carry on elsewhere" (what each device is playing, sealed, for 7 days).
//! Everything is kept in the house's `music` entry, as Node keeps it. The store is never held during a request out.

use crate::api::{Answer, Ctx};
use crate::app::App;
use crate::error::{server_error, HttpError};
use crate::jsstr::{js_slice, js_string, js_trim};
use plenty_crypto::atrest;
use plenty_crypto::encoding::{b64u, unb64u};
use rusqlite::params;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(15);
const UA: &str = "PlentyConnect/1 (https://github.com/plentysoftware/plenty-connect)";
const NP_DAYS: i64 = 7;

/// What Music keeps in memory, as Node does (gone on a restart): when MusicBrainz was last asked, and Odesli's answers.
#[derive(Default)]
pub struct Mem {
    mb_last: i64,
    cache: Map<String, Value>,
}

/// A refusal, with what Lidarr itself said when it was Lidarr (for the Music tab only).
struct Fail {
    e: HttpError,
    detail: Option<String>,
}

impl From<HttpError> for Fail {
    fn from(e: HttpError) -> Self {
        Fail { e, detail: None }
    }
}

impl From<rusqlite::Error> for Fail {
    fn from(e: rusqlite::Error) -> Self {
        Fail {
            e: e.into(),
            detail: None,
        }
    }
}

type R<T> = Result<T, Fail>;

fn text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => js_string(Some(x)),
    }
}

fn cut(v: Option<&Value>, n: usize) -> String {
    js_slice(&text(v), n)
}

fn cfg(app: &App) -> Result<Value, HttpError> {
    let s = app.store()?;
    Ok(s.house()?
        .and_then(|h| h.get("music").filter(|m| !m.is_null()).cloned())
        .unwrap_or_else(|| json!({})))
}

fn save(app: &App, m: &Value) -> Result<(), HttpError> {
    let s = app.store()?;
    let mut h = s.house()?.unwrap_or_else(|| json!({}));
    crate::json::set(&mut h, "music", m.clone());
    s.meta_set("house", &h)?;
    Ok(())
}

fn secret(app: &App, sealed: Option<&Value>, label: &str) -> Result<Option<String>, HttpError> {
    let Some(t) = sealed.and_then(Value::as_str).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    let s = app.store()?;
    let blob = unb64u(t).map_err(|_| server_error())?;
    let plain = atrest::open(s.key(), &blob, label).map_err(|_| server_error())?;
    Ok(Some(String::from_utf8_lossy(&plain).into_owned()))
}

fn seal_it(app: &App, v: &str, label: &str) -> Result<String, HttpError> {
    let s = app.store()?;
    Ok(b64u(&atrest::seal(s.key(), v.as_bytes(), label)?))
}

/// `cleanUrl`: `protocol//host` and the path, trailing slashes gone.
fn clean_url(v: Option<&Value>, what: &str) -> Result<String, HttpError> {
    let bad = || {
        HttpError::new(
            400,
            "url",
            format!("Use {what}'s address, like http://192.168.1.10:8686."),
        )
    };
    let t = js_trim(&text(v)).trim_end_matches('/').to_string();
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

struct Got {
    status: u16,
    json: Option<Value>,
    text: String,
}

impl Got {
    fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
    fn j(&self) -> Value {
        self.json.clone().unwrap_or(Value::Null)
    }
}

/// A request out (`get`): its status, JSON and text, or 502 in plain words.
fn get(
    app: &App,
    method: &str,
    url: &str,
    headers: &[(&str, String)],
    body: Option<&Value>,
) -> Result<Got, HttpError> {
    let mut hs: Vec<(&str, String)> = vec![
        ("user-agent", UA.into()),
        ("accept", "application/json".into()),
    ];
    if body.is_some() {
        hs.push(("content-type", "application/json".into()));
    }
    hs.extend(headers.iter().cloned());
    let b = body.map(crate::json::stringify);
    match app.web.fetch(
        method,
        url,
        &hs,
        b.as_deref().map(str::as_bytes),
        TIMEOUT,
        &[],
    ) {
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
                text,
            })
        }
        Err(e) => Err(HttpError::new(
            502,
            "unreachable",
            if e == "timeout" {
                "It didn't answer in time."
            } else {
                "Couldn't reach it at that address."
            },
        )),
    }
}

fn arr(v: Option<&Value>) -> Vec<Value> {
    v.and_then(Value::as_array).cloned().unwrap_or_default()
}

// ------------------------------------------------------------ Lidarr

fn lidarr(app: &App, method: &str, path: &str, body: Option<&Value>) -> R<Value> {
    let m = cfg(app)?;
    let Some(c) = m.get("lidarr").filter(|v| crate::web::truthy(v)) else {
        return Err(HttpError::new(409, "lidarr", "Lidarr isn't connected.").into());
    };
    let key = secret(app, c.get("key"), "lidarr-key")?.unwrap_or_default();
    let r = get(
        app,
        method,
        &format!("{}{path}", text(c.get("url"))),
        &[("x-api-key", key)],
        body,
    )?;
    if r.status == 401 {
        return Err(HttpError::new(
            400,
            "lidarr-key",
            "Lidarr didn't accept that API key (Settings › General › Security in Lidarr).",
        )
        .into());
    }
    if !r.ok() {
        let j = r.j();
        let said = match j.get("message").filter(|v| !v.is_null()) {
            Some(msg) => js_string(Some(msg)),
            None => match &j {
                Value::Array(a) => a
                    .iter()
                    .map(|e| text(e.get("errorMessage")))
                    .collect::<Vec<_>>()
                    .join(" "),
                _ => r.status.to_string(),
            },
        };
        let said = js_slice(&said, 300);
        crate::log::line(&format!("plenty-connect: Lidarr said: {said}"));
        return Err(Fail {
            e: HttpError::new(
                502,
                "lidarr",
                "Lidarr turned that down. An admin can see why on the Music tab.",
            ),
            detail: Some(said),
        });
    }
    Ok(r.j())
}

/// `PUT /api/v1/web/music/lidarr`: checks Lidarr and keeps it, with what can be picked.
pub fn connect_lidarr(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let b = c.body.clone();
    let u = clean_url(b.get("url"), "Lidarr")?;
    let m0 = cfg(&app)?;
    let old = m0.get("lidarr").filter(|v| crate::web::truthy(v)).cloned();
    let k_in = js_trim(&text(b.get("key"))).to_string();
    let k = if k_in.is_empty() {
        match &old {
            Some(o) if o.get("url").and_then(Value::as_str) == Some(u.as_str()) => {
                secret(&app, o.get("key"), "lidarr-key")?
            }
            _ => None,
        }
    } else {
        Some(k_in)
    };
    let Some(k) = k.filter(|k| !k.is_empty()) else {
        return Err(HttpError::new(
            400,
            "lidarr-key",
            "Paste Lidarr's API key (Settings › General › Security).",
        ));
    };
    let probe = |path: &str| -> Result<Value, HttpError> {
        let r = get(
            &app,
            "GET",
            &format!("{u}{path}"),
            &[("x-api-key", k.clone())],
            None,
        )?;
        if r.status == 401 {
            return Err(HttpError::new(
                400,
                "lidarr-key",
                "Lidarr didn't accept that API key.",
            ));
        }
        if !r.ok() {
            return Err(HttpError::new(
                502,
                "lidarr",
                format!("Lidarr answered {}. Is that Lidarr's address?", r.status),
            ));
        }
        Ok(r.j())
    };
    let status = probe("/api/v1/system/status")?;
    let roots = arr(Some(&probe("/api/v1/rootfolder")?));
    let quality = arr(Some(&probe("/api/v1/qualityprofile")?));
    let metadata = arr(Some(&probe("/api/v1/metadataprofile")?));
    let pick = |list: &[Value], want: Option<&Value>| -> Option<Value> {
        // `String(want)`: "undefined" when it wasn't sent, "null" for null
        let w = match want {
            None => "undefined".to_string(),
            Some(Value::Null) => "null".to_string(),
            Some(v) => js_string(Some(v)),
        };
        list.iter()
            .find(|x| {
                text(
                    x.get("id")
                        .filter(|v| !v.is_null())
                        .or_else(|| x.get("path")),
                ) == w
            })
            .or_else(|| list.first())
            .cloned()
    };
    let field = |v: Option<Value>, k: &str| {
        v.and_then(|x| x.get(k).filter(|y| !y.is_null()).cloned())
            .unwrap_or(Value::Null)
    };
    let keep = |k: &str, dflt: bool| {
        b.get(k)
            .filter(|v| !v.is_null())
            .cloned()
            .or_else(|| {
                old.as_ref()
                    .and_then(|o| o.get(k))
                    .filter(|v| !v.is_null())
                    .cloned()
            })
            .unwrap_or(Value::Bool(dflt))
    };
    let mut m = cfg(&app)?;
    let entry = json!({
        "url": u, "key": seal_it(&app, &k, "lidarr-key")?, "version": status.get("version").filter(|v| !v.is_null()).cloned().unwrap_or(json!("")),
        "rootFolder": field(pick(&roots, b.get("rootFolder")), "path"),
        "qualityProfileId": field(pick(&quality, b.get("qualityProfileId")), "id"),
        "metadataProfileId": field(pick(&metadata, b.get("metadataProfileId")), "id"),
        "approval": keep("approval", false), "wholeArtist": keep("wholeArtist", true),
        "error": null, "lastOk": app.clock.now(),
    });
    crate::json::set(&mut m, "lidarr", entry);
    save(&app, &m)?;
    status_answer(&app)
}

fn lidarr_choices(app: &App, m: &Value) -> Value {
    if !m.get("lidarr").is_some_and(crate::web::truthy) {
        return Value::Null;
    }
    let got = (|| -> R<Value> {
        let roots = arr(Some(&lidarr(app, "GET", "/api/v1/rootfolder", None)?));
        let quality = arr(Some(&lidarr(app, "GET", "/api/v1/qualityprofile", None)?));
        let metadata = arr(Some(&lidarr(app, "GET", "/api/v1/metadataprofile", None)?));
        let nn = |v: Option<&Value>| v.filter(|x| !x.is_null()).cloned().unwrap_or(Value::Null);
        Ok(json!({
            "roots": roots.iter().map(|r| json!({ "path": r.get("path"), "free": nn(r.get("freeSpace")) })).collect::<Vec<_>>(),
            "quality": quality.iter().map(|q| json!({ "id": q.get("id"), "name": q.get("name") })).collect::<Vec<_>>(),
            "metadata": metadata.iter().map(|q| json!({
                "id": q.get("id"), "name": q.get("name"),
                "albums": arr(q.get("primaryAlbumTypes")).iter().filter(|t| t.get("allowed").is_some_and(crate::web::truthy)).map(|t| t.get("albumType").and_then(|a| a.get("name")).cloned().unwrap_or(Value::Null)).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        }))
    })();
    match got {
        Ok(v) => v,
        Err(f) => json!({ "error": f.e.message }),
    }
}

// ------------------------------------------------------------ MusicBrainz

fn mb(app: &App, path: &str) -> R<Value> {
    let wait = app.music.lock().map_err(|_| server_error())?.mb_last + 1100 - app.clock.now();
    if wait > 0 {
        std::thread::sleep(Duration::from_millis(u64::try_from(wait).unwrap_or(0)));
    }
    app.music.lock().map_err(|_| server_error())?.mb_last = app.clock.now();
    let sep = if path.contains('?') { '&' } else { '?' };
    let r = get(
        app,
        "GET",
        &format!("https://musicbrainz.org/ws/2/{path}{sep}fmt=json"),
        &[],
        None,
    )?;
    if !r.ok() {
        return Err(HttpError::new(
            502,
            "musicbrainz",
            "MusicBrainz didn't answer. Try again in a minute.",
        )
        .into());
    }
    Ok(r.j())
}

fn q(s: &str) -> String {
    js_trim(&s.replace(['"', '\\'], " ")).to_string()
}

static MARKS: LazyLock<Option<regex::Regex>> = LazyLock::new(|| regex::Regex::new(r"\p{M}+").ok());
static BRACKETS: LazyLock<Option<regex::Regex>> =
    LazyLock::new(|| regex::Regex::new(r"\(.*?\)|\[.*?\]").ok());
static OTHER: LazyLock<Option<regex::Regex>> =
    LazyLock::new(|| regex::Regex::new(r"[^\p{L}\p{N}]+").ok());

fn swap(re: &LazyLock<Option<regex::Regex>>, s: &str, with: &str) -> String {
    match re.as_ref() {
        Some(r) => r.replace_all(s, with).into_owned(),
        None => s.to_string(),
    }
}

/// `norm`: lower case, accents gone, (…) and […] gone, anything not a letter or digit a space.
fn norm(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let d: String = s.to_lowercase().nfd().collect();
    let d = swap(&MARKS, &d, "");
    let d = swap(&BRACKETS, &d, "");
    let d = swap(&OTHER, &d, " ");
    js_trim(&d).to_string()
}

fn credit_names(v: Option<&Value>) -> String {
    arr(v)
        .iter()
        .map(|a| text(a.get("name")))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The release group a request means (`findRelease`): for a song, its single if there is one, else the earliest album.
fn find_release(app: &App, kind: &str, title: &str, artist: &str, album: &str) -> R<Option<Value>> {
    let enc = crate::web::uri_component;
    if kind == "album" {
        let want = if album.is_empty() { title } else { album };
        let r = mb(
            app,
            &format!(
                "release-group?query={}&limit=10",
                enc(&format!(
                    "releasegroup:\"{}\" AND artist:\"{}\"",
                    q(want),
                    q(artist)
                ))
            ),
        )?;
        let first = norm(artist).split(' ').next().unwrap_or("").to_string();
        let groups: Vec<Value> = arr(r.get("release-groups"))
            .into_iter()
            .filter(|g| norm(&credit_names(g.get("artist-credit"))).contains(&first))
            .collect();
        let best = groups
            .iter()
            .find(|g| norm(&text(g.get("title"))) == norm(want))
            .or_else(|| groups.first());
        return Ok(best.map(|g| {
            let ac = arr(g.get("artist-credit"));
            json!({
                "mbid": g.get("id"), "title": g.get("title"), "type": g.get("primary-type").filter(|v| !v.is_null()).cloned().unwrap_or(json!("Album")),
                "artistMbid": ac.first().and_then(|a| a.get("artist")).and_then(|a| a.get("id")), "artist": ac.first().and_then(|a| a.get("name")),
            })
        }));
    }
    let r = mb(
        app,
        &format!(
            "recording?query={}&limit=15",
            enc(&format!(
                "recording:\"{}\" AND artist:\"{}\"",
                q(title),
                q(artist)
            ))
        ),
    )?;
    let nt = norm(title);
    let recs: Vec<Value> = arr(r.get("recordings"))
        .into_iter()
        .filter(|x| {
            norm(&text(x.get("title"))) == nt || norm(&text(x.get("title"))).starts_with(&nt)
        })
        .collect();
    let mut groups: Vec<Value> = Vec::new();
    for rec in &recs {
        let ac = arr(rec.get("artist-credit"));
        for rel in arr(rec.get("releases")) {
            let Some(g) = rel.get("release-group").filter(|g| crate::web::truthy(g)) else {
                continue;
            };
            if !arr(g.get("secondary-types")).is_empty() {
                continue;
            }
            groups.push(json!({
                "mbid": g.get("id"), "title": g.get("title"), "type": g.get("primary-type").filter(|v| !v.is_null()).cloned().unwrap_or(json!("Album")),
                "date": rel.get("date").filter(|v| !v.is_null()).cloned().unwrap_or(json!("9999")),
                "artistMbid": ac.first().and_then(|a| a.get("artist")).and_then(|a| a.get("id")), "artist": ac.first().and_then(|a| a.get("name")),
            }));
        }
    }
    if groups.is_empty() {
        return Ok(None);
    }
    let earliest = |t: &str| -> Option<Value> {
        let mut g: Vec<&Value> = groups
            .iter()
            .filter(|x| x.get("type").and_then(Value::as_str) == Some(t))
            .collect();
        g.sort_by(|a, b| crate::jsstr::locale_cmp(&text(a.get("date")), &text(b.get("date"))));
        g.first().map(|x| (*x).clone())
    };
    Ok(earliest("Single")
        .or_else(|| earliest("Album"))
        .or_else(|| groups.first().cloned()))
}

fn artist_in_lidarr(app: &App, mbid: &str) -> R<Option<Value>> {
    let list = lidarr(
        app,
        "GET",
        &format!("/api/v1/artist?mbId={}", crate::web::uri_component(mbid)),
        None,
    )?;
    Ok(arr(Some(&list))
        .into_iter()
        .find(|a| a.get("foreignArtistId").and_then(Value::as_str) == Some(mbid)))
}

fn add_artist(app: &App, mbid: &str, name: &str, whole: bool) -> R<Value> {
    let m = cfg(app)?;
    let c = m.get("lidarr").cloned().unwrap_or(Value::Null);
    let need = |k: &str| c.get(k).is_some_and(crate::web::truthy);
    if !need("rootFolder") || !need("qualityProfileId") || !need("metadataProfileId") {
        return Err(HttpError::new(
            409,
            "lidarr-setup",
            "Pick Lidarr's root folder and profiles on the Music tab first.",
        )
        .into());
    }
    let found = arr(Some(&lidarr(
        app,
        "GET",
        &format!(
            "/api/v1/artist/lookup?term={}",
            crate::web::uri_component(&format!("lidarr:{mbid}"))
        ),
        None,
    )?))
    .into_iter()
    .next();
    let mut body = found
        .clone()
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    let name_v = found
        .as_ref()
        .and_then(|f| f.get("artistName"))
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(json!(name));
    for (k, v) in [
        ("foreignArtistId", json!(mbid)),
        ("artistName", name_v),
        (
            "qualityProfileId",
            c.get("qualityProfileId").cloned().unwrap_or(Value::Null),
        ),
        (
            "metadataProfileId",
            c.get("metadataProfileId").cloned().unwrap_or(Value::Null),
        ),
        (
            "rootFolderPath",
            c.get("rootFolder").cloned().unwrap_or(Value::Null),
        ),
        ("monitored", json!(true)),
        ("monitorNewItems", json!(if whole { "all" } else { "none" })),
        (
            "addOptions",
            json!({ "monitor": if whole { "all" } else { "none" }, "searchForMissingAlbums": whole }),
        ),
    ] {
        crate::json::set(&mut body, k, v);
    }
    lidarr(app, "POST", "/api/v1/artist", Some(&body))
}

/// Puts one request into Lidarr (`fulfil`); words for the person.
fn fulfil(app: &App, r: &Value) -> R<(String, Value)> {
    let (kind, title, artist, album) = (
        text(r.get("kind")),
        text(r.get("title")),
        text(r.get("artist")),
        text(r.get("album")),
    );
    if kind == "artist" {
        if !cfg(app)?
            .get("lidarr")
            .and_then(|l| l.get("wholeArtist"))
            .is_some_and(crate::web::truthy)
        {
            return Err(HttpError::new(
                403,
                "whole-artist",
                "Whole-artist requests are turned off on this server.",
            )
            .into());
        }
        let rel = match find_release(app, "song", &title, &artist, "")? {
            Some(x) => Some(x),
            None => find_release(
                app,
                "album",
                if album.is_empty() { &title } else { &album },
                &artist,
                "",
            )?,
        };
        let mut mbid = rel
            .as_ref()
            .and_then(|x| x.get("artistMbid"))
            .and_then(Value::as_str)
            .map(str::to_string);
        if mbid.is_none() {
            let a = mb(
                app,
                &format!(
                    "artist?query={}&limit=1",
                    crate::web::uri_component(&format!("artist:\"{}\"", q(&artist)))
                ),
            )?;
            mbid = arr(a.get("artists"))
                .first()
                .and_then(|x| x.get("id"))
                .and_then(Value::as_str)
                .map(str::to_string);
        }
        let Some(mbid) = mbid.filter(|m| !m.is_empty()) else {
            return Err(HttpError::new(
                404,
                "not-found",
                format!("Couldn't find {artist} on MusicBrainz."),
            )
            .into());
        };
        let artist_id;
        match artist_in_lidarr(app, &mbid)? {
            Some(have) => {
                artist_id = have.get("id").cloned().unwrap_or(Value::Null);
                let id = text(have.get("id"));
                let mut put = have.clone();
                crate::json::set(&mut put, "monitored", json!(true));
                crate::json::set(&mut put, "monitorNewItems", json!("all"));
                lidarr(app, "PUT", &format!("/api/v1/artist/{id}"), Some(&put))?;
                let albums = arr(Some(&lidarr(
                    app,
                    "GET",
                    &format!("/api/v1/album?artistId={id}"),
                    None,
                )?));
                lidarr(
                    app,
                    "PUT",
                    "/api/v1/album/monitor",
                    Some(
                        &json!({ "albumIds": albums.iter().map(|a| a.get("id").cloned().unwrap_or(Value::Null)).collect::<Vec<_>>(), "monitored": true }),
                    ),
                )?;
                lidarr(
                    app,
                    "POST",
                    "/api/v1/command",
                    Some(&json!({ "name": "ArtistSearch", "artistId": have.get("id") })),
                )?;
            }
            None => {
                let added = add_artist(app, &mbid, &artist, true)?;
                return Ok((
                    format!("Everything by {artist} is on its way"),
                    json!({ "lidarrArtist": added.get("id") }),
                ));
            }
        }
        return Ok((
            format!("Everything by {artist} is on its way"),
            json!({ "lidarrArtist": artist_id }),
        ));
    }
    let Some(rel) = find_release(app, &kind, &title, &artist, &album)? else {
        let what = if kind == "album" && !album.is_empty() {
            &album
        } else {
            &title
        };
        return Err(HttpError::new(
            404,
            "not-found",
            format!("Couldn't find \"{what}\" by {artist} on MusicBrainz."),
        )
        .into());
    };
    let rel_artist = rel
        .get("artist")
        .filter(|v| crate::web::truthy(v))
        .map_or(artist.clone(), |v| text(Some(v)));
    let amb = rel
        .get("artistMbid")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let mut a = match &amb {
        Some(id) => artist_in_lidarr(app, id)?,
        None => None,
    };
    if a.is_none() {
        a = Some(add_artist(
            app,
            amb.as_deref().unwrap_or("undefined"),
            &rel_artist,
            false,
        )?);
    }
    let aid = text(a.as_ref().and_then(|x| x.get("id")));
    let want = text(rel.get("mbid"));
    let mut found = None;
    for i in 0..6 {
        let albums = arr(Some(&lidarr(
            app,
            "GET",
            &format!("/api/v1/album?artistId={aid}"),
            None,
        )?));
        found = albums
            .into_iter()
            .find(|x| text(x.get("foreignAlbumId")) == want);
        if found.is_some() {
            break;
        }
        if i == 0 {
            let _ = lidarr(
                app,
                "POST",
                "/api/v1/command",
                Some(
                    &json!({ "name": "RefreshArtist", "artistId": a.as_ref().and_then(|x| x.get("id")) }),
                ),
            );
        }
        std::thread::sleep(Duration::from_millis(2500));
    }
    let ty = text(rel.get("type"));
    let rt = text(rel.get("title"));
    let Some(found) = found else {
        return Err(HttpError::new(409, "lidarr-profile", format!("Lidarr doesn't list \"{rt}\" for {rel_artist}. Its metadata profile may leave out {}s.", ty.to_lowercase())).into());
    };
    lidarr(
        app,
        "PUT",
        "/api/v1/album/monitor",
        Some(&json!({ "albumIds": [found.get("id")], "monitored": true })),
    )?;
    lidarr(
        app,
        "POST",
        "/api/v1/command",
        Some(&json!({ "name": "AlbumSearch", "albumIds": [found.get("id")] })),
    )?;
    Ok((
        if ty == "Single" {
            format!("Requested the single \"{rt}\"")
        } else {
            format!("Requested the {} \"{rt}\"", ty.to_lowercase())
        },
        json!({ "lidarrAlbum": found.get("id") }),
    ))
}

/// 0.31.0 (`music-requests-ready`): whether what a sent request asked for is now in Lidarr's library (an album with
/// all its tracks, or any of an artist's), checked at most every 5 minutes per request. Marks it `ready` with
/// `readyAt`. A Lidarr that can't be reached changes nothing.
fn check_ready(app: &App, r: &mut Value, now: i64) -> bool {
    if r.get("status").and_then(Value::as_str) != Some("sent") {
        return false;
    }
    let last = r.get("checked").and_then(Value::as_i64).unwrap_or(0);
    if now - last < 5 * 60_000 {
        return false;
    }
    crate::json::set(r, "checked", json!(now));
    let have = |stats: Option<&Value>| -> (i64, i64) {
        let s = stats.cloned().unwrap_or(Value::Null);
        (
            s.get("trackFileCount").and_then(Value::as_i64).unwrap_or(0),
            s.get("trackCount").and_then(Value::as_i64).unwrap_or(0),
        )
    };
    let ready = if let Some(id) = r.get("lidarrAlbum").filter(|v| !v.is_null()) {
        match lidarr(
            app,
            "GET",
            &format!("/api/v1/album/{}", text(Some(id))),
            None,
        ) {
            Ok(a) => {
                let (files, all) = have(a.get("statistics"));
                files > 0 && files >= all
            }
            Err(_) => false,
        }
    } else if let Some(id) = r.get("lidarrArtist").filter(|v| !v.is_null()) {
        match lidarr(
            app,
            "GET",
            &format!("/api/v1/artist/{}", text(Some(id))),
            None,
        ) {
            Ok(a) => have(a.get("statistics")).0 > 0,
            Err(_) => false,
        }
    } else {
        false
    };
    if ready {
        crate::json::set(r, "status", json!("ready"));
        crate::json::set(r, "readyAt", json!(now));
    }
    true
}

fn requests(m: &Value) -> Vec<Value> {
    arr(m.get("requests"))
}

fn save_requests(app: &App, list: Vec<Value>) -> Result<(), HttpError> {
    let mut m = cfg(app)?;
    let n = list.len();
    let kept: Vec<Value> = list.into_iter().skip(n.saturating_sub(500)).collect();
    crate::json::set(&mut m, "requests", Value::Array(kept));
    save(app, &m)
}

/// A request as people see it (`out`).
fn out(app: &App, r: &Value) -> Result<Value, HttpError> {
    let who = {
        let s = app.store()?;
        s.person(&text(r.get("person")))?
            .map(|p| p.name)
            .unwrap_or_default()
    };
    Ok(json!({
        "id": r.get("id"), "kind": r.get("kind"), "title": r.get("title"), "artist": r.get("artist"), "album": r.get("album"),
        "status": r.get("status"), "message": r.get("message"), "at": text(r.get("at")), "who": who,
        "readyAt": r.get("readyAt").cloned().unwrap_or(Value::Null),
    }))
}

/// `POST /api/v1/music/requests`.
pub fn request(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    app.per_person(&person, "music-request", 30, 3_600_000)?;
    let m = cfg(&app)?;
    let Some(l) = m.get("lidarr").filter(|v| crate::web::truthy(v)) else {
        return Err(HttpError::new(
            409,
            "lidarr",
            "Requests aren't set up: an admin connects Lidarr on the server's Music tab.",
        ));
    };
    let b = &c.body;
    let kind = b
        .get("kind")
        .and_then(Value::as_str)
        .filter(|k| ["song", "album", "artist"].contains(k))
        .unwrap_or("song");
    let r = json!({
        "id": format!("req_{}", b64u(&plenty_crypto::keys::random_bytes(6))), "person": person, "kind": kind,
        "title": cut(b.get("title"), 200), "artist": cut(b.get("artist"), 200), "album": cut(b.get("album"), 200),
        "at": app.clock.now(), "status": "waiting", "message": "",
    });
    let (rt, ra, ral) = (
        text(r.get("title")),
        text(r.get("artist")),
        text(r.get("album")),
    );
    if ra.is_empty() || (rt.is_empty() && ral.is_empty()) {
        return Err(HttpError::new(
            400,
            "request",
            "Say what to request: a title and an artist.",
        ));
    }
    if kind == "artist" && !l.get("wholeArtist").is_some_and(crate::web::truthy) {
        return Err(HttpError::new(
            403,
            "whole-artist",
            "Whole-artist requests are turned off on this server.",
        ));
    }
    let list = requests(&m);
    let dup = list.iter().find(|x| {
        text(x.get("kind")) == kind
            && norm(&text(x.get("title"))) == norm(&rt)
            && norm(&text(x.get("artist"))) == norm(&ra)
            && !matches!(
                x.get("status").and_then(Value::as_str),
                Some("failed" | "refused")
            )
    });
    let admin = app.store()?.person(&person)?.is_some_and(|p| p.admin);
    if let Some(d) = dup {
        let mut o = out(&app, d)?;
        // someone else's request: not who asked for it (0.20.0)
        if text(d.get("person")) != person && !admin {
            crate::json::set(&mut o, "id", Value::Null);
            crate::json::set(&mut o, "who", json!(""));
        }
        crate::json::set(&mut o, "message", json!("Already requested"));
        return Ok(Answer::Json(o));
    }
    if l.get("approval").is_some_and(crate::web::truthy) && !admin {
        let mut all = list;
        all.push(r.clone());
        save_requests(&app, all)?;
        crate::log::line("plenty-connect: a music request is waiting for an admin to approve it");
        let mut o = out(&app, &r)?;
        crate::json::set(
            &mut o,
            "message",
            json!("Sent: an admin approves requests first"),
        );
        return Ok(Answer::Json(o));
    }
    run(&app, r).map(Answer::Json).map_err(|(e, _)| e)
}

/// Fulfils a request and keeps how it went (`run`). On a failure: the refusal and the request as it was left.
#[allow(clippy::result_large_err)]
fn run(app: &App, mut r: Value) -> Result<Value, (HttpError, Value)> {
    match fulfil(app, &r) {
        Ok((msg, ids)) => {
            crate::json::set(&mut r, "message", json!(msg));
            crate::json::set(&mut r, "status", json!("sent"));
            if let Some(o) = ids.as_object() {
                for (k, v) in o {
                    crate::json::set(&mut r, k, v.clone());
                }
            }
        }
        Err(f) => {
            crate::json::set(&mut r, "status", json!("failed"));
            crate::json::set(&mut r, "message", json!(f.e.message));
            if let Some(d) = f.detail {
                crate::json::set(&mut r, "detail", json!(d));
            }
        }
    }
    let id = text(r.get("id"));
    let m = cfg(app).map_err(|e| (e, r.clone()))?;
    let mut list: Vec<Value> = requests(&m)
        .into_iter()
        .filter(|x| text(x.get("id")) != id)
        .collect();
    list.push(r.clone());
    save_requests(app, list).map_err(|e| (e, r.clone()))?;
    if r.get("status").and_then(Value::as_str) == Some("failed") {
        return Err((HttpError::new(502, "request", text(r.get("message"))), r));
    }
    out(app, &r).map_err(|e| (e, r.clone()))
}

/// `POST /api/v1/web/music/requests/:id/(approve|refuse)`.
pub fn decide(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let id = c.m.first().cloned().unwrap_or_default();
    let approve = c.m.get(1).map(String::as_str) == Some("approve");
    let m = cfg(&app)?;
    let list = requests(&m);
    let Some(mut r) = list.iter().find(|x| text(x.get("id")) == id).cloned() else {
        return Err(HttpError::new(
            404,
            "request",
            "That request isn't there any more.",
        ));
    };
    if !approve {
        crate::json::set(&mut r, "status", json!("refused"));
        save_requests(
            &app,
            list.into_iter()
                .map(|x| {
                    if text(x.get("id")) == id {
                        r.clone()
                    } else {
                        x
                    }
                })
                .collect(),
        )?;
        return Ok(Answer::Json(out(&app, &r)?));
    }
    match run(&app, r) {
        Ok(v) => Ok(Answer::Json(v)),
        Err((e, left)) => {
            let mut o = out(&app, &left)?;
            crate::json::set(&mut o, "error", json!(e.message));
            Ok(Answer::Json(o))
        }
    }
}

/// `GET /api/v1/music/requests`: this person's, newest first.
pub fn my_requests(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    // 0.31.0: sent requests that Lidarr now has become ready
    let now = app.clock.now();
    let mut all = requests(&cfg(&app)?);
    let mut changed = false;
    for r in all.iter_mut().filter(|r| text(r.get("person")) == person) {
        changed |= check_ready(&app, r, now);
    }
    if changed {
        save_requests(&app, all.clone())?;
    }
    let mine: Vec<Value> = all
        .into_iter()
        .filter(|r| text(r.get("person")) == person)
        .rev()
        .take(100)
        .collect();
    let out_list = mine
        .iter()
        .map(|r| out(&app, r))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Answer::Json(json!({ "requests": out_list })))
}

// ------------------------------------------------------------ links (Odesli, cached a week)

/// `POST /api/v1/music/links` `{ appleMusic | spotify }`.
pub fn links(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    app.per_person(&person, "music-links", 20, 60_000)?;
    let m = cfg(&app)?;
    let key = secret(
        &app,
        m.get("odesli").and_then(|o| o.get("key")),
        "odesli-key",
    )?;
    let seed = c
        .body
        .get("appleMusic")
        .filter(|v| crate::web::truthy(v))
        .or_else(|| c.body.get("spotify").filter(|v| crate::web::truthy(v)));
    let Some(seed) = seed.map(|v| js_string(Some(v))) else {
        return Ok(Answer::Json(json!({ "links": {} })));
    };
    let now = app.clock.now();
    if let Some(hit) = app
        .music
        .lock()
        .map_err(|_| server_error())?
        .cache
        .get(&seed)
    {
        if now - hit.get("at").and_then(Value::as_i64).unwrap_or(0) < 7 * 86_400_000 {
            return Ok(Answer::Json(json!({ "links": hit.get("links") })));
        }
    }
    let country = m
        .get("country")
        .filter(|v| !v.is_null())
        .map_or_else(|| "AU".to_string(), |v| text(Some(v)));
    let enc = crate::web::uri_component;
    let k = key.map(|k| format!("&key={}", enc(&k))).unwrap_or_default();
    let r = get(
        &app,
        "GET",
        &format!(
            "https://api.song.link/v1-alpha.1/links?url={}&userCountry={}{k}",
            enc(&seed),
            enc(&country)
        ),
        &[],
        None,
    )?;
    let mut found = Map::new();
    if let Some(Value::Object(by)) = r.j().get("linksByPlatform") {
        for (p, v) in by {
            if let Some(u) = v.get("url").filter(|u| crate::web::truthy(u)) {
                found.insert(p.clone(), u.clone());
            }
        }
    }
    let mut mem = app.music.lock().map_err(|_| server_error())?;
    if mem.cache.len() > 2000 {
        if let Some(first) = mem.cache.keys().next().cloned() {
            mem.cache.shift_remove(&first);
        }
    }
    mem.cache
        .insert(seed, json!({ "at": now, "links": found.clone() }));
    Ok(Answer::Json(json!({ "links": found })))
}

// ------------------------------------------------------------ finds

/// `\S+` in JavaScript's sense of space.
fn no_space(s: &str) -> bool {
    !s.is_empty() && !s.chars().any(crate::jsstr::js_space)
}

/// `POST /api/v1/music/finds`.
pub fn add_find(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    app.per_person(&person, "music-finds", 120, 60_000)?;
    let f = c.body.clone();
    let mut m = cfg(&app)?;
    let finds = m
        .get("finds")
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));
    let list = arr(finds.get(&person));
    let cover = js_trim(&text(f.get("cover"))).to_string();
    let lower = cover.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"));
    let cover_ok = rest.is_some_and(no_space) && crate::jsstr::js_len(&cover) <= 500;
    let at = f.get("at").map_or(f64::NAN, crate::jsstr::js_number);
    let item = crate::json::js_numbers(json!({
        "title": cut(f.get("title"), 200), "artist": cut(f.get("artist"), 200), "album": cut(f.get("album"), 200), "year": cut(f.get("year"), 10),
        "isrc": cut(f.get("isrc"), 20), "at": if at.is_nan() || at == 0.0 { json!(app.clock.now()) } else { json!(at) }, "by": cut(f.get("by"), 20),
        "cover": if cover_ok { cover } else { String::new() },
    }));
    if text(item.get("title")).is_empty() {
        return Err(HttpError::new(400, "find", "A find needs a title."));
    }
    let item_at = item.get("at").map_or(0.0, crate::jsstr::js_number);
    let mut next = vec![item.clone()];
    next.extend(list.into_iter().filter(|x| {
        let xa = x.get("at").map_or(f64::NAN, crate::jsstr::js_number);
        !(x.get("title") == item.get("title")
            && x.get("artist") == item.get("artist")
            && (xa - item_at).abs() < 600_000.0)
    }));
    next.truncate(500);
    let mut finds = finds;
    crate::json::set(&mut finds, &person, Value::Array(next));
    crate::json::set(&mut m, "finds", finds);
    save(&app, &m)?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `GET /api/v1/music/finds`: this person's song finds, newest first.
pub fn my_finds(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    let m = cfg(&app)?;
    let list: Vec<Value> = arr(m.get("finds").and_then(|f| f.get(&person)))
        .iter()
        .map(|f| json!({ "title": f.get("title"), "artist": f.get("artist"), "album": f.get("album"), "year": f.get("year"), "isrc": f.get("isrc"), "at": f.get("at"), "by": f.get("by"), "cover": f.get("cover").filter(|v| !v.is_null()).cloned().unwrap_or(json!("")) }))
        .collect();
    Ok(Answer::Json(json!({ "finds": list })))
}

/// `POST /api/v1/music/finds/remove` `{ finds: [{ at, title }] }`.
pub fn remove_finds(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    let Some(Value::Array(asked)) = c.body.get("finds") else {
        return Err(HttpError::new(
            400,
            "finds",
            "Send { finds: [{ at, title }] }.",
        ));
    };
    let asked: Vec<Value> = asked.iter().take(500).cloned().collect();
    let mut m = cfg(&app)?;
    let mine = arr(m.get("finds").and_then(|f| f.get(&person)));
    let gone = |x: &Value| {
        asked.iter().any(|r| {
            #[allow(clippy::float_cmp)]
            let same_at = r.get("at").map_or(f64::NAN, crate::jsstr::js_number)
                == x.get("at").map_or(f64::NAN, crate::jsstr::js_number);
            same_at && text(r.get("title")) == text(x.get("title"))
        })
    };
    let left: Vec<Value> = mine.iter().filter(|x| !gone(x)).cloned().collect();
    let removed = mine.len() - left.len();
    if removed > 0 {
        let mut finds = m
            .get("finds")
            .filter(|v| v.is_object())
            .cloned()
            .unwrap_or_else(|| json!({}));
        crate::json::set(&mut finds, &person, Value::Array(left));
        crate::json::set(&mut m, "finds", finds);
        save(&app, &m)?;
    }
    Ok(Answer::Json(json!({ "ok": true, "removed": removed })))
}

/// A person's finds, requests, music-server user and what they were playing go with them (`forgetPerson`).
pub fn forget_person(s: &crate::store::Store, person: &str) -> Result<(), HttpError> {
    let mut h = s.house()?.unwrap_or_else(|| json!({}));
    let mut m = h
        .get("music")
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));
    let mut changed = false;
    if let Some(Value::Array(p)) = m
        .get_mut("ma")
        .and_then(|x| x.get_mut("access"))
        .and_then(|a| a.get_mut("people"))
    {
        if p.iter().any(|x| x.as_str() == Some(person)) {
            p.retain(|x| x.as_str() != Some(person));
            changed = true;
        }
    }
    if let Some(Value::Object(f)) = m.get_mut("finds") {
        if f.get(person).is_some_and(crate::web::truthy) {
            f.shift_remove(person);
            changed = true;
        }
    }
    let reqs = arr(m.get("requests"));
    let left: Vec<Value> = reqs
        .iter()
        .filter(|r| text(r.get("person")) != person)
        .cloned()
        .collect();
    if left.len() != reqs.len() {
        crate::json::set(&mut m, "requests", Value::Array(left));
        changed = true;
    }
    if let Some(Value::Array(servers)) = m.get_mut("servers") {
        for x in servers {
            if let Some(Value::Object(l)) = x.get_mut("links") {
                if l.shift_remove(person).is_some() {
                    changed = true;
                }
            }
        }
    }
    if changed {
        crate::json::set(&mut h, "music", m);
        s.meta_set("house", &h)?;
    }
    s.db.execute("DELETE FROM nowplaying WHERE person = ?", params![person])?;
    Ok(())
}

// ------------------------------------------------------------ the household's Jellyfin or Emby (0.20.0)

fn servers(m: &Value) -> Vec<Value> {
    arr(m.get("servers"))
}

fn brand(x: &Value) -> &'static str {
    if x.get("kind").and_then(Value::as_str) == Some("emby") {
        "Emby"
    } else {
        "Jellyfin"
    }
}

fn jf_key(app: &App, x: &Value) -> Result<Option<String>, HttpError> {
    secret(app, x.get("key"), &format!("jf-key/{}", text(x.get("id"))))
}

fn jf(
    app: &App,
    x: &Value,
    method: &str,
    path: &str,
    key: Option<String>,
) -> Result<Got, HttpError> {
    let key = match key {
        Some(k) => k,
        None => jf_key(app, x)?.unwrap_or_default(),
    };
    get(
        app,
        method,
        &format!("{}{path}", text(x.get("url"))),
        &[("x-emby-token", key)],
        None,
    )
}

fn users_of(app: &App, x: &Value, key: Option<String>) -> Result<Vec<Value>, HttpError> {
    let r = jf(app, x, "GET", "/Users", key)?;
    if r.status == 401 || r.status == 403 {
        return Err(HttpError::new(
            400,
            "key",
            format!("{} didn't accept that API key.", brand(x)),
        ));
    }
    let Some(Value::Array(list)) = r.json.as_ref().filter(|_| r.ok()) else {
        return Err(HttpError::new(
            502,
            "music-server",
            format!(
                "{} answered {} when asked for its users.",
                brand(x),
                r.status
            ),
        ));
    };
    Ok(list
        .iter()
        .filter(|u| u.get("Id").is_some_and(Value::is_string))
        .map(|u| json!({ "id": cut(u.get("Id"), 64), "name": cut(u.get("Name"), 100) }))
        .collect())
}

fn quick_connect_on(app: &App, x: &Value) -> Result<bool, HttpError> {
    if x.get("kind").and_then(Value::as_str) != Some("jellyfin") {
        return Ok(false);
    }
    let r = jf(app, x, "GET", "/QuickConnect/Enabled", None)?;
    Ok(r.ok() && (r.json == Some(Value::Bool(true)) || js_trim(&r.text) == "true"))
}

/// `cleanServer`: kind, name, address at home and away.
fn clean_server(body: &Value, old: Option<&Value>) -> Result<Map<String, Value>, HttpError> {
    let kind = match body.get("kind").filter(|v| !v.is_null()) {
        Some(k) => js_string(Some(k)),
        None => old
            .and_then(|o| o.get("kind"))
            .filter(|v| !v.is_null())
            .map_or_else(|| "jellyfin".into(), |v| text(Some(v))),
    };
    if kind != "jellyfin" && kind != "emby" {
        return Err(HttpError::new(400, "kind", "Pick Jellyfin or Emby."));
    }
    let b = if kind == "emby" { "Emby" } else { "Jellyfin" };
    let raw = body
        .get("name")
        .filter(|v| !v.is_null())
        .or_else(|| old.and_then(|o| o.get("name")).filter(|v| !v.is_null()));
    let name = js_slice(&crate::jsstr::collapse(&text(raw)), 60);
    let name = if name.is_empty() { b.to_string() } else { name };
    let url = match body.get("url").filter(|v| !v.is_null()) {
        Some(u) => Some(clean_url(Some(u), b)?),
        None => old
            .and_then(|o| o.get("url"))
            .and_then(Value::as_str)
            .map(str::to_string),
    };
    let Some(url) = url.filter(|u| !u.is_empty()) else {
        return Err(HttpError::new(
            400,
            "url",
            format!("Use {b}'s address at home, like http://192.168.1.10:8096."),
        ));
    };
    let mut away = old
        .and_then(|o| o.get("awayUrl"))
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(Value::Null);
    if let Some(a) = body.get("awayUrl").filter(|v| !v.is_null()) {
        let a = js_trim(&js_string(Some(a))).to_string();
        away = if a.is_empty() {
            Value::Null
        } else {
            json!(clean_url(Some(&json!(a)), "the server away from home")?)
        };
        if away.as_str().is_some_and(|u| !u.starts_with("https://")) {
            return Err(HttpError::new(
                400,
                "awayUrl",
                "Away from home needs an https:// address.",
            ));
        }
    }
    let mut m = Map::new();
    m.insert("kind".into(), json!(kind));
    m.insert("name".into(), json!(name));
    m.insert("url".into(), json!(url));
    m.insert("awayUrl".into(), away);
    Ok(m)
}

/// `PUT /api/v1/web/music/servers`: add or change a music server, its key checked first and kept sealed.
pub fn put_server(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let body = c.body.clone();
    let mut m = cfg(&app)?;
    let list = servers(&m);
    let want_id = body
        .get("id")
        .filter(|v| crate::web::truthy(v))
        .map(|v| js_string(Some(v)));
    let old = want_id
        .as_ref()
        .and_then(|id| list.iter().find(|x| text(x.get("id")) == *id))
        .cloned();
    if want_id.is_some() && old.is_none() {
        return Err(HttpError::new(
            404,
            "not-found",
            "That music server isn't set up here.",
        ));
    }
    if old.is_none() && list.len() >= 5 {
        return Err(HttpError::new(
            409,
            "too-many",
            "Five music servers is the most.",
        ));
    }
    let cs = clean_server(&body, old.as_ref())?;
    let probe_v = Value::Object(cs.clone());
    let b = brand(&probe_v);
    let k_in = js_trim(&text(body.get("key"))).to_string();
    let key = if k_in.is_empty() {
        match &old {
            Some(o) if o.get("url") == cs.get("url") => jf_key(&app, o)?,
            _ => None,
        }
    } else {
        Some(k_in)
    };
    let Some(key) = key.filter(|k| !k.is_empty()) else {
        return Err(HttpError::new(
            400,
            "key",
            format!(
                "Paste an API key ({}).",
                if b == "Emby" {
                    "Emby: Settings › API Keys"
                } else {
                    "Jellyfin: Dashboard › API Keys"
                }
            ),
        ));
    };
    let id = old.as_ref().map_or_else(
        || format!("jf_{}", b64u(&plenty_crypto::keys::random_bytes(6))),
        |o| text(o.get("id")),
    );
    let mut probe = cs.clone();
    probe.insert("id".into(), json!(id));
    let probe = Value::Object(probe);
    let info = get(
        &app,
        "GET",
        &format!("{}/System/Info", text(cs.get("url"))),
        &[("x-emby-token", key.clone())],
        None,
    )?;
    if info.status == 401 || info.status == 403 {
        return Err(HttpError::new(
            400,
            "key",
            format!("{b} didn't accept that API key."),
        ));
    }
    if !info.ok() {
        return Err(HttpError::new(
            502,
            "music-server",
            format!(
                "That address answered {}. Is it {b}'s address?",
                info.status
            ),
        ));
    }
    let users = users_of(&app, &probe, Some(key.clone()))?;
    let mut next = probe.clone();
    crate::json::set(
        &mut next,
        "key",
        json!(seal_it(&app, &key, &format!("jf-key/{id}"))?),
    );
    crate::json::set(
        &mut next,
        "version",
        json!(cut(info.j().get("Version"), 30)),
    );
    crate::json::set(
        &mut next,
        "selfPick",
        old.as_ref()
            .and_then(|o| o.get("selfPick"))
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or(json!(true)),
    );
    crate::json::set(
        &mut next,
        "links",
        old.as_ref()
            .and_then(|o| o.get("links"))
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or_else(|| json!({})),
    );
    // nobody linked yet: people whose names match a user there are linked to start with
    if old.is_none() {
        let people = app.store()?.people()?;
        let mut taken: Vec<String> = Vec::new();
        for p in people.into_iter().filter(|p| p.gone.is_none_or(|g| g == 0)) {
            let pn = js_trim(&p.name).to_lowercase();
            if let Some(u) = users.iter().find(|u| {
                js_trim(&text(u.get("name"))).to_lowercase() == pn
                    && !taken.contains(&text(u.get("id")))
            }) {
                taken.push(text(u.get("id")));
                if let Some(Value::Object(l)) = next.get_mut("links") {
                    l.insert(p.id.clone(), u.clone());
                }
            }
        }
    }
    let m2 = cfg(&app)?;
    let list = servers(&m2);
    let all: Vec<Value> = if old.is_some() {
        list.into_iter()
            .map(|x| {
                if text(x.get("id")) == id {
                    next.clone()
                } else {
                    x
                }
            })
            .collect()
    } else {
        list.into_iter().chain(std::iter::once(next)).collect()
    };
    m = m2;
    crate::json::set(&mut m, "servers", Value::Array(all));
    save(&app, &m)?;
    let by = c.me.as_ref().map(|x| x.id.clone());
    app.store()?
        .note("music-server", &json!({ "id": id, "by": by }))?;
    status_answer(&app)
}

/// `PATCH /api/v1/web/music/servers/:id`: who's who, whether people may pick themselves, the name or the address away.
pub fn patch_server(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let id = c.m.first().cloned().unwrap_or_default();
    let body = c.body.clone();
    let mut m = cfg(&app)?;
    let mut list = servers(&m);
    let Some(i) = list.iter().position(|y| text(y.get("id")) == id) else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That music server isn't set up here.",
        ));
    };
    let mut x = list.get(i).cloned().unwrap_or(Value::Null);
    if let Some(sp) = body.get("selfPick").filter(|v| !v.is_null()) {
        crate::json::set(&mut x, "selfPick", json!(crate::web::truthy(sp)));
    }
    if body.get("name").is_some_and(|v| !v.is_null())
        || body.get("awayUrl").is_some_and(|v| !v.is_null())
    {
        let mut asked = Map::new();
        for k in ["name", "awayUrl"] {
            if let Some(v) = body.get(k) {
                asked.insert(k.into(), v.clone());
            }
        }
        for (k, v) in clean_server(&Value::Object(asked), Some(&x))? {
            crate::json::set(&mut x, &k, v);
        }
    }
    if let Some(links) = body.get("links").filter(|v| v.is_object() || v.is_array()) {
        let users = users_of(&app, &x, None)?;
        if !x.get("links").is_some_and(|v| !v.is_null()) {
            crate::json::set(&mut x, "links", json!({}));
        }
        let entries: Vec<(String, Value)> = match links {
            Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            Value::Array(a) => a
                .iter()
                .enumerate()
                .map(|(i, v)| (i.to_string(), v.clone()))
                .collect(),
            _ => Vec::new(),
        };
        for (person, uid) in entries {
            if app.store()?.person(&person)?.is_none() {
                return Err(HttpError::new(
                    400,
                    "person",
                    "One of those people isn't on this server any more.",
                ));
            }
            let Some(Value::Object(l)) = x.get_mut("links") else {
                continue;
            };
            if uid.is_null() || uid == json!("") {
                l.shift_remove(&person);
                continue;
            }
            let want = js_string(Some(&uid));
            let Some(u) = users.iter().find(|y| text(y.get("id")) == want) else {
                return Err(HttpError::new(
                    400,
                    "user",
                    "That user isn't on the music server any more.",
                ));
            };
            let others: Vec<String> = l
                .iter()
                .filter(|(p, v)| text(v.get("id")) == text(u.get("id")) && **p != person)
                .map(|(p, _)| p.clone())
                .collect();
            for p in others {
                l.shift_remove(&p);
            }
            l.insert(person, u.clone());
        }
    }
    if let Some(slot) = list.get_mut(i) {
        *slot = x;
    }
    crate::json::set(&mut m, "servers", Value::Array(list));
    save(&app, &m)?;
    status_answer(&app)
}

/// `DELETE /api/v1/web/music/servers/:id`.
pub fn remove_server(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let id = c.m.first().cloned().unwrap_or_default();
    let mut m = cfg(&app)?;
    let list = servers(&m);
    if !list.iter().any(|x| text(x.get("id")) == id) {
        return Err(HttpError::new(
            404,
            "not-found",
            "That music server isn't set up here.",
        ));
    }
    crate::json::set(
        &mut m,
        "servers",
        Value::Array(
            list.into_iter()
                .filter(|x| text(x.get("id")) != id)
                .collect(),
        ),
    );
    save(&app, &m)?;
    let by = c.me.as_ref().map(|x| x.id.clone());
    app.store()?
        .note("music-server-removed", &json!({ "id": id, "by": by }))?;
    status_answer(&app)
}

fn servers_status(app: &App, m: &Value) -> Vec<Value> {
    servers(m)
        .iter()
        .map(|x| {
            let (mut users, mut qc, mut error) = (Vec::new(), false, Value::Null);
            match users_of(app, x, None).and_then(|u| quick_connect_on(app, x).map(|q| (u, q))) {
                Ok((u, q)) => {
                    users = u;
                    qc = q;
                }
                Err(e) => error = json!(e.message),
            }
            json!({
                "id": x.get("id"), "kind": x.get("kind"), "name": x.get("name"), "url": x.get("url"), "awayUrl": x.get("awayUrl").filter(|v| !v.is_null()),
                "version": x.get("version").filter(|v| !v.is_null()).cloned().unwrap_or(json!("")), "selfPick": x.get("selfPick").is_some_and(crate::web::truthy),
                "users": users, "quickConnect": qc, "links": x.get("links").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| json!({})), "error": error,
            })
        })
        .collect()
}

/// `GET /api/v1/music/accounts`: every server, who this person is there, and who's still free when picking is allowed.
pub fn accounts(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    let m = cfg(&app)?;
    let mut list = Vec::new();
    for x in servers(&m) {
        let me = x
            .get("links")
            .and_then(|l| l.get(&person))
            .filter(|v| crate::web::truthy(v))
            .cloned();
        let self_pick = x.get("selfPick").is_some_and(crate::web::truthy);
        let mut users = Vec::new();
        let mut qc = false;
        let got = (|| -> Result<(), HttpError> {
            if me.is_none() && self_pick {
                let claimed: Vec<String> = x
                    .get("links")
                    .and_then(Value::as_object)
                    .map(|l| l.values().map(|v| text(v.get("id"))).collect())
                    .unwrap_or_default();
                users = users_of(&app, &x, None)?
                    .into_iter()
                    .filter(|u| !claimed.contains(&text(u.get("id"))))
                    .collect();
            }
            qc = quick_connect_on(&app, &x)?;
            Ok(())
        })();
        let _ = got;
        list.push(json!({
            "id": x.get("id"), "kind": x.get("kind"), "name": x.get("name"), "url": x.get("url"), "awayUrl": x.get("awayUrl").filter(|v| !v.is_null()),
            "me": me, "users": users, "selfPick": self_pick, "quickConnect": qc,
        }));
    }
    Ok(Answer::Json(json!({ "accounts": list })))
}

/// `POST /api/v1/music/accounts/link` `{ account, code, userId? }`: approves a Quick Connect code for this person's user.
pub fn link(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    app.per_person(&person, "music-link", 10, 60_000)?;
    let body = c.body.clone();
    let mut m = cfg(&app)?;
    let account = text(body.get("account"));
    let mut list = servers(&m);
    let Some(i) = list.iter().position(|x| text(x.get("id")) == account) else {
        return Err(HttpError::new(
            404,
            "not-found",
            "That music server isn't set up on Plenty Connect.",
        ));
    };
    let code = js_trim(&text(body.get("code"))).to_string();
    if !(4..=20).contains(&code.len()) || !code.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(HttpError::new(
            400,
            "code",
            "That Quick Connect code doesn't look right.",
        ));
    }
    let mut live = list.get(i).cloned().unwrap_or(Value::Null);
    if live.get("kind").and_then(Value::as_str) != Some("jellyfin") {
        return Err(HttpError::new(
            409,
            "no-quick-connect",
            "Emby has no Quick Connect: sign in with your password once.",
        ));
    }
    let mut me = live
        .get("links")
        .and_then(|l| l.get(&person))
        .filter(|v| crate::web::truthy(v))
        .cloned();
    if me.is_none() {
        if !live.get("selfPick").is_some_and(crate::web::truthy) {
            return Err(HttpError::new(403, "not-linked", "An admin hasn't said who you are on this music server yet. Ask them to, on the server's Music tab."));
        }
        let want = text(body.get("userId"));
        if want.is_empty() {
            return Err(HttpError::new(400, "userId", "Pick who you are first."));
        }
        let users = users_of(&app, &live, None)?;
        let Some(u) = users.into_iter().find(|y| text(y.get("id")) == want) else {
            return Err(HttpError::new(
                404,
                "userId",
                "That user isn't on the music server.",
            ));
        };
        if live
            .get("links")
            .and_then(Value::as_object)
            .is_some_and(|l| l.values().any(|v| text(v.get("id")) == text(u.get("id"))))
        {
            return Err(HttpError::new(
                403,
                "taken",
                "Someone else here is already that user. Ask an admin if that's wrong.",
            ));
        }
        let mut links = live
            .get("links")
            .filter(|v| v.is_object())
            .cloned()
            .unwrap_or_else(|| json!({}));
        crate::json::set(&mut links, &person, u.clone());
        crate::json::set(&mut live, "links", links);
        if let Some(slot) = list.get_mut(i) {
            *slot = live.clone();
        }
        crate::json::set(&mut m, "servers", Value::Array(list));
        save(&app, &m)?;
        me = Some(u);
        app.store()?.note(
            "music-user-picked",
            &json!({ "person": person, "server": account }),
        )?;
    }
    if !quick_connect_on(&app, &live).unwrap_or(false) {
        return Err(HttpError::new(403, "quick-connect-off", "Quick Connect is off on Jellyfin. An admin can turn it on (Dashboard › General), or sign in with your password."));
    }
    let me = me.unwrap_or(Value::Null);
    let enc = crate::web::uri_component;
    let r = jf(
        &app,
        &live,
        "POST",
        &format!(
            "/QuickConnect/Authorize?code={}&userId={}",
            enc(&code),
            enc(&text(me.get("id")))
        ),
        None,
    );
    let status = r.as_ref().map_or(0, |g| g.status);
    if !r.as_ref().is_ok_and(Got::ok) {
        crate::log::line(&format!(
            "plenty-connect: Jellyfin didn't approve a Quick Connect code ({status})"
        ));
        return Err(HttpError::new(409, "quick-connect-failed", "Jellyfin didn't let Plenty Connect approve that code for you. Sign in with your password instead (it's filled in for you)."));
    }
    Ok(Answer::Json(json!({ "ok": true, "user": me })))
}

// ------------------------------------------------------------ carry on elsewhere (now playing)

/// `parseInt(v, 10)`.
fn parse_int(v: Option<&Value>) -> f64 {
    let t = match v {
        None => return f64::NAN,
        Some(x) => js_string(Some(x)),
    };
    let t = js_trim(&t);
    let (sign, rest) = match t.strip_prefix('-') {
        Some(r) => (-1.0, r),
        None => (1.0, t.strip_prefix('+').unwrap_or(t)),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        f64::NAN
    } else {
        sign * digits.parse::<f64>().unwrap_or(f64::NAN)
    }
}

/// `PUT /api/v1/music/nowplaying`: one device's queue, kept sealed per person and device.
pub fn put_now_playing(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    app.per_person(&person, "nowplaying", 60, 60_000)?;
    let b = c.body.clone();
    let device_id = text(b.get("deviceId"));
    if !(8..=64).contains(&device_id.len())
        || !device_id
            .bytes()
            .all(|x| x.is_ascii_alphanumeric() || x == b'_' || x == b'-')
    {
        return Err(HttpError::new(
            400,
            "deviceId",
            "Send the deviceId this install made (8 to 64 letters, digits, - or _).",
        ));
    }
    let Some(Value::Array(items)) = b.get("items") else {
        return Err(HttpError::new(
            400,
            "items",
            "Send the queue as items: [...].",
        ));
    };
    if items.len() > 400 {
        return Err(HttpError::new(413, "too-many", "Send at most 400 songs."));
    }
    let num = |v: Option<&Value>| -> Value {
        let n = v.map_or(f64::NAN, crate::jsstr::js_number);
        if n.is_finite() {
            json!(n)
        } else {
            Value::Null
        }
    };
    let now = app.clock.now();
    #[allow(clippy::cast_precision_loss)]
    let index = {
        let p = parse_int(b.get("index"));
        let p = if p.is_nan() || p == 0.0 { 0.0 } else { p };
        0f64.max((items.len() as f64).min(p))
    };
    let pos = num(b.get("positionMs")).as_f64().unwrap_or(0.0).max(0.0);
    let at = num(b.get("at"));
    let data = crate::json::js_numbers(json!({
        "deviceId": device_id, "device": cut(b.get("device"), 100),
        "items": items.iter().map(|it| json!({ "server": cut(it.get("server"), 300), "id": cut(it.get("id"), 200), "title": cut(it.get("title"), 300), "artist": cut(it.get("artist"), 300), "album": cut(it.get("album"), 300), "durationMs": num(it.get("durationMs")) })).collect::<Vec<_>>(),
        "index": index, "positionMs": pos, "at": if at.is_null() { json!(now) } else { at }, "from": cut(b.get("from"), 100),
    }));
    let s = app.store()?;
    let blob = atrest::seal(
        s.key(),
        crate::json::stringify(&data).as_bytes(),
        &format!("nowplaying/{person}/{device_id}"),
    )?;
    if blob.len() > 300 * 1024 {
        return Err(HttpError::new(
            413,
            "too-big",
            "That queue is too big to keep.",
        ));
    }
    s.db.execute(
        "INSERT INTO nowplaying (person, device, at, data) VALUES (?, ?, ?, ?) ON CONFLICT(person, device) DO UPDATE SET at = excluded.at, data = excluded.data",
        params![person, device_id, now, blob],
    )?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `GET /api/v1/music/nowplaying`: this person's sessions on every device, newest first, none older than 7 days.
pub fn now_playing(c: &mut Ctx) -> Result<Answer, HttpError> {
    let person = c.device()?.person.clone();
    let s = c.app.store()?;
    s.db.execute(
        "DELETE FROM nowplaying WHERE person = ? AND at < ?",
        params![person, s.clock.now() - NP_DAYS * 86_400_000],
    )?;
    let rows: Vec<(String, Vec<u8>)> = {
        let mut st =
            s.db.prepare("SELECT device, data FROM nowplaying WHERE person = ? ORDER BY at DESC")?;
        let it = st.query_map(params![person], |r| Ok((r.get(0)?, r.get(1)?)))?;
        it.collect::<rusqlite::Result<_>>()?
    };
    let sessions: Vec<Value> = rows
        .into_iter()
        .filter_map(|(d, blob)| {
            atrest::open(s.key(), &blob, &format!("nowplaying/{person}/{d}"))
                .ok()
                .and_then(|p| serde_json::from_slice::<Value>(&p).ok())
                .map(crate::json::js_numbers)
        })
        .collect();
    Ok(Answer::Json(json!({ "sessions": sessions })))
}

// ------------------------------------------------------------ Music Assistant, options, what phones and the web page see

fn ma_access(m: &Value) -> Value {
    let a = m.get("ma").and_then(|x| x.get("access"));
    json!({
        "everyone": a.and_then(|x| x.get("everyone")).filter(|v| !v.is_null()).cloned().unwrap_or(json!(true)),
        "people": a.and_then(|x| x.get("people")).filter(|v| v.is_array()).cloned().unwrap_or_else(|| json!([])),
    })
}

/// `GET /api/v1/music/config`.
pub fn phone_config(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let person = c.device()?.person.clone();
    let m = cfg(&app)?;
    let a = ma_access(&m);
    let may = a.get("everyone").is_some_and(crate::web::truthy)
        || arr(a.get("people"))
            .iter()
            .any(|p| p.as_str() == Some(person.as_str()));
    let ma = match m.get("ma").filter(|v| crate::web::truthy(v)) {
        Some(x) if may => {
            json!({ "url": x.get("url"), "token": secret(&app, x.get("token"), "ma-token")? })
        }
        _ => Value::Null,
    };
    let l = m.get("lidarr").filter(|v| crate::web::truthy(v));
    Ok(Answer::Json(json!({
        "requests": l.is_some(), "wholeArtist": l.and_then(|x| x.get("wholeArtist")).is_some_and(crate::web::truthy), "approval": l.and_then(|x| x.get("approval")).is_some_and(crate::web::truthy),
        "musicAssistant": ma, "links": true,
        "why": if l.is_some() { Value::Null } else { json!("Your Plenty Connect server doesn't have Lidarr connected yet. An admin adds it on the server's Music tab.") },
    })))
}

fn status_of(app: &App) -> Result<Value, HttpError> {
    let m = cfg(app)?;
    let lidarr_v = match m.get("lidarr").filter(|v| crate::web::truthy(v)) {
        Some(l) => json!({
            "url": l.get("url"), "version": l.get("version"), "rootFolder": l.get("rootFolder"), "qualityProfileId": l.get("qualityProfileId"),
            "metadataProfileId": l.get("metadataProfileId"), "approval": l.get("approval").is_some_and(crate::web::truthy),
            "wholeArtist": l.get("wholeArtist").is_some_and(crate::web::truthy), "choices": lidarr_choices(app, &m),
        }),
        None => Value::Null,
    };
    let ma = match m.get("ma").filter(|v| crate::web::truthy(v)) {
        Some(x) => json!({ "url": x.get("url"), "access": ma_access(&m) }),
        None => Value::Null,
    };
    let mut reqs = Vec::new();
    for r in requests(&m).iter().rev().take(200) {
        let mut o = out(app, r)?;
        if let Some(d) = r.get("detail").filter(|v| crate::web::truthy(v)) {
            crate::json::set(&mut o, "detail", d.clone());
        }
        reqs.push(o);
    }
    Ok(json!({
        "lidarr": lidarr_v, "musicAssistant": ma, "odesli": m.get("odesli").and_then(|o| o.get("key")).is_some_and(crate::web::truthy),
        "requests": reqs, "servers": servers_status(app, &m),
    }))
}

fn status_answer(app: &App) -> Result<Answer, HttpError> {
    Ok(Answer::Json(status_of(app)?))
}

/// `GET /api/v1/web/music`.
pub fn status(c: &mut Ctx) -> Result<Answer, HttpError> {
    status_answer(&c.app.clone())
}

/// `PUT /api/v1/web/music/assistant` `{ url, token }`: checked against Music Assistant, then shared.
pub fn set_music_assistant(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let b = c.body.clone();
    let u = clean_url(b.get("url"), "Music Assistant")?;
    let old = cfg(&app)?
        .get("ma")
        .filter(|v| crate::web::truthy(v))
        .cloned();
    let t_in = js_trim(&text(b.get("token"))).to_string();
    let t = if t_in.is_empty() {
        match &old {
            Some(o) if o.get("url").and_then(Value::as_str) == Some(u.as_str()) => {
                secret(&app, o.get("token"), "ma-token")?
            }
            _ => None,
        }
    } else {
        Some(t_in)
    };
    let Some(t) = t.filter(|t| !t.is_empty()) else {
        return Err(HttpError::new(
            400,
            "ma-token",
            "Paste a Music Assistant token (Music Assistant: Settings › Users › Create token).",
        ));
    };
    let r = get(
        &app,
        "POST",
        &format!("{u}/api"),
        &[("authorization", format!("Bearer {t}"))],
        Some(&json!({ "command": "players/all", "message_id": "check", "args": {} })),
    )?;
    if r.status == 401 || r.status == 403 {
        return Err(HttpError::new(
            400,
            "ma-token",
            "Music Assistant didn't accept that token.",
        ));
    }
    if !r.ok() {
        return Err(HttpError::new(
            502,
            "ma",
            format!(
                "Music Assistant answered {}. It needs version 2.7 or newer.",
                r.status
            ),
        ));
    }
    let mut m = cfg(&app)?;
    let mut ma = json!({ "url": u, "token": seal_it(&app, &t, "ma-token")? });
    if let Some(a) = old
        .as_ref()
        .and_then(|o| o.get("access"))
        .filter(|v| crate::web::truthy(v))
    {
        crate::json::set(&mut ma, "access", a.clone());
    }
    crate::json::set(&mut m, "ma", ma);
    save(&app, &m)?;
    let j = r.j();
    let res = j
        .get("result")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(j);
    Ok(Answer::Json(
        json!({ "ok": true, "players": res.as_array().map_or(0, Vec::len) }),
    ))
}

/// `PATCH /api/v1/web/music`: approval, whole artists, Lidarr's folder and profiles, the Odesli key, the country,
/// and who gets Music Assistant.
pub fn set_options(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let b = c.body.clone();
    let mut m = cfg(&app)?;
    if let Some(l) = m.get_mut("lidarr").filter(|v| crate::web::truthy(v)) {
        for k in ["approval", "wholeArtist"] {
            if let Some(v) = b.get(k).filter(|v| !v.is_null()) {
                crate::json::set(l, k, json!(crate::web::truthy(v)));
            }
        }
        for k in ["rootFolder", "qualityProfileId", "metadataProfileId"] {
            if let Some(v) = b.get(k).filter(|v| !v.is_null()) {
                crate::json::set(l, k, v.clone());
            }
        }
    }
    if let Some(k) = b.get("odesliKey").filter(|v| !v.is_null()) {
        let k = js_trim(&js_string(Some(k))).to_string();
        let v = if k.is_empty() {
            Value::Null
        } else {
            json!({ "key": seal_it(&app, &k, "odesli-key")? })
        };
        crate::json::set(&mut m, "odesli", v);
    }
    if let Some(cty) = b
        .get("country")
        .filter(|v| !v.is_null())
        .map(|v| js_string(Some(v)))
    {
        if cty.len() == 2 && cty.bytes().all(|x| x.is_ascii_uppercase()) {
            crate::json::set(&mut m, "country", json!(cty));
        }
    }
    save(&app, &m)?;
    if let Some(acc) = b.get("maAccess").filter(|v| v.is_object() || v.is_array()) {
        let mut m = cfg(&app)?;
        if !m.get("ma").is_some_and(crate::web::truthy) {
            return Err(HttpError::new(409, "ma", "Connect Music Assistant first."));
        }
        let mut a = ma_access(&m);
        if let Some(e) = acc.get("everyone").filter(|v| !v.is_null()) {
            crate::json::set(&mut a, "everyone", json!(crate::web::truthy(e)));
        }
        if let Some(Value::Array(people)) = acc.get("people") {
            let s = app.store()?;
            for id in people {
                let id = if id.is_null() {
                    "null".to_string()
                } else {
                    js_string(Some(id))
                };
                if s.person(&id)?.is_none() {
                    return Err(HttpError::new(
                        400,
                        "person",
                        "One of those people isn't on this server any more.",
                    ));
                }
            }
            let mut seen: Vec<String> = Vec::new();
            for id in people {
                let id = if id.is_null() {
                    "null".to_string()
                } else {
                    js_string(Some(id))
                };
                if !seen.contains(&id) {
                    seen.push(id);
                }
            }
            crate::json::set(&mut a, "people", json!(seen));
        }
        if let Some(ma) = m.get_mut("ma") {
            crate::json::set(ma, "access", a);
        }
        save(&app, &m)?;
    }
    status_answer(&app)
}

/// `DELETE /api/v1/web/music/(lidarr|assistant)`.
pub fn disconnect(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let what = if c.m.first().map(String::as_str) == Some("assistant") {
        "ma"
    } else {
        "lidarr"
    };
    let mut m = cfg(&app)?;
    if let Value::Object(o) = &mut m {
        o.shift_remove(what);
    }
    save(&app, &m)?;
    status_answer(&app)
}
