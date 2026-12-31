//! Server health (0.36.4, K5), for admins: Home's card at a glance (Last backup, Test restore, Disk, Version, and
//! what's wrong with its fix as the main button) and the Server health page it opens (Running, Version, Disk, Disk
//! health, Last backup, Test restore, Away address, Instant sync, and Update at the foot only when something newer
//! is out). Also the household's Storage clean-up, each person's from one page. Everything comes from the server's
//! `GET /api/v1/web/health`, which the web page reads too.

use std::rc::Rc;

use plenty_ui::settings::{Page, Row, Section};
use serde_json::Value;

use super::{
    action_with, flag, get, list, medium_date, now, open, page_row, s, size, waiting, BACKUPS,
    HEALTH_PATH, OVERVIEW, UPDATE_PATH,
};
use crate::App;

/// The Server health page.
pub const PAGE: &str = "serverhealth";
/// Server › Instant sync (0.36.4, A16; the redesign's page 38).
pub const INSTANT: &str = "instantsync";
const PUSH_PATH: &str = "/api/v1/web/push";
/// The household's Storage clean-up: each person's, from one page.
pub const STORAGE_ALL: &str = "storageall";
/// The activity log (0.36.4, A19), as the web page has it.
pub const ACTIVITY: &str = "activity";
const ACTIVITY_PATH: &str = "/api/v1/web/activity?limit=50";
/// A device that hasn't been in touch for this long is quiet (the redesign's Server › Devices).
const QUIET: i64 = 90 * DAY;

const DAY: i64 = 86_400_000;
const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

const WORDS: &[(&str, &str)] = &[
    ("title", "Server health"),
    ("is_title", "Instant sync"),
    ("is_desc", "When anything changes, the server sends a tiny ping with nothing in it, and phones sync within seconds. No Google push."),
    ("is_on_line", "On · %1$s of %2$s devices listening"),
    ("is_off_line", "Off · phones check every 15 minutes"),
    ("is_switch", "Instant sync for the household"),
    ("is_default", "Default: on"),
    ("is_service", "Push service"),
    ("is_built_in", "Built in (UnifiedPush)"),
    ("is_quiet", "Not listening"),
    ("is_quiet_line", "%1$s: every 15 minutes instead"),
    ("is_all_listening", "Every device is listening"),
    ("is_notice", "On each phone the Plenty Connect app keeps one quiet notice so every Plenty app gets changes; the phone's battery settings can hide it."),
    ("desc", "How the server is: running, version, disk, backups"),
    ("row", "Server health"),
    ("running", "Running"),
    ("running_today", "Started today"),
    ("running_one", "1 day without a restart"),
    ("running_days", "%1$s days without a restart"),
    ("version", "Version %1$s"),
    ("version_ready", "%1$s is ready · what's new"),
    ("version_ok", "Up to date"),
    ("version_tile_ready", "%1$s ready"),
    ("new", "New"),
    ("disk", "Disk"),
    ("disk_line", "%1$s used · %2$s free of %3$s"),
    ("disk_backups", "Backups %1$s"),
    ("disk_unknown", "The server can't see its disk"),
    ("disk_health", "Disk health"),
    ("disk_good", "Good · checked %1$s"),
    (
        "disk_bad",
        "A problem was found · checked %1$s. Back up now, and check the disk.",
    ),
    ("disk_not_yet", "Checked at the next backup"),
    ("last_backup", "Last backup"),
    ("last_good_backup", "Last good backup"),
    ("backup_things", "%1$s · %2$s things"),
    ("backup_none", "None yet"),
    ("test_restore", "Test restore"),
    ("test_ok", "Test restore OK"),
    ("test_bad", "Test restore failed"),
    ("test_ok_line", "OK · %1$s"),
    ("test_bad_line", "Didn't open · %1$s"),
    ("test_not_yet", "Not run yet"),
    ("test_off", "Off"),
    ("away", "Away address"),
    ("away_title", "Away from home"),
    ("away_set", "%1$s · set"),
    ("away_on", "Set"),
    ("away_not", "Not set up yet"),
    ("cert_days", "Certificate renews in %1$s days"),
    ("cert_one", "Certificate renews in 1 day"),
    ("cert_today", "Certificate runs out today"),
    ("cert_gone", "Certificate ran out %1$s days ago"),
    ("cert_couldnt", "Couldn't check the certificate"),
    (
        "cert_need",
        "The away address's certificate runs out in %1$s days",
    ),
    (
        "cert_need_gone",
        "The away address's certificate has run out",
    ),
    ("instant", "Instant sync"),
    ("instant_line", "%1$s of %2$s listening"),
    ("instant_off", "Off"),
    ("update_to", "Update to %1$s"),
    ("free", "%1$s free"),
    ("of", "of %1$s"),
    ("yesterday", "Yesterday"),
    ("today", "today"),
    ("fix_backup", "Back up now"),
    ("fix_storage", "Storage clean-up"),
    ("fix_update", "Update"),
    ("storage", "Storage clean-up"),
    (
        "storage_desc",
        "What each person keeps on the server, and what can go",
    ),
    ("storage_none", "Nobody's here yet."),
    ("backups_line", "Last %1$s · test OK"),
    ("backups_line_bad", "Last %1$s · test failed"),
    ("backups_last", "Last %1$s"),
    ("devices_line", "%1$s · %2$s quiet"),
    ("activity", "Activity log"),
    (
        "activity_desc",
        "What happened on the server, in words, for 90 days",
    ),
    ("activity_none", "Nothing has happened yet."),
    (
        "activity_more",
        "The newest 50. Search and filter every line on the web page.",
    ),
];

