//! The Apps tab and one app's page (the Kotlin `MainActivity.drawApps` and `AppPageActivity`, in the same words and
//! order). The page is a Settings-style page: rows for how the app is doing on this phone, what you can do from
//! here, and for admins the household's switch, its phones and its settings on the server.

use std::rc::Rc;

use plenty_sync::family::{self, Status};
use plenty_ui::settings::{Page, Row, Section};
use serde_json::{json, Value};
use slint::{ModelRc, VecModel};

use crate::words::{fill, w};
use crate::{later, App, AppRow};

/// The server's app names, for people who aren't admins (admins get them from the server), as in `apps.mjs`.
pub const NAMES: &[(&str, &str)] = &[
    ("calendar", "Calendar"),
    ("notes", "Notes"),
    ("todo", "To Do"),
    ("talk", "Talk"),
    ("restock", "Restock"),
    ("recipes", "Recipes"),
    ("wallet", "Wallet"),
    ("budget", "Budget"),
    ("pricetracker", "Price Tracker"),
    ("music", "Music"),
    ("maps", "Maps"),
    ("plants", "Plants"),
    ("clock", "Clock"),
    ("recorder", "Voice Recorder"),
    ("warranty", "Warranty"),
    ("weather", "Weather"),
    ("mail", "Mail"),
    ("files", "Files"),
    ("gallery", "Gallery"),
];

/// The admin pages each app's page links to (`AdminActivity.pagesFor`): the word for its title, and the page.
fn admin_pages(key: &str) -> Vec<(&'static str, &'static str)> {
    match key {
        "calendar" => vec![
            ("cn_house_calendars", "house:calendars"),
            ("cn_links", "links"),
        ],
        "notes" => vec![("cn_house_notes", "house:notes")],
        "todo" => vec![("cn_house_lists", "house:todo")],
        "talk" => vec![("cn_house_contacts", "house:contacts")],
        "music" => vec![("cn_music", "music")],
        "plants" => vec![("cn_plants", "plants")],
        "warranty" => vec![("cn_warranties", "warranties")],
        "maps" => vec![("cn_maps", "maps")],
        "files" | "gallery" => vec![("cn_parcels", "parcels")],
        "restock" => vec![("cn_restock", "restock")],
        _ => Vec::new(),
    }
}

/// Each app's own icon, the same files as the web page's (`public/icons/`), for apps that aren't on this phone.
fn web_icon(key: &str) -> Option<&'static [u8]> {
    Some(match key {
        "budget" => include_bytes!("../../../../public/icons/budget.svg"),
        "calendar" => include_bytes!("../../../../public/icons/calendar.svg"),
        "clock" => include_bytes!("../../../../public/icons/clock.svg"),
        "files" => include_bytes!("../../../../public/icons/files.svg"),
        "gallery" => include_bytes!("../../../../public/icons/gallery.svg"),
        "mail" => include_bytes!("../../../../public/icons/mail.svg"),
        "maps" => include_bytes!("../../../../public/icons/maps.svg"),
        "music" => include_bytes!("../../../../public/icons/music.svg"),
        "notes" => include_bytes!("../../../../public/icons/notes.svg"),
        "plants" => include_bytes!("../../../../public/icons/plants.svg"),
        "pricetracker" => include_bytes!("../../../../public/icons/pricetracker.svg"),
        "recipes" => include_bytes!("../../../../public/icons/recipes.svg"),
        "recorder" => include_bytes!("../../../../public/icons/recorder.svg"),
        "restock" => include_bytes!("../../../../public/icons/restock.svg"),
        "talk" => include_bytes!("../../../../public/icons/talk.svg"),
        "todo" => include_bytes!("../../../../public/icons/todo.svg"),
        "wallet" => include_bytes!("../../../../public/icons/wallet.svg"),
        "warranty" => include_bytes!("../../../../public/icons/warranty.svg"),
        "weather" => include_bytes!("../../../../public/icons/weather.svg"),
        _ => return None,
    })
}

/// An app's icon: its own on this phone, else the web page's.
fn icon_for(app: &App, key: &str, pkg: Option<&String>) -> Option<slint::Image> {
    pkg.and_then(|p| app.home.borrow().icon(p))
        .or_else(|| web_icon(key).and_then(|b| slint::Image::load_from_svg_data(b).ok()))
}

