//! Running the server, for admins (the Kotlin `AdminActivity`): a stack of Settings-style pages over the main screen
//! (or over an app's page), each drawn from the server's answers. Every answer is kept until a page comes back to
//! the front, then fetched again; waiting says "Loading…" and a failed load says what went wrong. A change that
//! fails outside a form is said in a dialog titled "Run the server". Also the People and Server tabs.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use plenty_ui::settings::{Page, Row, Section};
use serde_json::{json, Value};
use slint::{Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};

use crate::dialog::{self, Field};
use crate::words::{fill, plural, w};
use crate::{later, App, MainRow};

/// The server's overview (people, devices, who you are).
pub const OVERVIEW: &str = "/api/v1/web/overview";
/// Everyone, with their devices and what's theirs.
pub const USERS: &str = "/api/v1/web/users";

// page ids (the Kotlin ones)
pub const PEOPLE: &str = "people";
pub const PERSON: &str = "person:";
pub const BIN: &str = "bin";
pub const BIN_PERSON: &str = "bin_person:";
pub const PHONES: &str = "phones";
pub const PHONE: &str = "phone:";

/// What the admin pages know.
#[derive(Default)]
pub struct Admin {
    /// The pages open, the top one shown.
    pub stack: Vec<String>,
    data: BTreeMap<String, Value>,
    loading: BTreeSet<String>,
    problems: BTreeMap<String, String>,
    shown: Option<Page>,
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
        "restock" => "Restock",
        other => return other.to_string(),
    }
    .into()
}

/// A size in words, as Android's short file size ("1.2 MB").
pub fn size(bytes: i64) -> String {
    let b = bytes.max(0) as f64;
    if b < 1024.0 {
        return format!("{} B", b as i64);
    }
    let units = ["kB", "MB", "GB", "TB"];
    let mut v = b / 1024.0;
    let mut i = 0;
    while v >= 1000.0 && i + 1 < units.len() {
        v /= 1024.0;
        i += 1;
    }
    if v < 10.0 {
        format!("{v:.1} {}", units[i])
    } else {
        format!("{} {}", v.round() as i64, units[i])
    }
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
    std::thread::spawn(move || {
        let r = p.client.call("GET", &k, None);
        let r = r.map_err(|e| connect_api::problem(&e).text);
        later(move |app| {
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
        });
    });
    None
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
    reload: &'static [&'static str],
    then: impl FnOnce(&Rc<App>, Value) + Send + 'static,
) {
    let Some(p) = app.phone.clone() else { return };
    std::thread::spawn(move || {
        let r = p.client.call(method, &path, body.as_ref());
        let r = r.map_err(|e| connect_api::problem(&e).text);
        later(move |app| {
            match r {
                Err(words) => dialog::problem(app, w("cn_admin"), &words),
                Ok(v) => then(app, v),
            }
            forget(app, reload);
            draw(app);
        });
    });
}

/// Where a form's change goes, and what it touches.
struct Call {
    method: &'static str,
    path: String,
    reload: &'static [&'static str],
}

