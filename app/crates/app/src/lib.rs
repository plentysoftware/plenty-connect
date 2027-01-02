//! The Plenty Connect phone app in Rust (outline Part B, step 3). Milestone M1: the shell of today's app (not joined,
//! joined with its four tabs), first open, joining by a scanned code or a `plentyconnect://join` link, the takeover
//! from the Kotlin app (so a joined phone stays joined), and the door for the other Plenty apps.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use plenty_sync::link::JoinLink;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

mod admin;
mod apps;
mod dialog;
pub mod door;
mod getting;
mod home;
mod join;
pub mod phone;
mod privacy;
mod settings;
mod signin;
mod whats_new;
pub mod words;
mod words_table;

#[cfg(target_os = "android")]
mod android;

use words::w;

slint::include_modules!();
plenty_ui::slint_glue!(ConnectWindow, app_icon);
plenty_ui::colour_glue!(ConnectWindow, 6);
plenty_ui::lock_glue!(ConnectWindow);
plenty_ui::join_glue!(ConnectWindow);
// the loading bar (Plenty Core 0.34.0): `wire_busy`, and the menus Rust opens: `open_centred` and the rest
plenty_ui::busy_glue!(ConnectWindow);
plenty_ui::menu_glue!(ConnectWindow);
// the start work that waits for the first frame (Plenty Core 0.34.4): `wire_first_frame`
plenty_ui::first_frame_glue!(ConnectWindow);
// the dialog Rust opens (Plenty Core 0.34.3), for the screenshot notice (Plenty Core 0.34.7): `open_screenshot_notice`
// and `watch_for_screenshots`
plenty_ui::ask_glue!(ConnectWindow);

/// The app's own icons (today's drawables as SVG), for rows Plenty Core has no icon for (Plenty Core 0.34.8 has
/// apps, people, device and download, so the app's own copies went).
fn app_icon(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "server" => include_bytes!("../ui/icons/server.svg"),
        "qr" => include_bytes!("../ui/icons/qr.svg"),
        _ => return None,
    })
}

/// An icon by name (Plenty Core's, then the app's), for the main screen's rows.
fn icon(name: &str) -> slint::Image {
    plenty_ui::icons::svg(name)
        .or_else(|| app_icon(name))
        .and_then(|b| slint::Image::load_from_svg_data(b).ok())
        .unwrap_or_default()
}

/// The app colour: navy (the redesign, 0.30.0).
pub const BAR: u32 = 0x0F1F3A;
/// The accent: the Plenty green (its lighter shade is used for words and icons on dark).
pub const ACCENT: u32 = 0x0B6E4F;
/// 0.22.0's colours: anyone still on them moves to the new ones; anyone who chose their own keeps them.
pub const OLD_BAR: u32 = 0x13233F;
/// 0.22.0's accent.
pub const OLD_ACCENT: u32 = 0x2FBF71;