fn hw(name: &str) -> String {
    WORDS
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| (*v).to_string())
        .unwrap_or_default()
}

fn hfill(name: &str, values: &[&str]) -> String {
    let mut out = hw(name);
    for (i, v) in values.iter().enumerate() {
        out = out.replace(&format!("%{}$s", i + 1), v);
    }
    out
}

/// A number with commas, "14,205".
fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// "3:00 am", from a time already in the phone's time zone.
fn clock(local: i64) -> String {
    let mins = local.div_euclid(60_000).rem_euclid(1440);
    let (hour, min) = (mins / 60, mins % 60);
    let h12 = if hour % 12 == 0 { 12 } else { hour % 12 };
    format!("{h12}:{min:02} {}", if hour < 12 { "am" } else { "pm" })
}

/// When, as short as it can be said: "3:00 am" today, "Yesterday", the day's name this week, else the date.
fn when_at(ms: i64, today: i64, offset: i64) -> String {
    let day = |t: i64| (t + offset).div_euclid(DAY);
    match day(today) - day(ms) {
        0 => clock(ms + offset),
        1 => hw("yesterday"),
        2..=6 => DAYS
            .get(usize::try_from((day(ms) + 4).rem_euclid(7)).unwrap_or(0))
            .copied()
            .unwrap_or("")
            .to_string(),
        _ => medium_date(ms, offset),
    }
}

fn when(app: &App, ms: i64) -> String {
    when_at(ms, now(), app.sys.offset(ms))
}

/// "today", "Yesterday" or a day, for "checked …".
fn checked(app: &App, ms: i64) -> String {
    let offset = app.sys.offset(ms);
    if (now() + offset).div_euclid(DAY) == (ms + offset).div_euclid(DAY) {
        hw("today")
    } else {
        when(app, ms)
    }
}

fn int(v: &Value, k: &str) -> Option<i64> {
    v.pointer(k).and_then(Value::as_i64)
}

fn bytes(v: &Value, k: &str) -> Option<i64> {
    v.pointer(k)
        .and_then(Value::as_u64)
        .and_then(|n| i64::try_from(n).ok())
}

