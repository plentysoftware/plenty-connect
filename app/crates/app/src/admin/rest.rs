//! The rest of Plenty Connect (0.36.2, bundle 6), for admins: invite links that end (K13), guests with an end date
//! (K14), the old devices tidy-up (K25) and history on the server (K7); round 5's pieces are in `more`. Each shows
//! only when the server has it (hello's features), and uses the same routes as the web page.

pub mod more;
pub mod sheet;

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
/// A person's storage clean-up ("storage:per_…").
pub const STORAGE: &str = "storage:";
/// Move or merge a person's data ("merge:per_…").
pub const MERGE: &str = "merge:";
/// The admin's letter.
pub const LETTER: &str = "letter";

const INVITES_PATH: &str = "/api/v1/web/invite-links";
const GUESTS_PATH: &str = "/api/v1/web/guests";
const TIDY_PATH: &str = "/api/v1/web/device-tidy";
const HISTORY_PATH: &str = "/api/v1/web/history";
const LETTER_PATH: &str = "/api/v1/web/letter";
/// What has to be typed to replace everything in a merge (the server's word).
const REPLACE_WORD: &str = "REPLACE";
/// When both have the same thing, in the order the page offers them.
const DUPS: [(&str, &str); 4] = [
    ("both", "merge_both"),
    ("newest", "merge_newest"),
    ("target", "merge_target"),
    ("pick", "merge_pick"),
];
/// How often the admin's letter comes.
const EVERY: [(&str, &str); 3] = [
    ("week", "letter_week"),
    ("month", "letter_month"),
    ("quarter", "letter_quarter"),
];
/// The kinds of thing a new guest can be given here, as the approved New guest page shows them (the emergency sheet
/// is its own switch under them, 0.36.3): (collection, only this kind, the words under it).
const KINDS: [(&str, Option<&str>, &str); 3] = [
    ("calendars", None, "from_calendar"),
    ("todo", Some("list"), "from_todo"),
    ("wallet", None, "from_wallet"),
];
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
    ("invites_waiting_one", "1 invite link waiting"),
    ("invites_waiting_many", "%1$s invite links waiting"),
    ("invites_ends_hour", "Ends within the hour"),
    ("invites_ends_hours", "Ends in %1$s hours"),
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
    ("guest_not_shared", "Not shared"),
    ("guest_ticks", "What %1$s sees"),
    ("guest_ticks_none", "Nothing of yours or the household's to give yet. You can give more later, from each thing's share sheet."),
    ("guest_nothing_else", "Nothing else is shared. View only means no changes at all."),
    ("from_calendar", "Calendar"),
    ("from_todo", "List"),
    ("from_wallet", "From Wallet"),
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
    ("storage", "Storage clean-up"),
    ("room", "Room on the server"),
    ("storage_desc", "What takes the room, and what can go"),
    ("storage_used", "%1$s of %2$s used"),
    ("storage_used_free", "%1$s used"),
    ("storage_backups", "Old phone backups"),
    ("storage_backups_line", "%1$s phones not in use · %2$s"),
    ("storage_deleted", "Recently deleted"),
    ("storage_deleted_line", "%1$s · goes by itself in %2$s days"),
    ("storage_other", "Other"),
    ("storage_other_line", "Their things, files and parcels waiting · %1$s"),
    ("storage_nothing", "Nothing to tidy"),
    ("storage_tidy", "Tidy"),
    ("storage_empty", "Empty"),
    ("storage_tidy_title", "Delete the old phone backups?"),
    ("storage_tidy_sure", "The backups from phones %1$s no longer uses are deleted for good. Phones in use keep theirs."),
    ("storage_empty_title", "Empty Recently deleted?"),
    ("storage_empty_sure", "%1$s's deleted things go for good now, instead of in their 30 days. They can't be put back."),
    ("storage_freed", "%1$s freed."),
    ("storage_info", "Nothing goes without asking first."),
    ("merge", "Move or merge their data"),
    ("merge_desc", "Put one person's things, files and phones into another's"),
    ("merge_into", "Into"),
    ("merge_pick_person", "Pick someone"),
    ("merge_counts", "%1$s things · %2$s devices"),
    ("merge_from", "From"),
    ("merge_dups", "When both have the same thing"),
    ("merge_both", "Keep both"),
    ("merge_newest", "Keep the newest"),
    ("merge_target", "Keep %1$s's"),
    ("merge_pick", "Pick each one"),
    ("merge_dups_n", "%1$s things both have"),
    ("merge_keep_from", "Keep %1$s's"),
    ("merge_keep_both", "Keep both"),
    ("merge_replace", "Replace everything"),
    ("merge_replace_info", "Wipe %1$s clean first, then give them the merged data. Default: off"),
    ("merge_go", "Merge into %1$s"),
    ("merge_sure_title", "Merge %1$s into %2$s?"),
    ("merge_sure", "%1$s's things, files and phones move to %2$s, and %1$s goes to People's recycle bin. A snapshot of the server is kept for 30 days, and you can undo it for an hour."),
    ("merge_replace_title", "Replace everything in %1$s?"),
    ("merge_replace_sure", "%1$s's own %3$s things are wiped first, then %2$s's things and phones move in. Type REPLACE to go ahead. You can undo it for an hour, or put things back from Recently deleted for 30 days."),
    ("merge_type", "Type REPLACE"),
    ("merge_done", "Merged into %1$s."),
    ("merge_undo", "Undo the merge"),
    ("merge_undo_info", "Everything goes back as it was"),
    ("merge_undone", "The merge is undone."),
    ("merge_pick_first", "Pick who to merge into first."),
    ("letter", "Admin's letter"),
    ("letter_desc", "A summary for admins, in this app"),
    ("letter_on", "Admin's letter"),
    ("letter_on_info", "A summary for admins, in this app. Until you turn it on it never notifies anyone. Default: off"),
    ("letter_every", "How often"),
    ("letter_week", "Every week"),
    ("letter_month", "Every month"),
    ("letter_quarter", "Every 3 months"),
    ("letter_none", "The first letter comes once a whole period has passed."),
    ("letter_joined", "Joined: %1$s"),
    ("letter_joined_none", "Joined: nobody new"),
    ("letter_guest", "%1$s (guest, ends %2$s)"),
    ("letter_backups", "Backups: %1$s made, %2$s failed"),
    ("letter_updates", "Updates: %1$s · now %2$s"),
    ("letter_storage", "Storage: %1$s used · %2$s free"),
    ("letter_signins", "Web sign-ins: %1$s"),
    ("letter_held", "Deletes held for an answer: %1$s"),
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
    /// What's given: (collection, id, "view" or "edit").
    ticks: Vec<(String, String, String)>,
    invite_role: Option<String>,
    merge_into: Option<String>,
    merge_how: Option<String>,
    merge_replace: bool,
    /// For Pick each one: (collection, the first person's id, "from", "into" or "both").
    merge_picks: Vec<(String, String, String)>,
    merge_undo_until: Option<i64>,
    /// A new person being prepared with the new member pack (round 5).
    pack: more::Pack,
    /// The new guest is given the emergency sheet (0.36.3, K15; off unless ticked).
    sheet: bool,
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
    more::owns(page)
        || sheet::owns(page)
        || page == INVITES
        || page == GUESTS
        || page == NEW_GUEST
        || page == TIDY
        || page == LETTER
        || page.starts_with(GUEST)
        || page.starts_with(STORAGE)
        || page.starts_with(MERGE)
}

