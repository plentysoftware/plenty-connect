//! The Plenty Connect phone app in Rust (outline Part B, step 3). Milestone M1: the shell of today's app (not joined,
//! joined with its four tabs), first open, joining by a scanned code or a `plentyconnect://join` link, the takeover
//! from the Kotlin app (so a joined phone stays joined), and the door for the other Plenty apps.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use plenty_sync::link::JoinLink;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

pub mod door;
pub mod phone;
pub mod words;

#[cfg(target_os = "android")]
mod android;

use words::{fill, w};

slint::include_modules!();
plenty_ui::slint_glue!(ConnectWindow);

/// Today's colours (navy bar, green accent), until the redesign.
pub const BAR: u32 = 0x13233F;
/// The accent.
pub const ACCENT: u32 = 0x2FBF71;

/// What only the phone can do, so the rest runs (and is tested) anywhere.
pub trait System {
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
    sys: Rc<dyn System>,
    link: RefCell<Option<JoinLink>>,
}

/// Runs the app. `opened` is the `plentyconnect://join` link it was opened with, if any.
pub fn run(
    win: &ConnectWindow,
    phone: Option<Arc<phone::Phone>>,
    sys: Rc<dyn System>,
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
}

/// The main screen from what the client knows (and, once hello answers, whether you're an admin and the server's
/// reached: `reached` None while checking).
fn show_main_with(app: &App, admin: bool, reached: Option<bool>) {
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
    let house = c
        .server_name()
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| w("app_name").to_string());
    let person = c.person_name().unwrap_or_default();
    win.set_subtitle(
        fill(
            if admin { "cn_top_admin" } else { "cn_top_you" },
            &[&house, &person],
        )
        .into(),
    );
    win.set_home_title(
        match reached {
            None => w("cn_status_checking"),
            Some(true) => w("cn_home_connected"),
            Some(false) => w("cn_home_problem"),
        }
        .into(),
    );
    let lines: Vec<Line> = [
        ("Household", Some(house)),
        ("You", c.person_name()),
        ("This phone", c.device_name()),
        ("At home", c.home()),
        ("Away", c.away()),
    ]
    .into_iter()
    .filter_map(|(l, v)| {
        Some(Line {
            label: l.into(),
            value: v.filter(|v| !v.is_empty())?.into(),
        })
    })
    .collect();
    win.set_home_lines(ModelRc::new(VecModel::from(lines)));
}

fn show_main(app: &App) {
    show_main_with(app, false, None);
}

/// Asks the server (hello) on another thread, then redraws.
fn refresh(app: &Rc<App>) {
    let Some(p) = app.phone.clone() else { return };
    if !p.client.is_joined() {
        return;
    }
    show_main(app);
    std::thread::spawn(move || {
        let r = p.client.hello();
        let ok = r.is_ok();
        let admin = r.as_ref().ok().is_some_and(|h| {
            h.pointer("/you/person/admin")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false)
        });
        later(move |app| show_main_with(app, admin, Some(ok)));
    });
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
