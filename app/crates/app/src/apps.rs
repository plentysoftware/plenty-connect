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

/// The household's apps that sync, from Plenty Core's one family list (`family.toml`, plan A1: never a list typed
/// here): each server key once, with its name (Phone, Messages and Contacts are Talk's).
pub fn family_apps() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for a in family::FAMILY.iter().filter(|a| a.syncs) {
        let key = key_of(a.package);
        if !out.iter().any(|(k, _)| *k == key) {
            out.push((key, a.short.to_string()));
        }
    }
    out
}

/// The package Plenty Core's family list gives the server's app `key` (Talk's own for `talk`).
pub fn package_of(key: &str) -> Option<&'static str> {
    family::FAMILY
        .iter()
        .find(|a| a.syncs && key_of(a.package) == key)
        .map(|a| a.package)
}

/// The app called `key` as it is on this phone: its release package, or its debug one (0.36.7). Core lists only the
/// Plenty apps of this build's kind (debug apps for a debug build), so a debug Connect finds debug apps.
pub fn installed_package(installed: &[(String, Option<String>)], key: &str) -> Option<String> {
    let pkg = package_of(key)?;
    installed
        .iter()
        .map(|(p, _)| p)
        .find(|p| family::app_id(p) == pkg)
        .cloned()
}

/// What an app page's main button does (plan A3), in this order: the admin has the app off, Turn on; installed and
/// not joined, Join; installed and joined, Open (Sync now and Resync stay beside it); not on this phone, Install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Main {
    /// Turn the app on for the household (admins).
    TurnOn,
    /// Join this app on this phone.
    Join,
    /// Open it.
    Open,
    /// Install it (the phone's F-Droid app, or its page on plentysoftware.org).
    Install,
}

/// The main button for an app that's `on` for the household, `installed` here and `joined` here.
pub fn main_button(on: bool, installed: bool, joined: bool) -> Main {
    if !on {
        Main::TurnOn
    } else if installed && !joined {
        Main::Join
    } else if installed {
        Main::Open
    } else {
        Main::Install
    }
}

/// Whether the app with the server key `key` is joined on this phone: the server's own list for this phone (hello's
/// `you.apps`) first, then the app's own door.
pub fn joined_here(hello: Option<&Value>, key: &str, door: Option<&Status>) -> bool {
    let by_server = hello
        .and_then(|h| h.pointer("/you/apps"))
        .and_then(Value::as_array)
        .is_some_and(|a| {
            a.iter()
                .filter_map(|x| x.get("app").and_then(Value::as_str))
                .any(|app| key_of(app) == key)
        });
    by_server || door.is_some_and(|s| s.joined)
}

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

/// The server's logo for the app `key` (the web page's), drawn.
pub(crate) fn web_icon_image(key: &str) -> Option<slint::Image> {
    web_icon(key).and_then(|b| slint::Image::load_from_svg_data(b).ok())
}

