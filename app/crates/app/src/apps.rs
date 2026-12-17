//! The Apps tab and one app's page (the Kotlin `MainActivity.drawApps` and `AppPageActivity`, in the same words and
//! order). The page is a Settings-style page: rows for how the app is doing on this phone, what you can do from
//! here, and for admins the household's switch, its phones and its settings on the server.

use std::rc::Rc;

use plenty_sync::family::{self, Status};
use plenty_ui::settings::{Page, Row};
use serde_json::{json, Value};
use slint::{ModelRc, SharedString, VecModel};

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
    ("refuel", "Refuel"),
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
    ("littlejoey", "Little Joey"),
    ("bookmarks", "Bookmarks"),
    ("codescanner", "Code Scanner"),
    ("news", "News"),
    ("health", "Health"),
    ("find", "Find"),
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
        "refuel" => vec![("cn_refuel_prices", "refuel")],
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
        "bookmarks" => include_bytes!("../../../../public/icons/bookmarks.svg"),
        "budget" => include_bytes!("../../../../public/icons/budget.svg"),
        "calendar" => include_bytes!("../../../../public/icons/calendar.svg"),
        "clock" => include_bytes!("../../../../public/icons/clock.svg"),
        "codescanner" => include_bytes!("../../../../public/icons/codescanner.svg"),
        "files" => include_bytes!("../../../../public/icons/files.svg"),
        "find" => include_bytes!("../../../../public/icons/find.svg"),
        "gallery" => include_bytes!("../../../../public/icons/gallery.svg"),
        "health" => include_bytes!("../../../../public/icons/health.svg"),
        "littlejoey" => include_bytes!("../../../../public/icons/littlejoey.svg"),
        "mail" => include_bytes!("../../../../public/icons/mail.svg"),
        "maps" => include_bytes!("../../../../public/icons/maps.svg"),
        "music" => include_bytes!("../../../../public/icons/music.svg"),
        "news" => include_bytes!("../../../../public/icons/news.svg"),
        "notes" => include_bytes!("../../../../public/icons/notes.svg"),
        "plants" => include_bytes!("../../../../public/icons/plants.svg"),
        "pricetracker" => include_bytes!("../../../../public/icons/pricetracker.svg"),
        "recipes" => include_bytes!("../../../../public/icons/recipes.svg"),
        "refuel" => include_bytes!("../../../../public/icons/refuel.svg"),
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
    /// How many of the household's things it has (Calendar, Notes, To Do, Talk's family contacts).
    shared: Option<usize>,
}

/// The household collection an app makes things in, its "New" words and the admin page for them.
fn household(key: &str) -> Option<(&'static str, &'static str, &'static str)> {
    match key {
        "calendar" => Some(("calendars", "rd_new_calendar", "rd_house_calendars")),
        "notes" => Some(("notes", "rd_new_note", "rd_house_notes")),
        "todo" => Some(("todo", "rd_new_list", "rd_house_lists")),
        "talk" => Some(("contacts", "rd_new_contact", "rd_house_contacts")),
        _ => None,
    }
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
        shared: None,
    });
    draw_page(app);
    if let Some(win) = app.w.upgrade() {
        win.set_screen(4);
    }
    load_page(app);
}

