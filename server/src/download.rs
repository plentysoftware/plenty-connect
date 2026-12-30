//! "Download your data" (`src/download.mjs`, and `src/api.mjs` web/download and mine/*): each kind of data in a file
//! other apps can open, everything in one .zip, and with a password a WinZip AES-256 .zip.

use crate::api::{Answer, Ctx};
use crate::error::{server_error, HttpError};
use crate::json::{stringify_pretty, with_first};
use crate::jsstr::js_string;
use crate::records::HOUSEHOLD;
use crate::store::Store;
use serde_json::{json, Map, Value};

const DAY: i64 = 86_400_000;
const GB: f64 = 1024.0 * 1024.0 * 1024.0;
const FILE_COLLS: [&str; 10] = [
    "codes",
    "recordings",
    "wallet",
    "recipes",
    "plants",
    "warranties",
    "contacts",
    "photoshares",
    "notes",
    "budget",
];

/// One file a download makes.
pub struct Made {
    /// Its bytes.
    pub bytes: Vec<u8>,
    /// Its type.
    pub kind: &'static str,
    /// Its extension.
    pub ext: &'static str,
}

/// A record as a download reads it.
pub struct Row {
    /// Its id (Budget's as the phone knows it).
    pub id: String,
    /// Its owner.
    pub owner: String,
    /// Its share.
    pub share: String,
    /// Its data.
    pub data: Value,
}

/// Text in a vCard or iCalendar line (`esc`): line breaks become "\n", other control characters go, `,` and `;` escaped.
fn esc(v: Option<&Value>) -> String {
    let s = if v.is_some_and(|v| !v.is_null()) {
        js_string(v)
    } else {
        String::new()
    };
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push_str("\\n");
            }
            '\n' | '\u{2028}' | '\u{2029}' | '\u{85}' => out.push_str("\\n"),
            '\u{0}'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{7f}' => {}
            ',' | ';' => {
                out.push('\\');
                out.push(c);
            }
            other => out.push(other),
        }
    }
    out
}

fn esc_s(s: &str) -> String {
    esc(Some(&Value::String(s.to_string())))
}

/// A parameter's value (`param`): letters, digits and dashes, upper case, 30 at most, or OTHER.
fn param(v: Option<&Value>) -> String {
    let s: String = js_string(v)
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '-')
        .take(30)
        .collect();
    if s.is_empty() {
        "OTHER".into()
    } else {
        s
    }
}

fn csv_cell(v: &Value) -> String {
    let s = if v.is_null() {
        String::new()
    } else {
        js_string(Some(v))
    };
    let formula = s.starts_with(['=', '+', '-', '@']);
    if s.contains(['"', ',', '\n', '\r']) || formula {
        format!(
            "\"{}{}\"",
            if formula { "'" } else { "" },
            s.replace('"', "\"\"")
        )
    } else {
        s
    }
}

fn csv(head: &[&str], rows: &[Vec<Value>]) -> String {
    let mut lines = vec![head
        .iter()
        .map(|h| csv_cell(&json!(h)))
        .collect::<Vec<_>>()
        .join(",")];
    for r in rows {
        lines.push(r.iter().map(csv_cell).collect::<Vec<_>>().join(","));
    }
    format!("{}\r\n", lines.join("\r\n"))
}

fn iso_at(ms: i64) -> String {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| t.strftime("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
        .unwrap_or_default()
}

/// `iso(ms)`: an ISO time, or '' for none.
fn iso(v: Option<&Value>) -> Value {
    match v
        .map(crate::jsstr::js_number)
        .filter(|n| n.is_finite() && *n != 0.0)
    {
        #[allow(clippy::cast_possible_truncation)]
        Some(n) => json!(iso_at(n as i64)),
        None => json!(""),
    }
}

/// An all-day event's day as midnight UTC that day (`allDayDay`).
pub fn all_day_day(ms: f64, tz: Option<&str>) -> f64 {
    if !ms.is_finite() {
        return ms;
    }
    if ms.rem_euclid(DAY as f64) == 0.0 {
        return ms;
    }
    let env_tz = std::env::var("TZ").ok();
    let zone = tz
        .filter(|t| !t.is_empty())
        .or(env_tz.as_deref())
        .unwrap_or("UTC");
    let tz = jiff::tz::TimeZone::get(zone).unwrap_or(jiff::tz::TimeZone::UTC);
    #[allow(clippy::cast_possible_truncation)]
    let Ok(t) = jiff::Timestamp::from_millisecond(ms as i64) else {
        return ms;
    };
    let d = t.to_zoned(tz).date();
    d.to_zoned(jiff::tz::TimeZone::UTC)
        .map(|z| z.timestamp().as_millisecond() as f64)
        .unwrap_or(ms)
}

/// `icsDate`: `20261213` (all day) or `20261213T050000Z`.
fn ics_date(ms: f64, all_day: bool) -> String {
    #[allow(clippy::cast_possible_truncation)]
    let Ok(t) = jiff::Timestamp::from_millisecond(ms as i64) else {
        return String::new();
    };
    if all_day {
        t.strftime("%Y%m%d").to_string()
    } else {
        t.strftime("%Y%m%dT%H%M%SZ").to_string()
    }
}

/// vCard and iCalendar lines folded at 75 octets, never inside a UTF-8 character (`fold`).
fn fold(line: &str) -> String {
    let b = line.as_bytes();
    if b.len() <= 75 {
        return line.to_string();
    }
    let mut out: Vec<String> = Vec::new();
    let mut start = 0;
    while start < b.len() {
        let mut end = (start + if out.is_empty() { 75 } else { 74 }).min(b.len());
        while end < b.len() && b.get(end).is_some_and(|x| x & 0xc0 == 0x80) {
            end -= 1;
        }
        let part = String::from_utf8_lossy(b.get(start..end).unwrap_or(&[])).into_owned();
        out.push(if out.is_empty() {
            part
        } else {
            format!(" {part}")
        });
        start = end;
    }
    out.join("\r\n")
}

pub(crate) fn vcf(rows: &[Row]) -> Made {
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        let c = &r.data;
        let n = match c.get("name") {
            Some(Value::String(s)) => json!({ "display": s }),
            Some(Value::Object(o)) => Value::Object(o.clone()),
            _ => json!({}),
        };
        let display = n
            .get("display")
            .filter(|v| crate::web::truthy(v))
            .map(|v| js_string(Some(v)))
            .unwrap_or_else(|| {
                let j: Vec<String> = ["given", "family"]
                    .iter()
                    .filter_map(|k| n.get(*k))
                    .filter(|v| crate::web::truthy(v))
                    .map(|v| js_string(Some(v)))
                    .collect();
                if j.is_empty() {
                    "(no name)".into()
                } else {
                    j.join(" ")
                }
            });
        let mut lines = vec![
            "BEGIN:VCARD".to_string(),
            "VERSION:3.0".into(),
            // 0.36.2 (K2): a contact another app made keeps that app's UID
            format!(
                "UID:{}",
                esc_s(
                    c.get("uid")
                        .and_then(Value::as_str)
                        .filter(|u| !u.is_empty())
                        .unwrap_or(&r.id)
                )
            ),
            format!("FN:{}", esc_s(&display)),
            format!(
                "N:{};{};{};{};{}",
                esc(n.get("family")),
                esc(n.get("given")),
                esc(n.get("middle")),
                esc(n.get("prefix")),
                esc(n.get("suffix"))
            ),
        ];
        for p in c
            .get("phones")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let ph = if p.is_string() {
                json!({ "number": p })
            } else {
                p.clone()
            };
            let t = ph
                .get("type")
                .filter(|v| crate::web::truthy(v))
                .cloned()
                .unwrap_or(json!("cell"));
            lines.push(format!(
                "TEL;TYPE={}:{}",
                param(Some(&t)),
                esc(ph.get("number"))
            ));
        }
        for e in c
            .get("emails")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let em = if e.is_string() {
                json!({ "address": e })
            } else {
                e.clone()
            };
            let t = em
                .get("type")
                .filter(|v| crate::web::truthy(v))
                .cloned()
                .unwrap_or(json!("home"));
            lines.push(format!(
                "EMAIL;TYPE={}:{}",
                param(Some(&t)),
                esc(em.get("address"))
            ));
        }
        for a in c
            .get("addresses")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let t = a
                .get("type")
                .filter(|v| crate::web::truthy(v))
                .cloned()
                .unwrap_or(json!("home"));
            lines.push(format!(
                "ADR;TYPE={}:;;{};{};{};{};{}",
                param(Some(&t)),
                esc(a.get("street")),
                esc(a.get("city")),
                esc(a.get("region")),
                esc(a.get("postcode")),
                esc(a.get("country"))
            ));
        }
        for (k, tag) in [("org", "ORG"), ("birthday", "BDAY"), ("notes", "NOTE")] {
            if c.get(k).is_some_and(crate::web::truthy) {
                lines.push(format!("{tag}:{}", esc(c.get(k))));
            }
        }
        for g in c
            .get("groups")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            lines.push(format!("CATEGORIES:{}", esc(Some(g))));
        }
        lines.push("END:VCARD".into());
        out.extend(lines.iter().map(|l| fold(l)));
    }
    Made {
        bytes: format!("{}\r\n", out.join("\r\n")).into_bytes(),
        kind: "text/vcard; charset=utf-8",
        ext: "vcf",
    }
}

