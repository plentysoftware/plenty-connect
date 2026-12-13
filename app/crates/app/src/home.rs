//! Home: the server card and the Plenty apps on this phone, with "Join all my apps" (the Kotlin `MainActivity`'s
//! `drawHome`, `check`, `joinAll` and `nextJoin`, in the same words and order).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use plenty_sync::family::{self, JoinOnce, Status};
use serde_json::Value;
use slint::{Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};

use crate::words::{fill, w};
use crate::{later, App, AppRow};

/// How big the apps' icons are drawn (pixels).
const ICON: i32 = 96;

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

/// One app found on the phone: its package, name, door status and icon pixels.
type Found = (String, String, Option<Status>, Option<Vec<u8>>);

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
    /// What each "Needs you" row does, in order.
    needs: Vec<Need>,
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
        self.status
            .get(pkg)
            .cloned()
            .flatten()
            .is_some_and(|s| s.joined)
            || here.contains(key(pkg))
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
    win.set_home_lines(ModelRc::new(VecModel::from(lines)));
    // the apps on this phone
    let here = h.joined_here();
    let rows: Vec<AppRow> = h
        .apps
        .iter()
        .map(|(pkg, name)| {
            // a joined app says when it last synced, whether it was joined just now or before ("Already joined"
            // only until its first sync), so every row on the list reads the same way
            let last = h
                .status
                .get(pkg)
                .cloned()
                .flatten()
                .map_or(0, |s| s.last_sync);
            let synced = (last > 0).then(|| {
                fill(
                    "cn_app_synced_when",
                    &[&plenty_ui::settings::ago(last, now())],
                )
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
            let icon = h.icons.get(pkg).cloned();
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

/// Hello, then each app's own word on how it's doing through its door; then draws again (the Kotlin `check`, each
/// time the screen comes back).
pub fn check(app: &Rc<App>) {
    let Some(p) = app.phone.clone() else { return };
    if !p.client.is_joined() || app.home.borrow().checking {
        draw(app);
        return;
    }
    app.home.borrow_mut().checking = true;
    draw(app);
    let sys = app.sys.clone();
    std::thread::spawn(move || {
        let r = p.client.hello();
        let apps: Vec<Found> = sys
            .others()
            .into_iter()
            .filter(|pkg| family::app_id(pkg) != family::CONNECT)
            .map(|pkg| {
                let name = sys.label(&pkg).unwrap_or_else(|| key(&pkg).to_string());
                let st = sys.status(&pkg);
                let icon = sys.icon(&pkg, ICON);
                (pkg, name, st, icon)
            })
            .collect();
        let (hello, problem) = match r {
            Ok(v) => (Some(v), None),
            Err(e) => (None, Some(connect_api::problem(&e).text)),
        };
        // admins: the overview for Home at a glance (a phone that isn't an admin's never calls admin routes)
        let admin = hello
            .as_ref()
            .and_then(|h| h.pointer("/you/person/admin"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let overview = if admin {
            p.client.call("GET", "/api/v1/web/overview", None).ok()
        } else {
            None
        };
        later(move |app| {
            {
                let mut h = app.home.borrow_mut();
                h.checking = false;
                if hello.is_some() {
                    h.hello = hello;
                }
                if admin {
                    if overview.is_some() {
                        h.overview = overview;
                    }
                } else {
                    h.overview = None;
                }
                h.problem = problem;
                h.status.clear();
                h.apps.clear();
                for (pkg, name, st, icon) in apps {
                    if let Some(img) = icon.as_deref().and_then(image) {
                        h.icons.insert(pkg.clone(), img);
                    }
                    h.status.insert(pkg.clone(), st);
                    h.apps.push((pkg, name));
                }
            }
            draw(app);
            crate::apps::draw(app);
            crate::admin::tabs_stale(app);
            crate::admin::draw_tabs(app);
            if app.w.upgrade().is_some_and(|w| w.get_tab() != 0) {
                crate::apps::load_server(app);
            }
        });
    });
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
        check(app);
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
    // the three numbers: People · Devices · Apps on
    let people_n = ov
        .as_ref()
        .and_then(|o| o.get("people"))
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let devices_n = ov
        .as_ref()
        .and_then(|o| o.get("phones"))
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let apps_on = h
        .hello
        .as_ref()
        .and_then(|x| x.get("apps"))
        .and_then(Value::as_object)
        .map_or(0, |m| {
            m.values().filter(|v| v.as_bool() == Some(true)).count()
        });
    win.set_numbers(ModelRc::new(VecModel::from(vec![
        crate::NumberItem {
            number: people_n.to_string().into(),
            label: w("cn_tab_people").into(),
        },
        crate::NumberItem {
            number: devices_n.to_string().into(),
            label: w("cn_phones").into(),
        },
        crate::NumberItem {
            number: apps_on.to_string().into(),
            label: w("rd_apps_on").into(),
        },
    ])));
    // Needs you: apps here not joined yet, devices quiet for 3 days, apps a phone is asking for
    let here = h.joined_here();
    let mut needs = Vec::new();
    let mut rows = Vec::new();
    let join_icon = crate::icon("sync");
    for (pkg, name) in h.apps.clone() {
        if !h.is_joined(&pkg, &here) {
            rows.push(crate::NeedRow {
                icon: join_icon.clone(),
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
        }
    }
    win.set_needs_title(w("rd_needs_you").into());
    win.set_needs(ModelRc::new(VecModel::from(rows)));
    h.needs = needs;
    // This phone: how many of its Plenty apps are joined, and its last sync
    let joined_here_n = h.apps.iter().filter(|(p, _)| h.is_joined(p, &here)).count();
    let last = h
        .status
        .values()
        .flatten()
        .map(|s| s.last_sync)
        .max()
        .unwrap_or(0);
    let mut line = crate::words::plural("rd_apps_joined", joined_here_n, &[]);
    if last > 0 {
        line = format!(
            "{line} · {}",
            fill("cn_app_synced_when", &[&ago_short(last)])
        );
    }
    win.set_this_phone_title(w("rd_this_phone").into());
    win.set_this_phone_line(line.into());
    // the joined screen (not an admin): who you are, who looks after the server
    win.set_joined_title(w("rd_joined_title").into());
    win.set_joined_line(fill("rd_joined_line", &[&person, &house]).into());
    win.set_your_apps_label(w("rd_your_apps").to_uppercase().into());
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
    win.set_admins_line(
        fill(
            if admins.len() > 1 {
                "rd_admins_look_after_many"
            } else {
                "rd_admins_look_after"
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
        None => {}
    }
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
