//! Running the server, for admins (the Kotlin `AdminActivity`): a stack of Settings-style pages over the main screen
//! (or over an app's page), each drawn from the server's answers. Every answer is kept until a page comes back to
//! the front, then fetched again; waiting says "Loading…" and a failed load says what went wrong. A change that
//! fails outside a form is said in a dialog titled "Run the server". Also the People and Server tabs.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use plenty_sync::privacy::Role;
use plenty_ui::settings::{Page, Row, Section};
use serde_json::{json, Value};
use slint::{Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};

use crate::dialog::{self, Field};
use crate::words::{fill, plural, w};
use crate::{later, App, MainRow};

/// The rest of Plenty Connect (0.36.2): invite links, guests, the old devices tidy-up, history on the server.
pub mod appdata;
pub mod care;
pub mod health;
pub mod okask;
/// Plenty Refuel's pages (prices and chargers the server fetches with the admin's keys).
mod refuel;
mod rest;
pub mod setup;
pub mod welcome;

/// The server's overview (people, devices, who you are).
pub const OVERVIEW: &str = "/api/v1/web/overview";
/// Everyone, with their devices and what's theirs.
pub const USERS: &str = "/api/v1/web/users";

// page ids (the Kotlin ones)
pub const PEOPLE: &str = "people";
pub const PERSON: &str = "person:";
/// A person's devices (0.36.4, A12; the redesign's page 36): each one, then Add a device.
pub const PERSON_DEVICES: &str = "pdevices:";
pub const BIN: &str = "bin";
pub const BIN_PERSON: &str = "bin_person:";
pub const PHONES: &str = "phones";
pub const PHONE: &str = "phone:";
pub const APP_PHONES: &str = "appphones:";
pub const SERVER_SETTINGS: &str = "server_settings";
pub const SESSIONS: &str = "sessions";
pub const ADDRESSES: &str = "addresses";
pub const BACKUPS: &str = "backups";
pub const DELETED: &str = "deleted";
pub const DOWNLOAD: &str = "download";
pub const HA: &str = "ha";
pub const PARCELS: &str = "parcels";
pub const PLANTS: &str = "plants";
pub const WARRANTIES: &str = "warranties";
pub const MAPS: &str = "maps";
pub const MUSIC: &str = "music";
pub const RESTOCK: &str = "restock";
pub const RESTOCK_PHONE: &str = "restockphone:";
pub const HOUSE: &str = "house:";
pub const ITEM: &str = "item:";
pub const PUBLIC: &str = "public:";

const RESTOCK_PATH: &str = "/api/v1/web/restock/api/phones";
pub const FEED: &str = "feed:";
pub const MINE_DELETED: &str = "mine:deleted";
pub const MINE_DOWNLOAD: &str = "mine:download";
const MINE_DELETED_PATH: &str = "/api/v1/mine/deleted";
/// The deletes the server holds for your answer (0.36.0, the brake on mass deletes).
pub(crate) const MINE_HELD_PATH: &str = "/api/v1/mine/deletes/held";
pub const LINKS: &str = "links";
pub const LINK: &str = "link:";
const LINKS_PATH: &str = "/api/v1/web/links";
const LINKS_LIST: &str = "/api/v1/web/list/calendars";
/// "Keep as it is" in a public link's Works until choice.
const KEEP_UNTIL: i64 = -1;

const MUSIC_PATH: &str = "/api/v1/web/music";

const PARCELS_PATH: &str = "/api/v1/web/parcels";
const PLANTS_PATH: &str = "/api/v1/web/plants";
const WARRANTY_PATH: &str = "/api/v1/web/warranty-defaults";
const MAPS_PATH: &str = "/api/v1/web/maps";
const MB: i64 = 1024 * 1024;
const GB: i64 = 1024 * MB;
const MAX_REMINDERS: usize = 6;

const HA_PATH: &str = "/api/v1/web/ha";
const HA_ENTITIES: &str = "/api/v1/web/ha/entities";

const UPDATE_PATH: &str = "/api/v1/web/update";
const SESSIONS_PATH: &str = "/api/v1/web/sessions";
const BACKUPS_PATH: &str = "/api/v1/web/backups";
const DELETED_PATH: &str = "/api/v1/web/deleted";
// 0.36.0, the foundations: server health (K5), roles (F1) and what teens and children ask for (F6)
const HEALTH_PATH: &str = "/api/v1/web/health";
const ROLES_PATH: &str = "/api/v1/web/roles";
const REQUESTS_PATH: &str = "/api/v1/web/requests";
pub const REQUESTS: &str = "requests";

/// What the admin pages know.
#[derive(Default)]
pub struct Admin {
    /// The pages open, the top one shown (Plenty Core 0.34.7's Back rule: a page already open is gone back to, never
    /// stacked twice, and Back only ever goes up).
    pub stack: plenty_ui::pages::Stack,
    data: BTreeMap<String, Value>,
    loading: BTreeSet<String>,
    problems: BTreeMap<String, String>,
    shown: Option<Page>,
    /// The server is updating (Update server was pressed): the row says so until it's back.
    updating: bool,
    /// Whose data Download gets: a person's id, or None for everyone.
    download_who: Option<String>,
    /// When a new calendar share link stops working, in days (None: never), picked before making it.
    feed_days: Option<i64>,
    /// What's typed in "Search people".
    pub people_query: String,
    /// The share sheet open (who sees a calendar link), and the link it's for.
    sheet: Option<(plenty_ui::share::Sheet, String)>,
    /// A new guest being made, and who new invite links are for (0.36.2).
    guest_draft: rest::Draft,
    /// Until when the last "Disconnect old ones" can be undone (0.36.2).
    undo_until: Option<i64>,
    /// These pages were opened from Settings (the switching guide, other apps): Back from the last one goes back to
    /// Settings where it was (0.36.2).
    back_to_settings: bool,
    /// Recently deleted with several chosen (0.36.4, A25): each chosen thing as "collection\u{1f}id"; None when not
    /// selecting.
    deleted_sel: Option<BTreeSet<String>>,
    /// The I'm OK notices already opened (`imok:<when>`), so coming back to the app doesn't open one again (0.36.6).
    ok_places: BTreeSet<String>,
    /// Where the full-screen I'm OK was opened from (the screen to go back to).
    ok_from: Option<i32>,
    /// Where the switching guide was opened from, and the step open (0.36.6, Core's GuideScreen).
    guide_from: Option<i32>,
    guide_step: Option<usize>,
    /// Settings › Set-up, rerun (0.36.7, A14): the step showing, whether it's open, and whether Back from a page
    /// one of its choices opened comes back to it.
    rerun_at: usize,
    rerun_open: bool,
    back_to_rerun: bool,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn list<'a>(v: Option<&'a Value>, k: &str) -> Vec<&'a Value> {
    v.and_then(|v| v.get(k))
        .and_then(Value::as_array)
        .map(|a| a.iter().collect())
        .unwrap_or_default()
}

fn flag(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

/// "5 minutes ago", or "Never".
pub fn ago(ms: Option<i64>) -> String {
    match ms {
        Some(t) if t > 0 => plenty_ui::settings::ago(t, now()),
        _ => w("cn_never").into(),
    }
}

/// A medium date, "13 Dec 2026" (as Android's for Australian English), in the phone's time.
pub fn medium_date(ms: i64, offset: i64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = (ms + offset).div_euclid(86_400_000);
    // days to a civil date (Howard Hinnant's)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{d} {} {y}",
        MONTHS.get((m - 1) as usize).copied().unwrap_or("")
    )
}

/// An app's name, from its key (the Kotlin `appName`).
pub fn app_name(app: &str) -> String {
    // Restock's phones join with their package name ("org.plentysoftware.restock")
    let app = app.strip_prefix("org.plentysoftware.").unwrap_or(app);
    match app {
        "talk" => "Plenty Talk",
        "phone" => "Plenty Phone",
        "messages" => "Plenty Messages",
        "contacts" => "Plenty Contacts",
        "calendar" => "Plenty Calendar",
        "notes" => "Plenty Notes",
        "todo" => "Plenty To Do",
        "maps" => "Plenty Maps",
        "clock" => "Plenty Clock",
        "recorder" => "Plenty Voice Recorder",
        "wallet" => "Plenty Wallet",
        "recipes" => "Plenty Recipes",
        "warranty" => "Plenty Warranty",
        "gallery" => "Plenty Gallery",
        "plants" => "Plenty Plants",
        "music" => "Plenty Music",
        "files" => "Plenty Files",
        "weather" => "Plenty Weather",
        "mail" => "Plenty Mail",
        "connect" => "Plenty Connect",
        "budget" => "Plenty Budget",
        "pricetracker" => "Plenty Price Tracker",
        "littlejoey" => "Little Joey",
        "bookmarks" => "Plenty Bookmarks",
        "codescanner" => "Plenty Code Scanner",
        "news" => "Plenty News",
        "health" => "Plenty Health",
        "find" => "Plenty Find",
        "refuel" => "Plenty Refuel",
        "restock" => "Restock",
        other => return other.to_string(),
    }
    .into()
}

/// An app's name without "Plenty" ("Talk", "To Do"), for lists of the apps on a phone.
pub fn short_name(app: &str) -> String {
    let name = app_name(app);
    name.strip_prefix("Plenty ")
        .map_or(name.clone(), str::to_string)
}

/// A size in words ("1.2 MB", "9.2 TB"): Plenty Core's, in powers of 1,000 as phones and drives show them (0.36.7:
/// the same unit as the Server tab's storage meter; this used to count in 1,024s but say TB, so Home said 8.4 TB
/// where the Server tab said 9.2 TB).
pub fn size(bytes: i64) -> String {
    plenty_ui::foundations::size(u64::try_from(bytes).unwrap_or(0))
}

// ------------------------------------------------------------------ loading and changing

/// The server's answer for `key` (a GET path), loading it first if need be (the page redraws when it comes).
fn get(app: &App, key: &str) -> Option<Value> {
    let mut a = app.admin.borrow_mut();
    if let Some(v) = a.data.get(key) {
        return Some(v.clone());
    }
    if a.loading.contains(key) || a.problems.contains_key(key) {
        return None;
    }
    a.loading.insert(key.to_string());
    let p = app.phone.clone()?;
    let k = key.to_string();
    // the loading bar while it's asked (Plenty Core 0.34.0's busy count)
    let busy = plenty_ui::busy::start();
    std::thread::spawn(move || {
        let _busy = busy;
        let r = p.client.call("GET", &k, None);
        let r = r.map_err(|e| connect_api::problem(&e).text);
        later(move |app| {
            // Home shows the server's health and what's waiting, for admins (0.36.0)
            let home_too = k == HEALTH_PATH || k == REQUESTS_PATH || k == care::OK_PATH;
            // the I'm OK check asked on this phone (0.36.6): planned again from the newest answers
            let ok_too = k == care::OK_PATH || k == care::MINE_PATH;
            let key = k.clone();
            {
                let mut a = app.admin.borrow_mut();
                a.loading.remove(&k);
                match r {
                    Ok(v) => {
                        a.data.insert(k, v);
                    }
                    Err(p) => {
                        a.problems.insert(k, p);
                    }
                }
            }
            draw(app);
            // the People and Server tabs read some of these too (Home Assistant's page)
            draw_tabs(app);
            if home_too {
                crate::home::draw(app);
            }
            if ok_too {
                okask::arrived(app);
            }
            rest::more::guide_arrived(app, &key);
            setup::arrived(app, &key);
        });
    });
    None
}

/// Home's check (Sync now, or the screen coming back): the Server tab asks Home Assistant's page again.
pub fn tabs_stale(app: &App) {
    // and the I'm OK check with your phones (0.36.6): a Talk that started asking it is noticed, and a new day's check
    forget(
        app,
        &[
            HA_PATH,
            HEALTH_PATH,
            REQUESTS_PATH,
            MINE_HELD_PATH,
            care::OK_PATH,
            care::MINE_PATH,
        ],
    );
}

/// Home's line on the server's health, for admins (0.36.0, K5): what needs fixing first, in the server's words,
/// else when it last backed up.
pub fn health_line(app: &App) -> Option<String> {
    let h = get(app, HEALTH_PATH)?;
    if let Some(p) = list(Some(&h), "problems").first() {
        return s(p, "title").map(str::to_string);
    }
    let made = h.pointer("/lastBackup/made").and_then(Value::as_i64)?;
    Some(fill("rd_last_backup_line", &[&ago(Some(made))]))
}

/// The server's storage for the Server tab's meter, for admins (Plenty Core 0.35.0's StorageMeter, K17): backups and
/// everything else over the whole disk, from Server health.
pub fn storage_meter(app: &App) -> Option<plenty_ui::foundations::Meter> {
    let h = get(app, HEALTH_PATH)?;
    let n = |k: &str| h.pointer(k).and_then(Value::as_u64);
    let total = n("/disk/total")?;
    let used = n("/disk/used").unwrap_or(0);
    let backups = n("/disk/backups").unwrap_or(0).min(used);
    Some(plenty_ui::foundations::meter(
        &[
            (w("cn_meter_backups").into(), backups),
            (w("cn_meter_else").into(), used.saturating_sub(backups)),
        ],
        total,
    ))
}

/// How many phones hear the household's changes straight away (instant sync), for Home's health card; None while
/// instant sync is off or the server hasn't said.
pub fn listening(app: &App) -> Option<u64> {
    let h = get(app, HEALTH_PATH)?;
    if h.pointer("/push/on").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    h.pointer("/push/listening").and_then(Value::as_u64)
}

/// Home's line on what teens and children asked for, for admins (0.36.0, F6), when anything is waiting.
pub fn requests_line(app: &App) -> Option<String> {
    let r = get(app, REQUESTS_PATH)?;
    let n = r.get("waiting").and_then(Value::as_u64).unwrap_or(0);
    let n = usize::try_from(n).unwrap_or(0);
    (n > 0).then(|| plural("rd_requests_waiting", n, &[]))
}

fn forget_all(app: &App, keys: &[String]) {
    let mut a = app.admin.borrow_mut();
    for k in keys {
        a.data.remove(k);
        a.problems.remove(k);
    }
}

fn forget(app: &App, keys: &[&str]) {
    let mut a = app.admin.borrow_mut();
    for k in keys {
        a.data.remove(*k);
        a.problems.remove(*k);
    }
}

/// A change: sends it, then reloads what it touched and redraws. What went wrong is said in a dialog.
fn change(
    app: &App,
    method: &'static str,
    path: String,
    body: Option<Value>,
    reload: &[&str],
    then: impl FnOnce(&Rc<App>, Value) + Send + 'static,
) {
    let reload: Vec<String> = reload.iter().map(|k| k.to_string()).collect();
    let Some(p) = app.phone.clone() else { return };
    let busy = plenty_ui::busy::start();
    std::thread::spawn(move || {
        let _busy = busy;
        let r = p.client.call(method, &path, body.as_ref());
        let r = r.map_err(|e| connect_api::problem(&e).text);
        later(move |app| {
            match r {
                Err(words) => dialog::problem(app, w("cn_admin"), &words),
                Ok(v) => then(app, v),
            }
            forget_all(app, &reload);
            draw(app);
        });
    });
}

/// Where a form's change goes, and what it touches.
struct Call {
    method: &'static str,
    path: String,
    reload: Vec<String>,
    codes: Vec<(&'static str, &'static str)>,
}

fn call(method: &'static str, path: String, reload: &[&str]) -> Call {
    Call {
        method,
        path,
        reload: reload.iter().map(|k| k.to_string()).collect(),
        codes: Vec::new(),
    }
}

impl Call {
    /// The server's error codes that name a box by another name.
    fn codes(mut self, codes: Vec<(&'static str, &'static str)>) -> Call {
        self.codes = codes;
        self
    }
}

/// A change made in a form: what went wrong stays in the form by its box, and the form closes once the server says
/// yes. (The Kotlin `form`'s arguments, in its order, so each page reads as it does there.)
#[allow(clippy::too_many_arguments)]
fn form(
    app: &App,
    title: String,
    intro: Option<String>,
    fields: Vec<Field>,
    yes: String,
    call: Call,
    body: impl Fn(&[String]) -> Value + 'static,
    then: impl Fn(&Rc<App>, Value) + Send + Sync + Clone + 'static,
) {
    let Call {
        method,
        path,
        reload,
        codes,
    } = call;
    dialog::form(app, title, intro, fields, yes, codes, move |app, values| {
        let Some(p) = app.phone.clone() else { return };
        let body = body(&values);
        let path = path.clone();
        let then = then.clone();
        let reload = reload.clone();
        let busy = plenty_ui::busy::start();
        std::thread::spawn(move || {
            let _busy = busy;
            let r = p.client.call(method, &path, Some(&body));
            later(move |app| match r {
                Ok(v) => {
                    dialog::form_done(app, None);
                    forget_all(app, &reload);
                    draw(app);
                    then(app, v);
                }
                Err(e) => dialog::form_done(app, Some(connect_api::problem(&e))),
            });
        });
    });
}

/// A note while a page waits for the server, or what went wrong.
fn waiting(app: &App, key: &str) -> Vec<Section> {
    let text = app
        .admin
        .borrow()
        .problems
        .get(key)
        .map(|p| fill("cn_failed", &[p]))
        .unwrap_or_else(|| w("cn_loading").into());
    vec![note(text)]
}

fn note(text: String) -> Section {
    Section {
        label: None,
        rows: vec![Row::Note { text }],
    }
}

fn page_row(title: String, icon: &'static str, page: String, summary: Option<String>) -> Row {
    Row::Page {
        title,
        icon,
        page,
        summary,
    }
}

fn action(title: String, id: &'static str) -> Row {
    Row::Action {
        title,
        info: None,
        id,
        value: None,
        danger: false,
        icon: None,
    }
}