/// The problems that need fixing now (the update isn't one: it waits on Server health).
fn urgent(h: &Value) -> Vec<&Value> {
    list(Some(h), "problems")
        .into_iter()
        .filter(|p| s(p, "fix") != Some("update"))
        .collect()
}

/// One of Home's tiles: its big words, the small words under them, and whether they're bad news.
pub struct Tile {
    pub value: String,
    pub label: String,
    pub danger: bool,
}

/// What Home's card shows for an admin: the problem first (its title, its words and its fixes as `(id, words)`)
/// when there is one, and the tiles. None until the server has answered.
pub struct Glance {
    pub problem: Option<(String, String)>,
    /// From 14 days before the away address's certificate runs out, Waiting for you's words (0.36.4).
    pub cert_warning: Option<String>,
    pub fixes: Vec<(String, String)>,
    pub tiles: Vec<Tile>,
}

fn backup_tile(app: &App, h: &Value) -> Tile {
    let failed = flag(h, "backupFailed");
    let made = int(h, "/lastBackup/made").filter(|t| *t > 0);
    Tile {
        value: made.map_or_else(|| hw("backup_none"), |t| when(app, t)),
        label: hw(if failed {
            "last_good_backup"
        } else {
            "last_backup"
        }),
        danger: failed || made.is_none(),
    }
}

fn disk_tile(h: &Value) -> Option<Tile> {
    let total = bytes(h, "/disk/total")?;
    let free = bytes(h, "/disk/free")?;
    let low = list(Some(h), "problems")
        .iter()
        .any(|p| s(p, "code") == Some("disk-low"));
    Some(Tile {
        value: hfill("free", &[&size(free)]),
        label: hfill("of", &[&size(total)]),
        danger: low,
    })
}

/// Home's card (K5), for an admin: what's wrong first, then the four tiles. Reads only the server's health, never
/// Home's own state (Home is borrowed while it draws).
pub fn glance(app: &App) -> Option<Glance> {
    let h = get(app, HEALTH_PATH)?;
    let found = urgent(&h);
    let problem = found.first().map(|p| {
        (
            s(p, "title").unwrap_or("").to_string(),
            s(p, "message").unwrap_or("").to_string(),
        )
    });
    let mut fixes: Vec<(String, String)> = Vec::new();
    for p in &found {
        let id = s(p, "fix").unwrap_or("");
        let words = match id {
            "backup" => hw("fix_backup"),
            "storage" => hw("fix_storage"),
            _ => continue,
        };
        if !fixes.iter().any(|(k, _)| k == id) {
            fixes.push((id.to_string(), words));
        }
    }
    let mut tiles = vec![backup_tile(app, &h)];
    if problem.is_none() {
        let tr = h.get("testRestore").filter(|v| !v.is_null());
        if let Some(tr) = tr {
            let at = int(tr, "/at").filter(|t| *t > 0);
            tiles.push(match (tr.get("ok").and_then(Value::as_bool), at) {
                (Some(true), Some(at)) => Tile {
                    value: hw("test_ok"),
                    label: when(app, at),
                    danger: false,
                },
                (Some(false), Some(at)) => Tile {
                    value: hw("test_bad"),
                    label: when(app, at),
                    danger: true,
                },
                _ => Tile {
                    value: hw("test_restore"),
                    label: hw(if flag(tr, "on") {
                        "test_not_yet"
                    } else {
                        "test_off"
                    }),
                    danger: false,
                },
            });
        }
    }
    tiles.extend(disk_tile(&h));
    if problem.is_none() {
        let version = s(&h, "version").unwrap_or("").to_string();
        let latest = s(&h, "latest").filter(|_| flag(&h, "available"));
        tiles.push(Tile {
            value: version,
            label: latest.map_or_else(|| hw("version_ok"), |l| hfill("version_tile_ready", &[l])),
            danger: false,
        });
    }
    let cert_warning = h
        .get("awayCert")
        .filter(|c| flag(c, "ok") && flag(c, "warn"))
        .and_then(|c| int(c, "/days"))
        .map(|d| {
            if d < 0 {
                hw("cert_need_gone")
            } else {
                hfill("cert_need", &[&d.to_string()])
            }
        });
    Some(Glance {
        problem,
        cert_warning,
        fixes,
        tiles,
    })
}