/// An app's icon: its own on this phone, else the web page's.
pub(crate) fn icon_for(app: &App, key: &str, pkg: Option<&String>) -> Option<slint::Image> {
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
    /// The server couldn't be reached when the page asked (0.36.2): it says so, with Try again, and nothing on it
    /// stays on "Loading…".
    unreached: bool,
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
    // each app: its key, its name, its state line (admins, from the server's list) and whether it's on
    let rows: Vec<(String, String, Option<String>, bool)> = match (&tab.server, admin) {
        (Some(list), true) => list
            .iter()
            .map(|a| {
                let s = |k: &str| a.get(k).and_then(Value::as_str).map(str::to_string);
                let on = a.get("on").and_then(Value::as_bool).unwrap_or(true);
                (
                    s("key").unwrap_or_default(),
                    s("name").unwrap_or_default(),
                    Some(state_line(a, on)),
                    on,
                )
            })
            .collect(),
        _ => family_apps()
            .into_iter()
            .map(|(k, n)| {
                // hello's apps missing counts as on
                let on = hello_on
                    .as_ref()
                    .is_none_or(|o| o.get(&k).and_then(Value::as_bool).unwrap_or(false));
                (k, n, None, on)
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
    // "9 of 24 apps on" over the chips All · On · Off (the redesign's page 42)
    win.set_apps_count_line(
        fill(
            "rd_apps_of",
            &[&on_rows.len().to_string(), &total.to_string()],
        )
        .into(),
    );
    win.set_w_chip_all(w("rd_chip_all").into());
    win.set_w_chip_on(w("rd_chip_on").into());
    win.set_w_chip_off(w("rd_chip_off").into());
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

/// An app's state on the Apps tab (0.36.4, A21): "On · 6 people", "On · nobody uses it yet", "Off · nobody has used
/// it", or who used it while it was off.
fn state_line(a: &Value, on: bool) -> String {
    let mut people: Vec<&str> = a
        .get("devices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|d| d.get("person").and_then(Value::as_str))
        .collect();
    people.sort_unstable();
    people.dedup();
    let wanted = a
        .pointer("/wanted/name")
        .and_then(Value::as_str)
        .filter(|x| !x.is_empty());
    match (on, people.len(), wanted) {
        (true, 0, _) => w("rd_app_on_nobody").to_string(),
        (true, n, _) => crate::words::plural("rd_app_on_people", n, &[]),
        (false, _, Some(who)) => fill("rd_app_off_wanted", &[who]),
        (false, _, None) => w("rd_app_off_nobody").to_string(),
    }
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
            let Ok(m) = r else {
                // an open page says the server couldn't be reached (and keeps what it showed before)
                let open = if let Some(pg) = app.page.borrow_mut().as_mut() {
                    pg.unreached = true;
                    true
                } else {
                    false
                };
                if open {
                    draw_page(app);
                }
                return;
            };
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
        unreached: false,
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
    std::thread::spawn(move || {
        let st = pkg.as_deref().and_then(|pk| sys.status(pk));
        let h = p.client.hello().ok();
        let unreached = h.is_none();
        later(move |app| {
            if let Some(pg) = app.page.borrow_mut().as_mut() {
                pg.status = st;
                pg.asked = true;
                pg.unreached = unreached;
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
            family_apps()
                .into_iter()
                .find(|(k, _)| *k == pg.key)
                .map(|(_, n)| n)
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
    let joined = joined_here(app.home.borrow().hello.as_ref(), &pg.key, st.as_ref());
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
    win.set_ap_keeps_label(w("rd_keeps_label").into());
    win.set_ap_keeps(
        keeps
            .map_or_else(|| w("cn_page_desc").to_string(), |k| cap(&k))
            .into(),
    );
    win.set_ap_on(on);
    win.set_ap_on_label(w("rd_on_household").into());
    win.set_ap_on_line(w("rd_on_first_use").into());
    // the header card's line (the redesign's page 42): "On · 6 people · synced just now"
    let mut header = match &pg.server {
        Some(s) => vec![state_line(s, on)],
        None => vec![w(if on { "cn_app_on" } else { "cn_app_off_short" }).to_string()],
    };
    if let Some(at) = pg
        .server
        .as_ref()
        .and_then(|s| s.get("synced"))
        .and_then(Value::as_i64)
        .filter(|at| *at > 0)
    {
        header.push(fill(
            "rd_synced_ago",
            &[&plenty_ui::settings::ago(at, now()).to_lowercase()],
        ));
    }
    win.set_ap_header(header.join(" · ").into());
    let can = |m: &str| st.as_ref().is_some_and(|s| s.can.iter().any(|c| c == m));
    let busy = |m: &str| pg.busy == Some(m);
    let button = main_button(on, installed, joined);
    let both = button == Main::Open && (can(family::SYNC) || can(family::RESYNC));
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
    let (main, main_id) = match button {
        Main::TurnOn => (fill("rd_turn_on", &[&name]), "turn_on"),
        Main::Join => (fill("cn_page_join", &[&name]), "join"),
        Main::Open => (fill("rd_open", &[&name]), "open"),
        Main::Install => (fill("rd_install", &[&name]), "install"),
    };
    win.set_ap_main(main.into());
    win.set_ap_main_id(main_id.into());
    // the header card's shortcuts (the redesign's page 42): Sync now first for an app joined here, otherwise the one
    // main button (Turn on, Join, Open or Install), then Download and Who uses it; Open and Resync sit on This
    // phone's card; short words, as the card already names the app
    let mut shortcuts = Vec::new();
    if both {
        let sync = if busy(family::SYNC) {
            w("cn_page_syncing")
        } else {
            w("cn_page_sync")
        };
        shortcuts.push((sync.to_string(), "sync", "sync"));
    } else {
        let (word, icon) = match button {
            Main::TurnOn => (w("rd_sc_turn_on"), "check"),
            Main::Join => (w("rd_join"), "link"),
            Main::Open => (w("rd_sc_open"), "open-elsewhere"),
            Main::Install => (w("rd_sc_install"), "download"),
        };
        shortcuts.push((word.to_string(), icon, main_id));
    }
    // the server's pages: admins only
    if app.home.borrow().admin() {
        shortcuts.push((w("rd_sc_download").to_string(), "download", "download"));
        shortcuts.push((w("rd_sc_who").to_string(), "people", "phones"));
    }
    win.set_ap_open(if both {
        fill("rd_open", &[&name]).into()
    } else {
        SharedString::new()
    });
    win.set_ap_shortcut_ids(ModelRc::new(VecModel::from(
        shortcuts
            .iter()
            .map(|(_, _, id)| SharedString::from(*id))
            .collect::<Vec<_>>(),
    )));
    win.set_ap_shortcuts(ModelRc::new(VecModel::from(
        shortcuts
            .into_iter()
            .map(|(label, icon, _)| crate::HeaderShortcut {
                icon: crate::icon(icon),
                label: label.into(),
            })
            .collect::<Vec<_>>(),
    )));
    // This phone and the phones using it
    win.set_ap_this_phone_label(w("rd_this_phone").into());
    win.set_ap_this_phone(
        if !installed {
            fill("cn_page_not_here", &[&name])
        } else {
            match &st {
                _ if !pg.asked => w("cn_loading").into(),
                None => w("cn_page_old").into(),
                Some(s) if joined && s.last_sync > 0 => fill(
                    "cn_app_synced_when",
                    &[&plenty_ui::settings::ago(s.last_sync, now())],
                ),
                Some(_) if joined => w("cn_app_already").into(),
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
    // the server out of reach: said, with Try again
    let unreached = pg.unreached.then_some(w("cn_page_unreached"));
    win.set_ap_unreached(unreached.unwrap_or_default().into());
    win.set_ap_unreached_line(w("cn_page_unreached_line").into());
    win.set_ap_try_again(w("cn_page_try_again").into());
    win.set_ap_phones(phones.to_string().into());
    // turning it on and off: a switch, once the server says whether it's on (it asks before turning it off)
    win.set_ap_can_switch(pg.server.is_some());
    // delete its data (A22): only once the server has said which kinds of things are the app's
    let colls = app_colls(pg);
    let (del, del_line) = crate::admin::appdata::row_words(&name);
    win.set_ap_delete(if colls.is_empty() {
        SharedString::new()
    } else {
        del.into()
    });
    win.set_ap_delete_line(del_line.into());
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
}

/// The kinds of things the app keeps on the server (its collections, from the server's list).
fn app_colls(pg: &AppPage) -> Vec<String> {
    pg.server
        .as_ref()
        .and_then(|s| s.get("colls"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|c| c.as_str().map(str::to_string))
        .collect()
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
        "open" => {
            if let Some(p) = app.page.borrow().as_ref().and_then(|pg| pg.pkg.clone()) {
                app.sys.open_app(&p);
            }
        }
        // the app's own listing in the phone's F-Droid app, or its page on plentysoftware.org (decision 7)
        "install" => {
            if let Some(p) = package_of(&key) {
                app.sys.install(p);
            }
        }
        "turn_on" => set_on(app, true),
        // the switch: asks first, and a No puts the switch back as it was
        "turn_off" => crate::dialog::ask(
            app,
            fill("cn_app_off_title", &[&name]),
            w("cn_app_off_sure").into(),
            w("cn_app_off").into(),
            true,
            |app| set_on(app, false),
            |app| draw_page(app),
        ),
        "delete" => {
            let colls = app
                .page
                .borrow()
                .as_ref()
                .map(app_colls)
                .unwrap_or_default();
            crate::admin::appdata::start(app, name, colls);
        }
        "phones" => crate::admin::open(app, format!("{}{key}", crate::admin::APP_PHONES)),
        // the server couldn't be reached: ask again
        "retry" => {
            if let Some(pg) = app.page.borrow_mut().as_mut() {
                pg.unreached = false;
                pg.asked = false;
            }
            draw_page(app);
            load_page(app);
        }
        "download" => crate::admin::open(app, crate::admin::DOWNLOAD.to_string()),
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
    fn a_page_never_stays_loading_once_the_server_couldnt_be_reached() {
        assert!(!w("cn_page_unreached").is_empty() && !w("cn_page_try_again").is_empty());
    }

    #[test]
    fn an_apps_line_says_who_uses_it() {
        let six = serde_json::json!({ "devices": [
            { "person": "Alex" }, { "person": "Alex" }, { "person": "Sam" }
        ] });
        assert_eq!(state_line(&six, true), "On · 2 people");
        assert_eq!(
            state_line(&serde_json::json!({}), true),
            "On · nobody uses it yet"
        );
        assert_eq!(
            state_line(&serde_json::json!({}), false),
            "Off · nobody has used it"
        );
        let wanted = serde_json::json!({ "wanted": { "name": "Mia", "at": 1 } });
        assert_eq!(
            state_line(&wanted, false),
            "Off · Mia used it on their phone"
        );
    }

    #[test]
    fn the_main_button_follows_one_rule() {
        // the admin has it off: Turn on, whatever the phone has
        assert_eq!(main_button(false, true, true), Main::TurnOn);
        assert_eq!(main_button(false, false, false), Main::TurnOn);
        // Notes installed, not joined: Join
        assert_eq!(main_button(true, true, false), Main::Join);
        // Declan's Bookmarks: installed and joined is Open, never Install
        assert_eq!(main_button(true, true, true), Main::Open);
        // Health not on this phone: Install
        assert_eq!(main_button(true, false, false), Main::Install);
        assert_eq!(main_button(true, false, true), Main::Install);
    }

    #[test]
    fn joined_comes_from_the_server_first_then_the_door() {
        let hello = json!({ "you": { "apps": [{ "app": "org.plentysoftware.bookmarks" }, { "app": "talk" }] } });
        // the server says Bookmarks is joined here, though its door said nothing (too slow, or an older app)
        assert!(joined_here(Some(&hello), "bookmarks", None));
        assert!(joined_here(Some(&hello), "talk", None));
        // the door alone
        let st = Status {
            joined: true,
            ..Status::default()
        };
        assert!(joined_here(None, "notes", Some(&st)));
        assert!(!joined_here(Some(&hello), "notes", None));
        assert!(!joined_here(
            Some(&hello),
            "notes",
            Some(&Status::default())
        ));
    }

    #[test]
    fn the_apps_come_from_cores_family_list() {
        let apps = family_apps();
        let keys: Vec<&str> = apps.iter().map(|(k, _)| k.as_str()).collect();
        for k in ["notes", "talk", "bookmarks", "restock", "health", "find"] {
            assert!(keys.contains(&k), "{k} missing from {keys:?}");
        }
        // Phone, Messages and Contacts are Talk's: one row
        assert_eq!(keys.iter().filter(|k| **k == "talk").count(), 1);
        assert!(!keys.contains(&"phone") && !keys.contains(&"connect"));
        assert_eq!(
            package_of("bookmarks"),
            Some("org.plentysoftware.bookmarks")
        );
        assert_eq!(package_of("talk"), Some("org.plentysoftware.talk"));
    }

    #[test]
    fn talk_keeps_phone_messages_and_contacts() {
        assert_eq!(key_of("org.plentysoftware.phone.debug"), "talk");
        // 0.36.7: an app is found on the phone by its release or its debug package
        let here = |p: &str| vec![(p.to_string(), None::<String>)];
        assert_eq!(
            installed_package(&here("org.plentysoftware.notes.debug"), "notes").as_deref(),
            Some("org.plentysoftware.notes.debug")
        );
        assert_eq!(
            installed_package(&here("org.plentysoftware.notes"), "notes").as_deref(),
            Some("org.plentysoftware.notes")
        );
        assert_eq!(
            installed_package(&here("org.plentysoftware.todo"), "notes"),
            None
        );
        assert_eq!(key_of("org.plentysoftware.notes"), "notes");
        assert_eq!(cap("notes and lists"), "Notes and lists");
    }
}
