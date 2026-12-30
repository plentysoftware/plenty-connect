//! The rest of Plenty Connect, round 5 (0.36.2, bundle 6): backups that prove themselves (K4, the weekly test
//! restore), the off-site copy (K3), away from home made easy (K6), the new family member pack (X18) and the
//! switching guide (X14, for everyone). Round 6: calendars and contacts for other apps (K2, CalDAV and CardDAV: off
//! until an admin turns it on; each person makes their own app passwords). Each shows only when the server has it
//! (hello's features), and uses the same routes as the web page.

use std::rc::Rc;

use plenty_ui::settings::{Page, Row, Section, Value as V};
use serde_json::{json, Value};

use super::super::{
    action_with, change, draw, flag, get, list, note, page_row, s, say, show_text_code, value_row,
    waiting, OVERVIEW,
};
use super::{candidates, date, has, int, rw as rest_word};
use crate::dialog::{self, Field};
use crate::App;

/// Away from home.
pub const AWAY: &str = "away";
/// The new family member pack.
pub const PACK: &str = "memberpack";
/// The switching guide.
pub const SWITCHING: &str = "switching";
/// One of its steps ("switching:contacts").
pub const SWITCH_STEP: &str = "switching:";

const TEST_PATH: &str = "/api/v1/web/test-restore";
const OFFSITE_PATH: &str = "/api/v1/web/offsite";
const AWAY_PATH: &str = "/api/v1/web/away";
const AWAY_CHECK: &str = "/api/v1/away/check";
const PACK_PATH: &str = "/api/v1/web/member-pack";
const SWITCH_PATH: &str = "/api/v1/switching";
const DAV_WEB: &str = "/api/v1/web/dav";
const DAV_MINE: &str = "/api/v1/mine/dav";
const DAV_PASSWORDS: &str = "/api/v1/mine/dav/passwords";

/// Calendars and contacts in other apps (CalDAV and CardDAV).
pub const DAV: &str = "dav";

/// The off-site copies to choose from (the server's `kinds`; a friend's Plenty Connect comes later).
const OFFSITE: [(&str, &str); 2] = [("none", "off_none"), ("usb", "off_usb")];
/// What the pack can share: calendars and lists.
const PACK_KINDS: [&str; 2] = ["calendars", "todo"];
/// The switching guide's steps (the server's `steps`): (id, its title, where from, how many numbered lines).
const STEPS: [(&str, &str, &str, usize); 5] = [
    ("contacts", "sw_contacts", "sw_contacts_from", 3),
    ("calendar", "sw_calendar", "sw_calendar_from", 3),
    ("texts", "sw_texts", "sw_texts_from", 2),
    ("photos", "sw_photos", "sw_photos_from", 3),
    ("notes", "sw_notes", "sw_notes_from", 2),
];

