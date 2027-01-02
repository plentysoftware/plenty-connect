//! Home: the server card and the Plenty apps on this phone, with "Join all my apps" (the Kotlin `MainActivity`'s
//! `drawHome`, `check`, `joinAll` and `nextJoin`, in the same words and order).
//!
//! 0.35.0 (plan A2 and A4): the apps are every Plenty app Android says is here (Plenty Core's family list, and any
//! Plenty app found by the family door's sign), each with its own icon; whether each is joined comes from the
//! server's list for this phone (hello's `you.apps`) first, then its door. Home draws at once from what was kept last
//! time, then hello, the overview and the apps on the phone are asked at the same time; the doors are asked only for
//! apps that are here and joined, four at a time, each with a short wait; coming back to the screen checks again only
//! after a minute (Refresh always does).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use plenty_sync::family::{self, JoinOnce, Status};
use serde_json::Value;
use slint::{Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};

use crate::words::{fill, w};
use crate::{later, App, AppRow};

/// How big the apps' icons are drawn (pixels).
const ICON: i32 = 96;

/// What Home kept from its last check, drawn at once next time.
const CACHE: &str = "connect_app.home_cache";

/// Coming back to the screen checks again only after this long (ms); Refresh always does.
const RECHECK_MS: i64 = 60_000;

/// An app's kept icon is drawn again from the phone after this long (ms), when its version can't be read; otherwise
/// it's kept until the app's version changes (0.35.3, Plenty Core's `family::app_version`).
const ICON_DAYS_MS: u64 = 86_400_000;

/// The sync interval for the phone's Plenty apps, as the Kotlin app keeps it (`sync_minutes`, 15 by default).
pub const SYNC_MINUTES: &str = "connect_app.sync_minutes";

/// How a row is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Not joined yet, or joining.
    Waiting,
    /// Joined.
    Joined,
    /// It didn't work.
    Problem,
}

/// What Home knows.
#[derive(Default)]
pub struct Home {
    /// The last hello's answer.
    pub hello: Option<Value>,
    /// The last hello's problem, in words.
    pub problem: Option<String>,
    checking: bool,
    /// Each app's status through its door (None: no door, too old).
    status: BTreeMap<String, Option<Status>>,
    /// The Plenty apps on this phone, with their names, in the family's order.
    apps: Vec<(String, String)>,
    icons: BTreeMap<String, Image>,
    /// What a join just did to a row (it outlasts the next check, as in the Kotlin app).
    app_state: BTreeMap<String, (String, State)>,
    queue: Vec<(String, String)>,
    joined_now: usize,
    already_now: usize,
    /// Admins: the server's overview (people, devices, apps, the last backup), for Home at a glance.
    pub overview: Option<Value>,
    /// Deletes the server holds for this person's answer (0.36.0), each with the phone that asked.
    held: Vec<(plenty_sync::brake::Held, Option<String>)>,
    /// What each "Needs you" row does, in order.
    needs: Vec<Need>,
    /// When the last check finished (ms), for coming back to the screen.
    checked_at: i64,
    /// The check under way has its hello and its list of apps (the doors are asked once both are in).
    got_hello: bool,
    got_apps: bool,
    /// When the app opened, for the timing lines in the log (`first-frame`, `all-rows`).
    pub opened: Option<std::time::Instant>,
}

/// What a "Needs you" row is about.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Need {
    /// An app on this phone that isn't joined yet: Join.
    Join(String),
    /// A device that hasn't synced for 3 days or more: opens it.
    Device(String),
    /// An app a phone is asking to have turned on: opens its page.
    Asking(String),
    /// Deletes the server holds for your answer (0.36.0): opens Recently deleted's Waiting for you.
    Held,
    /// One of the admin's pages (0.36.4): the away address's certificate opens Server health.
    Page(String),
    /// A friend's Plenty Connect (0.36.3, K3): silent for 14 days with their copy kept here, or ours 3 nights behind:
    /// opens that friend's page.
    Friend(String),
}

impl Home {
    /// The Plenty apps on this phone, with their names.
    pub fn apps(&self) -> &[(String, String)] {
        &self.apps
    }

    /// An app's icon, if it has one here.
    pub fn icon(&self, pkg: &str) -> Option<Image> {
        self.icons.get(pkg).cloned()
    }

