//! Plenty Connect's Settings (the Kotlin `ConnectSettingsActivity`): every Plenty app's shared pages from plenty-ui,
//! in the same order, with the Plenty Connect page first (its "Sync now" checks the server, as this app keeps
//! nothing to sync), Notifications and Sync (0.36.4), Permissions (the camera, for QR codes), the look (no Format
//! page), Privacy and security (App lock), My data (0.36.4), and Help and feedback and About. No Your data, Backups
//! or Recycle bin. The person's choices and App lock are kept under the Kotlin app's own `Prefs` names, brought
//! across once at the takeover.

use std::rc::Rc;

use plenty_model::source::Ledger;
use plenty_ui::settings::{self, Page, Row, Value};
use plenty_ui::shared::{Ctx, Nav, Shared, Tapped};
use serde_json::{Map, Value as Json};

use crate::dialog::{self, Field};
use crate::words::{fill, w};
use crate::{later, App};

/// Where the Kotlin `Prefs` (the look, accessibility, region, App lock) are kept.
pub const PREFS: &str = "connect_app.prefs";

const REPO: &str = "https://github.com/plentysoftware/plenty-connect";

/// What Settings knows.
#[derive(Default)]
pub struct Settings {
    /// Settings is open (screen 1).
    pub open: bool,
    pub(crate) shared: Shared,
    lock: plenty_ui::lock::Lock,
    nav: Nav,
    /// The whole Kotlin `Prefs` map, kept so nothing it held is lost.
    prefs: Map<String, Json>,
    checking: bool,
    /// Sync now's last check answered (the card says "Synced" until the page is drawn after another change).
    checked: bool,
    /// A change that waits for App lock's PIN (turning a locked Simple mode off).
    after_pin: Option<(String, Value)>,
}