/// Builds one of these pages.
pub fn page(app: &App, id: &str) -> Page {
    if more::owns(id) {
        more::page(app, id)
    } else if sheet::owns(id) {
        sheet::page(app, id)
    } else if id == INVITES {
        invites(app)
    } else if id == NEW_GUEST {
        new_guest(app)
    } else if id == TIDY {
        tidy(app)
    } else if let Some(g) = id.strip_prefix(GUEST) {
        guest(app, g)
    } else if let Some(p) = id.strip_prefix(STORAGE) {
        storage(app, p)
    } else if let Some(p) = id.strip_prefix(MERGE) {
        merge(app, p)
    } else if id == LETTER {
        letter(app)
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
    rows.extend(more::people_rows(app));
    let until = app.admin.borrow().guest_draft.merge_undo_until;
    if until.is_some_and(|t| t > now()) {
        rows.push(action_with(
            rw("merge_undo"),
            "rest_merge_undo",
            Some(rw("merge_undo_info")),
            None,
            false,
        ));
    }
    rows
}

/// Undo for a merge just made, while it can be undone (the People tab's row, 0.36.7): its title and line.
pub fn merge_undo_row(app: &App) -> Option<(String, String)> {
    let until = app.admin.borrow().guest_draft.merge_undo_until;
    until
        .filter(|t| *t > now())
        .map(|_| (rw("merge_undo"), rw("merge_undo_info")))
}

/// Server settings' extra rows: the old devices tidy-up.
pub fn server_rows(app: &App) -> Vec<Row> {
    let mut rows = Vec::new();
    if has(app, "device-tidy") {
        rows.push(page_row(rw("tidy"), "tidy", TIDY.into(), None));
    }
    if has(app, "admin-letter") {
        rows.push(page_row(rw("letter"), "mail", LETTER.into(), None));
    }
    // the emergency sheet and Away from home are on the Server tab itself (0.36.4, A18)
    rows.extend(more::server_rows(app));
    rows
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

/// The People tab's line on invite links still waiting (the redesign's page 34, A9): "1 invite link waiting" and
/// "ends in 31 hours" (the soonest), or None when none is waiting (or the server has no invite links).
pub fn invites_waiting(app: &App) -> Option<(String, String)> {
    if !has(app, "invite-links") {
        return None;
    }
    let d = get(app, INVITES_PATH)?;
    let now = super::now();
    let waiting: Vec<i64> = list(Some(&d), "links")
        .into_iter()
        .filter(|l| s(l, "status") == Some("waiting"))
        .map(|l| int(l, "expires"))
        .collect();
    let soonest = *waiting.iter().min()?;
    let title = if waiting.len() == 1 {
        rw("invites_waiting_one")
    } else {
        rfill("invites_waiting_many", &[&waiting.len().to_string()])
    };
    let hours = ((soonest - now).max(0) + 3_599_999) / 3_600_000;
    let line = if hours <= 1 {
        rw("invites_ends_hour")
    } else {
        rfill("invites_ends_hours", &[&hours.to_string()])
    };
    Some((title, line))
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
            if let Some(link) = s(&out, "url") {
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
            if things.is_empty() && !flag(g, "sheet") {
                things.push(Row::Note {
                    text: rw("guest_nothing"),
                });
            }
            if has(app, "emergency-sheet") && !flag(g, "ended") {
                let (title, info) = sheet::guest_words();
                things.push(Row::Toggle {
                    title,
                    info: Some(info),
                    key: "rest_guest_sheet",
                    on: flag(g, "sheet"),
                    summary: None,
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

/// One thing a new guest can be given.
struct Candidate {
    c: &'static str,
    id: String,
    label: String,
    from: &'static str,
}

fn list_path(c: &str) -> String {
    format!("/api/v1/web/list/{c}")
}

/// What a new guest can be given: only the admin's own and the household's calendars, lists and Wallet cards (the
/// server checks again that the maker can change each one). `Err` with the list still loading.
fn candidates(app: &App) -> Result<Vec<Candidate>, String> {
    let me = app
        .home
        .borrow()
        .hello
        .as_ref()
        .and_then(|h| h.pointer("/you/person/id"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let mut out = Vec::new();
    for (c, kind, from) in KINDS {
        let path = list_path(c);
        let Some(d) = get(app, &path) else {
            return Err(path);
        };
        for x in list(Some(&d), "items") {
            let mine = flag(x, "household") || s(x, "ownerId") == me.as_deref();
            if !mine || kind.is_some_and(|k| s(x, "kind") != Some(k)) {
                continue;
            }
            let Some(id) = s(x, "id") else { continue };
            let label = s(x, "label").filter(|l| !l.is_empty()).unwrap_or("?");
            out.push(Candidate {
                c,
                id: id.to_string(),
                label: label.to_string(),
                from,
            });
        }
    }
    Ok(out)
}

fn days_name(days: i64) -> String {
    match days {
        1 => rw("guest_day"),
        365 => rw("guest_year"),
        n => rfill("guest_days", &[&n.to_string()]),
    }
}

fn new_guest(app: &App) -> Page {
    let (name, days, ticks) = {
        let a = app.admin.borrow();
        let g = &a.guest_draft;
        (g.name.clone(), g.days.unwrap_or(7), g.ticks.clone())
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
        ],
    }];
    match candidates(app) {
        Err(path) => sections.extend(waiting(app, &path)),
        Ok(c) => {
            let mut rows: Vec<Row> = c
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    let given = ticks
                        .iter()
                        .find(|(tc, tid, _)| tc == x.c && *tid == x.id)
                        .map_or("none", |(_, _, r)| r.as_str());
                    // each option says which thing it's for, as "<row>:<right>"
                    let pick = |r: &str| V::Text(format!("{i}:{r}"));
                    Row::Choice {
                        title: x.label.clone(),
                        info: Some(rw(x.from)),
                        key: "rest_tick",
                        options: vec![
                            (pick("none"), rw("guest_not_shared")),
                            (pick("view"), rw("guest_view")),
                            (pick("edit"), rw("guest_edit")),
                        ],
                        chosen: pick(given),
                    }
                })
                .collect();
            if rows.is_empty() {
                rows.push(Row::Note {
                    text: rw("guest_ticks_none"),
                });
            }
            if has(app, "emergency-sheet") {
                let (title, info) = sheet::guest_words();
                rows.push(Row::Toggle {
                    title,
                    info: Some(info),
                    key: "rest_guest_sheet_new",
                    on: app.admin.borrow().guest_draft.sheet,
                    summary: None,
                });
            }
            sections.push(Section {
                label: Some(rfill("guest_ticks", &[&them])),
                rows,
            });
            sections.push(note(rw("guest_nothing_else")));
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
    let (name, days, ticks, given_sheet) = {
        let a = app.admin.borrow();
        let g = &a.guest_draft;
        (
            g.name.clone(),
            g.days.unwrap_or(7),
            g.ticks.clone(),
            g.sheet,
        )
    };
    if name.is_empty() {
        dialog::problem(app, &rw("guest_new"), &rw("guest_make_no_name"));
        return;
    }
    let sees: Vec<Value> = ticks
        .iter()
        .map(|(c, id, right)| json!({ "c": c, "id": id, "right": right }))
        .collect();
    // a few minutes past the day, so a phone clock a little behind the server's still asks for a whole day
    let ends = now() + days * DAY + 5 * 60_000;
    let body = json!({ "name": name, "ends": ends, "sees": sees, "sheet": given_sheet });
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
    let mut rows = Vec::new();
    if has(app, "storage-tidy") {
        // Room on the server, "3.2 GB of 20 GB used" (the redesign's person page, A13): opens their Storage clean-up
        let room = get(app, &storage_path(person)).map(|d| {
            let (used, limit) = (int(&d, "used"), int(&d, "limit"));
            if limit > 0 {
                rfill("storage_used", &[&super::size(used), &super::size(limit)])
            } else {
                rfill("storage_used_free", &[&super::size(used)])
            }
        });
        rows.push(page_row(
            rw("room"),
            "data",
            format!("{STORAGE}{person}"),
            room,
        ));
    }
    if has(app, "merge-people") {
        rows.push(page_row(
            rw("merge"),
            "merge",
            format!("{MERGE}{person}"),
            None,
        ));
    }
    let tidy = has(app, "device-tidy")
        .then(|| get(app, &devices_path(person)))
        .flatten();
    let Some(d) = tidy else {
        return (!rows.is_empty()).then_some(Section { label: None, rows });
    };
    let undo = app
        .admin
        .borrow()
        .undo_until
        .filter(|t| *t > now())
        .is_some();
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
pub fn with_history(app: &App, sections: Vec<Section>) -> Vec<Section> {
    let mut sections = more::with_backups(app, sections);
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

// ------------------------------------------------------------------ the storage clean-up helper (K17)

fn storage_path(person: &str) -> String {
    format!("/api/v1/web/storage/people/{person}")
}

fn person_name(app: &App, id: &str) -> String {
    let o = get(app, OVERVIEW);
    list(o.as_ref(), "people")
        .into_iter()
        .find(|p| s(p, "id") == Some(id))
        .and_then(|p| s(p, "name"))
        .unwrap_or("?")
        .to_string()
}

fn storage(app: &App, person: &str) -> Page {
    let key = storage_path(person);
    let sections = match get(app, &key) {
        None => waiting(app, &key),
        Some(d) => {
            let used = int(&d, "used");
            let limit = int(&d, "limit");
            let top = if limit > 0 {
                rfill("storage_used", &[&super::size(used), &super::size(limit)])
            } else {
                rfill("storage_used_free", &[&super::size(used)])
            };
            let line = |k: &str| {
                list(Some(&d), "lines")
                    .into_iter()
                    .find(|l| s(l, "kind") == Some(k))
                    .cloned()
                    .unwrap_or(Value::Null)
            };
            let b = line("backups");
            let del = line("deleted");
            let other = line("other");
            let mut rows = Vec::new();
            let b_n = int(&b, "count");
            rows.push(action_with(
                rw("storage_backups"),
                if b_n > 0 { "rest_storage_backups" } else { "" },
                Some(rfill(
                    "storage_backups_line",
                    &[
                        &int(&b, "phones").to_string(),
                        &super::size(int(&b, "bytes")),
                    ],
                )),
                Some(if b_n > 0 {
                    rw("storage_tidy")
                } else {
                    rw("storage_nothing")
                }),
                false,
            ));
            let d_n = int(&del, "count");
            rows.push(action_with(
                rw("storage_deleted"),
                if d_n > 0 { "rest_storage_deleted" } else { "" },
                Some(rfill(
                    "storage_deleted_line",
                    &[
                        &super::size(int(&del, "bytes")),
                        &int(&del, "goesInDays").to_string(),
                    ],
                )),
                Some(if d_n > 0 {
                    rw("storage_empty")
                } else {
                    rw("storage_nothing")
                }),
                false,
            ));
            rows.push(value_row(
                rw("storage_other"),
                rfill("storage_other_line", &[&super::size(int(&other, "bytes"))]),
            ));
            vec![
                Section {
                    label: Some(top),
                    rows,
                },
                note(rw("storage_info")),
            ]
        }
    };
    Page {
        id: format!("{STORAGE}{person}"),
        title: rw("storage"),
        description: rw("storage_desc"),
        sections,
    }
}

fn storage_tidy(app: &Rc<App>, person: String, kind: &'static str) {
    let name = person_name(app, &person);
    let (title, body, yes) = if kind == "backups" {
        (
            rw("storage_tidy_title"),
            rfill("storage_tidy_sure", &[&name]),
            rw("storage_tidy"),
        )
    } else {
        (
            rw("storage_empty_title"),
            rfill("storage_empty_sure", &[&name]),
            rw("storage_empty"),
        )
    };
    dialog::ask(
        app,
        title,
        body,
        yes,
        true,
        move |app| {
            let key = storage_path(&person);
            change(
                app,
                "POST",
                format!("{key}/tidy"),
                Some(json!({ "kind": kind })),
                &[key.as_str()],
                |app, out| {
                    say(
                        app,
                        &rfill("storage_freed", &[&super::size(int(&out, "freed"))]),
                    )
                },
            )
        },
        |_| {},
    );
}

// ------------------------------------------------------------------ move or merge (K22)

fn merge_path(from: &str, into: &str) -> String {
    format!("/api/v1/web/people/{from}/merge?into={into}")
}

fn merge(app: &App, from: &str) -> Page {
    let (into, how, replace, picks) = {
        let a = app.admin.borrow();
        let g = &a.guest_draft;
        let how = g.merge_how.clone().unwrap_or_else(|| "both".into());
        (
            g.merge_into.clone(),
            how,
            g.merge_replace,
            g.merge_picks.clone(),
        )
    };
    let from_name = person_name(app, from);
    let o = get(app, OVERVIEW);
    let others: Vec<(String, String)> = list(o.as_ref(), "people")
        .into_iter()
        .filter_map(|p| {
            let id = s(p, "id")?;
            (id != from).then(|| (id.to_string(), s(p, "name").unwrap_or("?").to_string()))
        })
        .collect();
    let into = into.filter(|i| others.iter().any(|(id, _)| id == i));
    let into_name = into
        .as_ref()
        .map(|i| person_name(app, i))
        .unwrap_or_default();
    let mut options = vec![(V::Text(String::new()), rw("merge_pick_person"))];
    options.extend(
        others
            .iter()
            .map(|(id, n)| (V::Text(id.clone()), n.clone())),
    );
    let mut sections = vec![Section {
        label: None,
        rows: vec![
            value_row(rw("merge_from"), from_name.clone()),
            Row::Choice {
                title: rw("merge_into"),
                info: None,
                key: "rest_merge_into",
                options,
                chosen: V::Text(into.clone().unwrap_or_default()),
            },
        ],
    }];
    if let Some(into) = &into {
        let key = merge_path(from, into);
        match get(app, &key) {
            None => sections.extend(waiting(app, &key)),
            Some(d) => {
                let counts = |k: &str| {
                    let x = d.get(k).cloned().unwrap_or(Value::Null);
                    rfill(
                        "merge_counts",
                        &[
                            &int(&x, "things").to_string(),
                            &int(&x, "devices").to_string(),
                        ],
                    )
                };
                sections.push(Section {
                    label: None,
                    rows: vec![
                        value_row(from_name.clone(), counts("from")),
                        value_row(into_name.clone(), counts("into")),
                    ],
                });
                let dups = list(Some(&d), "duplicates");
                let mut rows = vec![Row::Choice {
                    title: rw("merge_dups"),
                    info: Some(rfill("merge_dups_n", &[&dups.len().to_string()])),
                    key: "rest_merge_how",
                    options: DUPS
                        .iter()
                        .map(|(k, w)| (V::Text((*k).into()), rfill(w, &[&into_name])))
                        .collect(),
                    chosen: V::Text(how.clone()),
                }];
                if how == "pick" {
                    for (i, x) in dups.iter().enumerate() {
                        let c = s(x, "c").unwrap_or("");
                        let fid = s(x, "from").unwrap_or("");
                        let kept = picks
                            .iter()
                            .find(|(pc, pid, _)| pc == c && pid == fid)
                            .map_or("both", |(_, _, k)| k.as_str());
                        let pick = |k: &str| V::Text(format!("{i}:{k}"));
                        rows.push(Row::Choice {
                            title: s(x, "name").unwrap_or("?").to_string(),
                            info: None,
                            key: "rest_merge_dup",
                            options: vec![
                                (pick("both"), rw("merge_keep_both")),
                                (pick("from"), rfill("merge_keep_from", &[&from_name])),
                                (pick("into"), rfill("merge_keep_from", &[&into_name])),
                            ],
                            chosen: pick(kept),
                        });
                    }
                }
                rows.push(Row::Toggle {
                    title: rw("merge_replace"),
                    info: Some(rfill("merge_replace_info", &[&into_name])),
                    key: "rest_merge_replace",
                    on: replace,
                    summary: None,
                });
                sections.push(Section { label: None, rows });
                sections.push(Section {
                    label: None,
                    rows: vec![action_with(
                        rfill("merge_go", &[&into_name]),
                        "rest_merge_go",
                        None,
                        None,
                        replace,
                    )],
                });
            }
        }
    }
    Page {
        id: format!("{MERGE}{from}"),
        title: rw("merge"),
        description: rw("merge_desc"),
        sections,
    }
}

fn merge_go(app: &Rc<App>, from: String) {
    let (into, how, replace, picks) = {
        let a = app.admin.borrow();
        let g = &a.guest_draft;
        let how = g.merge_how.clone().unwrap_or_else(|| "both".into());
        (
            g.merge_into.clone(),
            how,
            g.merge_replace,
            g.merge_picks.clone(),
        )
    };
    let Some(into) = into.filter(|i| !i.is_empty()) else {
        dialog::problem(app, &rw("merge"), &rw("merge_pick_first"));
        return;
    };
    let from_name = person_name(app, &from);
    let into_name = person_name(app, &into);
    let preview = get(app, &merge_path(&from, &into)).unwrap_or(Value::Null);
    let theirs = preview
        .get("into")
        .map_or(0, |x| int(x, "things"))
        .to_string();
    // Pick each one: every thing both have is sent, Keep both where nothing was picked (as the page shows it)
    let picks: Vec<Value> = list(Some(&preview), "duplicates")
        .into_iter()
        .filter_map(|x| {
            let c = s(x, "c")?;
            let id = s(x, "from")?;
            let keep = picks
                .iter()
                .find(|(pc, pid, _)| pc == c && pid == id)
                .map_or("both", |(_, _, k)| k.as_str());
            Some(json!({ "c": c, "from": id, "keep": keep }))
        })
        .collect();
    let body = json!({ "into": into, "duplicates": how, "picks": picks, "replace": replace });
    let path = format!("/api/v1/web/people/{from}/merge");
    let done = move |app: &Rc<App>, out: Value| {
        {
            let mut a = app.admin.borrow_mut();
            a.guest_draft.merge_undo_until = out.get("undoUntil").and_then(Value::as_i64);
            a.guest_draft.merge_into = None;
            a.guest_draft.merge_picks.clear();
            a.guest_draft.merge_replace = false;
        }
        super::finish_page(app);
    };
    if replace {
        let fields = vec![Field {
            help: REPLACE_WORD.into(),
            ..Field::new("confirm", rw("merge_type"))
        }];
        let intro = rfill("merge_replace_sure", &[&into_name, &from_name, &theirs]);
        let say_done = rfill("merge_done", &[&into_name]);
        super::form(
            app,
            rfill("merge_replace_title", &[&into_name]),
            Some(intro),
            fields,
            rw("merge_replace"),
            super::call("POST", path, &[OVERVIEW]),
            move |v| {
                let mut b = body.clone();
                if let Some(o) = b.as_object_mut() {
                    o.insert(
                        "confirm".into(),
                        json!(v.first().cloned().unwrap_or_default()),
                    );
                }
                b
            },
            move |app, out| {
                done(app, out);
                super::say_undo(app, &say_done, "merge");
            },
        );
        return;
    }
    dialog::ask(
        app,
        rfill("merge_sure_title", &[&from_name, &into_name]),
        rfill("merge_sure", &[&from_name, &into_name]),
        rfill("merge_go", &[&into_name]),
        false,
        move |app| {
            let words = rfill("merge_done", &[&into_name]);
            change(
                app,
                "POST",
                path,
                Some(body),
                &[OVERVIEW],
                move |app, out| {
                    done(app, out);
                    super::say_undo(app, &words, "merge");
                },
            )
        },
        |_| {},
    );
}

/// The message's Undo (0.36.4, A10): "Merged into Leo. Undo".
pub fn message_undo(app: &Rc<App>, what: &str) {
    if what == "merge" {
        merge_undo(app);
    }
}

fn merge_undo(app: &Rc<App>) {
    change(
        app,
        "POST",
        "/api/v1/web/merge/undo".into(),
        Some(json!({})),
        &[OVERVIEW],
        |app, _| {
            app.admin.borrow_mut().guest_draft.merge_undo_until = None;
            say(app, &rw("merge_undone"));
        },
    );
}

/// A pick for one thing both have ("<row>:<keep>").
fn merge_dup(app: &App, from: &str, pick: &str) {
    let Some((row, keep)) = pick.split_once(':') else {
        return;
    };
    let into = app.admin.borrow().guest_draft.merge_into.clone();
    let Some(into) = into else { return };
    let d = get(app, &merge_path(from, &into)).unwrap_or(Value::Null);
    let dups = list(Some(&d), "duplicates");
    let Some(x) = row.parse::<usize>().ok().and_then(|i| dups.get(i)) else {
        return;
    };
    let c = s(x, "c").unwrap_or("").to_string();
    let fid = s(x, "from").unwrap_or("").to_string();
    let mut a = app.admin.borrow_mut();
    let picks = &mut a.guest_draft.merge_picks;
    picks.retain(|(pc, pid, _)| !(*pc == c && *pid == fid));
    picks.push((c, fid, keep.to_string()));
}

// ------------------------------------------------------------------ the admin's letter (K18)

fn letter_lines(app: &App, l: &Value) -> Vec<Row> {
    let joined: Vec<String> = list(Some(l), "joined")
        .into_iter()
        .map(|j| {
            let name = s(j, "name").unwrap_or("?");
            match j.get("guestEnds").and_then(Value::as_i64) {
                Some(e) => rfill("letter_guest", &[name, &date(app, e)]),
                None => name.to_string(),
            }
        })
        .collect();
    let b = l.get("backups").cloned().unwrap_or(Value::Null);
    let st = l.get("storage").cloned().unwrap_or(Value::Null);
    let mut lines = vec![
        if joined.is_empty() {
            rw("letter_joined_none")
        } else {
            rfill("letter_joined", &[&joined.join(", ")])
        },
        rfill(
            "letter_backups",
            &[&int(&b, "ok").to_string(), &int(&b, "failed").to_string()],
        ),
        rfill(
            "letter_updates",
            &[
                &int(l, "updates").to_string(),
                s(l, "version").unwrap_or("?"),
            ],
        ),
    ];
    if !st.is_null() {
        lines.push(rfill(
            "letter_storage",
            &[
                &super::size(int(&st, "used")),
                &super::size(int(&st, "free")),
            ],
        ));
    }
    lines.push(rfill("letter_signins", &[&int(l, "signIns").to_string()]));
    lines.push(rfill("letter_held", &[&int(l, "held").to_string()]));
    lines.into_iter().map(|text| Row::Note { text }).collect()
}

fn letter(app: &App) -> Page {
    let sections = match get(app, LETTER_PATH) {
        None => waiting(app, LETTER_PATH),
        Some(d) => {
            let on = flag(&d, "on");
            let every = s(&d, "every").unwrap_or("month").to_string();
            let mut out = vec![Section {
                label: None,
                rows: vec![
                    Row::Toggle {
                        title: rw("letter_on"),
                        info: Some(rw("letter_on_info")),
                        key: "rest_letter_on",
                        on,
                        summary: None,
                    },
                    Row::Choice {
                        title: rw("letter_every"),
                        info: None,
                        key: "rest_letter_every",
                        options: EVERY
                            .iter()
                            .map(|(k, w)| (V::Text((*k).into()), rw(w)))
                            .collect(),
                        chosen: V::Text(every),
                    },
                ],
            }];
            let letters = list(Some(&d), "letters");
            if on && letters.is_empty() {
                out.push(note(rw("letter_none")));
            }
            for l in letters {
                out.push(Section {
                    label: Some(s(l, "title").unwrap_or("").to_string()),
                    rows: letter_lines(app, l),
                });
            }
            out
        }
    };
    Page {
        id: LETTER.into(),
        title: rw("letter"),
        description: rw("letter_desc"),
        sections,
    }
}

fn letter_put(app: &Rc<App>, body: Value) {
    change(
        app,
        "PUT",
        LETTER_PATH.into(),
        Some(body),
        &[LETTER_PATH],
        |_, _| {},
    );
}

// ------------------------------------------------------------------ what's tapped

/// An action row of these was tapped (its id starts `rest_`).
pub fn act(app: &Rc<App>, page: &str, id: &str, r: usize) {
    if id.starts_with("rest_m_") {
        more::act(app, page, id, r);
        return;
    }
    if id.starts_with("rest_s_") {
        sheet::act(app, page, id, r);
        return;
    }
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
        "rest_storage_backups" | "rest_storage_deleted" => {
            if let Some(p) = page.strip_prefix(STORAGE) {
                let kind = if id == "rest_storage_backups" {
                    "backups"
                } else {
                    "deleted"
                };
                storage_tidy(app, p.to_string(), kind);
            }
        }
        "rest_merge_go" => {
            if let Some(p) = page.strip_prefix(MERGE) {
                merge_go(app, p.to_string());
            }
        }
        "rest_merge_undo" => merge_undo(app),
        _ => {}
    }
}

/// A switch of these was turned (its key starts `rest_`).
pub fn toggled(app: &Rc<App>, key: &str, on: bool) {
    if key.starts_with("rest_m_") {
        more::toggled(app, key, on);
        return;
    }
    if key.starts_with("rest_s_") {
        sheet::toggled(app, key, on);
        return;
    }
    match key {
        "rest_tidy_quiet" => tidy_put(app, json!({ "quietOff": on })),
        "rest_letter_on" => letter_put(app, json!({ "on": on })),
        // 0.36.3 (K15): the emergency sheet for a new guest, or a guest's own
        "rest_guest_sheet_new" => {
            app.admin.borrow_mut().guest_draft.sheet = on;
            draw(app);
        }
        "rest_guest_sheet" => {
            let top = app.admin.borrow().stack.top().cloned().unwrap_or_default();
            if let Some(g) = top.strip_prefix(GUEST) {
                change(
                    app,
                    "PUT",
                    format!("{GUESTS_PATH}/{g}/sheet"),
                    Some(json!({ "on": on })),
                    &[GUESTS_PATH],
                    |_, _| {},
                );
            }
        }
        "rest_merge_replace" => {
            app.admin.borrow_mut().guest_draft.merge_replace = on;
            draw(app);
        }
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

/// A thing's pick in New guest ("<row>:<right>"): Not shared takes it off, View only or Can change gives it.
fn pick_thing(app: &App, pick: &str) {
    let Some((row, right)) = pick.split_once(':') else {
        return;
    };
    let Ok(c) = candidates(app) else { return };
    let Some(x) = row.parse::<usize>().ok().and_then(|i| c.get(i)) else {
        return;
    };
    let mut a = app.admin.borrow_mut();
    let t = &mut a.guest_draft.ticks;
    t.retain(|(tc, tid, _)| !(tc == x.c && *tid == x.id));
    if right == "view" || right == "edit" {
        t.push((x.c.to_string(), x.id.clone(), right.to_string()));
    }
}

/// A choice of these; false when it isn't one.
pub fn chose(app: &Rc<App>, key: &str, v: &V) -> bool {
    if more::chose(app, key, v) {
        return true;
    }
    match (key, v) {
        ("rest_invite_role", V::Text(role)) => {
            app.admin.borrow_mut().guest_draft.invite_role = Some(role.clone());
            draw(app);
        }
        ("rest_guest_days", V::Int(d)) => {
            app.admin.borrow_mut().guest_draft.days = Some(*d);
            draw(app);
        }
        ("rest_tick", V::Text(pick)) => {
            pick_thing(app, pick);
            draw(app);
        }
        ("rest_tidy_days", V::Int(d)) => tidy_put(app, json!({ "quietDays": d })),
        ("rest_letter_every", V::Text(e)) => letter_put(app, json!({ "every": e })),
        ("rest_merge_into", V::Text(i)) => {
            {
                let mut a = app.admin.borrow_mut();
                a.guest_draft.merge_into = (!i.is_empty()).then(|| i.clone());
                a.guest_draft.merge_picks.clear();
            }
            draw(app);
        }
        ("rest_merge_how", V::Text(h)) => {
            app.admin.borrow_mut().guest_draft.merge_how = Some(h.clone());
            draw(app);
        }
        ("rest_merge_dup", V::Text(pick)) => {
            if let Some(from) = super::top(app).strip_prefix(MERGE) {
                merge_dup(app, from, pick);
            }
            draw(app);
        }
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
        for (_, _, from) in KINDS {
            assert!(!rw(from).is_empty(), "no word for {from}");
        }
        for (_, w) in DUPS.iter().chain(EVERY.iter()) {
            assert!(!rw(w).is_empty(), "no word for {w}");
        }
    }
}