fn action_with(
    title: String,
    id: &'static str,
    info: Option<String>,
    value: Option<String>,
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

fn value_row(title: String, value: String) -> Row {
    action_with(title, "", None, Some(value), false)
}

// ------------------------------------------------------------------ the stack

/// Settings › Plenty Connect's Switching from Google or Microsoft row (0.36.2, X14), when the server has the guide.
pub fn switching_row(app: &App) -> Option<Row> {
    rest::more::switching_row(app)
}

/// Settings › Plenty Connect's Set-up row (0.36.7, A14), for admins: every set-up step again, changing nothing.
pub fn setup_row(app: &App) -> Option<Row> {
    app.home.borrow().admin().then(|| {
        let (title, line) = setup::row_words();
        Row::Action {
            title,
            info: Some(line),
            id: "setup_rerun",
            value: None,
            danger: false,
            icon: Some("gear"),
        }
    })
}

/// A press on Settings › Set-up, rerun (0.36.7, A14).
pub fn rerun_pressed(app: &Rc<App>, what: &str, i: usize) {
    setup::pressed(app, what, i);
}

/// Opens Settings › Set-up, rerun.
pub fn open_rerun(app: &Rc<App>) {
    setup::open(app);
}

/// Opens the switching guide (0.36.6: Plenty Core's GuideScreen, over Settings; Back comes back to it).
pub fn open_switching(app: &Rc<App>) {
    rest::more::open_guide(app);
}

/// The guide's and its steps' buttons (0.36.6).
pub fn guide_pressed(app: &Rc<App>, what: &str, i: i32) {
    match what {
        "open" => rest::more::open_step(app, usize::try_from(i).unwrap_or(0)),
        "back" => rest::more::guide_back(app),
        "main" => rest::more::step_main(app),
        "second" => rest::more::step_second(app),
        "step-back" => rest::more::step_back(app),
        _ => {}
    }
}

/// Opens one of these pages from Settings: Settings steps aside (so taps reach these pages, not the Settings page
/// under them) and comes back, on the page it was on, when Back leaves the last of them.
fn open_over_settings(app: &Rc<App>, id: String) {
    app.settings.borrow_mut().open = false;
    app.admin.borrow_mut().back_to_settings = true;
    open(app, id);
}

/// Settings › Plenty Connect's Calendars and contacts in other apps row (0.36.2, K2), when the server has it.
pub fn dav_row(app: &App) -> Option<Row> {
    rest::more::dav_row(app)
}

/// A friend's Plenty Connect's page (0.36.3, K3), from Home's Needs you.
pub fn open_friend(app: &Rc<App>, id: &str) {
    open(app, format!("{}{id}", rest::more::FRIEND));
}

/// Settings › Plenty Connect's Emergency sheet row (0.36.3, K15), for everyone, when the server has it.
pub fn sheet_row(app: &App) -> Option<Row> {
    rest::sheet::settings_row(app)
}

/// Opens the emergency sheet from Settings.
pub fn open_sheet(app: &Rc<App>) {
    open_over_settings(app, rest::sheet::SHEET.to_string());
}

/// Home's words for the emergency sheet's row, when the server has it.
pub fn sheet_home(app: &App) -> Option<(String, String)> {
    rest::sheet::home_words(app)
}

/// Opens the emergency sheet from Home.
pub fn open_sheet_from_home(app: &Rc<App>) {
    open(app, rest::sheet::SHEET.to_string());
}

/// Opens Calendars and contacts in other apps (each person's own app passwords).
pub fn open_dav(app: &Rc<App>) {
    open_over_settings(app, rest::more::DAV.to_string());
}

/// Opens an admin page over what's showing.
pub fn open(app: &Rc<App>, id: String) {
    if id == DOWNLOAD {
        app.admin.borrow_mut().download_who = None;
    } else if let Some(p) = id.strip_prefix("download:") {
        app.admin.borrow_mut().download_who = Some(p.to_string());
    }
    app.admin.borrow_mut().stack.open(id);
    draw(app);
    if let Some(win) = app.w.upgrade() {
        win.set_screen(1);
    }
}

/// Whether an admin page is showing.
pub fn showing(app: &App) -> bool {
    app.admin.borrow().stack.depth() > 0
}

/// Back: the page under it, fetched again (as the Kotlin activity's `onResume`).
pub fn back(app: &Rc<App>) {
    // Back ends choosing several first (Plenty Core's Selection::end rule)
    if app.admin.borrow_mut().deleted_sel.take().is_some() {
        draw(app);
        return;
    }
    {
        let mut a = app.admin.borrow_mut();
        let _ = a.stack.back();
        a.data.clear();
        a.problems.clear();
    }
    let to_settings = !showing(app) && std::mem::take(&mut app.admin.borrow_mut().back_to_settings);
    if showing(app) {
        draw(app);
    } else if setup::back_here(app) {
        // Back from a page Settings › Set-up, rerun opened: the rerun's step again (0.36.7, A14)
    } else if to_settings {
        app.settings.borrow_mut().open = true;
        crate::settings::draw(app);
        if let Some(win) = app.w.upgrade() {
            win.set_screen(1);
        }
    } else if app.page.borrow().is_some() {
        crate::apps::draw_page(app);
        if let Some(win) = app.w.upgrade() {
            win.set_screen(4);
        }
    } else {
        if let Some(win) = app.w.upgrade() {
            win.set_screen(0);
        }
        crate::home::check(app);
    }
}

/// Closes the page on top (after removing what it was about).
fn finish_page(app: &Rc<App>) {
    back(app);
}

/// Draws the page on top.
pub fn draw(app: &App) {
    let Some(id) = app.admin.borrow().stack.top().cloned() else {
        return;
    };
    let Some(win) = app.w.upgrade() else { return };
    let page = build(app, &id);
    win.set_settings_title(page.title.clone().into());
    // a person's or a device's page is a detail page: it starts with the header card (Plenty Core 0.34.1; the
    // Standard 4.7.0 §0b point 3), the person's initial or the device's icon at 72px, the name and the main detail;
    // the other pages keep Settings' own header
    // the member pack's welcome (0.36.4, A15) starts with the person's initial too, as a person's page does
    let welcome = id == welcome::PAGE;
    let person = id.starts_with(PERSON) || welcome;
    let detail = person || id.starts_with(PHONE);
    win.set_hc_show(detail);
    // the emergency sheet's own page starts with the sheet as it prints (Plenty Core 0.35.2's EmergencySheetPage)
    let sheet = rest::sheet::preview(app, &id);
    win.set_sheet_show(sheet.is_some());
    if let Some(sh) = sheet {
        win.set_sheet_title(sh.title().into());
        win.set_sheet_spoken(sh.spoken().into());
        let groups: Vec<crate::SheetGroupData> = sh
            .groups
            .iter()
            .map(|g| {
                let lines: Vec<crate::SheetLineData> = g
                    .lines
                    .iter()
                    .map(|l| crate::SheetLineData {
                        left: l.left.as_str().into(),
                        right: l.right.as_str().into(),
                    })
                    .collect();
                crate::SheetGroupData {
                    heading: g.heading.as_str().into(),
                    note: g.note.as_str().into(),
                    lines: ModelRc::new(VecModel::from(lines)),
                }
            })
            .collect();
        win.set_sheet_groups(ModelRc::new(VecModel::from(groups)));
    }
    win.set_hc_name(page.title.clone().into());
    win.set_hc_detail(page.description.clone().into());
    win.set_hc_initial(
        if welcome {
            welcome::initial(app)
        } else {
            initial_of(&page.title)
        }
        .into(),
    );
    win.set_hc_has_icon(detail && !person);
    win.set_hc_icon(if detail && !person {
        crate::icon("device")
    } else {
        Image::default()
    });
    let shortcuts = if detail {
        header_shortcuts(&page, person)
    } else {
        Vec::new()
    };
    win.set_hc_shortcut_ids(ModelRc::new(VecModel::from(
        shortcuts
            .iter()
            .map(|(_, _, id)| SharedString::from(*id))
            .collect::<Vec<_>>(),
    )));
    win.set_hc_shortcuts(ModelRc::new(VecModel::from(
        shortcuts
            .into_iter()
            .map(|(label, icon, _)| crate::HeaderShortcut {
                icon: crate::icon(icon),
                label: label.into(),
            })
            .collect::<Vec<_>>(),
    )));
    win.set_settings_header(if detail {
        SharedString::new()
    } else {
        page.title.clone().into()
    });
    win.set_settings_line(page.description.clone().into());
    win.set_settings_sections(crate::settings_sections(&page));
    app.admin.borrow_mut().shown = Some(page);
    select_bar(app);
    let items = menu_items(app);
    win.set_settings_has_menu(!items.is_empty());
    win.set_settings_own_rename(own_page(app));
    win.set_w_rename(w("cn_rename").into());
    win.set_settings_menu(ModelRc::new(VecModel::from(
        items
            .into_iter()
            .map(|(title, danger, _)| crate::MenuItem {
                title: title.into(),
                line: SharedString::new(),
                ticked: false,
                danger,
            })
            .collect::<Vec<_>>(),
    )));
}

fn build(app: &App, id: &str) -> Page {
    if id == PEOPLE {
        people(app)
    } else if let Some(p) = id.strip_prefix(PERSON) {
        person(app, p)
    } else if let Some(p) = id.strip_prefix(PERSON_DEVICES) {
        person_devices(app, p)
    } else if id == BIN {
        bin(app)
    } else if let Some(p) = id.strip_prefix(BIN_PERSON) {
        bin_person(app, p)
    } else if id == PHONES {
        phones(app)
    } else if let Some(p) = id.strip_prefix(PHONE) {
        phone(app, p)
    } else if id == SERVER_SETTINGS {
        server_settings(app)
    } else if id == SESSIONS {
        sessions(app)
    } else if id == ADDRESSES {
        addresses(app)
    } else if id == BACKUPS {
        backups(app)
    } else if id == DELETED {
        deleted(app)
    } else if id == DOWNLOAD || id.starts_with("download:") {
        download(app, id)
    } else if id == HA {
        ha(app)
    } else if id == PARCELS {
        parcels(app)
    } else if id == PLANTS {
        plants(app)
    } else if id == health::PAGE {
        health::page(app)
    } else if id == health::STORAGE_ALL {
        health::storage_all(app)
    } else if id == health::ACTIVITY {
        health::activity(app)
    } else if id == health::INSTANT {
        health::instant(app)
    } else if id == welcome::PAGE {
        welcome::page(app)
    } else if care::owns(id) {
        care::page(app, id)
    } else if rest::owns(id) {
        rest::page(app, id)
    } else if id == refuel::PAGE {
        refuel::page(app)
    } else if let Some(st) = id.strip_prefix(refuel::STATE) {
        refuel::state_page(app, st)
    } else if id == WARRANTIES {
        warranties(app)
    } else if id == MAPS {
        maps(app)
    } else if id == MUSIC {
        music(app)
    } else if id == RESTOCK {
        restock(app)
    } else if let Some(p) = id.strip_prefix(RESTOCK_PHONE) {
        restock_phone(app, p)
    } else if let Some(c) = id.strip_prefix(HOUSE) {
        house(app, c)
    } else if let Some(r) = id.strip_prefix(ITEM) {
        item(app, r)
    } else if let Some(r) = id.strip_prefix(PUBLIC) {
        public_link(app, r)
    } else if let Some(r) = id.strip_prefix(FEED) {
        feed(app, r)
    } else if let Some(k) = id.strip_prefix(APP_PHONES) {
        app_phones(app, k)
    } else if id == LINKS {
        links(app)
    } else if id == MINE_DELETED {
        mine_deleted(app)
    } else if id == REQUESTS {
        requests(app)
    } else if id == MINE_DOWNLOAD {
        Page {
            id: MINE_DOWNLOAD.into(),
            title: w("cn_download").into(),
            description: w("cn_download_yours_desc").into(),
            sections: vec![Section {
                label: None,
                rows: vec![Row::Action {
                    title: w("cn_download_everything").into(),
                    info: Some(w("cn_download_yours_info").into()),
                    id: "mine_download",
                    value: None,
                    danger: false,
                    icon: Some("download"),
                }],
            }],
        }
    } else if let Some(r) = id.strip_prefix(LINK) {
        link(app, r)
    } else {
        Page {
            id: id.into(),
            title: w("cn_admin").into(),
            description: String::new(),
            sections: vec![note("This page comes in a later build.".into())],
        }
    }
}

/// The row at `s`, `r` as it acts: a row with a line under it (`Row::lined`) is the row inside, so a lined Ring or
/// I'm OK row still answers a tap (it didn't, before 0.36.4's phone check).
fn row_at(app: &App, s: usize, r: usize) -> Option<Row> {
    let a = app.admin.borrow();
    let row = a.shown.as_ref()?.sections.get(s)?.rows.get(r)?;
    Some(row.base().clone())
}

fn top(app: &App) -> String {
    app.admin.borrow().stack.top().cloned().unwrap_or_default()
}

/// A row was tapped.
pub fn tapped(app: &Rc<App>, s: usize, r: usize) {
    match row_at(app, s, r) {
        Some(Row::Page { page, .. }) => open(app, page),
        Some(Row::Action { id, .. }) if !id.is_empty() => act(app, &top(app), id, s, r),
        Some(Row::Colour {
            title,
            key,
            palette,
            chosen,
            ..
        }) => {
            if let Some(win) = app.w.upgrade() {
                crate::open_colour(&win, &title, key, &palette, chosen);
            }
        }
        Some(Row::Choice {
            title,
            key: "music_link",
            options,
            chosen,
            ..
        }) => {
            let names = options.iter().map(|(_, n)| n.clone()).collect();
            let at = options.iter().position(|(v, _)| *v == chosen);
            dialog::radio(app, title, names, at, move |app, i| {
                if let Some((plenty_ui::settings::Value::Text(v), _)) = options.get(i) {
                    music_link(app, s, r, v);
                }
            });
        }
        Some(Row::Choice {
            title,
            key,
            options,
            chosen,
            ..
        }) => {
            let names = options.iter().map(|(_, n)| n.clone()).collect();
            let at = options.iter().position(|(v, _)| *v == chosen);
            dialog::radio(app, title, names, at, move |app, i| {
                if let Some((v, _)) = options.get(i) {
                    chose(app, key, v.clone());
                }
            });
        }
        _ => {}
    }
}

/// A choice row's new value.
fn chose(app: &Rc<App>, key: &str, v: plenty_ui::settings::Value) {
    use plenty_ui::settings::Value as V;
    if refuel::chose(app, key, &v) || rest::chose(app, key, &v) || care::chose(app, key, &v) {
        return;
    }
    match (key, v) {
        ("keep_months", V::Int(m)) => change(
            app,
            "PUT",
            BACKUPS_PATH.into(),
            Some(json!({ "keepMonths": m })),
            &[BACKUPS_PATH],
            |_, _| {},
        ),
        ("parcels_max", V::Int(v)) | ("parcels_person", V::Int(v)) => {
            let l = app
                .admin
                .borrow()
                .data
                .get(PARCELS_PATH)
                .and_then(|p| p.get("limits").cloned())
                .unwrap_or(Value::Null);
            let mut max = l.get("maxBytes").and_then(Value::as_i64).unwrap_or(2 * GB);
            let mut person = l
                .get("perPersonBytes")
                .and_then(Value::as_i64)
                .unwrap_or(10 * GB);
            if key == "parcels_max" {
                max = v;
            } else {
                person = v;
            }
            change(
                app,
                "PUT",
                PARCELS_PATH.into(),
                Some(json!({ "maxBytes": max, "perPersonBytes": person })),
                &[PARCELS_PATH],
                |_, _| {},
            );
        }
        ("item_share", V::Text(v)) => item_patch(app, json!({ "share": v })),
        ("public_mode", V::Text(v)) => public_put(app, json!({ "mode": v })),
        ("public_until", V::Int(v)) if v != KEEP_UNTIL => {
            public_put(app, json!({ "expiresDays": (v > 0).then_some(v) }))
        }
        ("feed_until", V::Int(v)) => {
            app.admin.borrow_mut().feed_days = (v > 0).then_some(v);
            draw(app);
        }
        ("link_often", V::Text(v)) => {
            if let Some(id) = top(app).strip_prefix(LINK) {
                change(
                    app,
                    "PATCH",
                    format!("{LINKS_PATH}/{id}"),
                    Some(json!({ "refresh": v })),
                    &[LINKS_LIST, LINKS_PATH],
                    |_, _| {},
                );
            }
        }
        ("lidarr_root", V::Text(v)) => music_patch(app, json!({ "rootFolder": v })),
        ("lidarr_quality", V::Int(v)) => music_patch(app, json!({ "qualityProfileId": v })),
        ("lidarr_metadata", V::Int(v)) => music_patch(app, json!({ "metadataProfileId": v })),
        ("warranty_months", V::Int(v)) => warranty_save(app, "defaultMonths", json!(v)),
        ("warranty_hour", V::Int(v)) => warranty_save(app, "hour", json!(v)),
        ("warranty_soon", V::Int(v)) => warranty_save(app, "soonDays", json!(v)),
        ("warranty_claims", V::Int(v)) => warranty_save(app, "claimDays", json!(v)),
        ("warranty_new", V::Text(v)) => warranty_save(app, "newPlace", json!(v)),
        ("person_role", V::Text(role)) => {
            if let Some(pid) = top(app).strip_prefix(PERSON) {
                change(
                    app,
                    "PUT",
                    format!("/api/v1/web/people/{pid}/role"),
                    Some(json!({ "role": role })),
                    &[ROLES_PATH, OVERVIEW],
                    |_, _| {},
                );
            }
        }
        ("download_who", V::Text(t)) => {
            app.admin.borrow_mut().download_who = (!t.is_empty()).then_some(t);
            draw(app);
        }
        _ => {}
    }
}

/// A switch was turned.
pub fn toggled(app: &Rc<App>, s: usize, r: usize, on: bool) {
    let Some(Row::Toggle { key, .. }) = row_at(app, s, r) else {
        return;
    };
    let page = top(app);
    if page == DELETED && key == "del_sel" {
        let l = app.admin.borrow().data.get(DELETED_PATH).cloned();
        if let Some(x) = list(l.as_ref(), "items").get(r) {
            let k = deleted_key(x);
            if let Some(chosen) = app.admin.borrow_mut().deleted_sel.as_mut() {
                if on {
                    chosen.insert(k);
                } else {
                    chosen.remove(&k);
                }
            }
        }
        draw(app);
        return;
    }
    if key.starts_with("rest_") {
        rest::toggled(app, key, on);
        return;
    }
    if key.starts_with("hl_") {
        health::toggled(app, key, on);
        return;
    }
    if key.starts_with("care_") {
        care::toggled(app, key, r, on);
        return;
    }
    if page == HA {
        ha_toggled(app, key, s, r, on);
        return;
    }
    if refuel::owns(&page) {
        refuel::toggled(app, &page, key, on);
        return;
    }
    if page == WARRANTIES {
        match key {
            "warranty_day" => {
                let remind = warranty_remind(app);
                let Some(n) = WARRANTY_DAYS.get(r).copied() else {
                    return;
                };
                let mut want: Vec<i64> = remind.into_iter().filter(|d| *d != n).collect();
                if on {
                    want.push(n);
                }
                want.sort_unstable_by(|a, b| b.cmp(a));
                want.dedup();
                if want.len() > MAX_REMINDERS {
                    dialog::problem(
                        app,
                        w("cn_warranty_remind"),
                        &fill("cn_warranty_too_many", &[&MAX_REMINDERS.to_string()]),
                    );
                    draw(app);
                } else {
                    warranty_save(app, "remind", json!(want));
                }
            }
            "warranty_expired" => warranty_save(app, "expired", json!(on)),
            _ => {}
        }
        return;
    }
    if page == MUSIC {
        music_toggled(app, key, s, r, on);
        return;
    }
    if page.starts_with(PUBLIC) && key == "public_on" {
        public_put(app, json!({ "on": on }));
        return;
    }
    if let (Some(id), "restock_admin") = (page.strip_prefix(RESTOCK_PHONE), key) {
        change(
            app,
            "PATCH",
            format!("{RESTOCK_PATH}/{id}"),
            Some(json!({ "role": if on { "admin" } else { "user" } })),
            &[RESTOCK_PATH],
            |_, _| {},
        );
        return;
    }
    if page == MAPS && key == "maps_prefer" {
        change(
            app,
            "PUT",
            MAPS_PATH.into(),
            Some(json!({ "preferServer": on })),
            &[MAPS_PATH],
            |_, _| {},
        );
        return;
    }
    if page == SERVER_SETTINGS {
        let path = "/api/v1/web/two-step".to_string();
        match key {
            "two_step" => {
                let o = app.admin.borrow().data.get(OVERVIEW).cloned();
                let ts = o
                    .as_ref()
                    .and_then(|o| o.get("twoStep"))
                    .cloned()
                    .unwrap_or(Value::Null);
                // turning it on needs a Plenty Connect app of your own (where you say yes): this one, once it's joined
                let can = flag(&ts, "on") || flag(&ts, "yours") || ts.get("yours").is_none();
                if on && !can {
                    let me = o
                        .as_ref()
                        .and_then(|o| o.pointer("/me/id"))
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    dialog::ask(
                        app,
                        w("cn_ts_setting").into(),
                        w("cn_ts_needs_app").into(),
                        w("cn_add_phone").into(),
                        false,
                        move |app| add_phone(app, me),
                        |_| {},
                    );
                    draw(app);
                } else {
                    change(
                        app,
                        "PUT",
                        path,
                        Some(json!({ "on": on, "away": true })),
                        &[OVERVIEW],
                        |_, _| {},
                    );
                }
            }
            "two_step_away" => change(
                app,
                "PUT",
                path,
                Some(json!({ "away": on })),
                &[OVERVIEW],
                |_, _| {},
            ),
            "two_step_home" => change(
                app,
                "PUT",
                path,
                Some(json!({ "home": on })),
                &[OVERVIEW],
                |_, _| {},
            ),
            "signin_away" => change(
                app,
                "PUT",
                "/api/v1/web/signin-away".into(),
                Some(json!({ "on": on })),
                &[OVERVIEW],
                |_, _| {},
            ),
            _ => {}
        }
        return;
    }
    if let Some(id) = page.strip_prefix(PERSON) {
        let path = format!("/api/v1/web/people/{id}");
        match key {
            "admin" if on => {
                let name = person_name(app, id);
                dialog::ask(
                    app,
                    w("cn_is_admin").into(),
                    fill("cn_make_admin_sure", &[&name]),
                    w("cn_make_admin").into(),
                    false,
                    move |app| {
                        change(
                            app,
                            "PATCH",
                            path,
                            Some(json!({ "admin": true })),
                            &[OVERVIEW, ROLES_PATH],
                            |_, _| {},
                        )
                    },
                    |app| draw(app),
                );
            }
            "admin" => change(
                app,
                "PATCH",
                path,
                Some(json!({ "admin": false })),
                &[OVERVIEW, ROLES_PATH],
                |_, _| {},
            ),
            "share_links" => change(
                app,
                "PATCH",
                path,
                Some(json!({ "shareLinks": on })),
                &[OVERVIEW, USERS],
                |_, _| {},
            ),
            _ => {}
        }
    }
}

fn person_name(app: &App, id: &str) -> String {
    let o = app.admin.borrow().data.get(OVERVIEW).cloned();
    list(o.as_ref(), "people")
        .into_iter()
        .find(|p| s(p, "id") == Some(id))
        .and_then(|p| s(p, "name").map(str::to_string))
        .unwrap_or_else(|| "?".into())
}

fn device_name(app: &App, id: &str) -> String {
    let o = app.admin.borrow().data.get(OVERVIEW).cloned();
    list(o.as_ref(), "users")
        .into_iter()
        .flat_map(|u| list(Some(u), "devices"))
        .find(|d| s(d, "id") == Some(id))
        .and_then(|d| s(d, "name").map(str::to_string))
        .unwrap_or_else(|| "?".into())
}

fn name_field(initial: String) -> Field {
    Field {
        initial,
        ..Field::new("name", w("cn_name_hint").into())
    }
}

fn pass_field() -> Field {
    Field {
        help: w("cn_pass_help").into(),
        secret: true,
        min: 12,
        too_short: Some(w("cn_pass_short").into()),
        ..Field::new("passphrase", w("cn_set_pass_hint").into())
    }
}

/// What an action row does.
fn act(app: &Rc<App>, page: &str, id: &str, s_: usize, r: usize) {
    if id.starts_with("rest_") {
        rest::act(app, page, id, r);
        return;
    }
    if id.starts_with("hl_") {
        health::act(app, id);
        return;
    }
    if id.starts_with("care_") {
        care::act(app, id, r);
        return;
    }
    if id.starts_with("wl_") {
        welcome::act(app, id, r);
        return;
    }
    if page == PEOPLE {
        if id == "add_person" {
            form(
                app,
                w("cn_add_person").into(),
                None,
                vec![Field {
                    help: w("cn_add_person_help").into(),
                    ..Field::new("name", w("cn_name_hint").into())
                }],
                w("cn_add_person_yes").into(),
                call("POST", "/api/v1/web/people".into(), &[OVERVIEW]),
                |v| json!({ "name": v.first() }),
                |app, out| {
                    let p = out.get("person").unwrap_or(&out);
                    if let Some(id) = s(p, "id") {
                        add_phone(app, Some(id.to_string()));
                    }
                },
            );
        }
        return;
    }
    // a person's devices page: Add a device
    if let Some(pid) = page.strip_prefix(PERSON_DEVICES) {
        if id == "add_phone" {
            add_phone(app, Some(pid.to_string()));
        }
        return;
    }
    if let Some(pid) = page.strip_prefix(PERSON) {
        let pid = pid.to_string();
        let path = format!("/api/v1/web/people/{pid}");
        let name = person_name(app, &pid);
        match id {
            "rename" => form(
                app,
                w("cn_rename").into(),
                None,
                vec![name_field(name)],
                w("cn_save").into(),
                call("PATCH", path, &[OVERVIEW]),
                |v| json!({ "name": v.first() }),
                |_, _| {},
            ),
            "passphrase" => form(
                app,
                w("cn_set_pass").into(),
                Some(fill("cn_set_pass_intro", &[&name])),
                vec![pass_field()],
                w("cn_save").into(),
                call("PATCH", path, &[OVERVIEW]),
                |v| json!({ "passphrase": v.first() }),
                |app, _| say(app, w("cn_pass_changed")),
            ),
            "add_phone" => add_phone(app, Some(pid)),
            "download" => open(app, format!("download:{pid}")),
            "remove" => remove_person(app, pid, name),
            "pack" => rest::more::open_pack(app, Some((pid, name))),
            "mail_backup" => {
                // the backup's id is kept in the row's place: the person's mail backups, in order
                let u = app.admin.borrow().data.get(USERS).cloned();
                let backups = list(u.as_ref(), "users")
                    .into_iter()
                    .find(|x| s(x, "id") == Some(pid.as_str()))
                    .map(|x| {
                        list(Some(x), "mailBackups")
                            .into_iter()
                            .cloned()
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let first = mail_row_start(app, s_);
                if let Some(b) = r.checked_sub(first).and_then(|i| backups.get(i)) {
                    let bid = s(b, "id").unwrap_or("").to_string();
                    dialog::ask(
                        app,
                        w("cn_mail_backup_delete").into(),
                        fill("cn_mail_backup_delete_sure", &[&name]),
                        w("cn_house_delete").into(),
                        true,
                        move |app| {
                            change(
                                app,
                                "DELETE",
                                format!("/api/v1/web/records/mailsettings/{}", percent(&bid)),
                                None,
                                &[USERS],
                                |_, _| {},
                            )
                        },
                        |_| {},
                    );
                }
            }
            _ => {}
        }
        return;
    }
    if let Some(pid) = page.strip_prefix(BIN_PERSON) {
        let pid = pid.to_string();
        let name = {
            let o = app.admin.borrow().data.get(OVERVIEW).cloned();
            list(o.as_ref(), "removed")
                .into_iter()
                .find(|p| s(p, "id") == Some(pid.as_str()))
                .and_then(|p| s(p, "name").map(str::to_string))
                .unwrap_or_else(|| "?".into())
        };
        match id {
            "download" => open(app, format!("download:{pid}")),
            "back" => dialog::ask(
                app,
                w("cn_bin_back").into(),
                fill("cn_bin_back_sure", &[&name]),
                w("cn_bin_back").into(),
                false,
                move |app| {
                    let p2 = pid.clone();
                    change(
                        app,
                        "POST",
                        format!("/api/v1/web/people/{pid}/back"),
                        None,
                        &[OVERVIEW],
                        move |app, _| {
                            finish_page(app);
                            add_phone(app, Some(p2));
                        },
                    )
                },
                |_| {},
            ),
            "keep" => change(
                app,
                "POST",
                format!("/api/v1/web/people/{pid}/keep"),
                None,
                &[OVERVIEW],
                |_, _| {},
            ),
            "delete_later" => dialog::ask(
                app,
                w("cn_bin_delete_later").into(),
                fill("cn_bin_delete_later_sure", &[&name]),
                w("cn_bin_delete_later").into(),
                false,
                move |app| {
                    change(
                        app,
                        "POST",
                        format!("/api/v1/web/people/{pid}/delete-later"),
                        None,
                        &[OVERVIEW],
                        |_, _| {},
                    )
                },
                |_| {},
            ),
            "delete_now" => dialog::ask(
                app,
                w("cn_are_you_sure").into(),
                fill("cn_bin_delete_now_sure", &[&name]),
                w("cn_bin_delete_now").into(),
                true,
                move |app| {
                    change(
                        app,
                        "DELETE",
                        format!("/api/v1/web/people/{pid}?now=1"),
                        None,
                        &[OVERVIEW],
                        |app, _| finish_page(app),
                    )
                },
                |_| {},
            ),
            _ => {}
        }
        return;
    }
    if page == PHONES && id == "add_phone" {
        add_phone(app, None);
        return;
    }
    if page == PLANTS {
        plants_act(app, id);
        return;
    }
    if refuel::owns(page) {
        refuel::act(app, page, id);
        return;
    }
    if page == MUSIC {
        music_act(app, id, s_, r);
        return;
    }
    if page == RESTOCK && id == "restock_add" {
        restock_add(app);
        return;
    }
    if let Some(pid) = page.strip_prefix(RESTOCK_PHONE) {
        restock_phone_act(app, pid.to_string(), id);
        return;
    }
    if let Some(coll) = page.strip_prefix(HOUSE) {
        if id == "house_new" {
            house_new(app, coll.to_string());
        }
        return;
    }
    if page.starts_with(ITEM) {
        item_act(app, id);
        return;
    }
    if page == MINE_DELETED && id == "mine_put_back" {
        mine_put_back(app, r);
        return;
    }
    if page == MINE_DELETED && id == "mine_held" {
        mine_held(app, r);
        return;
    }
    if page == MINE_DOWNLOAD && id == "mine_download" {
        mine_download(app);
        return;
    }
    if page.starts_with(PUBLIC) || page.starts_with(FEED) || page == LINKS || page.starts_with(LINK)
    {
        links_act(app, page, id);
        return;
    }
    if page == MAPS {
        match id {
            "map_add" => map_add(app),
            "map_remove" => {
                let m = app.admin.borrow().data.get(MAPS_PATH).cloned();
                if let Some(x) = list(m.as_ref(), "regions").get(r).copied() {
                    let name = s(x, "name").unwrap_or("?").to_string();
                    dialog::ask(
                        app,
                        name.clone(),
                        fill("cn_map_remove_sure", &[&name]),
                        w("delete").into(),
                        true,
                        move |app| {
                            change(
                                app,
                                "DELETE",
                                format!("{MAPS_PATH}/{}", percent(&name)),
                                None,
                                &[MAPS_PATH],
                                |_, _| {},
                            )
                        },
                        |_| {},
                    );
                }
            }
            _ => {}
        }
        return;
    }
    if page == HA {
        match id {
            "ha_connect" => form(
                app,
                w("cn_ha_connect").into(),
                None,
                vec![
                    Field {
                        initial: "http://homeassistant.local:8123".into(),
                        help: w("cn_ha_url_help").into(),
                        ..Field::new("url", w("cn_ha_url").into())
                    },
                    Field {
                        help: w("cn_ha_token_note").into(),
                        secret: true,
                        ..Field::new("token", w("cn_ha_token_hint").into())
                    },
                ],
                w("cn_connect").into(),
                call("PUT", HA_PATH.into(), &[HA_PATH]),
                |v| json!({ "url": v.first(), "token": v.get(1), "auto": true }),
                |_, _| {},
            ),
            "ha_sync" => change(
                app,
                "POST",
                format!("{HA_PATH}/sync"),
                None,
                &[HA_PATH],
                |app, out| {
                    let r = out.get("result").cloned().unwrap_or(Value::Null);
                    match s(&r, "error") {
                        Some(e) => dialog::problem(app, w("cn_ha"), e),
                        None => say(
                            app,
                            &w("cn_ha_synced")
                                .replacen(
                                    "%1$d",
                                    &r.get("sent")
                                        .and_then(Value::as_i64)
                                        .unwrap_or(0)
                                        .to_string(),
                                    1,
                                )
                                .replacen(
                                    "%2$d",
                                    &r.get("read")
                                        .and_then(Value::as_i64)
                                        .unwrap_or(0)
                                        .to_string(),
                                    1,
                                ),
                        ),
                    }
                },
            ),
            "ha_disconnect" => dialog::ask(
                app,
                w("cn_ha_disconnect").into(),
                w("cn_ha_disconnect_sure").into(),
                w("cn_ha_disconnect").into(),
                true,
                |app| change(app, "DELETE", HA_PATH.into(), None, &[HA_PATH], |_, _| {}),
                |_| {},
            ),
            _ => {}
        }
        return;
    }
    if page == SERVER_SETTINGS {
        match id {
            "update" => update(app),
            "your_pass" => {
                let me = person_me_name(app);
                form(
                    app,
                    w("cn_your_pass").into(),
                    Some(fill("cn_your_pass_intro", &[&me])),
                    vec![pass_field()],
                    w("cn_change_pass").into(),
                    call("POST", "/api/v1/web/passphrase".into(), &[]),
                    |v| json!({ "passphrase": v.first() }),
                    |app, _| say(app, w("cn_pass_changed")),
                );
            }
            _ => {}
        }
        return;
    }
    if page == REQUESTS && id == "request" {
        request_answer(app, r);
        return;
    }
    if page == SESSIONS && id == "session" {
        let l = app.admin.borrow().data.get(SESSIONS_PATH).cloned();
        if let Some(x) = list(l.as_ref(), "sessions").get(r).copied().cloned() {
            let browser = s(&x, "browser").unwrap_or("?").to_string();
            let who = s(&x, "person").unwrap_or("").to_string();
            let sid = s(&x, "id").unwrap_or("").to_string();
            dialog::ask(
                app,
                fill("cn_session_out_title", &[&browser]),
                fill("cn_session_out_sure", &[&who]),
                w("cn_sign_out").into(),
                true,
                move |app| {
                    change(
                        app,
                        "DELETE",
                        format!("{SESSIONS_PATH}/{sid}"),
                        None,
                        &[SESSIONS_PATH],
                        |app, _| say(app, w("cn_session_out_done")),
                    )
                },
                |_| {},
            );
        }
        return;
    }
    if page == ADDRESSES && (id == "home" || id == "away") {
        let o = app.admin.borrow().data.get(OVERVIEW).cloned();
        let a = o
            .as_ref()
            .and_then(|o| o.get("addresses"))
            .cloned()
            .unwrap_or(Value::Null);
        form(
            app,
            w("cn_addresses").into(),
            // Plenty Core 0.34.9's words: either address alone is enough (the Standard §7)
            Some(plenty_ui::words::word("plenty_core_server_either").into()),
            vec![
                Field {
                    initial: s(&a, "home").unwrap_or("").into(),
                    help: w("cn_home_help").into(),
                    optional: true,
                    ..Field::new(
                        "home",
                        plenty_ui::words::word("plenty_core_server_home").into(),
                    )
                },
                Field {
                    initial: s(&a, "away").unwrap_or("").into(),
                    help: w("cn_away_help").into(),
                    optional: true,
                    ..Field::new(
                        "away",
                        plenty_ui::words::word("plenty_core_server_away").into(),
                    )
                },
            ],
            w("cn_save").into(),
            call("PUT", "/api/v1/web/addresses".into(), &[OVERVIEW]),
            |v| json!({ "home": v.first(), "away": v.get(1) }),
            |app, _| say(app, w("cn_addresses_saved")),
        );
        return;
    }
    if page == BACKUPS {
        match id {
            "backup_now" => change(
                app,
                "POST",
                BACKUPS_PATH.into(),
                None,
                &[BACKUPS_PATH],
                |app, _| say(app, w("cn_backup_made")),
            ),
            "restore" => {
                let b = app.admin.borrow().data.get(BACKUPS_PATH).cloned();
                if let Some(x) = list(b.as_ref(), "server").get(r).copied() {
                    let date = s(x, "date").unwrap_or("?").to_string();
                    dialog::ask(
                        app,
                        w("cn_restore").into(),
                        fill("cn_restore_sure", &[&date]),
                        w("cn_restore").into(),
                        true,
                        move |app| {
                            change(
                                app,
                                "POST",
                                format!("{BACKUPS_PATH}/restore"),
                                Some(json!({ "date": date, "confirm": date })),
                                &[BACKUPS_PATH],
                                |app, _| dialog::problem(app, w("cn_restore"), w("cn_restoring")),
                            )
                        },
                        |_| {},
                    );
                }
            }
            _ => {}
        }
        return;
    }
    if page == DELETED && id == "del_select" {
        app.admin.borrow_mut().deleted_sel = Some(BTreeSet::new());
        draw(app);
        return;
    }
    if page == DELETED && id == "put_back" {
        let l = app.admin.borrow().data.get(DELETED_PATH).cloned();
        if let Some(x) = list(l.as_ref(), "items").get(r).copied().cloned() {
            let name = deleted_name(&x);
            let body = json!({ "c": s(&x, "c").unwrap_or(""), "id": s(&x, "id").unwrap_or("") });
            dialog::ask(
                app,
                w("cn_deleted_back").into(),
                fill("cn_deleted_back_sure", &[&name]),
                w("cn_deleted_back").into(),
                false,
                move |app| {
                    let done = fill("cn_deleted_back_done", &[&name]);
                    change(
                        app,
                        "POST",
                        format!("{DELETED_PATH}/restore"),
                        Some(body),
                        &[DELETED_PATH],
                        move |app, _| say(app, &done),
                    )
                },
                |_| {},
            );
        }
        return;
    }
    if (page == DOWNLOAD || page.starts_with("download:")) && id == "download_one" {
        let o = app.admin.borrow().data.get(OVERVIEW).cloned();
        let colls = collections(o.as_ref());
        if let Some((coll, name)) = colls.get(r).cloned() {
            download_one(app, coll, name);
        }
    }
    if let Some(did) = page.strip_prefix(PHONE) {
        let did = did.to_string();
        let name = device_name(app, &did);
        match id {
            "rename" => form(
                app,
                w("cn_rename").into(),
                None,
                vec![name_field(name)],
                w("cn_save").into(),
                call("PATCH", format!("/api/v1/web/devices/{did}"), &[OVERVIEW]),
                |v| json!({ "name": v.first() }),
                |_, _| {},
            ),
            "remove" => dialog::ask(
                app,
                w("cn_remove_phone").into(),
                fill("cn_remove_phone_sure", &[&name]),
                w("cn_remove_phone").into(),
                true,
                move |app| {
                    change(
                        app,
                        "DELETE",
                        format!("/api/v1/web/devices/{did}"),
                        None,
                        &[OVERVIEW],
                        |app, _| finish_page(app),
                    )
                },
                |_| {},
            ),
            _ => {}
        }
    }
}

/// Where a person's mail backup rows start in the extras section `s`.
fn mail_row_start(app: &App, s_: usize) -> usize {
    let a = app.admin.borrow();
    a.shown
        .as_ref()
        .and_then(|p| p.sections.get(s_))
        .map(|sec| {
            sec.rows
                .iter()
                .take_while(|r| {
                    !matches!(
                        r,
                        Row::Action {
                            id: "mail_backup",
                            ..
                        }
                    )
                })
                .count()
        })
        .unwrap_or(0)
}

fn percent(v: &str) -> String {
    v.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn say(app: &App, words: &str) {
    if let Some(win) = app.w.upgrade() {
        win.set_message_undo(SharedString::new());
        win.set_message(words.into());
    }
}

/// A message with Undo on it (0.36.4, A10: after a merge); `what` says what Undo undoes.
fn say_undo(app: &App, words: &str, what: &str) {
    if let Some(win) = app.w.upgrade() {
        win.set_message_undo(what.into());
        win.set_message(words.into());
    }
}

/// The message's Undo was tapped.
pub fn message_undo(app: &Rc<App>, what: &str) {
    rest::message_undo(app, what);
}

/// Taking someone off: keep their data, or have it deleted in 30 days (with a last warning). Either way, to the
/// recycle bin.
fn remove_person(app: &Rc<App>, id: String, name: String) {
    let id2 = id.clone();
    let name2 = name.clone();
    dialog::choose(
        app,
        fill("cn_remove_person_title", &[&name]),
        fill("cn_remove_person_sure", &[&name]),
        vec![
            (
                w("cn_remove_keep").into(),
                w("cn_remove_keep_info").into(),
                false,
                Box::new(move |app: &Rc<App>| {
                    change(
                        app,
                        "DELETE",
                        format!("/api/v1/web/people/{id}?data=keep"),
                        None,
                        &[OVERVIEW],
                        |app, _| finish_page(app),
                    )
                }),
            ),
            (
                w("cn_remove_delete").into(),
                w("cn_remove_delete_info").into(),
                true,
                Box::new(move |app: &Rc<App>| {
                    let id = id2.clone();
                    dialog::ask(
                        app,
                        w("cn_are_you_sure").into(),
                        fill("cn_remove_delete_sure", &[&name2]),
                        w("cn_remove_delete").into(),
                        true,
                        move |app| {
                            change(
                                app,
                                "DELETE",
                                format!("/api/v1/web/people/{id}?data=delete"),
                                None,
                                &[OVERVIEW],
                                |app, _| finish_page(app),
                            )
                        },
                        |_| {},
                    );
                }),
            ),
        ],
    );
}

// ------------------------------------------------------------------ pages

fn people(app: &App) -> Page {
    let o = get(app, OVERVIEW);
    let sections = match &o {
        None => waiting(app, OVERVIEW),
        Some(o) => {
            let me = o.pointer("/me/id").and_then(Value::as_str);
            let users = list(Some(o), "users");
            let mut rows: Vec<Row> = list(Some(o), "people")
                .into_iter()
                .map(|p| {
                    let id = s(p, "id").unwrap_or("");
                    let count = users
                        .iter()
                        .find(|u| s(u, "id") == Some(id))
                        .map_or(0, |u| list(Some(u), "devices").len());
                    let name = s(p, "name").unwrap_or("?");
                    let mut summary = Vec::new();
                    if flag(p, "admin") {
                        summary.push(w("cn_admin_yes").to_string());
                    }
                    summary.push(plural("cn_devices_count", count, &[]));
                    page_row(
                        if Some(id) == me {
                            fill("cn_you", &[name])
                        } else {
                            name.into()
                        },
                        "person",
                        format!("{PERSON}{id}"),
                        Some(summary.join(" · ")),
                    )
                })
                .collect();
            if rows.is_empty() {
                rows.push(Row::Note {
                    text: String::new(),
                });
            }
            let removed = list(Some(o), "removed").len();
            vec![
                Section { label: None, rows },
                Section {
                    label: None,
                    rows: vec![
                        action_with(
                            w("cn_add_person").into(),
                            "add_person",
                            Some(w("cn_add_person_info").into()),
                            None,
                            false,
                        ),
                        page_row(
                            w("cn_bin").into(),
                            "bin",
                            BIN.into(),
                            (removed > 0).then(|| removed.to_string()),
                        ),
                    ]
                    .into_iter()
                    .chain(rest::people_rows(app))
                    .collect(),
                },
            ]
        }
    };
    Page {
        id: PEOPLE.into(),
        title: w("cn_people").into(),
        description: w("cn_people_desc").into(),
        sections,
    }
}

fn person(app: &App, id: &str) -> Page {
    let o = get(app, OVERVIEW);
    let p = list(o.as_ref(), "people")
        .into_iter()
        .find(|p| s(p, "id") == Some(id))
        .cloned();
    let name = p
        .as_ref()
        .and_then(|p| s(p, "name"))
        .unwrap_or("?")
        .to_string();
    let is_me = o
        .as_ref()
        .and_then(|o| o.pointer("/me/id"))
        .and_then(Value::as_str)
        == Some(id);
    let sections = match (&o, &p) {
        (None, _) => waiting(app, OVERVIEW),
        (Some(_), None) => vec![note(w("cn_gone").into())],
        (Some(o), Some(p)) => {
            // Devices: one row with how many, opening their own page (0.36.4, A12)
            let n = person_device_rows(o, id).len();
            let devices = vec![page_row(
                w("rd_devices").into(),
                "device",
                format!("{PERSON_DEVICES}{id}"),
                Some(plural("rd_devices_n", n, &[])),
            )];
            // Access: their role, admin, the web page's passphrase, sharing calendar links
            let mut access = Vec::new();
            if !is_me {
                access.push(role_row(app, id, flag(p, "admin")));
                access.push(Row::Toggle {
                    title: w("cn_is_admin").into(),
                    info: Some(w("cn_is_admin_info").into()),
                    key: "admin",
                    on: flag(p, "admin"),
                    summary: Some(w("rd_admin_line").into()),
                });
            }
            if flag(p, "admin") && !is_me {
                access.push(action_with(
                    w("cn_set_pass").into(),
                    "passphrase",
                    Some(w("cn_set_pass_info").into()),
                    Some(
                        w(if flag(p, "hasPassphrase") {
                            "cn_pass_set"
                        } else {
                            "cn_pass_not_set"
                        })
                        .into(),
                    ),
                    false,
                ));
            }
            let mut extra = extras(app, id, &name);
            // Share calendar links goes with Access; the rest (mail backups, music, files waiting) after
            if let Some(pos) = extra.rows.iter().position(|r| {
                matches!(
                    r,
                    Row::Toggle {
                        key: "share_links",
                        ..
                    }
                )
            }) {
                access.push(extra.rows.remove(pos));
            }
            // your own page: Ring one of my phones and the I'm OK check (0.36.4, A5, A6)
            let mut devices = devices;
            if is_me {
                devices.extend(care::own_rows(app));
            }
            let mut out = vec![
                Section {
                    label: None,
                    rows: devices,
                },
                Section {
                    label: Some(w("rd_access").into()),
                    rows: access,
                },
            ];
            // 0.36.2 (K25): Disconnect old ones, when they have many
            if let Some(old) = rest::person_section(app, id) {
                out.push(old);
            }
            if !extra.rows.is_empty() {
                out.push(extra);
            }
            out.push(Section {
                label: None,
                rows: vec![action(w("cn_download_theirs").into(), "download")],
            });
            out
        }
    };
    // the header card's line (0.36.4, A12; the redesign's page 34): "Teen · joined 26 Dec 2026"
    let description = match &p {
        Some(p) => {
            let mut parts = vec![plenty_ui::privacy_pages::role_name(person_role(
                app,
                id,
                flag(p, "admin"),
            ))];
            if let Some(at) = p.get("added").and_then(Value::as_i64).filter(|t| *t > 0) {
                parts.push(fill(
                    "rd_joined_on",
                    &[&medium_date(at, app.sys.offset(at))],
                ));
            }
            parts.join(" · ")
        }
        None => w("rd_person_desc").into(),
    };
    Page {
        id: format!("{PERSON}{id}"),
        title: name,
        description,
        sections,
    }
}

/// Each of a person's devices, with how many apps and when it last synced.
fn person_device_rows(o: &Value, id: &str) -> Vec<Row> {
    list(Some(o), "users")
        .into_iter()
        .find(|u| s(u, "id") == Some(id))
        .map(|u| list(Some(u), "devices"))
        .unwrap_or_default()
        .into_iter()
        .map(|d| {
            let apps = list(Some(d), "apps").len();
            page_row(
                s(d, "name").unwrap_or("?").into(),
                "device",
                format!("{PHONE}{}", s(d, "id").unwrap_or("")),
                Some(format!(
                    "{} · {}",
                    plural("rd_apps_count", apps, &[]),
                    d.get("synced")
                        .and_then(Value::as_i64)
                        .filter(|t| *t > 0)
                        .map_or_else(
                            || w("rd_not_synced_yet").to_string(),
                            |t| fill("rd_synced", &[&ago(Some(t))])
                        )
                )),
            )
        })
        .collect()
}

/// A person's devices (0.36.4, A12): each one, then Add a device.
fn person_devices(app: &App, id: &str) -> Page {
    let o = get(app, OVERVIEW);
    let name = person_name(app, id);
    let sections = match &o {
        None => waiting(app, OVERVIEW),
        Some(o) => {
            let mut rows = person_device_rows(o, id);
            if rows.is_empty() {
                rows.push(Row::Note {
                    text: w("cn_no_devices").into(),
                });
            }
            rows.push(Row::Action {
                title: w("cn_add_phone").into(),
                info: Some(w("cn_add_phone_info").into()),
                id: "add_phone",
                value: None,
                danger: false,
                icon: Some("qr"),
            });
            vec![Section {
                label: Some(w("cn_their_phones").into()),
                rows,
            }]
        }
    };
    Page {
        id: format!("{PERSON_DEVICES}{id}"),
        title: fill("rd_persons_devices", &[&name]),
        description: w("rd_persons_devices_desc").into(),
        sections,
    }
}

/// A person's role, as the server keeps it (Admin or Adult on a server without roles).
fn person_role(app: &App, id: &str, admin: bool) -> Role {
    let kept = get(app, ROLES_PATH);
    let path = format!("/people/{id}");
    let fallback = if admin { "admin" } else { "adult" };
    Role::of(
        kept.as_ref()
            .and_then(|r| r.pointer(&path))
            .and_then(Value::as_str)
            .unwrap_or(fallback),
    )
}

/// A person's role (0.36.0, F1; Adult by default): Admin, Adult, Teen, Child or Carer, picked from one list. A server
/// without roles (before 0.36.0) says nothing, and the row reads Admin or Adult.
fn role_row(app: &App, id: &str, admin: bool) -> Row {
    use plenty_ui::settings::Value as V;
    let kept = get(app, ROLES_PATH);
    let path = format!("/people/{id}");
    let kept = kept.as_ref().and_then(|r| r.pointer(&path));
    let fallback = if admin { "admin" } else { "adult" };
    let chosen = kept.and_then(Value::as_str).unwrap_or(fallback);
    // Plenty Core 0.35.0's roles and their names, in its order; Guest only once the server has guests (or when it's
    // already someone's role)
    let picked = Role::of(chosen);
    let hello = app.home.borrow().hello.clone();
    let features = hello.as_ref().and_then(|h| h.get("features"));
    let guests = features
        .and_then(Value::as_array)
        .is_some_and(|f| f.iter().any(|x| x.as_str() == Some("guests")));
    Row::Choice {
        title: w("rd_role").into(),
        info: Some(w("rd_role_info").into()),
        key: "person_role",
        options: Role::ALL
            .into_iter()
            .filter(|r| guests || *r != Role::Guest || *r == picked)
            .map(|r| {
                (
                    V::Text(r.id().into()),
                    plenty_ui::privacy_pages::role_name(r),
                )
            })
            .collect(),
        chosen: V::Text(picked.id().into()),
    }
}

/// Waiting for you (0.36.0, F6 and Declan's feedback 8): what teens and children asked for, newest first, waiting
/// ones at the top. Tapping one that's waiting allows or refuses it.
fn requests(app: &App) -> Page {
    let l = get(app, REQUESTS_PATH);
    let sections = match &l {
        None => waiting(app, REQUESTS_PATH),
        Some(l) => {
            let rows: Vec<Row> = list(Some(l), "requests")
                .into_iter()
                .map(|x| {
                    let who = s(x, "name").unwrap_or("?");
                    let what = s(x, "what").unwrap_or("");
                    let state = match s(x, "status") {
                        Some("waiting") => "rd_request_waiting",
                        Some("allowed") => "rd_request_allowed",
                        _ => "rd_request_refused",
                    };
                    action_with(
                        fill("rd_request_title", &[who, what]),
                        "request",
                        Some(ago(x.get("at").and_then(Value::as_i64))),
                        Some(w(state).into()),
                        false,
                    )
                })
                .collect();
            vec![Section {
                label: None,
                rows: if rows.is_empty() {
                    vec![Row::Note {
                        text: w("rd_requests_none").into(),
                    }]
                } else {
                    rows
                },
            }]
        }
    };
    Page {
        id: REQUESTS.into(),
        title: w("rd_requests").into(),
        description: w("rd_requests_desc").into(),
        sections,
    }
}

/// A request was tapped: Allow or Refuse, while it's waiting.
fn request_answer(app: &Rc<App>, r: usize) {
    let l = app.admin.borrow().data.get(REQUESTS_PATH).cloned();
    let Some(x) = list(l.as_ref(), "requests").get(r).copied().cloned() else {
        return;
    };
    if s(&x, "status") != Some("waiting") {
        return;
    }
    let rid = s(&x, "id").unwrap_or("").to_string();
    let who = s(&x, "name").unwrap_or("?");
    let what = s(&x, "what").unwrap_or("");
    let title = fill("rd_request_title", &[who, what]);
    let answer = |how: &'static str, rid: String| -> dialog::Then {
        Box::new(move |app: &Rc<App>| {
            change(
                app,
                "POST",
                format!("{REQUESTS_PATH}/{rid}/{how}"),
                None,
                &[REQUESTS_PATH, HEALTH_PATH],
                |_, _| {},
            );
        })
    };
    dialog::choose(
        app,
        title,
        w("rd_request_sure").into(),
        vec![
            (
                w("rd_request_allow").into(),
                w("rd_request_allow_info").into(),
                false,
                answer("allow", rid.clone()),
            ),
            (
                w("rd_request_refuse").into(),
                w("rd_request_refuse_info").into(),
                true,
                answer("refuse", rid),
            ),
        ],
    );
}

/// Where the action row `want` is on `page` (its section and row), if it's there.
fn action_at(page: &Page, want: &str) -> Option<(usize, usize)> {
    for (s_, sec) in page.sections.iter().enumerate() {
        for (r, row) in sec.rows.iter().enumerate() {
            if matches!(row, Row::Action { id, .. } if *id == want) {
                return Some((s_, r));
            }
        }
    }
    None
}

/// A person's or a device's header card shortcuts (Plenty Core 0.34.8's HeaderCard; the Carry list's row 54), the
/// likely job first, each one a row already on the page: a person's Ring (when it's there), Devices and Shares (when
/// it's there; 0.36.4, A12); a device's Rename and Disconnect (Disconnect only for a device that isn't this one).
fn header_shortcuts(page: &Page, person: bool) -> Vec<(String, &'static str, &'static str)> {
    let has = |want: &str| action_at(page, want).is_some();
    let mut out = Vec::new();
    if person {
        // nothing until the person's page has loaded (its rows are there)
        if !has("download") {
            return out;
        }
        // 0.36.4 (A12; the redesign's page 34): Ring first when it's there, then Devices and Shares
        let opens_ring = page
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .any(|r| matches!(r, Row::Page { page, .. } if page == care::RING));
        if opens_ring {
            out.push((w("rd_sc_ring").to_string(), "bell", "ring"));
        }
        out.push((w("rd_sc_devices").to_string(), "device", "devices"));
        if has("shares") {
            out.push((w("rd_sc_shares").to_string(), "share", "shares"));
        }
    } else {
        if has("rename") {
            out.push((w("cn_rename").to_string(), "edit", "rename"));
        }
        if has("remove") {
            out.push((w("rd_sc_disconnect").to_string(), "close", "remove"));
        }
    }
    out
}

/// A header card shortcut tapped: the same as its row (or, for a person's Rename, the ⋮'s Rename).
pub fn header_shortcut(app: &Rc<App>, want: &str) {
    let mut found = None;
    if let Some(page) = app.admin.borrow().shown.as_ref() {
        found = action_at(page, want);
    }
    match found {
        Some((s_, r)) => tapped(app, s_, r),
        // your own Ring one of my phones
        None if want == "ring" => open(app, care::RING.to_string()),
        // a person's Devices: their own page
        None if want == "devices" => {
            if let Some(id) = top(app).strip_prefix(PERSON) {
                open(app, format!("{PERSON_DEVICES}{id}"));
            }
        }
        None if want == "rename" => {
            let page = top(app);
            act(app, &page, "rename", 0, 0);
        }
        None => {}
    }
}

/// ⋮ on an admin page: its own actions (a person: Rename, and Remove in red unless it's you).
pub fn menu_items(app: &App) -> Vec<(String, bool, &'static str)> {
    let page = top(app);
    let Some(id) = page.strip_prefix(PERSON) else {
        return Vec::new();
    };
    let o = app.admin.borrow().data.get(OVERVIEW).cloned();
    let is_me = o
        .as_ref()
        .and_then(|o| o.pointer("/me/id"))
        .and_then(Value::as_str)
        == Some(id);
    // your own page: Rename is the top bar's pencil instead (you can't remove yourself; a menu of one isn't a menu)
    if is_me {
        return Vec::new();
    }
    let name = person_name(app, id);
    let mut items = vec![(w("cn_rename").to_string(), false, "rename")];
    // 0.36.7: a welcome pack for someone already here, so another phone of theirs opens on their welcome
    if rest::more::has_pack_for_someone(app) {
        items.push((w("rd_welcome_pack").to_string(), false, "pack"));
    }
    items.push((fill("rd_remove_person", &[&name]), true, "remove"));
    items
}

/// Whether the page on top is your own person page (Rename in the top bar).
fn own_page(app: &App) -> bool {
    let page = top(app);
    let Some(id) = page.strip_prefix(PERSON) else {
        return false;
    };
    let o = app.admin.borrow().data.get(OVERVIEW).cloned();
    o.as_ref()
        .and_then(|o| o.pointer("/me/id"))
        .and_then(Value::as_str)
        == Some(id)
}

/// A top-bar action on the page on top (your own page's Rename).
pub fn top_action(app: &Rc<App>, id: &str) {
    if id == "rename" && own_page(app) {
        let page = top(app);
        act(app, &page, "rename", 0, 0);
    }
}

/// One of ⋮'s actions was picked.
pub fn menu_picked(app: &Rc<App>, i: usize) {
    let items = menu_items(app);
    if let Some((_, _, id)) = items.get(i) {
        let page = top(app);
        act(app, &page, id, 0, 0);
    }
}

/// What the web page shows under each person: whether they may share calendar links, their Mail settings backups
/// (never what's in them, with Delete), who they are on the music servers, and files waiting for them.
fn extras(app: &App, id: &str, _name: &str) -> Section {
    let users = get(app, USERS);
    let Some(u) = list(users.as_ref(), "users")
        .into_iter()
        .find(|u| s(u, "id") == Some(id))
        .cloned()
    else {
        return Section {
            label: None,
            rows: waiting(app, USERS)
                .into_iter()
                .flat_map(|s| s.rows)
                .collect(),
        };
    };
    let mut rows = vec![Row::Toggle {
        title: w("cn_share_links").into(),
        info: Some(w("cn_share_links_info").into()),
        key: "share_links",
        on: u
            .get("shareLinks")
            .is_none_or(|v| v.as_bool().unwrap_or(false)),
        summary: None,
    }];
    for b in list(Some(&u), "mailBackups") {
        let mut parts = vec![
            s(b, "phone").map_or_else(|| w("cn_a_phone").to_string(), str::to_string),
            fill("cn_made_when", &[&ago(b.get("at").and_then(Value::as_i64))]),
        ];
        if let Some(n) = b.get("accounts").and_then(Value::as_u64) {
            parts.push(plural("cn_accounts", n as usize, &[]));
        }
        parts.push(w("cn_mail_locked").into());
        rows.push(action_with(
            w("cn_mail_backup").into(),
            "mail_backup",
            Some(parts.join(" · ")),
            None,
            false,
        ));
    }
    for l in list(u.get("music"), "links") {
        rows.push(Row::Note {
            text: fill(
                "cn_music_is",
                &[s(l, "server").unwrap_or("?"), s(l, "user").unwrap_or("?")],
            ),
        });
    }
    if let Some(pc) = u.get("parcels") {
        let n = pc.get("waiting").and_then(Value::as_u64).unwrap_or(0) as usize;
        if n > 0 {
            let bytes = pc.get("waitingBytes").and_then(Value::as_i64).unwrap_or(0);
            rows.push(Row::Note {
                text: plural("cn_parcels_waiting", n, &[&size(bytes)]),
            });
        }
    }
    Section { label: None, rows }
}

fn deleted_on(app: &App, at: Option<i64>) -> String {
    match at.filter(|t| *t > 0) {
        Some(t) => fill("cn_bin_deleted_on", &[&medium_date(t, app.sys.offset(t))]),
        None => w("cn_bin_kept").into(),
    }
}

fn bin(app: &App) -> Page {
    let o = get(app, OVERVIEW);
    let sections = match &o {
        None => waiting(app, OVERVIEW),
        Some(o) => {
            let rows: Vec<Row> = list(Some(o), "removed")
                .into_iter()
                .map(|p| {
                    page_row(
                        s(p, "name").unwrap_or("?").into(),
                        "person",
                        format!("{BIN_PERSON}{}", s(p, "id").unwrap_or("")),
                        Some(deleted_on(app, p.get("deleteAt").and_then(Value::as_i64))),
                    )
                })
                .collect();
            vec![
                Section {
                    label: None,
                    rows: if rows.is_empty() {
                        vec![Row::Note {
                            text: w("cn_bin_empty").into(),
                        }]
                    } else {
                        rows
                    },
                },
                note(w("cn_bin_note").into()),
            ]
        }
    };
    Page {
        id: BIN.into(),
        title: w("cn_bin").into(),
        description: w("cn_bin_desc").into(),
        sections,
    }
}

fn bin_person(app: &App, id: &str) -> Page {
    let o = get(app, OVERVIEW);
    let p = list(o.as_ref(), "removed")
        .into_iter()
        .find(|p| s(p, "id") == Some(id))
        .cloned();
    let name = p
        .as_ref()
        .and_then(|p| s(p, "name"))
        .unwrap_or("?")
        .to_string();
    let at = p
        .as_ref()
        .and_then(|p| p.get("deleteAt"))
        .and_then(Value::as_i64)
        .filter(|t| *t > 0);
    let sections = match (&o, &p) {
        (None, _) => waiting(app, OVERVIEW),
        (Some(_), None) => vec![note(w("cn_bin_empty").into())],
        (Some(_), Some(_)) => vec![
            Section {
                label: None,
                rows: vec![
                    Row::Note {
                        text: deleted_on(app, at),
                    },
                    action(w("cn_download_theirs").into(), "download"),
                    action_with(
                        w("cn_bin_back").into(),
                        "back",
                        Some(w("cn_bin_back_info").into()),
                        None,
                        false,
                    ),
                    if at.is_some() {
                        action(w("cn_bin_keep").into(), "keep")
                    } else {
                        action(w("cn_bin_delete_later").into(), "delete_later")
                    },
                ],
            },
            Section {
                label: None,
                rows: vec![action_with(
                    w("cn_bin_delete_now").into(),
                    "delete_now",
                    None,
                    None,
                    true,
                )],
            },
        ],
    };
    Page {
        id: format!("{BIN_PERSON}{id}"),
        title: name,
        description: w("cn_bin_person_desc").into(),
        sections,
    }
}

fn phones(app: &App) -> Page {
    let o = get(app, OVERVIEW);
    let sections = match &o {
        None => waiting(app, OVERVIEW),
        Some(o) => {
            let rows: Vec<Row> = list(Some(o), "users")
                .into_iter()
                .flat_map(|u| list(Some(u), "devices").into_iter().map(move |d| (u, d)))
                .map(|(u, d)| {
                    let apps: Vec<String> = list(Some(d), "apps")
                        .into_iter()
                        .filter_map(|a| s(a, "app"))
                        .map(short_name)
                        .collect();
                    page_row(
                        fill(
                            "rd_whose_phone",
                            &[s(u, "name").unwrap_or(""), s(d, "name").unwrap_or("?")],
                        ),
                        "",
                        format!("{PHONE}{}", s(d, "id").unwrap_or("")),
                        Some(apps.join(", ")),
                    )
                })
                .collect();
            vec![
                Section {
                    label: None,
                    rows: if rows.is_empty() {
                        vec![Row::Note {
                            text: w("cn_no_devices").into(),
                        }]
                    } else {
                        rows
                    },
                },
                Section {
                    label: None,
                    rows: vec![action_with(
                        w("cn_add_phone").into(),
                        "add_phone",
                        Some(w("cn_add_phone_info").into()),
                        None,
                        false,
                    )],
                },
            ]
        }
    };
    Page {
        id: PHONES.into(),
        title: w("cn_phones").into(),
        description: w("cn_phones_desc").into(),
        sections,
    }
}

fn phone(app: &App, id: &str) -> Page {
    let o = get(app, OVERVIEW);
    let d = list(o.as_ref(), "users")
        .into_iter()
        .flat_map(|u| list(Some(u), "devices"))
        .find(|d| s(d, "id") == Some(id))
        .cloned();
    let name = d
        .as_ref()
        .and_then(|d| s(d, "name"))
        .unwrap_or("?")
        .to_string();
    // the phone you're holding (the server says, by any of its apps): not offered for removing
    let me = app.phone.as_ref().and_then(|p| p.client.device_id());
    let mine = d.as_ref().is_some_and(|d| {
        flag(d, "here")
            || list(Some(d), "apps")
                .into_iter()
                .any(|a| s(a, "device").map(str::to_string) == me)
    });
    let sections = match (&o, &d) {
        (None, _) => waiting(app, OVERVIEW),
        (Some(_), None) => vec![note(w("cn_gone").into())],
        (Some(_), Some(d)) => {
            let apps: Vec<Row> = list(Some(d), "apps")
                .into_iter()
                .map(|a| {
                    let id = s(a, "app").unwrap_or("?");
                    let short = id.rsplit('.').next().unwrap_or(id);
                    let name = app_name(id);
                    let version = s(a, "version").unwrap_or("");
                    // the server's time, or (the phone you're holding) the app's own: Restock syncs with the
                    // Restock inside the server, so only the phone knows when
                    let synced = a
                        .get("synced")
                        .and_then(Value::as_i64)
                        .filter(|t| *t > 0)
                        .or_else(|| {
                            mine.then(|| crate::home::last_sync_here(app, short))
                                .filter(|t| *t > 0)
                        });
                    let text = match synced {
                        Some(t) => fill("cn_app_synced", &[&name, version, &ago(Some(t))]),
                        None if short == "restock" => fill("rd_app_restock_own", &[&name, version]),
                        None => fill("rd_app_not_synced", &[&name, version]),
                    };
                    Row::Note { text }
                })
                .collect();
            let mut out = vec![
                Section {
                    label: None,
                    rows: vec![
                        value_row(
                            w("cn_last_seen").into(),
                            ago(d.get("seen").and_then(Value::as_i64)),
                        ),
                        action_with(
                            w("cn_rename").into(),
                            "rename",
                            None,
                            Some(name.clone()),
                            false,
                        ),
                    ],
                },
                Section {
                    label: Some(w("cn_apps_on_it").into()),
                    rows: if apps.is_empty() {
                        vec![Row::Note {
                            text: w("cn_no_apps").into(),
                        }]
                    } else {
                        apps
                    },
                },
            ];
            if !mine {
                out.push(Section {
                    label: None,
                    rows: vec![action_with(
                        w("cn_remove_phone").into(),
                        "remove",
                        None,
                        None,
                        true,
                    )],
                });
            }
            out
        }
    };
    Page {
        id: format!("{PHONE}{id}"),
        title: name,
        description: w("cn_phone_desc").into(),
        sections,
    }
}

fn person_me_name(app: &App) -> String {
    app.admin
        .borrow()
        .data
        .get(OVERVIEW)
        .and_then(|o| o.pointer("/me/name"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn music_data(app: &App) -> Value {
    app.admin
        .borrow()
        .data
        .get(MUSIC_PATH)
        .cloned()
        .unwrap_or(Value::Null)
}

fn music_patch(app: &Rc<App>, body: Value) {
    change(
        app,
        "PATCH",
        MUSIC_PATH.into(),
        Some(body),
        &[MUSIC_PATH],
        |_, _| {},
    );
}

fn request_state(status: Option<&str>) -> String {
    match status {
        Some("waiting") => w("cn_request_waiting").into(),
        Some("refused") => w("cn_request_refused").into(),
        Some("added") | Some("sent") => w("cn_request_added").into(),
        Some("failed") => w("cn_request_failed").into(),
        other => other.unwrap_or("").into(),
    }
}

/// Music (Plenty Music): requests through Lidarr, Music Assistant's speakers, the household's music servers,
/// Odesli links.
fn music(app: &App) -> Page {
    use plenty_ui::settings::Value as V;
    let m = get(app, MUSIC_PATH);
    let mut sections = Vec::new();
    match &m {
        None => sections.extend(waiting(app, MUSIC_PATH)),
        Some(m) => {
            match m.get("lidarr").filter(|l| !l.is_null()) {
                None => sections.push(Section {
                    label: Some(w("cn_lidarr").into()),
                    rows: vec![
                        Row::Note {
                            text: w("cn_lidarr_desc").into(),
                        },
                        action(w("cn_lidarr_connect").into(), "lidarr_connect"),
                    ],
                }),
                Some(l) => {
                    let ch = l.get("choices").cloned().unwrap_or(Value::Null);
                    let mut rows = vec![Row::Note {
                        text: match s(&ch, "error") {
                            Some(e) => fill("cn_failed", &[e]),
                            None => fill(
                                "cn_lidarr_connected",
                                &[s(l, "version").unwrap_or(""), s(l, "url").unwrap_or("")],
                            ),
                        },
                    }];
                    let roots: Vec<String> = list(Some(&ch), "roots")
                        .into_iter()
                        .filter_map(|r| s(r, "path").map(str::to_string))
                        .collect();
                    if let Some(first) = roots.first().cloned() {
                        rows.push(Row::Choice {
                            title: w("cn_lidarr_root").into(),
                            info: None,
                            key: "lidarr_root",
                            options: roots
                                .iter()
                                .map(|r| (V::Text(r.clone()), r.clone()))
                                .collect(),
                            chosen: V::Text(s(l, "rootFolder").map_or(first, str::to_string)),
                        });
                    }
                    let quality: Vec<(i64, String)> = list(Some(&ch), "quality")
                        .into_iter()
                        .filter_map(|q| {
                            q.get("id").and_then(Value::as_i64).map(|id| {
                                (
                                    id,
                                    s(q, "name").map_or_else(|| id.to_string(), str::to_string),
                                )
                            })
                        })
                        .collect();
                    if let Some((first, _)) = quality.first() {
                        rows.push(Row::Choice {
                            title: w("cn_lidarr_quality").into(),
                            info: None,
                            key: "lidarr_quality",
                            options: quality
                                .iter()
                                .map(|(id, n)| (V::Int(*id), n.clone()))
                                .collect(),
                            chosen: V::Int(
                                l.get("qualityProfileId")
                                    .and_then(Value::as_i64)
                                    .unwrap_or(*first),
                            ),
                        });
                    }
                    let meta: Vec<(i64, String)> = list(Some(&ch), "metadata")
                        .into_iter()
                        .filter_map(|q| {
                            let albums: Vec<&str> = list(Some(q), "albums")
                                .into_iter()
                                .filter_map(Value::as_str)
                                .collect();
                            let id = q.get("id").and_then(Value::as_i64)?;
                            let mut name =
                                s(q, "name").map_or_else(|| id.to_string(), str::to_string);
                            if !albums.is_empty() {
                                name = format!("{name} ({})", albums.join(", "));
                            }
                            Some((id, name))
                        })
                        .collect();
                    if let Some((first, _)) = meta.first() {
                        rows.push(Row::Choice {
                            title: w("cn_lidarr_metadata").into(),
                            info: None,
                            key: "lidarr_metadata",
                            options: meta
                                .iter()
                                .map(|(id, n)| (V::Int(*id), n.clone()))
                                .collect(),
                            chosen: V::Int(
                                l.get("metadataProfileId")
                                    .and_then(Value::as_i64)
                                    .unwrap_or(*first),
                            ),
                        });
                    }
                    rows.push(toggle(
                        w("cn_lidarr_approval"),
                        w("cn_lidarr_approval_info"),
                        "lidarr_approval",
                        flag(l, "approval"),
                    ));
                    rows.push(toggle(
                        w("cn_lidarr_whole"),
                        w("cn_lidarr_whole_info"),
                        "lidarr_whole",
                        flag(l, "wholeArtist"),
                    ));
                    rows.push(Row::Note {
                        text: w("cn_lidarr_note").into(),
                    });
                    rows.push(action_with(
                        w("cn_lidarr_disconnect").into(),
                        "lidarr_disconnect",
                        None,
                        None,
                        true,
                    ));
                    sections.push(Section {
                        label: Some(w("cn_lidarr").into()),
                        rows,
                    });
                    let requests: Vec<Row> = list(Some(m), "requests")
                        .into_iter()
                        .map(|r| {
                            let title = fill(
                                "cn_request_title",
                                &[s(r, "title").unwrap_or("?"), s(r, "artist").unwrap_or("?")],
                            );
                            let at = r.get("at").and_then(|v| {
                                v.as_i64()
                                    .or_else(|| v.as_str().and_then(|t| t.parse().ok()))
                            });
                            let line = [
                                s(r, "kind").map(str::to_string),
                                s(r, "who").map(str::to_string),
                                Some(ago(at)),
                                Some(request_state(s(r, "status"))),
                                s(r, "message").map(str::to_string),
                            ]
                            .into_iter()
                            .flatten()
                            .collect::<Vec<_>>()
                            .join(" · ");
                            if s(r, "status") == Some("waiting") {
                                action_with(
                                    title,
                                    "request",
                                    None,
                                    Some(request_state(Some("waiting"))),
                                    false,
                                )
                            } else {
                                Row::Note {
                                    text: format!("{title}\n{line}"),
                                }
                            }
                        })
                        .collect();
                    sections.push(Section {
                        label: Some(w("cn_requests").into()),
                        rows: if requests.is_empty() {
                            vec![Row::Note {
                                text: w("cn_requests_none").into(),
                            }]
                        } else {
                            requests
                        },
                    });
                }
            }
            // Music Assistant: its speakers for every phone (or the people picked)
            let ma = m.get("musicAssistant").filter(|x| !x.is_null()).cloned();
            let mut ma_rows = vec![
                Row::Note {
                    text: match &ma {
                        Some(ma) => fill("cn_ma_shared", &[s(ma, "url").unwrap_or("")]),
                        None => w("cn_ma_desc").into(),
                    },
                },
                action(
                    w(if ma.is_some() {
                        "cn_ma_change"
                    } else {
                        "cn_ma_connect"
                    })
                    .into(),
                    "ma_connect",
                ),
            ];
            if let Some(ma) = &ma {
                let access = ma.get("access");
                let everyone = access
                    .and_then(|a| a.get("everyone"))
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let picked: Vec<&str> = list(access, "people")
                    .into_iter()
                    .filter_map(Value::as_str)
                    .collect();
                ma_rows.push(toggle(
                    w("cn_ma_everyone"),
                    w("cn_ma_everyone_info"),
                    "ma_everyone",
                    everyone,
                ));
                if !everyone {
                    for p in list(get(app, OVERVIEW).as_ref(), "people") {
                        let Some(id) = s(p, "id") else { continue };
                        ma_rows.push(Row::Toggle {
                            title: s(p, "name").unwrap_or("?").into(),
                            info: None,
                            key: "ma_person",
                            on: picked.contains(&id),
                            summary: None,
                        });
                    }
                }
                ma_rows.push(action_with(
                    w("cn_ma_stop").into(),
                    "ma_stop",
                    None,
                    None,
                    true,
                ));
            }
            sections.push(Section {
                label: Some(w("cn_ma").into()),
                rows: ma_rows,
            });
            sections.extend(music_servers(app, m));
            // Odesli: one key for the household's "open in other apps" lookups
            let odesli = flag(m, "odesli");
            let mut od = vec![
                Row::Note {
                    text: w("cn_odesli_desc").into(),
                },
                action_with(
                    w("cn_odesli_key").into(),
                    "odesli_key",
                    None,
                    Some(
                        w(if odesli {
                            "cn_key_set"
                        } else {
                            "cn_key_not_set"
                        })
                        .into(),
                    ),
                    false,
                ),
            ];
            if odesli {
                od.push(action_with(
                    w("cn_odesli_remove").into(),
                    "odesli_remove",
                    None,
                    None,
                    true,
                ));
            }
            sections.push(Section {
                label: Some(w("cn_odesli").into()),
                rows: od,
            });
        }
    }
    Page {
        id: MUSIC.into(),
        title: w("cn_music").into(),
        description: w("cn_music_desc").into(),
        sections,
    }
}

/// The household's music servers (Jellyfin or Emby): Quick Connect, "Let people pick who they are", and who's who.
fn music_servers(app: &App, m: &Value) -> Vec<Section> {
    use plenty_ui::settings::Value as V;
    let people = list(get(app, OVERVIEW).as_ref(), "people")
        .into_iter()
        .cloned()
        .collect::<Vec<_>>();
    let servers = list(Some(m), "servers");
    let mut out = vec![Section {
        label: Some(w("cn_music_servers").into()),
        rows: vec![
            Row::Note {
                text: w("cn_music_servers_desc").into(),
            },
            Row::Action {
                title: w(if servers.is_empty() {
                    "cn_music_server_add"
                } else {
                    "cn_music_server_add_more"
                })
                .into(),
                info: None,
                id: "music_server_add",
                value: None,
                danger: false,
                icon: Some("server"),
            },
        ],
    }];
    for x in servers {
        let name = s(x, "name").unwrap_or("?");
        let emby = s(x, "kind") == Some("emby");
        let mut parts = vec![w(if emby { "cn_emby" } else { "cn_jellyfin" }).to_string()];
        for k in ["url", "awayUrl"] {
            if let Some(v) = s(x, k) {
                parts.push(v.into());
            }
        }
        if let Some(v) = s(x, "version") {
            parts.push(fill("cn_version_n", &[v]));
        }
        let mut rows = vec![
            Row::Note {
                text: parts.join(" · "),
            },
            Row::Note {
                text: match s(x, "error") {
                    Some(e) => fill("cn_failed", &[e]),
                    None => w(if emby {
                        "cn_music_emby_password"
                    } else if flag(x, "quickConnect") {
                        "cn_music_qc_on"
                    } else {
                        "cn_music_qc_off"
                    })
                    .into(),
                },
            },
            toggle(
                w("cn_music_self_pick"),
                w("cn_music_self_pick_info"),
                "music_self_pick",
                flag(x, "selfPick"),
            ),
        ];
        let users: Vec<(String, String)> = list(Some(x), "users")
            .into_iter()
            .filter_map(|u| {
                s(u, "id").map(|id| (id.to_string(), s(u, "name").unwrap_or(id).to_string()))
            })
            .collect();
        for p in &people {
            let Some(pid) = s(p, "id") else { continue };
            let mut options = vec![(V::Text(String::new()), w("cn_music_not_picked").to_string())];
            options.extend(users.iter().map(|(id, n)| (V::Text(id.clone()), n.clone())));
            let linked = x
                .get("links")
                .and_then(|l| l.get(pid))
                .and_then(|l| s(l, "id"))
                .unwrap_or("")
                .to_string();
            rows.push(Row::Choice {
                title: s(p, "name").unwrap_or("?").into(),
                info: None,
                key: "music_link",
                options,
                chosen: V::Text(linked),
            });
        }
        rows.push(action(
            fill("cn_music_server_change", &[name]),
            "music_server_change",
        ));
        rows.push(action_with(
            w("cn_music_server_remove").into(),
            "music_server_remove",
            None,
            None,
            true,
        ));
        out.push(Section {
            label: Some(fill("cn_music_whos_who", &[name])),
            rows,
        });
    }
    out
}

/// The music server whose section is `s_` (each server's section is labelled with its name).
fn music_server_at(app: &App, s_: usize) -> Option<Value> {
    let label = app
        .admin
        .borrow()
        .shown
        .as_ref()?
        .sections
        .get(s_)?
        .label
        .clone()?;
    let m = music_data(app);
    list(Some(&m), "servers")
        .into_iter()
        .find(|x| fill("cn_music_whos_who", &[s(x, "name").unwrap_or("?")]) == label)
        .cloned()
}

/// Who someone is on a music server: row `r` of the server's section is a person (after its three first rows).
fn music_link(app: &Rc<App>, s_: usize, r: usize, user: &str) {
    let Some(x) = music_server_at(app, s_) else {
        return;
    };
    let o = app.admin.borrow().data.get(OVERVIEW).cloned();
    let Some(pid) = r
        .checked_sub(3)
        .and_then(|i| list(o.as_ref(), "people").get(i).copied())
        .and_then(|p| s(p, "id").map(str::to_string))
    else {
        return;
    };
    let id = s(&x, "id").unwrap_or("").to_string();
    let v = if user.is_empty() {
        Value::Null
    } else {
        json!(user)
    };
    change(
        app,
        "PATCH",
        format!("{MUSIC_PATH}/servers/{id}"),
        Some(json!({ "links": { pid: v } })),
        &[MUSIC_PATH],
        |_, _| {},
    );
}

fn music_toggled(app: &Rc<App>, key: &str, s_: usize, r: usize, on: bool) {
    let m = music_data(app);
    let access = m
        .get("musicAssistant")
        .and_then(|x| x.get("access"))
        .cloned();
    let picked: Vec<String> = list(access.as_ref(), "people")
        .into_iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    match key {
        "lidarr_approval" => music_patch(app, json!({ "approval": on })),
        "lidarr_whole" => music_patch(app, json!({ "wholeArtist": on })),
        "ma_everyone" => {
            let o = app.admin.borrow().data.get(OVERVIEW).cloned();
            let people: Vec<String> = if !on && picked.is_empty() {
                list(o.as_ref(), "people")
                    .into_iter()
                    .filter_map(|p| s(p, "id").map(str::to_string))
                    .collect()
            } else {
                picked
            };
            music_patch(
                app,
                json!({ "maAccess": { "everyone": on, "people": people } }),
            );
        }
        "ma_person" => {
            let Some(Row::Toggle { title, .. }) = row_at(app, s_, r) else {
                return;
            };
            let o = app.admin.borrow().data.get(OVERVIEW).cloned();
            let Some(id) = list(o.as_ref(), "people")
                .into_iter()
                .find(|p| s(p, "name") == Some(title.as_str()))
                .and_then(|p| s(p, "id").map(str::to_string))
            else {
                return;
            };
            let mut people = picked;
            people.retain(|p| *p != id);
            if on {
                people.push(id);
            }
            music_patch(app, json!({ "maAccess": { "people": people } }));
        }
        "music_self_pick" => {
            if let Some(x) = music_server_at(app, s_) {
                let id = s(&x, "id").unwrap_or("").to_string();
                change(
                    app,
                    "PATCH",
                    format!("{MUSIC_PATH}/servers/{id}"),
                    Some(json!({ "selfPick": on })),
                    &[MUSIC_PATH],
                    |_, _| {},
                );
            }
        }
        _ => {}
    }
}

fn music_act(app: &Rc<App>, id: &str, s_: usize, r: usize) {
    let m = music_data(app);
    match id {
        "lidarr_connect" => form(
            app,
            w("cn_lidarr_connect").into(),
            None,
            vec![
                Field {
                    help: w("cn_lidarr_url_help").into(),
                    ..Field::new("url", w("cn_lidarr_url").into())
                },
                Field {
                    help: w("cn_lidarr_key_help").into(),
                    secret: true,
                    ..Field::new("key", w("cn_api_key").into())
                },
            ],
            w("cn_connect").into(),
            call("PUT", format!("{MUSIC_PATH}/lidarr"), &[MUSIC_PATH]),
            |v| json!({ "url": v.first(), "key": v.get(1) }),
            |_, _| {},
        ),
        "lidarr_disconnect" => dialog::ask(
            app,
            w("cn_lidarr_disconnect_title").into(),
            w("cn_lidarr_disconnect_sure").into(),
            w("cn_ha_disconnect").into(),
            true,
            |app| {
                change(
                    app,
                    "DELETE",
                    format!("{MUSIC_PATH}/lidarr"),
                    None,
                    &[MUSIC_PATH],
                    |_, _| {},
                )
            },
            |_| {},
        ),
        "request" => {
            let Some(req) = list(Some(&m), "requests").get(r).copied().cloned() else {
                return;
            };
            let title = fill(
                "cn_request_title",
                &[
                    s(&req, "title").unwrap_or("?"),
                    s(&req, "artist").unwrap_or("?"),
                ],
            );
            let at = req.get("at").and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_str().and_then(|t| t.parse().ok()))
            });
            let line = [
                s(&req, "kind").map(str::to_string),
                s(&req, "who").map(str::to_string),
                Some(ago(at)),
                Some(request_state(s(&req, "status"))),
                s(&req, "message").map(str::to_string),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
            let rid = s(&req, "id").unwrap_or("").to_string();
            let rid2 = rid.clone();
            dialog::choose(
                app,
                title,
                line,
                vec![
                    (
                        w("cn_request_approve").into(),
                        String::new(),
                        false,
                        Box::new(move |app: &Rc<App>| {
                            change(
                                app,
                                "POST",
                                format!("{MUSIC_PATH}/requests/{rid}/approve"),
                                None,
                                &[MUSIC_PATH],
                                |_, _| {},
                            )
                        }),
                    ),
                    (
                        w("cn_request_refuse").into(),
                        String::new(),
                        true,
                        Box::new(move |app: &Rc<App>| {
                            change(
                                app,
                                "POST",
                                format!("{MUSIC_PATH}/requests/{rid2}/refuse"),
                                None,
                                &[MUSIC_PATH],
                                |_, _| {},
                            )
                        }),
                    ),
                ],
            );
        }
        "ma_connect" => {
            let ma = m.get("musicAssistant").filter(|x| !x.is_null()).cloned();
            let set = ma.is_some();
            form(
                app,
                w(if set { "cn_ma_change" } else { "cn_ma_connect" }).into(),
                Some(w("cn_ma_own_user").into()),
                vec![
                    Field {
                        initial: ma
                            .as_ref()
                            .and_then(|x| s(x, "url"))
                            .unwrap_or("http://homeassistant.local:8095")
                            .into(),
                        help: w("cn_ma_url_help").into(),
                        ..Field::new("url", w("cn_ma_url").into())
                    },
                    Field {
                        help: w(if set {
                            "cn_ma_token_keep"
                        } else {
                            "cn_ma_token_help"
                        })
                        .into(),
                        secret: true,
                        optional: set,
                        ..Field::new("token", w("cn_token").into())
                    },
                ],
                w(if set { "cn_save" } else { "cn_connect" }).into(),
                call("PUT", format!("{MUSIC_PATH}/assistant"), &[MUSIC_PATH])
                    .codes(vec![("ma-token", "token"), ("ma", "url")]),
                |v| json!({ "url": v.first(), "token": v.get(1) }),
                |app, out| {
                    let n = out.get("players").and_then(Value::as_u64).unwrap_or(0) as usize;
                    say(app, &plural("cn_ma_speakers", n, &[]));
                },
            );
        }
        "ma_stop" => dialog::ask(
            app,
            w("cn_ma_stop_title").into(),
            w("cn_ma_stop_sure").into(),
            w("cn_ma_stop").into(),
            true,
            |app| {
                change(
                    app,
                    "DELETE",
                    format!("{MUSIC_PATH}/assistant"),
                    None,
                    &[MUSIC_PATH],
                    |_, _| {},
                )
            },
            |_| {},
        ),
        "music_server_add" => dialog::choose(
            app,
            w("cn_music_server_add").into(),
            w("cn_music_kind").into(),
            vec![
                (
                    w("cn_jellyfin").into(),
                    w("cn_jellyfin_info").into(),
                    false,
                    Box::new(|app: &Rc<App>| music_server_form(app, None, "jellyfin")),
                ),
                (
                    w("cn_emby").into(),
                    w("cn_emby_info").into(),
                    false,
                    Box::new(|app: &Rc<App>| music_server_form(app, None, "emby")),
                ),
            ],
        ),
        "music_server_change" => {
            if let Some(x) = music_server_at(app, s_) {
                let kind = s(&x, "kind").unwrap_or("jellyfin").to_string();
                music_server_form(app, Some(x), &kind);
            }
        }
        "music_server_remove" => {
            if let Some(x) = music_server_at(app, s_) {
                let name = s(&x, "name").unwrap_or("?").to_string();
                let id = s(&x, "id").unwrap_or("").to_string();
                dialog::ask(
                    app,
                    fill("cn_music_server_remove_title", &[&name]),
                    w("cn_music_server_remove_sure").into(),
                    w("cn_music_server_remove").into(),
                    true,
                    move |app| {
                        change(
                            app,
                            "DELETE",
                            format!("{MUSIC_PATH}/servers/{id}"),
                            None,
                            &[MUSIC_PATH],
                            |_, _| {},
                        )
                    },
                    |_| {},
                );
            }
        }
        "odesli_key" => form(
            app,
            w("cn_odesli_key").into(),
            None,
            vec![Field {
                help: w("cn_odesli_key_help").into(),
                secret: true,
                ..Field::new("key", w("cn_odesli_key").into())
            }],
            w("cn_save").into(),
            call("PATCH", MUSIC_PATH.into(), &[MUSIC_PATH]).codes(vec![("odesliKey", "key")]),
            |v| json!({ "odesliKey": v.first() }),
            |_, _| {},
        ),
        "odesli_remove" => dialog::ask(
            app,
            w("cn_odesli_remove").into(),
            w("cn_odesli_remove_sure").into(),
            w("cn_odesli_remove").into(),
            true,
            |app| music_patch(app, json!({ "odesliKey": "" })),
            |_| {},
        ),
        _ => {}
    }
}

/// Adding (Jellyfin or Emby first) or changing a music server: one form, the key checked by the server.
fn music_server_form(app: &Rc<App>, x: Option<Value>, kind: &str) {
    let get_s = |k: &str| x.as_ref().and_then(|x| s(x, k)).unwrap_or("").to_string();
    let changing = x.is_some();
    let id = x.as_ref().and_then(|x| s(x, "id")).map(str::to_string);
    let kind = kind.to_string();
    form(
        app,
        if changing {
            fill("cn_music_server_change", &[&get_s("name")])
        } else {
            w("cn_music_server_add").into()
        },
        None,
        vec![
            Field {
                initial: get_s("name"),
                help: w("cn_music_name_help").into(),
                ..Field::new("name", w("cn_server_name").into())
            },
            Field {
                initial: get_s("url"),
                help: w("cn_music_url_help").into(),
                ..Field::new("url", w("cn_music_url").into())
            },
            Field {
                initial: get_s("awayUrl"),
                help: w("cn_music_away_help").into(),
                optional: true,
                ..Field::new("awayUrl", w("cn_music_away_url").into())
            },
            Field {
                help: w(if changing {
                    "cn_music_key_keep"
                } else {
                    "cn_music_key_help"
                })
                .into(),
                secret: true,
                optional: changing,
                ..Field::new("key", w("cn_music_key").into())
            },
        ],
        w(if changing { "cn_save" } else { "cn_connect" }).into(),
        call("PUT", format!("{MUSIC_PATH}/servers"), &[MUSIC_PATH]),
        move |v| json!({ "id": id, "kind": kind, "name": v.first(), "url": v.get(1), "awayUrl": v.get(2), "key": v.get(3) }),
        |_, _| {},
    );
}

// ---- Restock: its phones (the rest, shop data, settings and moving, is on the web page)

fn restock_name(p: &Value) -> String {
    s(p, "label")
        .filter(|l| !l.trim().is_empty())
        .or_else(|| s(p, "name"))
        .unwrap_or("?")
        .to_string()
}

fn restock_phones(l: Option<&Value>) -> Vec<Value> {
    list(l, "phones")
        .into_iter()
        .filter(|p| s(p, "status").unwrap_or("active") == "active")
        .cloned()
        .collect()
}

/// "2026-12-09T01:02:03.000Z" as "5 minutes ago".
fn ago_iso(iso: Option<&str>) -> String {
    let ms = iso.and_then(|t| {
        let b = t.as_bytes();
        let num = |a: usize, z: usize| t.get(a..z).and_then(|x| x.parse::<i64>().ok());
        if b.len() < 19 {
            return None;
        }
        let (y, mo, d, h, mi, se) = (
            num(0, 4)?,
            num(5, 7)?,
            num(8, 10)?,
            num(11, 13)?,
            num(14, 16)?,
            num(17, 19)?,
        );
        // days from civil (Howard Hinnant's)
        let yy = if mo <= 2 { y - 1 } else { y };
        let era = yy.div_euclid(400);
        let yoe = yy - era * 400;
        let mp = (mo + 9) % 12;
        let doy = (153 * mp + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe - 719_468;
        Some(((days * 24 + h) * 60 + mi) * 60_000 + se * 1000)
    });
    ago(ms)
}

fn restock(app: &App) -> Page {
    let l = get(app, RESTOCK_PATH);
    let sections = match &l {
        None => waiting(app, RESTOCK_PATH),
        Some(l) => {
            let phones: Vec<Row> = restock_phones(Some(l))
                .iter()
                .map(|p| {
                    let mut parts = Vec::new();
                    if s(p, "role") == Some("admin") {
                        parts.push(w("cn_admin_yes").to_string());
                    }
                    parts.push(ago_iso(s(p, "lastSeen")));
                    page_row(
                        restock_name(p),
                        "device",
                        format!("{RESTOCK_PHONE}{}", s(p, "device").unwrap_or("")),
                        Some(parts.join(" · ")),
                    )
                })
                .collect();
            vec![
                Section {
                    label: Some(w("cn_restock_phones").into()),
                    rows: if phones.is_empty() {
                        vec![Row::Note {
                            text: w("cn_house_none").into(),
                        }]
                    } else {
                        phones
                    },
                },
                Section {
                    label: None,
                    rows: vec![Row::Action {
                        title: w("cn_restock_add").into(),
                        info: None,
                        id: "restock_add",
                        value: None,
                        danger: false,
                        icon: Some("qr"),
                    }],
                },
                note(w("cn_restock_note").into()),
            ]
        }
    };
    Page {
        id: RESTOCK.into(),
        title: w("cn_restock").into(),
        description: w("cn_restock_desc").into(),
        sections,
    }
}

/// Add a phone to Restock: its name, then its code as a QR code with the steps.
fn restock_add(app: &Rc<App>) {
    dialog::form(
        app,
        w("cn_restock_add").into(),
        None,
        vec![Field {
            help: w("cn_restock_add_help").into(),
            ..Field::new("label", w("cn_name_hint").into())
        }],
        w("cn_restock_code").into(),
        Vec::new(),
        |app, values| {
            let Some(p) = app.phone.clone() else { return };
            let label = values.first().cloned().unwrap_or_default();
            std::thread::spawn(move || {
                let r = p
                    .client
                    .call("POST", RESTOCK_PATH, Some(&json!({ "label": label })));
                later(move |app| match r {
                    Err(e) => dialog::form_done(app, Some(connect_api::problem(&e))),
                    Ok(out) => {
                        dialog::form_done(app, None);
                        if let Some(code) = s(&out, "code") {
                            show_text_code(
                                app,
                                &fill("cn_restock_scan", &[&label]),
                                code,
                                w("cn_restock_steps"),
                            );
                        }
                    }
                });
            });
        },
    );
}

/// A code shown as a QR code with its steps under it (the Kotlin `JoinQr.showText`).
fn show_text_code(app: &App, title: &str, code: &str, steps: &str) {
    let Some(win) = app.w.upgrade() else { return };
    if let Some((wd, ht, px)) = plenty_ui::qr::rgba(code, 8) {
        let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&px, wd, ht);
        win.set_code_image(Image::from_rgba8(buf));
    }
    win.set_code_title(title.into());
    win.set_code_steps(steps.into());
    win.set_code_text(code.into());
    win.set_code_done(w("cn_done").into());
    win.set_dialog(7);
}

/// The code dialog's Done.
pub fn code_done(app: &Rc<App>) {
    if let Some(win) = app.w.upgrade() {
        win.set_dialog(0);
    }
    forget(app, &[RESTOCK_PATH]);
    draw(app);
}

fn restock_phone(app: &App, id: &str) -> Page {
    let l = get(app, RESTOCK_PATH);
    let all = restock_phones(l.as_ref());
    let p = all.iter().find(|p| s(p, "device") == Some(id)).cloned();
    let name = p.as_ref().map_or_else(|| "?".to_string(), restock_name);
    let admin = p.as_ref().is_some_and(|p| s(p, "role") == Some("admin"));
    let only = admin && all.iter().filter(|p| s(p, "role") == Some("admin")).count() == 1;
    let sections = match (&l, &p) {
        (None, _) => waiting(app, RESTOCK_PATH),
        (Some(_), None) => vec![note(w("cn_gone").into())],
        (Some(_), Some(p)) => {
            let mut first = vec![action_with(
                w("cn_rename").into(),
                "restock_rename",
                None,
                Some(name.clone()),
                false,
            )];
            if only {
                first.push(Row::Note {
                    text: w("cn_restock_only_admin").into(),
                });
            } else {
                first.push(toggle(
                    w("cn_restock_admin"),
                    w("cn_restock_admin_info"),
                    "restock_admin",
                    admin,
                ));
            }
            let mut line = Vec::new();
            if let Some(v) = s(p, "version") {
                line.push(format!("Restock {v}"));
            }
            line.push(fill("cn_app_last", &[&ago_iso(s(p, "lastSeen"))]));
            first.push(Row::Note {
                text: line.join(" · "),
            });
            let mut out = vec![Section {
                label: None,
                rows: first,
            }];
            if !only {
                out.push(Section {
                    label: None,
                    rows: vec![action_with(
                        w("cn_restock_remove").into(),
                        "restock_remove",
                        None,
                        None,
                        true,
                    )],
                });
            }
            out
        }
    };
    Page {
        id: format!("{RESTOCK_PHONE}{id}"),
        title: name,
        description: w("cn_restock").into(),
        sections,
    }
}

fn restock_phone_act(app: &Rc<App>, id: String, what: &str) {
    let path = format!("{RESTOCK_PATH}/{id}");
    let name = {
        let l = app.admin.borrow().data.get(RESTOCK_PATH).cloned();
        restock_phones(l.as_ref())
            .iter()
            .find(|p| s(p, "device") == Some(id.as_str()))
            .map_or_else(|| "?".to_string(), restock_name)
    };
    match what {
        "restock_rename" => form(
            app,
            w("cn_rename").into(),
            None,
            vec![Field {
                initial: name,
                ..Field::new("label", w("cn_name_hint").into())
            }],
            w("cn_save").into(),
            call("PATCH", path, &[RESTOCK_PATH]),
            |v| json!({ "label": v.first() }),
            |_, _| {},
        ),
        "restock_remove" => dialog::ask(
            app,
            w("cn_restock_remove").into(),
            fill("cn_restock_remove_sure", &[&name]),
            w("cn_restock_remove").into(),
            true,
            move |app| {
                change(
                    app,
                    "DELETE",
                    path,
                    Some(json!({})),
                    &[RESTOCK_PATH],
                    |app, _| finish_page(app),
                )
            },
            |_| {},
        ),
        _ => {}
    }
}

// ---- the household's own things: calendars, notes, to-do lists, family contacts

fn house_title(coll: &str) -> &'static str {
    w(match coll {
        "calendars" => "cn_house_calendars",
        "notes" => "cn_house_notes",
        "todo" => "cn_house_lists",
        _ => "cn_house_contacts",
    })
}

fn house_icon(coll: &str) -> &'static str {
    match coll {
        "todo" => "checklist",
        "contacts" => "people",
        _ => "",
    }
}

fn house(app: &App, coll: &str) -> Page {
    let key = format!("/api/v1/web/list/{coll}");
    let l = get(app, &key);
    let sections = match &l {
        None => waiting(app, &key),
        Some(l) => {
            let rows: Vec<Row> = list(Some(l), "items")
                .into_iter()
                .filter(|x| {
                    flag(x, "household")
                        && (coll != "todo" || s(x, "kind") == Some("list"))
                        && s(x, "kind") != Some("link")
                })
                .map(|x| {
                    page_row(
                        s(x, "label").unwrap_or("?").into(),
                        house_icon(coll),
                        format!("{ITEM}{coll}:{}", s(x, "id").unwrap_or("")),
                        s(x, "share").map(str::to_string),
                    )
                })
                .collect();
            vec![
                Section {
                    label: None,
                    rows: if rows.is_empty() {
                        vec![Row::Note {
                            text: w("cn_house_none").into(),
                        }]
                    } else {
                        rows
                    },
                },
                note(w("cn_hidden_note").into()),
                Section {
                    label: None,
                    rows: vec![action(w("cn_house_new").into(), "house_new")],
                },
            ]
        }
    };
    Page {
        id: format!("{HOUSE}{coll}"),
        title: house_title(coll).into(),
        description: w("cn_house_desc").into(),
        sections,
    }
}

/// The phones using one app (from the server's list of apps).
fn app_phones(app: &App, key: &str) -> Page {
    let l = get(app, "/api/v1/web/apps");
    let a = list(l.as_ref(), "apps")
        .into_iter()
        .find(|a| s(a, "key") == Some(key))
        .cloned();
    let sections = match (&l, &a) {
        (None, _) => waiting(app, "/api/v1/web/apps"),
        (Some(_), None) => vec![note(w("cn_gone").into())],
        (Some(_), Some(a)) => {
            let rows: Vec<Row> = list(Some(a), "devices")
                .into_iter()
                .map(|d| {
                    let mut parts = Vec::new();
                    if let Some(p) = s(d, "person") {
                        parts.push(p.to_string());
                    }
                    if let Some(t) = d.get("synced").and_then(Value::as_i64) {
                        parts.push(ago(Some(t)));
                    }
                    value_row(s(d, "name").unwrap_or("?").into(), parts.join(" · "))
                })
                .collect();
            vec![Section {
                label: None,
                rows: if rows.is_empty() {
                    vec![Row::Note {
                        text: w("cn_page_no_devices").into(),
                    }]
                } else {
                    rows
                },
            }]
        }
    };
    let title = a
        .as_ref()
        .and_then(|a| s(a, "name"))
        .map_or_else(|| w("rd_phones_using").to_string(), str::to_string);
    Page {
        id: format!("{APP_PHONES}{key}"),
        title,
        description: w("rd_phones_using").into(),
        sections,
    }
}

fn house_new(app: &Rc<App>, coll: String) {
    let notes = coll == "notes";
    let key = format!("/api/v1/web/list/{coll}");
    let c2 = coll.clone();
    form(
        app,
        w("cn_house_new").into(),
        Some(w("cn_house_desc").into()),
        vec![Field::new(
            if notes { "title" } else { "name" },
            w(if notes {
                "cn_house_title"
            } else {
                "cn_house_name"
            })
            .into(),
        )],
        w("cn_make_it").into(),
        call("POST", format!("/api/v1/web/items/{coll}"), &[key.as_str()]).codes(if notes {
            vec![("name", "title")]
        } else {
            Vec::new()
        }),
        move |v| match coll.as_str() {
            "notes" => json!({ "title": v.first(), "text": "", "share": "household" }),
            "calendars" => {
                json!({ "name": v.first(), "color": "#3A8F5C", "share": "household:view" })
            }
            "todo" => json!({ "name": v.first(), "color": "#2FBF71", "share": "household" }),
            _ => json!({ "name": v.first(), "share": "household:view" }),
        },
        move |app, out| {
            if let Some(id) = s(&out, "id") {
                open(app, format!("{ITEM}{c2}:{id}"));
            }
        },
    );
}

/// The item open: (collection, id, its path).
fn item_ref(app: &App) -> Option<(String, String, String)> {
    let page = top(app);
    let r = page.strip_prefix(ITEM)?;
    let (coll, id) = r.split_once(':')?;
    Some((
        coll.into(),
        id.into(),
        format!("/api/v1/web/items/{coll}/{id}"),
    ))
}

fn item_patch(app: &Rc<App>, body: Value) {
    let Some((coll, _, key)) = item_ref(app) else {
        return;
    };
    let list_key = format!("/api/v1/web/list/{coll}");
    let p = app.phone.clone();
    let Some(p) = p else { return };
    std::thread::spawn(move || {
        let r = p.client.call("PATCH", &key, Some(&body));
        later(move |app| {
            if let Err(e) = r {
                dialog::problem(app, w("cn_admin"), &connect_api::problem(&e).text);
            }
            forget(app, &[key.as_str(), list_key.as_str()]);
            draw(app);
        });
    });
}

fn share_choices() -> Vec<(plenty_ui::settings::Value, String)> {
    use plenty_ui::settings::Value as V;
    vec![
        (V::Text("private".into()), w("cn_share_private").into()),
        (V::Text("household:view".into()), w("cn_share_view").into()),
        (V::Text("household".into()), w("cn_share_edit").into()),
    ]
}

/// The household's colours to start from (the web page's default first), and the family's accent colours.
fn colours() -> Vec<u32> {
    let mut out = vec![0x3A8F5C];
    for (c, _) in plenty_ui::theme::ACCENT_COLOURS {
        if !out.contains(c) {
            out.push(*c);
        }
    }
    out
}

fn parse_colour(text: Option<&str>) -> Option<u32> {
    let t = text?.trim().trim_start_matches('#');
    if t.len() != 6 {
        return None;
    }
    u32::from_str_radix(t, 16).ok()
}

fn item(app: &App, r: &str) -> Page {
    use plenty_ui::settings::Value as V;
    let (coll, id) = r.split_once(':').unwrap_or((r, ""));
    let key = format!("/api/v1/web/items/{coll}/{id}");
    let it0 = get(app, &key);
    let d = it0
        .as_ref()
        .and_then(|x| x.get("data"))
        .cloned()
        .unwrap_or(Value::Null);
    let label = s(&d, "name")
        .or_else(|| s(&d, "title"))
        .unwrap_or("?")
        .to_string();
    let sections = match &it0 {
        None => waiting(app, &key),
        Some(it0) => {
            let notes = coll == "notes";
            let mut rows = vec![action_with(
                w(if notes {
                    "cn_house_title"
                } else {
                    "cn_house_name"
                })
                .into(),
                "item_rename",
                None,
                Some(label.clone()),
                false,
            )];
            if coll == "calendars" || coll == "todo" {
                rows.push(Row::Colour {
                    title: w("cn_house_colour").into(),
                    info: Some(w("cn_house_colour_info").into()),
                    key: "item_colour",
                    palette: colours(),
                    chosen: parse_colour(s(&d, "color")).unwrap_or(0x3A8F5C),
                });
            }
            // 0.21.0 servers: a public link, to read, or to read and change. Older ones: a calendar's view-only link.
            let linkable = coll == "calendars" || coll == "todo" || (notes && !flag(&d, "locked"));
            let has_apps = get(app, OVERVIEW).is_some_and(|o| o.get("apps").is_some());
            if has_apps {
                if linkable {
                    rows.push(page_row(
                        w("cn_public").into(),
                        "",
                        format!("{PUBLIC}{coll}:{id}"),
                        None,
                    ));
                }
            } else if coll == "calendars" {
                let feed_on = app
                    .admin
                    .borrow()
                    .data
                    .get("/api/v1/web/list/calendars")
                    .map(|l| {
                        list(Some(l), "items").into_iter().any(|c| {
                            s(c, "id") == Some(id) && c.get("feed").is_some_and(|f| !f.is_null())
                        })
                    })
                    .unwrap_or(false);
                rows.push(page_row(
                    w("cn_feed").into(),
                    "",
                    format!("feed:{id}"),
                    Some(
                        w(if feed_on {
                            "cn_feed_on"
                        } else {
                            "cn_feed_none"
                        })
                        .into(),
                    ),
                ));
            }
            if notes {
                rows.push(action_with(
                    w("cn_house_text").into(),
                    "item_text",
                    None,
                    s(&d, "text").map(|t| t.chars().take(40).collect()),
                    false,
                ));
            }
            if coll == "contacts" {
                let joined = |k: &str| {
                    list(Some(&d), k)
                        .into_iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let phones = joined("phones");
                let emails = joined("emails");
                rows.push(action_with(
                    w("cn_house_phones").into(),
                    "item_phones",
                    None,
                    (!phones.is_empty()).then_some(phones),
                    false,
                ));
                rows.push(action_with(
                    w("cn_house_emails").into(),
                    "item_emails",
                    None,
                    (!emails.is_empty()).then_some(emails),
                    false,
                ));
                rows.push(action_with(
                    w("cn_house_contact_notes").into(),
                    "item_notes",
                    None,
                    s(&d, "notes").map(|t| t.chars().take(40).collect()),
                    false,
                ));
            }
            let share = s(it0, "share")
                .filter(|sh| {
                    share_choices()
                        .iter()
                        .any(|(v, _)| *v == V::Text((*sh).into()))
                })
                .unwrap_or("household:view");
            rows.push(Row::Choice {
                title: w("cn_house_share").into(),
                info: None,
                key: "item_share",
                options: share_choices(),
                chosen: V::Text(share.into()),
            });
            vec![
                Section { label: None, rows },
                note(w("cn_house_desc").into()),
                Section {
                    label: None,
                    rows: vec![action_with(
                        w("cn_house_delete").into(),
                        "item_delete",
                        None,
                        None,
                        true,
                    )],
                },
            ]
        }
    };
    Page {
        id: format!("{ITEM}{r}"),
        title: label,
        description: house_title(coll).into(),
        sections: rest::with_guests(app, coll, id, sections),
    }
}

/// A box's words as a list (phones, emails), split at commas.
fn commas(v: &str) -> Vec<String> {
    v.split(',')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

fn item_act(app: &Rc<App>, what: &str) {
    let Some((coll, _, key)) = item_ref(app) else {
        return;
    };
    let it0 = app
        .admin
        .borrow()
        .data
        .get(&key)
        .cloned()
        .unwrap_or(Value::Null);
    let d = it0.get("data").cloned().unwrap_or(Value::Null);
    let label = s(&d, "name")
        .or_else(|| s(&d, "title"))
        .unwrap_or("?")
        .to_string();
    let lk = format!("/api/v1/web/list/{coll}");
    let reload = [key.as_str(), lk.as_str()];
    let edit = |app: &Rc<App>,
                title: String,
                field: Field,
                codes: Vec<(&'static str, &'static str)>,
                body: fn(&str) -> Value| {
        form(
            app,
            title,
            None,
            vec![field],
            w("cn_save").into(),
            call("PATCH", key.clone(), &reload).codes(codes),
            move |v| body(v.first().map_or("", String::as_str)),
            |_, _| {},
        );
    };
    let notes = coll == "notes";
    match what {
        "item_rename" => {
            if notes {
                edit(
                    app,
                    w("cn_rename").into(),
                    Field {
                        initial: label,
                        ..Field::new("title", w("cn_house_title").into())
                    },
                    vec![("name", "title")],
                    |v| json!({ "title": v }),
                );
            } else {
                edit(
                    app,
                    w("cn_rename").into(),
                    Field {
                        initial: label,
                        ..Field::new("name", w("cn_house_name").into())
                    },
                    Vec::new(),
                    |v| json!({ "name": v }),
                );
            }
        }
        "item_text" => edit(
            app,
            w("cn_house_text").into(),
            Field {
                initial: s(&d, "text").unwrap_or("").into(),
                optional: true,
                long: true,
                ..Field::new("text", w("cn_house_text").into())
            },
            Vec::new(),
            |v| json!({ "text": v }),
        ),
        "item_phones" | "item_emails" => {
            let k = if what == "item_phones" {
                "phones"
            } else {
                "emails"
            };
            let initial = list(Some(&d), k)
                .into_iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            let title = w(if what == "item_phones" {
                "cn_house_phones"
            } else {
                "cn_house_emails"
            });
            edit(
                app,
                title.into(),
                Field {
                    initial,
                    help: w("cn_commas").into(),
                    optional: true,
                    ..Field::new(k, title.into())
                },
                Vec::new(),
                if what == "item_phones" {
                    |v| json!({ "phones": commas(v) })
                } else {
                    |v| json!({ "emails": commas(v) })
                },
            );
        }
        "item_notes" => edit(
            app,
            w("cn_house_contact_notes").into(),
            Field {
                initial: s(&d, "notes").unwrap_or("").into(),
                optional: true,
                long: true,
                ..Field::new("notes", w("cn_house_contact_notes").into())
            },
            Vec::new(),
            |v| json!({ "notes": v }),
        ),
        "item_delete" => dialog::ask(
            app,
            w("cn_house_delete").into(),
            fill("cn_house_delete_sure", &[&label]),
            w("cn_house_delete").into(),
            true,
            {
                let (key, lk) = (key.clone(), lk.clone());
                move |app| {
                    change(
                        app,
                        "DELETE",
                        key.clone(),
                        None,
                        &[key.as_str(), lk.as_str()],
                        |app, _| finish_page(app),
                    )
                }
            },
            |_| {},
        ),
        _ => {}
    }
}

/// The colour picker's Use, on an item's colour row.
pub fn colour_used(app: &Rc<App>, key: &str, colour: u32) {
    if key == "item_colour" {
        item_patch(
            app,
            json!({ "color": format!("#{:06X}", colour & 0xFF_FFFF) }),
        );
    }
}

// ---- public links (0.21.0), a calendar's older share link, calendar links

fn public_path(r: &str) -> String {
    let (coll, id) = r.split_once(':').unwrap_or((r, ""));
    format!("/api/v1/web/public/{coll}/{id}")
}

fn public_put(app: &Rc<App>, body: Value) {
    let Some(r) = top(app).strip_prefix(PUBLIC).map(str::to_string) else {
        return;
    };
    let path = public_path(&r);
    change(
        app,
        "PUT",
        path.clone(),
        Some(body),
        &[path.as_str()],
        |_, _| {},
    );
}

fn date_of(app: &App, ms: i64) -> String {
    medium_date(ms, app.sys.offset(ms))
}

fn copy_row(title: &str, id: &'static str) -> Row {
    Row::Action {
        title: title.into(),
        info: None,
        id,
        value: None,
        danger: false,
        icon: None,
    }
}

fn public_link(app: &App, r: &str) -> Page {
    use plenty_ui::settings::Value as V;
    let path = public_path(r);
    let f = get(app, &path);
    let l = f
        .as_ref()
        .and_then(|f| f.get("link"))
        .filter(|l| !l.is_null())
        .cloned();
    let sections = match (&f, &l) {
        (None, _) => waiting(app, &path),
        (Some(_), None) => vec![
            note(w("cn_public_desc").into()),
            Section {
                label: None,
                rows: vec![action(w("cn_feed_make").into(), "public_make")],
            },
        ],
        (Some(_), Some(l)) => {
            let on = flag(l, "on");
            let url = s(l, "url");
            let expires = l.get("expires").and_then(Value::as_i64);
            let mut line = vec![
                l.get("used").and_then(Value::as_i64).map_or_else(
                    || w("cn_feed_not_used").to_string(),
                    |u| fill("cn_feed_used", &[&ago(Some(u))]),
                ),
                expires.map_or_else(
                    || w("cn_feed_forever").to_string(),
                    |e| fill("cn_feed_stops", &[&date_of(app, e)]),
                ),
            ];
            if !flag(l, "outside") {
                line.push(w("cn_feed_home_only").into());
            }
            let mut out = vec![Section {
                label: None,
                rows: vec![Row::Toggle {
                    title: w("cn_public_on").into(),
                    info: None,
                    key: "public_on",
                    on,
                    summary: None,
                }],
            }];
            if on {
                let mut until = vec![
                    (
                        V::Int(KEEP_UNTIL),
                        expires.map_or_else(|| w("cn_never").to_string(), |e| date_of(app, e)),
                    ),
                    (V::Int(1), w("cn_feed_1_day").to_string()),
                    (V::Int(7), w("cn_feed_1_week").to_string()),
                    (V::Int(30), w("cn_feed_1_month").to_string()),
                    (V::Int(90), w("cn_feed_3_months").to_string()),
                    (V::Int(365), w("cn_feed_1_year").to_string()),
                ];
                if expires.is_some() {
                    until.push((V::Int(0), w("cn_never").into()));
                }
                let mut rows = vec![
                    Row::Choice {
                        title: w("cn_public_mode").into(),
                        info: None,
                        key: "public_mode",
                        options: vec![
                            (V::Text("read".into()), w("cn_public_read").into()),
                            (V::Text("write".into()), w("cn_public_write").into()),
                        ],
                        chosen: V::Text(s(l, "mode").unwrap_or("read").into()),
                    },
                    Row::Choice {
                        title: w("cn_feed_until").into(),
                        info: None,
                        key: "public_until",
                        options: until,
                        chosen: V::Int(KEEP_UNTIL),
                    },
                ];
                if s(l, "mode") == Some("write") {
                    rows.push(Row::Note {
                        text: w("cn_public_write_note").into(),
                    });
                }
                rows.push(Row::Note {
                    text: format!(
                        "{}\n{}",
                        url.unwrap_or(w("cn_feed_no_public")),
                        line.join(" · ")
                    ),
                });
                if url.is_some() {
                    rows.push(copy_row(w("cn_copy_link"), "copy_url"));
                }
                if s(l, "subscribe").is_some() {
                    rows.push(copy_row(w("cn_public_copy_calendar"), "copy_subscribe"));
                }
                out.push(Section { label: None, rows });
                out.push(Section {
                    label: None,
                    rows: vec![action_with(
                        w("cn_feed_new").into(),
                        "public_renew",
                        None,
                        None,
                        true,
                    )],
                });
            }
            out
        }
    };
    Page {
        id: format!("{PUBLIC}{r}"),
        title: w("cn_public").into(),
        description: w("cn_public_desc").into(),
        sections,
    }
}

fn feed(app: &App, id: &str) -> Page {
    use plenty_ui::settings::Value as V;
    let path = format!("/api/v1/web/feeds/calendars/{id}");
    let f = get(app, &path);
    let label = list(get(app, LINKS_LIST).as_ref(), "items")
        .into_iter()
        .find(|c| s(c, "id") == Some(id))
        .and_then(|c| s(c, "label").map(str::to_string))
        .unwrap_or_else(|| w("cn_house_calendars").into());
    let days = app.admin.borrow().feed_days;
    let until = Row::Choice {
        title: w("cn_feed_until").into(),
        info: None,
        key: "feed_until",
        options: vec![
            (V::Int(0), w("cn_never").into()),
            (V::Int(1), w("cn_feed_1_day").into()),
            (V::Int(7), w("cn_feed_1_week").into()),
            (V::Int(30), w("cn_feed_1_month").into()),
            (V::Int(90), w("cn_feed_3_months").into()),
            (V::Int(365), w("cn_feed_1_year").into()),
        ],
        chosen: V::Int(days.unwrap_or(0)),
    };
    let sections = match &f {
        None => waiting(app, &path),
        Some(f) if s(f, "token").is_none() => vec![
            note(w("cn_feed_desc").into()),
            Section {
                label: None,
                rows: vec![until, action(w("cn_feed_make").into(), "feed_make")],
            },
        ],
        Some(f) => {
            let url = s(f, "url");
            let mut line = vec![
                fill(
                    "cn_made_when",
                    &[&ago(f.get("made").and_then(Value::as_i64))],
                ),
                f.get("used").and_then(Value::as_i64).map_or_else(
                    || w("cn_feed_not_used").to_string(),
                    |u| fill("cn_feed_used", &[&ago(Some(u))]),
                ),
                f.get("expires").and_then(Value::as_i64).map_or_else(
                    || w("cn_feed_forever").to_string(),
                    |e| fill("cn_feed_stops", &[&date_of(app, e)]),
                ),
            ];
            if !flag(f, "outside") {
                line.push(w("cn_feed_home_only").into());
            }
            let mut rows = vec![Row::Note {
                text: format!(
                    "{}\n{}",
                    url.unwrap_or(w("cn_feed_no_public")),
                    line.join(" · ")
                ),
            }];
            if url.is_some() {
                rows.push(copy_row(w("cn_copy_link"), "copy_feed"));
            }
            vec![
                note(w("cn_feed_desc").into()),
                Section { label: None, rows },
                Section {
                    label: Some(w("cn_feed_new_label").into()),
                    rows: vec![
                        until,
                        action_with(
                            w("cn_feed_new").into(),
                            "feed_renew",
                            Some(w("cn_feed_new_info").into()),
                            None,
                            false,
                        ),
                    ],
                },
                Section {
                    label: None,
                    rows: vec![action_with(
                        w("cn_feed_off").into(),
                        "feed_off",
                        None,
                        None,
                        true,
                    )],
                },
            ]
        }
    };
    Page {
        id: format!("{FEED}{id}"),
        title: fill("cn_feed_title", &[&label]),
        description: w("cn_feed_page_desc").into(),
        sections,
    }
}

fn link_count(state: Option<&Value>) -> String {
    let n = state
        .and_then(|x| x.get("count"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    plural(
        "cn_link_count",
        n,
        &[&ago(state
            .and_then(|x| x.get("at"))
            .and_then(Value::as_i64))],
    )
}

fn links(app: &App) -> Page {
    let l = get(app, LINKS_LIST);
    let st = get(app, LINKS_PATH);
    let sections = match &l {
        None => waiting(app, LINKS_LIST),
        Some(l) => {
            let rows: Vec<Row> = list(Some(l), "items")
                .into_iter()
                .filter(|c| s(c, "kind") == Some("link"))
                .map(|c| {
                    let id = s(c, "id").unwrap_or("");
                    let state = st
                        .as_ref()
                        .and_then(|x| x.get("status"))
                        .and_then(|x| x.get(id));
                    page_row(
                        s(c, "label").unwrap_or("?").into(),
                        "",
                        format!("{LINK}{id}"),
                        Some(
                            state
                                .and_then(|x| s(x, "error"))
                                .map_or_else(|| link_count(state), str::to_string),
                        ),
                    )
                })
                .collect();
            vec![
                Section {
                    label: None,
                    rows: if rows.is_empty() {
                        vec![Row::Note {
                            text: w("cn_links_none").into(),
                        }]
                    } else {
                        rows
                    },
                },
                Section {
                    label: None,
                    rows: vec![action(w("cn_link_add").into(), "link_add")],
                },
            ]
        }
    };
    Page {
        id: LINKS.into(),
        title: w("cn_links").into(),
        description: w("cn_links_desc").into(),
        sections,
    }
}

fn link(app: &App, id: &str) -> Page {
    use plenty_ui::settings::Value as V;
    let l = get(app, LINKS_LIST);
    let st = get(app, LINKS_PATH);
    let c = list(l.as_ref(), "items")
        .into_iter()
        .find(|c| s(c, "id") == Some(id))
        .cloned();
    let name = c
        .as_ref()
        .and_then(|c| s(c, "label"))
        .unwrap_or("?")
        .to_string();
    let state = st
        .as_ref()
        .and_then(|x| x.get("status"))
        .and_then(|x| x.get(id))
        .cloned();
    let sections = match (&l, &c) {
        (None, _) => waiting(app, LINKS_LIST),
        (Some(_), None) => vec![note(w("cn_gone").into())],
        (Some(_), Some(c)) => vec![
            Section {
                label: None,
                rows: vec![
                    Row::Note {
                        text: state.as_ref().and_then(|x| s(x, "error")).map_or_else(
                            || link_count(state.as_ref()),
                            |e| fill("cn_failed", &[e]),
                        ),
                    },
                    Row::Action {
                        title: w("cn_link_check").into(),
                        info: None,
                        id: "link_check",
                        value: None,
                        danger: false,
                        icon: Some("sync"),
                    },
                    Row::Choice {
                        title: w("cn_link_often").into(),
                        info: None,
                        key: "link_often",
                        options: vec![
                            (V::Text("hourly".into()), w("cn_hourly").into()),
                            (V::Text("daily".into()), w("cn_daily").into()),
                            (V::Text("weekly".into()), w("cn_weekly").into()),
                        ],
                        chosen: V::Text(s(c, "refresh").unwrap_or("daily").into()),
                    },
                    action_with(
                        w("cn_link_who").into(),
                        "link_who",
                        Some(w("cn_link_who_info").into()),
                        Some(s(c, "share").unwrap_or("").into()),
                        false,
                    ),
                    action_with(
                        w("cn_rename").into(),
                        "link_rename",
                        None,
                        Some(name.clone()),
                        false,
                    ),
                ],
            },
            Section {
                label: None,
                rows: vec![action_with(
                    w("cn_link_remove").into(),
                    "link_remove",
                    None,
                    None,
                    true,
                )],
            },
        ],
    };
    Page {
        id: format!("{LINK}{id}"),
        title: name,
        description: w("cn_links_desc").into(),
        sections,
    }
}

fn copied(app: &App, link: Option<&str>, title: &str) {
    match link {
        Some(l) if app.sys.copy(l) => say(app, w("cn_copied")),
        _ => dialog::problem(app, title, w("cn_copy_failed")),
    }
}

fn links_act(app: &Rc<App>, page: &str, id: &str) {
    if let Some(r) = page.strip_prefix(PUBLIC) {
        let path = public_path(r);
        let l = app
            .admin
            .borrow()
            .data
            .get(&path)
            .and_then(|f| f.get("link").cloned());
        match id {
            "public_make" => public_put(app, json!({ "mode": "read" })),
            "copy_url" => copied(app, l.as_ref().and_then(|l| s(l, "url")), w("cn_public")),
            "copy_subscribe" => copied(
                app,
                l.as_ref().and_then(|l| s(l, "subscribe")),
                w("cn_public"),
            ),
            "public_renew" => dialog::ask(
                app,
                w("cn_feed_new").into(),
                w("cn_feed_new_sure").into(),
                w("cn_feed_new").into(),
                true,
                |app| public_put(app, json!({ "renew": true })),
                |_| {},
            ),
            _ => {}
        }
        return;
    }
    if let Some(fid) = page.strip_prefix(FEED) {
        let path = format!("/api/v1/web/feeds/calendars/{fid}");
        let make = {
            let path = path.clone();
            move |app: &Rc<App>, renew: bool| {
                let days = app.admin.borrow().feed_days;
                change(
                    app,
                    "POST",
                    path.clone(),
                    Some(json!({ "renew": renew, "expiresDays": days })),
                    &[path.as_str(), LINKS_LIST],
                    |_, _| {},
                );
            }
        };
        match id {
            "feed_make" => make(app, false),
            "copy_feed" => {
                let url = app
                    .admin
                    .borrow()
                    .data
                    .get(&path)
                    .and_then(|f| s(f, "url").map(str::to_string));
                copied(app, url.as_deref(), w("cn_feed"));
            }
            "feed_renew" => dialog::ask(
                app,
                w("cn_feed_new").into(),
                w("cn_feed_new_sure").into(),
                w("cn_feed_new").into(),
                true,
                move |app| make(app, true),
                |_| {},
            ),
            "feed_off" => dialog::ask(
                app,
                w("cn_feed_off").into(),
                w("cn_feed_off_sure").into(),
                w("cn_feed_off").into(),
                true,
                move |app| {
                    change(
                        app,
                        "DELETE",
                        path.clone(),
                        None,
                        &[path.as_str(), LINKS_LIST],
                        |_, _| {},
                    )
                },
                |_| {},
            ),
            _ => {}
        }
        return;
    }
    if page == LINKS && id == "link_add" {
        form(
            app,
            w("cn_link_add").into(),
            None,
            vec![
                Field::new("name", w("cn_name_hint").into()),
                Field {
                    help: w("cn_link_url_help").into(),
                    ..Field::new("url", w("cn_link_url").into())
                },
            ],
            w("cn_link_add_yes").into(),
            call("POST", LINKS_PATH.into(), &[LINKS_LIST, LINKS_PATH]),
            |v| json!({ "name": v.first(), "url": v.get(1) }),
            |_, _| {},
        );
        return;
    }
    let Some(lid) = page.strip_prefix(LINK).map(str::to_string) else {
        return;
    };
    let c = list(app.admin.borrow().data.get(LINKS_LIST), "items")
        .into_iter()
        .find(|c| s(c, "id") == Some(lid.as_str()))
        .cloned()
        .unwrap_or(Value::Null);
    let name = s(&c, "label").unwrap_or("?").to_string();
    match id {
        "link_check" => change(
            app,
            "POST",
            format!("{LINKS_PATH}/{lid}/refresh"),
            None,
            &[LINKS_LIST, LINKS_PATH],
            |_, _| {},
        ),
        "link_rename" => form(
            app,
            w("cn_rename").into(),
            None,
            vec![name_field(name)],
            w("cn_save").into(),
            call(
                "PATCH",
                format!("{LINKS_PATH}/{lid}"),
                &[LINKS_LIST, LINKS_PATH],
            ),
            |v| json!({ "name": v.first() }),
            |_, _| {},
        ),
        "link_remove" => dialog::ask(
            app,
            w("cn_link_remove").into(),
            fill("cn_link_remove_sure", &[&name]),
            w("cn_link_remove").into(),
            true,
            move |app| {
                change(
                    app,
                    "DELETE",
                    format!("{LINKS_PATH}/{lid}"),
                    None,
                    &[LINKS_LIST, LINKS_PATH],
                    |app, _| finish_page(app),
                )
            },
            |_| {},
        ),
        "link_who" => {
            // who sees it: everyone by default, or just some people (always view only: its events come from the website)
            let raw = s(&c, "shareRaw").unwrap_or("household:view").to_string();
            let o = app
                .admin
                .borrow()
                .data
                .get(OVERVIEW)
                .cloned()
                .or_else(|| get(app, OVERVIEW));
            let me = o
                .as_ref()
                .and_then(|o| o.pointer("/me/id"))
                .and_then(Value::as_str)
                .map(str::to_string);
            let people: Vec<(String, String)> = list(o.as_ref(), "people")
                .into_iter()
                .filter_map(|p| {
                    Some((
                        s(p, "id")?.to_string(),
                        s(p, "name").unwrap_or("?").to_string(),
                    ))
                })
                .filter(|(id, _)| Some(id) != me.as_ref())
                .collect();
            let sheet = plenty_ui::share::Sheet::new(
                Some(&raw),
                plenty_ui::share::Place::Family,
                &people,
                true,
                false,
                true,
            );
            app.admin.borrow_mut().sheet = Some((sheet, lid));
            show_sheet(app);
            if let Some(win) = app.w.upgrade() {
                win.set_sh_title(w("cn_link_who").into());
                win.set_dialog(8);
            }
        }
        _ => {}
    }
}

/// The share sheet's rows, from the sheet being changed.
fn show_sheet(app: &App) {
    use plenty_ui::words::word;
    let Some(win) = app.w.upgrade() else { return };
    let a = app.admin.borrow();
    let Some((sh, _)) = a.sheet.as_ref() else {
        return;
    };
    let places: Vec<crate::SharePlace> = sh
        .place_rows()
        .into_iter()
        .map(|r| crate::SharePlace {
            title: r.title.into(),
            info: r.info.into(),
            on: r.on,
            warn: r.warn,
        })
        .collect();
    let people: Vec<crate::SharePerson> = sh
        .people_rows()
        .into_iter()
        .map(|r| crate::SharePerson {
            name: r.name.into(),
            sub: r.sub.into(),
            right: r.right,
            allow_off: r.allow_off,
        })
        .collect();
    win.set_sh_places(ModelRc::new(VecModel::from(places)));
    win.set_sh_people(ModelRc::new(VecModel::from(people)));
    win.set_sh_note(sh.family_note().unwrap_or_default().into());
    win.set_sh_info(word("plenty_share_rights_info").into());
    win.set_sh_off(word("plenty_share_off").into());
    win.set_sh_view(word("plenty_share_view").into());
    win.set_sh_edit(word("plenty_share_edit").into());
    win.set_sh_done(word("plenty_share_done").into());
}

/// The share sheet: a place picked, a right changed, or done (None: cancelled).
pub fn sheet(app: &Rc<App>, what: &str, i: i32, right: i32) {
    match what {
        "place" => {
            if let Some((sh, _)) = app.admin.borrow_mut().sheet.as_mut() {
                if let Some(row) = sh
                    .place_rows()
                    .get(usize::try_from(i).unwrap_or(usize::MAX))
                {
                    sh.set_place(row.place);
                }
            }
            show_sheet(app);
        }
        "right" => {
            if let Some((sh, _)) = app.admin.borrow_mut().sheet.as_mut() {
                sh.set_right(usize::try_from(i).unwrap_or(usize::MAX), right);
            }
            show_sheet(app);
        }
        "done" => {
            let open = app.admin.borrow_mut().sheet.take();
            if let Some((sh, lid)) = open {
                let (share, place) = sh.result();
                let want = if place == plenty_ui::share::Place::Family {
                    share
                } else {
                    "private".into()
                };
                change(
                    app,
                    "PATCH",
                    format!("{LINKS_PATH}/{lid}"),
                    Some(json!({ "share": want })),
                    &[LINKS_LIST, LINKS_PATH],
                    |_, _| {},
                );
            }
        }
        _ => {
            app.admin.borrow_mut().sheet = None;
        }
    }
}

// ---- your own things, for people who aren't admins (the Kotlin MineActivity)

fn mine_deleted(app: &App) -> Page {
    let l = get(app, MINE_DELETED_PATH);
    let sections = match &l {
        None => waiting(app, MINE_DELETED_PATH),
        Some(l) => {
            let rows: Vec<Row> = list(Some(l), "items")
                .into_iter()
                .map(|x| {
                    let deleted = x.get("deleted").and_then(Value::as_i64).unwrap_or(0);
                    let left = ((deleted + 30 * 86_400_000 - now()).max(0) / 86_400_000) as usize;
                    action_with(
                        deleted_name(x),
                        "mine_put_back",
                        None,
                        Some(format!(
                            "{} · {}",
                            s(x, "kind").unwrap_or(""),
                            plural("cn_days_left", left, &[])
                        )),
                        false,
                    )
                })
                .collect();
            let mut sections = vec![note(w("cn_deleted_yours_info").into())];
            // Waiting for you: deletes the server holds until you say Go ahead or Keep them
            let waiting_rows: Vec<Row> = held(app)
                .iter()
                .map(|(h, from)| {
                    let line = plenty_ui::brake::waiting_line(h, "");
                    let from = from.as_ref().map(|d| fill("cn_held_from", &[d]));
                    action_with(line, "mine_held", None, from, true)
                })
                .collect();
            if !waiting_rows.is_empty() {
                sections.push(Section {
                    label: Some(w("cn_held_title").into()),
                    rows: waiting_rows,
                });
            }
            sections.push(Section {
                label: None,
                rows: if rows.is_empty() {
                    vec![Row::Note {
                        text: w("cn_deleted_none").into(),
                    }]
                } else {
                    rows
                },
            });
            sections
        }
    };
    Page {
        id: MINE_DELETED.into(),
        title: w("cn_deleted").into(),
        description: w("cn_deleted_yours_desc").into(),
        sections,
    }
}

/// The deletes the server holds for your answer, each with the phone that asked (`GET /api/v1/mine/deletes/held`,
/// read as Plenty Core's `brake::server_held` reads it).
fn held(app: &App) -> Vec<(plenty_sync::brake::Held, Option<String>)> {
    held_from(get(app, MINE_HELD_PATH).as_ref())
}

/// The waiting holds in an answer from `GET /api/v1/mine/deletes/held` (Home asks for it in its own check).
pub(crate) fn held_from(v: Option<&Value>) -> Vec<(plenty_sync::brake::Held, Option<String>)> {
    let n = |h: &Value, k: &str| {
        h.get(k)
            .and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(0)
    };
    list(v, "held")
        .into_iter()
        .filter(|h| s(h, "state") == Some("waiting"))
        .filter_map(|h| {
            let held = plenty_sync::brake::Held {
                c: s(h, "c")?.to_string(),
                count: n(h, "count"),
                total: n(h, "total"),
                hold: Some(s(h, "id")?.to_string()),
            };
            Some((held, s(h, "deviceName").map(str::to_string)))
        })
        .collect()
}

/// A held delete (row `r`): Plenty Core's question, in red. Go ahead lets them through; Keep them (or Back) keeps
/// the things, and they come back on the phone.
fn mine_held(app: &Rc<App>, r: usize) {
    let Some((h, _)) = held(app).into_iter().nth(r) else {
        return;
    };
    let Some(id) = h.hold.clone() else { return };
    let (title, body, go, keep) = plenty_ui::brake::question(&h, "");
    let answer = move |app: &Rc<App>, go: bool| {
        let Some(p) = app.phone.clone() else { return };
        let id = id.clone();
        let c = h.c.clone();
        let count = h.count;
        std::thread::spawn(move || {
            let r = plenty_sync::brake::answer(&p.client, &id, go);
            later(move |app| {
                let ok = r.is_ok();
                match r {
                    Err(e) => dialog::problem(app, w("cn_deleted"), &connect_api::problem(&e).text),
                    Ok(_) if go => say(app, w("cn_held_went")),
                    Ok(_) => say(app, &plenty_ui::brake::kept(count, &c)),
                }
                forget(app, &[MINE_HELD_PATH, MINE_DELETED_PATH]);
                draw(app);
                if ok {
                    crate::home::answered(app, &id);
                }
            });
        });
    };
    let keep_them = answer.clone();
    dialog::ask(
        app,
        title,
        body,
        go,
        true,
        move |app| answer(app, true),
        move |app| keep_them(app, false),
    );
    if let Some(win) = app.w.upgrade() {
        win.set_dialog_cancel(keep.into());
    }
}

/// Puts back one of your own deleted things (row `r`).
fn mine_put_back(app: &Rc<App>, r: usize) {
    let l = app.admin.borrow().data.get(MINE_DELETED_PATH).cloned();
    let Some(x) = list(l.as_ref(), "items").get(r).copied().cloned() else {
        return;
    };
    let name = deleted_name(&x);
    let body = json!({ "c": s(&x, "c").unwrap_or(""), "id": s(&x, "id").unwrap_or("") });
    dialog::ask(
        app,
        w("cn_deleted_back").into(),
        fill("cn_deleted_back_sure", &[&name]),
        w("cn_deleted_back").into(),
        false,
        move |app| {
            let Some(p) = app.phone.clone() else { return };
            let name = name.clone();
            let body = body.clone();
            std::thread::spawn(move || {
                let r = p
                    .client
                    .call("POST", "/api/v1/mine/deleted/restore", Some(&body));
                later(move |app| {
                    match r {
                        Err(e) => {
                            dialog::problem(app, w("cn_deleted"), &connect_api::problem(&e).text)
                        }
                        Ok(_) => say(app, &fill("cn_deleted_back_done", &[&name])),
                    }
                    forget(app, &[MINE_DELETED_PATH]);
                    draw(app);
                });
            });
        },
        |_| {},
    );
}

/// Everything that's yours, as a zip saved where you pick.
pub(crate) fn mine_download(app: &Rc<App>) {
    let Some(p) = app.phone.clone() else { return };
    say(
        app,
        &fill("cn_download_getting", &[w("cn_download_everything")]),
    );
    std::thread::spawn(move || {
        let r = p.client.download("/api/v1/mine/download/all");
        later(move |app| match r {
            Err(e) => dialog::problem(app, w("cn_download"), &connect_api::problem(&e).text),
            Ok(bytes) => {
                let day = medium_iso(now() + app.sys.offset(now()));
                app.sys.save_file(
                    &format!("plenty-mine-{day}.zip"),
                    bytes,
                    Box::new(|ok| {
                        later(move |app| {
                            if ok {
                                say(app, w("cn_download_saved"));
                            } else {
                                dialog::problem(app, w("cn_download"), w("cn_download_not_saved"));
                            }
                        })
                    }),
                );
            }
        });
    });
}

/// Sending files (Plenty Files and Plenty Gallery): how big, and how much may wait.
fn parcels(app: &App) -> Page {
    use plenty_ui::settings::Value as V;
    let p = get(app, PARCELS_PATH);
    let l = p.as_ref().and_then(|p| p.get("limits")).cloned();
    let sections = match &l {
        None => waiting(app, PARCELS_PATH),
        Some(l) => {
            let max = l.get("maxBytes").and_then(Value::as_i64).unwrap_or(2 * GB);
            let person = l
                .get("perPersonBytes")
                .and_then(Value::as_i64)
                .unwrap_or(10 * GB);
            let sizes = |list: &[i64], now: i64| {
                let mut all: Vec<i64> = list.to_vec();
                all.push(now);
                all.sort_unstable();
                all.dedup();
                all.into_iter()
                    .map(|b| (V::Int(b), size(b)))
                    .collect::<Vec<_>>()
            };
            vec![
                note(w("cn_parcels_intro").into()),
                Section {
                    label: None,
                    rows: vec![
                        Row::Choice {
                            title: w("cn_parcels_max").into(),
                            info: None,
                            key: "parcels_max",
                            options: sizes(&[256 * MB, GB / 2, GB, 2 * GB, 4 * GB, 8 * GB], max),
                            chosen: V::Int(max),
                        },
                        Row::Choice {
                            title: w("cn_parcels_person").into(),
                            info: Some(w("cn_parcels_person_info").into()),
                            key: "parcels_person",
                            options: sizes(
                                &[GB, 2 * GB, 5 * GB, 10 * GB, 20 * GB, 50 * GB],
                                person,
                            ),
                            chosen: V::Int(person),
                        },
                    ],
                },
                note(w("cn_parcels_note").into()),
            ]
        }
    };
    Page {
        id: PARCELS.into(),
        title: w("cn_parcels").into(),
        description: w("cn_parcels_desc").into(),
        sections,
    }
}

fn plants(app: &App) -> Page {
    let p = get(app, PLANTS_PATH);
    let sections = match &p {
        None => waiting(app, PLANTS_PATH),
        Some(p) => {
            let id_set = p.get("identify").is_some_and(|i| flag(i, "set"));
            let ai = p.get("ai").cloned().unwrap_or(Value::Null);
            let ai_set = flag(&ai, "set");
            let mut identify = vec![
                Row::Note {
                    text: w(if id_set {
                        "cn_identify_on"
                    } else {
                        "cn_identify_desc"
                    })
                    .into(),
                },
                action_with(
                    w("cn_plantnet_key").into(),
                    "plantnet_key",
                    None,
                    Some(
                        w(if id_set {
                            "cn_key_set"
                        } else {
                            "cn_key_not_set"
                        })
                        .into(),
                    ),
                    false,
                ),
            ];
            if id_set {
                identify.push(action_with(
                    w("cn_identify_stop").into(),
                    "identify_stop",
                    None,
                    None,
                    true,
                ));
            }
            let mut ai_rows = vec![
                Row::Note {
                    text: if ai_set {
                        fill(
                            "cn_ai_using",
                            &[s(&ai, "model").unwrap_or(""), s(&ai, "url").unwrap_or("")],
                        )
                    } else {
                        w("cn_ai_desc").into()
                    },
                },
                action(
                    w(if ai_set {
                        "cn_ai_change"
                    } else {
                        "cn_ai_connect"
                    })
                    .into(),
                    "ai_connect",
                ),
            ];
            if ai_set {
                ai_rows.push(action_with(
                    w("cn_ai_stop").into(),
                    "ai_stop",
                    None,
                    None,
                    true,
                ));
            }
            let sensors = p.get("sensors").is_some_and(|x| flag(x, "haConnected"));
            vec![
                Section {
                    label: Some(w("cn_identify").into()),
                    rows: identify,
                },
                Section {
                    label: Some(w("cn_ai").into()),
                    rows: ai_rows,
                },
                Section {
                    label: Some(w("cn_sensors").into()),
                    rows: vec![Row::Note {
                        text: w(if sensors {
                            "cn_sensors_on"
                        } else {
                            "cn_sensors_off"
                        })
                        .into(),
                    }],
                },
            ]
        }
    };
    Page {
        id: PLANTS.into(),
        title: w("cn_plants").into(),
        description: w("cn_plants_desc").into(),
        sections,
    }
}

fn plants_act(app: &Rc<App>, id: &str) {
    let p = app
        .admin
        .borrow()
        .data
        .get(PLANTS_PATH)
        .cloned()
        .unwrap_or(Value::Null);
    let ai = p.get("ai").cloned().unwrap_or(Value::Null);
    let ai_set = flag(&ai, "set");
    match id {
        "plantnet_key" => form(
            app,
            w("cn_plantnet_key").into(),
            None,
            vec![Field {
                help: w("cn_plantnet_help").into(),
                secret: true,
                ..Field::new("key", w("cn_plantnet_key").into())
            }],
            w("cn_save").into(),
            call("PUT", format!("{PLANTS_PATH}/identify"), &[PLANTS_PATH])
                .codes(vec![("plantnetKey", "key")]),
            |v| json!({ "plantnetKey": v.first() }),
            |_, _| {},
        ),
        "identify_stop" => dialog::ask(
            app,
            w("cn_identify_stop_title").into(),
            w("cn_identify_stop_sure").into(),
            w("cn_stop").into(),
            true,
            |app| {
                change(
                    app,
                    "PUT",
                    format!("{PLANTS_PATH}/identify"),
                    Some(json!({ "plantnetKey": "" })),
                    &[PLANTS_PATH],
                    |_, _| {},
                )
            },
            |_| {},
        ),
        "ai_connect" => form(
            app,
            w(if ai_set {
                "cn_ai_change"
            } else {
                "cn_ai_connect"
            })
            .into(),
            None,
            vec![
                Field {
                    initial: s(&ai, "url").unwrap_or("").into(),
                    help: w("cn_ai_url_help").into(),
                    ..Field::new("url", w("cn_ai_url").into())
                },
                Field {
                    initial: s(&ai, "model").unwrap_or("").into(),
                    help: w("cn_ai_model_help").into(),
                    ..Field::new("model", w("cn_ai_model").into())
                },
                Field {
                    help: w(if ai_set {
                        "cn_ai_key_keep"
                    } else {
                        "cn_ai_key_help"
                    })
                    .into(),
                    secret: true,
                    optional: true,
                    ..Field::new("key", w("cn_ai_key").into())
                },
            ],
            w(if ai_set { "cn_save" } else { "cn_connect" }).into(),
            call("PUT", format!("{PLANTS_PATH}/ai"), &[PLANTS_PATH]),
            |v| json!({ "url": v.first(), "model": v.get(1), "key": v.get(2) }),
            |_, _| {},
        ),
        "ai_stop" => dialog::ask(
            app,
            w("cn_ai_stop_title").into(),
            w("cn_ai_stop_sure").into(),
            w("cn_stop").into(),
            true,
            |app| {
                change(
                    app,
                    "PUT",
                    format!("{PLANTS_PATH}/ai"),
                    Some(json!({ "url": "" })),
                    &[PLANTS_PATH],
                    |_, _| {},
                )
            },
            |_| {},
        ),
        _ => {}
    }
}

/// The reminder days on offer, in order (0: on the day).
const WARRANTY_DAYS: [i64; 8] = [90, 60, 30, 14, 7, 3, 1, 0];

fn warranty_defaults(app: &App) -> Value {
    app.admin
        .borrow()
        .data
        .get(WARRANTY_PATH)
        .and_then(|w| w.get("defaults").cloned())
        .unwrap_or(Value::Null)
}

fn warranty_remind(app: &App) -> Vec<i64> {
    list(Some(&warranty_defaults(app)), "remind")
        .into_iter()
        .filter_map(|x| {
            x.as_i64()
                .or_else(|| x.as_str().and_then(|t| t.parse().ok()))
        })
        .collect()
}

/// The whole set goes back each time (the server keeps one record for the household), with `key` changed.
fn warranty_save(app: &Rc<App>, key: &str, v: Value) {
    let d = warranty_defaults(app);
    let int = |k: &str, or: i64| d.get(k).and_then(Value::as_i64).unwrap_or(or);
    let mut now = serde_json::Map::new();
    now.insert("remind".into(), json!(warranty_remind(app)));
    now.insert("hour".into(), json!(int("hour", 9)));
    now.insert("soonDays".into(), json!(int("soonDays", 30)));
    now.insert(
        "expired".into(),
        json!(d
            .get("expired")
            .is_none_or(|e| e.as_bool().unwrap_or(false))),
    );
    now.insert("claimDays".into(), json!(int("claimDays", 14)));
    now.insert(
        "newPlace".into(),
        json!(s(&d, "newPlace").unwrap_or("private")),
    );
    now.insert("defaultMonths".into(), json!(int("defaultMonths", 12)));
    now.insert(key.into(), v);
    change(
        app,
        "PUT",
        WARRANTY_PATH.into(),
        Some(Value::Object(now)),
        &[WARRANTY_PATH],
        |_, _| {},
    );
}

/// An hour of the day as this phone shows times ("9:00 am" or "09:00").
fn hour_name(app: &App, hour: i64) -> String {
    if app.sys.h24() {
        format!("{hour:02}:00")
    } else {
        let h12 = if hour % 12 == 0 { 12 } else { hour % 12 };
        format!("{h12}:00 {}", if hour < 12 { "am" } else { "pm" })
    }
}

/// Warranties (Plenty Warranty): reminders for everyone, until each person picks their own.
fn warranties(app: &App) -> Page {
    use plenty_ui::settings::Value as V;
    let wv = get(app, WARRANTY_PATH);
    let d = wv.as_ref().and_then(|x| x.get("defaults")).cloned();
    let sections = match &d {
        None => waiting(app, WARRANTY_PATH),
        Some(d) => {
            let int = |k: &str, or: i64| d.get(k).and_then(Value::as_i64).unwrap_or(or);
            let remind = warranty_remind(app);
            let months = int("defaultMonths", 12);
            let mut month_opts = vec![3, 6, 12, 24, 36, 60, months];
            month_opts.sort_unstable();
            month_opts.dedup();
            vec![
                note(w("cn_warranty_intro").into()),
                Section {
                    label: None,
                    rows: vec![Row::Choice {
                        title: w("cn_warranty_months").into(),
                        info: Some(w("cn_warranty_months_info").into()),
                        key: "warranty_months",
                        options: month_opts
                            .into_iter()
                            .map(|m| (V::Int(m), plural("cn_months_n", m as usize, &[])))
                            .collect(),
                        chosen: V::Int(months),
                    }],
                },
                Section {
                    label: Some(w("cn_warranty_remind").into()),
                    rows: WARRANTY_DAYS
                        .iter()
                        .map(|n| Row::Toggle {
                            title: if *n == 0 {
                                w("cn_warranty_on_day").into()
                            } else {
                                plural("cn_days_before", *n as usize, &[])
                            },
                            info: None,
                            key: "warranty_day",
                            on: remind.contains(n),
                            summary: None,
                        })
                        .collect(),
                },
                Section {
                    label: None,
                    rows: vec![
                        Row::Choice {
                            title: w("cn_warranty_hour").into(),
                            info: None,
                            key: "warranty_hour",
                            options: (6..=21).map(|h| (V::Int(h), hour_name(app, h))).collect(),
                            chosen: V::Int(int("hour", 9)),
                        },
                        Row::Choice {
                            title: w("cn_warranty_soon").into(),
                            info: Some(w("cn_warranty_soon_info").into()),
                            key: "warranty_soon",
                            options: [7, 14, 30, 60, 90]
                                .iter()
                                .map(|n| (V::Int(*n), fill("cn_days_or_less", &[&n.to_string()])))
                                .collect(),
                            chosen: V::Int(int("soonDays", 30)),
                        },
                        Row::Toggle {
                            title: w("cn_warranty_expired").into(),
                            info: None,
                            key: "warranty_expired",
                            on: d
                                .get("expired")
                                .is_none_or(|e| e.as_bool().unwrap_or(false)),
                            summary: None,
                        },
                        Row::Choice {
                            title: w("cn_warranty_claims").into(),
                            info: None,
                            key: "warranty_claims",
                            options: std::iter::once((V::Int(0), w("cn_never_nudge").to_string()))
                                .chain([7, 14, 30].iter().map(|n| {
                                    (V::Int(*n), fill("cn_every_days", &[&n.to_string()]))
                                }))
                                .collect(),
                            chosen: V::Int(int("claimDays", 14)),
                        },
                        Row::Choice {
                            title: w("cn_warranty_new").into(),
                            info: None,
                            key: "warranty_new",
                            options: vec![
                                (
                                    V::Text("private".into()),
                                    w("cn_warranty_new_private").into(),
                                ),
                                (
                                    V::Text("household".into()),
                                    w("cn_warranty_new_household").into(),
                                ),
                            ],
                            chosen: V::Text(s(d, "newPlace").unwrap_or("private").into()),
                        },
                    ],
                },
            ]
        }
    };
    Page {
        id: WARRANTIES.into(),
        title: w("cn_warranties").into(),
        description: w("cn_warranties_desc").into(),
        sections,
    }
}

fn maps(app: &App) -> Page {
    let m = get(app, MAPS_PATH);
    let sections = match &m {
        None => waiting(app, MAPS_PATH),
        Some(m) => {
            let regions: Vec<Row> = list(Some(m), "regions")
                .into_iter()
                .map(|r| {
                    let name = s(r, "name").unwrap_or("?");
                    action_with(
                        name.strip_suffix(".mwm").unwrap_or(name).into(),
                        "map_remove",
                        None,
                        Some(size(r.get("size").and_then(Value::as_i64).unwrap_or(0))),
                        false,
                    )
                })
                .collect();
            vec![
                Section {
                    label: None,
                    rows: vec![toggle(
                        w("cn_maps_prefer"),
                        w("cn_maps_prefer_info"),
                        "maps_prefer",
                        flag(m, "preferServer"),
                    )],
                },
                Section {
                    label: Some(w("cn_maps_on_server").into()),
                    rows: if regions.is_empty() {
                        vec![Row::Note {
                            text: w("cn_maps_none").into(),
                        }]
                    } else {
                        regions
                    },
                },
                Section {
                    label: None,
                    rows: vec![action_with(
                        w("cn_map_add").into(),
                        "map_add",
                        Some(w("cn_map_add_info").into()),
                        None,
                        false,
                    )],
                },
            ]
        }
    };
    Page {
        id: MAPS.into(),
        title: w("cn_maps").into(),
        description: w("cn_maps_desc").into(),
        sections,
    }
}

/// Sends a map region file (.mwm) to the server, streamed, checked by its sha256.
fn map_add(app: &Rc<App>) {
    app.sys.pick_file(Box::new(|address| {
        let Some(address) = address else { return };
        later(move |app| map_send(app, address));
    }));
}

fn map_send(app: &Rc<App>, address: String) {
    let name = app
        .sys
        .display_name(&address)
        .unwrap_or_default()
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_string();
    let good = name.len() > 4
        && name.ends_with(".mwm")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b));
    if !good {
        dialog::problem(app, w("cn_map_add"), w("cn_map_not_map"));
        return;
    }
    say(app, &fill("cn_map_sending", &[&name]));
    let Some(phone) = app.phone.clone() else {
        return;
    };
    let sys = app.sys.clone();
    std::thread::spawn(move || {
        // read once for the checksum, then again to send
        let result = (|| -> Result<(), String> {
            let unreadable = || w("cn_map_not_map").to_string();
            let (mut first, _) = sys.open_read(&address).ok_or_else(unreadable)?;
            let sha = plenty_sync::files::sha256_of(&mut first).map_err(|e| e.to_string())?;
            let (mut again, size) = sys.open_read(&address).ok_or_else(unreadable)?;
            phone
                .client
                .upload_stream(
                    &format!("{MAPS_PATH}/{}", percent(&name)),
                    &mut again,
                    size,
                    &sha,
                    "application/octet-stream",
                )
                .map(|_| ())
                .map_err(|e| connect_api::problem(&e).text)
        })();
        later(move |app| {
            match result {
                Err(p) => dialog::problem(app, w("cn_map_add"), &p),
                Ok(()) => say(app, &fill("cn_map_sent", &[&name])),
            }
            forget(app, &[MAPS_PATH]);
            draw(app);
        });
    });
}

/// Home Assistant: connect it, then what it syncs, who gets it, and what apps may turn on and off.
fn ha(app: &App) -> Page {
    let h = get(app, HA_PATH);
    let sections = match &h {
        None => waiting(app, HA_PATH),
        Some(h) if !flag(h, "connected") => vec![
            note(w("cn_ha_desc_long").into()),
            Section {
                label: None,
                rows: vec![Row::Action {
                    title: w("cn_ha_connect").into(),
                    info: None,
                    id: "ha_connect",
                    value: None,
                    danger: false,
                    icon: Some("home"),
                }],
            },
        ],
        Some(h) => {
            let status = match s(h, "error") {
                Some(e) => fill("cn_failed", &[e]),
                None => fill(
                    "cn_ha_connected",
                    &[
                        s(h, "url").unwrap_or(""),
                        &ago(h.get("lastOk").and_then(Value::as_i64)),
                    ],
                ),
            };
            let mut out = vec![Section {
                label: None,
                rows: vec![
                    Row::Note { text: status },
                    Row::Action {
                        title: w("cn_ha_sync").into(),
                        info: None,
                        id: "ha_sync",
                        value: None,
                        danger: false,
                        icon: Some("sync"),
                    },
                ],
            }];
            out.push(ha_access(app, h));
            let mut lists = vec![toggle(
                w("cn_ha_auto"),
                w("cn_ha_auto_info"),
                "ha_auto",
                flag(h, "auto"),
            )];
            let entries: Vec<Row> = list(Some(h), "lists")
                .into_iter()
                .map(|l| {
                    let e = s(l, "entity").unwrap_or("");
                    toggle(s(l, "name").unwrap_or(e), e, "ha_list", flag(l, "on"))
                })
                .collect();
            if entries.is_empty() {
                lists.push(Row::Note {
                    text: w("cn_ha_no_lists").into(),
                });
            } else {
                lists.extend(entries);
            }
            out.push(Section {
                label: Some(w("cn_ha_lists").into()),
                rows: lists,
            });
            let mut cals = vec![toggle(
                w("cn_ha_calendar_sync"),
                w("cn_ha_calendar_sync_info"),
                "ha_calendar_sync",
                flag(h, "calendarSync"),
            )];
            if flag(h, "calendarSync") {
                for c in list(Some(h), "calendars") {
                    let e = s(c, "entity").unwrap_or("");
                    let n = c.get("count").and_then(Value::as_u64).unwrap_or(0) as usize;
                    cals.push(Row::Toggle {
                        title: s(c, "name").unwrap_or(e).into(),
                        info: Some(format!("{e} · {}", plural("cn_events", n, &[]))),
                        key: "ha_calendar",
                        on: flag(c, "on"),
                        summary: None,
                    });
                }
            }
            cals.push(Row::Note {
                text: w("cn_ha_notes").into(),
            });
            out.push(Section {
                label: Some(w("cn_ha_calendars").into()),
                rows: cals,
            });
            out.extend(ha_entities(app));
            out.push(Section {
                label: None,
                rows: vec![action_with(
                    w("cn_ha_disconnect").into(),
                    "ha_disconnect",
                    None,
                    None,
                    true,
                )],
            });
            out
        }
    };
    Page {
        id: HA.into(),
        title: w("cn_ha").into(),
        description: w("cn_ha_desc").into(),
        sections,
    }
}

/// What apps like Plenty Clock may turn on and off: scenes first (with the tip), then lights, scripts and switches
/// (with a warning, because a switch can run anything plugged into it).
fn ha_entities(app: &App) -> Vec<Section> {
    let Some(e) = get(app, HA_ENTITIES) else {
        return vec![Section {
            label: Some(w("cn_ha_apps").into()),
            rows: waiting(app, HA_ENTITIES)
                .into_iter()
                .flat_map(|s| s.rows)
                .collect(),
        }];
    };
    let all = list(Some(&e), "entities");
    let ticked = all.iter().filter(|x| flag(x, "on")).count();
    let mut out = vec![Section {
        label: Some(w("cn_ha_apps").into()),
        rows: vec![
            Row::Note {
                text: format!(
                    "{} {}",
                    w("cn_ha_apps_desc"),
                    if ticked > 0 {
                        plural("cn_ha_ticked", ticked, &[])
                    } else {
                        w("cn_ha_none_ticked").into()
                    }
                ),
            },
            Row::Note {
                text: w("cn_ha_apps_tip").into(),
            },
        ],
    }];
    for (domain, title) in [
        ("scene", "cn_ha_scenes"),
        ("light", "cn_ha_lights"),
        ("script", "cn_ha_scripts"),
        ("switch", "cn_ha_switches"),
    ] {
        let these: Vec<&&Value> = all
            .iter()
            .filter(|x| s(x, "domain") == Some(domain))
            .collect();
        if these.is_empty() {
            continue;
        }
        let mut rows = Vec::new();
        if domain == "switch" {
            rows.push(Row::Note {
                text: w("cn_ha_switch_warning").into(),
            });
        }
        for x in these {
            let Some(id) = s(x, "entity") else { continue };
            rows.push(toggle(
                s(x, "name").unwrap_or(id),
                id,
                "ha_control",
                flag(x, "on"),
            ));
        }
        out.push(Section {
            label: Some(w(title).into()),
            rows,
        });
    }
    if all.is_empty() {
        out.push(note(w("cn_ha_no_entities").into()));
    }
    out
}

/// Who gets Home Assistant: everyone, or the people picked (and whether new people get it).
fn ha_access(app: &App, h: &Value) -> Section {
    let a = h.get("access");
    let everyone = a
        .and_then(|a| a.get("everyone"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let picked: Vec<&str> = list(a, "people")
        .into_iter()
        .filter_map(Value::as_str)
        .collect();
    let o = get(app, OVERVIEW);
    let mut rows = vec![toggle(
        w("cn_ha_everyone"),
        w("cn_ha_everyone_info"),
        "ha_everyone",
        everyone,
    )];
    if !everyone {
        for p in list(o.as_ref(), "people") {
            let Some(id) = s(p, "id") else { continue };
            rows.push(Row::Toggle {
                title: s(p, "name").unwrap_or("?").into(),
                info: None,
                key: "ha_person",
                on: picked.contains(&id),
                summary: None,
            });
        }
        rows.push(toggle(
            w("cn_ha_new_users"),
            w("cn_ha_new_users_info"),
            "ha_new_users",
            a.is_some_and(|a| flag(a, "newUsers")),
        ));
    }
    Section {
        label: Some(w("cn_ha_access").into()),
        rows,
    }
}

/// A switch on the Home Assistant page: the entity is in the row's ⓘ (as the Kotlin shows it), a person by their
/// name (names are unique on a server).
fn ha_toggled(app: &Rc<App>, key: &str, s_: usize, r: usize, on: bool) {
    let row = row_at(app, s_, r);
    let (title, info) = match &row {
        Some(Row::Toggle { title, info, .. }) => (title.clone(), info.clone().unwrap_or_default()),
        _ => return,
    };
    let entity = info.split(" · ").next().unwrap_or("").to_string();
    let patch = |app: &Rc<App>, body: Value, reload: &'static [&'static str]| {
        change(app, "PATCH", HA_PATH.into(), Some(body), reload, |_, _| {});
    };
    let h = app
        .admin
        .borrow()
        .data
        .get(HA_PATH)
        .cloned()
        .unwrap_or(Value::Null);
    let picked: Vec<String> = list(h.get("access"), "people")
        .into_iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    match key {
        "ha_auto" => patch(app, json!({ "auto": on }), &[HA_PATH]),
        "ha_list" => patch(app, json!({ "lists": { entity: on } }), &[HA_PATH]),
        "ha_calendar_sync" => change(
            app,
            "PATCH",
            HA_PATH.into(),
            Some(json!({ "calendarSync": on })),
            &[HA_PATH],
            move |app, _| {
                if on {
                    change(
                        app,
                        "POST",
                        format!("{HA_PATH}/sync"),
                        None,
                        &[HA_PATH],
                        |_, _| {},
                    );
                }
            },
        ),
        "ha_calendar" => patch(app, json!({ "calendars": { entity: on } }), &[HA_PATH]),
        "ha_control" => patch(
            app,
            json!({ "control": { entity: on } }),
            &[HA_PATH, HA_ENTITIES],
        ),
        "ha_everyone" => {
            let o = app.admin.borrow().data.get(OVERVIEW).cloned();
            let people: Vec<String> = if !on && picked.is_empty() {
                list(o.as_ref(), "people")
                    .into_iter()
                    .filter_map(|p| s(p, "id").map(str::to_string))
                    .collect()
            } else {
                picked
            };
            patch(
                app,
                json!({ "access": { "everyone": on, "people": people } }),
                &[HA_PATH],
            );
        }
        "ha_person" => {
            let o = app.admin.borrow().data.get(OVERVIEW).cloned();
            let Some(id) = list(o.as_ref(), "people")
                .into_iter()
                .find(|p| s(p, "name") == Some(title.as_str()))
                .and_then(|p| s(p, "id").map(str::to_string))
            else {
                return;
            };
            let mut people = picked;
            people.retain(|p| *p != id);
            if on {
                people.push(id);
            }
            patch(app, json!({ "access": { "people": people } }), &[HA_PATH]);
        }
        "ha_new_users" => patch(app, json!({ "access": { "newUsers": on } }), &[HA_PATH]),
        _ => {}
    }
}

/// The server's Settings, as on the web page: its addresses and updates, then Privacy and security.
fn server_settings(app: &App) -> Page {
    let o = get(app, OVERVIEW);
    let sections = match &o {
        None => waiting(app, OVERVIEW),
        Some(o) => vec![
            Section {
                label: Some(w("cn_server_label").into()),
                rows: vec![
                    page_row(w("cn_addresses").into(), "globe", ADDRESSES.into(), None),
                    update_row(app),
                ]
                .into_iter()
                .chain(rest::server_rows(app))
                .collect(),
            },
            security(o),
        ],
    };
    Page {
        id: SERVER_SETTINGS.into(),
        title: w("cn_server_settings").into(),
        description: w("cn_server_settings_desc").into(),
        sections,
    }
}

/// Privacy and security: two-step sign-in, signing in with a phone from away from home, and your own passphrase.
fn security(o: &Value) -> Section {
    let mut rows = Vec::new();
    match o.get("twoStep") {
        None | Some(Value::Null) => rows.push(Row::Note {
            text: w("cn_ts_old_server").into(),
        }),
        Some(ts) => {
            let on = flag(ts, "on");
            rows.push(toggle(
                w("cn_ts_setting"),
                w("cn_ts_setting_info"),
                "two_step",
                on,
            ));
            if on {
                rows.push(toggle(
                    w("cn_ts_away"),
                    w("cn_ts_away_info"),
                    "two_step_away",
                    flag(ts, "away"),
                ));
                rows.push(toggle(
                    w("cn_ts_home"),
                    w("cn_ts_home_info"),
                    "two_step_home",
                    flag(ts, "home"),
                ));
                let without: Vec<&str> = list(Some(ts), "adminsWithout")
                    .into_iter()
                    .filter_map(Value::as_str)
                    .collect();
                if !without.is_empty() {
                    rows.push(Row::Note {
                        text: crate::words::plural_names(
                            "cn_ts_without",
                            without.len(),
                            &without.join(", "),
                        ),
                    });
                }
            }
        }
    }
    if o.get("signInAway").is_some() {
        rows.push(toggle(
            w("cn_signin_away"),
            w("cn_signin_away_info"),
            "signin_away",
            flag(o, "signInAway"),
        ));
    }
    rows.push(page_row(
        w("cn_sessions").into(),
        "lock",
        SESSIONS.into(),
        None,
    ));
    rows.push(action_with(
        w("cn_your_pass").into(),
        "your_pass",
        Some(w("cn_your_pass_info").into()),
        None,
        false,
    ));
    Section {
        label: Some(w("cn_security_label").into()),
        rows,
    }
}

fn toggle(title: &str, info: &str, key: &'static str, on: bool) -> Row {
    Row::Toggle {
        title: title.into(),
        info: Some(info.into()),
        key,
        on,
        summary: None,
    }
}

fn update_row(app: &App) -> Row {
    let u = get(app, UPDATE_PATH);
    let updating = app.admin.borrow().updating;
    let value = match &u {
        _ if updating => w("cn_updating").to_string(),
        None => w("cn_loading").into(),
        Some(u) => match (flag(u, "available"), s(u, "latest")) {
            (true, Some(l)) => fill("cn_update_to", &[l]),
            _ => fill("cn_update_latest", &[s(u, "version").unwrap_or("")]),
        },
    };
    // nothing newer: the row is Check now (it asks GitHub again)
    let available = u.as_ref().is_some_and(|u| flag(u, "available"));
    action_with(
        if available || u.is_none() {
            w("cn_update")
        } else {
            w("cn_update_check")
        }
        .into(),
        "update",
        Some(w("cn_update_info").into()),
        Some(value),
        false,
    )
}

/// Update server (plan S2): with something newer, one confirm, then the thin loading bar until the server has
/// restarted (health's `started` changes), then "Updated to 0.35.0 · Up to date". Nothing newer: Check now asks
/// GitHub again and says so; the server never calls its updater for nothing.
fn update(app: &Rc<App>) {
    if app.admin.borrow().updating {
        return;
    }
    let Some(u) = app.admin.borrow().data.get(UPDATE_PATH).cloned() else {
        return;
    };
    let now_v = s(&u, "version").unwrap_or("").to_string();
    let Some(latest) = s(&u, "latest")
        .filter(|_| flag(&u, "available"))
        .map(str::to_string)
    else {
        check_for_update(app);
        return;
    };
    if !flag(&u, "canUpdate") {
        dialog::problem(
            app,
            w("cn_update"),
            s(&u, "how").unwrap_or(w("cn_update_no_updater")),
        );
        return;
    }
    let started = u.get("started").and_then(Value::as_i64).unwrap_or(0);
    dialog::ask(
        app,
        w("cn_update").into(),
        fill("cn_update_sure", &[&now_v, &latest]),
        w("cn_update_now").into(),
        false,
        move |app| {
            change(
                app,
                "POST",
                UPDATE_PATH.into(),
                None,
                &[],
                move |app, answer| {
                    if flag(&answer, "upToDate") {
                        forget(app, &[UPDATE_PATH]);
                        say(app, &fill("cn_update_none", &[&now_v]));
                        return;
                    }
                    // the loading bar and "Updating…" until the server has restarted
                    app.admin.borrow_mut().updating = true;
                    wait_for_server(app, started, now_v, latest);
                },
            );
        },
        |_| {},
    );
}

/// Check now: asks GitHub again (past the server's hour-long cache), then says what it found.
fn check_for_update(app: &Rc<App>) {
    if app.admin.borrow().updating {
        return;
    }
    let Some(p) = app.phone.clone() else { return };
    app.admin.borrow_mut().updating = true;
    draw(app);
    std::thread::spawn(move || {
        let r = p
            .client
            .call("GET", &format!("{UPDATE_PATH}?fresh=1"), None)
            .map_err(|e| connect_api::problem(&e).text);
        later(move |app| {
            app.admin.borrow_mut().updating = false;
            match r {
                Ok(u) => {
                    let said = match (flag(&u, "available"), s(&u, "latest")) {
                        (true, Some(l)) => fill("cn_update_to", &[l]),
                        _ => fill("cn_update_latest", &[s(&u, "version").unwrap_or("")]),
                    };
                    app.admin
                        .borrow_mut()
                        .data
                        .insert(UPDATE_PATH.to_string(), u);
                    say(app, &said);
                }
                Err(words) => dialog::problem(app, w("cn_update"), &words),
            }
            draw(app);
        });
    });
}

/// What the wait ended with.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Waited {
    /// It restarted on this version.
    Restarted(String),
    /// No restart: the server's own words on why (the updater didn't install it), or none.
    NotApplied(Option<String>),
}

/// The wait's next step from one health answer: done when the server restarted (its `started` changed; a server
/// before 0.35.0 has no `started`, so its version changing counts), or after 3 minutes without a restart; None to keep
/// waiting.
fn waited(was_started: i64, was: &str, health: Option<&Value>, gone_ms: i64) -> Option<Waited> {
    let started = health
        .and_then(|h| h.get("started"))
        .and_then(Value::as_i64);
    let version = health
        .and_then(|h| h.get("version"))
        .and_then(Value::as_str);
    match (started, version) {
        (Some(s), Some(v)) if s != was_started => Some(Waited::Restarted(v.to_string())),
        (None, Some(v)) if was_started == 0 && v != was => Some(Waited::Restarted(v.to_string())),
        _ if gone_ms > 3 * 60_000 => Some(Waited::NotApplied(None)),
        _ => None,
    }
}

/// Asks the server how it is every few seconds until it has restarted (health's `started`), then says how it went:
/// "Updated to 0.35.0 · Up to date", or the server's own words on why the update didn't happen.
fn wait_for_server(app: &App, was_started: i64, was: String, to: String) {
    let Some(p) = app.phone.clone() else { return };
    std::thread::spawn(move || {
        let since = now();
        let result = loop {
            std::thread::sleep(std::time::Duration::from_secs(4));
            let h = p.client.call("GET", "/api/v1/health", None).ok();
            if let Some(r) = waited(was_started, &was, h.as_ref(), now() - since) {
                break r;
            }
        };
        // no restart: the server's last update says why (its compose file names a version, say)
        let result = match result {
            Waited::NotApplied(_) => Waited::NotApplied(
                p.client
                    .call("GET", &format!("{UPDATE_PATH}?fresh=1"), None)
                    .ok()
                    .and_then(|u| {
                        u.pointer("/lastUpdate/message")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    }),
            ),
            r => r,
        };
        later(move |app| {
            app.admin.borrow_mut().updating = false;
            forget(app, &[UPDATE_PATH, OVERVIEW]);
            draw(app);
            match result {
                Waited::Restarted(v) if v == to => say(app, &fill("cn_update_done", &[&v])),
                Waited::Restarted(v) => {
                    dialog::problem(app, w("cn_update"), &fill("cn_update_same", &[&v]))
                }
                Waited::NotApplied(Some(words)) => dialog::problem(app, w("cn_update"), &words),
                Waited::NotApplied(None) => {
                    dialog::problem(app, w("cn_update"), w("cn_update_slow"))
                }
            }
        });
    });
}

#[cfg(test)]
mod update_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_wait_ends_on_a_restart_not_on_a_version() {
        let before = json!({ "version": "0.35.0", "started": 100 });
        // the same process: keep waiting, even though the version is there
        assert_eq!(waited(100, "0.35.0", Some(&before), 10_000), None);
        // the server away while it restarts: keep waiting
        assert_eq!(waited(100, "0.35.0", None, 10_000), None);
        // restarted on the new version
        let after = json!({ "version": "0.36.0", "started": 200 });
        assert_eq!(
            waited(100, "0.35.0", Some(&after), 30_000),
            Some(Waited::Restarted("0.36.0".into()))
        );
        // restarted on the same version (the updater found nothing): still a restart, said plainly
        let same = json!({ "version": "0.35.0", "started": 300 });
        assert_eq!(
            waited(100, "0.35.0", Some(&same), 30_000),
            Some(Waited::Restarted("0.35.0".into()))
        );
        // three minutes and no restart: not applied
        assert_eq!(
            waited(100, "0.35.0", Some(&before), 3 * 60_000 + 1),
            Some(Waited::NotApplied(None))
        );
        // a server before 0.35.0 (no started, and it calls itself 0.32.0): the version changing is the restart
        let old = json!({ "version": "0.32.0" });
        assert_eq!(waited(0, "0.32.0", Some(&old), 30_000), None);
        let new = json!({ "version": "0.35.0", "started": 400 });
        assert_eq!(
            waited(0, "0.32.0", Some(&new), 30_000),
            Some(Waited::Restarted("0.35.0".into()))
        );
    }
}

/// Where the web page is signed in, with Sign out for each.
fn sessions(app: &App) -> Page {
    let l = get(app, SESSIONS_PATH);
    let sections = match &l {
        None => waiting(app, SESSIONS_PATH),
        Some(l) => {
            let rows: Vec<Row> = list(Some(l), "sessions")
                .into_iter()
                .map(|x| {
                    let line = fill(
                        "cn_session_line",
                        &[
                            s(x, "person").unwrap_or(""),
                            &x.get("made")
                                .and_then(Value::as_i64)
                                .map_or_else(String::new, |t| medium_date(t, app.sys.offset(t))),
                            &ago(x.get("seen").and_then(Value::as_i64)),
                        ],
                    );
                    action_with(
                        s(x, "browser").unwrap_or("?").into(),
                        "session",
                        Some(line),
                        Some(w("cn_sign_out").into()),
                        false,
                    )
                })
                .collect();
            vec![
                Section {
                    label: None,
                    rows: if rows.is_empty() {
                        vec![Row::Note {
                            text: w("cn_sessions_none").into(),
                        }]
                    } else {
                        rows
                    },
                },
                note(w("cn_sessions_note").into()),
            ]
        }
    };
    Page {
        id: SESSIONS.into(),
        title: w("cn_sessions").into(),
        description: w("cn_sessions_desc").into(),
        sections,
    }
}

/// The server's addresses: Server address (at home, optional) and Server address (away from home), Plenty Core's words
/// (0.34.9), as on the join screen.
fn addresses(app: &App) -> Page {
    let o = get(app, OVERVIEW);
    let a = o
        .as_ref()
        .and_then(|o| o.get("addresses"))
        .cloned()
        .unwrap_or(Value::Null);
    let sections = match &o {
        None => waiting(app, OVERVIEW),
        Some(_) => vec![
            Section {
                label: None,
                rows: vec![
                    action_with(
                        plenty_ui::words::word("plenty_core_server_home").into(),
                        "home",
                        None,
                        Some(s(&a, "home").unwrap_or(w("cn_not_set")).into()),
                        false,
                    ),
                    action_with(
                        plenty_ui::words::word("plenty_core_server_away").into(),
                        "away",
                        None,
                        Some(s(&a, "away").unwrap_or(w("cn_not_set")).into()),
                        false,
                    ),
                ],
            },
            note(w("cn_addresses_note").into()),
        ],
    };
    Page {
        id: ADDRESSES.into(),
        title: w("cn_addresses").into(),
        description: plenty_ui::words::word("plenty_core_server_either").into(),
        sections,
    }
}

fn backups(app: &App) -> Page {
    use plenty_ui::settings::Value as V;
    let b = get(app, BACKUPS_PATH);
    let sections = match &b {
        None => waiting(app, BACKUPS_PATH),
        Some(b) => {
            let keep = b.get("keepMonths").and_then(Value::as_i64).unwrap_or(3);
            let server: Vec<Row> = list(Some(b), "server")
                .into_iter()
                .map(|x| {
                    action_with(
                        s(x, "date").unwrap_or("?").into(),
                        "restore",
                        Some(w("cn_restore_info").into()),
                        Some(size(x.get("size").and_then(Value::as_i64).unwrap_or(0))),
                        false,
                    )
                })
                .collect();
            let phones: Vec<Row> = list(Some(b), "phones")
                .into_iter()
                .map(|x| Row::Note {
                    text: format!(
                        "{} · {} · {} · {}",
                        s(x, "phone").unwrap_or("?"),
                        s(x, "app").map(app_name).unwrap_or_default(),
                        x.get("made")
                            .and_then(Value::as_i64)
                            .map_or_else(String::new, |t| medium_date(t, app.sys.offset(t))),
                        size(x.get("size").and_then(Value::as_i64).unwrap_or(0))
                    ),
                })
                .collect();
            let none = || {
                vec![Row::Note {
                    text: w("cn_backups_none").into(),
                }]
            };
            vec![
                Section {
                    label: None,
                    rows: vec![
                        Row::Action {
                            title: w("cn_backup_now").into(),
                            info: None,
                            id: "backup_now",
                            value: None,
                            danger: false,
                            icon: Some("backup"),
                        },
                        Row::Choice {
                            title: w("cn_keep").into(),
                            info: Some(w("cn_keep_info").into()),
                            key: "keep_months",
                            options: [1, 3, 6, 12, 0]
                                .iter()
                                .map(|m| {
                                    (
                                        V::Int(*m),
                                        if *m == 0 {
                                            w("cn_forever").to_string()
                                        } else {
                                            plural("cn_months_n", *m as usize, &[])
                                        },
                                    )
                                })
                                .collect(),
                            chosen: V::Int(keep),
                        },
                    ],
                },
                Section {
                    label: Some(w("cn_server_backups").into()),
                    rows: if server.is_empty() { none() } else { server },
                },
                Section {
                    label: Some(w("cn_phone_backups").into()),
                    rows: if phones.is_empty() { none() } else { phones },
                },
            ]
        }
    };
    Page {
        id: BACKUPS.into(),
        title: w("cn_backups").into(),
        description: w("cn_backups_desc").into(),
        sections: rest::with_history(app, sections),
    }
}

/// A deleted thing's name: private things are never named, here or on the web page.
fn deleted_name(x: &Value) -> String {
    if flag(x, "hidden") {
        w("cn_private_thing").into()
    } else {
        s(x, "name").unwrap_or("?").into()
    }
}

/// One deleted thing's key for choosing several: its collection and id.
fn deleted_key(x: &Value) -> String {
    format!(
        "{}\u{1f}{}",
        s(x, "c").unwrap_or(""),
        s(x, "id").unwrap_or("")
    )
}

/// Recently deleted's things, chosen ones first undone: what the select bar says and does (0.36.4, A25).
pub fn select_bar(app: &App) {
    let Some(win) = app.w.upgrade() else { return };
    let on_deleted = showing(app) && top(app) == DELETED;
    if !on_deleted {
        app.admin.borrow_mut().deleted_sel = None;
    }
    let sel = app.admin.borrow().deleted_sel.clone();
    let l = app.admin.borrow().data.get(DELETED_PATH).cloned();
    let total = list(l.as_ref(), "items").len();
    let n = sel.as_ref().map_or(0, BTreeSet::len);
    win.set_sel_show(sel.is_some());
    win.set_sel_count(plural("rd_n_selected", n, &[]).into());
    win.set_sel_all_chosen(total > 0 && n >= total);
    win.set_sel_action(if n > 0 {
        plural("rd_del_back_n", n, &[]).into()
    } else {
        SharedString::new()
    });
    win.set_w_sel_close(w("rd_sel_close").into());
    win.set_w_sel_all(w("rd_sel_all").into());
    win.set_w_sel_none(w("rd_sel_none").into());
}

/// The select bar's buttons: "close", "all", "none", "back".
pub fn select_pressed(app: &Rc<App>, what: &str) {
    let l = app.admin.borrow().data.get(DELETED_PATH).cloned();
    let items: Vec<Value> = list(l.as_ref(), "items").into_iter().cloned().collect();
    match what {
        "close" => app.admin.borrow_mut().deleted_sel = None,
        "all" => app.admin.borrow_mut().deleted_sel = Some(items.iter().map(deleted_key).collect()),
        "none" => app.admin.borrow_mut().deleted_sel = Some(BTreeSet::new()),
        "back" => {
            let chosen = app.admin.borrow().deleted_sel.clone().unwrap_or_default();
            let picked: Vec<(String, Value)> = items
                .iter()
                .filter(|x| chosen.contains(&deleted_key(x)))
                .map(|x| {
                    let body =
                        json!({ "c": s(x, "c").unwrap_or(""), "id": s(x, "id").unwrap_or("") });
                    (deleted_name(x), body)
                })
                .collect();
            if !picked.is_empty() {
                bring_back(app, picked);
            }
            return;
        }
        _ => return,
    }
    draw(app);
}

/// Puts several deleted things back, one call each, then says how many came back.
fn bring_back(app: &Rc<App>, picked: Vec<(String, Value)>) {
    let n = picked.len();
    dialog::ask(
        app,
        w("rd_del_back_title").into(),
        plural("rd_del_back_sure", n, &[]),
        plural("rd_del_back_n", n, &[]),
        false,
        move |app| {
            let Some(p) = app.phone.clone() else { return };
            let busy = plenty_ui::busy::start();
            std::thread::spawn(move || {
                let _busy = busy;
                let mut missed: Vec<String> = Vec::new();
                for (name, body) in &picked {
                    let path = format!("{DELETED_PATH}/restore");
                    if p.client.call("POST", &path, Some(body)).is_err() {
                        missed.push(name.clone());
                    }
                }
                later(move |app| {
                    let back = n - missed.len();
                    app.admin.borrow_mut().deleted_sel = None;
                    if missed.is_empty() {
                        say(app, &plural("rd_del_back_done", n, &[]));
                    } else {
                        let words = fill(
                            "rd_del_some_back",
                            &[&back.to_string(), &n.to_string(), &missed.join(", ")],
                        );
                        dialog::problem(app, w("cn_admin"), &words);
                    }
                    forget_all(app, &[DELETED_PATH.to_string()]);
                    draw(app);
                });
            });
        },
        |_| {},
    );
}

/// Recently deleted: everything deleted in the last 30 days, each with Put back.
fn deleted(app: &App) -> Page {
    let l = get(app, DELETED_PATH);
    let sel = app.admin.borrow().deleted_sel.clone();
    let sections = match &l {
        None => waiting(app, DELETED_PATH),
        Some(l) => {
            let rows: Vec<Row> = list(Some(l), "items")
                .into_iter()
                .map(|x| {
                    let by = s(x, "by")
                        .map(|b| fill("cn_deleted_by", &[b]))
                        .unwrap_or_default();
                    let old = if flag(x, "oldInstall") {
                        format!(" · {}", w("cn_deleted_old"))
                    } else {
                        String::new()
                    };
                    let line = format!(
                        "{} · {} · {}{by}{old}",
                        s(x, "kind").unwrap_or(""),
                        s(x, "owner").unwrap_or(""),
                        fill(
                            "cn_deleted_when",
                            &[&ago(x.get("deleted").and_then(Value::as_i64))]
                        )
                    );
                    // the line under each one (what, whose, when): Action's info is only spoken, never shown
                    match &sel {
                        Some(chosen) => Row::Toggle {
                            title: deleted_name(x),
                            info: None,
                            key: "del_sel",
                            on: chosen.contains(&deleted_key(x)),
                            summary: None,
                        }
                        .lined(&line),
                        None => {
                            action_with(deleted_name(x), "put_back", None, None, false).lined(&line)
                        }
                    }
                })
                .collect();
            let several = sel.is_none() && rows.len() >= 2;
            // your own deleted things, and the deletes held for your answer (0.36.0): never a dead end
            let asks = if held(app).is_empty() {
                None
            } else {
                Some(w("cn_held_title").to_string())
            };
            let mine = page_row(
                w("cn_deleted_mine").into(),
                "bin",
                MINE_DELETED.into(),
                asks,
            );
            vec![
                note(w("cn_deleted_info").into()),
                Section {
                    label: None,
                    rows: if several {
                        vec![
                            mine,
                            action_with(w("rd_del_select").into(), "del_select", None, None, false)
                                .lined(w("rd_del_select_info")),
                        ]
                    } else {
                        vec![mine]
                    },
                },
                Section {
                    label: None,
                    rows: if rows.is_empty() {
                        vec![Row::Note {
                            text: w("cn_deleted_none").into(),
                        }]
                    } else {
                        rows
                    },
                },
            ]
        }
    };
    Page {
        id: DELETED.into(),
        title: w("cn_deleted").into(),
        description: w("cn_deleted_desc").into(),
        sections,
    }
}

/// The collections the server can download, with their names (in the server's order).
fn collections(o: Option<&Value>) -> Vec<(String, String)> {
    o.and_then(|o| o.get("collections"))
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or(k).to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn download(app: &App, id: &str) -> Page {
    use plenty_ui::settings::Value as V;
    let o = get(app, OVERVIEW);
    let who = app.admin.borrow().download_who.clone();
    let sections = match &o {
        None => waiting(app, OVERVIEW),
        Some(o) => {
            let mut options = vec![(
                V::Text(String::new()),
                w("cn_download_everyone").to_string(),
            )];
            for p in list(Some(o), "people")
                .into_iter()
                .chain(list(Some(o), "removed"))
            {
                options.push((
                    V::Text(s(p, "id").unwrap_or("").into()),
                    s(p, "name").unwrap_or("?").into(),
                ));
            }
            let counts = o.get("counts");
            vec![
                Section {
                    label: None,
                    rows: vec![Row::Choice {
                        title: w("cn_download_whose").into(),
                        info: None,
                        key: "download_who",
                        options,
                        chosen: V::Text(who.clone().unwrap_or_default()),
                    }],
                },
                Section {
                    label: None,
                    rows: collections(Some(o))
                        .into_iter()
                        .map(|(coll, name)| {
                            let value = who.is_none().then(|| {
                                counts
                                    .and_then(|c| c.get(&coll))
                                    .and_then(Value::as_i64)
                                    .unwrap_or(0)
                                    .to_string()
                            });
                            action_with(name, "download_one", None, value, false)
                        })
                        .collect(),
                },
            ]
        }
    };
    Page {
        id: id.into(),
        title: w("cn_download").into(),
        description: w("cn_download_desc").into(),
        sections,
    }
}

/// Downloads one collection (everyone's, or one person's) and saves it where the person picks.
fn download_one(app: &Rc<App>, coll: String, name: String) {
    let Some(p) = app.phone.clone() else { return };
    say(app, &fill("cn_download_getting", &[&name]));
    let who = app.admin.borrow().download_who.clone();
    std::thread::spawn(move || {
        let path = format!(
            "/api/v1/web/download/{coll}{}",
            who.map(|w| format!("?person={}", percent(&w)))
                .unwrap_or_default()
        );
        let r = p.client.download(&path);
        later(move |app| match r {
            Err(e) => dialog::problem(app, w("cn_download"), &connect_api::problem(&e).text),
            Ok(bytes) => {
                let ext = match coll.as_str() {
                    "contacts" => "vcf",
                    "events" => "ics",
                    "calls" | "todo" => "csv",
                    "notes" => "zip",
                    _ => "json",
                };
                let day = medium_iso(now() + app.sys.offset(now()));
                let file = format!("plenty-{coll}-{day}.{ext}");
                app.sys.save_file(
                    &file,
                    bytes,
                    Box::new(|ok| {
                        later(move |app| {
                            if ok {
                                say(app, w("cn_download_saved"));
                            } else {
                                dialog::problem(app, w("cn_download"), w("cn_download_not_saved"));
                            }
                        })
                    }),
                );
            }
        });
    });
}

/// "2026-12-13" for a local time in ms.
fn medium_iso(local_ms: i64) -> String {
    let days = local_ms.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

// ------------------------------------------------------------------ Add a device (the Kotlin JoinQr)

/// What the Add a device dialog shows.
#[derive(Default)]
pub struct AddPhone {
    people: Vec<(String, String)>,
    person: Option<String>,
    link: Option<String>,
    asked: u32,
}

/// Add a device: whose it is, the QR code, the addresses, Copy link, New code (the same dialog as the web page's).
pub fn add_phone(app: &Rc<App>, person: Option<String>) {
    let o = app.admin.borrow().data.get(OVERVIEW).cloned();
    let Some(o) = o else {
        // not loaded yet: load it, then come back here
        let Some(p) = app.phone.clone() else { return };
        std::thread::spawn(move || {
            let r = p.client.call("GET", OVERVIEW, None);
            later(move |app| match r {
                Ok(v) => {
                    app.admin.borrow_mut().data.insert(OVERVIEW.into(), v);
                    add_phone(app, person);
                }
                Err(e) => dialog::problem(app, w("cn_add_phone"), &connect_api::problem(&e).text),
            });
        });
        return;
    };
    let people = list(Some(&o), "people")
        .into_iter()
        .map(|p| {
            (
                s(p, "id").unwrap_or("").to_string(),
                s(p, "name").unwrap_or("?").to_string(),
            )
        })
        .collect();
    *app.add.borrow_mut() = AddPhone {
        people,
        person,
        ..AddPhone::default()
    };
    if let Some(win) = app.w.upgrade() {
        win.set_qr_title(w("cn_add_phone").into());
        win.set_qr_who_label(w("cn_add_phone_who").into());
        win.set_qr_who_hint(w("cn_add_phone_who_hint").into());
        win.set_qr_body(w("cn_qr_body").into());
        win.set_qr_description(w("cn_qr_description").into());
        win.set_qr_copy(w("cn_copy_link").into());
        win.set_qr_new(w("cn_new_code").into());
        win.set_qr_done(w("cn_done").into());
        win.set_qr_go_addresses(w("cn_go_addresses").into());
        win.set_dialog(4);
    }
    make_code(app);
}

fn who(app: &App) -> String {
    let a = app.add.borrow();
    a.person
        .as_ref()
        .and_then(|id| {
            a.people
                .iter()
                .find(|(i, _)| i == id)
                .map(|(_, n)| n.clone())
        })
        .unwrap_or_else(|| w("cn_someone_new").into())
}

/// Asks the server for a new code for the person chosen and shows it.
fn make_code(app: &Rc<App>) {
    let Some(win) = app.w.upgrade() else { return };
    let mine = {
        let mut a = app.add.borrow_mut();
        a.asked += 1;
        a.link = None;
        a.asked
    };
    win.set_qr_who(who(app).into());
    win.set_qr_making(w("cn_qr_making").into());
    win.set_qr_problem(SharedString::new());
    win.set_qr_has_code(false);
    win.set_qr_show_go(false);
    let Some(p) = app.phone.clone() else { return };
    let person = app.add.borrow().person.clone();
    std::thread::spawn(move || {
        let r = p.client.call(
            "POST",
            "/api/v1/web/invite",
            Some(&json!({ "person": person })),
        );
        later(move |app| {
            if app.add.borrow().asked != mine {
                return;
            }
            let Some(win) = app.w.upgrade() else { return };
            if win.get_dialog() != 4 {
                return;
            }
            win.set_qr_making(SharedString::new());
            match r {
                Err(e) => {
                    let pr = connect_api::problem(&e);
                    win.set_qr_problem(pr.text.as_str().into());
                    win.set_qr_show_go(pr.code.as_deref() == Some("address"));
                }
                Ok(v) => show_code(app, &v),
            }
        });
    });
}

fn show_code(app: &App, r: &Value) {
    let Some(win) = app.w.upgrade() else { return };
    let Some(link) = s(r, "link") else { return };
    if let Some((wd, ht, px)) = plenty_ui::qr::rgba(link, 8) {
        let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&px, wd, ht);
        win.set_qr_image(Image::from_rgba8(buf));
    }
    let a = r.get("addresses");
    win.set_qr_home_label(plenty_ui::words::word("plenty_core_server_home").into());
    win.set_qr_home(
        a.and_then(|a| s(a, "home"))
            .unwrap_or(w("cn_not_set"))
            .into(),
    );
    win.set_qr_away_label(plenty_ui::words::word("plenty_core_server_away").into());
    win.set_qr_away(
        a.and_then(|a| s(a, "away"))
            .unwrap_or(w("cn_away_not_set"))
            .into(),
    );
    win.set_qr_joins(
        match r.pointer("/person/name").and_then(Value::as_str) {
            Some(n) => fill("cn_qr_joins_as", &[n]),
            None => w("cn_qr_once").into(),
        }
        .into(),
    );
    win.set_qr_copy(w("cn_copy_link").into());
    win.set_qr_link(link.into());
    win.set_qr_has_code(true);
    app.add.borrow_mut().link = Some(link.to_string());
}

/// The Add a device dialog's buttons: "who", "copy", "new", "addresses", "done".
pub fn add_phone_button(app: &Rc<App>, what: &str) {
    let Some(win) = app.w.upgrade() else { return };
    match what {
        "who" => {
            // a choice of who: Someone new, then everyone
            let (names, chosen) = {
                let a = app.add.borrow();
                let mut names = vec![w("cn_someone_new").to_string()];
                names.extend(a.people.iter().map(|(_, n)| n.clone()));
                let chosen = a
                    .person
                    .as_ref()
                    .and_then(|id| a.people.iter().position(|(i, _)| i == id))
                    .map_or(0, |i| i + 1);
                (names, chosen)
            };
            dialog::radio(
                app,
                w("cn_add_phone_who").into(),
                names,
                Some(chosen),
                |app, i| who_picked(app, Some(i)),
            );
        }
        "copy" => {
            let link = app.add.borrow().link.clone().unwrap_or_default();
            let ok = app.sys.copy(&link);
            win.set_qr_copy(w(if ok { "cn_copied" } else { "cn_copy_failed" }).into());
        }
        "new" => make_code(app),
        "addresses" => {
            win.set_dialog(0);
            open(app, ADDRESSES.into());
        }
        _ => {
            win.set_dialog(0);
            // someone may have joined while it showed
            forget(app, &[OVERVIEW]);
            draw(app);
            if !showing(app) {
                crate::home::check_now(app);
            }
        }
    }
}

/// Whose device: picked (None: cancelled, back to the code).
pub fn who_picked(app: &Rc<App>, i: Option<usize>) {
    if let Some(win) = app.w.upgrade() {
        win.set_dialog(4);
    }
    let Some(i) = i else { return };
    let new = if i == 0 {
        None
    } else {
        app.add.borrow().people.get(i - 1).map(|(id, _)| id.clone())
    };
    if new != app.add.borrow().person {
        app.add.borrow_mut().person = new;
        make_code(app);
    }
}

// ------------------------------------------------------------------ the People and Server tabs

fn rows_model(rows: Vec<MainRow>) -> ModelRc<MainRow> {
    ModelRc::new(VecModel::from(rows))
}

fn main_row(icon: &str, title: String, line: String, opens: bool, id: &str) -> MainRow {
    MainRow {
        icon: crate::icon(icon),
        title: title.into(),
        line: line.into(),
        opens,
        id: id.into(),
        initial: SharedString::new(),
        value: SharedString::new(),
    }
}

/// A name's first letter, as a capital ("Declan" → "D").
fn initial_of(name: &str) -> String {
    name.chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default()
}

/// The People and Server tabs (admins: the overview, so devices are counted; the redesign's People and Server).
pub fn draw_tabs(app: &App) {
    let Some(win) = app.w.upgrade() else { return };
    let h = app.home.borrow();
    let hello = h.hello.clone();
    let ov = h.overview.clone();
    drop(h);
    let me = hello
        .as_ref()
        .and_then(|v| v.pointer("/you/person/id"))
        .and_then(Value::as_str)
        .map(str::to_string);
    // People: each person, their initial, admin or not, and their devices
    let query = app.admin.borrow().people_query.trim().to_lowercase();
    let people = list(hello.as_ref(), "people");
    let users = list(ov.as_ref(), "users");
    let rows: Vec<MainRow> = people
        .iter()
        .filter(|p| query.is_empty() || s(p, "name").unwrap_or("").to_lowercase().contains(&query))
        .map(|p| {
            let id = s(p, "id").unwrap_or("");
            let name = s(p, "name").unwrap_or("?");
            let devices = users
                .iter()
                .find(|u| s(u, "id") == Some(id))
                .map_or(0, |u| list(Some(u), "devices").len());
            let mut line = Vec::new();
            if flag(p, "admin") {
                line.push(w("cn_admin_yes").to_string());
            }
            line.push(plural("cn_devices_count", devices, &[]));
            MainRow {
                initial: initial_of(name).into(),
                ..main_row(
                    "",
                    if Some(id) == me.as_deref() {
                        fill("cn_you", &[name])
                    } else {
                        name.into()
                    },
                    line.join(" · "),
                    true,
                    &format!("{PERSON}{id}"),
                )
            }
        })
        .collect();
    win.set_people_rows(rows_model(rows));
    win.set_people_admin(true);
    // "6 people · 14 devices" over the list (0.36.4, A8): a device is one of a person's, with its apps on it
    let phones_n: usize = list(ov.as_ref(), "users")
        .into_iter()
        .map(|u| list(Some(u), "devices").len())
        .sum();
    win.set_people_label(
        format!(
            "{} · {}",
            plural("cn_status_people", people.len(), &[]),
            plural("cn_devices_count", phones_n, &[])
        )
        .to_uppercase()
        .into(),
    );
    // Devices left the People tab (0.36.4, A11): each person's page has theirs, and Server › Devices has everyone's.
    // Under the people: invite links (A9), guests, the recycle bin and Undo after a merge (0.36.7: these were only on
    // the old People page, which nothing opens since the redesign)
    let more = if app.home.borrow().admin() {
        people_more(app, ov.as_ref())
    } else {
        Vec::new()
    };
    win.set_people_more(rows_model(more));
    win.set_people_devices_label(w("rd_people_more").to_uppercase().into());
    win.set_w_add_person(w("rd_add_person").into());
    // Server: the household's things, then the server
    // the server's own Home Assistant page says whether it's linked (hello's "homeAssistant" only says whether
    // this phone's person may use it); until that's in, hello's answer
    let ha = ov
        .as_ref()
        .and_then(|_| get(app, HA_PATH))
        .and_then(|v| v.get("connected").and_then(Value::as_bool))
        .or_else(|| {
            hello
                .as_ref()
                .and_then(|v| v.pointer("/homeAssistant/connected"))
                .and_then(Value::as_bool)
        })
        .unwrap_or(false);
    let last_backup = ov
        .as_ref()
        .and_then(|o| o.pointer("/backups/last"))
        .and_then(Value::as_i64)
        .filter(|t| *t > 0);
    // what teens and children asked for (0.36.0, F6): "2 requests waiting for you", or nothing
    let asks = ov.as_ref().and_then(|_| requests_line(app));
    // the Server tab as drawn (0.36.4, A18, A19): the server's own card, then the household's
    win.set_server_label(w("rd_server").to_uppercase().into());
    let is_admin = app.home.borrow().admin();
    let health = if is_admin { health::row(app) } else { None };
    let mut server_rows: Vec<MainRow> = health
        .map(|(title, line)| main_row("server", title, line, true, health::PAGE))
        .into_iter()
        .collect();
    let backups_line = if is_admin {
        health::backups_line(app)
    } else {
        None
    };
    server_rows.push(main_row(
        "archive",
        w("cn_backups").into(),
        backups_line
            .or_else(|| last_backup.map(|t| fill("rd_last_backup_line", &[&ago(Some(t))])))
            .unwrap_or_default(),
        true,
        BACKUPS,
    ));
    server_rows.push(main_row(
        "device",
        w("cn_phones").into(),
        health::devices_line(ov.as_ref()),
        true,
        PHONES,
    ));
    if rest::has(app, "away-guide") {
        server_rows.push(main_row(
            "globe",
            health::away_title(),
            if is_admin {
                health::away_line(app).unwrap_or_default()
            } else {
                String::new()
            },
            true,
            rest::more::AWAY,
        ));
    }
    server_rows.push(main_row(
        "data",
        health::storage_title(),
        String::new(),
        true,
        health::STORAGE_ALL,
    ));
    win.set_server_rows(rows_model(server_rows));
    win.set_web_label(w("rd_household").to_uppercase().into());
    let mut house_rows = vec![
        main_row(
            "eye-log",
            health::activity_title(),
            String::new(),
            true,
            health::ACTIVITY,
        ),
        main_row(
            "download",
            w("cn_download").into(),
            String::new(),
            true,
            DOWNLOAD,
        ),
    ];
    if rest::has(app, "emergency-sheet") {
        house_rows.push(main_row(
            "sos",
            rest::sheet::title(),
            String::new(),
            true,
            rest::sheet::SHEET,
        ));
    }
    house_rows.extend(vec![
        main_row(
            "bell",
            w("rd_requests").into(),
            asks.unwrap_or_default(),
            true,
            REQUESTS,
        ),
        main_row("bin", w("cn_deleted").into(), String::new(), true, DELETED),
        main_row(
            "home",
            w("cn_ha").into(),
            w(if ha {
                "cn_ha_linked"
            } else {
                "cn_ha_not_linked"
            })
            .into(),
            true,
            HA,
        ),
        main_row(
            "server",
            w("rd_server_settings").into(),
            String::new(),
            true,
            SERVER_SETTINGS,
        ),
        main_row(
            "qr",
            w("rd_sign_in_computer").into(),
            w("cn_web_short").into(),
            true,
            "scan_signin",
        ),
    ]);
    win.set_web_rows(rows_model(house_rows));
    win.set_server_note(SharedString::new());
    // the server's storage, for admins (Plenty Core 0.35.0's StorageMeter): its parts in the family's colours
    let meter = if app.home.borrow().admin() {
        storage_meter(app)
    } else {
        None
    };
    let green = slint::Color::from_rgb_u8(0x2D, 0x6A, 0x4F);
    let colours = [green, slint::Color::from_rgb_u8(0xF2, 0x99, 0x4A)];
    let (summary, parts) = meter.map_or_else(Default::default, |m| {
        let parts: Vec<crate::MeterPart> = m
            .parts
            .into_iter()
            .enumerate()
            .map(|(i, p)| crate::MeterPart {
                label: p.label.into(),
                value: p.value.into(),
                start: p.start,
                share: p.share,
                colour: if p.free {
                    slint::Color::from_argb_u8(0, 0, 0, 0)
                } else {
                    colours.get(i).copied().unwrap_or(green)
                },
            })
            .collect();
        (m.summary, parts)
    });
    win.set_meter_summary(summary.into());
    win.set_meter_parts(ModelRc::new(VecModel::from(parts)));
    let enc = app.phone.as_ref().is_some_and(|p| p.client.is_encrypted());
    let version = hello
        .as_ref()
        .and_then(|v| v.get("version"))
        .and_then(Value::as_str)
        .unwrap_or("");
    win.set_server_footer(
        format!(
            "{} · {}",
            w(if enc {
                "cn_server_encrypted"
            } else {
                "cn_server_storage"
            }),
            fill("rd_plenty_connect_version", &[version])
        )
        .into(),
    );
}

/// People's + (0.36.7, the redesign's §4.5): one centred menu, Add a person (the welcome pack), Invite link and Add
/// a guest (each when the server has it); with neither of the others, the welcome pack opens straight away.
fn add_menu(app: &Rc<App>) {
    let mut ways: Vec<(String, String, bool, dialog::Then)> = vec![(
        w("rd_add_person").into(),
        w("rd_add_person_line").into(),
        false,
        Box::new(|app: &Rc<App>| rest::more::open_pack(app, None)),
    )];
    if rest::has(app, "invite-links") {
        ways.push((
            w("rd_add_invite").into(),
            w("rd_add_invite_line").into(),
            false,
            Box::new(|app: &Rc<App>| open(app, rest::INVITES.to_string())),
        ));
    }
    if rest::has(app, "guests") {
        ways.push((
            w("rd_add_guest").into(),
            w("rd_add_guest_line").into(),
            false,
            Box::new(|app: &Rc<App>| open(app, rest::GUESTS.to_string())),
        ));
    }
    if ways.len() == 1 {
        rest::more::open_pack(app, None);
        return;
    }
    dialog::choose(app, w("rd_add_title").into(), String::new(), ways);
}

/// The rows under the people on the People tab, for admins (0.36.7): invite links ("1 invite link waiting" while one
/// is), guests, the recycle bin (how many are in it), and Undo for a merge just made.
fn people_more(app: &App, ov: Option<&Value>) -> Vec<MainRow> {
    let mut rows = Vec::new();
    if rest::has(app, "invite-links") {
        let (title, line) =
            rest::invites_waiting(app).unwrap_or_else(|| (rest::rw("invites"), String::new()));
        rows.push(main_row("link", title, line, true, rest::INVITES));
    }
    if rest::has(app, "guests") {
        rows.push(main_row(
            "people",
            rest::rw("guests"),
            String::new(),
            true,
            rest::GUESTS,
        ));
    }
    let removed = list(ov, "removed").len();
    rows.push(main_row(
        "bin",
        w("cn_bin").into(),
        if removed > 0 {
            plural("rd_bin_count", removed, &[])
        } else {
            String::new()
        },
        true,
        BIN,
    ));
    if let Some(row) = rest::merge_undo_row(app) {
        rows.push(main_row("undo", row.0, row.1, false, "rest_merge_undo"));
    }
    rows
}

/// "Search people" on the People tab.
pub fn people_searched(app: &App, text: &str) {
    app.admin.borrow_mut().people_query = text.to_string();
    draw_tabs(app);
}

/// A row on the People or Server tab.
pub fn tab_row(app: &Rc<App>, id: &str) {
    match id {
        "" => {}
        "scan_signin" => crate::signin::scan(app),
        "add_device" => add_phone(app, None),
        // the new member pack when the server has it (0.36.7); the old name-only form for a server without it
        "add_person" if rest::more::has_pack(app) => add_menu(app),
        "add_person" => act(app, PEOPLE, "add_person", 0, 0),
        "rest_merge_undo" => act(app, PEOPLE, "rest_merge_undo", 0, 0),
        id => open(app, id.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_sizes_read_as_androids() {
        // 13 December 2026, 10 pm in Sydney (UTC+11): still the 13th there, the 13th in UTC too
        assert_eq!(
            medium_date(1_797_159_600_000, 11 * 3_600_000),
            "13 Dec 2026"
        );
        assert_eq!(medium_date(0, 0), "1 Jan 1970");
        assert_eq!(size(512), "512 B");
        assert_eq!(size(1_258_291), "1.2 MB");
        assert_eq!(size(30_000_000), "30 MB");
        assert_eq!(size(-5), "0 B");
        assert_eq!(app_name("todo"), "Plenty To Do");
        assert_eq!(percent("a b/c"), "a%20b%2Fc");
    }

    #[test]
    fn disk_sizes_are_in_one_unit_everywhere() {
        // 0.36.7: Home's health card and the Server tab's storage meter say the same size for the same disk
        let total: u64 = 9_236_000_000_000; // 8.4 TiB, as the test server's disk
        assert_eq!(size(9_236_000_000_000), "9.2 TB");
        for b in [0u64, 999, 1_000, 249_000_000_000, 8_950_000_000_000, total] {
            let i = i64::try_from(b).unwrap_or(i64::MAX);
            assert_eq!(size(i), plenty_ui::foundations::size(b), "{b}");
        }
        let m = plenty_ui::foundations::meter(&[("Used".into(), 249_000_000_000)], total);
        assert!(
            m.summary.contains(&size(9_236_000_000_000)),
            "{}",
            m.summary
        );
    }

    #[test]
    fn the_logo_covers_under_a_tenth_of_a_join_code() {
        // Core's QrCode draws the code 16 px inside its box and the logo at a fifth of the box (at most 56 px), with
        // a white edge; the code mends a quarter of itself (error correction Q), so a logo under a tenth of it never
        // stops a phone reading it. A join link as long as a real one: both addresses, the code and the key.
        let (home, away) = ("192.168.1.20:8443", "connect.example.org");
        let (code, key) = ("A".repeat(24), "b".repeat(44));
        let link = format!("plentyconnect://join?v=2&h={home}&a={away}&c={code}&k={key}");
        let (size, _) = plenty_ui::qr::squares(&link).expect("fits");
        let inner = (size - 8) as f64;
        for box_px in [200.0_f64, 240.0, 260.0] {
            let module = (box_px - 16.0) / size as f64;
            let logo = (box_px * 0.2).min(56.0);
            let covered = (logo / module + 1.0).powi(2);
            let part = covered / (inner * inner);
            assert!(part < 0.1, "{box_px} px: {part:.3}");
        }
    }
}