/// A calendar file (`ics`), with a name for a subscribed calendar.
pub fn ics(rows: &[Row], name: Option<&str>) -> Made {
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".into(),
        "PRODID:-//Plenty//Plenty Connect//EN".into(),
    ];
    if let Some(n) = name {
        lines.push(format!("X-WR-CALNAME:{}", esc_s(n)));
        lines.push("REFRESH-INTERVAL;VALUE=DURATION:PT1H".into());
        lines.push("X-PUBLISHED-TTL:PT1H".into());
    }
    let real_now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0);
    for r in rows {
        let e = &r.data;
        let num = |k: &str| {
            e.get(k)
                .filter(|v| !v.is_null())
                .map(crate::jsstr::js_number)
        };
        let all_day = e.get("allDay").is_some_and(crate::web::truthy);
        let tz = e.get("tz").and_then(Value::as_str);
        let start = num("start").unwrap_or(f64::NAN);
        lines.push("BEGIN:VEVENT".into());
        // 0.36.2 (K2): an event another app made keeps that app's UID
        lines.push(match e.get("uid").and_then(Value::as_str) {
            Some(u) if !u.is_empty() => format!("UID:{}", esc_s(u)),
            _ => format!("UID:{}@plenty", esc_s(&r.id)),
        });
        lines.push(format!(
            "DTSTAMP:{}",
            ics_date(num("updated").unwrap_or(real_now), false)
        ));
        let first = if all_day {
            all_day_day(start, tz)
        } else {
            start
        };
        lines.push(if all_day {
            format!("DTSTART;VALUE=DATE:{}", ics_date(first, true))
        } else {
            format!("DTSTART:{}", ics_date(start, false))
        });
        if all_day {
            let end = all_day_day(num("end").unwrap_or(start), tz);
            lines.push(format!(
                "DTEND;VALUE=DATE:{}",
                ics_date(end.max(first) + DAY as f64, true)
            ));
        } else if let Some(end) = num("end").filter(|e| *e != 0.0 && !e.is_nan()) {
            lines.push(format!("DTEND:{}", ics_date(end, false)));
        }
        lines.push(format!("SUMMARY:{}", esc(e.get("title"))));
        if e.get("location").is_some_and(crate::web::truthy) {
            lines.push(format!("LOCATION:{}", esc(e.get("location"))));
        }
        if e.get("notes").is_some_and(crate::web::truthy) {
            lines.push(format!("DESCRIPTION:{}", esc(e.get("notes"))));
        }
        if let Some(rr) = e.get("rrule").and_then(Value::as_str).filter(|r| {
            !r.is_empty()
                && r.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "=;,:+-".contains(c))
        }) {
            lines.push(format!("RRULE:{rr}"));
        }
        if e.get("calendar").is_some_and(crate::web::truthy) {
            lines.push(format!("CATEGORIES:{}", esc(e.get("calendar"))));
        }
        lines.push("END:VEVENT".into());
    }
    lines.push("END:VCALENDAR".into());
    Made {
        bytes: format!(
            "{}\r\n",
            lines
                .iter()
                .map(|l| fold(l))
                .collect::<Vec<_>>()
                .join("\r\n")
        )
        .into_bytes(),
        kind: "text/calendar; charset=utf-8",
        ext: "ics",
    }
}

