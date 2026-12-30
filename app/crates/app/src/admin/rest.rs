//! The rest of Plenty Connect (0.36.2, bundle 6), for admins: invite links that end (K13), guests with an end date
//! (K14), the old devices tidy-up (K25) and history on the server (K7). Each shows only when the server has it
//! (hello's features), and uses the same routes as the web page.

use std::rc::Rc;

use plenty_ui::settings::{Page, Row, Section, Value as V};
use serde_json::{json, Value};

use super::{
    action_with, change, draw, flag, get, list, medium_date, note, page_row, s, say,
    show_text_code, value_row, waiting, OVERVIEW,
};
use crate::dialog::{self, Field};
use crate::App;

/// Invite links.
pub const INVITES: &str = "invites";
/// Guests.
pub const GUESTS: &str = "guests";
/// One guest ("guest:per_…").
pub const GUEST: &str = "guest:";
/// A new guest.
pub const NEW_GUEST: &str = "newguest";
/// The old devices tidy-up.
pub const TIDY: &str = "devicetidy";

const INVITES_PATH: &str = "/api/v1/web/invite-links";
const GUESTS_PATH: &str = "/api/v1/web/guests";
const TIDY_PATH: &str = "/api/v1/web/device-tidy";
const HISTORY_PATH: &str = "/api/v1/web/history";
const CALENDARS: &str = "/api/v1/web/list/calendars";
const DAY: i64 = 86_400_000;
/// How long a guest can stay, in days.
const GUEST_DAYS: [i64; 9] = [1, 2, 3, 7, 14, 30, 90, 180, 365];
/// The quiet times to choose from, in days.
const QUIET_DAYS: [i64; 6] = [30, 60, 90, 180, 365, 730];
/// The roles an invite link can be for.
const ROLES: [&str; 4] = ["adult", "teen", "child", "carer"];