/// The server's key for an app on this phone (Phone, Messages and Contacts are Talk's).
pub fn key_of(pkg: &str) -> String {
    let id = family::app_id(pkg);
    match id.rsplit('.').next().unwrap_or(id) {
        "phone" | "messages" | "contacts" => "talk".into(),
        k => k.into(),
    }
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// An app's page to open: the server's key, and its package if it's on this phone.
type Target = (String, Option<String>);

/// What the Apps tab knows.
#[derive(Default)]
pub struct Tab {
    /// Admins: the server's list of apps.
    pub server: Option<Vec<Value>>,
    /// What's typed in "Search apps".
    pub query: String,
    /// The rows on screen, for taps: (key, package on this phone).
    shown: (Vec<Target>, Vec<Target>),
}

/// One app's page.
pub struct AppPage {
    key: String,
    pkg: Option<String>,
    status: Option<Status>,
    asked: bool,
    server: Option<Value>,
    busy: Option<&'static str>,
    /// The page as drawn, for taps.
    page: Option<Page>,
}

/// The package on this phone for the server's app `key`, if it's here.
fn here(app: &App, key: &str) -> Option<String> {
    app.home
        .borrow()
        .apps()
        .iter()
        .map(|(p, _)| p.clone())
        .find(|p| key_of(p) == key)
}

/// Draws the Apps tab.
pub fn draw(app: &App) {
    let Some(win) = app.w.upgrade() else { return };
    let (hello_on, admin) = {
        let h = app.home.borrow();
        (
            h.hello.as_ref().and_then(|v| v.get("apps")).cloned(),
            h.admin(),
        )
    };
    let tab = app.apps.borrow();
    let rows: Vec<(String, String, Option<String>, bool)> = match (&tab.server, admin) {
        (Some(list), true) => list
            .iter()
            .map(|a| {
                let s = |k: &str| a.get(k).and_then(Value::as_str).map(str::to_string);
                (
                    s("key").unwrap_or_default(),
                    s("name").unwrap_or_default(),
                    s("syncs"),
                    a.get("on").and_then(Value::as_bool).unwrap_or(true),
                )
            })
            .collect(),
        _ => NAMES
            .iter()
            .map(|(k, n)| {
                // hello's apps missing counts as on
                let on = hello_on
                    .as_ref()
                    .is_none_or(|o| o.get(*k).and_then(Value::as_bool).unwrap_or(false));
                (k.to_string(), n.to_string(), None, on)
            })
            .collect(),
    };
    drop(tab);
    let total = rows.len();
    let mut on_rows = Vec::new();
    let mut off_rows = Vec::new();
    let mut shown = (Vec::new(), Vec::new());
    let query = app.apps.borrow().query.trim().to_lowercase();
    for (key, name, syncs, on) in rows {
        if !query.is_empty() && !name.to_lowercase().contains(&query) {
            continue;
        }
        let pkg = here(app, &key);
        let icon = icon_for(app, &key, pkg.as_ref());
        let line = syncs
            .map(|s| cap(&s))
            .unwrap_or_else(|| w(if on { "cn_app_on" } else { "cn_app_off_short" }).to_string());
        let row = AppRow {
            has_icon: icon.is_some(),
            icon: icon.unwrap_or_default(),
            name: name.into(),
            line: line.into(),
            problem: false,
        };
        if on {
            on_rows.push(row);
            shown.0.push((key, pkg));
        } else {
            off_rows.push(row);
            shown.1.push((key, pkg));
        }
    }
    win.set_apps_info(w("cn_apps_tab_info").into());
    win.set_apps_on_label(
        fill("cn_apps_on_count", &[])
            .replacen("%1$d", &on_rows.len().to_string(), 1)
            .replacen("%2$d", &total.to_string(), 1)
            .to_uppercase()
            .into(),
    );
    win.set_apps_more_label(w("cn_apps_more").to_uppercase().into());
    win.set_apps_on(ModelRc::new(VecModel::from(on_rows)));
    win.set_apps_off(ModelRc::new(VecModel::from(off_rows)));
    app.apps.borrow_mut().shown = shown;
}

/// Admins: the server's list of apps (names, what each keeps, on or off).
pub fn load_server(app: &Rc<App>) {
    if !app.home.borrow().admin() {
        return;
    }
    let Some(p) = app.phone.clone() else { return };
    std::thread::spawn(move || {
        let r = connect_api::Api::new(&p.client).web("GET", "apps", None);
        later(move |app| {
            if let Ok(m) = r {
                let list = m
                    .get("apps")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                app.apps.borrow_mut().server = Some(list);
                draw(app);
                if app.page.borrow().is_some() {
                    page_server_loaded(app);
                }
            }
        });
    });
}

/// A row on the Apps tab: `on` the first card or the second.
pub fn tapped(app: &Rc<App>, on: bool, i: usize) {
    let target = {
        let t = app.apps.borrow();
        let list = if on { &t.shown.0 } else { &t.shown.1 };
        list.get(i).cloned()
    };
    if let Some((key, pkg)) = target {
        open(app, key, pkg);
    }
}

/// A row on Home: its app's page.
pub fn tapped_home(app: &Rc<App>, i: usize) {
    let pkg = app.home.borrow().apps().get(i).map(|(p, _)| p.clone());
    if let Some(pkg) = pkg {
        open(app, key_of(&pkg), Some(pkg));
    }
}

/// Opens an app's page.
pub fn open(app: &Rc<App>, key: String, pkg: Option<String>) {
    let server = app.apps.borrow().server.as_ref().and_then(|l| {
        l.iter()
            .find(|a| a.get("key").and_then(Value::as_str) == Some(key.as_str()))
            .cloned()
    });
    *app.page.borrow_mut() = Some(AppPage {
        key,
        pkg,
        status: None,
        asked: false,
        server,
        busy: None,
        page: None,
    });
    draw_page(app);
    if let Some(win) = app.w.upgrade() {
        win.set_screen(1);
    }
    load_page(app);
}

/// The door status and hello again, then the server's list for admins (the Kotlin `load`, each time it comes back).
fn load_page(app: &Rc<App>) {
    let Some(p) = app.phone.clone() else { return };
    let pkg = app.page.borrow().as_ref().and_then(|pg| pg.pkg.clone());
    let sys = app.sys.clone();
    std::thread::spawn(move || {
        let st = pkg.as_deref().and_then(|pk| sys.status(pk));
        let h = p.client.hello().ok();
        later(move |app| {
            if let Some(pg) = app.page.borrow_mut().as_mut() {
                pg.status = st;
                pg.asked = true;
            }
            if h.is_some() {
                app.home.borrow_mut().hello = h;
            }
            draw_page(app);
            load_server(app);
        });
    });
}

fn page_server_loaded(app: &Rc<App>) {
    let server = {
        let pg = app.page.borrow();
        let Some(pg) = pg.as_ref() else { return };
        app.apps.borrow().server.as_ref().and_then(|l| {
            l.iter()
                .find(|a| a.get("key").and_then(Value::as_str) == Some(pg.key.as_str()))
                .cloned()
        })
    };
    if let Some(pg) = app.page.borrow_mut().as_mut() {
        pg.server = server;
    }
    draw_page(app);
}

/// The app's name: the server's, its own on this phone, the built-in list's, or its key.
fn name_of(app: &App, pg: &AppPage) -> String {
    pg.server
        .as_ref()
        .and_then(|s| s.get("name"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| {
            pg.pkg.as_ref().and_then(|p| {
                app.home
                    .borrow()
                    .apps()
                    .iter()
                    .find(|(pk, _)| pk == p)
                    .map(|(_, n)| n.clone())
            })
        })
        .or_else(|| {
            NAMES
                .iter()
                .find(|(k, _)| *k == pg.key)
                .map(|(_, n)| n.to_string())
        })
        .unwrap_or_else(|| pg.key.clone())
}

fn value_row(title: String, value: String) -> Row {
    Row::Action {
        title,
        info: None,
        id: "",
        value: Some(value),
        danger: false,
        icon: None,
    }
}

fn action(
    title: String,
    id: &'static str,
    value: Option<String>,
    info: Option<String>,
    danger: bool,
) -> Row {
    Row::Action {
        title,
        info,
        id,
        value,
        danger,
        icon: None,
    }
}

/// The page (the Kotlin `page`).
fn build(app: &App, pg: &AppPage) -> Page {
    let name = name_of(app, pg);
    let admin = app.home.borrow().admin();
    let hello_on = app
        .home
        .borrow()
        .hello
        .as_ref()
        .and_then(|h| h.get("apps"))
        .and_then(|a| a.get(&pg.key))
        .and_then(Value::as_bool);
    let st = pg.status.clone();
    let joined = st.as_ref().is_some_and(|s| s.joined);
    let on = pg
        .server
        .as_ref()
        .and_then(|s| s.get("on"))
        .and_then(Value::as_bool)
        .or(hello_on)
        .unwrap_or(true);
    let installed = pg.pkg.is_some();
    let syncs = pg
        .pkg
        .as_deref()
        .map(plenty_ui::join::what_it_syncs)
        .or_else(|| {
            pg.server
                .as_ref()
                .and_then(|s| s.get("syncs"))
                .and_then(Value::as_str)
                .map(cap)
        });
    let household = || {
        value_row(
            w("cn_page_household").into(),
            w(if on { "cn_app_on" } else { "cn_app_off_short" }).into(),
        )
    };
    let mut sections = Vec::new();
    if installed {
        let mut rows = vec![value_row(
            w("cn_page_status").into(),
            match &st {
                _ if !pg.asked => w("cn_loading").into(),
                None => w("cn_page_old").into(),
                Some(s) if s.joined => fill(
                    "cn_page_joined_as",
                    &[
                        s.person.as_deref().unwrap_or("?"),
                        s.house.as_deref().unwrap_or(w("app_name")),
                    ],
                ),
                Some(_) => w("cn_app_waiting").into(),
            },
        )];
        if let Some(s) = st.as_ref().filter(|s| s.joined) {
            rows.push(value_row(
                w("cn_page_last").into(),
                if s.last_sync > 0 {
                    plenty_ui::settings::ago(s.last_sync, now())
                } else {
                    w("cn_never").into()
                },
            ));
            if let Some(p) = s.problem.as_deref().filter(|p| !p.trim().is_empty()) {
                rows.push(Row::Note {
                    text: fill("cn_page_problem", &[p]),
                });
            }
        }
        if let Some(sy) = syncs.as_ref().filter(|s| !s.trim().is_empty()) {
            rows.push(value_row(w("cn_page_syncs").into(), sy.clone()));
        }
        rows.push(household());
        if !on {
            rows.push(Row::Note {
                text: w("cn_page_off_note").into(),
            });
        }
        sections.push(Section { label: None, rows });
        let mut acts = Vec::new();
        let can = |m: &str| st.as_ref().is_some_and(|s| s.can.iter().any(|c| c == m));
        let busy_words = |m: &str| (pg.busy == Some(m)).then(|| w("cn_page_syncing").to_string());
        if joined && can(family::SYNC) {
            acts.push(action(
                w("cn_page_sync").into(),
                "sync",
                busy_words(family::SYNC),
                None,
                false,
            ));
        }
        if joined && can(family::RESYNC) {
            acts.push(action(
                w("cn_page_resync").into(),
                "resync",
                busy_words(family::RESYNC),
                Some(w("cn_page_resync_info").into()),
                false,
            ));
        }
        if !joined && pg.asked && on {
            acts.push(action(
                fill("cn_page_join", &[&name]),
                "join",
                None,
                None,
                false,
            ));
        }
        acts.push(action(
            fill("cn_page_open", &[&name]),
            "open",
            None,
            None,
            false,
        ));
        sections.push(Section {
            label: None,
            rows: acts,
        });
    } else {
        let mut rows = Vec::new();
        if let Some(sy) = syncs.as_ref().filter(|s| !s.trim().is_empty()) {
            rows.push(value_row(w("cn_page_syncs").into(), sy.clone()));
        }
        rows.push(household());
        let n = NAMES
            .iter()
            .find(|(k, _)| *k == pg.key)
            .map_or(name.clone(), |(_, n)| n.to_string());
        rows.push(Row::Note {
            text: fill("cn_page_not_here", &[&n]),
        });
        sections.push(Section { label: None, rows });
    }
    if let (true, Some(sv)) = (admin, pg.server.as_ref()) {
        let wanted = sv
            .pointer("/wanted/name")
            .and_then(Value::as_str)
            .map(|n| fill("cn_app_wanted", &[n]));
        sections.push(Section {
            label: Some(w("cn_page_for_household").into()),
            rows: vec![Row::Toggle {
                title: w("cn_page_on").into(),
                info: Some(w("cn_page_on_info").into()),
                key: "app_on",
                on: sv.get("on").and_then(Value::as_bool).unwrap_or(true),
                summary: wanted,
            }],
        });
        let devices: Vec<Row> = sv
            .get("devices")
            .and_then(Value::as_array)
            .map(|l| {
                l.iter()
                    .map(|d| {
                        let s = |k: &str| d.get(k).and_then(Value::as_str);
                        let mut parts: Vec<String> = Vec::new();
                        if let Some(p) = s("person") {
                            parts.push(p.into());
                        }
                        if let Some(t) = d.get("synced").and_then(Value::as_i64) {
                            parts.push(plenty_ui::settings::ago(t, now()));
                        }
                        value_row(s("name").unwrap_or("?").into(), parts.join(" · "))
                    })
                    .collect()
            })
            .unwrap_or_default();
        sections.push(Section {
            label: Some(w("cn_page_devices").into()),
            rows: if devices.is_empty() {
                vec![Row::Note {
                    text: w("cn_page_no_devices").into(),
                }]
            } else {
                devices
            },
        });
        let pages = admin_pages(&pg.key);
        if !pages.is_empty() {
            sections.push(Section {
                label: Some(w("cn_page_admin").into()),
                rows: pages
                    .into_iter()
                    .map(|(t, id)| action(w(t).into(), id, None, None, false))
                    .collect(),
            });
        }
    }
    if installed && joined {
        sections.push(Section {
            label: None,
            rows: vec![action(
                fill("cn_page_leave", &[&name]),
                "leave",
                None,
                None,
                true,
            )],
        });
    }
    Page {
        id: "app".into(),
        title: name,
        description: syncs.unwrap_or_else(|| w("cn_page_desc").into()),
        sections,
    }
}

/// Draws the open app page.
pub fn draw_page(app: &App) {
    let Some(win) = app.w.upgrade() else { return };
    let page = {
        let pg = app.page.borrow();
        let Some(pg) = pg.as_ref() else { return };
        build(app, pg)
    };
    win.set_settings_title(page.title.clone().into());
    win.set_settings_header(page.title.clone().into());
    win.set_settings_line(page.description.clone().into());
    win.set_settings_sections(crate::settings_sections(&page));
    if let Some(pg) = app.page.borrow_mut().as_mut() {
        pg.page = Some(page);
    }
}

fn row_at(app: &App, s: usize, r: usize) -> Option<Row> {
    let pg = app.page.borrow();
    pg.as_ref()?
        .page
        .as_ref()?
        .sections
        .get(s)?
        .rows
        .get(r)
        .cloned()
}

fn page_name(app: &App) -> String {
    app.page
        .borrow()
        .as_ref()
        .map(|pg| name_of(app, pg))
        .unwrap_or_default()
}

/// A dialog with the app's name and what went wrong (the Kotlin `Ui.problem`).
pub fn problem(app: &App, title: &str, words: &str) {
    crate::dialog::problem(app, title, words);
}

/// A row on the page was tapped.
pub fn page_tapped(app: &Rc<App>, s: usize, r: usize) {
    let Some(Row::Action { id, .. }) = row_at(app, s, r) else {
        return;
    };
    let name = page_name(app);
    match id {
        "sync" => run(app, family::SYNC, fill("cn_page_sync_done", &[&name])),
        "resync" => {
            let started = fill("cn_page_resync_done", &[&name]);
            crate::dialog::ask(
                app,
                fill("cn_page_resync_title", &[&name]),
                w("cn_page_resync_info").into(),
                w("cn_page_resync").into(),
                false,
                move |app| run(app, family::RESYNC, started),
                |_| {},
            );
        }
        "join" => join(app),
        "open" => {
            if let Some(p) = app.page.borrow().as_ref().and_then(|pg| pg.pkg.clone()) {
                app.sys.open_app(&p);
            }
        }
        "leave" => crate::dialog::ask(
            app,
            fill("cn_page_leave", &[&name]),
            fill("cn_page_leave_sure", &[&name]),
            w("cn_page_leave_yes").into(),
            true,
            leave,
            |_| {},
        ),
        "" => {}
        // the server's pages for this app
        id => crate::admin::open(app, id.to_string()),
    }
}

/// The household's switch on the page.
pub fn page_toggled(app: &Rc<App>, s: usize, r: usize, want: bool) {
    let Some(Row::Toggle { key: "app_on", .. }) = row_at(app, s, r) else {
        return;
    };
    if want {
        set_on(app, true);
        return;
    }
    crate::dialog::ask(
        app,
        fill("cn_app_off_title", &[&page_name(app)]),
        w("cn_app_off_sure").into(),
        w("cn_app_off").into(),
        true,
        |app| set_on(app, false),
        // cancelled: the switch goes back
        |app| draw_page(app),
    );
}

fn set_on(app: &Rc<App>, want: bool) {
    let Some(p) = app.phone.clone() else { return };
    let Some(key) = app.page.borrow().as_ref().map(|pg| pg.key.clone()) else {
        return;
    };
    std::thread::spawn(move || {
        let r = connect_api::Api::new(&p.client).web(
            "PUT",
            &format!("apps/{key}"),
            Some(&json!({ "on": want })),
        );
        later(move |app| {
            if let Err(e) = r {
                problem(app, &page_name(app), &e.text);
            }
            load_server(app);
        });
    });
}

/// Sync now or Resync, through the app's door; it runs on in the app, this says it started (or why it didn't).
fn run(app: &Rc<App>, method: &'static str, started: String) {
    let Some(pkg) = app.page.borrow().as_ref().and_then(|pg| pg.pkg.clone()) else {
        return;
    };
    if let Some(pg) = app.page.borrow_mut().as_mut() {
        pg.busy = Some(method);
    }
    draw_page(app);
    let sys = app.sys.clone();
    std::thread::spawn(move || {
        let problem_words = sys.sync_through(&pkg, method);
        later(move |app| {
            if let Some(pg) = app.page.borrow_mut().as_mut() {
                pg.busy = None;
            }
            match problem_words {
                None => {
                    if let Some(win) = app.w.upgrade() {
                        win.set_message(started.into());
                    }
                }
                Some(p) => problem(app, &page_name(app), &p),
            }
            load_page(app);
        });
    });
}

/// Joins this one app: a code from the server, handed to the app (Restock through its door, the rest by its join
/// screen).
fn join(app: &Rc<App>) {
    let Some(p) = app.phone.clone() else { return };
    let Some(pkg) = app.page.borrow().as_ref().and_then(|pg| pg.pkg.clone()) else {
        return;
    };
    let device = app.sys.device_name();
    let interval = crate::home::sync_minutes(app);
    let sys = app.sys.clone();
    std::thread::spawn(move || {
        let id = family::app_id(&pkg).to_string();
        let r = p.client.join_codes(&[id.as_str()]);
        let link = match &r {
            Ok(codes) => codes.iter().find(|(a, _)| *a == id).map(|(_, l)| l.clone()),
            Err(_) => None,
        };
        let Some(link) = link else {
            let words = r
                .err()
                .map(|e| connect_api::problem(&e).text)
                .unwrap_or_else(|| w("cn_err_unknown").into());
            later(move |app| problem(app, &page_name(app), &words));
            return;
        };
        if id == family::RESTOCK {
            let no = sys.join_door(&pkg, &link, &device, interval);
            later(move |app| {
                match no {
                    None => {
                        if let Some(win) = app.w.upgrade() {
                            win.set_message(w("cn_app_joined").into());
                        }
                    }
                    Some(p) => problem(app, &page_name(app), &p),
                }
                load_page(app);
            });
        } else {
            let pkg2 = pkg.clone();
            later(move |app| {
                app.sys.join_once(
                    &pkg2,
                    &link,
                    &device,
                    Box::new(move |answer| {
                        later(move |app| {
                            if answer.is_none() {
                                problem(app, &page_name(app), w("cn_app_old"));
                            }
                            load_page(app);
                        });
                    }),
                );
            });
        }
    });
}

/// This app leaves Plenty Connect; what it has stays on the phone, and what it sent stays on the server.
fn leave(app: &Rc<App>) {
    let Some(pkg) = app.page.borrow().as_ref().and_then(|pg| pg.pkg.clone()) else {
        return;
    };
    let sys = app.sys.clone();
    std::thread::spawn(move || {
        let ok = sys.leave_app(&pkg);
        later(move |app| {
            let name = page_name(app);
            if ok {
                if let Some(win) = app.w.upgrade() {
                    win.set_message(fill("cn_page_left", &[&name]).into());
                }
            } else {
                problem(app, &name, w("cn_app_old"));
            }
            load_page(app);
        });
    });
}

/// Back from the page: the main screen, checked again (the Kotlin `onResume`).
pub fn close(app: &Rc<App>) {
    *app.page.borrow_mut() = None;
    if let Some(win) = app.w.upgrade() {
        win.set_screen(0);
    }
    crate::home::check(app);
}

/// "Search apps" on the Apps tab.
pub fn searched(app: &App, text: &str) {
    app.apps.borrow_mut().query = text.to_string();
    draw(app);
}

/// The Apps tab's ⓘ: what the tab is for.
pub fn info(app: &App) {
    crate::dialog::problem(app, w("cn_tab_apps"), w("cn_apps_tab_info"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn talk_keeps_phone_messages_and_contacts() {
        assert_eq!(key_of("org.plentysoftware.phone.debug"), "talk");
        assert_eq!(key_of("org.plentysoftware.notes"), "notes");
        assert_eq!(cap("notes and lists"), "Notes and lists");
    }
}