fn call(method: &'static str, path: String, reload: &'static [&'static str]) -> Call {
    Call {
        method,
        path,
        reload,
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
    } = call;
    dialog::form(
        app,
        title,
        intro,
        fields,
        yes,
        Vec::new(),
        move |app, values| {
            let Some(p) = app.phone.clone() else { return };
            let body = body(&values);
            let path = path.clone();
            let then = then.clone();
            std::thread::spawn(move || {
                let r = p.client.call(method, &path, Some(&body));
                later(move |app| match r {
                    Ok(v) => {
                        dialog::form_done(app, None);
                        forget(app, reload);
                        draw(app);
                        then(app, v);
                    }
                    Err(e) => dialog::form_done(app, Some(connect_api::problem(&e))),
                });
            });
        },
    );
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

/// Opens an admin page over what's showing.
pub fn open(app: &Rc<App>, id: String) {
    app.admin.borrow_mut().stack.push(id);
    draw(app);
    if let Some(win) = app.w.upgrade() {
        win.set_screen(1);
    }
}

/// Whether an admin page is showing.
pub fn showing(app: &App) -> bool {
    !app.admin.borrow().stack.is_empty()
}

/// Back: the page under it, fetched again (as the Kotlin activity's `onResume`).
pub fn back(app: &Rc<App>) {
    {
        let mut a = app.admin.borrow_mut();
        a.stack.pop();
        a.data.clear();
        a.problems.clear();
    }
    if showing(app) {
        draw(app);
    } else if app.page.borrow().is_some() {
        crate::apps::draw_page(app);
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
    let Some(id) = app.admin.borrow().stack.last().cloned() else {
        return;
    };
    let Some(win) = app.w.upgrade() else { return };
    let page = build(app, &id);
    win.set_settings_title(page.title.clone().into());
    win.set_settings_header(page.title.clone().into());
    win.set_settings_line(page.description.clone().into());
    win.set_settings_sections(crate::settings_sections(&page));
    app.admin.borrow_mut().shown = Some(page);
}

fn build(app: &App, id: &str) -> Page {
    if id == PEOPLE {
        people(app)
    } else if let Some(p) = id.strip_prefix(PERSON) {
        person(app, p)
    } else if id == BIN {
        bin(app)
    } else if let Some(p) = id.strip_prefix(BIN_PERSON) {
        bin_person(app, p)
    } else if id == PHONES {
        phones(app)
    } else if let Some(p) = id.strip_prefix(PHONE) {
        phone(app, p)
    } else {
        Page {
            id: id.into(),
            title: w("cn_admin").into(),
            description: String::new(),
            sections: vec![note("This page comes in a later build.".into())],
        }
    }
}

fn row_at(app: &App, s: usize, r: usize) -> Option<Row> {
    let a = app.admin.borrow();
    a.shown.as_ref()?.sections.get(s)?.rows.get(r).cloned()
}

fn top(app: &App) -> String {
    app.admin.borrow().stack.last().cloned().unwrap_or_default()
}

/// A row was tapped.
pub fn tapped(app: &Rc<App>, s: usize, r: usize) {
    match row_at(app, s, r) {
        Some(Row::Page { page, .. }) => open(app, page),
        Some(Row::Action { id, .. }) if !id.is_empty() => act(app, &top(app), id, s, r),
        _ => {}
    }
}

/// A switch was turned.
pub fn toggled(app: &Rc<App>, s: usize, r: usize, on: bool) {
    let Some(Row::Toggle { key, .. }) = row_at(app, s, r) else {
        return;
    };
    let page = top(app);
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
                            &[OVERVIEW],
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
                &[OVERVIEW],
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
        win.set_message(words.into());
    }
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
                    ],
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
            let mut first = vec![action_with(
                w("cn_rename").into(),
                "rename",
                None,
                Some(name.clone()),
                false,
            )];
            if !is_me {
                first.push(Row::Toggle {
                    title: w("cn_is_admin").into(),
                    info: Some(w("cn_is_admin_info").into()),
                    key: "admin",
                    on: flag(p, "admin"),
                    summary: None,
                });
            }
            if flag(p, "admin") && !is_me {
                first.push(action_with(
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
            first.push(action_with(
                fill("cn_add_phone_for", &[&name]),
                "add_phone",
                Some(w("cn_add_phone_info").into()),
                None,
                false,
            ));
            first.push(action(w("cn_download_theirs").into(), "download"));
            let devices: Vec<Row> = list(Some(o), "users")
                .into_iter()
                .find(|u| s(u, "id") == Some(id))
                .map(|u| list(Some(u), "devices"))
                .unwrap_or_default()
                .into_iter()
                .map(|d| {
                    let apps: Vec<String> = list(Some(d), "apps")
                        .into_iter()
                        .filter_map(|a| s(a, "app"))
                        .map(app_name)
                        .collect();
                    page_row(
                        s(d, "name").unwrap_or("?").into(),
                        "",
                        format!("{PHONE}{}", s(d, "id").unwrap_or("")),
                        Some(format!(
                            "{} · {}",
                            apps.join(", "),
                            ago(d.get("synced").and_then(Value::as_i64))
                        )),
                    )
                })
                .collect();
            let mut out = vec![
                Section {
                    label: None,
                    rows: first,
                },
                extras(app, id, &name),
                Section {
                    label: Some(w("cn_their_phones").into()),
                    rows: if devices.is_empty() {
                        vec![Row::Note {
                            text: w("cn_no_devices").into(),
                        }]
                    } else {
                        devices
                    },
                },
            ];
            if !is_me {
                out.push(Section {
                    label: None,
                    rows: vec![action_with(
                        w("cn_remove_person").into(),
                        "remove",
                        Some(w("cn_remove_person_info").into()),
                        None,
                        true,
                    )],
                });
            }
            out
        }
    };
    Page {
        id: format!("{PERSON}{id}"),
        title: name,
        description: w("cn_person_desc").into(),
        sections,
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
                        .map(app_name)
                        .collect();
                    page_row(
                        s(d, "name").unwrap_or("?").into(),
                        "",
                        format!("{PHONE}{}", s(d, "id").unwrap_or("")),
                        Some(format!(
                            "{} · {}",
                            s(u, "name").unwrap_or(""),
                            apps.join(", ")
                        )),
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
                .map(|a| Row::Note {
                    text: fill(
                        "cn_app_synced",
                        &[
                            &s(a, "app").map_or_else(|| "?".to_string(), app_name),
                            s(a, "version").unwrap_or(""),
                            &ago(a.get("synced").and_then(Value::as_i64)),
                        ],
                    ),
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
    win.set_qr_home_label(w("cn_home").into());
    win.set_qr_home(
        a.and_then(|a| s(a, "home"))
            .unwrap_or(w("cn_not_set"))
            .into(),
    );
    win.set_qr_away_label(w("cn_away").into());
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
            let a = app.add.borrow();
            let mut names = vec![w("cn_someone_new").to_string()];
            names.extend(a.people.iter().map(|(_, n)| n.clone()));
            let chosen = a
                .person
                .as_ref()
                .and_then(|id| a.people.iter().position(|(i, _)| i == id))
                .map_or(0, |i| i + 1);
            drop(a);
            win.set_who_names(ModelRc::new(VecModel::from(
                names
                    .into_iter()
                    .map(SharedString::from)
                    .collect::<Vec<_>>(),
            )));
            win.set_who_chosen(chosen as i32);
            win.set_dialog(5);
        }
        "copy" => {
            let link = app.add.borrow().link.clone().unwrap_or_default();
            let ok = app.sys.copy(&link);
            win.set_qr_copy(w(if ok { "cn_copied" } else { "cn_copy_failed" }).into());
        }
        "new" => make_code(app),
        "addresses" => {
            win.set_dialog(0);
            say(app, "Server address comes in a later build.");
        }
        _ => {
            win.set_dialog(0);
            // someone may have joined while it showed
            forget(app, &[OVERVIEW]);
            draw(app);
            if !showing(app) {
                crate::home::check(app);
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
    }
}

/// The People and Server tabs, from the last hello.
pub fn draw_tabs(app: &App) {
    let Some(win) = app.w.upgrade() else { return };
    let h = app.home.borrow();
    let admin = h.admin();
    let hello = h.hello.clone();
    drop(h);
    let me = hello
        .as_ref()
        .and_then(|v| v.pointer("/you/person/id"))
        .and_then(Value::as_str);
    let people = list(hello.as_ref(), "people");
    win.set_people_label(
        plural("cn_status_people", people.len(), &[])
            .to_uppercase()
            .into(),
    );
    win.set_people_rows(rows_model(
        people
            .iter()
            .map(|p| {
                let id = s(p, "id").unwrap_or("");
                let name = s(p, "name").unwrap_or("?");
                main_row(
                    "people",
                    if Some(id) == me {
                        fill("cn_you", &[name])
                    } else {
                        name.into()
                    },
                    w(if flag(p, "admin") {
                        "cn_admin_yes"
                    } else {
                        "cn_person_not_admin"
                    })
                    .into(),
                    admin,
                    &format!("{PERSON}{id}"),
                )
            })
            .collect(),
    ));
    win.set_people_admin(admin);
    win.set_people_more(rows_model(vec![
        main_row("device", w("cn_phones").into(), String::new(), true, PHONES),
        main_row(
            "person",
            w("cn_people_manage").into(),
            String::new(),
            true,
            PEOPLE,
        ),
    ]));
    win.set_people_not_admin(w("cn_people_not_admin").into());
    let ha = hello
        .as_ref()
        .and_then(|v| v.pointer("/ha/connected"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let ha_words = w(if ha {
        "cn_ha_linked"
    } else {
        "cn_ha_not_linked"
    });
    if admin {
        win.set_server_label(w("cn_tab_server").to_uppercase().into());
        win.set_server_rows(rows_model(vec![
            main_row("home", w("cn_ha").into(), ha_words.into(), true, "ha"),
            main_row(
                "download",
                w("cn_download").into(),
                String::new(),
                true,
                "download",
            ),
            main_row(
                "bin",
                w("cn_deleted").into(),
                String::new(),
                true,
                "deleted",
            ),
            main_row(
                "backup",
                w("cn_backups").into(),
                String::new(),
                true,
                "backups",
            ),
            main_row(
                "server",
                w("cn_server_settings").into(),
                String::new(),
                true,
                "server_settings",
            ),
        ]));
        win.set_web_label(w("cn_web_title").to_uppercase().into());
        win.set_web_rows(rows_model(vec![main_row(
            "qr",
            w("cn_web_scan").into(),
            w("cn_web_short").into(),
            true,
            "scan_signin",
        )]));
        win.set_server_note(SharedString::new());
    } else {
        win.set_server_label(w("cn_server_yours").to_uppercase().into());
        win.set_server_rows(rows_model(vec![
            main_row("home", w("cn_ha").into(), ha_words.into(), false, ""),
            main_row(
                "download",
                w("cn_download").into(),
                w("cn_download_yours").into(),
                true,
                "mine:download",
            ),
            main_row(
                "bin",
                w("cn_deleted").into(),
                w("cn_deleted_yours").into(),
                true,
                "mine:deleted",
            ),
        ]));
        win.set_web_label(SharedString::new());
        win.set_web_rows(rows_model(Vec::new()));
        win.set_server_note(w("cn_server_not_admin").into());
    }
    let enc = app.phone.as_ref().is_some_and(|p| p.client.is_encrypted());
    win.set_server_footer(
        w(if enc {
            "cn_server_encrypted"
        } else {
            "cn_server_storage"
        })
        .into(),
    );
}

/// A row on the People or Server tab.
pub fn tab_row(app: &Rc<App>, id: &str) {
    match id {
        "" => {}
        "scan_signin" => say(app, "Signing in to the web page comes in a later build."),
        id if id.starts_with("mine:") => say(app, "Your own things come in a later build."),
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
        assert_eq!(size(30 * 1024 * 1024), "30 MB");
        assert_eq!(app_name("todo"), "Plenty To Do");
        assert_eq!(percent("a b/c"), "a%20b%2Fc");
    }
}