/// This part's own words.
const WORDS: &[(&str, &str)] = &[
    ("dav", "Calendars and contacts in other apps"),
    ("dav_desc", "Use your Plenty calendars and contacts in Thunderbird, GNOME, KDE, an iPhone or DAVx⁵. Each app signs in with its own app password; it sees and changes exactly what your phones do."),
    ("dav_row_info", "CalDAV and CardDAV, with an app password for each app"),
    ("dav_on", "Calendars and contacts in other apps"),
    ("dav_on_info", "Lets each person use their calendars and contacts in other apps (CalDAV and CardDAV), with app passwords they make themselves. Turning it off stops every one at once. Default: off"),
    ("dav_off", "This is off on your server. Ask an admin to turn on Calendars and contacts in other apps in Server settings."),
    ("dav_address", "Server address"),
    ("dav_no_address", "Set the server's address first"),
    ("dav_user", "User name"),
    ("dav_passwords", "App passwords"),
    ("dav_none", "No app passwords yet."),
    ("dav_made", "Made %1$s · last used %2$s"),
    ("dav_never", "never"),
    ("dav_make", "Make an app password"),
    ("dav_make_info", "One for each app, so you can stop one without the others"),
    ("dav_label", "Which app is it for?"),
    ("dav_label_hint", "Like Thunderbird"),
    ("dav_shown", "App password for %1$s"),
    ("dav_steps", "In %1$s, add a CalDAV or CardDAV account: server %2$s, user name %3$s, and this password. It's shown only now; write it into the app, not anywhere else."),
    ("dav_remove", "Remove this app password?"),
    ("dav_remove_sure", "%1$s stops reaching your calendars and contacts at once."),
    ("dav_remove_yes", "Remove"),
    ("tr_label", "Test restore"),
    ("tr_on", "Weekly test restore"),
    ("tr_on_info", "Each Sunday the newest backup is opened in a closed-off copy and checked. Nothing on the server changes. Default: on"),
    ("tr_ok", "Last test restore: OK · %1$s"),
    ("tr_bad", "Last test restore didn't work · %1$s"),
    ("tr_never", "Not tested yet"),
    ("tr_now", "Test now"),
    ("tr_now_info", "Opens the newest backup now and checks every kind"),
    ("tr_count", "%1$s"),
    ("tr_done_ok", "The test restore worked: every kind opened."),
    ("off_label", "Off-site copy"),
    ("off_choice", "Off-site copy"),
    ("off_info", "Each night the backup is also copied somewhere outside the server's own disk. Default: none"),
    ("off_none", "None"),
    ("off_usb", "A USB drive on the server"),
    ("off_last_ok", "Copied to %1$s · %2$s"),
    ("off_last_bad", "The last copy didn't work: %1$s"),
    ("away", "Away from home"),
    ("away_desc", "Let phones reach the server when they're out"),
    ("away_pick", "Pick one; each has a test"),
    ("away_steps", "Steps"),
    ("step_done", "Done"),
    ("step_todo", "Not yet"),
    ("away_test", "Test from outside"),
    ("away_test_info", "Turn Wi-Fi off first, so this phone comes in from outside"),
    ("away_via_tailscale", "It works from outside: this phone reached the server through Tailscale."),
    ("away_via_cloudflare", "It works from outside: this phone reached the server through Cloudflare Tunnel."),
    ("away_via_away", "It works from outside: this phone reached the server at its away address."),
    ("away_via_home", "This phone reached the server from home. Turn Wi-Fi off and test again to try it from outside."),
    ("pack_row", "Add a person"),
    ("pack_row_info", "Prepare their phone with one QR code"),
    ("pack", "New person"),
    ("pack_desc", "Prepare their phone with one QR code"),
    ("pack_name", "Name"),
    ("pack_name_none", "Not given yet"),
    ("pack_name_hint", "Their name"),
    ("pack_role", "Role"),
    ("pack_role_info", "Each role says what that person can see, share and change. Adjust any line later on their page."),
    ("pack_phone", "Their phone"),
    ("pack_phone_of", "%1$s's phone"),
    ("pack_simple", "Simple mode on their phone"),
    ("pack_simple_info", "Bigger buttons, fewer choices. Default: off"),
    ("pack_share", "Share with them"),
    ("pack_share_none", "You have no calendars or lists of your own to share yet."),
    ("pack_household", "Anything shared with the household they see already."),
    ("pack_apps", "Apps to offer"),
    ("pack_offer", "Offered"),
    ("pack_no_offer", "Not offered"),
    ("pack_make", "Make the QR code"),
    ("pack_no_name", "Give them a name first."),
    ("pack_steps", "Scan it with %1$s's new phone's camera. It adds the Plenty store, offers the apps and joins them all as %1$s. It works once and ends in %2$s hours."),
    ("switching", "Switching from Google or Microsoft"),
    ("switching_desc", "Bring your things to Plenty"),
    ("switching_intro", "About 20 minutes. Your old account keeps working until you're ready."),
    ("switching_steps", "Steps"),
    ("switching_web", "Also on plentysoftware.org and each app's GitHub page."),
    ("switching_here", "On this phone"),
    ("sw_contacts", "Contacts"),
    ("sw_contacts_from", "Google Contacts or Outlook"),
    ("sw_contacts_1", "1. Open contacts.google.com (or People in Outlook), on a computer or this phone's browser."),
    ("sw_contacts_2", "2. Export › vCard: choose Contacts, then Export."),
    ("sw_contacts_3", "3. Bring it into Plenty Talk: Settings › Your data › Bring in from other apps, and pick the file. Talk only adds people who aren't already there, and says how many came in."),
    ("sw_calendar", "Calendar"),
    ("sw_calendar_from", "Google or Outlook calendar"),
    ("sw_calendar_1", "1. Open calendar.google.com › Settings › Import and export › Export (in Outlook: Save calendar)."),
    ("sw_calendar_2", "2. Unzip what downloads: one .ics file for each calendar."),
    ("sw_calendar_3", "3. Bring each into Plenty Calendar: Settings › Your data › Bring in from other apps."),
    ("sw_texts", "Texts and calls"),
    ("sw_texts_from", "From Google Messages"),
    ("sw_texts_1", "1. Make Plenty Talk this phone's texting and phone app: the texts and calls on this phone are there straight away."),
    ("sw_texts_2", "2. Talk keeps them with Plenty Connect from then on, so a new phone gets them back."),
    ("sw_photos", "Photos"),
    ("sw_photos_from", "Google Photos or OneDrive"),
    ("sw_photos_1", "1. Download them: takeout.google.com › Google Photos, or OneDrive › Download."),
    ("sw_photos_2", "2. Copy them into this phone's Pictures folder."),
    ("sw_photos_3", "3. They stay on your phone; only photos you send to family pass through Plenty Connect."),
    ("sw_notes", "Notes and to-dos"),
    ("sw_notes_from", "Keep, OneNote, To Do"),
    ("sw_notes_1", "1. Export them: takeout.google.com › Keep, or OneNote and To Do's own export."),
    ("sw_notes_2", "2. Bring them into Plenty Notes and Plenty To Do: Settings › Your data › Bring in from other apps."),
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

/// A new person being prepared.
#[derive(Default)]
pub struct Pack {
    name: String,
    role: Option<String>,
    simple: bool,
    /// What's shared: (collection, id, "view" or "edit").
    ticks: Vec<(String, String, String)>,
    /// The apps not offered (every app that's on is, unless taken off).
    not_offered: Vec<String>,
}

/// Whether a page is one of these.
pub fn owns(page: &str) -> bool {
    page == AWAY
        || page == PACK
        || page == SWITCHING
        || page == DAV
        || page.starts_with(SWITCH_STEP)
}

/// Builds one of these pages.
pub fn page(app: &App, id: &str) -> Page {
    if id == AWAY {
        away(app)
    } else if id == PACK {
        pack(app)
    } else if id == DAV {
        dav(app)
    } else if let Some(step) = id.strip_prefix(SWITCH_STEP) {
        switch_step(step)
    } else {
        switching(app)
    }
}

/// People's extra row: Add a person with the new member pack.
pub fn people_rows(app: &App) -> Vec<Row> {
    if !has(app, "member-pack") {
        return Vec::new();
    }
    vec![page_row(
        rw("pack_row"),
        "person",
        PACK.into(),
        Some(rw("pack_row_info")),
    )]
}

/// Server settings' extra rows: Away from home, and the switch for calendars and contacts in other apps.
pub fn server_rows(app: &App) -> Vec<Row> {
    let mut rows = Vec::new();
    if has(app, "away-guide") {
        rows.push(page_row(rw("away"), "globe", AWAY.into(), None));
    }
    if has(app, "dav") {
        if let Some(d) = get(app, DAV_WEB) {
            rows.push(Row::Toggle {
                title: rw("dav_on"),
                info: Some(rw("dav_on_info")),
                key: "rest_m_dav_on",
                on: flag(&d, "on"),
                summary: None,
            });
        }
    }
    rows
}

/// Settings › Plenty Connect's row for calendars and contacts in other apps, for everyone, when the server has it.
pub fn dav_row(app: &App) -> Option<Row> {
    has(app, "dav").then(|| Row::Action {
        title: rw("dav"),
        info: Some(rw("dav_row_info")),
        id: "dav_apps",
        value: None,
        danger: false,
        icon: Some("sync"),
    })
}

/// Settings › Plenty Connect's row for the switching guide, for everyone, when the server has it.
pub fn switching_row(app: &App) -> Option<Row> {
    has(app, "switching-guide").then(|| Row::Action {
        title: rw("switching"),
        info: Some(rw("switching_desc")),
        id: "switching",
        value: None,
        danger: false,
        icon: Some("guide"),
    })
}

// ------------------------------------------------------------------ Backups: the test restore (K4), off-site (K3)

/// Backups' Test restore and Off-site copy, when the server has them.
pub fn with_backups(app: &App, mut sections: Vec<Section>) -> Vec<Section> {
    if has(app, "test-restore") {
        if let Some(t) = get(app, TEST_PATH) {
            let last = t.get("last").filter(|l| !l.is_null());
            let summary = match last {
                None => rw("tr_never"),
                Some(l) if flag(l, "ok") => rfill("tr_ok", &[&date(app, int(l, "at"))]),
                Some(l) => rfill("tr_bad", &[s(l, "problem").unwrap_or("")]),
            };
            let mut rows = vec![
                Row::Toggle {
                    title: rw("tr_on"),
                    info: Some(rw("tr_on_info")),
                    key: "rest_m_tr_on",
                    on: flag(&t, "on"),
                    summary: Some(summary),
                },
                action_with(
                    rw("tr_now"),
                    "rest_m_tr_now",
                    Some(rw("tr_now_info")),
                    None,
                    false,
                ),
            ];
            if let Some(l) = last.filter(|l| flag(l, "ok")) {
                for k in list(Some(l), "kinds") {
                    let name = s(k, "name").unwrap_or("?").to_string();
                    rows.push(value_row(
                        name,
                        rfill("tr_count", &[&int(k, "count").to_string()]),
                    ));
                }
            }
            sections.push(Section {
                label: Some(rw("tr_label")),
                rows,
            });
        }
    }
    if has(app, "offsite") {
        if let Some(o) = get(app, OFFSITE_PATH) {
            let kind = s(&o, "kind").unwrap_or("none").to_string();
            let mut rows = vec![Row::Choice {
                title: rw("off_choice"),
                info: Some(rw("off_info")),
                key: "rest_m_offsite",
                options: OFFSITE
                    .iter()
                    .map(|(k, w)| (V::Text((*k).into()), rw(w)))
                    .collect(),
                chosen: V::Text(kind.clone()),
            }];
            let last = o.get("last").filter(|l| !l.is_null() && kind == "usb");
            if let Some(l) = last.filter(|l| l.get("ok").is_some_and(|v| !v.is_null())) {
                let text = if flag(l, "ok") {
                    rfill(
                        "off_last_ok",
                        &[s(l, "dir").unwrap_or(""), &date(app, int(l, "last"))],
                    )
                } else {
                    rfill("off_last_bad", &[s(l, "message").unwrap_or("")])
                };
                rows.push(Row::Note { text });
            }
            sections.push(Section {
                label: Some(rw("off_label")),
                rows,
            });
        }
    }
    sections
}

fn test_now(app: &Rc<App>) {
    change(
        app,
        "POST",
        format!("{TEST_PATH}/now"),
        Some(json!({})),
        &[TEST_PATH],
        |app, out| {
            if flag(&out, "ok") {
                say(app, &rw("tr_done_ok"));
            } else {
                say(app, s(&out, "problem").unwrap_or(""));
            }
        },
    );
}

// ------------------------------------------------------------------ away from home (K6)

/// The way picked, and its steps.
fn picked(d: &Value) -> Option<&Value> {
    let m = s(d, "method")?;
    list(Some(d), "methods")
        .into_iter()
        .find(|x| s(x, "id") == Some(m))
}

fn away(app: &App) -> Page {
    let sections = match get(app, AWAY_PATH) {
        None => waiting(app, AWAY_PATH),
        Some(d) => {
            let chosen = s(&d, "method").unwrap_or("").to_string();
            let mut out = vec![Section {
                label: None,
                rows: vec![Row::Choice {
                    title: rw("away"),
                    info: Some(rw("away_pick")),
                    key: "rest_m_away_method",
                    options: list(Some(&d), "methods")
                        .into_iter()
                        .map(|m| {
                            let id = s(m, "id").unwrap_or("").to_string();
                            let name = s(m, "name").unwrap_or("").to_string();
                            (V::Text(id), name)
                        })
                        .collect(),
                    chosen: V::Text(chosen),
                }],
            }];
            if let Some(m) = picked(&d) {
                out.push(note(s(m, "what").unwrap_or("").to_string()));
                let rows: Vec<Row> = list(Some(m), "steps")
                    .into_iter()
                    .map(|st| {
                        let words = s(st, "words").unwrap_or("").to_string();
                        let done = if flag(st, "done") {
                            rw("step_done")
                        } else {
                            rw("step_todo")
                        };
                        let value = s(st, "line").map_or(done, str::to_string);
                        if flag(st, "byItself") {
                            value_row(words, value)
                        } else {
                            action_with(words, "rest_m_away_step", None, Some(value), false)
                        }
                    })
                    .collect();
                out.push(Section {
                    label: Some(rw("away_steps")),
                    rows,
                });
            }
            out.push(Section {
                label: None,
                rows: vec![action_with(
                    rw("away_test"),
                    "rest_m_away_test",
                    Some(rw("away_test_info")),
                    None,
                    false,
                )],
            });
            out
        }
    };
    Page {
        id: AWAY.into(),
        title: rw("away"),
        description: rw("away_desc"),
        sections,
    }
}

fn away_put(app: &Rc<App>, body: Value) {
    change(
        app,
        "PUT",
        AWAY_PATH.into(),
        Some(body),
        &[AWAY_PATH],
        |_, _| {},
    );
}

/// A step was tapped: ticks it, or unticks it.
fn away_step(app: &Rc<App>, r: usize) {
    let d = get(app, AWAY_PATH).unwrap_or(Value::Null);
    let Some(st) = picked(&d).and_then(|m| list(Some(m), "steps").get(r).copied().cloned()) else {
        return;
    };
    if flag(&st, "byItself") {
        return;
    }
    let Some(id) = s(&st, "id") else { return };
    away_put(app, json!({ "step": id, "done": !flag(&st, "done") }));
}

fn away_test(app: &Rc<App>) {
    change(
        app,
        "GET",
        AWAY_CHECK.into(),
        None,
        &[AWAY_PATH],
        |app, out| {
            let via = s(&out, "via").unwrap_or("home");
            say(app, &rw(&format!("away_via_{via}")));
        },
    );
}

// ------------------------------------------------------------------ the new family member pack (X18)

/// The admin's own calendars and lists to share (or the path still loading).
fn pack_things(app: &App) -> Result<Vec<super::Candidate>, String> {
    let c = candidates(app)?;
    Ok(c.into_iter()
        .filter(|x| PACK_KINDS.contains(&x.c))
        .collect())
}

fn pack(app: &App) -> Page {
    let (name, role, simple, ticks, not_offered) = {
        let a = app.admin.borrow();
        let p = &a.guest_draft.pack;
        (
            p.name.clone(),
            p.role.clone().unwrap_or_else(|| "adult".into()),
            p.simple,
            p.ticks.clone(),
            p.not_offered.clone(),
        )
    };
    let sections = match get(app, PACK_PATH) {
        None => waiting(app, PACK_PATH),
        Some(d) => {
            let them = if name.is_empty() {
                rw("pack_name_hint")
            } else {
                name.clone()
            };
            let roles = list(Some(&d), "roles");
            let line = roles
                .iter()
                .find(|r| s(r, "key") == Some(role.as_str()))
                .and_then(|r| s(r, "line"))
                .unwrap_or("")
                .to_string();
            let mut out = vec![
                Section {
                    label: None,
                    rows: vec![
                        action_with(
                            rw("pack_name"),
                            "rest_m_pack_name",
                            None,
                            Some(if name.is_empty() {
                                rw("pack_name_none")
                            } else {
                                name.clone()
                            }),
                            false,
                        ),
                        Row::Choice {
                            title: rw("pack_role"),
                            info: Some(rw("pack_role_info")),
                            key: "rest_m_pack_role",
                            options: roles
                                .iter()
                                .map(|r| {
                                    let k = s(r, "key").unwrap_or("").to_string();
                                    (V::Text(k), s(r, "name").unwrap_or("").to_string())
                                })
                                .collect(),
                            chosen: V::Text(role.clone()),
                        },
                        Row::Note { text: line },
                    ],
                },
                Section {
                    label: Some(rfill("pack_phone_of", &[&them])),
                    rows: vec![Row::Toggle {
                        title: rw("pack_simple"),
                        info: Some(rw("pack_simple_info")),
                        key: "rest_m_pack_simple",
                        on: simple,
                        summary: None,
                    }],
                },
            ];
            match pack_things(app) {
                Err(path) => out.extend(waiting(app, &path)),
                Ok(c) => {
                    let mut rows: Vec<Row> = c
                        .iter()
                        .enumerate()
                        .map(|(i, x)| {
                            let given = ticks
                                .iter()
                                .find(|(tc, tid, _)| tc == x.c && *tid == x.id)
                                .map_or("none", |(_, _, r)| r.as_str());
                            let pick = |r: &str| V::Text(format!("{i}:{r}"));
                            Row::Choice {
                                title: x.label.clone(),
                                info: Some(rest_word(x.from)),
                                key: "rest_m_pack_tick",
                                options: vec![
                                    (pick("none"), rest_word("guest_not_shared")),
                                    (pick("view"), rest_word("guest_view")),
                                    (pick("edit"), rest_word("guest_edit")),
                                ],
                                chosen: pick(given),
                            }
                        })
                        .collect();
                    if rows.is_empty() {
                        rows.push(Row::Note {
                            text: rw("pack_share_none"),
                        });
                    }
                    rows.push(Row::Note {
                        text: rw("pack_household"),
                    });
                    out.push(Section {
                        label: Some(rw("pack_share")),
                        rows,
                    });
                }
            }
            let apps: Vec<Row> = list(Some(&d), "apps")
                .into_iter()
                .map(|a| {
                    let key = s(a, "key").unwrap_or("");
                    let on = !not_offered.iter().any(|k| k == key);
                    let value = if on {
                        rw("pack_offer")
                    } else {
                        rw("pack_no_offer")
                    };
                    let name = s(a, "name").unwrap_or("").to_string();
                    action_with(name, "rest_m_pack_app", None, Some(value), false)
                })
                .collect();
            if !apps.is_empty() {
                out.push(Section {
                    label: Some(rw("pack_apps")),
                    rows: apps,
                });
            }
            out.push(Section {
                label: None,
                rows: vec![action_with(
                    rw("pack_make"),
                    "rest_m_pack_make",
                    None,
                    None,
                    false,
                )],
            });
            out
        }
    };
    Page {
        id: PACK.into(),
        title: rw("pack"),
        description: rw("pack_desc"),
        sections,
    }
}

fn pack_name(app: &Rc<App>) {
    let initial = app.admin.borrow().guest_draft.pack.name.clone();
    let fields = vec![Field {
        initial,
        ..Field::new("name", rw("pack_name_hint"))
    }];
    dialog::form(
        app,
        rw("pack_name"),
        None,
        fields,
        crate::words::w("ok").into(),
        Vec::new(),
        |app, v| {
            app.admin.borrow_mut().guest_draft.pack.name = v.first().cloned().unwrap_or_default();
            dialog::form_done(app, None);
            draw(app);
        },
    );
}

/// An app's row was tapped: offered, or not.
fn pack_app(app: &App, r: usize) {
    let d = get(app, PACK_PATH).unwrap_or(Value::Null);
    let Some(key) = list(Some(&d), "apps")
        .get(r)
        .and_then(|a| s(a, "key"))
        .map(str::to_string)
    else {
        return;
    };
    let mut a = app.admin.borrow_mut();
    let off = &mut a.guest_draft.pack.not_offered;
    if off.contains(&key) {
        off.retain(|k| *k != key);
    } else {
        off.push(key);
    }
}

/// A thing's pick ("<row>:<right>").
fn pack_tick(app: &App, pick: &str) {
    let Some((row, right)) = pick.split_once(':') else {
        return;
    };
    let Ok(c) = pack_things(app) else { return };
    let Some(x) = row.parse::<usize>().ok().and_then(|i| c.get(i)) else {
        return;
    };
    let mut a = app.admin.borrow_mut();
    let t = &mut a.guest_draft.pack.ticks;
    t.retain(|(tc, tid, _)| !(tc == x.c && *tid == x.id));
    if right == "view" || right == "edit" {
        t.push((x.c.to_string(), x.id.clone(), right.to_string()));
    }
}

fn pack_make(app: &Rc<App>) {
    let d = get(app, PACK_PATH).unwrap_or(Value::Null);
    let (name, role, simple, ticks, not_offered) = {
        let a = app.admin.borrow();
        let p = &a.guest_draft.pack;
        (
            p.name.clone(),
            p.role.clone().unwrap_or_else(|| "adult".into()),
            p.simple,
            p.ticks.clone(),
            p.not_offered.clone(),
        )
    };
    if name.is_empty() {
        dialog::problem(app, &rw("pack"), &rw("pack_no_name"));
        return;
    }
    let share: Vec<Value> = ticks
        .iter()
        .map(|(c, id, right)| json!({ "c": c, "id": id, "right": right }))
        .collect();
    let apps: Vec<&str> = list(Some(&d), "apps")
        .into_iter()
        .filter_map(|a| s(a, "key"))
        .filter(|k| !not_offered.iter().any(|x| x == k))
        .collect();
    let hours = int(&d, "hours").to_string();
    let body =
        json!({ "name": name, "role": role, "simple": simple, "share": share, "apps": apps });
    change(
        app,
        "POST",
        PACK_PATH.into(),
        Some(body),
        &[PACK_PATH, OVERVIEW],
        move |app, out| {
            let Some(url) = s(&out, "url").map(str::to_string) else {
                return;
            };
            app.admin.borrow_mut().guest_draft.pack = Pack::default();
            super::super::finish_page(app);
            let title = rfill("pack_phone_of", &[&name]);
            show_text_code(app, &title, &url, &rfill("pack_steps", &[&name, &hours]));
        },
    );
}

// ------------------------------------------------------------------ the switching guide (X14)

fn switching(app: &App) -> Page {
    let mut sections = vec![note(rw("switching_intro"))];
    match get(app, SWITCH_PATH) {
        None => sections.extend(waiting(app, SWITCH_PATH)),
        Some(d) => {
            let got = list(Some(&d), "steps");
            let rows: Vec<Row> = STEPS
                .iter()
                .map(|(id, title, from, _)| {
                    let step = got.iter().find(|x| s(x, "id") == Some(*id));
                    let value = match step.and_then(|x| x.get("done")).and_then(Value::as_bool) {
                        Some(true) => rw("step_done"),
                        Some(false) => rw("step_todo"),
                        None => rw("switching_here"),
                    };
                    action_with(
                        rw(title),
                        "rest_m_switch_step",
                        Some(rw(from)),
                        Some(value),
                        false,
                    )
                })
                .collect();
            sections.push(Section {
                label: Some(rw("switching_steps")),
                rows,
            });
        }
    }
    sections.push(note(rw("switching_web")));
    Page {
        id: SWITCHING.into(),
        title: rw("switching"),
        description: rw("switching_desc"),
        sections,
    }
}

fn switch_step(step: &str) -> Page {
    let found = STEPS.iter().find(|(id, _, _, _)| *id == step);
    let (title, from, lines) = found.map_or(("switching", "switching_desc", 0), |(_, t, f, n)| {
        (*t, *f, *n)
    });
    let rows: Vec<Row> = (1..=lines)
        .map(|i| Row::Note {
            text: rw(&format!("sw_{step}_{i}")),
        })
        .collect();
    Page {
        id: format!("{SWITCH_STEP}{step}"),
        title: rw(title),
        description: rw(from),
        sections: vec![Section { label: None, rows }],
    }
}

// ------------------------------------------------------------------ calendars and contacts in other apps (K2)

fn dav(app: &App) -> Page {
    let sections = match get(app, DAV_MINE) {
        None => waiting(app, DAV_MINE),
        Some(d) if !flag(&d, "on") => vec![note(rw("dav_off"))],
        Some(d) => {
            let address = s(&d, "address").map_or_else(|| rw("dav_no_address"), str::to_string);
            let user = s(&d, "user").unwrap_or("").to_string();
            let mut out = vec![Section {
                label: None,
                rows: vec![
                    action_with(
                        rw("dav_address"),
                        "rest_m_dav_copy_address",
                        None,
                        Some(address),
                        false,
                    ),
                    action_with(
                        rw("dav_user"),
                        "rest_m_dav_copy_user",
                        None,
                        Some(user),
                        false,
                    ),
                ],
            }];
            let mut rows: Vec<Row> = list(Some(&d), "passwords")
                .into_iter()
                .map(|p| {
                    let used = p
                        .get("used")
                        .and_then(Value::as_i64)
                        .map_or_else(|| rw("dav_never"), |u| date(app, u));
                    action_with(
                        s(p, "label").unwrap_or("?").to_string(),
                        "rest_m_dav_remove",
                        Some(rfill("dav_made", &[&date(app, int(p, "made")), &used])),
                        None,
                        true,
                    )
                })
                .collect();
            if rows.is_empty() {
                rows.push(Row::Note {
                    text: rw("dav_none"),
                });
            }
            rows.push(action_with(
                rw("dav_make"),
                "rest_m_dav_make",
                Some(rw("dav_make_info")),
                None,
                false,
            ));
            out.push(Section {
                label: Some(rw("dav_passwords")),
                rows,
            });
            out
        }
    };
    Page {
        id: DAV.into(),
        title: rw("dav"),
        description: rw("dav_desc"),
        sections,
    }
}

fn dav_copy(app: &Rc<App>, key: &str) {
    let d = get(app, DAV_MINE).unwrap_or(Value::Null);
    if let Some(v) = s(&d, key) {
        if app.sys.copy(v) {
            say(app, crate::words::w("cn_copied"));
        }
    }
}

fn dav_make(app: &Rc<App>) {
    let fields = vec![Field::new("label", rw("dav_label_hint"))];
    dialog::form(
        app,
        rw("dav_label"),
        None,
        fields,
        rw("dav_make"),
        Vec::new(),
        |app, v| {
            let label = v.first().cloned().unwrap_or_default();
            dialog::form_done(app, None);
            change(
                app,
                "POST",
                DAV_PASSWORDS.into(),
                Some(json!({ "label": label })),
                &[DAV_MINE],
                |app, out| {
                    let label = s(&out, "label").unwrap_or("").to_string();
                    let steps = rfill(
                        "dav_steps",
                        &[
                            &label,
                            s(&out, "address").unwrap_or(""),
                            s(&out, "user").unwrap_or(""),
                        ],
                    );
                    show_text_code(
                        app,
                        &rfill("dav_shown", &[&label]),
                        s(&out, "password").unwrap_or(""),
                        &steps,
                    );
                },
            );
        },
    );
}

fn dav_remove(app: &Rc<App>, r: usize) {
    let d = get(app, DAV_MINE).unwrap_or(Value::Null);
    let Some(p) = list(Some(&d), "passwords").get(r).copied().cloned() else {
        return;
    };
    let Some(id) = s(&p, "id").map(str::to_string) else {
        return;
    };
    let label = s(&p, "label").unwrap_or("").to_string();
    dialog::ask(
        app,
        rw("dav_remove"),
        rfill("dav_remove_sure", &[&label]),
        rw("dav_remove_yes"),
        true,
        move |app| {
            change(
                app,
                "DELETE",
                format!("{DAV_PASSWORDS}/{id}"),
                None,
                &[DAV_MINE],
                |_, _| {},
            );
        },
        |_| {},
    );
}

// ------------------------------------------------------------------ what's tapped

/// An action row of these was tapped (its id starts `rest_m_`).
pub fn act(app: &Rc<App>, id: &str, r: usize) {
    match id {
        "rest_m_tr_now" => test_now(app),
        "rest_m_away_step" => away_step(app, r),
        "rest_m_away_test" => away_test(app),
        "rest_m_pack_name" => pack_name(app),
        "rest_m_pack_app" => {
            pack_app(app, r);
            draw(app);
        }
        "rest_m_pack_make" => pack_make(app),
        "rest_m_dav_make" => dav_make(app),
        "rest_m_dav_remove" => dav_remove(app, r),
        "rest_m_dav_copy_address" => dav_copy(app, "address"),
        "rest_m_dav_copy_user" => dav_copy(app, "user"),
        "rest_m_switch_step" => {
            if let Some((sid, _, _, _)) = STEPS.get(r) {
                super::super::open(app, format!("{SWITCH_STEP}{sid}"));
            }
        }
        _ => {}
    }
}

/// A switch of these was turned (its key starts `rest_m_`).
pub fn toggled(app: &Rc<App>, key: &str, on: bool) {
    match key {
        "rest_m_tr_on" => change(
            app,
            "PUT",
            TEST_PATH.into(),
            Some(json!({ "on": on })),
            &[TEST_PATH],
            |_, _| {},
        ),
        "rest_m_dav_on" => change(
            app,
            "PUT",
            DAV_WEB.into(),
            Some(json!({ "on": on })),
            &[DAV_WEB, DAV_MINE],
            |_, _| {},
        ),
        "rest_m_pack_simple" => {
            app.admin.borrow_mut().guest_draft.pack.simple = on;
            draw(app);
        }
        _ => draw(app),
    }
}

/// A choice of these; false when it isn't one.
pub fn chose(app: &Rc<App>, key: &str, v: &V) -> bool {
    match (key, v) {
        ("rest_m_offsite", V::Text(k)) => change(
            app,
            "PUT",
            OFFSITE_PATH.into(),
            Some(json!({ "kind": k })),
            &[OFFSITE_PATH],
            |_, _| {},
        ),
        ("rest_m_away_method", V::Text(m)) => away_put(app, json!({ "method": m })),
        ("rest_m_pack_role", V::Text(r)) => {
            app.admin.borrow_mut().guest_draft.pack.role = Some(r.clone());
            draw(app);
        }
        ("rest_m_pack_tick", V::Text(pick)) => {
            pack_tick(app, pick);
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
        let src = include_str!("more.rs");
        for call in ["rw(\"", "rfill(\""] {
            for part in src.split(call).skip(1) {
                let name = part.split('"').next().unwrap_or_default();
                if name.is_empty() {
                    continue;
                }
                assert!(!rw(name).is_empty(), "no word for {name}");
            }
        }
        for (_, w) in OFFSITE {
            assert!(!rw(w).is_empty(), "no word for {w}");
        }
        for (id, title, from, lines) in STEPS {
            assert!(
                !rw(title).is_empty() && !rw(from).is_empty(),
                "no words for {id}"
            );
            for i in 1..=lines {
                assert!(
                    !rw(&format!("sw_{id}_{i}")).is_empty(),
                    "no line {i} for {id}"
                );
            }
            assert!(
                rw(&format!("sw_{id}_{}", lines + 1)).is_empty(),
                "{id} has more lines than it says"
            );
        }
        for via in ["tailscale", "cloudflare", "away", "home"] {
            assert!(
                !rw(&format!("away_via_{via}")).is_empty(),
                "no words for {via}"
            );
        }
        for w in ["guest_not_shared", "guest_view", "guest_edit"] {
            assert!(!rest_word(w).is_empty(), "no word for {w}");
        }
    }

    #[test]
    fn the_choices_and_steps_are_the_servers() {
        // the server's off-site kinds and the switching guide's steps, in its order
        assert_eq!(OFFSITE.map(|(k, _)| k), ["none", "usb"]);
        assert_eq!(
            STEPS.map(|(id, _, _, _)| id),
            ["contacts", "calendar", "texts", "photos", "notes"]
        );
        assert_eq!(PACK_KINDS, ["calendars", "todo"]);
    }
}