/// What only the phone can do, so the rest runs (and is tested) anywhere. Called from the screen's thread and from
/// background threads.
pub trait System: Send + Sync {
    /// A join link that arrived while the app was open (left by ConnectJoinActivity), taken once.
    fn arrived_link(&self) -> Option<String> {
        None
    }
    /// Scans a QR code, saying `prompt` over the camera; `then` gets its text, or None.
    fn scan(&self, prompt: &str, then: Box<dyn FnOnce(Option<String>) + Send>);
    /// What the server calls this phone until it's renamed ("Google Pixel 9a").
    fn device_name(&self) -> String;
    /// Opens a link in the browser.
    fn open_link(&self, url: &str);
    /// Whether the phone is in dark mode.
    fn dark(&self) -> bool;
    /// Notes a line in the log (ids and counts only).
    fn log(&self, line: &str);
    /// The other Plenty apps on this phone this app trusts (packages).
    fn others(&self) -> Vec<String> {
        Vec::new()
    }
    /// Another app's sync state through its door (Plenty Core 0.35.4's `state`, with its first pull's progress), for
    /// Getting your things (0.36.7, A23); None when it has no door or didn't answer.
    fn sync_state(&self, _pkg: &str) -> Option<plenty_sync::state::SyncState> {
        None
    }
    /// Another app's status through its door; None when it has no door (too old) or didn't answer.
    fn status(&self, _pkg: &str) -> Option<plenty_sync::family::Status> {
        None
    }
    /// Another app's name on the phone.
    fn label(&self, _pkg: &str) -> Option<String> {
        None
    }
    /// Another app's version code (Android's `versionCode`), or None when it can't be read: Home keeps each app's
    /// drawn icon until it changes (0.35.3).
    fn app_version(&self, _pkg: &str) -> Option<i64> {
        None
    }
    /// Another app's icon, `size` pixels square, as premultiplied RGBA.
    fn icon(&self, _pkg: &str, _size: i32) -> Option<Vec<u8>> {
        None
    }
    /// Another app's join-once screen with `link`; `then` gets its answer (`JoinOnce::from_answer`).
    fn join_once(
        &self,
        _pkg: &str,
        _link: &str,
        _device: &str,
        then: Box<dyn FnOnce(Option<String>) + Send>,
    ) {
        then(None);
    }
    /// The phone's time zone offset at `at` (milliseconds).
    fn offset(&self, _at: i64) -> i64 {
        0
    }
    /// The phone's time zone by name ("Australia/Melbourne"), for the I'm OK check (0.36.4).
    fn zone_id(&self) -> String {
        "UTC".into()
    }
    /// Copies words; whether it worked.
    fn copy(&self, _text: &str) -> bool {
        false
    }
    /// Opens a `mailto:` link in the person's email app; false when there's none (Send feedback says so).
    fn send_email(&self, url: &str) -> bool {
        self.open_link(url);
        true
    }
    /// Saves `bytes` in a file the person picks (named `name` to start with); `then` says whether it worked.
    fn save_file(&self, _name: &str, _bytes: Vec<u8>, then: Box<dyn FnOnce(bool) + Send>) {
        then(false);
    }
    /// Whether the phone shows times on the 24-hour clock.
    fn h24(&self) -> bool {
        true
    }
    /// Opens Android's print screen (a printer, or Save as PDF) for a PDF the app made (0.36.3, the emergency
    /// sheet). An error when the phone can't print.
    fn print(&self, _title: &str, _pdf: &[u8]) -> Result<(), String> {
        Err("This phone can't print.".into())
    }
    /// Picks a file to open; `then` gets its address, or None.
    fn pick_file(&self, then: Box<dyn FnOnce(Option<String>) + Send>) {
        then(None);
    }
    /// The name a picked file shows.
    fn display_name(&self, _address: &str) -> Option<String> {
        None
    }
    /// A picked file to read from as a stream, and its size.
    fn open_read(&self, _address: &str) -> Option<(Box<dyn std::io::Read + Send>, u64)> {
        None
    }
    /// The phone's region ("AU").
    fn country(&self) -> String {
        "AU".into()
    }
    /// Android's version, for feedback's details ("16").
    fn android(&self) -> String {
        String::new()
    }
    /// Android's API level, for feedback's details (36).
    fn sdk(&self) -> i32 {
        0
    }
    /// The phone's maker and model, for feedback's details ("Google Pixel 9a").
    fn model(&self) -> String {
        String::new()
    }
    /// Opens one of Android's own settings pages ("accessibility", "notifications", "app").
    fn open_system(&self, _page: &str) {}
    /// Hides the app from screenshots and the recent apps' picture, or not.
    fn secure_screen(&self, _on: bool) {}
    /// Starts noticing screenshot tries (Android 14 and newer).
    fn watch_screenshots(&self) {}
    /// Whether a screenshot was tried since last asked.
    fn screenshot_tried(&self) -> bool {
        false
    }
    /// Takes one screenshot through Hide from screenshots (the notice's Allow screenshot once, Plenty Core 0.34.8).
    fn screenshot_once(&self) {}
    /// Whether the camera may be used (for QR codes).
    fn has_camera(&self) -> bool {
        false
    }
    /// Asks for the camera.
    fn ask_camera(&self) {}
    /// Android's fingerprint prompt (App lock); `then` hears whether it worked.
    fn ask_fingerprint(&self, then: Box<dyn FnOnce(bool) + Send>) {
        then(false);
    }
    /// Another Plenty app on this phone that's joined (its package and status), to join through.
    fn joined_here(&self) -> Option<(String, plenty_sync::family::Status)> {
        None
    }
    /// A one-time join link from another joined Plenty app here.
    fn code_from(&self, _pkg: &str) -> Result<JoinLink, String> {
        Err("This app needs updating first.".into())
    }
    /// Tells another app the phone's sync interval (minutes).
    fn interval_to(&self, _pkg: &str, _minutes: i32) {}
    /// Opens another installed app.
    fn open_app(&self, _pkg: &str) {}
    /// Sync now or resync in another app, through its door; None when it started, or the problem.
    fn sync_through(&self, _pkg: &str, _method: &str) -> Option<String> {
        Some("This app needs updating first.".into())
    }
    /// Another app leaves Plenty Connect, through its door; whether it did.
    fn leave_app(&self, _pkg: &str) -> bool {
        false
    }
    /// Joins another app through its door (Restock); None when it joined, or the problem.
    fn join_door(&self, _pkg: &str, _link: &str, _device: &str, _interval: i32) -> Option<String> {
        Some("This app needs updating first.".into())
    }
    /// The joined Plenty apps here to ask for a join code, best first (Plenty Core 0.34.0's donor order).
    fn donors(&self) -> Vec<(String, plenty_sync::family::Status)> {
        Vec::new()
    }
    /// Asks another app here for a join code for this app (its door's `code`), waiting a few seconds at most.
    fn ask_code(&self, _pkg: &str) -> Option<plenty_sync::family::Bundle> {
        None
    }
    /// Scans a join QR code (the camera asked for first when it must be); `then` gets what came back.
    fn scan_qr(
        &self,
        _prompt: &str,
        then: Box<dyn FnOnce(plenty_ui::join_start::Scanned) + Send + 'static>,
    ) {
        then(plenty_ui::join_start::Scanned::NoCamera);
    }
    /// The clipboard's words, for Paste a join link.
    fn paste(&self) -> Option<String> {
        None
    }
    /// Every Plenty app on this phone this app trusts (packages, with their names on the phone): Core's family list
    /// and any Plenty app Android finds by the family door's sign (Plenty Core 0.34.0's `family::installed`).
    fn installed(&self) -> Vec<(String, Option<String>)> {
        self.others().into_iter().map(|p| (p, None)).collect()
    }
    /// Opens a Plenty app's listing to install it: the phone's F-Droid app, or its page on plentysoftware.org.
    fn install(&self, package: &str) {
        self.open_link(&format!(
            "https://plentysoftware.org/apps/{}/",
            plenty_sync::family::find(package).map_or("", |a| a.slug)
        ));
    }
    /// The app's own folder (its kept icons), when there is one.
    fn files_dir(&self) -> Option<std::path::PathBuf> {
        None
    }
    /// Plans the I'm OK check's notices on this phone in place of any planned before (0.36.6; Core's reminders, in
    /// their channel named `channel`). An empty list takes them all away.
    fn plan_ok_asks(&self, _channel: &str, _asks: &[admin::okask::Ask]) {}
    /// Where the app was asked to open (a notice's tap: `imok:<when>`), or None.
    fn opened_place(&self) -> Option<String> {
        None
    }
}