/// This page's own words.
const WORDS: &[(&str, &str)] = &[
    ("invites", "Invite links"),
    ("invites_desc", "Links that let someone new join, once"),
    ("invites_info", "Each link works once and ends after %1$s hours. Only the link you make is shown, and only once."),
    ("invites_none", "No invite links yet."),
    ("invite_new", "New invite link"),
    ("invite_new_info", "Someone new joins with it from any Plenty app"),
    ("invite_for", "New links are for"),
    ("invite_label", "What it's for (optional)"),
    ("invite_label_help", "Only you see this, so you know which link is which."),
    ("invite_make", "Make the link"),
    ("invite_made", "Invite link"),
    ("invite_steps", "Scan this with a Plenty app on the new phone, or send the link. It works once, for %1$s hours."),
    ("invite_waiting", "Waiting · ends %1$s"),
    ("invite_used", "Used by %1$s, %2$s"),
    ("invite_ended", "Ended"),
    ("invite_end", "End this link now?"),
    ("invite_end_sure", "Nobody can join with it after this."),
    ("invite_end_yes", "End the link"),
    ("someone", "someone"),
    ("link", "Link"),
    ("role_adult", "Adult"),
    ("role_teen", "Teen"),
    ("role_child", "Child"),
    ("role_carer", "Carer"),
    ("guests", "Guests"),
    ("guests_desc", "People here for a while, who see only what they're given"),
    ("guests_info", "A guest sees only what's ticked for them, and nothing at all once their time ends."),
    ("guests_none", "No guests."),
    ("guest_new", "New guest"),
    ("guest_until", "Until %1$s"),
    ("guest_ended", "Ended"),
    ("guest_things", "What %1$s can see"),
    ("guest_nothing", "Nothing yet."),
    ("guest_view", "View only"),
    ("guest_edit", "Can change"),
    ("guest_end", "End their time now"),
    ("guest_end_sure", "%1$s sees nothing from now on, and their phones are disconnected."),
    ("guest_end_yes", "End now"),
    ("guest_name", "Name"),
    ("guest_name_hint", "Their name"),
    ("guest_name_none", "Not set"),
    ("guest_how_long", "Until"),
    ("guest_days", "%1$s days"),
    ("guest_day", "1 day"),
    ("guest_year", "1 year"),
    ("guest_right", "What they can do"),
    ("guest_right_info", "For everything ticked. View only means no changes at all."),
    ("guest_ticks", "What they can see"),
    ("guest_ticks_none", "None of your calendars yet. You can give them more later, from each thing's share sheet."),
    ("guest_others", "Other people can share their own things with %1$s."),
    ("guest_make", "Make the guest"),
    ("guest_make_no_name", "Give them a name first."),
    ("guest_made", "Join as %1$s"),
    ("guest_steps", "Scan this with a Plenty app on %1$s's phone. The code works for 15 minutes."),
    ("guest_on", "Guest: %1$s, until %2$s"),
    ("guest_on_label", "Guests"),
    ("guest_take_back", "Take this back from %1$s?"),
    ("guest_take_back_sure", "%1$s stops seeing it at once."),
    ("guest_take_back_yes", "Take it back"),
    ("tidy", "Old devices tidy-up"),
    ("tidy_desc", "Disconnect phones nobody uses any more"),
    ("tidy_quiet", "Disconnect quiet devices"),
    ("tidy_quiet_info", "Each night, a device that hasn't been in touch for the time below is disconnected. No data is deleted."),
    ("tidy_days", "Quiet for"),
    ("tidy_ask", "Ask when someone has many"),
    ("tidy_ask_info", "From %1$s devices, their page offers Disconnect old ones."),
    ("tidy_counts", "%1$s devices for %2$s people · %3$s quiet"),
    ("old", "Disconnect old ones"),
    ("old_info", "Keep the most recent and disconnect the others. Each can join again with one tap."),
    ("old_title", "Disconnect %1$s's old devices?"),
    ("old_sure", "Their most recent device stays. You can undo this for 10 minutes."),
    ("old_keep", "Disconnect, keep their data"),
    ("old_keep_info", "Their backups from those phones stay on the server"),
    ("old_delete", "Delete their data too"),
    ("old_delete_info", "Those phones' backups on the server are deleted. Undo can't bring them back."),
    ("old_done", "%1$s disconnected."),
    ("undo", "Undo"),
    ("undo_info", "Bring back the devices just disconnected"),
    ("undone", "They're back as they were."),
    ("history", "History on the server"),
    ("history_info", "The server keeps everyday things' earlier versions for %1$s days, so a change can be put back."),
    ("history_count", "%1$s versions kept"),
    ("history_label", "History"),
];

/// One of this page's words.
pub fn rw(name: &str) -> String {
    WORDS
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| (*v).to_string())
        .unwrap_or_default()
}

fn rfill(name: &str, values: &[&str]) -> String {
    let mut out = rw(name);
    for (i, v) in values.iter().enumerate() {
        out = out.replace(&format!("%{}$s", i + 1), v);
    }
    out
}

/// A new guest being made, and who new invite links are for.
#[derive(Default)]
pub struct Draft {
    name: String,
    days: Option<i64>,
    edit: bool,
    ticks: Vec<String>,
    invite_role: Option<String>,
}

fn now() -> i64 {
    super::now()
}

/// Whether the server has this (hello's features).
pub fn has(app: &App, feature: &str) -> bool {
    let hello = app.home.borrow().hello.clone();
    hello
        .as_ref()
        .and_then(|h| h.get("features"))
        .and_then(Value::as_array)
        .is_some_and(|f| f.iter().any(|x| x.as_str() == Some(feature)))
}

/// Whether a page is one of these.
pub fn owns(page: &str) -> bool {
    page == INVITES
        || page == GUESTS
        || page == NEW_GUEST
        || page == TIDY
        || page.starts_with(GUEST)
}

/// Builds one of these pages.
pub fn page(app: &App, id: &str) -> Page {
    if id == INVITES {
        invites(app)
    } else if id == NEW_GUEST {
        new_guest(app)
    } else if id == TIDY {
        tidy(app)
    } else if let Some(g) = id.strip_prefix(GUEST) {
        guest(app, g)
    } else {
        guests(app)
    }
}

fn date(app: &App, ms: i64) -> String {
    medium_date(ms, app.sys.offset(ms))
}