/// A fix button on Home's card.
pub fn fix(app: &Rc<App>, id: &str) {
    match id {
        "backup" => super::act(app, BACKUPS, "backup_now", 0, 0),
        "storage" => open(app, STORAGE_ALL.to_string()),
        "update" => super::update(app),
        _ => open(app, PAGE.to_string()),
    }
}

fn line_row(title: String, id: &'static str, line: String, value: Option<String>) -> Row {
    // a row that only says something is words, never a button that does nothing
    let row = if id.is_empty() {
        // words with nothing on the right: Core's Address row (spoken "Running: Started today"). A Fixed row with an
        // empty value was spoken "Running, . Started today" (0.36.4's phone check; Plenty Core's settings.slint
        // joins the value in even when it's empty)
        let Some(value) = value.filter(|v| !v.is_empty()) else {
            return Row::Address {
                label: title,
                value: line,
            };
        };
        Row::Fixed {
            title,
            info: None,
            value,
        }
    } else {
        action_with(title, id, None, value, false)
    };
    row.lined(&line)
}

/// The Server health page (K5): each row in words, Update at the foot only when something newer is out.
pub fn page(app: &App) -> Page {
    // the update's own answer, so Update and the Version row can act on it
    let _ = get(app, UPDATE_PATH);
    let sections = match get(app, HEALTH_PATH) {
        None => waiting(app, HEALTH_PATH),
        Some(h) => sections(app, &h),
    };
    Page {
        id: PAGE.into(),
        title: hw("title"),
        description: hw("desc"),
        sections,
    }
}