thread_local! {
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
}

/// A join link that arrived while the app was open (Android's Resume), opened as if the app had started with it.
pub fn link_arrived() {
    if let Some(app) = APP.with(|a| a.borrow().clone()) {
        if let Some(text) = app.sys.arrived_link() {
            open_join_link(&app, &text, false);
        }
        // an I'm OK notice tapped while the app was open (0.36.6)
        if let Some(place) = app.sys.opened_place() {
            admin::okask::opened(&app, &place);
        }
    }
}

/// Runs `f` with the app, on the screen's thread, from anywhere (an answer from another thread).
fn later(f: impl FnOnce(&Rc<App>) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(app) = APP.with(|a| a.borrow().clone()) {
            f(&app);
        }
    });
}

struct App {
    w: slint::Weak<ConnectWindow>,
    phone: Option<Arc<phone::Phone>>,
    sys: Arc<dyn System>,
    link: RefCell<Option<JoinLink>>,
    home: RefCell<home::Home>,
    apps: RefCell<apps::Tab>,
    page: RefCell<Option<apps::AppPage>>,
    admin: RefCell<admin::Admin>,
    /// Getting your things after joining (0.36.7, A23).
    getting: RefCell<getting::Getting>,
    dialog: RefCell<dialog::Open>,
    add: RefCell<admin::AddPhone>,
    two_step: RefCell<signin::TwoStep>,
    settings: RefCell<settings::Settings>,
    privacy: RefCell<privacy::Privacy>,
}