fn role_name(role: &str) -> String {
    rw(&format!("role_{role}"))
}

fn int(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}

// ------------------------------------------------------------------ People's rows

/// People's extra rows: Invite links and Guests, when the server has them.
pub fn people_rows(app: &App) -> Vec<Row> {
    let mut rows = Vec::new();
    if has(app, "invite-links") {
        rows.push(page_row(rw("invites"), "link", INVITES.into(), None));
    }
    if has(app, "guests") {
        rows.push(page_row(rw("guests"), "people", GUESTS.into(), None));
    }
    rows
}

/// Server settings' extra rows: the old devices tidy-up.
pub fn server_rows(app: &App) -> Vec<Row> {
    if has(app, "device-tidy") {
        vec![page_row(rw("tidy"), "tidy", TIDY.into(), None)]
    } else {
        Vec::new()
    }
}

// ------------------------------------------------------------------ invite links (K13)

fn invite_line(app: &App, l: &Value) -> String {
    match s(l, "status") {
        Some("waiting") => rfill("invite_waiting", &[&date(app, int(l, "expires"))]),
        Some("used") => {
            let who = s(l, "usedByName").map_or_else(|| rw("someone"), str::to_string);
            rfill(
                "invite_used",
                &[&who, &super::ago(l.get("usedAt").and_then(Value::as_i64))],
            )
        }
        _ => rw("invite_ended"),
    }
}

fn invites(app: &App) -> Page {
    let sections = match get(app, INVITES_PATH) {
        None => waiting(app, INVITES_PATH),
        Some(d) => {
            let hours = int(&d, "hours").to_string();
            let mut rows: Vec<Row> = list(Some(&d), "links")
                .into_iter()
                .map(|l| {
                    let label = s(l, "label").filter(|x| !x.is_empty());
                    let title = label.map_or_else(
                        || role_name(s(l, "role").unwrap_or("adult")),
                        str::to_string,
                    );
                    let id = if s(l, "status") == Some("waiting") {
                        "rest_invite"
                    } else {
                        ""
                    };
                    action_with(title, id, None, Some(invite_line(app, l)), false)
                })
                .collect();
            if rows.is_empty() {
                rows.push(Row::Note {
                    text: rw("invites_none"),
                });
            }
            let role = app.admin.borrow().guest_draft.invite_role.clone();
            let role = role.unwrap_or_else(|| "adult".into());
            vec![
                Section {
                    label: None,
                    rows: vec![
                        Row::Action {
                            title: rw("invite_new"),
                            info: Some(rw("invite_new_info")),
                            id: "rest_invite_new",
                            value: None,
                            danger: false,
                            icon: Some("plus"),
                        },
                        Row::Choice {
                            title: rw("invite_for"),
                            info: None,
                            key: "rest_invite_role",
                            options: ROLES
                                .iter()
                                .map(|r| (V::Text((*r).into()), role_name(r)))
                                .collect(),
                            chosen: V::Text(role),
                        },
                    ],
                },
                Section { label: None, rows },
                note(rfill("invites_info", &[&hours])),
            ]
        }
    };
    Page {
        id: INVITES.into(),
        title: rw("invites"),
        description: rw("invites_desc"),
        sections,
    }
}

fn invite_new(app: &Rc<App>) {
    let role = app.admin.borrow().guest_draft.invite_role.clone();
    let role = role.unwrap_or_else(|| "adult".into());
    let fields = vec![Field {
        help: rw("invite_label_help"),
        optional: true,
        ..Field::new("label", rw("invite_label"))
    }];
    super::form(
        app,
        rw("invite_new"),
        None,
        fields,
        rw("invite_make"),
        super::call("POST", INVITES_PATH.into(), &[INVITES_PATH]),
        move |v| {
            let label = v.first().cloned().unwrap_or_default();
            json!({ "label": (!label.is_empty()).then_some(label), "role": role })
        },
        |app, out| {
            if let Some(link) = s(&out, "link") {
                let hours = get(app, INVITES_PATH).map_or(48, |d| int(&d, "hours"));
                let steps = rfill("invite_steps", &[&hours.to_string()]);
                show_text_code(app, &rw("invite_made"), link, &steps);
            }
        },
    );
}

