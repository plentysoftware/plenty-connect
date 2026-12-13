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
    let person = c.person_name().unwrap_or_default();
    win.set_subtitle(
        fill(
            if h.admin() {
                "cn_top_admin"
            } else {
                "cn_top_you"
            },
            &[&house, &person],
        )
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
            let (words, state) = h.app_state.get(pkg).cloned().unwrap_or_else(|| {
                if h.is_joined(pkg, &here) {
                    let last = h
                        .status
                        .get(pkg)
                        .cloned()
                        .flatten()
                        .map_or(0, |s| s.last_sync);
                    let words = if last > 0 {
                        fill(
                            "cn_app_synced_when",
                            &[&plenty_ui::settings::ago(last, now())],
                        )
                    } else {
                        w("cn_app_already").to_string()
                    };
                    (words, State::Joined)
                } else {
                    (w("cn_app_waiting").to_string(), State::Waiting)
                }
            });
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
        later(move |app| {
            {
                let mut h = app.home.borrow_mut();
                h.checking = false;
                if hello.is_some() {
                    h.hello = hello;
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

#[cfg(test)]
mod tests {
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