/// The door status and hello again, then the server's list for admins (the Kotlin `load`, each time it comes back).
fn load_page(app: &Rc<App>) {
    let Some(p) = app.phone.clone() else { return };
    let pkg = app.page.borrow().as_ref().and_then(|pg| pg.pkg.clone());
    let sys = app.sys.clone();
    let coll = app
        .page
        .borrow()
        .as_ref()
        .and_then(|pg| household(&pg.key))
        .map(|(c, _, _)| c);
    std::thread::spawn(move || {
        let st = pkg.as_deref().and_then(|pk| sys.status(pk));
        let h = p.client.hello().ok();
        // the household's own things, counted (never anyone's private ones)
        let shared = coll.and_then(|c| {
            p.client
                .call("GET", &format!("/api/v1/web/list/{c}"), None)
                .ok()
                .map(|l| {
                    l.get("items").and_then(Value::as_array).map_or(0, |items| {
                        items
                            .iter()
                            .filter(|x| {
                                x.get("household").and_then(Value::as_bool) == Some(true)
                                    && (c != "todo"
                                        || x.get("kind").and_then(Value::as_str) == Some("list"))
                                    && x.get("kind").and_then(Value::as_str) != Some("link")
                            })
                            .count()
                    })
                })
        });
        later(move |app| {
            if let Some(pg) = app.page.borrow_mut().as_mut() {
                pg.status = st;
                pg.asked = true;
                pg.shared = shared;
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

/// Draws the open app page (the redesign: its own screen).
pub fn draw_page(app: &App) {
    let Some(win) = app.w.upgrade() else { return };
    let pg = app.page.borrow();
    let Some(pg) = pg.as_ref() else { return };
    let name = name_of(app, pg);
    let st = pg.status.clone();
    let joined = st.as_ref().is_some_and(|s| s.joined);
    let hello_on = app
        .home
        .borrow()
        .hello
        .as_ref()
        .and_then(|h| h.get("apps"))
        .and_then(|a| a.get(&pg.key))
        .and_then(Value::as_bool);
    let on = pg
        .server
        .as_ref()
        .and_then(|s| s.get("on"))
        .and_then(Value::as_bool)
        .or(hello_on)
        .unwrap_or(true);
    let installed = pg.pkg.is_some();
    let keeps = pg
        .server
        .as_ref()
        .and_then(|s| s.get("syncs"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| {
            pg.pkg.as_deref().map(|p| {
                let w = plenty_ui::join::what_it_syncs(p);
                let mut c = w.chars();
                c.next()
                    .map(|f| f.to_lowercase().collect::<String>() + c.as_str())
                    .unwrap_or_default()
            })
        });
    let icon = icon_for(app, &pg.key, pg.pkg.as_ref());
    win.set_ap_title(name.as_str().into());
    win.set_ap_has_icon(icon.is_some());
    win.set_ap_icon(icon.unwrap_or_default());
    win.set_ap_keeps(
        keeps
            .map_or_else(
                || w("cn_page_desc").to_string(),
                |k| fill("rd_keeps", &[&k]),
            )
            .into(),
    );
    win.set_ap_on(on);
    let can = |m: &str| st.as_ref().is_some_and(|s| s.can.iter().any(|c| c == m));
    let busy = |m: &str| pg.busy == Some(m);
    let both = on && installed && joined && (can(family::SYNC) || can(family::RESYNC));
    win.set_ap_two(both);
    win.set_ap_sync(
        if busy(family::SYNC) {
            w("cn_page_syncing")
        } else {
            w("cn_page_sync")
        }
        .into(),
    );
    win.set_ap_resync(
        if busy(family::RESYNC) {
            w("cn_page_syncing")
        } else {
            w("cn_page_resync")
        }
        .into(),
    );
    let (main, main_id) = if !on {
        (fill("rd_turn_on", &[&name]), "turn_on")
    } else if both {
        (String::new(), "")
    } else if installed && !joined && pg.asked {
        (fill("cn_page_join", &[&name]), "join")
    } else if !installed {
        (fill("rd_install", &[&name]), "install")
    } else {
        (String::new(), "")
    };
    win.set_ap_main(main.into());
    win.set_ap_main_id(main_id.into());
    // This phone and the phones using it
    win.set_ap_this_phone_label(w("rd_this_phone").into());
    win.set_ap_this_phone(
        if !installed {
            fill("cn_page_not_here", &[&name])
        } else {
            match &st {
                _ if !pg.asked => w("cn_loading").into(),
                None => w("cn_page_old").into(),
                Some(s) if s.joined && s.last_sync > 0 => fill(
                    "cn_app_synced_when",
                    &[&plenty_ui::settings::ago(s.last_sync, now())],
                ),
                Some(s) if s.joined => w("cn_app_already").into(),
                Some(_) => w("cn_app_waiting").into(),
            }
        }
        .into(),
    );
    let phones = pg
        .server
        .as_ref()
        .and_then(|s| s.get("devices"))
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    win.set_ap_phones_label(w("rd_phones_using").into());
    win.set_ap_phones(phones.to_string().into());
    // Shared with the household
    match (household(&pg.key), pg.shared) {
        (Some((_, new, what)), shared) => {
            win.set_ap_shared_label(w("rd_shared_household").into());
            win.set_ap_shared_what(w(what).into());
            win.set_ap_shared(
                shared
                    .map_or_else(|| w("cn_loading").to_string(), |n| n.to_string())
                    .into(),
            );
            win.set_ap_new(w(new).into());
        }
        (None, _) => {
            win.set_ap_shared_label(SharedString::new());
            win.set_ap_new(SharedString::new());
        }
    }
    // its own server pages
    let pages: Vec<crate::MainRow> = admin_pages(&pg.key)
        .into_iter()
        .map(|(t, id)| crate::MainRow {
            icon: crate::icon("server"),
            title: w(t).into(),
            line: SharedString::new(),
            opens: true,
            id: id.into(),
            initial: SharedString::new(),
            value: SharedString::new(),
        })
        .collect();
    win.set_ap_pages(ModelRc::new(VecModel::from(pages)));
    win.set_ap_pages_label(w("cn_page_admin").into());
    // Your data
    win.set_ap_data_label(w("rd_your_data").into());
    win.set_ap_download(fill("rd_download_app", &[&name]).into());
    win.set_ap_put_back(w("rd_put_back_things").into());
    win.set_ap_menu(ModelRc::new(VecModel::from(if on {
        vec![crate::MenuItem {
            title: fill("rd_turn_off", &[&name]).into(),
            line: SharedString::new(),
            ticked: false,
            danger: true,
        }]
    } else {
        Vec::new()
    })));
}

/// The app page's buttons and rows.
pub fn ap_act(app: &Rc<App>, id: &str) {
    let name = page_name(app);
    let key = app
        .page
        .borrow()
        .as_ref()
        .map(|pg| pg.key.clone())
        .unwrap_or_default();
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
        "install" => app.sys.open_link("https://apps.plentysoftware.org/"),
        "turn_on" => set_on(app, true),
        "turn_off" => crate::dialog::ask(
            app,
            fill("cn_app_off_title", &[&name]),
            w("cn_app_off_sure").into(),
            w("cn_app_off").into(),
            true,
            |app| set_on(app, false),
            |_| {},
        ),
        "phones" => crate::admin::open(app, format!("{}{key}", crate::admin::APP_PHONES)),
        "new" => {
            if let Some((coll, _, _)) = household(&key) {
                crate::admin::house_new_from(app, coll.to_string());
            }
        }
        "download" => crate::admin::open(app, crate::admin::DOWNLOAD.to_string()),
        "put_back" => crate::admin::open(app, crate::admin::DELETED.to_string()),
        page => crate::admin::open(app, page.to_string()),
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
    // back to the tab the page was opened from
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