fn crc32(b: &[u8]) -> u32 {
    let mut c: u32 = 0xffff_ffff;
    for x in b {
        c ^= u32::from(*x);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    c ^ 0xffff_ffff
}

/// WinZip AES-256 (AE-2) for one entry (`aesEntry`): salt | check | AES-256-CTR data | HMAC-SHA1 (10).
fn aes_entry(bytes: &[u8], password: &str) -> Vec<u8> {
    use aes::cipher::{BlockEncrypt, KeyInit};
    use hmac::Mac;
    use unicode_normalization::UnicodeNormalization;
    let salt = plenty_crypto::keys::random_bytes(16);
    let pass: String = password.nfc().collect();
    let mut k = [0u8; 66];
    pbkdf2::pbkdf2_hmac::<sha1::Sha1>(pass.as_bytes(), &salt, 1000, &mut k);
    let (enc_key, rest) = k.split_at(32);
    let (mac_key, check) = rest.split_at(32);
    let cipher = aes::Aes256::new_from_slice(enc_key).ok();
    let mut out = Vec::with_capacity(bytes.len());
    for (i, chunk) in bytes.chunks(16).enumerate() {
        let mut block = [0u8; 16];
        let mut n = (i as u128) + 1;
        for b in block.iter_mut().take(8) {
            *b = (n % 256) as u8;
            n /= 256;
        }
        #[allow(deprecated)]
        let mut ga = aes::cipher::generic_array::GenericArray::from(block);
        if let Some(c) = &cipher {
            c.encrypt_block(&mut ga);
        }
        out.extend(chunk.iter().zip(ga.iter()).map(|(a, b)| a ^ b));
    }
    let mut mac = <hmac::Hmac<sha1::Sha1> as Mac>::new_from_slice(mac_key).ok();
    let tag = mac.as_mut().map(|m| {
        m.update(&out);
        m.clone().finalize().into_bytes().to_vec()
    });
    let mut all = salt;
    all.extend_from_slice(check);
    all.extend(out);
    all.extend(tag.unwrap_or_default().into_iter().take(10));
    all
}

/// A .zip of `files` (stored); with a password every file is encrypted with AES-256 (`zip`).
pub fn zip(files: &[(String, Vec<u8>)], password: Option<&str>) -> Vec<u8> {
    let aes = password.is_some();
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    let le16 = |v: &mut Vec<u8>, x: u16| v.extend_from_slice(&x.to_le_bytes());
    let le32 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
    for (name, bytes) in files {
        let nb = name.as_bytes();
        let crc = if aes { 0 } else { crc32(bytes) };
        let data = match password {
            Some(p) => aes_entry(bytes, p),
            None => bytes.clone(),
        };
        let ex: Vec<u8> = if aes {
            vec![0x01, 0x99, 7, 0, 2, 0, b'A', b'E', 3, 0, 0]
        } else {
            Vec::new()
        };
        let flags: u16 = 0x0800 | u16::from(aes);
        let method: u16 = if aes { 99 } else { 0 };
        let version: u16 = if aes { 51 } else { 20 };
        let offset = u32::try_from(out.len()).unwrap_or(u32::MAX);
        let (dl, bl, nl, el) = (
            u32::try_from(data.len()).unwrap_or(u32::MAX),
            u32::try_from(bytes.len()).unwrap_or(u32::MAX),
            u16::try_from(nb.len()).unwrap_or(u16::MAX),
            u16::try_from(ex.len()).unwrap_or(0),
        );
        le32(&mut out, 0x0403_4b50);
        le16(&mut out, version);
        le16(&mut out, flags);
        le16(&mut out, method);
        le32(&mut out, 0);
        le32(&mut out, crc);
        le32(&mut out, dl);
        le32(&mut out, bl);
        le16(&mut out, nl);
        le16(&mut out, el);
        out.extend_from_slice(nb);
        out.extend_from_slice(&ex);
        out.extend_from_slice(&data);
        le32(&mut central, 0x0201_4b50);
        le16(&mut central, version);
        le16(&mut central, version);
        le16(&mut central, flags);
        le16(&mut central, method);
        le32(&mut central, 0);
        le32(&mut central, crc);
        le32(&mut central, dl);
        le32(&mut central, bl);
        le16(&mut central, nl);
        le16(&mut central, el);
        // comment length, disk number, internal and external attributes: 10 bytes (it was 12, so the name sat two bytes late)
        central.extend_from_slice(&[0; 10]);
        le32(&mut central, offset);
        central.extend_from_slice(nb);
        central.extend_from_slice(&ex);
    }
    let cd_at = u32::try_from(out.len()).unwrap_or(u32::MAX);
    let cd_len = u32::try_from(central.len()).unwrap_or(u32::MAX);
    out.extend(central);
    let n = u16::try_from(files.len()).unwrap_or(u16::MAX);
    le32(&mut out, 0x0605_4b50);
    le16(&mut out, 0);
    le16(&mut out, 0);
    le16(&mut out, n);
    le16(&mut out, n);
    le32(&mut out, cd_len);
    le32(&mut out, cd_at);
    le16(&mut out, 0);
    out
}

/// The files in a stored .zip (`unzipStored`).
fn unzip_stored(buf: &[u8]) -> Vec<(String, Vec<u8>)> {
    let rd16 = |at: usize| {
        buf.get(at..at + 2)
            .and_then(|b| <[u8; 2]>::try_from(b).ok())
            .map_or(0, |b| u16::from_le_bytes(b) as usize)
    };
    let rd32 = |at: usize| {
        buf.get(at..at + 4)
            .and_then(|b| <[u8; 4]>::try_from(b).ok())
            .map_or(0, |b| u32::from_le_bytes(b) as usize)
    };
    let mut files = Vec::new();
    let mut at = 0;
    while at + 30 <= buf.len() && rd32(at) == 0x0403_4b50 {
        let size = rd32(at + 18);
        let name_len = rd16(at + 26);
        let extra = rd16(at + 28);
        let start = at + 30 + name_len + extra;
        let name = String::from_utf8_lossy(buf.get(at + 30..at + 30 + name_len).unwrap_or(&[]))
            .into_owned();
        files.push((
            name,
            buf.get(start..start + size)
                .map(<[u8]>::to_vec)
                .unwrap_or_default(),
        ));
        at = start + size;
    }
    files
}

/// A safe path inside a zip (`safePath`).
fn safe_path(p: Option<&Value>, fallback: &str) -> String {
    let s = if p.is_some_and(|v| !v.is_null()) {
        js_string(p)
    } else {
        String::new()
    };
    let parts: Vec<String> = s
        .split('/')
        .map(|x| {
            crate::jsstr::js_trim(
                &x.chars()
                    .map(|c| {
                        if "\\:*?\"<>|".contains(c) || u32::from(c) < 0x20 {
                            '_'
                        } else {
                            c
                        }
                    })
                    .collect::<String>(),
            )
            .to_string()
        })
        .filter(|x| !x.is_empty() && x != "." && x != "..")
        .collect();
    if parts.is_empty() {
        fallback.to_string()
    } else {
        parts.join("/")
    }
}

/// `(2.5).toFixed(2)`: ties away from zero on the exact value, as JavaScript does.
fn to_fixed2(x: f64) -> String {
    let exact = format!("{:.60}", x.abs());
    let frac = exact.split_once('.').map(|(_, f)| f).unwrap_or("");
    let tie =
        frac.get(2..3) == Some("5") && frac.get(3..).is_some_and(|r| r.chars().all(|c| c == '0'));
    if tie {
        let up = (x.abs() * 100.0).floor() + 1.0;
        format!("{}{:.2}", if x < 0.0 { "-" } else { "" }, up / 100.0)
    } else {
        format!("{x:.2}")
    }
}

fn pretty_bytes(v: &Value) -> Vec<u8> {
    stringify_pretty(v).into_bytes()
}

fn unique(used: &mut Vec<String>, mut name: String, bump: impl Fn(&str) -> String) -> String {
    while used.contains(&name) {
        name = bump(&name);
    }
    used.push(name.clone());
    name
}

/// Each kind of data as a file (`toDownload`). `get_file`: a file's bytes; `owner_of`: an owner in words.
#[allow(clippy::too_many_lines)]
pub fn to_download(
    coll: &str,
    rows: &[Row],
    get_file: &dyn Fn(&str) -> Option<Vec<u8>>,
    owner_of: &dyn Fn(&str) -> String,
    single: bool,
) -> Made {
    let zipped = |files: Vec<(String, Vec<u8>)>| Made {
        bytes: zip(&files, None),
        kind: "application/zip",
        ext: "zip",
    };
    match coll {
        "contacts" => vcf(rows),
        "events" => ics(rows, None),
        "calls" => {
            let body: Vec<Vec<Value>> = rows
                .iter()
                .map(|r| {
                    let c = &r.data;
                    let g = |k: &str| c.get(k).cloned().unwrap_or(Value::Null);
                    vec![
                        iso(c.get("start")),
                        g("type"),
                        g("number"),
                        g("name"),
                        g("duration"),
                        g("sim"),
                        c.get("note")
                            .filter(|n| n.is_string())
                            .cloned()
                            .unwrap_or(json!("")),
                    ]
                })
                .collect();
            Made {
                bytes: csv(
                    &["Date", "Type", "Number", "Name", "Seconds", "SIM", "Note"],
                    &body,
                )
                .into_bytes(),
                kind: "text/csv; charset=utf-8",
                ext: "csv",
            }
        }
        "todo" => {
            let body: Vec<Vec<Value>> = rows
                .iter()
                .map(|r| {
                    let t = &r.data;
                    let g = |k: &str| t.get(k).cloned().unwrap_or(Value::Null);
                    let due = if t.get("due").is_some_and(crate::web::truthy) {
                        iso(t.get("due"))
                    } else {
                        json!("")
                    };
                    vec![
                        g("list"),
                        g("title"),
                        json!(if t.get("done").is_some_and(crate::web::truthy) {
                            "yes"
                        } else {
                            "no"
                        }),
                        due,
                        g("notes"),
                    ]
                })
                .collect();
            Made {
                bytes: csv(&["List", "To-do", "Done", "Due", "Notes"], &body).into_bytes(),
                kind: "text/csv; charset=utf-8",
                ext: "csv",
            }
        }
        "notes" => {
            let mut used: Vec<String> = Vec::new();
            let mut attached: Vec<(String, String)> = Vec::new();
            let mut files = Vec::new();
            for r in rows {
                let n = &r.data;
                let kind = n.get("kind").and_then(Value::as_str);
                if kind == Some("folder") {
                    continue;
                }
                let path = n.get("path").filter(|v| !v.is_null()).cloned().or_else(|| {
                    (kind == Some("template")).then(|| {
                        json!(format!(
                            ".templates/{}.md",
                            n.get("name")
                                .filter(|v| !v.is_null())
                                .map_or_else(|| r.id.clone(), |v| js_string(Some(v)))
                        ))
                    })
                });
                let mut name = safe_path(path.as_ref(), &format!("{}.md", r.id));
                if !name.to_lowercase().ends_with(".md") {
                    name.push_str(".md");
                }
                let name = unique(&mut used, name, |x| format!("{} (2).md", &x[..x.len() - 3]));
                files.push((
                    name.clone(),
                    js_string(n.get("text").filter(|v| !v.is_null())).into_bytes(),
                ));
                let folder = name
                    .rfind('/')
                    .map_or(String::new(), |i| name[..=i].to_string());
                for f in n
                    .get("files")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let Some(hash) = f.get("hash").and_then(Value::as_str) else {
                        continue;
                    };
                    let mut path = format!(
                        "{folder}.attachments/{}",
                        safe_path(f.get("name"), hash).replace('/', "_")
                    );
                    if attached.iter().any(|(p, h)| *p == path && h == hash) {
                        continue;
                    }
                    while attached.iter().any(|(p, _)| *p == path) {
                        path = match path.rfind('.').filter(|i| {
                            path[i + 1..].chars().all(|c| c.is_ascii_alphanumeric())
                                && !path[i + 1..].is_empty()
                                && !path[*i..].contains('/')
                        }) {
                            Some(i) => format!("{} (2){}", &path[..i], &path[i..]),
                            None => format!("{path} (2)"),
                        };
                    }
                    let Some(bytes) = get_file(hash) else {
                        continue;
                    };
                    attached.push((path.clone(), hash.to_string()));
                    files.push((path, bytes));
                }
            }
            zipped(files)
        }
        "weather" => {
            let mut used: Vec<String> = Vec::new();
            let mut files = Vec::new();
            for r in rows {
                let kind = match r.data.get("kind").and_then(Value::as_str) {
                    Some("places") => "places",
                    Some("settings") => "settings",
                    _ => continue,
                };
                let mut folder = if single {
                    String::new()
                } else {
                    format!(
                        "{}/",
                        safe_path(Some(&json!(owner_of(&r.owner))), "Someone").replace('/', "_")
                    )
                };
                let mut name = format!("{folder}{kind}.json");
                while used.contains(&name) {
                    folder = if folder.is_empty() {
                        String::new()
                    } else {
                        format!("{} (2)/", &folder[..folder.len() - 1])
                    };
                    name = format!("{folder}{kind}.json");
                    if folder.is_empty() {
                        break;
                    }
                }
                used.push(name.clone());
                files.push((name, pretty_bytes(&r.data)));
            }
            zipped(files)
        }
        "recordings" => {
            let mut used: Vec<String> = Vec::new();
            let mut files = Vec::new();
            for r in rows {
                let Some(bytes) = r
                    .data
                    .get("file")
                    .and_then(Value::as_str)
                    .filter(|f| !f.is_empty())
                    .and_then(get_file)
                else {
                    continue;
                };
                let ext: String = js_string(r.data.get("ext").filter(|v| crate::web::truthy(v)))
                    .chars()
                    .filter(char::is_ascii_alphanumeric)
                    .take(5)
                    .collect();
                let ext = if ext.is_empty() {
                    "m4a".to_string()
                } else {
                    ext
                };
                let name = format!("{}.{ext}", safe_path(r.data.get("name"), &r.id));
                let name = unique(&mut used, name, |x| match x.rfind('.') {
                    Some(i) => format!("{} (2){}", &x[..i], &x[i..]),
                    None => format!("{x} (2)"),
                });
                files.push((name, bytes));
            }
            let list: Vec<Value> = rows
                .iter()
                .map(|r| with_first("id", json!(r.id), &r.data))
                .collect();
            files.push(("recordings.json".into(), pretty_bytes(&json!(list))));
            zipped(files)
        }
        "wallet" => {
            let mut used: Vec<String> = Vec::new();
            let mut files = Vec::new();
            let mut list = Vec::new();
            for r in rows {
                let folder = unique(
                    &mut used,
                    safe_path(r.data.get("name"), &r.id).replace('/', "_"),
                    |x| format!("{x} (2)"),
                );
                let mut entry = with_first("id", json!(r.id), &r.data);
                for (key, name) in [
                    ("front", "front.jpg"),
                    ("back", "back.jpg"),
                    ("pass", "pass.pkpass"),
                ] {
                    let Some(bytes) = r
                        .data
                        .get(key)
                        .filter(|v| crate::web::truthy(v))
                        .and_then(Value::as_str)
                        .and_then(get_file)
                    else {
                        continue;
                    };
                    files.push((format!("{folder}/{name}"), bytes));
                    crate::json::set(
                        &mut entry,
                        &format!("{key}File"),
                        json!(format!("{folder}/{name}")),
                    );
                }
                list.push(entry);
            }
            files.push(("wallet.json".into(), pretty_bytes(&json!(list))));
            zipped(files)
        }
        // 0.34.0: Plenty Code Scanner's records as they are, with the pictures they use (centre pictures, by hash)
        "codes" => {
            let mut files = Vec::new();
            let mut pictures = Map::new();
            for r in rows {
                for h in crate::records::file_hashes_in(&r.data) {
                    if pictures.contains_key(&h) {
                        continue;
                    }
                    if let Some(bytes) = get_file(&h) {
                        let name = format!(
                            "pictures/{}.{}",
                            h.get(..16).unwrap_or(&h),
                            picture_ext(&bytes)
                        );
                        files.push((name.clone(), bytes));
                        pictures.insert(h, json!(name));
                    }
                }
            }
            let list: Vec<Value> = rows
                .iter()
                .map(|r| with_first("id", json!(r.id), &r.data))
                .collect();
            files.push((
                "codes.json".into(),
                pretty_bytes(
                    &json!({ "app": "Plenty Code Scanner", "codes": list, "pictures": pictures }),
                ),
            ));
            zipped(files)
        }
        "recipes" => {
            let mut used: Vec<String> = Vec::new();
            let mut files = Vec::new();
            let mut list = Vec::new();
            for r in rows {
                let mut entry = with_first("id", json!(r.id), &r.data);
                if let Some(bytes) = r
                    .data
                    .get("photoFile")
                    .filter(|v| crate::web::truthy(v))
                    .and_then(Value::as_str)
                    .and_then(get_file)
                {
                    let name = unique(
                        &mut used,
                        safe_path(r.data.get("name"), &r.id).replace('/', "_"),
                        |x| format!("{x} (2)"),
                    );
                    files.push((format!("photos/{name}.jpg"), bytes));
                    crate::json::set(&mut entry, "photo", json!(format!("photos/{name}.jpg")));
                }
                if let Some(m) = entry.as_object_mut() {
                    m.shift_remove("photoFile");
                }
                list.push(entry);
            }
            files.push((
                "recipes.json".into(),
                pretty_bytes(&json!({ "app": "Plenty Recipes", "recipes": list })),
            ));
            zipped(files)
        }
        "plants" => {
            let mut used: Vec<String> = Vec::new();
            let mut files: Vec<(String, Vec<u8>)> = Vec::new();
            let mut list = Vec::new();
            let mut photo =
                |hash: Option<&str>, base: &str, files: &mut Vec<(String, Vec<u8>)>| -> String {
                    let Some(bytes) = hash.filter(|h| !h.is_empty()).and_then(get_file) else {
                        return String::new();
                    };
                    let mut name = base.to_string();
                    let mut n = 2;
                    while used.contains(&name) {
                        name = format!("{base} ({n})");
                        n += 1;
                    }
                    used.push(name.clone());
                    files.push((format!("photos/{name}.jpg"), bytes));
                    format!("photos/{name}.jpg")
                };
            for r in rows {
                let base = safe_path(r.data.get("name"), &r.id).replace('/', "_");
                let mut entry = with_first("id", json!(r.id), &r.data);
                let photos: Vec<Value> = r
                    .data
                    .get("photos")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|h| photo(h.as_str(), &base, &mut files))
                    .filter(|p| !p.is_empty())
                    .map(Value::String)
                    .collect();
                let log: Vec<Value> = r
                    .data
                    .get("log")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|l| match l.get("photo").filter(|p| crate::web::truthy(p)) {
                        Some(p) => {
                            let kind = l
                                .get("kind")
                                .filter(|v| !v.is_null())
                                .map_or_else(|| "journal".to_string(), |v| js_string(Some(v)));
                            let mut l2 = l.clone();
                            crate::json::set(
                                &mut l2,
                                "photo",
                                json!(photo(p.as_str(), &format!("{base} {kind}"), &mut files)),
                            );
                            l2
                        }
                        None => l.clone(),
                    })
                    .collect();
                crate::json::set(&mut entry, "photos", json!(photos));
                crate::json::set(&mut entry, "log", json!(log));
                list.push(entry);
            }
            files.push((
                "plants.json".into(),
                pretty_bytes(&json!({ "app": "Plenty Plants", "plants": list })),
            ));
            zipped(files)
        }
        "warranties" => warranties(rows, get_file, owner_of),
        // Plenty News: every record (sealed logins as they came), and the feeds as OPML for any reader
        "news" => {
            let list: Vec<Value> = rows
                .iter()
                .map(|r| with_first("id", json!(r.id), &r.data))
                .collect();
            let pairs: Vec<(String, Value)> = rows
                .iter()
                .map(|r| (r.id.clone(), r.data.clone()))
                .collect();
            zipped(vec![
                (
                    "news.json".into(),
                    pretty_bytes(&json!({ "app": "Plenty News", "records": list })),
                ),
                ("news.opml".into(), crate::news::opml(&pairs).into_bytes()),
            ])
        }
        "pricetracker" => {
            let things: Vec<Value> = rows
                .iter()
                .filter(|r| r.data.get("kind").and_then(Value::as_str) == Some("thing"))
                .map(|r| r.data.clone())
                .collect();
            Made {
                bytes: pretty_bytes(
                    &json!({ "app": "pricetracker", "version": 1, "things": things }),
                ),
                kind: "application/json",
                ext: "json",
            }
        }
        "budget" => {
            let mut photos = Vec::new();
            let out: Vec<Value> = rows
                .iter()
                .map(|r| {
                    let mut d = with_first("id", json!(r.id), &r.data);
                    if r.data.get("_kind").and_then(Value::as_str) == Some("receipt") {
                        if let Some(fs) = r.data.get("files").and_then(Value::as_array) {
                            let mapped: Vec<Value> = fs
                                .iter()
                                .enumerate()
                                .map(|(i, f)| {
                                    let mut f2 = f.clone();
                                    if let Some(m) = f2.as_object_mut() {
                                        m.shift_remove("hash");
                                    }
                                    let Some(bytes) =
                                        f.get("hash").and_then(Value::as_str).and_then(get_file)
                                    else {
                                        return f2;
                                    };
                                    let ext = match f.get("mime").and_then(Value::as_str) {
                                        Some("image/jpeg") => "jpg",
                                        Some("image/png") => "png",
                                        Some("image/webp") => "webp",
                                        _ => "bin",
                                    };
                                    let safe: String =
                                        r.id.chars()
                                            .map(|c| {
                                                if c.is_ascii_alphanumeric() || "_.-".contains(c) {
                                                    c
                                                } else {
                                                    '_'
                                                }
                                            })
                                            .take(100)
                                            .collect();
                                    let path = format!("receipt-photos/{safe}-{}.{ext}", i + 1);
                                    photos.push((path.clone(), bytes));
                                    crate::json::set(&mut f2, "path", json!(path));
                                    f2
                                })
                                .collect();
                            crate::json::set(&mut d, "files", json!(mapped));
                        }
                    }
                    d
                })
                .collect();
            let body = pretty_bytes(&json!(out));
            if photos.is_empty() {
                Made {
                    bytes: body,
                    kind: "application/json",
                    ext: "json",
                }
            } else {
                let mut files = vec![("budget.json".to_string(), body)];
                files.extend(photos);
                zipped(files)
            }
        }
        _ => {
            let list: Vec<Value> = rows
                .iter()
                .map(|r| with_first("id", json!(r.id), &r.data))
                .collect();
            Made {
                bytes: pretty_bytes(&json!(list)),
                kind: "application/json",
                ext: "json",
            }
        }
    }
}

