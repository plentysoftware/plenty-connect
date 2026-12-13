//! The Plenty Connect phone app in Rust (outline Part B, step 3). Milestone M1: the shell of today's app (not joined,
//! joined with its four tabs), first open, joining by a scanned code or a `plentyconnect://join` link, the takeover
//! from the Kotlin app (so a joined phone stays joined), and the door for the other Plenty apps.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use plenty_sync::link::JoinLink;
use slint::{ComponentHandle, ModelRc, VecModel};

mod apps;
pub mod door;
mod home;
pub mod phone;
pub mod words;

#[cfg(target_os = "android")]
mod android;

use words::w;

slint::include_modules!();
plenty_ui::slint_glue!(ConnectWindow);

/// Today's colours (navy bar, green accent), until the redesign.
pub const BAR: u32 = 0x13233F;
/// The accent.
pub const ACCENT: u32 = 0x2FBF71;

/// What only the phone can do, so the rest runs (and is tested) anywhere. Called from the screen's thread and from
/// background threads.
pub trait System: Send + Sync {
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
    /// Another app's status through its door; None when it has no door (too old) or didn't answer.
    fn status(&self, _pkg: &str) -> Option<plenty_sync::family::Status> {
        None
    }
    /// Another app's name on the phone.
    fn label(&self, _pkg: &str) -> Option<String> {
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
}

thread_local! {
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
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
    confirm: RefCell<Option<apps::Confirm>>,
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
    let app = Rc::new(App {
        w: win.as_weak(),
        phone,
        sys,
        link: RefCell::new(None),
        home: RefCell::new(home::Home::default()),
        apps: RefCell::new(apps::Tab::default()),
        page: RefCell::new(None),
        confirm: RefCell::new(None),
    });
    APP.with(|a| *a.borrow_mut() = Some(app.clone()));
    let welcome_done = app.phone.as_ref().is_some_and(|p| {
        plenty_model::source::Ledger::get(p.store.as_ref(), phone::WELCOME_DONE)
            .ok()
            .flatten()
            .is_some()
    });
    show_main(&app);
    first_open(&app, welcome_done);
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
        move || {
            // M4 brings Settings; for now, say so
            if let Some(win) = app.w.upgrade() {
                win.set_message("Settings come in a later build.".into());
            }
        }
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
        move |s, r| apps::page_tapped(&app, s as usize, r as usize)
    });
    win.on_settings_toggled({
        let app = app.clone();
        move |s, r, on| apps::page_toggled(&app, s as usize, r as usize, on)
    });
    win.on_settings_back({
        let app = app.clone();
        move || apps::close(&app)
    });
    win.on_dialog_answer({
        let app = app.clone();
        move |yes| apps::confirmed(&app, yes)
    });
    win.on_join_all({
        let app = app.clone();
        move || home::join_all(&app)
    });
    win.on_j_pressed({
        let app = app.clone();
        move || join_pressed(&app)
    });
    if let Some(text) = opened {
        open_link(&app, &text, false);
    }
    if welcome_done {
        refresh(&app);
    }
}

fn words_on(win: &ConnectWindow) {
    win.set_w_settings(w("cn_settings").into());
    win.set_w_refresh(w("cn_refresh").into());
    win.set_w_home(w("cn_tab_home").into());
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
    home::check(app);
}

fn first_open(app: &Rc<App>, done: bool) {
    let Some(win) = app.w.upgrade() else { return };
    if done {
        win.set_screen(0);
        return;
    }
    let all = plenty_ui::first_open::steps(true, false);
    let step = Rc::new(RefCell::new(0usize));
    let show: Rc<dyn Fn()> = {
        let app = app.clone();
        let all = all.clone();
        let step = step.clone();
        Rc::new(move || {
            let Some(win) = app.w.upgrade() else { return };
            let i = *step.borrow();
            if i >= all.len() {
                finish_first_open(&app);
                return;
            }
            let s = plenty_ui::first_open::screen(&all, i, w("app_name"), None);
            win.set_fo_title(s.title.into());
            win.set_fo_body(s.body.into());
            win.set_fo_tagline(s.tagline.into());
            win.set_fo_points(ModelRc::new(VecModel::from(
                s.points
                    .into_iter()
                    .map(|(t, b)| Point {
                        title: t.into(),
                        body: b.into(),
                    })
                    .collect::<Vec<_>>(),
            )));
            win.set_fo_main(s.main.into());
            win.set_fo_second(s.second.into());
            win.set_fo_label(s.step_label.into());
            win.set_fo_step(i as i32);
            win.set_fo_steps(all.len() as i32);
            win.set_screen(2);
        })
    };
    show();
    win.on_fo_next({
        let step = step.clone();
        let show = show.clone();
        move || {
            *step.borrow_mut() += 1;
            show();
        }
    });
    win.on_fo_other({
        let app = app.clone();
        move || {
            let at = *step.borrow();
            let s = plenty_ui::first_open::screen(&all, at, w("app_name"), None);
            match (s.second_link, all.get(at)) {
                // the full privacy policy opens and the step stays
                (Some(url), _) => app.sys.open_link(&url),
                // join: done with the welcome, then the camera
                (None, Some(plenty_ui::first_open::Step::Join)) => {
                    finish_first_open(&app);
                    scan(&app);
                }
                _ => {
                    *step.borrow_mut() += 1;
                    show();
                }
            }
        }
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

fn scan(app: &Rc<App>) {
    let prompt = plenty_ui::words::word("plenty_scan_join_prompt");
    app.sys.scan(
        prompt,
        Box::new(move |got| {
            if let Some(text) = got {
                later(move |app| open_link(app, &text, true));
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
fn open_link(app: &Rc<App>, text: &str, inside: bool) {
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
    if let Some(p) = app.phone.as_ref() {
        if p.client.is_joined() {
            let house = p.client.server_name().unwrap_or_default();
            win.set_message(plenty_ui::words::fill("plenty_connect_already", &[&house]).into());
            win.set_screen(0);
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