/// Runs the app. `opened` is the `plentyconnect://join` link it was opened with, if any.
pub fn run(
    win: &ConnectWindow,
    phone: Option<Arc<phone::Phone>>,
    sys: Arc<dyn System>,
    opened: Option<String>,
) {
    apply_theme(
        win,
        &plenty_ui::theme::Choices::default(),
        sys.dark(),
        BAR,
        ACCENT,
    );
    words_on(win);
    wire_busy(win);
    let app = Rc::new(App {
        w: win.as_weak(),
        phone,
        sys,
        link: RefCell::new(None),
        home: RefCell::new(home::Home::default()),
        apps: RefCell::new(apps::Tab::default()),
        page: RefCell::new(None),
        admin: RefCell::new(admin::Admin::default()),
        getting: RefCell::new(getting::Getting::default()),
        dialog: RefCell::new(dialog::Open::default()),
        add: RefCell::new(admin::AddPhone::default()),
        two_step: RefCell::new(signin::TwoStep::default()),
        settings: RefCell::new(settings::Settings::default()),
        privacy: RefCell::new(privacy::Privacy::default()),
    });
    APP.with(|a| *a.borrow_mut() = Some(app.clone()));
    // Home as kept last time, drawn before anything is asked (plan A4)
    app.home.borrow_mut().opened = Some(std::time::Instant::now());
    home::load_cache(&app);
    settings::load(&app);
    // Simple mode (Plenty Core 0.35.0): nothing of Connect's moves into Settings; its four tabs are already its
    // everyday ones, so Accessibility says so
    plenty_ui::accessibility::set_simple_moves(&[]);
    settings::wire_lock(&app);
    // first open shows once; a phone that's already joined (through another app, or the old app's join screen)
    // never sees "Join your household"
    let welcome_done = app.phone.as_ref().is_some_and(|p| {
        p.client.is_joined()
            || plenty_model::source::Ledger::get(p.store.as_ref(), phone::WELCOME_DONE)
                .ok()
                .flatten()
                .is_some()
    });
    show_main(&app);
    if let Some(t) = app.home.borrow().opened {
        app.sys.log(&format!(
            "timing: first-frame {} ms",
            t.elapsed().as_millis()
        ));
    }
    first_open(&app, welcome_done);
    // What's new after an update, before the first screen (Plenty Core 0.35.0); a new install skips it
    if welcome_done {
        whats_new::at_start(&app);
    }
    // opened from an I'm OK notice (0.36.6): the full-screen I'm OK first
    if let Some(place) = app.sys.opened_place() {
        admin::okask::opened(&app, &place);
    }
    win.on_wn_done_pressed({
        let app = app.clone();
        move || whats_new::done(&app)
    });
    win.on_wn_back({
        let app = app.clone();
        move || whats_new::done(&app)
    });
    win.on_imok_ok({
        let app = app.clone();
        move || admin::okask::ok(&app)
    });
    win.on_gd_pressed({
        let app = app.clone();
        move |what, i| admin::guide_pressed(&app, what.as_str(), i)
    });
    // Settings › Set-up, rerun (0.36.7, A14)
    win.on_sr_pressed({
        let app = app.clone();
        move |what, i| admin::rerun_pressed(&app, what.as_str(), usize::try_from(i).unwrap_or(0))
    });
    // Getting your things (0.36.7, A23)
    win.on_gt_done({
        let app = app.clone();
        move || getting::done(&app)
    });
    win.on_gt_app({
        let app = app.clone();
        move |i| getting::tapped(&app, usize::try_from(i).unwrap_or(0))
    });
    win.on_imok_back({
        let app = app.clone();
        move || admin::okask::back(&app)
    });
    win.on_wn_open_skipped({
        let app = app.clone();
        move || whats_new::open_skipped(&app)
    });
    win.on_scan({
        let app = app.clone();
        move || scan(&app)
    });
    win.on_refresh({
        let app = app.clone();
        move || refresh(&app)
    });
    win.on_open_settings({
        let app = app.clone();
        move || settings::open(&app)
    });
    win.on_app_tapped({
        let app = app.clone();
        move |i| apps::tapped_home(&app, i as usize)
    });
    win.on_apps_tapped({
        let app = app.clone();
        move |on, i| apps::tapped(&app, on, i as usize)
    });
    win.on_tab_chosen({
        let app = app.clone();
        move |t| {
            apps::draw(&app);
            if t != 0 {
                apps::load_server(&app);
            }
        }
    });
    win.on_settings_tapped({
        let app = app.clone();
        move |s, r| {
            if settings::showing(&app) {
                settings::tapped(&app, s as usize, r as usize);
            } else if admin::showing(&app) {
                admin::tapped(&app, s as usize, r as usize);
            } else {
                apps::page_tapped(&app, s as usize, r as usize);
            }
        }
    });
    win.on_settings_toggled({
        let app = app.clone();
        move |s, r, on| {
            if settings::showing(&app) {
                settings::toggled(&app, s as usize, r as usize, on);
            } else if admin::showing(&app) {
                admin::toggled(&app, s as usize, r as usize, on);
            } else {
                apps::page_toggled(&app, s as usize, r as usize, on);
            }
        }
    });
    win.on_sel_pressed({
        let app = app.clone();
        move |what| admin::select_pressed(&app, what.as_str())
    });
    win.on_settings_back({
        let app = app.clone();
        move || {
            if settings::showing(&app) {
                settings::back(&app);
            } else if admin::showing(&app) {
                admin::back(&app);
            } else {
                apps::close(&app);
            }
        }
    });
    win.on_settings_searched({
        let app = app.clone();
        move |text| {
            if settings::showing(&app) {
                settings::searched(&app, &text);
            }
        }
    });
    win.on_dialog_answer({
        let app = app.clone();
        move |yes| dialog::answered(&app, yes)
    });
    win.on_form_go({
        let app = app.clone();
        move || dialog::form_go(&app)
    });
    win.on_form_cancel({
        let app = app.clone();
        move || dialog::form_cancel(&app)
    });
    win.on_form_edited({
        let app = app.clone();
        move |i, t| dialog::form_edited(&app, i as usize, t)
    });
    win.on_choice_picked({
        let app = app.clone();
        move |i| dialog::chosen(&app, (i >= 0).then_some(i as usize))
    });
    win.on_qr_button({
        let app = app.clone();
        move |what| admin::add_phone_button(&app, &what)
    });
    win.on_sh_place({
        let app = app.clone();
        move |i| admin::sheet(&app, "place", i, 0)
    });
    win.on_sh_right({
        let app = app.clone();
        move |i, r| admin::sheet(&app, "right", i, r)
    });
    win.on_sh_finish({
        let app = app.clone();
        move |done| admin::sheet(&app, if done { "done" } else { "cancel" }, 0, 0)
    });
    win.on_code_done_pressed({
        let app = app.clone();
        move || admin::code_done(&app)
    });
    {
        let app = app.clone();
        wire_colour(win, move |key, colour| {
            if settings::showing(&app) {
                settings::colour_used(&app, key, colour);
            } else {
                admin::colour_used(&app, key, colour);
            }
        });
    }
    win.on_main_row({
        let app = app.clone();
        move |id| admin::tab_row(&app, &id)
    });
    win.on_apps_searched({
        let app = app.clone();
        move |t| apps::searched(&app, &t)
    });
    win.on_apps_info_pressed({
        let app = app.clone();
        move || apps::info(&app)
    });
    win.on_big_picked({
        let app = app.clone();
        move |i, danger| dialog::big_picked(&app, (i >= 0).then_some(i as usize), danger)
    });
    win.on_settings_action({
        let app = app.clone();
        move |id| admin::top_action(&app, &id)
    });
    win.on_help_web({
        let app = app.clone();
        move || settings::help_web(&app)
    });
    win.on_fb_send({
        let app = app.clone();
        move |email, message, details| settings::feedback_send(&app, email, &message, details)
    });
    win.on_settings_menu_picked({
        let app = app.clone();
        move |i| admin::menu_picked(&app, i as usize)
    });
    win.on_people_searched({
        let app = app.clone();
        move |t| admin::people_searched(&app, &t)
    });
    win.on_ap_action({
        let app = app.clone();
        move |id| apps::ap_act(&app, &id)
    });
    win.on_hc_shortcut({
        let app = app.clone();
        move |id| admin::header_shortcut(&app, &id)
    });
    win.on_ap_back({
        let app = app.clone();
        move || apps::close(&app)
    });
    // a message's Undo (0.36.4, A10)
    win.on_message_undone({
        let app = app.clone();
        move |what| admin::message_undo(&app, &what)
    });
    // Home's health card opens Server health; its buttons are the fixes (0.36.4, K5)
    win.on_health_open({
        let app = app.clone();
        move || admin::open(&app, admin::health::PAGE.to_string())
    });
    win.on_health_fix({
        let app = app.clone();
        move |i| {
            let id = app.w.upgrade().and_then(|win| {
                win.get_health_fix_ids()
                    .row_data(usize::try_from(i).unwrap_or(usize::MAX))
            });
            if let Some(id) = id {
                admin::health::fix(&app, &id);
            }
        }
    });
    win.on_need_acted({
        let app = app.clone();
        move |i| home::need_acted(&app, i as usize)
    });
    win.on_join_all({
        let app = app.clone();
        move || home::join_all(&app)
    });
    win.on_sheet_open({
        let app = app.clone();
        move || admin::open_sheet_from_home(&app)
    });
    win.on_care_open({
        let app = app.clone();
        move |id| admin::care::open_page(&app, &id)
    });
    win.on_my_data_open({
        let app = app.clone();
        move || settings::open_page(&app, settings::MY_DATA)
    });
    win.on_j_pressed({
        let app = app.clone();
        move || join_pressed(&app)
    });
    if let Some(text) = opened {
        open_join_link(&app, &text, false);
    }
    // the start work the first screen doesn't need waits for its first frame (Plenty Core 0.34.4): Home is drawn
    // from what was kept, then the server is asked, the screenshot watch and the two-step watch start
    plenty_ui::first_frame::after_first_frame(move || {
        later(move |app| {
            if let Some(t) = app.home.borrow().opened {
                app.sys.log(&format!(
                    "timing: first frame drawn {} ms",
                    t.elapsed().as_millis()
                ));
            }
            if welcome_done {
                refresh(app);
            }
            watch_screenshots(app);
            signin::start(app);
        });
    });
}

