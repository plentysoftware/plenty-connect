//! The family emergency sheet (0.36.3, K15; the redesign's page 39), for everyone: the sheet as it prints (Plenty
//! Core's `EmergencySheetPage`, drawn over the page's rows), Print or save as PDF (Core's `printed::EmergencySheet`,
//! an A4 PDF handed to Android's print screen), each person's own lines, and for admins the household's groups and
//! lines, the offline copy (on by default: this phone keeps the last sheet it read, so it opens with no internet)
//! and the public link (off by default; asked about before it's made). Shows only when the server has
//! `emergency-sheet`.

use std::rc::Rc;

use plenty_ui::printed::{EmergencySheet, SheetGroup, SheetLine};
use plenty_ui::settings::{Page, Row, Section};
use serde_json::{json, Value};

use super::super::{
    action_with, call, change, draw, flag, form, get, list, note, page_row, s, say, value_row,
    waiting,
};
use super::{date, has, int};
use crate::dialog::{self, Field};
use crate::App;

/// The sheet's page.
pub const SHEET: &str = "sheet";
/// One of the household's groups, for admins ("sheetgroup:call").
pub const GROUP: &str = "sheetgroup:";
/// The sheet as everyone reads it, with this person's own lines.
const MINE_PATH: &str = "/api/v1/mine/sheet";
/// The household's groups and the two switches, for admins.
const WEB_PATH: &str = "/api/v1/web/sheet";
const SETTINGS_PATH: &str = "/api/v1/web/sheet/settings";
/// Where the offline copy is kept on the phone (the app's own store).
const OFFLINE: &str = "emergency-sheet";
/// The server's most lines of one's own (sheet.rs MOST_MINE).
const MOST_MINE: usize = 10;

const WORDS: &[(&str, &str)] = &[
    ("sheet", "Emergency sheet"),
    ("sheet_desc", "Who to call, the doctor, allergies and the water main, on one page"),
    ("sheet_row_info", "On paper, and on every phone with no internet"),
    ("sheet_print", "Print or save as PDF"),
    ("sheet_print_info", "On A4 paper, or as a PDF to keep"),
    ("sheet_printed", "Printed %1$s · from Plenty Connect"),
    ("sheet_no_print", "This phone can't print. Save the PDF instead, and print it from somewhere else."),
    ("sheet_saved", "Saved"),
    ("sheet_not_saved", "The PDF wasn't saved."),
    ("sheet_pdf_name", "Emergency sheet.pdf"),
    ("sheet_offline_used", "No connection. This is the copy kept on this phone, from %1$s."),
    ("sheet_mine", "Your lines"),
    ("sheet_mine_info", "Each person picks their own lines, like an allergy or a medicine. They show with your name."),
    ("sheet_mine_none", "Nothing of yours on it yet."),
    ("sheet_mine_add", "Add a line"),
    ("sheet_mine_full", "You have 10 lines, the most there can be. Remove one first."),
    ("sheet_pick_group", "Which part of the sheet?"),
    ("sheet_pick_group_info", "It shows under this heading."),
    ("sheet_what", "What it is"),
    ("sheet_what_hint", "Like peanuts, or Asthma"),
    ("sheet_detail", "The detail (optional)"),
    ("sheet_detail_hint", "Like EpiPen, kitchen drawer"),
    ("sheet_save", "Save"),
    ("sheet_line_change", "Change"),
    ("sheet_line_off", "Remove this line"),
        ("sheet_guest_note", "A guest can read the sheet, but only the household adds to it."),
    ("sheet_household", "The household's lines"),
    ("sheet_lines", "%1$s lines"),
    ("sheet_one_line", "1 line"),
    ("sheet_no_lines", "Nothing yet"),
    ("sheet_group_add", "Add a group"),
    ("sheet_group_add_info", "Like Pets, Medicines or Spare key"),
    ("sheet_heading", "Heading"),
    ("sheet_heading_hint", "Like PETS"),
    ("sheet_note", "A note after it (optional)"),
    ("sheet_note_hint", "Like each person chose"),
    ("sheet_group_lines", "Lines"),
    ("sheet_line_add", "Add a line"),
    ("sheet_left", "Who or what"),
    ("sheet_left_hint", "Like Alex, or Dr Lee, Gum St Clinic"),
    ("sheet_right", "Number or detail (optional)"),
    ("sheet_right_hint", "Like 0491 570 006"),
    ("sheet_people_lines", "Lines people added here: %1$s. Each person changes their own."),
    ("sheet_group_off", "Remove this group"),
    ("sheet_group_off_sure", "Its lines go, and people's own lines under it stop showing. People's lines come back if a group with this name is added again."),
    ("sheet_sharing", "Sharing"),
    ("sheet_offline", "Offline copy on every phone"),
    ("sheet_offline_info", "Each phone keeps the last sheet it read, so it opens with no internet"),
    ("sheet_public", "Public link"),
    ("sheet_public_info", "Anyone with the link can read the sheet in a browser, without signing in"),
    ("sheet_public_sure_title", "Make a public link?"),
    ("sheet_public_sure", "Anyone with the link can read the whole sheet, the phone numbers and allergies too, without signing in. Only send it to people you trust, like a babysitter. You can turn it off at any time, and it stops at once."),
    ("sheet_public_yes", "Make the link"),
    ("sheet_copy", "Copy the link"),
    ("sheet_copied", "Link copied"),
    ("sheet_new_link", "Make a new link"),
    ("sheet_new_link_info", "The old link stops working"),
    ("sheet_new_link_sure", "Anyone with the old link can't open the sheet any more."),
    ("sheet_on", "On"),
    ("sheet_off", "Off"),
    ("sheet_ask_admin", "Your admins choose these."),
    ("sheet_guest", "Emergency sheet"),
    ("sheet_guest_info", "View only: who to call, the doctor, allergies and the water main"),
];