/// A picture's extension from its first bytes (Code Scanner's centre pictures).
fn picture_ext(b: &[u8]) -> &'static str {
    if b.starts_with(b"\x89PNG") {
        "png"
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "jpg"
    } else if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP".as_slice()) {
        "webp"
    } else if b.starts_with(b"<svg") || b.starts_with(b"<?xml") {
        "svg"
    } else {
        "bin"
    }
}

/// Plenty Warranty's own backup and a spreadsheet in Warracker's columns.
fn warranties(
    rows: &[Row],
    get_file: &dyn Fn(&str) -> Option<Vec<u8>>,
    owner_of: &dyn Fn(&str) -> String,
) -> Made {
    let list: Vec<&Row> = rows
        .iter()
        .filter(|r| {
            r.data
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("warranty")
                == "warranty"
        })
        .collect();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut done: Vec<String> = Vec::new();
    let ext = |a: &Value| -> String {
        let name = js_string(a.get("name").filter(|v| !v.is_null()));
        let from = name.rsplit('.').next().unwrap_or("").to_lowercase();
        if name.contains('.')
            && (1..=5).contains(&from.len())
            && from
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        {
            return from;
        }
        match a.get("mime").and_then(Value::as_str) {
            Some("image/jpeg") => "jpg",
            Some("image/png") => "png",
            Some("image/webp") => "webp",
            Some("application/pdf") => "pdf",
            Some("text/plain") => "txt",
            _ => "bin",
        }
        .into()
    };
    let mut take = |a: &Value, files: &mut Vec<(String, Vec<u8>)>| -> Value {
        let id: String = js_string(a.get("id").filter(|v| !v.is_null()))
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .take(36)
            .collect();
        let path = format!(
            "files/{}.{}",
            if id.is_empty() { "file".into() } else { id },
            ext(a)
        );
        let mut out = a.clone();
        if let Some(m) = out.as_object_mut() {
            m.shift_remove("hash");
            m.insert("path".into(), json!(path));
        }
        if !done.contains(&path) {
            if let Some(bytes) = a.get("hash").and_then(Value::as_str).and_then(get_file) {
                files.push((path.clone(), bytes));
                done.push(path);
            }
        }
        out
    };
    let mut out = Vec::new();
    for r in &list {
        let w = &r.data;
        let mut e = w.as_object().cloned().unwrap_or_default();
        e.insert("id".into(), json!(r.id));
        e.insert("share".into(), json!(r.share));
        let fs: Vec<Value> = w
            .get("files")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|a| take(a, &mut files))
            .collect();
        e.insert("files".into(), json!(fs));
        let claims: Vec<Value> = w
            .get("claims")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|c| {
                let mut c2 = c.clone();
                let cf: Vec<Value> = c
                    .get("files")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|a| take(a, &mut files))
                    .collect();
                crate::json::set(&mut c2, "files", json!(cf));
                c2
            })
            .collect();
        e.insert("claims".into(), json!(claims));
        out.push(Value::Object(e));
    }
    // 0.31.0: receipts kept on their own (`kind: "receipt"`, Warranty 0.21.0), each with its file; the backup's
    // shape (`receipts` beside `warranties`, which Warranty 0.20.4 ignores)
    let mut receipts = Vec::new();
    for r in rows
        .iter()
        .filter(|r| r.data.get("kind").and_then(Value::as_str) == Some("receipt"))
    {
        let mut e = r.data.as_object().cloned().unwrap_or_default();
        e.insert("id".into(), json!(r.id));
        e.insert("share".into(), json!(r.share));
        if let Some(f) = r.data.get("file").filter(|v| v.is_object()) {
            e.insert("file".into(), take(f, &mut files));
        }
        receipts.push(Value::Object(e));
    }
    files.push((
        "warranties.json".into(),
        pretty_bytes(&json!({ "app": "warranty", "version": 1, "warranties": out })),
    ));
    if !receipts.is_empty() {
        files.push((
            "receipts.json".into(),
            pretty_bytes(&json!({ "app": "warranty", "version": 1, "receipts": receipts })),
        ));
    }
    let list2 = |v: Option<&Value>| -> Value {
        match v.and_then(Value::as_array) {
            Some(a) if a.iter().any(|x| js_string(Some(x)).contains(',')) => {
                json!(crate::json::stringify(&json!(a)))
            }
            Some(a) => json!(a
                .iter()
                .map(|x| js_string(Some(x)))
                .collect::<Vec<_>>()
                .join(",")),
            None => json!(""),
        }
    };
    let yes = |b: bool| json!(if b { "TRUE" } else { "FALSE" });
    let head = [
        "ProductName",
        "PurchaseDate",
        "WarrantyDurationYears",
        "WarrantyDurationMonths",
        "WarrantyDurationDays",
        "ExpirationDate",
        "IsLifetime",
        "PurchasePrice",
        "SerialNumber",
        "ProductURL",
        "Vendor",
        "Tags",
        "Notes",
        "Currency",
        "ModelNumber",
        "WarrantyType",
        "Brand",
        "Category",
        "Archived",
        "Owner",
    ];
    let sheet: Vec<Vec<Value>> = list
        .iter()
        .map(|r| {
            let w = &r.data;
            let g = |k: &str| w.get(k).cloned().unwrap_or(Value::Null);
            let life = w.get("lifetime").is_some_and(crate::web::truthy);
            let dur = |k: &str| {
                if life {
                    json!("")
                } else {
                    w.get(k)
                        .filter(|v| !v.is_null())
                        .cloned()
                        .unwrap_or(json!(0))
                }
            };
            let expires = if w.get("expires").and_then(Value::as_str) == Some("lifetime") {
                json!("")
            } else {
                w.get("expires")
                    .filter(|v| !v.is_null())
                    .cloned()
                    .unwrap_or(json!(""))
            };
            let price = w
                .get("price")
                .and_then(Value::as_f64)
                .filter(|_| w.get("price").is_some_and(Value::is_number))
                .map_or(json!(""), |p| json!(to_fixed2(p)));
            vec![
                g("name"),
                g("purchaseDate"),
                dur("years"),
                dur("months"),
                dur("days"),
                expires,
                yes(life),
                price,
                list2(w.get("serials")),
                g("url"),
                g("vendor"),
                list2(w.get("tags")),
                g("notes"),
                g("currency"),
                g("model"),
                g("type"),
                g("brand"),
                g("category"),
                yes(w.get("archived").is_some_and(crate::web::truthy)),
                json!(owner_of(&r.owner)),
            ]
        })
        .collect();
    files.push(("warranties.csv".into(), csv(&head, &sheet).into_bytes()));
    Made {
        bytes: zip(&files, None),
        kind: "application/zip",
        ext: "zip",
    }
}