/// The screenshot notice (Plenty Core 0.34.7; Declan, 25 Dec 2026): screenshots stay blocked by default (Hide from
/// screenshots), and one tried anyway while the app is open (Android 14 and newer say so) gets Core's notice: Keep
/// screenshots blocked (the main button, and Back), Allow screenshot once (Plenty Core 0.34.8) or Turn screenshots
/// on, with Do not show again under them. It replaces the one-time "Allow screenshots in Plenty Connect?" page.
fn watch_screenshots(app: &Rc<App>) {
    app.sys.watch_screenshots();
    let Some(win) = app.w.upgrade() else { return };
    let sys = app.sys.clone();
    let tried = move || sys.screenshot_tried();
    let weak = Rc::downgrade(app);
    let then = move |win: &ConnectWindow| {
        let Some(app) = weak.upgrade() else { return };
        let show = app
            .settings
            .try_borrow()
            .is_ok_and(|s| plenty_ui::screenshots::show_notice(&s.shared));
        if !show {
            return;
        }
        let weak = Rc::downgrade(&app);
        open_screenshot_notice(win, move |answer| {
            let Some(app) = weak.upgrade() else { return };
            screenshot_answered(&app, answer);
        });
    };
    watch_for_screenshots(&win, tried, then);
}

/// Keeps the notice's answer: Allow screenshot once takes the one and changes nothing else; Turn screenshots on lets
/// them through from now on; Do not show again keeps it quiet.
fn screenshot_answered(app: &App, answer: plenty_ui::screenshots::Answer) {
    if answer.once {
        app.sys.screenshot_once();
        return;
    }
    {
        let mut s = app.settings.borrow_mut();
        plenty_ui::screenshots::answer(&mut s.shared, answer);
        app.sys.secure_screen(s.shared.hide_screens);
    }
    settings::save(app);
}