fn sections(app: &App, h: &Value) -> Vec<Section> {
    let mut out = Vec::new();
    let found = urgent(h);
    if !found.is_empty() {
        out.push(Section {
            label: None,
            rows: found
                .iter()
                .map(|p| Row::Status {
                    headline: s(p, "title").unwrap_or("").to_string(),
                    lines: vec![s(p, "message").unwrap_or("").to_string()],
                    problem: None,
                    ok: false,
                })
                .collect(),
        });
    }
    let mut rows = Vec::new();
    let days = int(h, "/runningDays").unwrap_or(0);
    let running = match days {
        0 => hw("running_today"),
        1 => hw("running_one"),
        n => hfill("running_days", &[&grouped(n)]),
    };
    rows.push(line_row(hw("running"), "", running, None));
    let version = s(h, "version").unwrap_or("");
    let latest = s(h, "latest").filter(|_| flag(h, "available"));
    rows.push(line_row(
        hfill("version", &[version]),
        "hl_update",
        latest.map_or_else(|| hw("version_ok"), |l| hfill("version_ready", &[l])),
        latest.map(|_| hw("new")),
    ));
    out.push(Section { label: None, rows });
    // the disk: what's used and free, what backups take, and the nightly check
    let mut rows = Vec::new();
    let disk = match (bytes(h, "/disk/total"), bytes(h, "/disk/free")) {
        (Some(total), Some(free)) => {
            let used = bytes(h, "/disk/used").unwrap_or(total - free);
            let mut line = hfill("disk_line", &[&size(used), &size(free), &size(total)]);
            if let Some(b) = bytes(h, "/disk/backups").filter(|b| *b > 0) {
                line = format!("{line} · {}", hfill("disk_backups", &[&size(b)]));
            }
            line
        }
        _ => hw("disk_unknown"),
    };
    rows.push(line_row(hw("disk"), "hl_storage", disk, None));
    let check = h.get("diskCheck").filter(|v| !v.is_null());
    let health = match check {
        Some(c) if flag(c, "ok") => {
            hfill("disk_good", &[&checked(app, int(c, "/at").unwrap_or(0))])
        }
        Some(c) => hfill("disk_bad", &[&checked(app, int(c, "/at").unwrap_or(0))]),
        None => hw("disk_not_yet"),
    };
    rows.push(line_row(hw("disk_health"), "", health, None));
    out.push(Section { label: None, rows });
    // backups, the weekly test, away from home and instant sync: each opens its own page
    let mut rows = Vec::new();
    let backup = match int(h, "/lastBackup/made").filter(|t| *t > 0) {
        None => hw("backup_none"),
        Some(t) => match int(h, "/lastBackup/things") {
            Some(n) => hfill("backup_things", &[&when(app, t), &grouped(n)]),
            None => when(app, t),
        },
    };
    rows.push(page_row(
        hw(if flag(h, "backupFailed") {
            "last_good_backup"
        } else {
            "last_backup"
        }),
        "archive",
        BACKUPS.into(),
        Some(backup),
    ));
    if let Some(tr) = h.get("testRestore").filter(|v| !v.is_null()) {
        let at = int(tr, "/at").filter(|t| *t > 0);
        let line = match (tr.get("ok").and_then(Value::as_bool), at) {
            (Some(true), Some(at)) => hfill("test_ok_line", &[&when(app, at)]),
            (Some(false), Some(at)) => hfill("test_bad_line", &[&when(app, at)]),
            _ if flag(tr, "on") => hw("test_not_yet"),
            _ => hw("test_off"),
        };
        rows.push(page_row(
            hw("test_restore"),
            "check",
            BACKUPS.into(),
            Some(line),
        ));
    }
    if let Some(a) = h.get("away").filter(|v| !v.is_null()) {
        let cert = h.get("awayCert").filter(|v| !v.is_null()).map(cert_line);
        let line = match (s(a, "name"), flag(a, "set")) {
            _ if cert.is_some() => cert.unwrap_or_default(),
            (Some(n), true) => hfill("away_set", &[n]),
            (Some(n), false) => n.to_string(),
            (None, true) => hw("away_on"),
            (None, false) => hw("away_not"),
        };
        rows.push(page_row(
            hw("away"),
            "globe",
            super::rest::more::AWAY.into(),
            Some(line),
        ));
    }
    let push_on = h.pointer("/push/on").and_then(Value::as_bool) == Some(true);
    let instant = if push_on {
        let n = int(h, "/push/listening").unwrap_or(0);
        let of = int(h, "/devices").unwrap_or(0).max(n);
        hfill("instant_line", &[&n.to_string(), &of.to_string()])
    } else {
        hw("instant_off")
    };
    rows.push(line_row(hw("instant"), "hl_instant", instant, None));
    out.push(Section { label: None, rows });
    if let Some(l) = latest {
        out.push(Section {
            label: None,
            rows: vec![action_with(
                hfill("update_to", &[l]),
                "hl_update",
                None,
                None,
                false,
            )],
        });
    }
    out
}

/// The away address's certificate in words: "Certificate renews in 41 days", or that it couldn't be checked.
fn cert_line(c: &Value) -> String {
    if !flag(c, "ok") {
        return hw("cert_couldnt");
    }
    match int(c, "/days") {
        None => hw("cert_couldnt"),
        Some(d) if d < 0 => hfill("cert_gone", &[&(-d).to_string()]),
        Some(0) => hw("cert_today"),
        Some(1) => hw("cert_one"),
        Some(d) => hfill("cert_days", &[&d.to_string()]),
    }
}

