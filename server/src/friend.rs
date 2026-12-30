//! A copy to a friend's Plenty Connect (0.36.3, K3, feature `friend-copy`; the inbox's friend's copy design 1.1.0).
//! Two households who trust each other each keep the other's nightly backup, sealed a second time as a whole, so the
//! friend's server sees only how many pieces there are, how big, and the date: never a record, a count, an id, a
//! file's hash or a name. It sits beside the USB drive (either, both or neither) and is off until both admins pair.
//!
//! - **Pairing:** admin A makes a one-off code (30 minutes) and says how much room A gives; admin B types A's away
//!   address, the code and B's room on B's server, which asks A's server (`POST /api/v1/friend/pair`) and shows B's
//!   own one-off code; A types that, and A's server proves it to B's (`POST /api/v1/friend/confirm`). The pairing's
//!   secret is HKDF over both servers' P-256 key agreement (their box keys) and both codes, so it's only theirs.
//!   Every call between them after that carries `X-Plenty-Friend` (an HMAC of the request with that secret and a
//!   counter that only goes up, so nothing can be sent twice), over https only. Up to 3 friends.
//! - **What's sent:** the night's backup as pieces of 4 MB (`d-<date>-<n>`), the stored files (`f-<HMAC of the
//!   name>`), `keys.json` without the data key (`k-<date>`) and a manifest (`m-<date>`), each sealed with a key
//!   derived from the data key (labels bind each piece to its name). The data key is never sent.
//! - **Room:** each side gives the other 0 (the default), 10, 50, 100 or 250 GB. The receiver keeps the newest two
//!   whole copies, drops the older one when a new one needs the room, never goes under its own disk reserve, and
//!   answers `507` when it's full; the sender doesn't send a copy that won't fit, and says so.
//! - **The transfer** goes a bit at a time in the every-minute work (50 seconds at most, under the cap: 1, 5, 20 Mbit/s
//!   or none), from 3 to 7 am unless an admin lets it run all day or taps Send now. The sender asks which pieces the
//!   friend has first, so a dropped night carries on. Once a month it takes 3 pieces back and opens them.
//! - **Restore:** the friend's admin taps Hand back a copy (a one-off code, 24 hours); a new server's set-up takes
//!   the friend's address, that code, its own setup code and the data key (`POST /api/v1/setup/from-friend`), fetches
//!   the newest copy, opens every piece, and puts it back whole at the next start, keys included.
//! - **A silent sender's copy is kept** until the receiver's admin chooses: Needs you says so after 14 days, and again
//!   every month (Keep, or Delete their copy). Unpairing, from either side, deletes what each holds for the other.

use crate::api::{Answer, Ctx, Request};
use crate::app::App;
use crate::dav::{Asked, Reply};
use crate::error::HttpError;
use crate::store::Store;
use hmac::{Hmac, Mac};
use plenty_crypto::atrest;
use plenty_crypto::encoding::{b64u, same, sha256, unb64u};
use plenty_crypto::keys::{self, Key};
use serde_json::{json, Map, Value};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

type HmacSha256 = Hmac<sha2::Sha256>;

const KEY: &str = "friends";
const CODES: &str = "friend-codes";
const SETTINGS: &str = "friend-settings";
const TELL: &str = "friend-tell";
const RESTORE: &str = "friend-restore";
/// The file a finished restore leaves for the next start.
pub const RESTORE_FILE: &str = "friend-restore.json";
const STAGING: &str = "friend-restore";
const PIECE: u64 = 4 * 1024 * 1024;
/// What each side may give, in GB.
pub const ROOMS: [i64; 5] = [0, 10, 50, 100, 250];
/// The bandwidth caps, in Mbit/s (0: none).
pub const CAPS: [i64; 4] = [1, 5, 20, 0];
const GB: i64 = 1_000_000_000;
const MOST: usize = 3;
const CODE_FOR: i64 = 30 * 60_000;
const DAY: i64 = 86_400_000;
const SILENT: i64 = 14 * DAY;
const AGAIN: i64 = 30 * DAY;
const CHECK_EVERY: i64 = 30 * DAY;
const HELLO_EVERY: i64 = 12 * 3_600_000;
const TRIES: i64 = 5;
const TICK_FOR: Duration = Duration::from_secs(50);
const TIMEOUT: Duration = Duration::from_secs(60);
const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

const NO_ADDRESS: &str = "Set this server's away address first (it has to start with https://): Server settings › Away from home.";
const BAD_ROOM: &str = "Choose the room you give: 0, 10, 50, 100 or 250 GB.";
const BAD_CODE: &str =
    "That code didn't work. Check it, or ask for a new one (each works once, for 30 minutes).";
const TOO_MANY: &str = "This server already keeps copies with 3 friends. Unpair one first.";
const UNREACHABLE: &str = "Couldn't reach your friend's server. Check the address (it starts with https://) and that it's on.";
const NO_FRIEND: &str = "There's no friend like that.";

// ---------------------------------------------------------------- small helpers

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

fn int(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}

fn friends(s: &Store) -> Result<Vec<Value>, rusqlite::Error> {
    Ok(s.meta_get(KEY)?
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default())
}

fn save(s: &Store, all: Vec<Value>) -> Result<(), rusqlite::Error> {
    s.meta_set(KEY, &Value::Array(all))
}

fn settings(s: &Store) -> Result<Value, rusqlite::Error> {
    Ok(s.meta_get(SETTINGS)?.unwrap_or_else(|| json!({})))
}

fn cap_of(st: &Value) -> i64 {
    st.get("cap").and_then(Value::as_i64).unwrap_or(5)
}

fn house_name(s: &Store) -> Result<String, rusqlite::Error> {
    Ok(s.house()?
        .and_then(|h| h.get("name").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| "Home".into()))
}

/// This server's away address, when it's https.
fn away(s: &Store) -> Result<Option<String>, rusqlite::Error> {
    let h = s.house()?;
    let a = crate::web::addresses(h.as_ref());
    Ok(a.get("away")
        .and_then(Value::as_str)
        .filter(|x| x.starts_with("https://"))
        .map(|x| x.trim_end_matches('/').to_string()))
}

fn tidy(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_uppercase()
}

fn new_code() -> String {
    let mut out = String::new();
    for (i, b) in keys::random_bytes(12).into_iter().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push('-');
        }
        if let Some(c) = ALPHABET.get(usize::from(b & 31)) {
            out.push(char::from(*c));
        }
    }
    out
}

fn hash(code: &str) -> String {
    b64u(&sha256(tidy(code).as_bytes()))
}

fn mac(key: &[u8], msg: &[u8]) -> Vec<u8> {
    match <HmacSha256 as Mac>::new_from_slice(key) {
        Ok(mut m) => {
            m.update(msg);
            m.finalize().into_bytes().to_vec()
        }
        Err(_) => Vec::new(),
    }
}

/// The pairing's secret: the two servers' key agreement, and both codes.
fn pair_secret(s: &Store, their_spki: &str, code_a: &str, code_b: &str) -> Option<Vec<u8>> {
    let spki = unb64u(their_spki).ok()?;
    let theirs = keys::public_from_spki(&spki).ok()?;
    let shared = keys::ecdh(&s.box_key.secret, &theirs);
    let salt = format!("{}|{}", tidy(code_a), tidy(code_b));
    let k = keys::hkdf32(shared.as_slice(), salt.as_bytes(), b"plenty-friend-pair/v1");
    Some(k.bytes().to_vec())
}

/// The key every piece is sealed with, from the data key.
fn outer(data_key: &Key) -> Key {
    keys::hkdf32(data_key.bytes(), b"plenty-friend-copy", b"v1/seal")
}

/// The key a stored file's new name is made with.
fn namer(data_key: &Key) -> Key {
    keys::hkdf32(data_key.bytes(), b"plenty-friend-copy", b"v1/names")
}

fn label(name: &str) -> String {
    format!("friend/{name}")
}

fn is_name(n: &str) -> bool {
    (1..=80).contains(&n.len())
        && n.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_room(gb: i64) -> bool {
    ROOMS.contains(&gb)
}

fn room_of(v: &Value) -> Result<i64, HttpError> {
    match v.get("give").and_then(Value::as_i64) {
        Some(g) if is_room(g) => Ok(g),
        _ => Err(HttpError::new(400, "give", BAD_ROOM)),
    }
}

// ---------------------------------------------------------------- wrong codes from one address

fn tries() -> &'static Mutex<HashMap<String, (u32, i64)>> {
    static T: OnceLock<Mutex<HashMap<String, (u32, i64)>>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(HashMap::new()))
}

fn slowed(ip: &str, now: i64) -> bool {
    let Ok(mut t) = tries().lock() else {
        return false;
    };
    t.retain(|_, (_, since)| (now - *since).abs() < 10 * 60_000);
    t.get(ip).is_some_and(|(n, _)| *n >= 20)
}

fn wrong(ip: &str, now: i64) {
    if let Ok(mut t) = tries().lock() {
        t.entry(ip.to_string()).or_insert((0, now)).0 += 1;
    }
}

// ---------------------------------------------------------------- the receiver's folder

fn folder(s: &Store, id: &str) -> PathBuf {
    s.dir.join("friends").join(id)
}