fn words_on(win: &ConnectWindow) {
    win.set_qr_logo_label(plenty_ui::share_menu::logo_label(w("app_name")).into());
    win.set_w_settings(w("cn_settings").into());
    win.set_w_refresh(w("cn_refresh").into());
    win.set_w_home(w("rd_home").into());
    win.set_w_apps(w("cn_tab_apps").into());
    win.set_w_people(w("cn_tab_people").into());
    win.set_w_server(w("cn_tab_server").into());
    win.set_nj_title(w("cn_start_title").into());
    win.set_nj_body(w("cn_start_body").into());
    win.set_nj_scan(w("cn_start_scan").into());
    win.set_nj_small(w("cn_start_no_server").into());
    win.set_later_line("This tab comes in the next build.".into());
    win.set_w_home_apps(w("cn_home_apps").to_uppercase().into());
    win.set_apps_none(w("cn_apps_none").into());
}

fn show_main(app: &App) {
    home::draw(app);
}

fn refresh(app: &Rc<App>) {
    home::check_now(app);
}

fn first_open(app: &Rc<App>, done: bool) {
    let Some(win) = app.w.upgrade() else { return };
    if done {
        win.set_screen(0);
        return;
    }
    // the one screen (the redesign: no step dots, no "I agree" step). Join opens Plenty Core's one join flow, which
    // asks "Use Plenty Connect?" first when another Plenty app here is joined, else Scan and Paste on one page
    let mut s = plenty_ui::first_open::one_screen(w("app_name"), w("rd_fo_body"));
    s.main = w("rd_fo_join").into();
    s.second = w("rd_fo_backup").into();
    s.link = w("rd_fo_privacy").into();
    win.set_fo_title(s.title.into());
    win.set_fo_body(s.body.into());
    win.set_fo_tagline(s.tagline.into());
    win.set_fo_points(ModelRc::new(VecModel::from(Vec::<Point>::new())));
    win.set_fo_main(s.main.into());
    win.set_fo_second(s.second.into());
    win.set_fo_link(s.link.into());
    win.set_fo_footer(w("rd_fo_footer").into());
    win.set_fo_footer_link(w("rd_fo_footer_link").into());
    win.set_fo_label(SharedString::new());
    win.set_fo_step(0);
    win.set_fo_steps(1);
    win.set_screen(2);
    win.on_fo_next({
        let app = app.clone();
        // Join your household: Plenty Core's join flow; first open ends once it's joined ("Got it")
        move || join::open(&app)
    });
    win.on_fo_other({
        let app = app.clone();
        move || {
            // Bring in a backup: Settings' Your data (Plenty Core's bring-in); it never joins by itself
            finish_first_open(&app);
            settings::open_page(&app, plenty_ui::settings::ids::YOUR_DATA);
        }
    });
    win.on_fo_link_pressed({
        let app = app.clone();
        move || app.sys.open_link(plenty_ui::first_open::PRIVACY_URL)
    });
    win.on_fo_footer_pressed({
        let app = app.clone();
        move || app.sys.open_link("https://apps.plentysoftware.org/connect")
    });
}