/// The Server tab's Server health row: "Running · 0.36.0", or what's wrong.
pub fn row(app: &App) -> Option<(String, String)> {
    let h = get(app, HEALTH_PATH)?;
    let line = urgent(&h).first().map_or_else(
        || format!("{} · {}", hw("running"), s(&h, "version").unwrap_or("")),
        |p| s(p, "title").unwrap_or("").to_string(),
    );
    Some((hw("row"), line))
}

/// The Server tab's Backups line: "Last 3:00 am · test OK".
pub fn backups_line(app: &App) -> Option<String> {
    let h = get(app, HEALTH_PATH)?;
    let made = int(&h, "/lastBackup/made").filter(|t| *t > 0)?;
    let at = when(app, made);
    let test = h
        .get("testRestore")
        .and_then(|t| t.get("ok"))
        .and_then(Value::as_bool);
    Some(match test {
        Some(true) => hfill("backups_line", &[&at]),
        Some(false) => hfill("backups_line_bad", &[&at]),
        None => hfill("backups_last", &[&at]),
    })
}

/// The Server tab's Devices line: "14 · 1 quiet" (quiet: not in touch for over 3 months).
pub fn devices_line(overview: Option<&Value>) -> String {
    let quiet_before = now() - QUIET;
    let mut all = 0;
    let mut quiet = 0;
    for u in list(overview, "users") {
        for d in list(Some(u), "devices") {
            all += 1;
            let synced = int(d, "/synced").unwrap_or(0);
            if synced > 0 && synced < quiet_before {
                quiet += 1;
            }
        }
    }
    if quiet > 0 {
        hfill("devices_line", &[&all.to_string(), &quiet.to_string()])
    } else {
        all.to_string()
    }
}

/// Away from home's row name.
pub fn away_title() -> String {
    hw("away_title")
}

/// The Server tab's Away from home line: the way chosen ("Tailscale"), or not set up yet.
pub fn away_line(app: &App) -> Option<String> {
    let h = get(app, HEALTH_PATH)?;
    let a = h.get("away").filter(|v| !v.is_null())?;
    Some(match (s(a, "name"), flag(a, "set")) {
        (Some(n), _) => n.to_string(),
        (None, true) => hw("away_on"),
        (None, false) => hw("away_not"),
    })
}

/// Storage clean-up's row name.
pub fn storage_title() -> String {
    hw("storage")
}

/// The activity log's row name.
pub fn activity_title() -> String {
    hw("activity")
}

/// The activity log (A19): the newest 50 lines in the server's words, each with when; the rest on the web page.
pub fn activity(app: &App) -> Page {
    let sections = match get(app, ACTIVITY_PATH) {
        None => waiting(app, ACTIVITY_PATH),
        Some(a) => {
            let rows: Vec<Row> = list(Some(&a), "items")
                .into_iter()
                .map(|l| {
                    let at = int(l, "/at").unwrap_or(0);
                    // spoken "<what happened>: <when>", never with an empty value in between
                    Row::Address {
                        label: s(l, "text").unwrap_or("").to_string(),
                        value: when(app, at),
                    }
                })
                .collect();
            if rows.is_empty() {
                vec![super::note(hw("activity_none"))]
            } else {
                let mut out = vec![Section { label: None, rows }];
                if flag(&a, "more") {
                    out.push(super::note(hw("activity_more")));
                }
                out
            }
        }
    };
    Page {
        id: ACTIVITY.into(),
        title: hw("activity"),
        description: hw("activity_desc"),
        sections,
    }
}

/// The household's Storage clean-up: each person, opening their own.
pub fn storage_all(app: &App) -> Page {
    let sections = match get(app, OVERVIEW) {
        None => waiting(app, OVERVIEW),
        Some(o) => {
            let rows: Vec<Row> = list(Some(&o), "users")
                .into_iter()
                .filter_map(|u| {
                    let id = s(u, "id")?;
                    let name = s(u, "name").unwrap_or("?").to_string();
                    Some(page_row(
                        name,
                        "data",
                        format!("{}{id}", super::rest::STORAGE),
                        None,
                    ))
                })
                .collect();
            if rows.is_empty() {
                vec![super::note(hw("storage_none"))]
            } else {
                vec![Section { label: None, rows }]
            }
        }
    };
    Page {
        id: STORAGE_ALL.into(),
        title: hw("storage"),
        description: hw("storage_desc"),
        sections,
    }
}