fn invite_end(app: &Rc<App>, r: usize) {
    let d = get(app, INVITES_PATH).unwrap_or(Value::Null);
    let links = list(Some(&d), "links");
    let Some(id) = links.get(r).and_then(|l| s(l, "id")).map(str::to_string) else {
        return;
    };
    dialog::ask(
        app,
        rw("invite_end"),
        rw("invite_end_sure"),
        rw("invite_end_yes"),
        true,
        move |app| {
            change(
                app,
                "POST",
                format!("{INVITES_PATH}/{id}/end"),
                Some(json!({})),
                &[INVITES_PATH],
                |_, _| {},
            )
        },
        |_| {},
    );
}

// ------------------------------------------------------------------ guests (K14)

fn guest_line(app: &App, g: &Value) -> String {
    if flag(g, "ended") {
        rw("guest_ended")
    } else {
        rfill("guest_until", &[&date(app, int(g, "ends"))])
    }
}

fn guests(app: &App) -> Page {
    let sections = match get(app, GUESTS_PATH) {
        None => waiting(app, GUESTS_PATH),
        Some(d) => {
            let mut rows: Vec<Row> = list(Some(&d), "guests")
                .into_iter()
                .map(|g| {
                    let name = s(g, "name").unwrap_or("?").to_string();
                    let id = s(g, "id").unwrap_or("");
                    page_row(
                        name,
                        "person",
                        format!("{GUEST}{id}"),
                        Some(guest_line(app, g)),
                    )
                })
                .collect();
            if rows.is_empty() {
                rows.push(Row::Note {
                    text: rw("guests_none"),
                });
            }
            vec![
                Section {
                    label: None,
                    rows: vec![page_row(rw("guest_new"), "plus", NEW_GUEST.into(), None)],
                },
                Section { label: None, rows },
                note(rw("guests_info")),
            ]
        }
    };
    Page {
        id: GUESTS.into(),
        title: rw("guests"),
        description: rw("guests_desc"),
        sections,
    }
}

fn right_name(right: Option<&str>) -> String {
    rw(if right == Some("edit") {
        "guest_edit"
    } else {
        "guest_view"
    })
}