fn gb_of(n: f64) -> String {
    format!(
        "{} GB",
        crate::json::js_double((n / GB * 10.0).round() / 10.0)
    )
}

/// Music's own things for a person, or everyone (`music.personData`).
fn music_person_data(s: &Store, person: &str) -> Result<Value, HttpError> {
    let house = s.house()?.unwrap_or(Value::Null);
    let m = house.get("music").cloned().unwrap_or(json!({}));
    let servers: Vec<Value> = m
        .get("servers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let requests: Vec<Value> = m
        .get("requests")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let names: Map<String, Value> = s
        .people()?
        .into_iter()
        .map(|p| (p.id, Value::String(p.name)))
        .collect();
    let out_req = |r: &Value| {
        let who = r
            .get("person")
            .and_then(Value::as_str)
            .and_then(|p| names.get(p).cloned())
            .unwrap_or(json!(""));
        let g = |k: &str| r.get(k).cloned().unwrap_or(Value::Null);
        json!({ "id": g("id"), "kind": g("kind"), "title": g("title"), "artist": g("artist"), "album": g("album"), "status": g("status"), "message": g("message"), "at": js_string(r.get("at")), "who": who })
    };
    let links_of = |p: &str| -> Vec<Value> {
        servers
            .iter()
            .filter_map(|x| x.get("links").and_then(|l| l.get(p)).filter(|v| crate::web::truthy(v)).map(|u| json!({ "server": x.get("name").cloned().unwrap_or(Value::Null), "kind": x.get("kind").cloned().unwrap_or(Value::Null), "user": u })))
            .collect()
    };
    let now_playing = |p: &str| -> Result<Vec<Value>, HttpError> {
        s.db.execute(
            "DELETE FROM nowplaying WHERE person = ? AND at < ?",
            rusqlite::params![p, s.clock.now() - 7 * DAY],
        )?;
        let mut st = s
            .db
            .prepare("SELECT device, at, data FROM nowplaying WHERE person = ? ORDER BY at DESC")?;
        let rows: Vec<(String, Vec<u8>)> = st
            .query_map(rusqlite::params![p], |r| Ok((r.get(0)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|(d, b)| {
                plenty_crypto::atrest::open(s.key(), &b, &format!("nowplaying/{p}/{d}"))
                    .ok()
                    .and_then(|x| serde_json::from_slice::<Value>(&x).ok())
                    .map(crate::json::js_numbers)
            })
            .collect())
    };
    if person == "*" {
        let mut np = Map::new();
        let mut sl = Map::new();
        for p in s.people()? {
            let v = now_playing(&p.id)?;
            if !v.is_empty() {
                np.insert(p.id.clone(), json!(v));
            }
            let l = links_of(&p.id);
            if !l.is_empty() {
                sl.insert(p.id.clone(), json!(l));
            }
        }
        return Ok(
            json!({ "finds": m.get("finds").cloned().unwrap_or(json!({})), "requests": requests.iter().map(out_req).collect::<Vec<_>>(), "nowPlaying": np, "serverLinks": sl }),
        );
    }
    Ok(json!({
        "finds": m.get("finds").and_then(|f| f.get(person)).cloned().unwrap_or(json!([])),
        "requests": requests.iter().filter(|r| r.get("person").and_then(Value::as_str) == Some(person)).map(out_req).collect::<Vec<_>>(),
        "nowPlaying": now_playing(person)?,
        "serverLinks": links_of(person),
    }))
}

/// The rows of one kind a download takes (`rowsFor`).
fn rows_for(s: &Store, coll: &str, person: &str) -> Result<Vec<Row>, HttpError> {
    if coll == "music" {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (r, d) in s.all_live(coll)? {
        if person != "*" && r.owner != person {
            continue;
        }
        let id = if coll == "budget" {
            crate::budget::budget_app_id(&r.id)
        } else {
            r.id.clone()
        };
        let data = if coll == "recordings" && !(person != "*" && r.owner == person) {
            crate::sync::data_for("*", coll, &r.owner, d, true)
        } else {
            d
        };
        out.push(Row {
            id,
            owner: r.owner,
            share: r.share,
            data,
        });
    }
    Ok(out)
}

fn size_of(
    s: &Store,
    coll: &str,
    rows: &[Row],
    hashes: &mut Vec<String>,
) -> Result<f64, HttpError> {
    if !FILE_COLLS.contains(&coll) {
        return Ok(0.0);
    }
    let mut total = 0.0;
    for r in rows {
        #[allow(clippy::cast_precision_loss)]
        {
            total += crate::json::stringify(&r.data).len() as f64;
        }
        for h in crate::records::file_hashes_in(&r.data) {
            if !hashes.contains(&h) {
                #[allow(clippy::cast_precision_loss)]
                {
                    total += s.file_info(&h)?.map_or(0.0, |f| f.size as f64);
                }
                hashes.push(h);
            }
        }
    }
    Ok(total)
}

/// Builds a download (`download`): one kind, or everything; with a password, an encrypted .zip.
pub fn download(
    c: &Ctx,
    s: &mut Store,
    coll: &str,
    person: &str,
    password: Option<&str>,
    by: Option<&str>,
) -> Result<Answer, HttpError> {
    let known = crate::join::COLLECTIONS.contains(&coll) || coll == "music";
    if coll != "all" && (!known || coll == "mailsettings") {
        return Err(HttpError::new(
            404,
            "not-found",
            "There is no data of that kind to download.",
        ));
    }
    if person != "*" && s.person(person)?.is_none() {
        return Err(HttpError::new(
            404,
            "not-found",
            "That person isn't on this server.",
        ));
    }
    let now = c.app.clock.now();
    let day = crate::nightly::stamp(now);
    let names: Map<String, Value> = s
        .people()?
        .into_iter()
        .map(|p| (p.id, Value::String(p.name)))
        .collect();
    let owner_of = |o: &str| -> String {
        match o {
            HOUSEHOLD => "The household".into(),
            "ha" => "Home Assistant".into(),
            other => names
                .get(other)
                .and_then(Value::as_str)
                .unwrap_or("Someone")
                .to_string(),
        }
    };
    let get_file = |h: &str| -> Option<Vec<u8>> {
        let f = s.file_info(h).ok()??;
        s.read_file_part(h, 0, f.size).ok()
    };
    let max = c.app.download_max.min(4.0 * GB - 1.0);
    let too_big = |total: f64| -> Result<(), HttpError> {
        if (if password.is_some() {
            total * 2.0
        } else {
            total
        }) > max
        {
            return Err(HttpError::new(
                413,
                "too-big",
                format!(
                    "That download would be {}, more than the server makes in one go ({}). Download one person's at a time, or ask whoever runs the server to raise PLENTY_DOWNLOAD_MAX_GB.",
                    gb_of(total),
                    gb_of(c.app.download_max)
                ),
            ));
        }
        Ok(())
    };
    let build = |coll: &str, rows: &[Row]| -> Result<Made, HttpError> {
        if coll == "music" {
            return Ok(Made {
                bytes: pretty_bytes(&music_person_data(s, person)?),
                kind: "application/json",
                ext: "json",
            });
        }
        Ok(to_download(coll, rows, &get_file, &owner_of, person != "*"))
    };
    let out = if coll == "all" {
        let mut kinds: Vec<&str> = crate::join::COLLECTIONS
            .iter()
            .copied()
            .filter(|c| *c != "mailsettings")
            .collect();
        kinds.push("music");
        let mut all = Vec::new();
        let mut hashes = Vec::new();
        let mut total = 0.0;
        for k in &kinds {
            let rows = rows_for(s, k, person)?;
            total += size_of(s, k, &rows, &mut hashes)?;
            all.push((*k, rows));
        }
        too_big(total)?;
        let mut files = Vec::new();
        for (k, rows) in &all {
            if *k != "music" && rows.is_empty() {
                continue;
            }
            let one = build(k, rows)?;
            files.push((format!("plenty-{k}.{}", one.ext), one.bytes));
        }
        Made {
            bytes: zip(&files, None),
            kind: "application/zip",
            ext: "zip",
        }
    } else {
        let rows = rows_for(s, coll, person)?;
        let mut hashes = Vec::new();
        too_big(size_of(s, coll, &rows, &mut hashes)?)?;
        build(coll, &rows)?
    };
    let name = format!(
        "plenty-{}-{day}.{}",
        if coll == "all" { "everything" } else { coll },
        out.ext
    );
    s.note(
        "downloaded",
        &json!({ "coll": coll, "person": person, "by": by, "password": password.is_some() }),
    )?;
    let Some(pass) = password else {
        return Ok(Answer::File {
            bytes: out.bytes,
            content_type: out.kind.into(),
            name: Some(name),
        });
    };
    let files = if out.ext == "zip" {
        unzip_stored(&out.bytes)
    } else {
        vec![(name.clone(), out.bytes)]
    };
    let zname = if out.ext == "zip" {
        name
    } else {
        format!("{name}.zip")
    };
    Ok(Answer::File {
        bytes: zip(&files, Some(pass)),
        content_type: "application/zip".into(),
        name: Some(zname),
    })
}

fn password_of(c: &Ctx) -> Result<Option<String>, HttpError> {
    let p = c.body.get("password");
    let p = match p {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.is_empty() => None,
        Some(v) => Some(js_string(Some(v))),
    };
    if let Some(x) = &p {
        if crate::jsstr::js_len(x) < 8 {
            return Err(HttpError::new(
                400,
                "password",
                "Use at least 8 characters for the password.",
            ));
        }
        if crate::jsstr::js_len(x) > 200 {
            return Err(HttpError::new(
                400,
                "password",
                "Keep the password under 200 characters.",
            ));
        }
    }
    Ok(p)
}

/// `GET /api/v1/web/download/<kind>?person=`.
pub fn web_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let coll = c.m.first().cloned().unwrap_or_default();
    let person = c
        .q("person")
        .filter(|p| !p.is_empty())
        .unwrap_or("*")
        .to_string();
    let app = c.app.clone();
    let mut s = app.store()?;
    let by = c.me.as_ref().map(|m| m.id.clone());
    download(c, &mut s, &coll, &person, None, by.as_deref())
}

/// `POST /api/v1/web/download/<kind>`: the same with a password in the body.
pub fn web_post(c: &mut Ctx) -> Result<Answer, HttpError> {
    let coll = c.m.first().cloned().unwrap_or_default();
    let password = password_of(c)?;
    let person = js_string(c.body.get("person").filter(|v| !v.is_null()));
    let person = if person.is_empty() {
        "*".to_string()
    } else {
        person
    };
    let app = c.app.clone();
    let mut s = app.store()?;
    let by = c.me.as_ref().map(|m| m.id.clone());
    download(
        c,
        &mut s,
        &coll,
        &person,
        password.as_deref(),
        by.as_deref(),
    )
}

/// `GET /api/v1/mine/deleted`: what you deleted in the last 30 days.
pub fn mine_deleted(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let app = c.app.clone();
    let s = app.store()?;
    let items: Vec<Value> = s
        .recently_deleted(app.clock.now() - 30 * DAY, 2000)?
        .into_iter()
        .filter(|r| r.owner == dev.person)
        .map(|r| {
            let open = !["mailsettings", "settings"].contains(&r.coll.as_str()) && r.data.get("locked") != Some(&Value::Bool(true));
            let label = crate::weblists::record_label(&r.coll, &r.data);
            let kind = crate::webpeople::COLLECTION_NAMES.iter().find(|(k, _)| *k == r.coll).map_or_else(|| json!(r.coll), |(_, v)| json!(v));
            json!({ "c": r.coll, "id": r.id, "name": if open { if label.is_empty() { "(no name)".to_string() } else { label } } else { "Private".into() }, "hidden": !open, "kind": kind, "deleted": r.deleted })
        })
        .collect();
    Ok(Answer::Json(json!({ "items": items, "days": 30 })))
}

/// `POST /api/v1/mine/deleted/restore`: puts back one of your own.
pub fn mine_restore(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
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
    let none = || {
        HttpError::new(
            404,
            "not-kept",
            "There's no copy of that to put back (copies are kept for 30 days).",
        )
    };
    if !s
        .get_record(&coll, &id)?
        .is_some_and(|r| r.owner == dev.person)
    {
        return Err(none());
    }
    s.db.execute_batch("BEGIN IMMEDIATE")?;
    let back = match s.put_back(&coll, &id, &dev.id, 0) {
        Ok(b) => {
            s.db.execute_batch("COMMIT")?;
            b
        }
        Err(e) => {
            let _ = s.db.execute_batch("ROLLBACK");
            return Err(e.into());
        }
    };
    let back = back.ok_or_else(none)?;
    if !back.is_empty() {
        s.note(
            "put-back",
            &json!({ "c": coll, "id": id, "with": back.len() - 1, "by": dev.id }),
        )?;
    }
    Ok(Answer::Json(
        json!({ "ok": true, "back": back.iter().map(|(c, i)| json!({ "c": c, "id": i })).collect::<Vec<_>>() }),
    ))
}

/// `GET /api/v1/mine/download/<kind>`: your own things.
pub fn mine_get(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let coll = c.m.first().cloned().unwrap_or_default();
    let app = c.app.clone();
    let mut s = app.store()?;
    download(c, &mut s, &coll, &dev.person, None, Some(&dev.person))
}

/// `POST /api/v1/mine/download/<kind>`: your own things, with a password.
pub fn mine_post(c: &mut Ctx) -> Result<Answer, HttpError> {
    let dev = c.device()?.clone();
    let coll = c.m.first().cloned().unwrap_or_default();
    let password = password_of(c)?;
    let app = c.app.clone();
    let mut s = app.store()?;
    let _ = server_error;
    download(
        c,
        &mut s,
        &coll,
        &dev.person,
        password.as_deref(),
        Some(&dev.person),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {

    #[test]
    fn a_zip_is_byte_for_byte_the_one_node_makes() {
        // from src/download.mjs zip() with the same two files: unzip opens it, and the Rust one must be the same
        let want = "504b030414000008000000000000169c26bc040000000400000015000000486f757365686f6c642f53686f7070696e672e6d646d696c6b504b0304140000080000000000004f4897d313000000130000000e000000436166c3a92069646561732e6d64232049646561730a666c61742077686974650a504b0102140014000008000000000000169c26bc0400000004000000150000000000000000000000000000000000486f757365686f6c642f53686f7070696e672e6d64504b01021400140000080000000000004f4897d313000000130000000e0000000000000000000000000037000000436166c3a92069646561732e6d64504b050600000000020002007f000000760000000000";
        let got = zip(
            &[
                ("Household/Shopping.md".to_string(), b"milk".to_vec()),
                (
                    "Caf\u{e9} ideas.md".to_string(),
                    b"# Ideas\nflat white\n".to_vec(),
                ),
            ],
            None,
        );
        let hex: String = got.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, want);
    }

    use super::*;

    #[test]
    fn small_pieces_as_download_mjs_writes_them() {
        assert_eq!(esc_s("a,b;c\r\nd\u{7}"), "a\\,b\\;c\\nd");
        assert_eq!(csv_cell(&json!("=SUM(A1)")), "\"'=SUM(A1)\"");
        assert_eq!(csv_cell(&json!(true)), "true");
        assert_eq!(to_fixed2(1.005), "1.00");
        assert_eq!(to_fixed2(0.125), "0.13");
        assert_eq!(to_fixed2(12.5), "12.50");
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        let z = zip(&[("a.txt".into(), b"hi".to_vec())], None);
        assert_eq!(
            unzip_stored(&z),
            vec![("a.txt".to_string(), b"hi".to_vec())]
        );
    }

    #[test]
    #[allow(clippy::indexing_slicing)]
    fn codes_download_with_their_centre_pictures() {
        let hash = "A".repeat(43);
        let rows = vec![
            Row {
                id: "p1.code1".into(),
                owner: "p1".into(),
                share: "private".into(),
                data: json!({ "kind": "code", "format": "qr", "text": "hello", "centre": hash }),
            },
            Row {
                id: "p1.style1".into(),
                owner: "p1".into(),
                share: "private".into(),
                data: json!({ "kind": "style", "picture": hash }),
            },
        ];
        let png = b"\x89PNG\r\n\x1a\nrest".to_vec();
        let get = |h: &str| (h == "A".repeat(43)).then(|| png.clone());
        let owner = |o: &str| o.to_string();
        let made = to_download("codes", &rows, &get, &owner, true);
        assert_eq!(made.ext, "zip");
        let files = unzip_stored(&made.bytes);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["pictures/AAAAAAAAAAAAAAAA.png", "codes.json"]);
        assert_eq!(files[0].1, png);
        let doc: Value = serde_json::from_slice(&files[1].1).unwrap();
        assert_eq!(doc["app"], "Plenty Code Scanner");
        assert_eq!(doc["codes"][0]["id"], "p1.code1");
        assert_eq!(doc["codes"][1]["kind"], "style");
        assert_eq!(doc["pictures"][&hash], "pictures/AAAAAAAAAAAAAAAA.png");
        assert_eq!(picture_ext(&[0xFF, 0xD8, 0xFF, 0xE0]), "jpg");
        assert_eq!(picture_ext(b"what"), "bin");
    }
}