/// The shared pages' description of this app.
fn app_info() -> settings::App {
    settings::App {
        name: w("app_name").into(),
        description: w("cn_settings_desc").into(),
        connect: true,
        other_sync: false,
        backups: false,
        bin: false,
        own: Vec::new(),
        notifications: false,
        permissions: true,
        advanced: false,
        help_page: Some(format!("{REPO}#help")),
        version: env!("CARGO_PKG_VERSION").into(),
        home_assistant: false,
        widgets: Vec::new(),
        bottom_bar: true,
        // Connect keeps nothing of its own to export (the household's data is under Server › Download data)
        export: settings::Export::default(),
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn today(app: &App) -> (i32, u32, u32) {
    let days = (now() + app.sys.offset(now())).div_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y as i32, m as u32, d as u32)
}

fn ctx(app: &App) -> Ctx {
    let s = app.settings.borrow();
    Ctx {
        app: app_info(),
        bar: crate::BAR,
        accent: crate::ACCENT,
        phone_country: app.sys.country(),
        phone_first_day: None,
        today: today(app),
        licence: "GPL-3.0-or-later".into(),
        credits: vec!["Slint".into()],
        internet: true,
        your_data: Vec::new(),
        lock: (s.lock.on, s.lock.after_ms),
        // Plenty Connect reaches only the household's own server: no outside website or service
        online: Vec::new(),
        // the Connect app is always joined: Going online says it reaches only the household's server
        joined: true,
        privacy: Default::default(),
    }
}

/// Loads the kept choices and lock, and puts the look on the window.
pub fn load(app: &App) {
    let prefs: Map<String, Json> = app
        .phone
        .as_ref()
        .and_then(|p| Ledger::get(p.store.as_ref(), PREFS).ok().flatten())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    {
        let mut s = app.settings.borrow_mut();
        s.shared = Shared::from_prefs(&prefs);
        // 0.30.0: today's default colours become the new ones; colours a person chose stay theirs
        if s.shared.choices.bar == Some(crate::OLD_BAR) {
            s.shared.choices.bar = None;
        }
        if s.shared.choices.accent == Some(crate::OLD_ACCENT) {
            s.shared.choices.accent = None;
        }
        s.lock = plenty_ui::lock::Lock::from_prefs(&prefs);
        s.prefs = prefs;
    }
    look(app);
}

pub(crate) fn save(app: &App) {
    let text = {
        let mut s = app.settings.borrow_mut();
        let mut prefs = s.prefs.clone();
        for (k, v) in s.shared.to_prefs().into_iter().chain(s.lock.to_prefs()) {
            prefs.insert(k, v);
        }
        s.prefs = prefs.clone();
        serde_json::to_string(&prefs).unwrap_or_default()
    };
    if let Some(p) = app.phone.as_ref() {
        let _ = Ledger::put(p.store.as_ref(), PREFS, &text);
    }
}

/// The person's look on the window, and Hide from screenshots.
pub fn look(app: &App) {
    let Some(win) = app.w.upgrade() else { return };
    let s = app.settings.borrow();
    // on dark, the accent's lighter shade (the redesign's #11A778) for everything drawn in it: words, icons, switches
    // and chosen marks all read at 4.5:1 on the page, cards and menus (Plenty Core 0.35.0's contrast rule, DES-05)
    let t = plenty_ui::theme::Theme::for_app(
        &s.shared.choices,
        app.sys.dark(),
        crate::BAR,
        crate::ACCENT,
    );
    let accent = if t.dark {
        let menu = plenty_ui::theme::raised_on(t.page, true);
        plenty_ui::theme::readable_text_accent(crate::ACCENT, t.page, menu, false)
    } else {
        crate::ACCENT
    };
    crate::apply_theme(&win, &s.shared.choices, app.sys.dark(), crate::BAR, accent);
    win.set_long_messages(s.shared.choices.long_messages);
    app.sys.secure_screen(s.shared.hide_screens);
}

/// The Plenty Connect page's state, from the client.
fn connect_state(app: &App) -> settings::Connect {
    let checking = app.settings.borrow().checking;
    let every = crate::home::sync_minutes(app) as i64;
    let welcome_back = app
        .phone
        .as_ref()
        .filter(|p| !p.client.is_joined())
        .and_then(|_| app.sys.joined_here())
        .map(|(_, st)| (st.person.unwrap_or_default(), st.house.unwrap_or_default()));
    let Some(p) = app.phone.as_ref() else {
        return settings::Connect {
            description: None,
            note: Some(w("cn_connect_note").into()),
            joined: false,
            needs_rejoin: false,
            server: None,
            person: None,
            device: None,
            home: None,
            away: None,
            in_use: None,
            encrypted: settings::Encrypted::No,
            last_sync: 0,
            now: now(),
            last_problem: None,
            sync_now: settings::SyncNow::Idle,
            waiting_for: None,
            every,
            kinds: Vec::new(),
            welcome_back,
            stays_here: Vec::new(),
        };
    };
    let c = &p.client;
    settings::Connect {
        description: None,
        note: Some(w("cn_connect_note").into()),
        joined: c.is_joined(),
        needs_rejoin: c.needs_rejoin(),
        server: c.server_name(),
        person: c.person_name(),
        device: c.device_name(),
        home: c.home(),
        away: c.away(),
        // the quiet line under the two addresses (Plenty Core 0.34.9): which one the last call reached
        in_use: c.last_worked(),
        encrypted: if c.needs_rejoin() {
            settings::Encrypted::Rejoin
        } else if c.is_key_checked() {
            settings::Encrypted::Yes
        } else if c.is_encrypted() {
            settings::Encrypted::Unchecked
        } else {
            settings::Encrypted::No
        },
        last_sync: crate::home::last_sync_of_phone(app),
        now: now(),
        last_problem: None,
        sync_now: if checking {
            settings::SyncNow::Syncing
        } else if app.settings.borrow().checked {
            settings::SyncNow::Synced
        } else {
            settings::SyncNow::Idle
        },
        waiting_for: None,
        every,
        kinds: Vec::new(),
        welcome_back,
        stays_here: Vec::new(),
    }
}

/// Settings › Plenty Connect as the redesign has it (§9.2): no "Sync in the background" (Connect keeps nothing of
/// its own; each app keeps its own interval), Join all my apps, Scan and Paste for another household's code, and
/// one "Leave <household>" (for Connect, leaving is the whole phone leaving). 0.36.8: with "Remove this phone only"
/// just before it, for a phone being given away or reset (the person, their role and passphrase stay on the server).
fn connect_page(app: &App) -> settings::Page {
    let st = connect_state(app);
    let joined = st.joined;
    let mut page = settings::connect(&st);
    for sec in &mut page.sections {
        sec.rows.retain(|r| {
            !matches!(
                r,
                settings::Row::Choice {
                    key: "sync_minutes",
                    ..
                }
            ) && !matches!(r, settings::Row::Action { id: "leave", .. })
                // Sync now and the sync switches are on Settings › Sync (0.36.4, A17)
                && !matches!(r, settings::Row::Action { id: "sync_now", .. })
                && !matches!(r, settings::Row::Toggle { key, .. } if plenty_ui::sync_needs::is_sync_switch(key))
        });
        for r in &mut sec.rows {
            if let settings::Row::Action {
                id: "leave_all",
                title,
                info,
                ..
            } = r
            {
                let house = app
                    .phone
                    .as_ref()
                    .and_then(|p| p.client.server_name())
                    .unwrap_or_default();
                *title = fill("rd_leave_house", &[&house]);
                *info = Some(fill("rd_leave_house_info", &[&house]));
            }
        }
        if let Some(at) = sec.rows.iter().position(|r| {
            matches!(
                r,
                settings::Row::Action {
                    id: "leave_all",
                    ..
                }
            )
        }) {
            sec.rows.insert(at, leave_phone_row(app));
        }
    }
    page.sections.retain(|s| !s.rows.is_empty());
    if joined {
        let at = page.sections.len().saturating_sub(1).min(2);
        page.sections.insert(
            at,
            settings::Section {
                label: Some(w("rd_your_apps").into()),
                rows: vec![
                    settings::Row::Action {
                        title: w("rd_join_all").into(),
                        info: Some(w("rd_join_all_info").into()),
                        id: "join_all",
                        value: None,
                        danger: false,
                        icon: Some("sync"),
                    },
                    settings::Row::Action {
                        title: plenty_ui::words::word("plenty_connect_scan").into(),
                        info: Some(w("rd_scan_other").into()),
                        id: "scan",
                        value: None,
                        danger: false,
                        icon: Some("qr"),
                    },
                    settings::Row::Action {
                        title: plenty_ui::words::word("plenty_connect_paste").into(),
                        info: None,
                        id: "paste",
                        value: None,
                        danger: false,
                        icon: None,
                    },
                ]
                .into_iter()
                .chain(crate::admin::setup_row(app))
                .chain(crate::admin::switching_row(app))
                .chain(crate::admin::dav_row(app))
                .chain(crate::admin::sheet_row(app))
                .collect(),
            },
        );
    }
    page
}

/// Which server's household defaults were applied here (Plenty Core 0.35.0): once for each server joined.
const HOUSEHOLD_DONE: &str = "connect_app.household_defaults";

/// The household's defaults, from the first hello after joining a server (Plenty Core 0.35.0's
/// `household::at_join`): onto the rows still at Use device default, then kept. Once for each server.
pub fn household(app: &App, hello: &Json) {
    let Some(p) = app.phone.as_ref() else { return };
    let server = p.client.server_id().unwrap_or_default();
    let done = Ledger::get(p.store.as_ref(), HOUSEHOLD_DONE).ok().flatten();
    if server.is_empty() || done.as_deref() == Some(server.as_str()) {
        return;
    }
    let changed = plenty_ui::household::at_join(&mut app.settings.borrow_mut().shared, hello);
    // 0.36.2 (X18): the new member pack an admin made for this person can turn Simple mode on here
    let simple = hello.pointer("/you/pack/simple").and_then(Json::as_bool) == Some(true)
        && app
            .settings
            .borrow_mut()
            .shared
            .set(plenty_ui::accessibility::SIMPLE_KEY, &Value::Bool(true));
    let _ = Ledger::put(p.store.as_ref(), HOUSEHOLD_DONE, &server);
    if !changed.is_empty() || simple {
        save(app);
        look(app);
    }
}

/// This phone's Sync page (0.36.4, A17; the redesign's page 38): its own row on the main page.
pub const SYNC: &str = "cn_sync";
/// My data (0.36.4, A24; the redesign's page 41): Privacy and security's Plenty Connect pages, from one row.
pub const MY_DATA: &str = "cn_my_data";

/// The main page as drawn (0.36.4, A24; the redesign's page 41): Plenty Core's, with no Format page (Connect shows
/// no dates or amounts of its own), Notifications and Sync under Plenty Connect, My data after Privacy and
/// security, and Help and feedback as one row (Help's page ends with Send feedback).
fn main_page(app: &App) -> Page {
    let mut page = settings::hide_unused(settings::main(&app_info()), &settings::app_package());
    let opens = |r: &Row, id: &str| matches!(r, Row::Page { page, .. } if page == id);
    let help = plenty_ui::words::word("plenty_help");
    for sec in &mut page.sections {
        sec.rows.retain(|r| {
            !opens(r, settings::ids::FORMAT)
                && !matches!(r, Row::Action { title, .. } if *title == plenty_ui::words::word("plenty_send_feedback"))
        });
        for r in &mut sec.rows {
            if let Row::Page { title, .. } | Row::Action { title, .. } = r {
                if *title == help {
                    *title = w("rd_help_feedback").into();
                }
            }
        }
    }
    let after = |page: &Page, id: &str| {
        page.sections
            .iter()
            .position(|s| s.rows.iter().any(|r| opens(r, id)))
            .map_or(page.sections.len(), |i| i + 1)
    };
    let at = after(&page, settings::ids::CONNECT).min(page.sections.len());
    page.sections.insert(
        at,
        settings::Section {
            label: None,
            rows: vec![
                Row::Page {
                    title: plenty_ui::words::word("plenty_section_notifications").into(),
                    icon: "bell",
                    page: settings::ids::NOTIFICATIONS.into(),
                    summary: None,
                },
                Row::Page {
                    title: w("rd_sync").into(),
                    icon: "sync",
                    page: SYNC.into(),
                    summary: Some(sync_summary(app)),
                },
            ],
        },
    );
    let at = after(&page, settings::ids::PRIVACY).min(page.sections.len());
    page.sections.insert(
        at,
        settings::Section {
            label: None,
            rows: vec![Row::Page {
                title: w("rd_my_data").into(),
                icon: "data",
                page: MY_DATA.into(),
                summary: None,
            }],
        },
    );
    page
}

/// The Sync row's line: "Instant · Wi-Fi and mobile data", "Every 15 minutes · Only on Wi-Fi".
fn sync_summary(app: &App) -> String {
    // Plenty Connect keeps nothing of its own in sync, so Core never hands it the switches: then only how often
    // (each app's own Instant sync and Only on Wi-Fi are in that app; 0.36.4's phone check: it said "Instant ·
    // Wi-Fi and mobile data" for switches that weren't there)
    let Some(e) = plenty_ui::sync_needs::get() else {
        return settings::interval_name(i64::from(crate::home::sync_minutes(app)));
    };
    let how = if e.instant_on {
        w("rd_sync_instant").to_string()
    } else {
        settings::interval_name(i64::from(crate::home::sync_minutes(app)))
    };
    let net = w(if e.needs.wifi_only {
        "rd_sync_wifi_only"
    } else {
        "rd_sync_any_network"
    });
    format!("{how} · {net}")
}

/// Settings › Sync (this phone): "Synced just now · 6 apps · instant sync on", Instant sync and when the background
/// may sync (Plenty Core's rows), Also check every, and Sync now.
fn sync_page(app: &App) -> Page {
    let e = plenty_ui::sync_needs::get();
    let last = crate::home::last_sync_of_phone(app);
    let headline = if last > 0 {
        fill("cn_app_synced_when", &[&settings::ago(last, now())])
    } else {
        plenty_ui::words::word("plenty_connect_never").to_string()
    };
    let apps = crate::words::plural("rd_apps_count", app.home.borrow().apps().len(), &[]);
    let instant = e.map(|e| {
        w(if e.instant_on {
            "rd_sync_instant_on"
        } else {
            "rd_sync_instant_off"
        })
    });
    let (checking, checked) = {
        let s = app.settings.borrow();
        (s.checking, s.checked)
    };
    let every = i64::from(crate::home::sync_minutes(app));
    let mut rows: Vec<Row> = e.iter().flat_map(plenty_ui::sync_needs::rows).collect();
    if e.is_none() {
        rows.push(Row::Note {
            text: w("rd_sync_each_app").into(),
        });
    }
    rows.push(Row::Choice {
        title: plenty_ui::words::word("plenty_connect_every").into(),
        info: Some(w("rd_sync_every_info").into()),
        key: "sync_minutes",
        options: settings::INTERVALS
            .iter()
            .map(|m| (Value::Int(*m), settings::interval_name(*m)))
            .collect(),
        chosen: Value::Int(if settings::INTERVALS.contains(&every) {
            every
        } else {
            15
        }),
    });
    Page {
        id: SYNC.into(),
        title: w("rd_sync").into(),
        description: w("rd_sync_desc").into(),
        sections: vec![
            settings::Section {
                label: None,
                rows: vec![Row::Status {
                    headline,
                    lines: vec![match instant {
                        Some(i) => format!("{apps} · {i}"),
                        None => apps,
                    }],
                    problem: None,
                    ok: true,
                }],
            },
            settings::Section { label: None, rows },
            settings::Section {
                label: None,
                rows: vec![Row::Action {
                    title: plenty_ui::words::word("plenty_connect_sync_now").into(),
                    info: None,
                    id: "sync_now",
                    value: if checking {
                        Some(plenty_ui::words::word("plenty_connect_syncing").into())
                    } else if checked {
                        Some(plenty_ui::words::word("plenty_connect_sync_done").into())
                    } else {
                        None
                    },
                    danger: false,
                    icon: Some("sync"),
                }],
            },
        ],
    }
}

/// My data: Download everything first, then who sees and who saw, Keep for…, Emergency access and what Plenty keeps
/// (Plenty Core's pages, answered in `privacy.rs`), and Safety reset on a card of its own.
fn my_data_page(app: &App) -> Page {
    let joined = app.phone.as_ref().is_some_and(|p| p.client.is_joined());
    let all = plenty_ui::privacy_pages::connect_section(joined).rows;
    let is = |r: &Row, id: &str| matches!(r, Row::Page { page, .. } if page == id);
    let safety: Vec<Row> = all
        .iter()
        .filter(|r| is(r, plenty_ui::privacy_pages::ids::SAFETY))
        .cloned()
        .collect();
    let download: Vec<Row> = all
        .iter()
        .filter(|r| matches!(r, Row::Action { id, .. } if *id == plenty_ui::privacy_pages::actions::DOWNLOAD_ALL))
        .cloned()
        .collect();
    let rest: Vec<Row> = all
        .into_iter()
        .filter(|r| {
            !is(r, plenty_ui::privacy_pages::ids::SAFETY)
                && !matches!(r, Row::Action { id, .. } if *id == plenty_ui::privacy_pages::actions::DOWNLOAD_ALL)
        })
        .collect();
    let mut sections = vec![settings::Section {
        label: None,
        rows: download.into_iter().chain(rest).collect(),
    }];
    if !safety.is_empty() {
        sections.push(settings::Section {
            label: None,
            rows: safety,
        });
    }
    sections.push(settings::Section {
        label: None,
        rows: vec![Row::Note {
            text: w("rd_my_data_note").into(),
        }],
    });
    Page {
        id: MY_DATA.into(),
        title: w("rd_my_data").into(),
        description: w("rd_my_data_desc").into(),
        sections,
    }
}

/// The app's own pages: Plenty Connect, and Permissions (the camera, with this app's reason).
fn own(app: &App, id: &str) -> Option<Page> {
    match id {
        settings::ids::MAIN => Some(main_page(app)),
        SYNC => Some(sync_page(app)),
        MY_DATA => Some(my_data_page(app)),
        // what Plenty Connect tells you, then the phone's own notification settings
        settings::ids::NOTIFICATIONS => Some(settings::notifications(
            vec![settings::Section {
                label: None,
                rows: vec![Row::Note {
                    text: w("rd_notifications_note").into(),
                }],
            }],
            true,
        )),
        settings::ids::CONNECT => Some(connect_page(app)),
        // Privacy and security's Plenty Connect card (Plenty Core 0.35.0, F1 to F10)
        id if crate::privacy::owns(id) => crate::privacy::page(app, id),
        settings::ids::PERMISSIONS => Some(settings::permissions(
            &[settings::Need {
                id: "camera",
                title: plenty_ui::words::word("plenty_perm_camera").into(),
                why: w("cn_why_camera").into(),
                allowed: app.sys.has_camera(),
            }],
            Vec::new(),
        )),
        _ => None,
    }
}

fn page(app: &App) -> Page {
    let cx = ctx(app);
    let s = app.settings.borrow();
    let shared = s.shared.clone();
    let nav = s.nav.clone();
    drop(s);
    nav.page(&shared, &cx, &|id| own(app, id))
}

/// Draws the page on top.
pub fn draw(app: &App) {
    let Some(win) = app.w.upgrade() else { return };
    let p = page(app);
    let (main, searching) = {
        let s = app.settings.borrow();
        (s.nav.depth() == 0, !s.nav.query.trim().is_empty())
    };
    win.set_settings_title(p.title.clone().into());
    win.set_settings_header(
        if searching {
            String::new()
        } else if main {
            w("app_name").to_string()
        } else {
            p.title.clone()
        }
        .into(),
    );
    win.set_settings_line(p.description.clone().into());
    // the header card's icon (Plenty Core 0.11.0): the app's own on the main page, the row's icon on the others
    let icon = {
        if searching {
            String::new()
        } else if main {
            plenty_ui::shared::HEADER_APP_ICON.to_string()
        } else {
            plenty_ui::settings::icon_for_page(&ctx(app).app, &p.id)
        }
    };
    let (img, has, is_app) = crate::settings_header_icon(&icon, APP_ICON);
    win.set_settings_header_icon(img);
    win.set_settings_has_header_icon(has);
    win.set_settings_header_is_app(is_app);
    win.set_settings_sections(crate::settings_sections(&p));
    win.set_settings_has_menu(false);
    win.set_sel_show(false);
    // your own person page's Rename pencil belongs to that page only (0.36.4's phone check: it stayed on Sync)
    win.set_settings_own_rename(false);
    // Settings' pages keep their own header; only a person's or a device's page has the header card
    win.set_hc_show(false);
    win.set_sheet_show(false);
}

/// The app's own icon, for the Settings main page's header card.
const APP_ICON: &[u8] = include_bytes!("../../../../docs/icon.svg");

/// Opens Settings (the cog), on its main page.
pub fn open(app: &Rc<App>) {
    {
        let mut s = app.settings.borrow_mut();
        s.open = true;
        s.nav = Nav::default();
        s.checked = false;
    }
    draw(app);
    if let Some(win) = app.w.upgrade() {
        win.set_screen(1);
    }
}

/// Opens Settings on a page (first open's Bring in a backup: Your data).
pub fn open_page(app: &Rc<App>, id: &str) {
    {
        let mut s = app.settings.borrow_mut();
        s.open = true;
        s.nav = Nav::default();
        s.checked = false;
        s.nav.open(id);
    }
    draw(app);
    if let Some(win) = app.w.upgrade() {
        win.set_screen(1);
    }
}

/// Opens Settings straight at the Plenty Connect page (the first-open's join, a scan from here).
pub fn showing(app: &App) -> bool {
    app.settings.borrow().open
}

/// Back a page; off the main page, Settings closes.
pub fn back(app: &Rc<App>) {
    let more = app.settings.borrow_mut().nav.back();
    if more {
        draw(app);
        return;
    }
    app.settings.borrow_mut().open = false;
    if let Some(win) = app.w.upgrade() {
        win.set_screen(0);
    }
    crate::home::check(app);
}

/// Search settings.
pub fn searched(app: &App, text: &str) {
    app.settings.borrow_mut().nav.query = text.to_string();
    draw(app);
}

fn row(app: &App, s_: usize, r: usize) -> Option<Row> {
    page(app).sections.get(s_)?.rows.get(r).cloned()
}

/// A row was tapped (or a switch turned).
pub fn tapped(app: &Rc<App>, s_: usize, r: usize) {
    let Some(row) = row(app, s_, r) else { return };
    crate::privacy::opening(app, &row, r);
    let t = app.settings.borrow_mut().nav.tap(&row);
    match t {
        Tapped::Opened => draw(app),
        Tapped::Choose {
            title,
            options,
            chosen,
        } => {
            dialog::radio(app, title, options, Some(chosen), |app, i| {
                let got = app.settings.borrow_mut().nav.chose(Some(i));
                if let Some((key, v)) = got {
                    set(app, &key, v);
                }
            });
        }
        Tapped::Set(key, v) => set(app, &key, v),
        Tapped::Action(id) if crate::privacy::answers(&id) => {
            crate::privacy::act(app, &id, &row, r)
        }
        Tapped::Action(id) => act(app, &id),
        // Help's Plenty Software row (Plenty Core 0.30.0)
        Tapped::Open(url) => app.sys.open_link(&url),
        // Connect has no Transfer between devices (it keeps nothing of its own)
        Tapped::Move(_) => {}
        // Settings › Plenty Connect's Join (not joined): the one join flow
        Tapped::Join => crate::join::open(app),
        Tapped::Colour => {
            if let (
                Some(win),
                Row::Colour {
                    title,
                    key,
                    palette,
                    chosen,
                    ..
                },
            ) = (app.w.upgrade(), row)
            {
                crate::open_colour(&win, &title, key, &palette, chosen);
            }
        }
        Tapped::Nothing => {}
    }
}

/// A switch on a Settings page.
pub fn toggled(app: &Rc<App>, s_: usize, r: usize, on: bool) {
    if let Some(Row::Toggle { key, .. }) = row(app, s_, r) {
        // a sync switch Plenty Core added to the Plenty Connect page is Core's (0.35.0)
        if plenty_ui::sync_needs::toggled(key, on) {
            draw(app);
            return;
        }
        set(app, key, Value::Bool(on));
    }
}

/// The colour picker's Use on a Settings colour row.
pub fn colour_used(app: &Rc<App>, key: &str, colour: u32) {
    set(app, key, Value::Int(i64::from(colour)));
}

fn set(app: &Rc<App>, key: &str, v: Value) {
    if crate::privacy::set(app, key, &v) {
        draw(app);
        return;
    }
    // turning a locked Simple mode off asks App lock's PIN first (Plenty Core 0.35.0)
    let ask_pin = {
        let s = app.settings.borrow();
        s.lock.on && plenty_ui::accessibility::needs_pin(&s.shared.choices, key, &v)
    };
    if ask_pin {
        let lock = {
            let mut s = app.settings.borrow_mut();
            s.after_pin = Some((key.to_string(), v));
            s.lock.clone()
        };
        draw(app);
        if let Some(win) = app.w.upgrade() {
            crate::open_lock(&win, plenty_ui::lock::Purpose::Open, &lock);
        }
        return;
    }
    // Settings › Sync's Also check every (0.36.4)
    if key == "plenty_connect_every" || key == "sync_minutes" {
        if let Value::Int(m) = v {
            if let Some(p) = app.phone.as_ref() {
                let _ = Ledger::put(p.store.as_ref(), crate::home::SYNC_MINUTES, &m.to_string());
            }
            // the same for every Plenty app on the phone (the Kotlin `spreadInterval`)
            let sys = app.sys.clone();
            std::thread::spawn(move || {
                for pkg in sys.others() {
                    sys.interval_to(&pkg, m as i32);
                }
            });
        }
        draw(app);
        return;
    }
    let changed = app.settings.borrow_mut().shared.set(key, &v);
    if changed {
        save(app);
        look(app);
    }
    draw(app);
}

/// What an action row does.
fn act(app: &Rc<App>, id: &str) {
    match id {
        "sync_now" => check_server(app),
        "scan" => crate::scan(app),
        "paste" => paste(app),
        // "Welcome back": Plenty Core's join flow, which asks "Use Plenty Connect?" first
        "connect_this" => crate::join::open(app),
        "join_all" => crate::home::join_all(app),
        // 0.36.2 (X14): Switching from Google or Microsoft
        "switching" => crate::admin::open_switching(app),
        // 0.36.7 (A14): Set-up, rerun (admins)
        "setup_rerun" => crate::admin::open_rerun(app),
        // 0.36.2 (K2): calendars and contacts in other apps (CalDAV and CardDAV)
        "dav_apps" => crate::admin::open_dav(app),
        // 0.36.3 (K15): the family emergency sheet
        "emergency_sheet" => crate::admin::open_sheet(app),
        "leave" => leave_this(app),
        "leave_all" => leave_server(app),
        "leave_phone" => leave_phone(app),
        // About's What's new: every version's changes (Plenty Core 0.35.0's WhatsNewScreen)
        "whats_new" => crate::whats_new::open_every(app),
        "camera" => {
            app.sys.ask_camera();
            draw(app);
        }
        "app_lock" => {
            let lock = app.settings.borrow().lock.clone();
            let purpose = if lock.on {
                plenty_ui::lock::Purpose::TurnOff
            } else {
                plenty_ui::lock::Purpose::TurnOn
            };
            if let Some(win) = app.w.upgrade() {
                crate::open_lock(&win, purpose, &lock);
            }
        }
        other => {
            if let Some(d) = plenty_ui::actions::action(other, &app_info(), &app.sys.android()) {
                do_action(app, d);
            }
        }
    }
}

fn do_action(app: &Rc<App>, d: plenty_ui::actions::Do) {
    use plenty_ui::actions::{Do, System};
    match d {
        Do::Open(url) => app.sys.open_link(&url),
        Do::Copy(text) => {
            let ok = app.sys.copy(&text);
            if let Some(win) = app.w.upgrade() {
                win.set_message(w(if ok { "cn_copied" } else { "cn_copy_failed" }).into());
            }
        }
        Do::System(s) => app.sys.open_system(match s {
            System::Accessibility => "accessibility",
            System::Notifications => "notifications",
            System::AppDetails => "app",
        }),
        Do::Confirm {
            title,
            body,
            button,
            danger,
            then,
        } => dialog::ask(
            app,
            title,
            body,
            button,
            danger,
            move |app| act(app, &then),
            |_| {},
        ),
        // Help (0.35.3): Plenty Core's own Help page in the app: this app's questions, then the family's, then More
        // help on the web (the app's page on plentysoftware.org) and Send feedback
        Do::Help => open_help(app),
        // Send feedback (0.35.3): Plenty Core's form (what to say, the details tick shown as sent, Email it and Report
        // on GitHub), which goes back to Settings
        Do::Feedback => open_feedback(app, 1),
        Do::ResetSettings => {
            app.settings.borrow_mut().shared = Shared::default();
            save(app);
            look(app);
            draw(app);
        }
    }
}

/// "Sync now" on the Plenty Connect page: asks the server how it is, and says.
fn check_server(app: &Rc<App>) {
    let Some(p) = app.phone.clone() else { return };
    if app.settings.borrow().checking {
        return;
    }
    app.settings.borrow_mut().checking = true;
    draw(app);
    std::thread::spawn(move || {
        let r = p.client.hello();
        later(move |app| {
            app.settings.borrow_mut().checking = false;
            match r {
                Ok(v) => {
                    // the server's newest times for this phone's apps: "Last synced" moves on
                    app.home.borrow_mut().hello = Some(v);
                    app.settings.borrow_mut().checked = true;
                    if let Some(win) = app.w.upgrade() {
                        win.set_message(w("cn_server_ok").into());
                    }
                }
                Err(e) => {
                    dialog::problem(app, w("cn_server_check"), &connect_api::problem(&e).text)
                }
            }
            draw(app);
        });
    });
}

/// Paste a join link: a box, then the join screen.
fn paste(app: &Rc<App>) {
    dialog::form(
        app,
        plenty_ui::words::word("plenty_connect_paste").into(),
        None,
        vec![Field::new("link", "plentyconnect://join?…".into())],
        w("ok").into(),
        Vec::new(),
        |app, values| {
            dialog::form_done(app, None);
            let text = values.first().cloned().unwrap_or_default();
            crate::open_join_link(app, &text, true);
        },
    );
}

/// "Disconnect this app": only this app leaves the server.
pub(crate) fn leave_this(app: &Rc<App>) {
    let house = app
        .phone
        .as_ref()
        .and_then(|p| p.client.server_name())
        .unwrap_or_default();
    dialog::ask(
        app,
        plenty_ui::words::word("plenty_connect_leave").into(),
        plenty_ui::words::fill("plenty_connect_leave_one_confirm", &[&house]),
        plenty_ui::words::word("plenty_connect_leave").into(),
        true,
        |app| {
            let Some(p) = app.phone.clone() else { return };
            std::thread::spawn(move || {
                let _ = p.client.leave(false);
                later(|app| {
                    draw(app);
                    crate::home::check(app);
                });
            });
        },
        |_| {},
    );
}

/// Settings › Plenty Connect's "Remove this phone only" (0.36.8), just before "Leave <household>".
fn leave_phone_row(app: &App) -> settings::Row {
    let house = app
        .phone
        .as_ref()
        .and_then(|p| p.client.server_name())
        .unwrap_or_default();
    settings::Row::Action {
        title: w("rd_leave_phone").into(),
        info: Some(fill("rd_leave_phone_info", &[&house])),
        id: "leave_phone",
        value: None,
        danger: true,
        icon: None,
    }
}

/// "Remove this phone only" (0.36.8): every Plenty app on this phone leaves the server (`leave` with `all`), and the
/// person stays on it, with their other phones, data, role, passphrase and codes. A phone being given away or reset.
fn leave_phone(app: &Rc<App>) {
    let house = app
        .phone
        .as_ref()
        .and_then(|p| p.client.server_name())
        .unwrap_or_default();
    dialog::ask(
        app,
        fill("rd_leave_phone_title", &[&house]),
        fill("rd_leave_phone_confirm", &[&house]),
        w("rd_leave_phone_go").into(),
        true,
        |app| {
            let Some(p) = app.phone.clone() else { return };
            let house = p.client.server_name().unwrap_or_default();
            let sys = app.sys.clone();
            std::thread::spawn(move || {
                // the phone always forgets the server (Plenty Core's `leave`); if the server couldn't be told, the
                // phone can still be removed on People, and the person stays on the server either way
                let left = p.client.leave(true).is_ok();
                if left {
                    for pkg in sys.others() {
                        sys.leave_app(&pkg);
                    }
                }
                later(move |app| {
                    if let Some(win) = app.w.upgrade() {
                        let said = if left {
                            "rd_left_phone"
                        } else {
                            "rd_left_phone_failed"
                        };
                        win.set_message(fill(said, &[&house]).into());
                    }
                    draw(app);
                    crate::home::check(app);
                });
            });
        },
        |_| {},
    );
}

/// "Leave the server": keep your data on it, or have it deleted in 30 days (with a last warning). Every Plenty app
/// on this phone leaves, and every other phone of yours comes off the server too.
fn leave_server(app: &Rc<App>) {
    use plenty_ui::words::{fill as pfill, word};
    let server = app
        .phone
        .as_ref()
        .and_then(|p| p.client.server_name())
        .unwrap_or_default();
    let s2 = server.clone();
    dialog::choose(
        app,
        pfill("plenty_connect_leave_all_title", &[&server]),
        pfill("plenty_connect_leave_all_confirm", &[&server]),
        vec![
            (
                word("plenty_connect_leave_keep").into(),
                word("plenty_connect_leave_keep_info").into(),
                false,
                Box::new(|app: &Rc<App>| leave_go(app, false)),
            ),
            (
                word("plenty_connect_leave_delete").into(),
                word("plenty_connect_leave_delete_info").into(),
                true,
                Box::new(move |app: &Rc<App>| {
                    dialog::ask(
                        app,
                        word("plenty_connect_leave_sure_title").into(),
                        pfill("plenty_connect_leave_sure", &[&s2]),
                        word("plenty_connect_leave_delete").into(),
                        true,
                        |app| leave_go(app, true),
                        |_| {},
                    );
                }),
            ),
        ],
    );
}

fn leave_go(app: &Rc<App>, delete_data: bool) {
    use plenty_ui::words::{fill as pfill, word};
    let Some(p) = app.phone.clone() else { return };
    let server = p.client.server_name().unwrap_or_default();
    let sys = app.sys.clone();
    std::thread::spawn(move || {
        // leaving always works on the phone (Plenty Core 0.34.0): told is false when the server couldn't be reached
        let r = p.client.leave_server(delete_data);
        if r.is_ok() {
            // every other Plenty app on this phone forgets the server too (the Kotlin `leaveAll`)
            for pkg in sys.others() {
                sys.leave_app(&pkg);
            }
        }
        later(move |app| {
            match r {
                Err(e) => dialog::problem(
                    app,
                    word("plenty_connect_leave_all"),
                    &pfill(
                        "plenty_connect_leave_failed",
                        &[&connect_api::problem(&e).text],
                    ),
                ),
                Ok(left) => {
                    if let Some(win) = app.w.upgrade() {
                        let said = if !left.told {
                            pfill("plenty_core_left_not_told", &[&server])
                        } else if delete_data {
                            word("plenty_connect_left_delete").to_string()
                        } else {
                            word("plenty_connect_left_keep").to_string()
                        };
                        win.set_message(said.into());
                    }
                }
            }
            draw(app);
            crate::home::check(app);
        });
    });
}

/// App lock: what the lock screen said, kept; and the lock as the app is left and comes back.
pub fn wire_lock(app: &Rc<App>) {
    let Some(win) = app.w.upgrade() else { return };
    let a1 = Rc::downgrade(app);
    let a2 = Rc::downgrade(app);
    let sys = app.sys.clone();
    crate::wire_lock(
        &win,
        move || {
            a1.upgrade()
                .map(|a| a.settings.borrow().lock.clone())
                .unwrap_or_default()
        },
        move |lock, outcome| {
            let Some(app) = a2.upgrade() else { return };
            app.settings.borrow_mut().lock = lock;
            save(&app);
            // the right PIN lets the change that waited for it through
            if matches!(outcome, Some(plenty_ui::lock::Outcome::Opened)) {
                let waiting = app.settings.borrow_mut().after_pin.take();
                if let Some((key, v)) = waiting {
                    let changed = app.settings.borrow_mut().shared.set(&key, &v);
                    if changed {
                        save(&app);
                        look(&app);
                    }
                }
            }
            if let (Some(win), Some(plenty_ui::lock::Outcome::On(said))) =
                (app.w.upgrade(), outcome)
            {
                win.set_message(said.as_str().into());
            }
            if showing(&app) {
                draw(&app);
            }
        },
        move |then| sys.ask_fingerprint(Box::new(then)),
    );
    let lock = app.settings.borrow().lock.clone();
    if lock.locks(now()) {
        crate::open_lock(&win, plenty_ui::lock::Purpose::Open, &lock);
    }
}

/// This app's own questions on its Help page, before the family's shared ones (from the README's Help, for a phone).
pub(crate) const HELP: &[(&str, &str)] = &[
    ("cn_help_q_join", "cn_help_a_join"),
    ("cn_help_q_add", "cn_help_a_add"),
    ("cn_help_q_lost", "cn_help_a_lost"),
    ("cn_help_q_admin", "cn_help_a_admin"),
    ("cn_help_q_two_step", "cn_help_a_two_step"),
    ("cn_help_q_backup", "cn_help_a_backup"),
    ("cn_help_q_update", "cn_help_a_update"),
];

/// Opens the Help page (screen 6).
fn open_help(app: &Rc<App>) {
    let Some(win) = app.w.upgrade() else { return };
    let own: Vec<(String, String)> = HELP
        .iter()
        .map(|(q, a)| (w(q).to_string(), w(a).to_string()))
        .collect();
    let items: Vec<crate::HelpItem> = plenty_ui::help::items(&own)
        .into_iter()
        .map(|(q, a)| crate::HelpItem {
            question: q.into(),
            answer: a.into(),
        })
        .collect();
    win.set_help_items(slint::ModelRc::new(slint::VecModel::from(items)));
    win.set_help_title(plenty_ui::words::word("plenty_help").into());
    win.set_help_web_label(plenty_ui::help::web_label().into());
    win.set_fb_title(plenty_ui::words::word("plenty_send_feedback").into());
    win.set_screen(6);
}

/// What Send feedback's tick adds, shown exactly as it's sent.
fn feedback_details(app: &App) -> String {
    let info = app_info();
    plenty_ui::feedback::details(
        &info.name,
        Some(&info.version),
        None,
        &app.sys.android(),
        app.sys.sdk(),
        "",
        &app.sys.model(),
    )
}

/// Opens Send feedback (screen 7), going back to `from` (1 Settings, 6 Help).
pub fn open_feedback(app: &Rc<App>, from: i32) {
    let Some(win) = app.w.upgrade() else { return };
    win.set_fb_details(feedback_details(app).into());
    win.set_fb_title(plenty_ui::words::word("plenty_send_feedback").into());
    win.set_fb_from(from);
    win.set_screen(7);
}

/// More help on the web: the app's page on plentysoftware.org.
pub fn help_web(app: &Rc<App>) {
    app.sys.open_link(&plenty_ui::help::web_page(&app_info()));
}

/// Email it (`email`) or Report on GitHub, with what was written and, if ticked, the details.
pub fn feedback_send(app: &Rc<App>, email: bool, message: &str, add_details: bool) {
    let Some(win) = app.w.upgrade() else { return };
    let form = plenty_ui::feedback::Form::new(&app_info(), &feedback_details(app));
    let link = if email {
        form.email(message, add_details)
    } else {
        form.github(message, add_details)
    };
    let Some(link) = link else {
        win.set_message(plenty_ui::words::word("plenty_core_feedback_empty").into());
        return;
    };
    if !email {
        app.sys.open_link(&link);
        return;
    }
    // no email app on the phone (the Pixel check, 22 Dec: the tap did nothing): the address is copied and the
    // message says where to write, in Plenty Core's words
    if !app.sys.send_email(&link) {
        use plenty_ui::feedback::SUPPORT_EMAIL;
        app.sys.copy(SUPPORT_EMAIL);
        let words = plenty_ui::words::fill("plenty_feedback_no_email", &[SUPPORT_EMAIL]);
        win.set_message(words.into());
    }
}