fn finish_first_open(app: &Rc<App>) {
    if let Some(p) = app.phone.as_ref() {
        let _ = plenty_model::source::Ledger::put(p.store.as_ref(), phone::WELCOME_DONE, "1");
    }
    if let Some(win) = app.w.upgrade() {
        win.set_screen(0);
    }
    refresh(app);
}

pub(crate) fn scan(app: &Rc<App>) {
    let prompt = plenty_ui::words::word("plenty_scan_join_prompt");
    app.sys.scan(
        prompt,
        Box::new(move |got| {
            if let Some(text) = got {
                later(move |app| open_join_link(app, &text, true));
            }
        }),
    );
}

fn show_join(
    win: &ConnectWindow,
    link: &JoinLink,
    person: Option<&str>,
    state: &plenty_ui::join::State,
) {
    let v = plenty_ui::join::view(
        link.home.as_deref(),
        link.away.as_deref(),
        link.fingerprint.is_some(),
        person,
        state,
    );
    win.set_j_title(v.title.into());
    win.set_j_house(v.house.into());
    win.set_j_text(v.text.into());
    win.set_j_home_label(v.home.0.into());
    win.set_j_home(v.home.1.into());
    win.set_j_away_label(v.away.0.into());
    win.set_j_away(v.away.1.into());
    win.set_j_checked(v.checked_line.into());
    win.set_j_hint(v.name_hint.into());
    win.set_j_note(v.name_note.into());
    win.set_j_locked(v.locked_name.is_some());
    if let Some(n) = v.locked_name {
        win.set_j_name(n.into());
    }
    win.set_j_show_name(v.show_name);
    win.set_j_button(v.button.into());
    win.set_j_enabled(v.enabled);
    win.set_j_busy(matches!(
        state,
        plenty_ui::join::State::Joining | plenty_ui::join::State::Checking
    ));
    win.set_j_status(v.status.into());
}