    /// Whether you're an admin, from the last hello.
    pub fn admin(&self) -> bool {
        self.hello
            .as_ref()
            .and_then(|h| h.pointer("/you/person/admin"))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    /// The apps the server says are joined on this phone (their short keys: `notes`, `restock`...).
    fn joined_here(&self) -> BTreeSet<String> {
        self.hello
            .as_ref()
            .and_then(|h| h.pointer("/you/apps"))
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.get("app").and_then(Value::as_str))
                    .map(|s| key(s).to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn is_joined(&self, pkg: &str, here: &BTreeSet<String>) -> bool {
        here.contains(key(pkg))
            || self
                .status
                .get(pkg)
                .cloned()
                .flatten()
                .is_some_and(|s| s.joined)
    }

    /// When the app last synced: the server's time for it on this phone (hello's `you.apps[].synced`), or its own
    /// door's (Restock syncs with the Restock inside the server, so only the phone knows).
    fn last_sync(&self, pkg: &str) -> i64 {
        let server = self
            .hello
            .as_ref()
            .and_then(|h| h.pointer("/you/apps"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|a| a.get("app").and_then(Value::as_str).map(key) == Some(key(pkg)))
            .filter_map(|a| a.get("synced").and_then(Value::as_i64))
            .max()
            .unwrap_or(0);
        let door = self
            .status
            .get(pkg)
            .cloned()
            .flatten()
            .map_or(0, |s| s.last_sync);
        server.max(door)
    }

    /// How many things the app's last fetch brought (0.35.3, hello's sync report through Plenty Core's
    /// `client::app_reports`; 0: none, or a server before 0.35.3).
    fn things(&self, pkg: &str) -> i64 {
        self.hello
            .as_ref()
            .map(plenty_sync::client::app_reports)
            .unwrap_or_default()
            .into_iter()
            .filter(|r| key(&r.app) == key(pkg))
            .map(|r| r.got)
            .max()
            .unwrap_or(0)
    }

    /// The apps that aren't joined yet.
    fn waiting(&self) -> Vec<String> {
        let here = self.joined_here();
        self.apps
            .iter()
            .map(|(p, _)| p.clone())
            .filter(|p| !self.is_joined(p, &here))
            .collect()
    }
}

/// An app's short key: `org.plentysoftware.notes.debug` → `notes`.
fn key(app: &str) -> &str {
    let id = app.strip_suffix(".debug").unwrap_or(app);
    id.rsplit('.').next().unwrap_or(id)
}

/// When this phone last synced, as the web page says it (a phone's time is its newest app's): the newest of the
/// server's times for this phone's apps (hello's `you.apps[].synced`) and the apps' own times here (Restock syncs
/// with the Restock inside the server, so only the phone knows its time). 0: none yet. Plenty Connect keeps nothing
/// of its own, so this is what Settings › Plenty Connect's "Last synced" means.
pub(crate) fn phone_last_sync(hello: Option<&Value>, here: impl IntoIterator<Item = i64>) -> i64 {
    let server = hello
        .and_then(|h| h.pointer("/you/apps"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|a| a.get("synced").and_then(Value::as_i64));
    server.chain(here).filter(|t| *t > 0).max().unwrap_or(0)
}

/// [`phone_last_sync`] for this app now.
pub(crate) fn last_sync_of_phone(app: &App) -> i64 {
    let h = app.home.borrow();
    let here: Vec<i64> = h
        .status
        .values()
        .filter_map(|s| s.as_ref().map(|s| s.last_sync))
        .collect();
    phone_last_sync(h.hello.as_ref(), here)
}

/// When the app with the short key `app` ("restock") last synced on this phone, by its own door (0: not known).
/// Restock syncs with the Restock inside the server, so the server never sees it sync: only the phone knows.
pub(crate) fn last_sync_here(app: &App, short: &str) -> i64 {
    app.home
        .borrow()
        .status
        .iter()
        .filter(|(pkg, _)| key(pkg) == short)
        .filter_map(|(_, s)| s.as_ref().map(|s| s.last_sync))
        .max()
        .unwrap_or(0)
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// "1 person", "3 people" (`cn_status_people`).
pub fn people(n: usize) -> String {
    crate::words::plural("cn_status_people", n, &[])
}

/// Draws the main screen from what the client and Home know.
pub fn draw(app: &App) {
    let Some(win) = app.w.upgrade() else { return };
    let Some(p) = app.phone.as_ref() else {
        win.set_joined(false);
        return;
    };
    let c = &p.client;
    let joined = c.is_joined();
    win.set_joined(joined);
    if !joined {
        win.set_subtitle(SharedString::new());
        return;
    }
    let h = app.home.borrow();
    // the refresh icon spins, and the loading bar and pull to refresh show, while Home checks
    win.set_checking(h.checking);
    let house = c
        .server_name()
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| w("app_name").to_string());
    // the redesign: no line under the tabs' titles; the joined screen (no tabs) shows the household's name
    win.set_subtitle(
        if h.admin() {
            String::new()
        } else {
            house.clone()
        }
        .into(),
    );
    // the server
    win.set_home_title(
        if h.problem.is_some() {
            w("cn_home_problem")
        } else if h.hello.is_none() {
            w("cn_status_checking")
        } else {
            w("cn_home_connected")
        }
        .into(),
    );
    let mut lines: Vec<SharedString> = Vec::new();
    let line = match (&h.problem, &h.hello) {
        (Some(pr), _) => Some(fill("cn_status_problem", &[pr])),
        (None, None) => None,
        (None, Some(hello)) => {
            let n = hello
                .get("people")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            let version = hello.get("version").and_then(Value::as_str).unwrap_or("?");
            let mut l = fill("cn_status_ok_short", &[version]);
            if n > 0 {
                l = format!("{l} · {}", people(n));
            }
            Some(l)
        }
    };
    if let Some(l) = line {
        let enc = if c.is_encrypted() {
            format!("  ·  {}", w("cn_status_encrypted"))
        } else {
            String::new()
        };
        lines.push(format!("{l}{enc}").into());
    }
    if let Some(home) = c.home() {
        lines.push(fill("cn_home_line", &[&home]).into());
    }
    if let Some(away) = c.away() {
        lines.push(fill("cn_away_line", &[&away]).into());
    }
    // the quiet line saying which address the last call reached (Plenty Core 0.34.9, the Standard §7)
    if let Some(used) = c.last_worked() {
        let same = |a: Option<String>| a.is_some_and(|a| a.trim() == used.trim());
        if same(c.home()) {
            lines.push(plenty_ui::words::word("plenty_core_server_in_use_home").into());
        } else if same(c.away()) {
            lines.push(plenty_ui::words::word("plenty_core_server_in_use_away").into());
        }
    }
    // an admin's Home says what needs fixing on the server first, else its last backup, and what teens and children
    // asked for (0.36.0, K5 and F6)
    if h.admin() {
        if let Some(l) = crate::admin::health_line(app) {
            lines.push(l.into());
        }
        if let Some(l) = crate::admin::requests_line(app) {
            lines.push(l.into());
        }
    }
    win.set_home_lines(ModelRc::new(VecModel::from(lines)));
    // the apps on this phone
    let here = h.joined_here();
    let rows: Vec<AppRow> = h
        .apps
        .iter()
        .map(|(pkg, name)| {
            // a joined app says when it last synced, whether it was joined just now or before ("Already joined"
            // only until its first sync), so every row on the list reads the same way
            let last = h.last_sync(pkg);
            // "Synced 20 minutes ago · 14 things" (0.35.3): the things its last fetch brought, when there were any
            let synced = (last > 0).then(|| {
                let when = fill(
                    "cn_app_synced_when",
                    &[&plenty_ui::settings::ago(last, now())],
                );
                let n = usize::try_from(h.things(pkg)).unwrap_or(0);
                if n == 0 {
                    return when;
                }
                let things = crate::words::plural("cn_app_things", n, &[]);
                format!("{when} · {things}")
            });
            let (words, state) = match (h.app_state.get(pkg).cloned(), synced) {
                (Some((_, State::Joined)), Some(when)) => (when, State::Joined),
                (Some(given), _) => given,
                (None, when) if h.is_joined(pkg, &here) => (
                    when.unwrap_or_else(|| w("cn_app_already").to_string()),
                    State::Joined,
                ),
                (None, _) => (w("cn_app_waiting").to_string(), State::Waiting),
            };
            // its own icon, or the server's logo for it (the web page's); never a generic one
            let icon = h
                .icons
                .get(pkg)
                .cloned()
                .or_else(|| crate::apps::web_icon_image(&crate::apps::key_of(pkg)));
            AppRow {
                has_icon: icon.is_some(),
                icon: icon.unwrap_or_default(),
                name: name.as_str().into(),
                line: words.into(),
                problem: state == State::Problem,
            }
        })
        .collect();
    win.set_apps_here(ModelRc::new(VecModel::from(rows)));
    let waiting = h.waiting();
    let label = if waiting.is_empty() && h.app_state.is_empty() {
        String::new()
    } else if waiting.len() == 1 {
        let name = h
            .apps
            .iter()
            .find(|(p, _)| *p == waiting[0])
            .map(|(_, n)| n.clone())
            .unwrap_or_default();
        fill("cn_apps_join_one", &[&name])
    } else {
        w("cn_apps_join").to_string()
    };
    win.set_join_label(label.into());
    drop(h);
    draw_glance(app);
}

fn image(px: &[u8]) -> Option<Image> {
    let n = ICON as usize;
    if px.len() != n * n * 4 {
        return None;
    }
    let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(px, ICON as u32, ICON as u32);
    Some(Image::from_rgba8_premultiplied(buf))
}

/// Coming back to the screen: checks again when the last check is over a minute old (else just draws).
pub fn check(app: &Rc<App>) {
    let fresh = {
        let h = app.home.borrow();
        h.hello.is_some() && now() - h.checked_at < RECHECK_MS
    };
    if fresh {
        draw(app);
        return;
    }
    check_now(app);
}

/// One app on Home: its package and its name on the phone (its family name when Android gave none). Plenty
/// Connect itself is never on its own Home.
pub(crate) fn home_apps(installed: &[(String, Option<String>)]) -> Vec<(String, String)> {
    installed
        .iter()
        .filter(|(pkg, _)| family::app_id(pkg) != family::CONNECT)
        .map(|(pkg, label)| {
            let name = label
                .clone()
                .filter(|l| !l.trim().is_empty())
                .or_else(|| family::find(pkg).map(|a| format!("Plenty {}", a.short)))
                .unwrap_or_else(|| key(pkg).to_string());
            (pkg.clone(), name)
        })
        .collect()
}

/// The apps whose doors are asked: here and joined (by the server's list), or every app here when the server
/// couldn't be asked.
pub(crate) fn to_ask(h: &Home) -> Vec<String> {
    let here = h.joined_here();
    h.apps
        .iter()
        .map(|(p, _)| p.clone())
        .filter(|p| h.hello.is_none() || here.contains(key(p)))
        .collect()
}

/// Checks now (Refresh, after a join, the first open): hello (then the overview for admins) and the apps on the
/// phone at the same time, each drawn as it comes; then the doors of the apps here that are joined, four at a time.
pub fn check_now(app: &Rc<App>) {
    let Some(p) = app.phone.clone() else { return };
    if !p.client.is_joined() || app.home.borrow().checking {
        draw(app);
        return;
    }
    {
        let mut h = app.home.borrow_mut();
        h.checking = true;
        h.got_hello = false;
        h.got_apps = false;
    }
    draw(app);
    // the server: hello, then the overview for Home at a glance (a phone that isn't an admin's never calls admin
    // routes)
    std::thread::spawn(move || {
        let r = p.client.hello();
        let (hello, problem) = match r {
            Ok(v) => (Some(v), None),
            Err(e) => (None, Some(connect_api::problem(&e).text)),
        };
        let hello_ok = hello.is_some();
        let admin = hello
            .as_ref()
            .and_then(|h| h.pointer("/you/person/admin"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        later(move |app| {
            // the household's defaults, once after joining (Plenty Core 0.35.0)
            if let Some(hello) = hello.as_ref() {
                crate::settings::household(app, hello);
            }
            {
                let mut h = app.home.borrow_mut();
                if hello.is_some() {
                    h.hello = hello;
                }
                h.problem = problem;
                h.got_hello = true;
                if !admin {
                    h.overview = None;
                }
            }
            draw(app);
            crate::apps::draw(app);
            crate::admin::tabs_stale(app);
            crate::admin::draw_tabs(app);
            ask_doors(app);
            // the member pack's welcome, the first time this phone sees it (0.36.4, A15)
            crate::admin::welcome::arrived(app);
            // the I'm OK check asked on this phone (0.36.6): the newest answers, then its notices planned again
            crate::admin::okask::ask_server(app);
        });
        if admin {
            let overview = p.client.call("GET", "/api/v1/web/overview", None).ok();
            later(move |app| {
                if overview.is_some() {
                    app.home.borrow_mut().overview = overview;
                }
                draw(app);
                crate::admin::tabs_stale(app);
                crate::admin::draw_tabs(app);
                if app.w.upgrade().is_some_and(|w| w.get_tab() != 0) {
                    crate::apps::load_server(app);
                }
            });
        }
        // big deletes waiting for this person's answer (0.36.0), for everyone
        if hello_ok {
            let path = crate::admin::MINE_HELD_PATH;
            let held = p.client.call("GET", path, None).ok();
            later(move |app| {
                app.home.borrow_mut().held = crate::admin::held_from(held.as_ref());
                draw(app);
            });
        }
    });
    // the phone: which Plenty apps are here, then their icons (kept until the app's version changes; when it can't be
    // read, drawn again once a day)
    let sys = app.sys.clone();
    std::thread::spawn(move || {
        let found = home_apps(&sys.installed());
        let packages: Vec<String> = found.iter().map(|(p, _)| p.clone()).collect();
        later(move |app| {
            {
                let mut h = app.home.borrow_mut();
                h.apps = found;
                h.got_apps = true;
            }
            draw(app);
            crate::apps::draw(app);
            ask_doors(app);
        });
        let dir = sys.files_dir().map(|d| d.join("icons"));
        for pkg in packages {
            let version = sys.app_version(&pkg);
            let kept = dir.as_ref().and_then(|d| kept_icon(d, &pkg, Some(version)));
            let px = kept.or_else(|| {
                let px = sys.icon(&pkg, ICON)?;
                if let Some(d) = dir.as_ref() {
                    let _ = std::fs::create_dir_all(d);
                    let _ = std::fs::write(d.join(icon_file(&pkg)), &px);
                    let v = version.map(|v| v.to_string()).unwrap_or_default();
                    let _ = std::fs::write(d.join(version_file(&pkg)), v);
                }
                Some(px)
            });
            if let Some(px) = px {
                later(move |app| {
                    if let Some(img) = image(&px) {
                        app.home.borrow_mut().icons.insert(pkg, img);
                        draw(app);
                        crate::apps::draw(app);
                    }
                });
            }
        }
    });
}

/// Once the check has its hello and its apps: each joined app's door, at most four at a time and three seconds
/// each, every answer drawn as it comes; then the check is done and kept for next time.
fn ask_doors(app: &Rc<App>) {
    let ask = {
        let h = app.home.borrow();
        if !(h.got_hello && h.got_apps) {
            return;
        }
        to_ask(&h)
    };
    let sys = app.sys.clone();
    std::thread::spawn(move || {
        for four in ask.chunks(4) {
            let asks: Vec<_> = four
                .iter()
                .map(|pkg| {
                    let (sys, pkg) = (sys.clone(), pkg.clone());
                    std::thread::spawn(move || {
                        let st = sys.status(&pkg);
                        later(move |app| {
                            app.home.borrow_mut().status.insert(pkg, st);
                            draw(app);
                        });
                    })
                })
                .collect();
            for a in asks {
                let _ = a.join();
            }
        }
        later(|app| {
            {
                let mut h = app.home.borrow_mut();
                h.checking = false;
                h.checked_at = now();
                if let Some(t) = h.opened.take() {
                    app.sys
                        .log(&format!("timing: all-rows {} ms", t.elapsed().as_millis()));
                }
            }
            save_cache(app);
            draw(app);
            crate::apps::draw(app);
            if app.page.borrow().is_some() {
                crate::apps::draw_page(app);
            }
        });
    });
}

/// An app's kept icon file.
fn icon_file(pkg: &str) -> String {
    format!(
        "{}.rgba",
        pkg.chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_')
            .collect::<String>()
    )
}

/// The version code an app's kept icon was drawn at.
fn version_file(pkg: &str) -> String {
    icon_file(pkg).replace(".rgba", ".version")
}

/// An app's kept icon, if there is one. `fresh` with the app's version now: only when it was drawn at that version,
/// or, when the version can't be read, when it's less than a day old; None: any kept icon (drawn before asking).
fn kept_icon(dir: &std::path::Path, pkg: &str, fresh: Option<Option<i64>>) -> Option<Vec<u8>> {
    let path = dir.join(icon_file(pkg));
    match fresh {
        Some(Some(v)) => {
            let kept = std::fs::read_to_string(dir.join(version_file(pkg))).ok()?;
            if kept.trim() != v.to_string() {
                return None;
            }
        }
        Some(None) => {
            let age = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.elapsed().ok())?;
            if age.as_millis() > u128::from(ICON_DAYS_MS) {
                return None;
            }
        }
        None => {}
    }
    std::fs::read(path)
        .ok()
        .filter(|b| b.len() == (ICON * ICON * 4) as usize)
}

/// What the check found, as kept: hello, the overview, the apps here and what each door said.
pub(crate) fn cache_of(h: &Home) -> Value {
    let status: serde_json::Map<String, Value> = h
        .status
        .iter()
        .filter_map(|(pkg, st)| {
            let st = st.as_ref()?;
            Some((
                pkg.clone(),
                serde_json::json!({ "joined": st.joined, "lastSync": st.last_sync, "can": st.can }),
            ))
        })
        .collect();
    serde_json::json!({
        "hello": h.hello,
        "overview": h.overview,
        "apps": h.apps.iter().map(|(p, n)| serde_json::json!([p, n])).collect::<Vec<_>>(),
        "status": status,
        "at": h.checked_at,
    })
}

/// Home as kept (`cache_of`), before anything is asked.
pub(crate) fn from_cache(v: &Value) -> Home {
    let apps = v
        .get("apps")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|x| {
            let pair = x.as_array()?;
            Some((
                pair.first()?.as_str()?.to_string(),
                pair.get(1)?.as_str()?.to_string(),
            ))
        })
        .collect();
    let status = v
        .get("status")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(pkg, s)| {
            let st = Status {
                joined: s.get("joined").and_then(Value::as_bool).unwrap_or(false),
                last_sync: s.get("lastSync").and_then(Value::as_i64).unwrap_or(0),
                can: s
                    .get("can")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c.as_str().map(str::to_string))
                    .collect(),
                ..Status::default()
            };
            (pkg.clone(), Some(st))
        })
        .collect();
    Home {
        hello: v.get("hello").filter(|x| !x.is_null()).cloned(),
        overview: v.get("overview").filter(|x| !x.is_null()).cloned(),
        apps,
        status,
        ..Home::default()
    }
}

fn save_cache(app: &App) {
    let Some(p) = app.phone.as_ref() else { return };
    let text = cache_of(&app.home.borrow()).to_string();
    let _ = plenty_model::source::Ledger::put(p.store.as_ref(), CACHE, &text);
}

/// Home as kept last time, with the icons kept on the phone, drawn before anything is asked (plan A4: nothing
/// waits on the network before the first frame).
pub fn load_cache(app: &App) {
    let Some(p) = app.phone.as_ref() else { return };
    if !p.client.is_joined() {
        return;
    }
    let kept = plenty_model::source::Ledger::get(p.store.as_ref(), CACHE)
        .ok()
        .flatten()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let Some(kept) = kept else { return };
    let mut h = from_cache(&kept);
    if let Some(dir) = app.sys.files_dir().map(|d| d.join("icons")) {
        for (pkg, _) in &h.apps {
            if let Some(img) = kept_icon(&dir, pkg, None).as_deref().and_then(image) {
                h.icons.insert(pkg.clone(), img);
            }
        }
    }
    let opened = app.home.borrow_mut().opened.take();
    h.opened = opened;
    *app.home.borrow_mut() = h;
}

/// "Join all my apps": one set of join codes for the apps waiting (or all of them, when a join just ran), then each
/// app in turn (the Kotlin `joinAll`).
pub fn join_all(app: &Rc<App>) {
    let Some(p) = app.phone.clone() else { return };
    let packages = {
        let mut h = app.home.borrow_mut();
        if !h.queue.is_empty() {
            return;
        }
        let waiting = h.waiting();
        let packages = if waiting.is_empty() {
            h.apps.iter().map(|(p, _)| p.clone()).collect()
        } else {
            waiting
        };
        for pkg in &packages {
            h.app_state.insert(
                pkg.clone(),
                (w("cn_app_joining").to_string(), State::Waiting),
            );
        }
        h.joined_now = 0;
        h.already_now = 0;
        packages
    };
    // nothing here to join (no other Plenty app on this phone): say so, where the person is (Settings › Plenty
    // Connect's Join all my apps did nothing on screen, 0.35.1's screens walk)
    if packages.is_empty() {
        if let Some(win) = app.w.upgrade() {
            win.set_message(w("cn_apps_none").into());
        }
        return;
    }
    draw(app);
    std::thread::spawn(move || {
        let ids: Vec<&str> = packages.iter().map(|p| family::app_id(p)).collect();
        let r = p.client.join_codes(&ids);
        let r = r.map_err(|e| connect_api::problem(&e).text);
        later(move |app| {
            match r {
                Err(problem) => {
                    let mut h = app.home.borrow_mut();
                    for pkg in &packages {
                        h.app_state.insert(
                            pkg.clone(),
                            (fill("cn_app_failed", &[&problem]), State::Problem),
                        );
                    }
                }
                Ok(codes) => {
                    let queue = packages
                        .iter()
                        .filter_map(|pkg| {
                            codes
                                .iter()
                                .find(|(id, _)| id == family::app_id(pkg))
                                .map(|(_, link)| (pkg.clone(), link.clone()))
                        })
                        .collect();
                    app.home.borrow_mut().queue = queue;
                    next_join(app);
                    return;
                }
            }
            draw(app);
        });
    });
}

/// The next app in the queue: Restock through its door, the others through their join-once screen.
fn next_join(app: &Rc<App>) {
    let first = app.home.borrow().queue.first().cloned();
    let Some((pkg, link)) = first else {
        let (joined, already) = {
            let h = app.home.borrow();
            (h.joined_now, h.already_now)
        };
        if joined + already > 0 {
            if let Some(win) = app.w.upgrade() {
                win.set_message(
                    w("cn_apps_done")
                        .replacen("%1$d", &joined.to_string(), 1)
                        .replacen("%2$d", &already.to_string(), 1)
                        .into(),
                );
            }
        }
        check_now(app);
        // 0.36.7 (A23): Getting your things, while each app brings its things down, once any app joined now
        if joined > 0 {
            crate::getting::open(app);
        }
        return;
    };
    let device = app.sys.device_name();
    if family::app_id(&pkg) == family::RESTOCK {
        let sys = app.sys.clone();
        let interval = sync_minutes(app);
        std::thread::spawn(move || {
            let problem = sys.join_door(&pkg, &link, &device, interval);
            later(move |app| {
                done_one(
                    app,
                    &pkg,
                    match problem {
                        None => Done::Joined,
                        Some(p) => Done::Failed(p),
                    },
                );
            });
        });
        return;
    }
    let pkg2 = pkg.clone();
    app.sys.join_once(
        &pkg,
        &link,
        &device,
        Box::new(move |answer| {
            later(move |app| {
                let done = match answer {
                    // it couldn't be started: too old for join-once
                    None => Done::Old,
                    Some(a) => {
                        let j = JoinOnce::from_answer(Some(&a));
                        if j.ok && j.already {
                            Done::Already
                        } else if j.ok {
                            Done::Joined
                        } else {
                            Done::Failed(j.problem.unwrap_or_else(|| w("cn_app_old").to_string()))
                        }
                    }
                };
                done_one(app, &pkg2, done);
            });
        }),
    );
}

enum Done {
    Joined,
    Already,
    Failed(String),
    Old,
}

fn done_one(app: &Rc<App>, pkg: &str, done: Done) {
    {
        let mut h = app.home.borrow_mut();
        if !h.queue.is_empty() {
            h.queue.remove(0);
        }
        let state = match done {
            Done::Joined => {
                h.joined_now += 1;
                (w("cn_app_joined").to_string(), State::Joined)
            }
            Done::Already => {
                h.already_now += 1;
                (w("cn_app_already").to_string(), State::Joined)
            }
            Done::Failed(p) => (fill("cn_app_failed", &[&p]), State::Problem),
            Done::Old => (w("cn_app_old").to_string(), State::Problem),
        };
        h.app_state.insert(pkg.to_string(), state);
    }
    draw(app);
    next_join(app);
}

/// The phone's sync interval for its Plenty apps (minutes).
pub(crate) fn sync_minutes(app: &App) -> i32 {
    app.phone
        .as_ref()
        .and_then(|p| {
            plenty_model::source::Ledger::get(p.store.as_ref(), SYNC_MINUTES)
                .ok()
                .flatten()
        })
        .and_then(|v| v.parse().ok())
        .filter(|m| family::INTERVALS.contains(m))
        .unwrap_or(15)
}

// ------------------------------------------------------------------ the redesign: Home at a glance, the joined screen

fn ago_short(t: i64) -> String {
    plenty_ui::settings::ago(t, now())
}

/// Home at a glance (admins) and the joined screen (everyone else), from what Home knows.
pub fn draw_glance(app: &App) {
    let Some(win) = app.w.upgrade() else { return };
    let Some(p) = app.phone.as_ref() else { return };
    let c = &p.client;
    if !c.is_joined() {
        return;
    }
    // the emergency sheet's row (0.36.3, K15), read before Home is borrowed: it reads the server's features from it
    let sheet = crate::admin::sheet_home(app).unwrap_or_default();
    // 0.36.4 (A5, A6): Ring one of my phones and the I'm OK check, for everyone but admins
    let care = if app.home.borrow().admin() {
        (String::new(), String::new(), String::new())
    } else {
        crate::admin::care::home_rows(app)
    };
    // Server health at a glance (0.36.4, K5), for admins, read before Home is borrowed too
    let glance = if app.home.borrow().admin() {
        crate::admin::health::glance(app)
    } else {
        None
    };
    let cert_warning = glance.as_ref().and_then(|g| g.cert_warning.clone());
    let mut h = app.home.borrow_mut();
    let admin = h.admin();
    win.set_is_admin(admin);
    let house = c
        .server_name()
        .filter(|x| !x.is_empty())
        .unwrap_or_else(|| w("app_name").to_string());
    let person = c.person_name().unwrap_or_default();
    // the card at the top: in step, or what's wrong in words
    let ov = h.overview.clone();
    let last_backup = ov
        .as_ref()
        .and_then(|o| o.pointer("/backups/last"))
        .and_then(Value::as_i64)
        .filter(|t| *t > 0);
    match (&h.problem, &h.hello) {
        (Some(pr), _) => {
            win.set_step_ok(false);
            win.set_step_title(w("cn_home_problem").into());
            win.set_step_line(pr.as_str().into());
        }
        (None, None) => {
            win.set_step_ok(true);
            win.set_step_title(w("cn_status_checking").into());
            win.set_step_line(SharedString::new());
        }
        (None, Some(_)) if glance.as_ref().is_some_and(|g| g.problem.is_some()) => {
            // what's wrong on the server, in its words, with its fix as the main button (K5)
            let (title, words) = glance
                .as_ref()
                .and_then(|g| g.problem.clone())
                .unwrap_or_default();
            win.set_step_ok(false);
            win.set_step_title(title.into());
            win.set_step_line(words.into());
        }
        (None, Some(_)) => {
            win.set_step_ok(true);
            win.set_step_title(w("rd_in_step").into());
            let mut parts = vec![house.clone()];
            if let Some(t) = last_backup {
                parts.push(fill("rd_last_backup", &[&ago_short(t)]));
            }
            if admin {
                parts.push(w("rd_you_admin").into());
            }
            win.set_step_line(parts.join(" · ").into());
        }
    }
    // Plenty Core 0.35.0's HealthCard: the line under it, and the instant-sync light while phones listen (K5)
    let line = win.get_step_line();
    let lines: Vec<SharedString> = if line.is_empty() {
        Vec::new()
    } else {
        vec![line]
    };
    win.set_health_lines(ModelRc::new(VecModel::from(lines)));
    let live = if admin {
        crate::admin::listening(app)
    } else {
        None
    };
    win.set_health_live(live.is_some());
    let live_words = live.map(plenty_ui::foundations::live_words);
    win.set_health_live_words(live_words.unwrap_or_default().into());
    // the tiles under it: Last backup · Test restore · Disk · Version (the redesign's page 31), and the fixes
    let (tiles, fixes, fix_ids) = glance.map_or_else(Default::default, |g| {
        let tiles: Vec<crate::GlanceTile> = g
            .tiles
            .into_iter()
            .map(|t| crate::GlanceTile {
                value: t.value.into(),
                label: t.label.into(),
                danger: t.danger,
            })
            .collect();
        let words: Vec<SharedString> = g.fixes.iter().map(|(_, x)| x.as_str().into()).collect();
        let ids: Vec<SharedString> = g.fixes.iter().map(|(k, _)| k.as_str().into()).collect();
        (tiles, words, ids)
    });
    win.set_glance_tiles(ModelRc::new(VecModel::from(tiles)));
    win.set_health_fixes(ModelRc::new(VecModel::from(fixes)));
    win.set_health_fix_ids(ModelRc::new(VecModel::from(fix_ids)));
    // Needs you: apps here not joined yet, devices quiet for 3 days, apps a phone is asking for
    let here = h.joined_here();
    let mut needs = Vec::new();
    let mut rows = Vec::new();
    for (pkg, name) in h.apps.clone() {
        if !h.is_joined(&pkg, &here) {
            let icon = h
                .icons
                .get(&pkg)
                .cloned()
                .or_else(|| crate::apps::web_icon_image(&crate::apps::key_of(&pkg)))
                .unwrap_or_default();
            rows.push(crate::NeedRow {
                icon,
                text: fill("rd_need_join", &[&name]).into(),
                button: w("rd_join").into(),
            });
            needs.push(Need::Join(pkg));
        }
    }
    if admin {
        if let Some(o) = ov.as_ref() {
            let quiet = now() - 3 * 86_400_000;
            for u in o
                .get("users")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                for d in u
                    .get("devices")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let synced = d.get("synced").and_then(Value::as_i64).unwrap_or(0);
                    if synced > 0 && synced < quiet {
                        let days = ((now() - synced) / 86_400_000).max(3) as usize;
                        rows.push(crate::NeedRow {
                            icon: crate::icon("device"),
                            text: crate::words::plural(
                                "rd_need_quiet",
                                days,
                                &[d.get("name").and_then(Value::as_str).unwrap_or("?")],
                            )
                            .into(),
                            button: SharedString::new(),
                        });
                        needs.push(Need::Device(
                            d.get("id").and_then(Value::as_str).unwrap_or("").into(),
                        ));
                    }
                }
            }
            for a in o
                .get("apps")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let on = a.get("on").and_then(Value::as_bool).unwrap_or(false);
                if let (false, Some(who)) = (on, a.pointer("/wanted/name").and_then(Value::as_str))
                {
                    let name = a.get("name").and_then(Value::as_str).unwrap_or("?");
                    rows.push(crate::NeedRow {
                        icon: crate::icon("apps"),
                        text: fill("rd_need_asking", &[who, name]).into(),
                        button: SharedString::new(),
                    });
                    needs.push(Need::Asking(
                        a.get("key").and_then(Value::as_str).unwrap_or("").into(),
                    ));
                }
            }
            // a friend's Plenty Connect (0.36.3, K3): their copy is kept here whatever happens; the admin chooses
            for f in o
                .get("friends")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let name = f.get("name").and_then(Value::as_str).unwrap_or("?");
                let text = match f.get("kind").and_then(Value::as_str) {
                    Some("silent") => {
                        let days = f
                            .get("days")
                            .and_then(Value::as_i64)
                            .unwrap_or(14)
                            .to_string();
                        fill("rd_need_friend_silent", &[name, &days])
                    }
                    Some("behind") => {
                        let nights = f
                            .get("nights")
                            .and_then(Value::as_i64)
                            .unwrap_or(3)
                            .to_string();
                        fill("rd_need_friend_behind", &[name, &nights])
                    }
                    _ => continue,
                };
                rows.push(crate::NeedRow {
                    icon: crate::icon("backup"),
                    text: text.into(),
                    button: SharedString::new(),
                });
                needs.push(Need::Friend(
                    f.get("id").and_then(Value::as_str).unwrap_or("").into(),
                ));
            }
        }
    }
    // the away address's certificate, from 14 days before it runs out (0.36.4): opens Server health
    if let Some(words) = cert_warning {
        rows.push(crate::NeedRow {
            icon: crate::icon("globe"),
            text: words.into(),
            button: SharedString::new(),
        });
        needs.push(Need::Page(crate::admin::health::PAGE.into()));
    }
    // big deletes held for this person's answer (0.36.0): the only rows a person who isn't an admin sees
    if !admin {
        rows.clear();
        needs.clear();
    }
    // first: Plenty Core's Needs you shows one row at a time, and these can't wait (the phone keeps asking)
    for (held, _) in h.held.clone().into_iter().rev() {
        let row = crate::NeedRow {
            icon: crate::icon("bin"),
            text: plenty_ui::brake::waiting_line(&held, "").into(),
            button: SharedString::new(),
        };
        rows.insert(0, row);
        needs.insert(0, Need::Held);
    }
    win.set_needs_title(w("rd_needs_you").into());
    win.set_w_see_all(w("rd_see_all").into());
    win.set_w_see_fewer(w("rd_see_fewer").into());
    win.set_needs(ModelRc::new(VecModel::from(rows)));
    h.needs = needs;
    // This phone: how many of its Plenty apps are joined, and its last sync
    let joined_here_n = h.apps.iter().filter(|(p, _)| h.is_joined(p, &here)).count();
    let last = h
        .apps
        .iter()
        .map(|(p, _)| h.last_sync(p))
        .max()
        .unwrap_or(0);
    // "6 apps joined", and "Synced just now" under it (the redesign's page 31)
    let joined_words = crate::words::plural("rd_apps_joined", joined_here_n, &[]);
    let line = if last > 0 {
        fill("cn_app_synced_when", &[&ago_short(last)])
    } else {
        String::new()
    };
    win.set_this_phone_title(w("rd_this_phone").into());
    win.set_this_phone_apps(joined_words.as_str().into());
    win.set_this_phone_line(line.into());
    // the joined screen (not an admin): who you are, who looks after the server
    // 0.36.4 (A7; the redesign's page 31): "Connected to The Rivers", "Mia · synced just now", and "Changes arrive
    // in seconds" while instant sync is on
    win.set_joined_title(fill("rd_connected_to", &[&house]).into());
    let mut about = vec![person.clone()];
    if last > 0 {
        about.push(fill("rd_synced_ago", &[&ago_short(last).to_lowercase()]));
    }
    let mut joined_line = about.join(" · ");
    // only when this phone knows it's on (Core hands Connect no sync switches of its own)
    if plenty_ui::sync_needs::get().is_some_and(|e| e.instant_on) {
        joined_line.push('\n');
        joined_line.push_str(w("rd_changes_seconds"));
    }
    win.set_joined_line(joined_line.into());
    win.set_your_apps_label(w("rd_my_apps").to_uppercase().into());
    let joined_names: Vec<String> = h
        .apps
        .iter()
        .filter(|(p, _)| h.is_joined(p, &here))
        .map(|(_, n)| n.trim_start_matches("Plenty ").to_string())
        .collect();
    win.set_my_apps_line(
        if joined_names.is_empty() {
            String::new()
        } else {
            format!("{joined_words} · {}", joined_names.join(", "))
        }
        .into(),
    );
    win.set_ring_label(care.0.into());
    win.set_ok_label(care.1.into());
    win.set_ok_value(care.2.into());
    win.set_my_data_label(w("rd_my_data").into());
    win.set_my_data_line(w("rd_my_data_line").into());
    let admins: Vec<String> = h
        .hello
        .as_ref()
        .and_then(|x| x.get("people"))
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter(|p| p.get("admin").and_then(Value::as_bool) == Some(true))
                .filter_map(|p| p.get("name").and_then(Value::as_str).map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let who = match admins.as_slice() {
        [] => w("rd_an_admin").to_string(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    };
    // the emergency sheet's row (0.36.3, K15), when the server has it
    let (label, line) = sheet;
    win.set_sheet_label(label.into());
    win.set_sheet_line(line.into());
    win.set_admins_line(
        fill(
            if admins.len() > 1 {
                "rd_admins_are"
            } else {
                "rd_admin_is"
            },
            &[&who],
        )
        .into(),
    );
}

/// A "Needs you" row's button (or the row) was tapped.
pub fn need_acted(app: &Rc<App>, i: usize) {
    let need = app.home.borrow().needs.get(i).cloned();
    match need {
        Some(Need::Join(pkg)) => join_one(app, pkg),
        Some(Need::Device(id)) => crate::admin::open(app, format!("{}{id}", crate::admin::PHONE)),
        Some(Need::Asking(key)) => crate::apps::open(app, key, None),
        Some(Need::Held) => crate::admin::open(app, crate::admin::MINE_DELETED.to_string()),
        Some(Need::Friend(id)) => crate::admin::open_friend(app, &id),
        Some(Need::Page(id)) => crate::admin::open(app, id),
        None => {}
    }
}

/// A held delete was answered on Recently deleted: off Home's Needs you.
pub fn answered(app: &App, id: &str) {
    app.home
        .borrow_mut()
        .held
        .retain(|(h, _)| h.hold.as_deref() != Some(id));
    draw(app);
}

/// Joins one app on this phone (as "Join all my apps" does, for that app alone).
fn join_one(app: &Rc<App>, pkg: String) {
    let Some(p) = app.phone.clone() else { return };
    {
        let mut h = app.home.borrow_mut();
        if !h.queue.is_empty() {
            return;
        }
        h.app_state.insert(
            pkg.clone(),
            (w("cn_app_joining").to_string(), State::Waiting),
        );
        h.joined_now = 0;
        h.already_now = 0;
    }
    draw(app);
    std::thread::spawn(move || {
        let id = family::app_id(&pkg).to_string();
        let r = p.client.join_codes(&[id.as_str()]);
        later(move |app| match r {
            Ok(codes) => {
                if let Some((_, link)) = codes.into_iter().find(|(a, _)| *a == id) {
                    app.home.borrow_mut().queue = vec![(pkg, link)];
                    next_join(app);
                }
            }
            Err(e) => {
                let problem = connect_api::problem(&e).text;
                app.home
                    .borrow_mut()
                    .app_state
                    .insert(pkg, (fill("cn_app_failed", &[&problem]), State::Problem));
                draw(app);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_phone_last_synced_when_its_newest_app_did() {
        // Settings › Plenty Connect said "Not synced yet" for ever (0.30.0 never filled it in)
        let hello = serde_json::json!({ "you": { "apps": [
            { "app": "notes", "synced": 1_000 }, { "app": "todo", "synced": 5_000 }, { "app": "talk", "synced": null }
        ] } });
        assert_eq!(phone_last_sync(Some(&hello), []), 5_000);
        // Restock's time is only on the phone
        assert_eq!(phone_last_sync(Some(&hello), [9_000, 0]), 9_000);
        assert_eq!(phone_last_sync(None, []), 0);
        assert_eq!(
            phone_last_sync(Some(&serde_json::json!({ "you": { "apps": [] } })), [0]),
            0
        );
    }

    use super::*;

    #[test]
    fn keys_and_people_read_as_today() {
        assert_eq!(key("org.plentysoftware.notes.debug"), "notes");
        assert_eq!(key("org.plentysoftware.restock"), "restock");
        assert_eq!(people(1), "1 person");
        assert_eq!(people(3), "3 people");
    }

    fn installed() -> Vec<(String, Option<String>)> {
        vec![
            (
                "org.plentysoftware.connect".into(),
                Some("Plenty Connect".into()),
            ),
            (
                "org.plentysoftware.bookmarks".into(),
                Some("Plenty Bookmarks".into()),
            ),
            (
                "org.plentysoftware.notes".into(),
                Some("Plenty Notes".into()),
            ),
            // a family app newer than this Core's list, found by the family door's sign
            (
                "org.plentysoftware.newapp".into(),
                Some("Plenty New App".into()),
            ),
            // Android gave no name
            ("org.plentysoftware.todo".into(), None),
        ]
    }

    #[test]
    fn home_lists_every_plenty_app_here_with_its_own_name() {
        let apps = home_apps(&installed());
        let names: Vec<&str> = apps.iter().map(|(_, n)| n.as_str()).collect();
        // never Plenty Connect itself; a newer app is listed; a missing name is the family list's
        assert_eq!(
            names,
            vec![
                "Plenty Bookmarks",
                "Plenty Notes",
                "Plenty New App",
                "Plenty To Do"
            ]
        );
    }

    #[test]
    fn joined_by_the_server_first_and_only_joined_doors_are_asked() {
        // Bookmarks joined (the server says so); Notes here, not joined; Health joined on the server but not here
        let hello = serde_json::json!({ "you": { "apps": [
            { "app": "bookmarks", "synced": 7_000 }, { "app": "health", "synced": 9_000 }
        ] } });
        let h = Home {
            hello: Some(hello),
            apps: home_apps(&installed()),
            ..Home::default()
        };
        let here = h.joined_here();
        assert!(h.is_joined("org.plentysoftware.bookmarks", &here));
        assert_eq!(h.last_sync("org.plentysoftware.bookmarks"), 7_000);
        // Notes: a Join row (Needs you); Health isn't on Home at all
        let waiting = h.waiting();
        assert!(waiting.contains(&"org.plentysoftware.notes".to_string()));
        assert!(!h.apps.iter().any(|(p, _)| p.contains("health")));
        // only Bookmarks' door is asked
        assert_eq!(to_ask(&h), vec!["org.plentysoftware.bookmarks".to_string()]);
        // the server couldn't be asked: every app here's door is
        let offline = Home {
            apps: home_apps(&installed()),
            ..Home::default()
        };
        assert_eq!(to_ask(&offline).len(), 4);
    }

    #[test]
    fn home_draws_from_what_was_kept() {
        let mut h = Home {
            hello: Some(serde_json::json!({ "you": { "apps": [{ "app": "notes" }] } })),
            apps: vec![("org.plentysoftware.notes".into(), "Plenty Notes".into())],
            checked_at: 5,
            ..Home::default()
        };
        h.status.insert(
            "org.plentysoftware.notes".into(),
            Some(Status {
                joined: true,
                last_sync: 42,
                can: vec!["sync".into()],
                ..Status::default()
            }),
        );
        let back = from_cache(&cache_of(&h));
        assert_eq!(back.apps, h.apps);
        assert_eq!(back.hello, h.hello);
        assert_eq!(back.last_sync("org.plentysoftware.notes"), 42);
        assert!(back.waiting().is_empty());
        // nothing kept yet: an empty Home, never a crash
        assert!(from_cache(&serde_json::Value::Null).apps.is_empty());
    }

    #[test]
    fn an_app_is_joined_by_its_door_or_by_the_server() {
        let mut h = Home {
            hello: Some(
                serde_json::json!({ "you": { "apps": [{ "app": "org.plentysoftware.todo" }] } }),
            ),
            ..Home::default()
        };
        h.apps = vec![
            ("org.plentysoftware.notes".into(), "Plenty Notes".into()),
            ("org.plentysoftware.todo".into(), "Plenty To Do".into()),
            ("org.plentysoftware.music".into(), "Plenty Music".into()),
        ];
        h.status.insert(
            "org.plentysoftware.notes".into(),
            Some(Status {
                joined: true,
                ..Status::default()
            }),
        );
        h.status.insert("org.plentysoftware.music".into(), None);
        assert_eq!(h.waiting(), vec!["org.plentysoftware.music".to_string()]);
    }
}