fn guest(app: &App, id: &str) -> Page {
    let d = get(app, GUESTS_PATH);
    let g = list(d.as_ref(), "guests")
        .into_iter()
        .find(|g| s(g, "id") == Some(id))
        .cloned();
    let name = g
        .as_ref()
        .and_then(|g| s(g, "name"))
        .unwrap_or("?")
        .to_string();
    let sections = match (&d, &g) {
        (None, _) => waiting(app, GUESTS_PATH),
        (Some(_), None) => vec![note(crate::words::w("cn_gone").into())],
        (Some(_), Some(g)) => {
            let mut things: Vec<Row> = list(Some(g), "sees")
                .into_iter()
                .map(|x| {
                    let label = s(x, "label").filter(|l| !l.is_empty()).unwrap_or("?");
                    value_row(label.to_string(), right_name(s(x, "right")))
                })
                .collect();
            if things.is_empty() {
                things.push(Row::Note {
                    text: rw("guest_nothing"),
                });
            }
            let mut out = vec![
                Section {
                    label: None,
                    rows: vec![value_row(rw("guest_how_long"), guest_line(app, g))],
                },
                Section {
                    label: Some(rfill("guest_things", &[&name])),
                    rows: things,
                },
                note(rfill("guest_others", &[&name])),
            ];
            if !flag(g, "ended") {
                out.push(Section {
                    label: None,
                    rows: vec![action_with(
                        rw("guest_end"),
                        "rest_guest_end",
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
        id: format!("{GUEST}{id}"),
        title: name,
        description: rw("guests_desc"),
        sections,
    }
}

fn guest_end(app: &Rc<App>, id: String) {
    let d = get(app, GUESTS_PATH);
    let name = list(d.as_ref(), "guests")
        .into_iter()
        .find(|g| s(g, "id") == Some(id.as_str()))
        .and_then(|g| s(g, "name"))
        .unwrap_or("?")
        .to_string();
    dialog::ask(
        app,
        rw("guest_end"),
        rfill("guest_end_sure", &[&name]),
        rw("guest_end_yes"),
        true,
        move |app| {
            change(
                app,
                "POST",
                format!("{GUESTS_PATH}/{id}/end"),
                Some(json!({})),
                &[GUESTS_PATH, OVERVIEW],
                |_, _| {},
            )
        },
        |_| {},
    );
}

/// The calendars a new guest can be given: only the admin's own and the household's (the server checks again that
/// the maker can change each one).
fn candidates(app: &App) -> Option<Vec<(String, String)>> {
    let d = get(app, CALENDARS)?;
    let me = app
        .home
        .borrow()
        .hello
        .as_ref()
        .and_then(|h| h.pointer("/you/person/id"))
        .and_then(Value::as_str)
        .map(str::to_string);
    Some(
        list(Some(&d), "items")
            .into_iter()
            .filter(|x| flag(x, "household") || s(x, "ownerId") == me.as_deref())
            .filter_map(|x| {
                let id = s(x, "id")?.to_string();
                let label = s(x, "label").filter(|l| !l.is_empty()).unwrap_or("?");
                Some((id, label.to_string()))
            })
            .collect(),
    )
}

fn days_name(days: i64) -> String {
    match days {
        1 => rw("guest_day"),
        365 => rw("guest_year"),
        n => rfill("guest_days", &[&n.to_string()]),
    }
}

fn new_guest(app: &App) -> Page {
    let (name, days, edit, ticks) = {
        let a = app.admin.borrow();
        let g = &a.guest_draft;
        (g.name.clone(), g.days.unwrap_or(7), g.edit, g.ticks.clone())
    };
    let shown = if name.is_empty() {
        rw("guest_name_none")
    } else {
        name.clone()
    };
    let them = if name.is_empty() {
        rw("guest_name_hint")
    } else {
        name.clone()
    };
    let mut sections = vec![Section {
        label: None,
        rows: vec![
            action_with(
                rw("guest_name"),
                "rest_guest_name",
                None,
                Some(shown),
                false,
            ),
            Row::Choice {
                title: rw("guest_how_long"),
                info: None,
                key: "rest_guest_days",
                options: GUEST_DAYS
                    .iter()
                    .map(|d| (V::Int(*d), days_name(*d)))
                    .collect(),
                chosen: V::Int(days),
            },
            Row::Choice {
                title: rw("guest_right"),
                info: Some(rw("guest_right_info")),
                key: "rest_guest_right",
                options: vec![
                    (V::Text("view".into()), rw("guest_view")),
                    (V::Text("edit".into()), rw("guest_edit")),
                ],
                chosen: V::Text(if edit { "edit" } else { "view" }.into()),
            },
        ],
    }];
    match candidates(app) {
        None => sections.extend(waiting(app, CALENDARS)),
        Some(c) => {
            let mut rows: Vec<Row> = c
                .iter()
                .map(|(id, label)| Row::Toggle {
                    title: label.clone(),
                    info: None,
                    key: "rest_tick",
                    on: ticks.contains(id),
                    summary: None,
                })
                .collect();
            if rows.is_empty() {
                rows.push(Row::Note {
                    text: rw("guest_ticks_none"),
                });
            }
            sections.push(Section {
                label: Some(rw("guest_ticks")),
                rows,
            });
        }
    }
    sections.push(note(rfill("guest_others", &[&them])));
    sections.push(Section {
        label: None,
        rows: vec![action_with(
            rw("guest_make"),
            "rest_guest_make",
            None,
            None,
            false,
        )],
    });
    Page {
        id: NEW_GUEST.into(),
        title: rw("guest_new"),
        description: rw("guests_desc"),
        sections,
    }
}

fn guest_name(app: &Rc<App>) {
    let initial = app.admin.borrow().guest_draft.name.clone();
    let fields = vec![Field {
        initial,
        ..Field::new("name", rw("guest_name_hint"))
    }];
    dialog::form(
        app,
        rw("guest_name"),
        None,
        fields,
        crate::words::w("ok").into(),
        Vec::new(),
        |app, v| {
            app.admin.borrow_mut().guest_draft.name = v.first().cloned().unwrap_or_default();
            dialog::form_done(app, None);
            draw(app);
        },
    );
}

fn guest_make(app: &Rc<App>) {
    let (name, days, edit, ticks) = {
        let a = app.admin.borrow();
        let g = &a.guest_draft;
        (g.name.clone(), g.days.unwrap_or(7), g.edit, g.ticks.clone())
    };
    if name.is_empty() {
        dialog::problem(app, &rw("guest_new"), &rw("guest_make_no_name"));
        return;
    }
    let right = if edit { "edit" } else { "view" };
    let sees: Vec<Value> = ticks
        .iter()
        .map(|id| json!({ "c": "calendars", "id": id, "right": right }))
        .collect();
    // a few minutes past the day, so a phone clock a little behind the server's still asks for a whole day
    let ends = now() + days * DAY + 5 * 60_000;
    let body = json!({ "name": name, "ends": ends, "sees": sees });
    change(
        app,
        "POST",
        GUESTS_PATH.into(),
        Some(body),
        &[GUESTS_PATH, OVERVIEW],
        move |app, out| {
            let Some(link) = s(&out, "link").map(str::to_string) else {
                return;
            };
            app.admin.borrow_mut().guest_draft = Draft::default();
            super::finish_page(app);
            let title = rfill("guest_made", &[&name]);
            show_text_code(app, &title, &link, &rfill("guest_steps", &[&name]));
        },
    );
}

/// A household thing's guests, in its page ("Guest: Priya, until 12 Jan"); tapping one takes it back from them.
pub fn with_guests(app: &App, coll: &str, id: &str, mut sections: Vec<Section>) -> Vec<Section> {
    if !has(app, "guests") || id.is_empty() {
        return sections;
    }
    let key = format!("/api/v1/guests/on?c={coll}&id={id}");
    let Some(d) = get(app, &key) else {
        return sections;
    };
    let rows: Vec<Row> = list(Some(&d), "guests")
        .into_iter()
        .map(|g| {
            let name = s(g, "name").unwrap_or("?");
            let until = date(app, int(g, "ends"));
            action_with(
                rfill("guest_on", &[name, &until]),
                "rest_guest_take_back",
                None,
                Some(right_name(s(g, "right"))),
                false,
            )
        })
        .collect();
    if !rows.is_empty() {
        let at = sections.len().saturating_sub(1);
        sections.insert(
            at,
            Section {
                label: Some(rw("guest_on_label")),
                rows,
            },
        );
    }
    sections
}

fn guest_take_back(app: &Rc<App>, page: &str, r: usize) {
    let Some(item) = page.strip_prefix(super::ITEM) else {
        return;
    };
    let Some((coll, id)) = item.split_once(':') else {
        return;
    };
    let key = format!("/api/v1/guests/on?c={coll}&id={id}");
    let d = get(app, &key).unwrap_or(Value::Null);
    let Some(g) = list(Some(&d), "guests").get(r).copied().cloned() else {
        return;
    };
    let name = s(&g, "name").unwrap_or("?").to_string();
    let gid = s(&g, "id").unwrap_or("").to_string();
    let path = format!("/api/v1/guests/{gid}/sees?c={coll}&id={id}");
    dialog::ask(
        app,
        rfill("guest_take_back", &[&name]),
        rfill("guest_take_back_sure", &[&name]),
        rw("guest_take_back_yes"),
        true,
        move |app| {
            change(
                app,
                "DELETE",
                path,
                None,
                &[key.as_str(), GUESTS_PATH],
                |_, _| {},
            )
        },
        |_| {},
    );
}

// ------------------------------------------------------------------ the old devices tidy-up (K25)

fn tidy(app: &App) -> Page {
    let sections = match get(app, TIDY_PATH) {
        None => waiting(app, TIDY_PATH),
        Some(d) => {
            let days = d.get("quietDays").and_then(Value::as_i64).unwrap_or(90);
            let many = d
                .get("many")
                .and_then(Value::as_i64)
                .unwrap_or(4)
                .to_string();
            let counts = rfill(
                "tidy_counts",
                &[
                    &int(&d, "devices").to_string(),
                    &int(&d, "people").to_string(),
                    &int(&d, "quiet").to_string(),
                ],
            );
            vec![
                Section {
                    label: None,
                    rows: vec![
                        Row::Toggle {
                            title: rw("tidy_quiet"),
                            info: Some(rw("tidy_quiet_info")),
                            key: "rest_tidy_quiet",
                            on: flag(&d, "quietOff"),
                            summary: None,
                        },
                        Row::Choice {
                            title: rw("tidy_days"),
                            info: None,
                            key: "rest_tidy_days",
                            options: QUIET_DAYS
                                .iter()
                                .map(|n| (V::Int(*n), days_name(*n)))
                                .collect(),
                            chosen: V::Int(days),
                        },
                        Row::Toggle {
                            title: rw("tidy_ask"),
                            info: Some(rfill("tidy_ask_info", &[&many])),
                            key: "rest_tidy_ask",
                            on: flag(&d, "askMany"),
                            summary: None,
                        },
                    ],
                },
                note(counts),
            ]
        }
    };
    Page {
        id: TIDY.into(),
        title: rw("tidy"),
        description: rw("tidy_desc"),
        sections,
    }
}

fn tidy_put(app: &Rc<App>, body: Value) {
    change(
        app,
        "PUT",
        TIDY_PATH.into(),
        Some(body),
        &[TIDY_PATH],
        |_, _| {},
    );
}

fn devices_path(person: &str) -> String {
    format!("/api/v1/web/people/{person}/devices")
}

/// A person's page: Disconnect old ones when they have many (and Undo just after).
pub fn person_section(app: &App, person: &str) -> Option<Section> {
    if !has(app, "device-tidy") {
        return None;
    }
    let d = get(app, &devices_path(person))?;
    let undo = app
        .admin
        .borrow()
        .undo_until
        .filter(|t| *t > now())
        .is_some();
    let mut rows = Vec::new();
    if flag(&d, "ask") {
        rows.push(action_with(
            rw("old"),
            "rest_old",
            Some(rw("old_info")),
            None,
            false,
        ));
    }
    if undo {
        rows.push(action_with(
            rw("undo"),
            "rest_undo",
            Some(rw("undo_info")),
            None,
            false,
        ));
    }
    (!rows.is_empty()).then_some(Section { label: None, rows })
}

fn disconnect_old(app: &Rc<App>, person: String) {
    let o = get(app, OVERVIEW);
    let name = list(o.as_ref(), "people")
        .into_iter()
        .find(|p| s(p, "id") == Some(person.as_str()))
        .and_then(|p| s(p, "name"))
        .unwrap_or("?")
        .to_string();
    let send = move |delete: bool| -> dialog::Then {
        let person = person.clone();
        Box::new(move |app: &Rc<App>| {
            let path = format!("{}/disconnect", devices_path(&person));
            let body = json!({ "keep": "recent", "deleteData": delete });
            let reload = devices_path(&person);
            change(
                app,
                "POST",
                path,
                Some(body),
                &[reload.as_str(), OVERVIEW],
                |app, out| {
                    app.admin.borrow_mut().undo_until =
                        out.get("undoUntil").and_then(Value::as_i64);
                    let n = int(&out, "disconnected").to_string();
                    say(app, &rfill("old_done", &[&n]));
                },
            );
        })
    };
    dialog::choose(
        app,
        rfill("old_title", &[&name]),
        rw("old_sure"),
        vec![
            (rw("old_keep"), rw("old_keep_info"), false, send(false)),
            (rw("old_delete"), rw("old_delete_info"), true, send(true)),
        ],
    );
}

fn undo(app: &Rc<App>, person: &str) {
    let reload = devices_path(person);
    change(
        app,
        "POST",
        "/api/v1/web/devices/undo".into(),
        Some(json!({})),
        &[reload.as_str(), OVERVIEW],
        |app, _| {
            app.admin.borrow_mut().undo_until = None;
            say(app, &rw("undone"));
        },
    );
}

// ------------------------------------------------------------------ history on the server (K7)

/// Backups' History on the server switch, when the server has it.
pub fn with_history(app: &App, mut sections: Vec<Section>) -> Vec<Section> {
    if !has(app, "server-history") {
        return sections;
    }
    let Some(h) = get(app, HISTORY_PATH) else {
        return sections;
    };
    let days = h
        .get("days")
        .and_then(Value::as_i64)
        .unwrap_or(30)
        .to_string();
    sections.push(Section {
        label: Some(rw("history_label")),
        rows: vec![Row::Toggle {
            title: rw("history"),
            info: Some(rfill("history_info", &[&days])),
            key: "rest_history",
            on: flag(&h, "on"),
            summary: Some(rfill("history_count", &[&int(&h, "versions").to_string()])),
        }],
    });
    sections
}

// ------------------------------------------------------------------ what's tapped

/// An action row of these was tapped (its id starts `rest_`).
pub fn act(app: &Rc<App>, page: &str, id: &str, r: usize) {
    match id {
        "rest_invite_new" => invite_new(app),
        "rest_invite" => invite_end(app, r),
        "rest_guest_name" => guest_name(app),
        "rest_guest_make" => guest_make(app),
        "rest_guest_end" => {
            if let Some(g) = page.strip_prefix(GUEST) {
                guest_end(app, g.to_string());
            }
        }
        "rest_guest_take_back" => guest_take_back(app, page, r),
        "rest_old" => {
            if let Some(p) = page.strip_prefix(super::PERSON) {
                disconnect_old(app, p.to_string());
            }
        }
        "rest_undo" => {
            if let Some(p) = page.strip_prefix(super::PERSON) {
                undo(app, p);
            }
        }
        _ => {}
    }
}

/// A switch of these was turned (its key starts `rest_`).
pub fn toggled(app: &Rc<App>, key: &str, r: usize, on: bool) {
    match key {
        "rest_tick" => {
            let Some(c) = candidates(app) else { return };
            let Some((id, _)) = c.get(r) else { return };
            {
                let mut a = app.admin.borrow_mut();
                let t = &mut a.guest_draft.ticks;
                t.retain(|x| x != id);
                if on {
                    t.push(id.clone());
                }
            }
            draw(app);
        }
        "rest_tidy_quiet" => tidy_put(app, json!({ "quietOff": on })),
        "rest_tidy_ask" => tidy_put(app, json!({ "askMany": on })),
        "rest_history" => change(
            app,
            "PUT",
            HISTORY_PATH.into(),
            Some(json!({ "on": on })),
            &[HISTORY_PATH],
            |_, _| {},
        ),
        _ => draw(app),
    }
}

/// A choice of these; false when it isn't one.
pub fn chose(app: &Rc<App>, key: &str, v: &V) -> bool {
    match (key, v) {
        ("rest_invite_role", V::Text(role)) => {
            app.admin.borrow_mut().guest_draft.invite_role = Some(role.clone());
            draw(app);
        }
        ("rest_guest_days", V::Int(d)) => {
            app.admin.borrow_mut().guest_draft.days = Some(*d);
            draw(app);
        }
        ("rest_guest_right", V::Text(r)) => {
            app.admin.borrow_mut().guest_draft.edit = r == "edit";
            draw(app);
        }
        ("rest_tidy_days", V::Int(d)) => tidy_put(app, json!({ "quietDays": d })),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_used_is_there() {
        let src = include_str!("rest.rs");
        for call in ["rw(\"", "rfill(\""] {
            for part in src.split(call).skip(1) {
                let name = part.split('"').next().unwrap_or_default();
                if name.is_empty() {
                    continue;
                }
                assert!(!rw(name).is_empty(), "no word for {name}");
            }
        }
        for r in ROLES {
            assert!(!role_name(r).is_empty(), "no word for {r}");
        }
    }

    #[test]
    fn the_choices_are_the_servers() {
        // the server takes a guest from a day to 366 days, and quiet times from 30 to 730 days
        assert!(GUEST_DAYS.iter().all(|d| (1..=366).contains(d)));
        assert!(QUIET_DAYS.iter().all(|d| (30..=730).contains(d)));
        assert!(QUIET_DAYS.contains(&90));
    }
}