/// A join link, scanned (`inside`) or handed in by another app or a web page. Already joined: says so. Otherwise
/// the join screen, checking the code with the server straight away only when it came from inside the app.
pub(crate) fn open_join_link(app: &Rc<App>, text: &str, inside: bool) {
    let Some(win) = app.w.upgrade() else { return };
    let Some(link) = JoinLink::parse(text) else {
        let what = if inside {
            "plenty_scan_not_join"
        } else {
            "plenty_connect_bad_link"
        };
        win.set_message(plenty_ui::words::word(what).into());
        return;
    };
    if let Some(p) = app.phone.clone() {
        if p.client.is_joined() {
            // joined, as far as this phone knows: ask the server first, since a phone removed on the web page only
            // finds out when it next asks (plan S6: joining again by link works the first time)
            let text = text.to_string();
            std::thread::spawn(move || {
                let _ = p.client.hello();
                later(move |app| {
                    let still = app.phone.as_ref().is_some_and(|p| p.client.is_joined());
                    if !still {
                        open_join_link(app, &text, inside);
                        return;
                    }
                    if let Some(win) = app.w.upgrade() {
                        let house = app
                            .phone
                            .as_ref()
                            .and_then(|p| p.client.server_name())
                            .unwrap_or_default();
                        win.set_message(
                            plenty_ui::words::fill("plenty_connect_already", &[&house]).into(),
                        );
                        win.set_screen(0);
                    }
                    home::draw(app);
                });
            });
            return;
        }
    }
    *app.link.borrow_mut() = Some(link.clone());
    win.set_screen(5);
    if !inside {
        show_join(
            &win,
            &link,
            None,
            &plenty_ui::join::State::Ready { house: None },
        );
        return;
    }
    show_join(&win, &link, None, &plenty_ui::join::State::Checking);
    let Some(p) = app.phone.clone() else { return };
    let weak = app.w.clone();
    std::thread::spawn(move || {
        let preview = p.client.preview(&link).ok().flatten();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(win) = weak.upgrade() {
                let person = preview.as_ref().and_then(|v| v.person.clone());
                show_join(
                    &win,
                    &link,
                    person.as_deref(),
                    &plenty_ui::join::State::Ready {
                        house: preview.map(|v| v.house),
                    },
                );
            }
        });
    });
}

fn join_pressed(app: &Rc<App>) {
    let Some(win) = app.w.upgrade() else { return };
    let Some(link) = app.link.borrow().clone() else {
        return;
    };
    if win.get_j_button() == plenty_ui::words::word("plenty_got_it") {
        win.set_screen(0);
        refresh(app);
        return;
    }
    let Some(p) = app.phone.clone() else { return };
    let name = win.get_j_name().to_string();
    let person = win.get_j_locked().then(|| name.clone());
    show_join(
        &win,
        &link,
        person.as_deref(),
        &plenty_ui::join::State::Joining,
    );
    let device = app.sys.device_name();
    let weak = app.w.clone();
    std::thread::spawn(move || {
        let given = if person.is_some() || name.trim().is_empty() {
            None
        } else {
            Some(name.trim().to_string())
        };
        let r = p.client.join(&link, &device, given.as_deref());
        let house = p.client.server_name().unwrap_or_default();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(win) = weak.upgrade() {
                let state = match r {
                    Ok(_) => plenty_ui::join::State::Joined { house },
                    Err(e) => plenty_ui::join::State::Failed(connect_api::problem(&e).text),
                };
                show_join(&win, &link, person.as_deref(), &state);
            }
        });
    });
}