fn rw(name: &str) -> String {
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

fn set_key(v: &mut Value, k: &str, x: Value) {
    if let Some(o) = v.as_object_mut() {
        o.insert(k.to_string(), x);
    }
}

/// A guest's words for the sheet (New guest, and a guest's page).
pub fn guest_words() -> (String, String) {
    (rw("sheet_guest"), rw("sheet_guest_info"))
}

/// Whether a page is one of these.
pub fn owns(page: &str) -> bool {
    page == SHEET || page.starts_with(GROUP)
}

/// The row that opens the sheet (Settings › Plenty Connect, Home and the Server tab), when the server has it.
pub fn row(app: &App) -> Option<Row> {
    has(app, "emergency-sheet")
        .then(|| page_row(rw("sheet"), "sos", SHEET.into(), Some(rw("sheet_row_info"))))
}

/// Settings › Plenty Connect's row for the sheet, for everyone, when the server has it.
pub fn settings_row(app: &App) -> Option<Row> {
    has(app, "emergency-sheet").then(|| Row::Action {
        title: rw("sheet"),
        info: Some(rw("sheet_row_info")),
        id: "emergency_sheet",
        value: None,
        danger: false,
        icon: Some("sos"),
    })
}

/// Home's words for the sheet's row, when the server has it.
pub fn home_words(app: &App) -> Option<(String, String)> {
    has(app, "emergency-sheet").then(|| (rw("sheet"), rw("sheet_row_info")))
}

/// The sheet as last read, and when, from the offline copy when the server can't be reached (`Some(at)`).
fn sheet(app: &App) -> Option<(Value, Option<i64>)> {
    if let Some(v) = get(app, MINE_PATH) {
        keep_offline(app, &v);
        return Some((v, None));
    }
    let failed = app.admin.borrow().problems.contains_key(MINE_PATH);
    if !failed {
        return None;
    }
    let kept = kept_offline(app)?;
    let at = int(&kept, "at");
    kept.get("sheet").cloned().map(|v| (v, Some(at)))
}

fn kept_offline(app: &App) -> Option<Value> {
    let p = app.phone.as_ref()?;
    plenty_model::source::Ledger::get(p.store.as_ref(), OFFLINE)
        .ok()
        .flatten()
        .filter(|t| !t.is_empty())
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
}

/// Keeps the sheet on the phone while its offline copy is on, and drops it once it's off. Written only when it
/// changed.
fn keep_offline(app: &App, v: &Value) {
    let Some(p) = app.phone.as_ref() else { return };
    let before = kept_offline(app);
    if !flag(v, "offline") {
        if before.is_some() {
            let _ = plenty_model::source::Ledger::put(p.store.as_ref(), OFFLINE, "");
        }
        return;
    }
    if before.as_ref().and_then(|b| b.get("sheet")) == Some(v) {
        return;
    }
    let text = json!({ "at": super::super::now(), "sheet": v }).to_string();
    let _ = plenty_model::source::Ledger::put(p.store.as_ref(), OFFLINE, &text);
}

/// The sheet for Plenty Core's printed pieces.
fn printed(app: &App, v: &Value) -> EmergencySheet {
    let groups = list(Some(v), "groups")
        .into_iter()
        .map(|g| SheetGroup {
            heading: s(g, "heading").unwrap_or("").to_string(),
            note: s(g, "note").unwrap_or("").to_string(),
            lines: list(Some(g), "lines")
                .into_iter()
                .map(|l| SheetLine {
                    left: s(l, "left").unwrap_or("").to_string(),
                    right: s(l, "right").unwrap_or("").to_string(),
                })
                .collect(),
        })
        .collect();
    EmergencySheet {
        household: s(v, "household").unwrap_or("Home").to_string(),
        groups,
        foot: rfill("sheet_printed", &[&date(app, super::super::now())]),
    }
}

/// What the page shows above its rows: the sheet as it prints (only on the sheet's own page).
pub fn preview(app: &App, page: &str) -> Option<EmergencySheet> {
    if page != SHEET {
        return None;
    }
    let (v, _) = sheet(app)?;
    Some(printed(app, &v))
}

/// Builds one of these pages.
pub fn page(app: &App, id: &str) -> Page {
    match id.strip_prefix(GROUP) {
        Some(g) => group(app, g),
        None => sheet_page(app),
    }
}

fn on_off(on: bool) -> String {
    rw(if on { "sheet_on" } else { "sheet_off" })
}

fn lines_words(n: usize) -> String {
    match n {
        0 => rw("sheet_no_lines"),
        1 => rw("sheet_one_line"),
        n => rfill("sheet_lines", &[&n.to_string()]),
    }
}

/// The heading of one of the sheet's groups, by id.
fn heading_of(v: &Value, id: &str) -> String {
    list(Some(v), "groups")
        .into_iter()
        .find(|g| s(g, "id") == Some(id))
        .and_then(|g| s(g, "heading"))
        .unwrap_or("")
        .to_string()
}

fn sheet_page(app: &App) -> Page {
    let sections = match sheet(app) {
        None => waiting(app, MINE_PATH),
        Some((v, offline_at)) => {
            let mut out = Vec::new();
            if let Some(at) = offline_at {
                out.push(note(rfill("sheet_offline_used", &[&date(app, at)])));
            }
            out.push(Section {
                label: None,
                rows: vec![action_with(
                    rw("sheet_print"),
                    "rest_s_print",
                    Some(rw("sheet_print_info")),
                    None,
                    false,
                )],
            });
            if offline_at.is_none() {
                out.push(mine(&v));
            }
            let admin = flag(&v, "admin") && offline_at.is_none();
            if admin {
                out.extend(household(app));
            } else if !flag(&v, "guest") {
                out.push(Section {
                    label: Some(rw("sheet_sharing")),
                    rows: vec![
                        value_row(rw("sheet_offline"), on_off(flag(&v, "offline"))),
                        value_row(rw("sheet_public"), on_off(flag(&v, "public"))),
                    ],
                });
                out.push(note(rw("sheet_ask_admin")));
            }
            out
        }
    };
    Page {
        id: SHEET.into(),
        title: rw("sheet"),
        description: rw("sheet_desc"),
        sections,
    }
}

/// Your lines: each one, to change or take off, and Add a line (guests only read).
fn mine(v: &Value) -> Section {
    if flag(v, "guest") {
        return Section {
            label: None,
            rows: vec![Row::Note {
                text: rw("sheet_guest_note"),
            }],
        };
    }
    let mut rows: Vec<Row> = list(Some(v), "mine")
        .into_iter()
        .map(|l| {
            let left = s(l, "left").filter(|x| !x.is_empty());
            let right = s(l, "right").unwrap_or("");
            let head = heading_of(v, s(l, "group").unwrap_or(""));
            let info = if right.is_empty() {
                head
            } else {
                format!("{head} · {right}")
            };
            action_with(
                left.unwrap_or(right).to_string(),
                "rest_s_mine",
                Some(info),
                None,
                false,
            )
        })
        .collect();
    if rows.is_empty() {
        rows.push(Row::Note {
            text: rw("sheet_mine_none"),
        });
    }
    rows.push(action_with(
        rw("sheet_mine_add"),
        "rest_s_mine_add",
        Some(rw("sheet_mine_info")),
        None,
        false,
    ));
    Section {
        label: Some(rw("sheet_mine")),
        rows,
    }
}

/// For admins: the household's groups, Add a group, and the two switches.
fn household(app: &App) -> Vec<Section> {
    let Some(w) = get(app, WEB_PATH) else {
        return waiting(app, WEB_PATH);
    };
    let mut rows: Vec<Row> = list(Some(&w), "groups")
        .into_iter()
        .map(|g| {
            page_row(
                s(g, "heading").unwrap_or("?").to_string(),
                "list",
                format!("{GROUP}{}", s(g, "id").unwrap_or("")),
                Some(lines_words(list(Some(g), "lines").len())),
            )
        })
        .collect();
    rows.push(action_with(
        rw("sheet_group_add"),
        "rest_s_group_add",
        Some(rw("sheet_group_add_info")),
        None,
        false,
    ));
    let public = flag(&w, "public");
    let mut sharing = vec![
        Row::Toggle {
            title: rw("sheet_offline"),
            info: Some(rw("sheet_offline_info")),
            key: "rest_s_offline",
            on: flag(&w, "offline"),
            summary: None,
        },
        Row::Toggle {
            title: rw("sheet_public"),
            info: Some(rw("sheet_public_info")),
            key: "rest_s_public",
            on: public,
            summary: None,
        },
    ];
    if let Some(link) = s(&w, "link").filter(|_| public) {
        sharing.push(action_with(
            rw("sheet_copy"),
            "rest_s_copy",
            None,
            Some(link.to_string()),
            false,
        ));
        sharing.push(action_with(
            rw("sheet_new_link"),
            "rest_s_new_link",
            Some(rw("sheet_new_link_info")),
            None,
            false,
        ));
    }
    vec![
        Section {
            label: Some(rw("sheet_household")),
            rows,
        },
        Section {
            label: Some(rw("sheet_sharing")),
            rows: sharing,
        },
    ]
}

/// The household's groups as the admins' page last read them.
fn groups(app: &App) -> Vec<Value> {
    get(app, WEB_PATH)
        .and_then(|w| w.get("groups").and_then(Value::as_array).cloned())
        .unwrap_or_default()
}

fn group(app: &App, id: &str) -> Page {
    let gs = groups(app);
    let g = gs.iter().find(|g| s(g, "id") == Some(id)).cloned();
    let title = g
        .as_ref()
        .and_then(|g| s(g, "heading"))
        .unwrap_or("")
        .to_string();
    let sections = match (get(app, WEB_PATH), g) {
        (None, _) => waiting(app, WEB_PATH),
        (Some(_), None) => vec![note(crate::words::w("cn_gone").into())],
        (Some(w), Some(g)) => {
            let mut lines: Vec<Row> = list(Some(&g), "lines")
                .into_iter()
                .map(|l| {
                    let left = s(l, "left").filter(|x| !x.is_empty());
                    let right = s(l, "right").unwrap_or("");
                    action_with(
                        left.unwrap_or(right).to_string(),
                        "rest_s_g_line",
                        left.and(Some(right.to_string())).filter(|x| !x.is_empty()),
                        None,
                        false,
                    )
                })
                .collect();
            lines.push(action_with(
                rw("sheet_line_add"),
                "rest_s_g_add",
                None,
                None,
                false,
            ));
            let theirs = list(w.get("sheet"), "groups")
                .into_iter()
                .find(|x| s(x, "id") == Some(id))
                .map(|x| {
                    list(Some(x), "lines")
                        .into_iter()
                        .filter(|l| l.get("who").is_some_and(|w| !w.is_null()))
                        .count()
                })
                .unwrap_or(0);
            let mut out = vec![
                Section {
                    label: None,
                    rows: vec![
                        action_with(
                            rw("sheet_heading"),
                            "rest_s_g_heading",
                            None,
                            Some(title.clone()),
                            false,
                        ),
                        action_with(
                            rw("sheet_note"),
                            "rest_s_g_heading",
                            None,
                            s(&g, "note").filter(|n| !n.is_empty()).map(str::to_string),
                            false,
                        ),
                    ],
                },
                Section {
                    label: Some(rw("sheet_group_lines")),
                    rows: lines,
                },
            ];
            if theirs > 0 {
                out.push(note(rfill("sheet_people_lines", &[&theirs.to_string()])));
            }
            out.push(Section {
                label: None,
                rows: vec![action_with(
                    rw("sheet_group_off"),
                    "rest_s_g_remove",
                    None,
                    None,
                    true,
                )],
            });
            out
        }
    };
    Page {
        id: format!("{GROUP}{id}"),
        title,
        description: rw("sheet_desc"),
        sections,
    }
}

// ------------------------------------------------------------------ changes

/// Sends the household's groups, changed by `edit`.
fn put_groups(
    app: &Rc<App>,
    edit: impl FnOnce(&mut Vec<Value>),
    then: impl FnOnce(&Rc<App>) + Send + 'static,
) {
    let mut gs = groups(app);
    edit(&mut gs);
    change(
        app,
        "PUT",
        WEB_PATH.into(),
        Some(json!({ "groups": gs })),
        &[WEB_PATH, MINE_PATH],
        move |app, _| then(app),
    );
}

/// A line's two boxes, filled with what it says now.
fn line_fields(left: &str, right: &str, own: bool) -> Vec<Field> {
    let (l, lh, r, rh) = if own {
        (
            "sheet_what",
            "sheet_what_hint",
            "sheet_detail",
            "sheet_detail_hint",
        )
    } else {
        (
            "sheet_left",
            "sheet_left_hint",
            "sheet_right",
            "sheet_right_hint",
        )
    };
    vec![
        Field {
            help: rw(lh),
            initial: left.to_string(),
            ..Field::new("left", rw(l))
        },
        Field {
            help: rw(rh),
            initial: right.to_string(),
            ..Field::new("right", rw(r))
        },
    ]
}

fn two(v: &[String]) -> Value {
    json!({
        "left": v.first().cloned().unwrap_or_default(),
        "right": v.get(1).cloned().unwrap_or_default(),
    })
}

/// This person's own lines, as last read.
fn my_lines(app: &App) -> Vec<Value> {
    get(app, MINE_PATH)
        .and_then(|v| v.get("mine").and_then(Value::as_array).cloned())
        .unwrap_or_default()
}

/// Sends this person's lines, with line `at` replaced by what the form says (or added at the end, `None`).
fn mine_form(app: &Rc<App>, group: String, at: Option<usize>) {
    let lines = my_lines(app);
    let now = at
        .and_then(|i| lines.get(i))
        .cloned()
        .unwrap_or(Value::Null);
    let fields = line_fields(
        s(&now, "left").unwrap_or(""),
        s(&now, "right").unwrap_or(""),
        true,
    );
    let title = if at.is_some() {
        rw("sheet_line_change")
    } else {
        rw("sheet_mine_add")
    };
    form(
        app,
        title,
        None,
        fields,
        rw("sheet_save"),
        call("PUT", MINE_PATH.into(), &[MINE_PATH, WEB_PATH]),
        move |v| {
            let mut one = two(v);
            set_key(&mut one, "group", json!(group.as_str()));
            let mut all = lines.clone();
            match at.filter(|i| *i < all.len()) {
                Some(i) => {
                    if let Some(x) = all.get_mut(i) {
                        *x = one;
                    }
                }
                None => all.push(one),
            }
            json!({ "lines": all })
        },
        |_, _| {},
    );
}

fn mine_add(app: &Rc<App>) {
    if my_lines(app).len() >= MOST_MINE {
        dialog::problem(app, &rw("sheet_mine_add"), &rw("sheet_mine_full"));
        return;
    }
    let Some(v) = get(app, MINE_PATH) else { return };
    let choices: Vec<(String, String, bool, dialog::Then)> = list(Some(&v), "groups")
        .into_iter()
        .filter_map(|g| {
            let id = s(g, "id")?.to_string();
            let then: dialog::Then = Box::new(move |app: &Rc<App>| mine_form(app, id, None));
            Some((
                s(g, "heading").unwrap_or("?").to_string(),
                String::new(),
                false,
                then,
            ))
        })
        .collect();
    dialog::choose(
        app,
        rw("sheet_pick_group"),
        rw("sheet_pick_group_info"),
        choices,
    );
}

fn mine_tapped(app: &Rc<App>, r: usize) {
    let lines = my_lines(app);
    let Some(l) = lines.get(r).cloned() else {
        return;
    };
    let group = s(&l, "group").unwrap_or("").to_string();
    let title = s(&l, "left")
        .filter(|x| !x.is_empty())
        .or_else(|| s(&l, "right"))
        .unwrap_or("")
        .to_string();
    let change_it: dialog::Then = Box::new(move |app: &Rc<App>| mine_form(app, group, Some(r)));
    let off: dialog::Then = Box::new(move |app: &Rc<App>| {
        let mut rest = my_lines(app);
        if r < rest.len() {
            rest.remove(r);
        }
        change(
            app,
            "PUT",
            MINE_PATH.into(),
            Some(json!({ "lines": rest })),
            &[MINE_PATH, WEB_PATH],
            |_, _| {},
        );
    });
    dialog::choose(
        app,
        title,
        String::new(),
        vec![
            (rw("sheet_line_change"), String::new(), false, change_it),
            (rw("sheet_line_off"), String::new(), true, off),
        ],
    );
}

fn group_add(app: &Rc<App>) {
    let fields = vec![
        Field {
            help: rw("sheet_heading_hint"),
            ..Field::new("heading", rw("sheet_heading"))
        },
        Field {
            help: rw("sheet_note_hint"),
            ..Field::new("note", rw("sheet_note"))
        },
    ];
    let gs = groups(app);
    form(
        app,
        rw("sheet_group_add"),
        None,
        fields,
        rw("sheet_save"),
        call("PUT", WEB_PATH.into(), &[WEB_PATH, MINE_PATH]),
        move |v| {
            let mut all = gs.clone();
            all.push(json!({
                "heading": v.first().cloned().unwrap_or_default(),
                "note": v.get(1).cloned().unwrap_or_default(),
                "lines": [],
            }));
            json!({ "groups": all })
        },
        |_, _| {},
    );
}

/// The group a group page is about.
fn group_id(page: &str) -> Option<String> {
    page.strip_prefix(GROUP).map(str::to_string)
}

/// Changes one group (`edit` gets it) and sends them all, from a form.
fn group_form(
    app: &Rc<App>,
    id: String,
    title: String,
    fields: Vec<Field>,
    edit: impl Fn(&mut Value, &[String]) + 'static,
) {
    let gs = groups(app);
    form(
        app,
        title,
        None,
        fields,
        rw("sheet_save"),
        call("PUT", WEB_PATH.into(), &[WEB_PATH, MINE_PATH]),
        move |v| {
            let mut all = gs.clone();
            if let Some(g) = all.iter_mut().find(|g| s(g, "id") == Some(id.as_str())) {
                edit(g, v);
            }
            json!({ "groups": all })
        },
        |_, _| {},
    );
}

fn group_heading(app: &Rc<App>, id: String) {
    let gs = groups(app);
    let Some(g) = gs.iter().find(|g| s(g, "id") == Some(id.as_str())) else {
        return;
    };
    let fields = vec![
        Field {
            help: rw("sheet_heading_hint"),
            initial: s(g, "heading").unwrap_or("").to_string(),
            ..Field::new("heading", rw("sheet_heading"))
        },
        Field {
            help: rw("sheet_note_hint"),
            initial: s(g, "note").unwrap_or("").to_string(),
            ..Field::new("note", rw("sheet_note"))
        },
    ];
    group_form(app, id, rw("sheet_heading"), fields, |g, v| {
        set_key(g, "heading", json!(v.first().cloned().unwrap_or_default()));
        set_key(g, "note", json!(v.get(1).cloned().unwrap_or_default()));
    });
}

/// A household line's form: line `at` changed, or a new one (`None`).
fn line_form(app: &Rc<App>, id: String, at: Option<usize>) {
    let gs = groups(app);
    let now = gs
        .iter()
        .find(|g| s(g, "id") == Some(id.as_str()))
        .and_then(|g| at.and_then(|i| list(Some(g), "lines").get(i).copied().cloned()))
        .unwrap_or(Value::Null);
    let fields = line_fields(
        s(&now, "left").unwrap_or(""),
        s(&now, "right").unwrap_or(""),
        false,
    );
    let title = if at.is_some() {
        rw("sheet_line_change")
    } else {
        rw("sheet_line_add")
    };
    group_form(app, id, title, fields, move |g, v| {
        let mut lines = g
            .get("lines")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        match at.filter(|i| *i < lines.len()) {
            Some(i) => {
                if let Some(x) = lines.get_mut(i) {
                    *x = two(v);
                }
            }
            None => lines.push(two(v)),
        }
        set_key(g, "lines", Value::Array(lines));
    });
}

fn line_tapped(app: &Rc<App>, id: String, r: usize) {
    let gs = groups(app);
    let Some(g) = gs.iter().find(|g| s(g, "id") == Some(id.as_str())) else {
        return;
    };
    let Some(l) = list(Some(g), "lines").get(r).copied().cloned() else {
        return;
    };
    let title = s(&l, "left")
        .filter(|x| !x.is_empty())
        .or_else(|| s(&l, "right"))
        .unwrap_or("")
        .to_string();
    let id2 = id.clone();
    let change_it: dialog::Then = Box::new(move |app: &Rc<App>| line_form(app, id2, Some(r)));
    let off: dialog::Then = Box::new(move |app: &Rc<App>| {
        put_groups(
            app,
            |gs| {
                if let Some(g) = gs.iter_mut().find(|g| s(g, "id") == Some(id.as_str())) {
                    if let Some(lines) = g.get_mut("lines").and_then(Value::as_array_mut) {
                        if r < lines.len() {
                            lines.remove(r);
                        }
                    }
                }
            },
            |_| {},
        );
    });
    dialog::choose(
        app,
        title,
        String::new(),
        vec![
            (rw("sheet_line_change"), String::new(), false, change_it),
            (rw("sheet_line_off"), String::new(), true, off),
        ],
    );
}

fn group_remove(app: &Rc<App>, id: String) {
    dialog::ask(
        app,
        rw("sheet_group_off"),
        rw("sheet_group_off_sure"),
        rw("sheet_group_off"),
        true,
        move |app| {
            put_groups(
                app,
                |gs| gs.retain(|g| s(g, "id") != Some(id.as_str())),
                super::super::finish_page,
            );
        },
        |_| {},
    );
}

fn redraw(app: &Rc<App>) {
    draw(app);
}

fn settings(app: &Rc<App>, body: Value) {
    change(
        app,
        "PUT",
        SETTINGS_PATH.into(),
        Some(body),
        &[WEB_PATH, MINE_PATH],
        |_, _| {},
    );
}

/// Print or save as PDF: the sheet as Core prints it, to Android's print screen (which has Save as PDF too); a phone
/// with no print service saves the PDF instead.
fn print(app: &Rc<App>) {
    let Some((v, _)) = sheet(app) else { return };
    let doc = printed(app, &v);
    let pdf = match doc.pdf() {
        Ok(p) => p,
        Err(e) => {
            dialog::problem(app, &rw("sheet_print"), &format!("{e:?}"));
            return;
        }
    };
    if app.sys.print(&doc.title(), &pdf).is_ok() {
        return;
    }
    say(app, &rw("sheet_no_print"));
    app.sys.save_file(
        &rw("sheet_pdf_name"),
        pdf,
        Box::new(|ok| {
            crate::later(move |app| {
                say(app, &rw(if ok { "sheet_saved" } else { "sheet_not_saved" }));
            })
        }),
    );
}

// ------------------------------------------------------------------ what's tapped

/// An action row of these was tapped (its id starts `rest_s_`) on `page`.
pub fn act(app: &Rc<App>, page: &str, id: &str, r: usize) {
    let gid = group_id(page);
    match (id, gid) {
        ("rest_s_print", _) => print(app),
        ("rest_s_mine", _) => mine_tapped(app, r),
        ("rest_s_mine_add", _) => mine_add(app),
        ("rest_s_group_add", _) => group_add(app),
        ("rest_s_copy", _) => {
            let link = get(app, WEB_PATH)
                .and_then(|w| s(&w, "link").map(str::to_string))
                .unwrap_or_default();
            if app.sys.copy(&link) {
                say(app, &rw("sheet_copied"));
            }
        }
        ("rest_s_new_link", _) => dialog::ask(
            app,
            rw("sheet_new_link"),
            rw("sheet_new_link_sure"),
            rw("sheet_new_link"),
            false,
            |app| settings(app, json!({ "newLink": true })),
            |_| {},
        ),
        ("rest_s_g_heading", Some(g)) => group_heading(app, g),
        ("rest_s_g_line", Some(g)) => line_tapped(app, g, r),
        ("rest_s_g_add", Some(g)) => line_form(app, g, None),
        ("rest_s_g_remove", Some(g)) => group_remove(app, g),
        _ => {}
    }
}

/// A switch of these was turned (its key starts `rest_s_`).
pub fn toggled(app: &Rc<App>, key: &str, on: bool) {
    match key {
        "rest_s_offline" => settings(app, json!({ "offline": on })),
        "rest_s_public" if on => dialog::ask(
            app,
            rw("sheet_public_sure_title"),
            rw("sheet_public_sure"),
            rw("sheet_public_yes"),
            false,
            |app| settings(app, json!({ "public": true })),
            redraw,
        ),
        "rest_s_public" => settings(app, json!({ "public": false })),
        _ => draw(app),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_used_is_there() {
        let src = include_str!("sheet.rs");
        for call in ["rw(\"", "rfill(\""] {
            for part in src.split(call).skip(1) {
                let name = part.split('"').next().unwrap_or_default();
                if name.is_empty() {
                    continue;
                }
                assert!(!rw(name).is_empty(), "no word for {name}");
            }
        }
        for (l, lh, r, rh) in [
            (
                "sheet_what",
                "sheet_what_hint",
                "sheet_detail",
                "sheet_detail_hint",
            ),
            (
                "sheet_left",
                "sheet_left_hint",
                "sheet_right",
                "sheet_right_hint",
            ),
        ] {
            for w in [l, lh, r, rh] {
                assert!(!rw(w).is_empty(), "no word for {w}");
            }
        }
    }

    #[test]
    fn the_sheet_is_core_s_printed_sheet() {
        let v = json!({
            "household": "The Rivers",
            "groups": [
                { "id": "call", "heading": "CALL FIRST", "note": "", "lines": [{ "left": "Alex", "right": "0491 570 006" }] },
                { "id": "allergies", "heading": "ALLERGIES", "note": "each person chose", "lines": [{ "left": "Leo: peanuts", "right": "EpiPen, kitchen drawer" }] },
            ],
        });
        let groups: Vec<SheetGroup> = list(Some(&v), "groups")
            .into_iter()
            .map(|g| SheetGroup {
                heading: s(g, "heading").unwrap_or("").to_string(),
                note: s(g, "note").unwrap_or("").to_string(),
                lines: list(Some(g), "lines")
                    .into_iter()
                    .map(|l| SheetLine {
                        left: s(l, "left").unwrap_or("").to_string(),
                        right: s(l, "right").unwrap_or("").to_string(),
                    })
                    .collect(),
            })
            .collect();
        let sheet = EmergencySheet {
            household: "The Rivers".into(),
            groups,
            foot: String::new(),
        };
        assert_eq!(sheet.title(), "The Rivers · emergency sheet");
        assert!(sheet
            .spoken()
            .contains("ALLERGIES (each person chose): Leo: peanuts, EpiPen, kitchen drawer"));
        assert!(sheet.pdf().is_ok_and(|p| p.starts_with(b"%PDF")));
        assert_eq!(heading_of(&v, "allergies"), "ALLERGIES");
        assert_eq!(lines_words(0), "Nothing yet");
        assert_eq!(lines_words(1), "1 line");
        assert_eq!(lines_words(3), "3 lines");
        assert!(owns(SHEET) && owns("sheetgroup:call") && !owns("sheets"));
    }
}