fn sizes(dir: &Path) -> HashMap<String, u64> {
    std::fs::read_dir(dir)
        .map(|it| {
            it.flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().into_owned();
                    let len = e.metadata().ok()?.len();
                    is_name(&n).then_some((n, len))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn held(f: &Value) -> Vec<Value> {
    f.get("held")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn names_of(copy: &Value) -> BTreeSet<String> {
    copy.get("names")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Deletes the pieces no kept copy needs (pieces of a copy still arriving go too).
fn tidy_folder(dir: &Path, kept: &[Value]) {
    let listed: BTreeSet<String> = kept.iter().flat_map(names_of).collect();
    for name in sizes(dir).keys() {
        if !listed.contains(name) {
            let _ = std::fs::remove_file(dir.join(name));
        }
    }
}

/// Deletes a copy given up for the room, keeping what the copies still kept and the one arriving share with it.
fn drop_copy(dir: &Path, dropped: &Value, kept: &[Value]) {
    let listed: BTreeSet<String> = kept.iter().flat_map(names_of).collect();
    for name in names_of(dropped) {
        if !listed.contains(&name) && is_name(&name) {
            let _ = std::fs::remove_file(dir.join(name));
        }
    }
}

/// The room a new copy has: what's given, less the newest whole copy and the pieces still arriving.
fn free_for_new(f: &Value, dir: &Path) -> i64 {
    let room = int(f, "give") * GB;
    let all = sizes(dir);
    let copies = held(f);
    let older: BTreeSet<String> = copies.iter().rev().skip(1).flat_map(names_of).collect();
    let newest = copies.last().map(names_of).unwrap_or_default();
    let used: u64 = all
        .iter()
        .filter(|(n, _)| newest.contains(*n) || !older.contains(*n))
        .map(|(_, l)| *l)
        .sum();
    room - i64::try_from(used).unwrap_or(i64::MAX)
}

fn used(dir: &Path) -> i64 {
    i64::try_from(sizes(dir).values().sum::<u64>()).unwrap_or(i64::MAX)
}

/// Fits what's held into the room given (the oldest copies go first).
fn fit(f: &mut Value, dir: &Path) {
    let room = int(f, "give") * GB;
    let mut copies = held(f);
    while used(dir) > room && !copies.is_empty() {
        copies.remove(0);
        tidy_folder(dir, &copies);
    }
    if room == 0 {
        let _ = std::fs::remove_dir_all(dir);
        copies.clear();
    }
    crate::json::set(f, "held", Value::Array(copies));
}

// ---------------------------------------------------------------- the admin's routes

/// The silent days for a friend whose copy is kept here, when the notice is due.
fn silent_days(f: &Value, now: i64) -> Option<i64> {
    if held(f).is_empty() || text(f, "state") != "paired" {
        return None;
    }
    let heard = int(f, "heard").max(int(f, "made"));
    let quiet = now - heard;
    let shown = int(f, "notice");
    (quiet >= SILENT && now - shown >= AGAIN).then_some(quiet / DAY)
}

fn shown(f: &Value, s: &Store, now: i64) -> Value {
    let dir = folder(s, text(f, "id"));
    let newest = held(f).last().cloned();
    let heard = int(f, "heard").max(int(f, "made"));
    let quiet = now - heard;
    json!({
        "id": f.get("id"),
        "name": f.get("name"),
        "address": f.get("address"),
        "state": f.get("state"),
        "give": int(f, "give"),
        "gets": int(f, "gets"),
        "heard": f.get("heard"),
        "quietDays": quiet / DAY,
        "silentDays": silent_days(f, now),
        "theirs": newest.map(|c| json!({ "date": c.get("date"), "size": c.get("size"), "at": c.get("at") })),
        "used": used(&dir),
        "mine": f.get("sent").cloned().unwrap_or(Value::Null),
        "check": f.get("check").cloned().unwrap_or(Value::Null),
        "handBack": f.pointer("/back/until").cloned().filter(|u| u.as_i64().is_some_and(|u| u > now)),
    })
}

/// `GET /api/v1/web/friends` (admins): `{ address, cap, allDay, rooms, caps, friends: [...], code }`.
pub fn web_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let s = app.store()?;
    let now = app.clock.now();
    let st = settings(&s)?;
    let list: Vec<Value> = friends(&s)?.iter().map(|f| shown(f, &s, now)).collect();
    let code = s
        .meta_get(CODES)?
        .filter(|c| int(c, "until") > now)
        .map(|c| json!({ "code": c.get("code"), "until": c.get("until"), "give": c.get("give") }));
    Ok(Answer::Json(json!({
        "address": away(&s)?, "cap": cap_of(&st), "allDay": st.get("allDay") == Some(&Value::Bool(true)),
        "rooms": ROOMS, "caps": CAPS, "friends": list, "code": code,
    })))
}

/// `PUT /api/v1/web/friends` (admins): `{ cap, allDay }`.
pub fn web_settings(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    let mut st = settings(&s)?;
    if let Some(cap) = c.body.get("cap") {
        match cap.as_i64() {
            Some(n) if CAPS.contains(&n) => crate::json::set(&mut st, "cap", json!(n)),
            _ => {
                return Err(HttpError::new(
                    400,
                    "cap",
                    "Choose 1, 5 or 20 Mbit/s, or 0 for no cap.",
                ))
            }
        }
    }
    if let Some(a) = c.body.get("allDay") {
        let Some(a) = a.as_bool() else {
            return Err(HttpError::new(400, "allDay", "Send allDay: true or false."));
        };
        crate::json::set(&mut st, "allDay", json!(a));
    }
    s.meta_set(SETTINGS, &st)?;
    Ok(Answer::Json(
        json!({ "cap": cap_of(&st), "allDay": st.get("allDay") == Some(&Value::Bool(true)) }),
    ))
}

fn count_paired(s: &Store) -> Result<usize, rusqlite::Error> {
    Ok(friends(s)?.len())
}

/// `POST /api/v1/web/friends/code` (admins): `{ give }` → `{ code, address, until }`, a one-off pairing code for 30
/// minutes (a new one replaces the last). 409 `no-address`, `too-many`; 400 `give`.
pub fn web_code(c: &mut Ctx) -> Result<Answer, HttpError> {
    let give = room_of(&c.body)?;
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    let Some(address) = away(&s)? else {
        return Err(HttpError::new(409, "no-address", NO_ADDRESS));
    };
    if count_paired(&s)? >= MOST {
        return Err(HttpError::new(409, "too-many", TOO_MANY));
    }
    let code = new_code();
    let until = now + CODE_FOR;
    s.meta_set(
        CODES,
        &json!({ "code": code, "hash": hash(&code), "until": until, "give": give }),
    )?;
    s.note("friend-code-made", &json!({ "until": until }))?;
    Ok(Answer::Json(
        json!({ "code": code, "address": address, "until": until }),
    ))
}

/// Calls a friend's server: `(status, JSON)`; `Err` when it couldn't be reached.
fn call(
    app: &App,
    method: &str,
    url: &str,
    headers: &[(&str, String)],
    body: Option<&[u8]>,
) -> Result<(u16, Vec<u8>), String> {
    let mut hs: Vec<(&str, String)> = headers.to_vec();
    if body.is_some() {
        hs.push(("content-type", "application/octet-stream".into()));
    }
    let r = app.web.fetch(method, url, &hs, body, TIMEOUT, &[])?;
    Ok((r.status, r.body))
}

fn as_json(b: &[u8]) -> Value {
    serde_json::from_slice(b).unwrap_or(Value::Null)
}

/// `POST /api/v1/web/friends/join` (admins, on the second server): `{ address, code, give }`: asks the friend's
/// server with its code, and gives this server's own code for the friend's admin to type: `{ id, name, code }`.
pub fn web_join(c: &mut Ctx) -> Result<Answer, HttpError> {
    let give = room_of(&c.body)?;
    let address = text(&c.body, "address")
        .trim()
        .trim_end_matches('/')
        .to_string();
    if !address.starts_with("https://") || url::Url::parse(&address).is_err() {
        return Err(HttpError::new(
            400,
            "address",
            "Type your friend's away address: it starts with https://.",
        ));
    }
    let code = tidy(text(&c.body, "code"));
    if code.len() != 12 {
        return Err(HttpError::new(400, "code", BAD_CODE));
    }
    let app = c.app.clone();
    let (mine, name, spki) = {
        let s = app.store()?;
        let Some(mine) = away(&s)? else {
            return Err(HttpError::new(409, "no-address", NO_ADDRESS));
        };
        if count_paired(&s)? >= MOST {
            return Err(HttpError::new(409, "too-many", TOO_MANY));
        }
        (mine, house_name(&s)?, s.box_key.pub_b64u.clone())
    };
    let body = json!({ "code": code, "spki": spki, "name": name, "address": mine, "give": give });
    let sent = crate::json::stringify(&body);
    let (status, out) = call(
        &app,
        "POST",
        &format!("{address}/api/v1/friend/pair"),
        &[],
        Some(sent.as_bytes()),
    )
    .map_err(|_| HttpError::new(502, "unreachable", UNREACHABLE))?;
    let out = as_json(&out);
    if status == 403 || status == 429 {
        return Err(HttpError::new(403, "code", BAD_CODE));
    }
    if status != 200 {
        return Err(HttpError::new(502, "unreachable", UNREACHABLE));
    }
    let id = text(&out, "id").to_string();
    let their_spki = text(&out, "spki").to_string();
    if !id.starts_with("frd_") || unb64u(&their_spki).is_err() {
        return Err(HttpError::new(502, "unreachable", UNREACHABLE));
    }
    let gets = out
        .get("give")
        .and_then(Value::as_i64)
        .filter(|g| is_room(*g))
        .unwrap_or(0);
    let their_name: String = text(&out, "name").chars().take(60).collect();
    let mine_code = new_code();
    let mut s = app.store()?;
    let now = app.clock.now();
    let mut all = friends(&s)?;
    all.retain(|f| text(f, "id") != id);
    all.push(json!({
        "id": id, "name": their_name, "address": address, "spki": their_spki, "state": "waiting",
        "codeA": code, "codeB": mine_code, "give": give, "gets": gets, "made": now, "heard": now, "tries": 0,
    }));
    save(&s, all)?;
    s.note("friend-pairing", &json!({ "id": id }))?;
    Ok(Answer::Json(
        json!({ "id": id, "name": their_name, "code": mine_code }),
    ))
}

/// `POST /api/v1/web/friends/<id>/confirm` (admins, on the first server): `{ code }`, the friend's own code. 403
/// `code` (after 5 wrong ones the half-made pairing goes); 502 `unreachable`.
pub fn web_confirm(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let code_b = tidy(text(&c.body, "code"));
    let app = c.app.clone();
    let (address, secret) = {
        let s = app.store()?;
        let all = friends(&s)?;
        let Some(f) = all
            .iter()
            .find(|f| text(f, "id") == id && text(f, "state") == "half")
        else {
            return Err(HttpError::new(404, "not-found", NO_FRIEND));
        };
        let secret = pair_secret(&s, text(f, "spki"), text(f, "codeA"), &code_b)
            .ok_or_else(crate::error::server_error)?;
        (text(f, "address").to_string(), secret)
    };
    let proof = b64u(&mac(
        &secret,
        format!("plenty-friend-confirm\n{id}").as_bytes(),
    ));
    let body = crate::json::stringify(&json!({ "id": id, "code": code_b, "proof": proof }));
    let reached = call(
        &app,
        "POST",
        &format!("{address}/api/v1/friend/confirm"),
        &[],
        Some(body.as_bytes()),
    );
    let mut s = app.store()?;
    let mut all = friends(&s)?;
    let Some(f) = all.iter_mut().find(|f| text(f, "id") == id) else {
        return Err(HttpError::new(404, "not-found", NO_FRIEND));
    };
    match reached {
        Ok((200, _)) => {
            crate::json::set(f, "state", json!("paired"));
            crate::json::set(f, "secret", json!(b64u(&secret)));
            crate::json::set(f, "heard", json!(app.clock.now()));
            if let Some(o) = f.as_object_mut() {
                o.shift_remove("codeA");
                o.shift_remove("tries");
            }
            save(&s, all)?;
            s.note("friend-paired", &json!({ "id": id }))?;
            Ok(Answer::Json(json!({ "ok": true, "id": id })))
        }
        Ok((403, _)) => {
            let n = int(f, "tries") + 1;
            crate::json::set(f, "tries", json!(n));
            if n >= TRIES {
                all.retain(|f| text(f, "id") != id);
            }
            save(&s, all)?;
            Err(HttpError::new(403, "code", BAD_CODE))
        }
        _ => Err(HttpError::new(502, "unreachable", UNREACHABLE)),
    }
}

/// `PUT /api/v1/web/friends/<id>` (admins): `{ give }`. Less room drops the oldest copies kept here first.
pub fn web_put(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let give = room_of(&c.body)?;
    let app = c.app.clone();
    let mut s = app.store()?;
    let mut all = friends(&s)?;
    let dir = folder(&s, &id);
    let Some(f) = all.iter_mut().find(|f| text(f, "id") == id) else {
        return Err(HttpError::new(404, "not-found", NO_FRIEND));
    };
    crate::json::set(f, "give", json!(give));
    fit(f, &dir);
    crate::json::set(f, "helloAt", json!(0));
    let out = shown(f, &s, app.clock.now());
    save(&s, all)?;
    s.note("friend-room", &json!({ "id": id, "give": give }))?;
    Ok(Answer::Json(out))
}

/// `POST /api/v1/web/friends/<id>/send` (admins): sends a copy now, whatever the hour.
pub fn web_send(c: &mut Ctx) -> Result<Answer, HttpError> {
    change_one(c, |f| {
        crate::json::set(f, "sendNow", json!(true));
        crate::json::set(f, "helloAt", json!(0));
    })
}

/// `POST /api/v1/web/friends/<id>/keep` (admins): a silent friend's copy stays, and Needs you is quiet for a month.
pub fn web_keep(c: &mut Ctx) -> Result<Answer, HttpError> {
    let now = c.app.clock.now();
    change_one(c, move |f| crate::json::set(f, "notice", json!(now)))
}

fn change_one(c: &mut Ctx, edit: impl FnOnce(&mut Value)) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let s = app.store()?;
    let mut all = friends(&s)?;
    let Some(f) = all
        .iter_mut()
        .find(|f| text(f, "id") == id && text(f, "state") == "paired")
    else {
        return Err(HttpError::new(404, "not-found", NO_FRIEND));
    };
    edit(f);
    let out = shown(f, &s, app.clock.now());
    save(&s, all)?;
    Ok(Answer::Json(out))
}

/// `POST /api/v1/web/friends/<id>/handback` (admins, on the friend keeping the copy): `{ code, until }`, a one-off
/// code (24 hours) a new server types to take the newest copy back. 404 `no-copy`.
pub fn web_handback(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    let now = app.clock.now();
    let mut all = friends(&s)?;
    let Some(f) = all.iter_mut().find(|f| text(f, "id") == id) else {
        return Err(HttpError::new(404, "not-found", NO_FRIEND));
    };
    if held(f).is_empty() {
        return Err(HttpError::new(
            404,
            "no-copy",
            "There's no whole copy of theirs here yet.",
        ));
    }
    let code = new_code();
    let until = now + DAY;
    crate::json::set(
        f,
        "back",
        json!({ "hash": hash(&code), "until": until, "tries": 0 }),
    );
    save(&s, all)?;
    s.note("friend-handback-code", &json!({ "id": id }))?;
    Ok(Answer::Json(json!({ "code": code, "until": until })))
}

/// `DELETE /api/v1/web/friends/<id>/copy` (admins): deletes the friend's copies kept here (the pairing stays).
pub fn web_delete_copy(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    let mut all = friends(&s)?;
    let dir = folder(&s, &id);
    let Some(f) = all.iter_mut().find(|f| text(f, "id") == id) else {
        return Err(HttpError::new(404, "not-found", NO_FRIEND));
    };
    crate::json::set(f, "held", json!([]));
    let _ = std::fs::remove_dir_all(&dir);
    save(&s, all)?;
    s.note("friend-copy-deleted", &json!({ "id": id }))?;
    Ok(Answer::Json(json!({ "ok": true })))
}

/// `DELETE /api/v1/web/friends/<id>` (admins): unpairs. What each holds for the other is deleted: here at once,
/// there when the friend's server hears (it's told now, and again in the every-minute work until it answers).
pub fn web_unpair(c: &mut Ctx) -> Result<Answer, HttpError> {
    let id = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let tell = {
        let mut s = app.store()?;
        let mut all = friends(&s)?;
        let Some(f) = all.iter().find(|f| text(f, "id") == id).cloned() else {
            return Err(HttpError::new(404, "not-found", NO_FRIEND));
        };
        all.retain(|f| text(f, "id") != id);
        let _ = std::fs::remove_dir_all(folder(&s, &id));
        save(&s, all)?;
        s.note("friend-unpaired", &json!({ "id": id, "by": "here" }))?;
        (text(&f, "state") == "paired").then_some(f)
    };
    let mut told = true;
    if let Some(f) = &tell {
        told = signed(&app, f, "POST", "/api/v1/friend/unpair", b"{}")
            .is_ok_and(|(st, _)| st == 200 || st == 401);
        if !told {
            let s = app.store()?;
            let mut list = s
                .meta_get(TELL)?
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default();
            list.push(json!({ "friend": f, "since": app.clock.now() }));
            s.meta_set(TELL, &Value::Array(list))?;
        }
    }
    Ok(Answer::Json(json!({ "ok": true, "told": told })))
}

/// Home's Needs you, for the overview: friends silent for 14 days whose copy is kept here, and copies of ours that
/// haven't gone for 3 nights.
pub fn needs(s: &Store, now: i64) -> Result<Value, rusqlite::Error> {
    let mut out = Vec::new();
    for f in friends(s)? {
        if let Some(days) = silent_days(&f, now) {
            out.push(
                json!({ "id": f.get("id"), "name": f.get("name"), "kind": "silent", "days": days }),
            );
        }
        let nights = f
            .pointer("/sent/failedNights")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        if nights >= 3 {
            out.push(json!({ "id": f.get("id"), "name": f.get("name"), "kind": "behind", "nights": nights }));
        }
    }
    Ok(Value::Array(out))
}

// ---------------------------------------------------------------- calls between the two servers

/// Whether a path is the friends' calls (read raw, up to a piece and a bit).
pub fn is_path(p: &str) -> bool {
    p.starts_with("/api/v1/friend/")
}

fn signing(method: &str, path: &str, n: i64, body: &[u8]) -> String {
    format!(
        "plenty-friend-v1\n{}\n{path}\n{n}\n{}",
        method.to_uppercase(),
        b64u(&sha256(body))
    )
}

/// A signed call to a friend: the next counter is taken and kept first.
fn signed(
    app: &App,
    f: &Value,
    method: &str,
    path: &str,
    body: &[u8],
) -> Result<(u16, Vec<u8>), String> {
    let id = text(f, "id").to_string();
    let secret = unb64u(text(f, "secret")).map_err(|_| "no secret".to_string())?;
    let n = {
        let s = app.store().map_err(|e| e.message)?;
        let mut all = friends(&s).map_err(|e| e.to_string())?;
        let now = app.clock.now();
        let mut n = now;
        if let Some(x) = all.iter_mut().find(|x| text(x, "id") == id) {
            n = (int(x, "ctr") + 1).max(now);
            crate::json::set(x, "ctr", json!(n));
            save(&s, all).map_err(|e| e.to_string())?;
        } else {
            // a pairing just ended here: one last call with a counter above any sent
            n = n.max(int(f, "ctr") + 1);
        }
        n
    };
    let sig = b64u(&mac(&secret, signing(method, path, n, body).as_bytes()));
    let header = format!("id={id}, n={n}, sig={sig}");
    call(
        app,
        method,
        &format!("{}{path}", text(f, "address")),
        &[("x-plenty-friend", header)],
        Some(body),
    )
}

fn json_reply(status: u16, v: &Value) -> Reply {
    Reply {
        status,
        headers: vec![("content-type", "application/json".into())],
        body: crate::json::stringify(v).into_bytes(),
    }
}

fn refuse(status: u16, code: &str, words: &str) -> Reply {
    json_reply(status, &json!({ "error": code, "message": words }))
}

/// Answers a call from a friend's server (or a new server taking a copy back).
pub fn serve(app: &Arc<App>, req: &Request<'_>, a: &Asked<'_>) -> Reply {
    match serve_inner(app, req, a) {
        Ok(r) => r,
        Err(e) => refuse(e.status, &e.code, &e.message),
    }
}

fn serve_inner(app: &Arc<App>, req: &Request<'_>, a: &Asked<'_>) -> Result<Reply, HttpError> {
    if !a.https {
        return Ok(refuse(
            403,
            "https",
            "Friends' servers talk over https only.",
        ));
    }
    let ip = app.client_ip(req, a.headers);
    let now = app.clock.now();
    let path = a.path;
    let body = as_json(a.body);
    match (a.method, path) {
        ("POST", "/api/v1/friend/pair") => pair(app, &ip, now, &body),
        ("POST", "/api/v1/friend/confirm") => confirm(app, &ip, now, &body),
        ("POST", "/api/v1/friend/back") => back(app, &ip, now, &body),
        ("GET", p) if p.starts_with("/api/v1/friend/back/") => back_get(app, now, p),
        _ => authed(app, a, now),
    }
}

/// `POST /api/v1/friend/pair`: a second server, with this server's pairing code.
fn pair(app: &App, ip: &str, now: i64, b: &Value) -> Result<Reply, HttpError> {
    if slowed(ip, now) {
        return Ok(refuse(
            429,
            "slow",
            "Too many wrong codes. Try again in 10 minutes.",
        ));
    }
    let mut s = app.store()?;
    let pending = s.meta_get(CODES)?.filter(|c| int(c, "until") > now);
    let Some(p) =
        pending.filter(|p| same(text(p, "hash").as_bytes(), hash(text(b, "code")).as_bytes()))
    else {
        wrong(ip, now);
        return Ok(refuse(403, "code", BAD_CODE));
    };
    let spki = text(b, "spki");
    let address = text(b, "address").trim_end_matches('/');
    let ok_key = unb64u(spki)
        .ok()
        .and_then(|k| keys::public_from_spki(&k).ok())
        .is_some();
    let gets = b
        .get("give")
        .and_then(Value::as_i64)
        .filter(|g| is_room(*g));
    if !ok_key || !address.starts_with("https://") || gets.is_none() {
        return Ok(refuse(400, "bad", "That pairing request isn't whole."));
    }
    if count_paired(&s)? >= MOST {
        return Ok(refuse(409, "too-many", TOO_MANY));
    }
    let id = crate::people::new_id("frd", 9);
    let name: String = text(b, "name").chars().take(60).collect();
    let mut all = friends(&s)?;
    all.push(json!({
        "id": id, "name": name, "address": address, "spki": spki, "state": "half", "codeA": text(&p, "code"),
        "give": int(&p, "give"), "gets": gets, "made": now, "heard": now, "tries": 0,
    }));
    save(&s, all)?;
    s.meta_set(CODES, &Value::Null)?;
    s.note("friend-pairing", &json!({ "id": id }))?;
    Ok(json_reply(
        200,
        &json!({
            "id": id, "spki": s.box_key.pub_b64u, "name": house_name(&s)?, "address": away(&s)?,
            "give": int(&p, "give"),
        }),
    ))
}

/// `POST /api/v1/friend/confirm`: the first server, with this server's own code and its proof of the secret.
fn confirm(app: &App, ip: &str, now: i64, b: &Value) -> Result<Reply, HttpError> {
    if slowed(ip, now) {
        return Ok(refuse(
            429,
            "slow",
            "Too many wrong codes. Try again in 10 minutes.",
        ));
    }
    let id = text(b, "id").to_string();
    let mut s = app.store()?;
    let mut all = friends(&s)?;
    let Some(f) = all
        .iter_mut()
        .find(|f| text(f, "id") == id && text(f, "state") == "waiting")
    else {
        wrong(ip, now);
        return Ok(refuse(403, "code", BAD_CODE));
    };
    let code_b = tidy(text(b, "code"));
    let right = same(code_b.as_bytes(), tidy(text(f, "codeB")).as_bytes());
    let secret = pair_secret(&s, text(f, "spki"), text(f, "codeA"), text(f, "codeB"));
    let proof_ok = secret.as_ref().is_some_and(|k| {
        let want = mac(k, format!("plenty-friend-confirm\n{id}").as_bytes());
        unb64u(text(b, "proof")).is_ok_and(|p| same(&p, &want))
    });
    let (true, true, Some(secret)) = (right, proof_ok, secret) else {
        wrong(ip, now);
        let n = int(f, "tries") + 1;
        crate::json::set(f, "tries", json!(n));
        if n >= TRIES {
            all.retain(|f| text(f, "id") != id);
        }
        save(&s, all)?;
        return Ok(refuse(403, "code", BAD_CODE));
    };
    crate::json::set(f, "state", json!("paired"));
    crate::json::set(f, "secret", json!(b64u(&secret)));
    crate::json::set(f, "heard", json!(now));
    if let Some(o) = f.as_object_mut() {
        for k in ["codeA", "codeB", "tries"] {
            o.shift_remove(k);
        }
    }
    save(&s, all)?;
    s.note("friend-paired", &json!({ "id": id }))?;
    Ok(json_reply(200, &json!({ "ok": true })))
}

/// The friend a signed call is from (and its counter taken), or why not.
fn caller(s: &Store, a: &Asked<'_>) -> Result<(Vec<Value>, usize), Reply> {
    let header = a
        .headers
        .iter()
        .find(|(k, _)| k == "x-plenty-friend")
        .map(|(_, v)| v.as_str())
        .unwrap_or("");
    let part = |k: &str| {
        header
            .split(',')
            .map(str::trim)
            .find_map(|p| p.strip_prefix(&format!("{k}=")))
            .unwrap_or("")
    };
    let id = part("id");
    let n: i64 = part("n").parse().unwrap_or(0);
    let sig = unb64u(part("sig")).unwrap_or_default();
    let no = || refuse(401, "friend", "That isn't a friend of this server.");
    let all = friends(s).map_err(|_| no())?;
    let Some(i) = all
        .iter()
        .position(|f| text(f, "id") == id && text(f, "state") == "paired")
    else {
        return Err(no());
    };
    let f = all.get(i).ok_or_else(no)?;
    let secret = unb64u(text(f, "secret")).map_err(|_| no())?;
    let want = mac(&secret, signing(a.method, a.path, n, a.body).as_bytes());
    if !same(&sig, &want) || n <= int(f, "seen") {
        return Err(no());
    }
    Ok((all, i))
}

fn authed(app: &Arc<App>, a: &Asked<'_>, now: i64) -> Result<Reply, HttpError> {
    let mut s = app.store()?;
    let (mut all, i) = match caller(&s, a) {
        Ok(x) => x,
        Err(r) => return Ok(r),
    };
    let n: i64 = a
        .headers
        .iter()
        .find(|(k, _)| k == "x-plenty-friend")
        .and_then(|(_, v)| {
            v.split(',')
                .map(str::trim)
                .find_map(|p| p.strip_prefix("n="))
        })
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let Some(f) = all.get_mut(i) else {
        return Ok(refuse(401, "friend", "That isn't a friend of this server."));
    };
    crate::json::set(f, "seen", json!(n));
    crate::json::set(f, "heard", json!(now));
    let id = text(f, "id").to_string();
    let dir = folder(&s, &id);
    let body = as_json(a.body);
    let reply = match (a.method, a.path) {
        ("POST", "/api/v1/friend/hello") => {
            if let Some(g) = body
                .get("give")
                .and_then(Value::as_i64)
                .filter(|g| is_room(*g))
            {
                crate::json::set(f, "gets", json!(g));
            }
            if let Some(nm) = body.get("name").and_then(Value::as_str) {
                crate::json::set(f, "name", json!(nm.chars().take(60).collect::<String>()));
            }
            let copies: Vec<Value> = held(f)
                .iter()
                .map(|c| json!({ "date": c.get("date"), "size": c.get("size") }))
                .collect();
            json_reply(
                200,
                &json!({
                    "name": house_name(&s)?, "room": int(f, "give") * GB, "used": used(&dir),
                    "free": free_for_new(f, &dir), "held": copies, "give": int(f, "gets"),
                }),
            )
        }
        ("POST", "/api/v1/friend/have") => {
            let have = sizes(&dir);
            let list: Vec<&str> = body
                .get("names")
                .and_then(Value::as_array)
                .map(|l| {
                    l.iter()
                        .filter_map(Value::as_str)
                        .filter(|n| have.contains_key(*n))
                        .collect()
                })
                .unwrap_or_default();
            json_reply(200, &json!({ "have": list }))
        }
        ("PUT", p) if p.starts_with("/api/v1/friend/o/") => {
            let name = p.trim_start_matches("/api/v1/friend/o/");
            put_piece(app, &s, f, &dir, name, a.body)?
        }
        ("GET", p) if p.starts_with("/api/v1/friend/o/") => {
            let name = p.trim_start_matches("/api/v1/friend/o/");
            piece(&dir, name)
        }
        ("POST", "/api/v1/friend/commit") => commit(&mut s, f, &dir, &body, now)?,
        ("POST", "/api/v1/friend/unpair") => {
            all.retain(|f| text(f, "id") != id);
            let _ = std::fs::remove_dir_all(&dir);
            save(&s, all)?;
            s.note("friend-unpaired", &json!({ "id": id, "by": "friend" }))?;
            return Ok(json_reply(200, &json!({ "ok": true })));
        }
        _ => refuse(404, "not-found", "Not found."),
    };
    save(&s, all)?;
    Ok(reply)
}

fn piece(dir: &Path, name: &str) -> Reply {
    if !is_name(name) {
        return refuse(404, "not-found", "Not found.");
    }
    match std::fs::read(dir.join(name)) {
        Ok(bytes) => Reply {
            status: 200,
            headers: vec![("content-type", "application/octet-stream".into())],
            body: bytes,
        },
        Err(_) => refuse(404, "not-found", "Not found."),
    }
}

fn put_piece(
    app: &App,
    s: &Store,
    f: &mut Value,
    dir: &Path,
    name: &str,
    bytes: &[u8],
) -> Result<Reply, HttpError> {
    if !is_name(name) {
        return Ok(refuse(400, "name", "That piece's name isn't one."));
    }
    let len = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
    let room = int(f, "give") * GB;
    let had = i64::try_from(sizes(dir).get(name).copied().unwrap_or(0)).unwrap_or(0);
    // when it won't fit, the oldest whole copy goes first (never the newest)
    let mut copies = held(f);
    while used(dir) - had + len > room && copies.len() > 1 {
        let gone = copies.remove(0);
        drop_copy(dir, &gone, &copies);
    }
    crate::json::set(f, "held", Value::Array(copies));
    if used(dir) - had + len > room {
        return Ok(refuse(
            507,
            "full",
            "That's more than the room this server gives you.",
        ));
    }
    if app.disk_room(&s.dir, len).is_err() {
        return Ok(refuse(507, "full", "This server's disk is nearly full."));
    }
    std::fs::create_dir_all(dir).map_err(|_| crate::error::server_error())?;
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    let tmp = dir.join(format!(".{name}.tmp"));
    std::fs::write(&tmp, bytes).map_err(|_| crate::error::server_error())?;
    std::fs::rename(&tmp, dir.join(name)).map_err(|_| crate::error::server_error())?;
    Ok(json_reply(200, &json!({ "ok": true })))
}

fn commit(
    s: &mut Store,
    f: &mut Value,
    dir: &Path,
    b: &Value,
    now: i64,
) -> Result<Reply, HttpError> {
    let date = text(b, "date").to_string();
    let names: Vec<String> = b
        .get("names")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if date.len() != 10 || names.is_empty() || !names.iter().all(|n| is_name(n)) {
        return Ok(refuse(400, "bad", "That copy isn't whole."));
    }
    let have = sizes(dir);
    let missing: Vec<&String> = names.iter().filter(|n| !have.contains_key(*n)).collect();
    if !missing.is_empty() {
        return Ok(json_reply(
            409,
            &json!({ "error": "missing", "message": "Some pieces haven't arrived.", "missing": missing }),
        ));
    }
    let size: u64 = names.iter().filter_map(|n| have.get(n)).sum();
    let mut copies: Vec<Value> = held(f)
        .into_iter()
        .filter(|c| text(c, "date") != date)
        .collect();
    copies.push(json!({ "date": date, "names": names, "size": size, "at": now }));
    while copies.len() > 2 {
        copies.remove(0);
    }
    tidy_folder(dir, &copies);
    crate::json::set(f, "held", Value::Array(copies.clone()));
    let id = text(f, "id").to_string();
    s.note(
        "friend-copy-kept",
        &json!({ "id": id, "date": date, "size": size }),
    )?;
    let list: Vec<Value> = copies
        .iter()
        .map(|c| json!({ "date": c.get("date"), "size": c.get("size") }))
        .collect();
    Ok(json_reply(200, &json!({ "ok": true, "held": list })))
}

/// `POST /api/v1/friend/back`: a new server with a hand-back code: `{ token, date, names, size, name }`.
fn back(app: &App, ip: &str, now: i64, b: &Value) -> Result<Reply, HttpError> {
    if slowed(ip, now) {
        return Ok(refuse(
            429,
            "slow",
            "Too many wrong codes. Try again in 10 minutes.",
        ));
    }
    let mut s = app.store()?;
    let mut all = friends(&s)?;
    let h = hash(text(b, "code"));
    let Some(f) = all.iter_mut().find(|f| {
        f.pointer("/back/until")
            .and_then(Value::as_i64)
            .is_some_and(|u| u > now)
            && f.pointer("/back/hash")
                .and_then(Value::as_str)
                .is_some_and(|x| same(x.as_bytes(), h.as_bytes()))
    }) else {
        wrong(ip, now);
        return Ok(refuse(403, "code", "That hand-back code didn't work. Ask your friend for a new one (each works once, for 24 hours)."));
    };
    let Some(newest) = held(f).last().cloned() else {
        return Ok(refuse(
            404,
            "no-copy",
            "There's no whole copy to hand back.",
        ));
    };
    let token = b64u(&keys::random_bytes(24));
    crate::json::set(
        f,
        "back",
        json!({ "token": b64u(&sha256(token.as_bytes())), "until": now + DAY }),
    );
    let id = text(f, "id").to_string();
    save(&s, all)?;
    s.note(
        "friend-handed-back",
        &json!({ "id": id, "date": newest.get("date") }),
    )?;
    Ok(json_reply(
        200,
        &json!({
            "token": token, "date": newest.get("date"), "names": newest.get("names"), "size": newest.get("size"),
            "name": house_name(&s)?,
        }),
    ))
}

/// `GET /api/v1/friend/back/<token>/<name>`: one piece of the newest copy, for the new server.
fn back_get(app: &App, now: i64, p: &str) -> Result<Reply, HttpError> {
    let rest = p.trim_start_matches("/api/v1/friend/back/");
    let Some((token, name)) = rest.split_once('/') else {
        return Ok(refuse(404, "not-found", "Not found."));
    };
    let s = app.store()?;
    let h = b64u(&sha256(token.as_bytes()));
    let all = friends(&s)?;
    let Some(f) = all.iter().find(|f| {
        f.pointer("/back/until")
            .and_then(Value::as_i64)
            .is_some_and(|u| u > now)
            && f.pointer("/back/token")
                .and_then(Value::as_str)
                .is_some_and(|x| same(x.as_bytes(), h.as_bytes()))
    }) else {
        return Ok(refuse(403, "token", "That hand-back has ended."));
    };
    let newest = held(f).last().map(names_of).unwrap_or_default();
    if !newest.contains(name) {
        return Ok(refuse(404, "not-found", "Not found."));
    }
    Ok(piece(&folder(&s, text(f, "id")), name))
}

// ---------------------------------------------------------------- sending a copy

enum Src {
    Db { at: u64, len: u64 },
    File(PathBuf),
    Keys,
    Manifest,
}

struct Item {
    name: String,
    src: Src,
    plain: u64,
}

/// The pieces of the copy of `date`, in the order they're sent (the manifest last).
fn plan(dir: &Path, date: &str, names: &Key) -> Vec<Item> {
    let mut items = Vec::new();
    let from = dir.join("backups").join(date);
    let db = std::fs::metadata(from.join("plenty.db")).map_or(0, |m| m.len());
    let mut at = 0;
    let mut n = 0;
    while at < db || (db == 0 && n == 0) {
        let len = PIECE.min(db - at);
        items.push(Item {
            name: format!("d-{date}-{n:05}"),
            src: Src::Db { at, len },
            plain: len,
        });
        at += len;
        n += 1;
        if len == 0 {
            break;
        }
    }
    let mut files: Vec<(String, PathBuf, u64)> = std::fs::read_dir(from.join("files"))
        .map(|it| {
            it.flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().into_owned();
                    let len = e.metadata().ok()?.len();
                    Some((n, e.path(), len))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    for (orig, path, len) in files {
        let tag = crate::hex(&mac(names.bytes(), orig.as_bytes()));
        items.push(Item {
            name: format!("f-{}", tag.get(..32).unwrap_or(&tag)),
            src: Src::File(path),
            plain: len,
        });
    }
    items.push(Item {
        name: format!("k-{date}"),
        src: Src::Keys,
        plain: 4096,
    });
    items.push(Item {
        name: format!("m-{date}"),
        src: Src::Manifest,
        plain: 4096,
    });
    items
}

fn manifest(dir: &Path, date: &str, items: &[Item]) -> Value {
    let from = dir.join("backups").join(date).join("files");
    let db: Vec<&str> = items
        .iter()
        .filter(|i| matches!(i.src, Src::Db { .. }))
        .map(|i| i.name.as_str())
        .collect();
    let files: Vec<Value> = items
        .iter()
        .filter_map(|i| match &i.src {
            Src::File(p) => p
                .strip_prefix(&from)
                .ok()
                .map(|o| json!([i.name, o.to_string_lossy()])),
            _ => None,
        })
        .collect();
    json!({ "v": 1, "date": date, "db": db, "files": files, "keys": format!("k-{date}") })
}

fn plain_of(dir: &Path, date: &str, items: &[Item], item: &Item) -> Result<Vec<u8>, String> {
    use std::io::{Read, Seek, SeekFrom};
    match &item.src {
        Src::Db { at, len } => {
            let mut f = std::fs::File::open(dir.join("backups").join(date).join("plenty.db"))
                .map_err(|e| e.to_string())?;
            f.seek(SeekFrom::Start(*at)).map_err(|e| e.to_string())?;
            let mut buf = vec![0; usize::try_from(*len).unwrap_or(0)];
            f.read_exact(&mut buf).map_err(|e| e.to_string())?;
            Ok(buf)
        }
        Src::File(p) => std::fs::read(p).map_err(|e| e.to_string()),
        Src::Keys => {
            let text = std::fs::read_to_string(dir.join("keys.json")).map_err(|e| e.to_string())?;
            let mut v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            if let Some(o) = v.as_object_mut() {
                o.shift_remove("dataKey");
            }
            Ok(crate::json::stringify(&v).into_bytes())
        }
        Src::Manifest => Ok(crate::json::stringify(&manifest(dir, date, items)).into_bytes()),
    }
}

/// What one friend's turn needs from the store.
struct Turn {
    friend: Value,
    date: Option<String>,
    send: bool,
    data_key: Key,
    dir: PathBuf,
    cap: i64,
}

/// The every-minute part: pairings and codes that ran out, telling friends we unpaired, a bit of each copy being
/// sent, and a restore being fetched. The store is never held while the network is used.
pub fn tick(app: &App) {
    if let Err(e) = tick_inner(app) {
        crate::log::line(&format!(
            "plenty-connect: the friend's copy work failed: {}",
            e.message
        ));
    }
}

fn tick_inner(app: &App) -> Result<(), HttpError> {
    restore_tick(app)?;
    let now = app.clock.now();
    let (turns, tell) = {
        let s = app.store()?;
        let mut all = friends(&s)?;
        let before = all.len();
        all.retain(|f| text(f, "state") == "paired" || now - int(f, "made") < 2 * CODE_FOR);
        if all.len() != before {
            save(&s, all.clone())?;
        }
        let st = settings(&s)?;
        let all_day = st.get("allDay") == Some(&Value::Bool(true));
        let hour = crate::nightly::local_hour(now);
        let at_night = (3..7).contains(&hour);
        let newest = s.backups().into_iter().find(|b| b.ok).map(|b| b.date);
        let mut turns = Vec::new();
        for f in all.iter().filter(|f| text(f, "state") == "paired") {
            let sent_date = f.pointer("/sent/date").and_then(Value::as_str);
            let gave_up = f.pointer("/sent/full").and_then(Value::as_str) == newest.as_deref();
            let now_asked = f.get("sendNow") == Some(&Value::Bool(true));
            let due = newest.is_some()
                && int(f, "gets") > 0
                && sent_date != newest.as_deref()
                && (now_asked || ((all_day || at_night) && !gave_up));
            let hello = now - int(f, "helloAt") >= HELLO_EVERY;
            if due || hello {
                turns.push(Turn {
                    friend: f.clone(),
                    date: newest.clone(),
                    send: due,
                    data_key: s.key().clone(),
                    dir: s.dir.clone(),
                    cap: cap_of(&st),
                });
            }
        }
        let tell = s
            .meta_get(TELL)?
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        (turns, tell)
    };
    let mut left = Vec::new();
    for t in tell {
        let f = t.get("friend").cloned().unwrap_or(Value::Null);
        let ok = signed(app, &f, "POST", "/api/v1/friend/unpair", b"{}")
            .is_ok_and(|(st, _)| st == 200 || st == 401);
        if !ok && now - int(&t, "since") < 30 * DAY {
            left.push(t);
        }
    }
    {
        let s = app.store()?;
        if s.meta_get(TELL)?.is_some() {
            s.meta_set(TELL, &Value::Array(left))?;
        }
    }
    let started = Instant::now();
    for t in turns {
        if started.elapsed() > TICK_FOR {
            break;
        }
        turn(app, &t, started);
    }
    Ok(())
}

/// Saves what a friend's turn found (the friend may have been unpaired meanwhile).
fn note_friend(app: &App, id: &str, edit: impl FnOnce(&mut Value)) {
    let Ok(s) = app.store() else { return };
    let Ok(mut all) = friends(&s) else { return };
    if let Some(f) = all.iter_mut().find(|f| text(f, "id") == id) {
        edit(f);
        let _ = save(&s, all);
    }
}

fn turn(app: &App, t: &Turn, started: Instant) {
    let id = text(&t.friend, "id").to_string();
    let now = app.clock.now();
    let (name, give) = match app.store() {
        Ok(s) => (house_name(&s).unwrap_or_default(), int(&t.friend, "give")),
        Err(_) => return,
    };
    let hello = crate::json::stringify(&json!({ "name": name, "give": give }));
    let reply = signed(
        app,
        &t.friend,
        "POST",
        "/api/v1/friend/hello",
        hello.as_bytes(),
    );
    let out = match reply {
        Ok((200, out)) => out,
        other => {
            let problem = match other {
                Ok((st, _)) => format!("Your friend's server answered {st}."),
                Err(_) => UNREACHABLE.to_string(),
            };
            note_friend(app, &id, |f| {
                crate::json::set(f, "helloAt", json!(now));
                if t.send {
                    set_problem(f, t.date.as_deref(), &problem, now);
                }
            });
            return;
        }
    };
    let out = as_json(&out);
    note_friend(app, &id, |f| {
        crate::json::set(f, "helloAt", json!(now));
        crate::json::set(f, "heard", json!(now));
        let room = int(&out, "room") / GB;
        if is_room(room) {
            crate::json::set(f, "gets", json!(room));
        }
        if let Some(nm) = out.get("name").and_then(Value::as_str) {
            crate::json::set(f, "name", json!(nm.chars().take(60).collect::<String>()));
        }
    });
    let (true, Some(date)) = (t.send && int(&out, "room") > 0, t.date.as_deref()) else {
        return;
    };
    if let Err(problem) = send(app, t, &id, date, &out, started) {
        note_friend(app, &id, |f| set_problem(f, Some(date), &problem, now));
    }
}

fn set_problem(f: &mut Value, date: Option<&str>, problem: &str, now: i64) {
    let mut sent = f.get("sent").cloned().unwrap_or_else(|| json!({}));
    start_trying(&mut sent, date, now);
    crate::json::set(&mut sent, "problem", json!(problem));
    crate::json::set(&mut sent, "tried", json!(now));
    crate::json::set(f, "sent", sent);
}

/// A new night's copy: the one before that never arrived counts as a night behind.
fn start_trying(sent: &mut Value, date: Option<&str>, now: i64) {
    let trying = text(sent, "trying").to_string();
    let Some(date) = date else { return };
    if trying != date {
        let unfinished = !trying.is_empty() && text(sent, "date") != trying;
        let nights = int(sent, "failedNights") + i64::from(unfinished);
        crate::json::set(sent, "failedNights", json!(nights));
        crate::json::set(sent, "trying", json!(date));
        crate::json::set(sent, "startedAt", json!(now));
    }
}

fn send(
    app: &App,
    t: &Turn,
    id: &str,
    date: &str,
    hello: &Value,
    started: Instant,
) -> Result<(), String> {
    let now = app.clock.now();
    note_friend(app, id, |f| {
        let mut sent = f.get("sent").cloned().unwrap_or_else(|| json!({}));
        start_trying(&mut sent, Some(date), now);
        crate::json::set(f, "sent", sent);
    });
    let seal_key = outer(&t.data_key);
    let items = plan(&t.dir, date, &namer(&t.data_key));
    let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
    let ask = crate::json::stringify(&json!({ "names": names }));
    let (st, out) = signed(
        app,
        &t.friend,
        "POST",
        "/api/v1/friend/have",
        ask.as_bytes(),
    )?;
    if st != 200 {
        return Err(format!("Your friend's server answered {st}."));
    }
    let have: BTreeSet<String> = as_json(&out)
        .get("have")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let missing: Vec<&Item> = items.iter().filter(|i| !have.contains(&i.name)).collect();
    let need: i64 = missing
        .iter()
        .map(|i| i64::try_from(i.plain).unwrap_or(0) + 64)
        .sum();
    if need > int(hello, "free") {
        let words = format!(
            "This copy needs about {} MB more than your friend's room has. Ask them for more room.",
            (need - int(hello, "free")) / 1_000_000 + 1
        );
        note_friend(app, id, |f| {
            let mut sent = f.get("sent").cloned().unwrap_or_else(|| json!({}));
            crate::json::set(&mut sent, "full", json!(date));
            crate::json::set(f, "sent", sent);
            crate::json::set(f, "sendNow", json!(false));
        });
        return Err(words);
    }
    let mut bytes_sent: u64 = 0;
    let began = Instant::now();
    for item in missing {
        if started.elapsed() > TICK_FOR {
            return Ok(());
        }
        let plain = plain_of(&t.dir, date, &items, item)?;
        let sealed = atrest::seal(&seal_key, &plain, &label(&item.name))
            .map_err(|_| "A piece couldn't be sealed.".to_string())?;
        let (st, out) = signed(
            app,
            &t.friend,
            "PUT",
            &format!("/api/v1/friend/o/{}", item.name),
            &sealed,
        )?;
        if st != 200 {
            let words = text(&as_json(&out), "message").to_string();
            return Err(if words.is_empty() {
                format!("Your friend's server answered {st}.")
            } else {
                words
            });
        }
        bytes_sent += sealed.len() as u64;
        if t.cap > 0 {
            // under the cap: as long as the bytes sent should have taken, at least
            #[allow(clippy::cast_precision_loss)]
            let should = bytes_sent as f64 * 8.0 / (t.cap as f64 * 1_000_000.0);
            let took = began.elapsed().as_secs_f64();
            if should > took {
                std::thread::sleep(Duration::from_secs_f64((should - took).min(30.0)));
            }
        }
    }
    let size: u64 = items.iter().map(|i| i.plain).sum();
    let done = crate::json::stringify(&json!({ "date": date, "names": names }));
    let (st, out) = signed(
        app,
        &t.friend,
        "POST",
        "/api/v1/friend/commit",
        done.as_bytes(),
    )?;
    if st != 200 {
        return Err(text(&as_json(&out), "message").to_string());
    }
    let kept = int(&as_json(&out), "size").max(i64::try_from(size).unwrap_or(0));
    let finished = app.clock.now();
    let check_due = now - int(&t.friend, "checkAt").max(int(&t.friend, "made")) >= CHECK_EVERY
        || t.friend.get("check").is_none();
    let check = if check_due {
        Some(spot_check(app, t, &items, &seal_key))
    } else {
        None
    };
    note_friend(app, id, |f| {
        let mut sent = f.get("sent").cloned().unwrap_or_else(|| json!({}));
        let secs = (finished - int(&sent, "startedAt").max(0)) / 1000;
        for (k, v) in [
            ("date", json!(date)),
            ("at", json!(finished)),
            ("ok", json!(true)),
            ("size", json!(kept)),
            ("secs", json!(secs)),
            ("problem", Value::Null),
            ("failedNights", json!(0)),
            ("full", Value::Null),
        ] {
            crate::json::set(&mut sent, k, v);
        }
        crate::json::set(f, "sent", sent);
        crate::json::set(f, "sendNow", json!(false));
        if let Some(ok) = check {
            crate::json::set(f, "check", json!({ "at": finished, "ok": ok }));
            crate::json::set(f, "checkAt", json!(finished));
        }
    });
    if let Ok(mut s) = app.store() {
        let _ = s.note(
            "friend-copy-sent",
            &json!({ "id": id, "date": date, "size": kept }),
        );
    }
    Ok(())
}

/// Takes 3 pieces back and opens them (the manifest and two at random).
fn spot_check(app: &App, t: &Turn, items: &[Item], seal_key: &Key) -> bool {
    let mut picks: Vec<&Item> = items.iter().rev().take(1).collect();
    let r = keys::random_bytes(2);
    for b in r {
        if let Some(i) = items.get(usize::from(b) % items.len().max(1)) {
            picks.push(i);
        }
    }
    picks.iter().all(|i| {
        signed(
            app,
            &t.friend,
            "GET",
            &format!("/api/v1/friend/o/{}", i.name),
            b"",
        )
        .is_ok_and(|(st, b)| st == 200 && atrest::open(seal_key, &b, &label(&i.name)).is_ok())
    })
}

// ---------------------------------------------------------------- restoring onto a new server

/// `POST /api/v1/setup/from-friend` (a server not set up yet): `{ setupCode, address, code, dataKey }`. Opens the
/// newest copy's manifest with the data key, then fetches the rest in the every-minute work; the server puts it
/// back whole at its next start. 403 `setupCode` or `code`; 400 `dataKey` (it doesn't open the copy); 502.
pub fn from_friend(c: &mut Ctx) -> Result<Answer, HttpError> {
    let app = c.app.clone();
    let now = app.clock.now();
    {
        let s = app.store()?;
        if s.house()?.is_some() {
            return Err(HttpError::new(
                409,
                "set-up",
                "This server is already set up. Bring a copy back onto a new server.",
            ));
        }
        {
            let b = app
                .brakes
                .lock()
                .map_err(|_| crate::error::server_error())?;
            b.slow_down(now, &c.ip, c.home, None, true)?;
        }
        let want = tidy(&s.setup_code()?);
        if !same(tidy(text(&c.body, "setupCode")).as_bytes(), want.as_bytes()) {
            if let Ok(mut b) = app.brakes.lock() {
                b.failed(now, &c.ip, c.home, None, true);
            }
            return Err(HttpError::new(403, "setupCode", "That setup code isn't right. It's in the server's log (in Dockge: the container's log), or set PLENTY_SETUP_CODE."));
        }
    }
    let key = unb64u(text(&c.body, "dataKey").trim())
        .ok()
        .and_then(|b| Key::from_slice(&b).ok())
        .ok_or_else(|| HttpError::new(400, "dataKey", "That isn't a data key: it's 43 letters and digits, from plenty-data-key or keys.json's dataKey."))?;
    let address = text(&c.body, "address")
        .trim()
        .trim_end_matches('/')
        .to_string();
    if !address.starts_with("https://") {
        return Err(HttpError::new(
            400,
            "address",
            "Type your friend's away address: it starts with https://.",
        ));
    }
    let body = crate::json::stringify(&json!({ "code": text(&c.body, "code") }));
    let (st, out) = call(
        &app,
        "POST",
        &format!("{address}/api/v1/friend/back"),
        &[],
        Some(body.as_bytes()),
    )
    .map_err(|_| HttpError::new(502, "unreachable", UNREACHABLE))?;
    let out = as_json(&out);
    if st == 403 || st == 429 {
        return Err(HttpError::new(
            403,
            "code",
            "That hand-back code didn't work. Ask your friend for a new one.",
        ));
    }
    if st != 200 {
        return Err(HttpError::new(
            502,
            "unreachable",
            text(&out, "message").to_string(),
        ));
    }
    let token = text(&out, "token").to_string();
    let date = text(&out, "date").to_string();
    let m = format!("m-{date}");
    let (st, sealed) = call(
        &app,
        "GET",
        &format!("{address}/api/v1/friend/back/{token}/{m}"),
        &[],
        None,
    )
    .map_err(|_| HttpError::new(502, "unreachable", UNREACHABLE))?;
    if st != 200 || atrest::open(&outer(&key), &sealed, &label(&m)).is_err() {
        return Err(HttpError::new(
            400,
            "dataKey",
            "That data key doesn't open this copy. Use the key of the server the copy came from.",
        ));
    }
    let mut s = app.store()?;
    let staging = s.dir.join(STAGING);
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|_| crate::error::server_error())?;
    std::fs::write(staging.join(&m), &sealed).map_err(|_| crate::error::server_error())?;
    let names = out.get("names").cloned().unwrap_or_else(|| json!([]));
    let total = names.as_array().map_or(0, Vec::len);
    s.meta_set(
        RESTORE,
        &json!({
            "state": "getting", "address": address, "token": token, "date": date, "names": names,
            "total": total, "got": 1, "key": b64u(key.bytes()), "from": out.get("name"), "size": out.get("size"),
        }),
    )?;
    s.note("friend-restore-started", &json!({ "date": date }))?;
    Ok(Answer::Json(restore_out(&s)?))
}

fn restore_out(s: &Store) -> Result<Value, HttpError> {
    let r = s.meta_get(RESTORE)?.unwrap_or(Value::Null);
    Ok(json!({
        "state": r.get("state").cloned().unwrap_or(Value::Null), "date": r.get("date"), "from": r.get("from"),
        "got": r.get("got"), "total": r.get("total"), "size": r.get("size"), "problem": r.get("problem"),
    }))
}

/// `GET /api/v1/setup/from-friend`: how the restore is going: `{ state: getting | ready | failed, got, total }`.
pub fn from_friend_status(c: &mut Ctx) -> Result<Answer, HttpError> {
    let s = c.app.store()?;
    if s.house()?.is_some() {
        return Ok(Answer::Json(json!({ "state": null })));
    }
    Ok(Answer::Json(restore_out(&s)?))
}

fn restore_tick(app: &App) -> Result<(), HttpError> {
    let (r, dir) = {
        let s = app.store()?;
        let r = s.meta_get(RESTORE)?;
        match r {
            Some(r) if text(&r, "state") == "getting" && s.house()?.is_none() => (r, s.dir.clone()),
            _ => return Ok(()),
        }
    };
    let staging = dir.join(STAGING);
    let address = text(&r, "address");
    let token = text(&r, "token");
    let names: Vec<String> = names_of(&r).into_iter().collect();
    let started = Instant::now();
    let mut problem = None;
    for n in &names {
        if staging.join(n).exists() {
            continue;
        }
        if started.elapsed() > TICK_FOR {
            break;
        }
        match call(
            app,
            "GET",
            &format!("{address}/api/v1/friend/back/{token}/{n}"),
            &[],
            None,
        ) {
            Ok((200, b)) => {
                if std::fs::write(staging.join(n), b).is_err() {
                    problem = Some("This server's disk couldn't take the copy.".to_string());
                    break;
                }
            }
            Ok((st, _)) => {
                problem = Some(format!(
                    "Your friend's server answered {st}. Ask them for a new hand-back code."
                ));
                break;
            }
            Err(_) => break,
        }
    }
    let got = names
        .iter()
        .filter(|n| staging.join(n.as_str()).exists())
        .count();
    let mut next = r.clone();
    crate::json::set(&mut next, "got", json!(got));
    if let Some(p) = problem {
        crate::json::set(&mut next, "state", json!("failed"));
        crate::json::set(&mut next, "problem", json!(p));
    } else if got == names.len() {
        match assemble(&dir, &r) {
            Ok(()) => crate::json::set(&mut next, "state", json!("ready")),
            Err(p) => {
                crate::json::set(&mut next, "state", json!("failed"));
                crate::json::set(&mut next, "problem", json!(p));
            }
        }
    }
    let ready = text(&next, "state") == "ready";
    {
        let mut s = app.store()?;
        s.meta_set(RESTORE, &next)?;
        if ready {
            s.note("friend-restore-ready", &json!({ "date": r.get("date") }))?;
        }
    }
    if ready && app.exits_to_restore {
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(300));
            std::process::exit(75);
        });
    }
    Ok(())
}

/// Opens every piece and writes the copy as a backup of this server, with what the next start puts back.
fn assemble(dir: &Path, r: &Value) -> Result<(), String> {
    let key = unb64u(text(r, "key"))
        .ok()
        .and_then(|b| Key::from_slice(&b).ok())
        .ok_or("The data key went missing.")?;
    let seal_key = outer(&key);
    let date = text(r, "date");
    let staging = dir.join(STAGING);
    let open = |name: &str| -> Result<Vec<u8>, String> {
        let b = std::fs::read(staging.join(name)).map_err(|e| e.to_string())?;
        atrest::open(&seal_key, &b, &label(name)).map_err(|_| {
            format!(
                "A piece of the copy ({name}) doesn't open: it was changed, or isn't this copy's."
            )
        })
    };
    let m: Value =
        serde_json::from_slice(&open(format!("m-{date}").as_str())?).map_err(|e| e.to_string())?;
    if text(&m, "date") != date {
        return Err("The copy's pieces don't belong together.".into());
    }
    let out = dir.join("backups").join(date);
    let tmp = dir.join("backups").join(format!(".{date}.friend"));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("files")).map_err(|e| e.to_string())?;
    {
        use std::io::Write;
        let mut db = std::fs::File::create(tmp.join("plenty.db")).map_err(|e| e.to_string())?;
        for n in m.get("db").and_then(Value::as_array).into_iter().flatten() {
            db.write_all(&open(n.as_str().unwrap_or(""))?)
                .map_err(|e| e.to_string())?;
        }
    }
    for pair in m
        .get("files")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = pair.get(0).and_then(Value::as_str).unwrap_or("");
        let orig = pair.get(1).and_then(Value::as_str).unwrap_or("");
        let safe = !orig.is_empty() && !orig.contains('/') && !orig.contains("..");
        if !safe {
            return Err("The copy names a file that can't be put back.".into());
        }
        std::fs::write(tmp.join("files").join(orig), open(name)?).map_err(|e| e.to_string())?;
    }
    let keys_json: Value =
        serde_json::from_slice(&open(text(&m, "keys"))?).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&out);
    std::fs::rename(&tmp, &out).map_err(|e| e.to_string())?;
    let next = json!({ "date": date, "keys": keys_json, "dataKey": b64u(key.bytes()) });
    crate::store::atomic_write(
        &dir.join(RESTORE_FILE),
        crate::json::stringify(&next).as_bytes(),
        dir,
    )
    .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&staging);
    Ok(())
}