/// What a row on these pages does.
/// Server › Instant sync (A16): how many devices listen, the household's switch, the push service, and which
/// devices don't listen (they check every 15 minutes instead).
pub fn instant(app: &App) -> Page {
    let sections = match get(app, PUSH_PATH) {
        None => waiting(app, PUSH_PATH),
        Some(p) => {
            let on = flag(&p, "on");
            let listening = int(&p, "/listening").unwrap_or(0);
            let devices = int(&p, "/devices").unwrap_or(0).max(listening);
            let quiet: Vec<String> = list(Some(&p), "quiet")
                .into_iter()
                .filter_map(|d| s(d, "name").map(str::to_string))
                .collect();
            let headline = if on {
                hfill(
                    "is_on_line",
                    &[&listening.to_string(), &devices.to_string()],
                )
            } else {
                hw("is_off_line")
            };
            let quiet_row = if quiet.is_empty() {
                line_row(hw("is_quiet"), "", hw("is_all_listening"), Some("0".into()))
            } else {
                line_row(
                    hw("is_quiet"),
                    "",
                    hfill("is_quiet_line", &[&quiet.join(", ")]),
                    Some(quiet.len().to_string()),
                )
            };
            vec![
                Section {
                    label: None,
                    rows: vec![Row::Status {
                        headline,
                        lines: Vec::new(),
                        problem: None,
                        ok: on,
                    }],
                },
                Section {
                    label: None,
                    rows: vec![
                        Row::Toggle {
                            title: hw("is_switch"),
                            info: None,
                            key: "hl_push_on",
                            on,
                            summary: Some(hw("is_default")),
                        },
                        line_row(hw("is_service"), "", String::new(), Some(hw("is_built_in"))),
                        quiet_row,
                    ],
                },
                super::note(hw("is_notice")),
            ]
        }
    };
    Page {
        id: INSTANT.into(),
        title: hw("is_title"),
        description: hw("is_desc"),
        sections,
    }
}

/// The household's Instant sync switch.
pub fn toggled(app: &Rc<App>, key: &str, on: bool) {
    if key == "hl_push_on" {
        super::change(
            app,
            "PUT",
            PUSH_PATH.into(),
            Some(serde_json::json!({ "on": on })),
            &[PUSH_PATH, HEALTH_PATH],
            |_, _| {},
        );
    }
}

pub fn act(app: &Rc<App>, id: &str) {
    match id {
        "hl_instant" => open(app, INSTANT.to_string()),
        "hl_update" => super::update(app),
        "hl_storage" => open(app, STORAGE_ALL.to_string()),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_short() {
        // 31 Dec 2026, 3:00 am UTC, a Thursday
        let at = 1_798_686_000_000;
        assert_eq!(when_at(at, at + 3_600_000, 0), "3:00 am");
        assert_eq!(when_at(at, at + DAY, 0), "Yesterday");
        assert_eq!(when_at(at, at + 3 * DAY, 0), "Thursday");
        assert_eq!(when_at(at, at + 30 * DAY, 0), "31 Dec 2026");
        assert_eq!(clock(13 * 3_600_000 + 5 * 60_000), "1:05 pm");
        assert_eq!(clock(0), "12:00 am");
        assert_eq!(grouped(14_205), "14,205");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000_000), "1,000,000");
    }

    #[test]
    fn every_word_is_there() {
        for (k, v) in WORDS {
            assert!(!v.is_empty(), "{k}");
            assert!(!v.contains('_'), "{k}");
        }
        assert!(hw("nothing").is_empty());
    }
}