/// At start-up, before the database opens: a copy brought back from a friend goes in whole, with its keys (the data
/// key where this server keeps it: `PLENTY_DATA_KEY_FILE` must already hold it).
pub fn apply_restore(dir: &Path, env: &crate::config::Env) {
    let file = dir.join(RESTORE_FILE);
    let Ok(text_in) = std::fs::read_to_string(&file) else {
        return;
    };
    let r: Value = serde_json::from_str(&text_in).unwrap_or(Value::Null);
    let date = text(&r, "date").to_string();
    let key = text(&r, "dataKey").to_string();
    let mut keys_json: Map<String, Value> = r
        .get("keys")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    keys_json.shift_remove("dataKey");
    keys_json.shift_remove("dataKeyFromFile");
    if let Some(given) = env.get("PLENTY_DATA_KEY_FILE").filter(|g| !g.is_empty()) {
        let there = std::fs::read_to_string(given).unwrap_or_default();
        if there.trim() != key {
            crate::log::line("plenty-connect: the friend's copy can't go back yet: PLENTY_DATA_KEY_FILE holds a different key. Put the copy's data key in that file and start again.");
            return;
        }
        keys_json.insert("dataKeyFromFile".into(), Value::Bool(true));
    } else if let Some(d) = env
        .get("PLENTY_KEY_DIR")
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
    {
        if crate::store::atomic_write(&d.join(crate::store::KEY_FILE), key.as_bytes(), &d).is_ok() {
            keys_json.insert("dataKeyFromFile".into(), Value::Bool(true));
        } else {
            keys_json.insert("dataKey".into(), Value::String(key.clone()));
        }
    } else {
        keys_json.insert("dataKey".into(), Value::String(key.clone()));
    }
    if crate::store::atomic_write(
        &dir.join("keys.json"),
        crate::json::stringify(&Value::Object(keys_json)).as_bytes(),
        dir,
    )
    .is_err()
    {
        crate::log::line(
            "plenty-connect: the friend's copy can't go back: keys.json can't be written.",
        );
        return;
    }
    match crate::restore::restore_whole(dir, &date) {
        Ok(keep) => crate::log::line(&format!(
            "plenty-connect: brought back the copy from {date} from a friend's server; what was here before is in {}",
            keep.display()
        )),
        Err(e) => crate::log::line(&format!("plenty-connect: the friend's copy can't go back: {e}")),
    }
    let _ = std::fs::remove_file(&file);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_names_and_signing() {
        let c = new_code();
        assert_eq!(c.len(), 14);
        assert!(c.split('-').all(|g| g.len() == 4));
        assert_eq!(tidy(" ab12-cd34 "), "AB12CD34");
        assert_eq!(hash("ab12-cd34-ef56"), hash("AB12CD34EF56"));
        assert!(
            is_name("d-2026-12-31-00001") && is_name("f-0a1b") && !is_name("../x") && !is_name("A")
        );
        assert!(signing("put", "/p", 5, b"x").starts_with("plenty-friend-v1\nPUT\n/p\n5\n"));
        assert_eq!(mac(b"k", b"m").len(), 32);
        assert!(ROOMS.contains(&0) && CAPS.contains(&0));
    }

    #[test]
    fn a_silent_friend_is_kept_and_asked_about_monthly() {
        let now = 100 * DAY;
        let f = json!({ "state": "paired", "held": [{ "date": "x", "names": ["m-x"] }], "made": 0, "heard": now - 15 * DAY });
        assert_eq!(silent_days(&f, now), Some(15));
        let mut kept = f.clone();
        crate::json::set(&mut kept, "notice", json!(now - DAY));
        assert_eq!(silent_days(&kept, now), None, "Keep quiets it for a month");
        crate::json::set(&mut kept, "notice", json!(now - 31 * DAY));
        assert_eq!(silent_days(&kept, now), Some(15), "and it asks again");
        let mut none = f.clone();
        crate::json::set(&mut none, "held", json!([]));
        assert_eq!(
            silent_days(&none, now),
            None,
            "nothing kept, nothing to ask"
        );
    }

    #[test]
    fn a_copy_is_planned_in_pieces() {
        let dir =
            std::env::temp_dir().join(format!("pc-friend-{}", crate::hex(&keys::random_bytes(6))));
        let day = dir.join("backups").join("2026-12-31");
        let _ = std::fs::create_dir_all(day.join("files"));
        let _ = std::fs::write(day.join("plenty.db"), vec![7u8; 9 * 1024 * 1024]);
        let _ = std::fs::write(day.join("files").join("zzz-file"), b"file");
        let k = Key::from_slice(&[1u8; 32]).ok();
        if let Some(k) = k {
            let items = plan(&dir, "2026-12-31", &namer(&k));
            let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
            assert_eq!(names.iter().filter(|n| n.starts_with("d-")).count(), 3);
            assert!(names.iter().any(|n| n.starts_with("f-") && n.len() == 34));
            assert_eq!(names.last().copied(), Some("m-2026-12-31"));
            assert!(
                !names.iter().any(|n| n.contains("zzz")),
                "a file's name isn't shown"
            );
            let m = manifest(&dir, "2026-12-31", &items);
            assert_eq!(m.pointer("/files/0/1"), Some(&json!("zzz-file")));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
