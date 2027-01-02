//! The rest of Plenty Connect, round 5 (0.36.2, bundle 6): backups that prove themselves (K4, the weekly test
//! restore), the off-site copy (K3), away from home made easy (K6), the new family member pack (X18) and the
//! switching guide (X14, for everyone). Round 6: calendars and contacts for other apps (K2, CalDAV and CardDAV: off
//! until an admin turns it on; each person makes their own app passwords). 0.36.3: a copy to a friend's Plenty
//! Connect (K3: pairing with a code from each admin, the room each gives, and each friend's page). Each shows only
//! when the server has it (hello's features), and uses the same routes as the web page.

use std::rc::Rc;

use plenty_ui::settings::{Page, Row, Section, Value as V};
use serde_json::{json, Value};

use super::super::{
    action_with, call, change, draw, flag, form, get, list, note, page_row, s, say, show_text_code,
    size, value_row, waiting, OVERVIEW,
};
use super::{candidates, date, has, int, rw as rest_word};
use crate::dialog::{self, Field};
use crate::App;

/// Away from home.
pub const AWAY: &str = "away";
/// The new family member pack.
pub const PACK: &str = "memberpack";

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
/// A friend's Plenty Connect (K3): the friends.
pub const FRIENDS: &str = "friends";
/// One friend's page ("friend:frd_…").
pub const FRIEND: &str = "friend:";
const FRIENDS_PATH: &str = "/api/v1/web/friends";
/// The room each side gives, in GB (the server's `rooms`).
const ROOMS: [i64; 5] = [0, 10, 50, 100, 250];
/// The caps on sending, in Mbit/s (0: none; the server's `caps`).
const CAPS: [i64; 4] = [1, 5, 20, 0];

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
/// Each step's buttons (0.36.6, Core's GuideStepScreen): the Plenty app it goes into (its key and name: Open, or Get
/// when it isn't on the phone), and the web page its second button opens.
/// A step's Plenty app: its key and its name.
type StepApp = (&'static str, &'static str);
/// A step: its id, its Plenty app (if any) and its web page (if any).
type StepAction = (&'static str, Option<StepApp>, Option<&'static str>);
const STEP_ACTIONS: [StepAction; 5] = [
    (
        "contacts",
        Some(("talk", "Plenty Talk")),
        Some("https://contacts.google.com"),
    ),
    (
        "calendar",
        Some(("calendar", "Plenty Calendar")),
        Some("https://calendar.google.com"),
    ),
    ("texts", Some(("talk", "Plenty Talk")), None),
    ("photos", None, Some("https://takeout.google.com")),
    (
        "notes",
        Some(("notes", "Plenty Notes")),
        Some("https://takeout.google.com"),
    ),
];

/// This part's own words.
const WORDS: &[(&str, &str)] = &[
    ("fr_label", "A friend's Plenty Connect"),
    ("fr_row", "A friend's Plenty Connect"),
    ("fr_row_info", "Keep each other's backup, sealed so neither can read it"),
    ("fr_count", "Paired with %1$s"),
    ("fr_title", "A friend's Plenty Connect"),
    ("fr_desc", "You keep a friend's nightly backup and they keep yours, each sealed so the other's server can't read a thing in it. It works beside the USB drive."),
    ("fr_no_address", "Set this server's away address first (it starts with https://): Server settings › Away from home. Your friend's server reaches yours there."),
    ("fr_friends", "Friends"),
    ("fr_none", "Not paired with anyone yet."),
    ("fr_state_half", "Type your friend's code to finish"),
    ("fr_state_waiting", "Waiting for your friend to type your code"),
    ("fr_state_paired", "You give %1$s · they give %2$s"),
    ("fr_pair", "Pair with a friend"),
    ("fr_pair_info", "Makes a code for your friend to type on their server (30 minutes, once)"),
    ("fr_have_code", "I have a friend's code"),
    ("fr_have_code_info", "Type their server's address and the code they gave you"),
    ("fr_room_pick", "How much room do you give them?"),
    ("fr_room_pick_info", "Their copy can use up to this much of your server's disk. 0 means you keep nothing of theirs and only send yours."),
    ("fr_room_gb", "%1$s GB"),
    ("fr_room_none", "None (0)"),
    ("fr_code_title", "Your pairing code"),
    ("fr_code_steps", "On their server: Server settings › Backups › A friend's Plenty Connect › I have a friend's code. They type %1$s and this code. It works once, for 30 minutes."),
    ("fr_code_now", "Your pairing code"),
    ("fr_code_until", "Works until %1$s"),
    ("fr_address", "Their server's away address"),
    ("fr_address_hint", "https://…"),
    ("fr_code", "Their code"),
    ("fr_code_hint", "Like ABCD-EFGH-JKLM"),
    ("fr_join_go", "Pair"),
    ("fr_back_title", "Your code for %1$s"),
    ("fr_back_steps", "Read this code to %1$s. They type it on their server to finish pairing."),
    ("fr_confirm", "Their code"),
    ("fr_confirm_intro", "The code %1$s's server showed them after they typed yours."),
    ("fr_paired", "Paired with %1$s."),
    ("fr_waiting_words", "Read your code to %1$s. Once they've typed it, you're paired."),
    ("fr_how", "How it sends"),
    ("fr_cap", "Speed cap"),
    ("fr_cap_info", "So the copy never fills your internet. Default: 5 Mbit/s"),
    ("fr_cap_mbit", "%1$s Mbit/s"),
    ("fr_cap_none", "No cap"),
    ("fr_all_day", "Send at any hour"),
    ("fr_all_day_info", "Normally it sends from 3 to 7 am only. Default: off"),
    ("fr_state", "State"),
    ("fr_give", "Room you give them"),
    ("fr_gets", "Room they give you"),
    ("fr_theirs", "Their copy here"),
    ("fr_theirs_line", "%1$s · %2$s"),
    ("fr_nothing", "Nothing yet"),
    ("fr_mine", "Your copy there"),
    ("fr_mine_ok", "%1$s · %2$s"),
    ("fr_mine_problem", "Not sent: %1$s"),
    ("fr_check", "Last check"),
    ("fr_check_ok", "OK · %1$s"),
    ("fr_check_bad", "Pieces didn't open · %1$s"),
    ("fr_heard", "Last heard from"),
    ("fr_silent", "%1$s's server hasn't been heard from for %2$s days. Their copy is kept here in case they need it back."),
    ("fr_send", "Send a copy now"),
    ("fr_send_info", "Sends tonight's backup now, whatever the hour"),
    ("fr_sending", "It goes in the next minutes; this page shows when it's there."),
    ("fr_handback", "Hand back their copy"),
    ("fr_handback_info", "For when their server is lost: a code their new server types at set-up (24 hours, once)"),
    ("fr_handback_title", "Hand-back code for %1$s"),
    ("fr_handback_steps", "On their new server's set-up page: Bring back from a friend's copy. They type this server's away address, this code, their setup code and their own data key (from their key file or keys.json). Their copy comes back whole."),
    ("fr_keep", "Keep their copy"),
    ("fr_keep_info", "Asks again in a month"),
    ("fr_delete", "Delete their copy"),
    ("fr_delete_sure", "Delete %1$s's copy from this server? If their server is lost, this copy can't bring it back."),
    ("fr_delete_yes", "Delete their copy"),
    ("fr_unpair", "Unpair"),
    ("fr_unpair_sure", "Unpair from %1$s? Their copy here is deleted now, and yours on their server as soon as it hears."),
    ("fr_unpair_yes", "Unpair"),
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
    ("pack_for_title", "Welcome pack"),
    ("pack_for_desc", "One QR code sets up another phone for them"),
    ("pack_for", "For %1$s"),
    ("pack_for_line", "Their name and role stay as they are. Change their role on their page."),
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
    ("sw_contacts", "Contacts"),
    ("sw_contacts_from", "Google Contacts or Outlook"),
    ("sw_contacts_1", "Export your contacts"),
    ("sw_contacts_1_line", "Open contacts.google.com, or People in Outlook, on a computer or this phone's browser"),
    ("sw_contacts_2", "Choose Export, then vCard"),
    ("sw_contacts_2_line", "Pick Contacts, then Export"),
    ("sw_contacts_3", "Bring the file into Plenty Talk"),
    ("sw_contacts_3_line", "Settings › Your data › Bring in from other apps, then pick the file"),
    ("sw_contacts_note", "Talk only adds people who aren't already there, and says how many came in."),
    ("sw_contacts_web", "Open contacts.google.com"),
    ("sw_calendar", "Calendar"),
    ("sw_calendar_from", "Google or Outlook calendar"),
    ("sw_calendar_1", "Export your calendars"),
    ("sw_calendar_1_line", "calendar.google.com › Settings › Import and export › Export. In Outlook: Save calendar"),
    ("sw_calendar_2", "Unzip what downloads"),
    ("sw_calendar_2_line", "One .ics file for each calendar"),
    ("sw_calendar_3", "Bring each into Plenty Calendar"),
    ("sw_calendar_3_line", "Settings › Your data › Bring in from other apps"),
    ("sw_calendar_web", "Open calendar.google.com"),
    ("sw_texts", "Texts and calls"),
    ("sw_texts_from", "From Google Messages"),
    ("sw_texts_1", "Make Plenty Talk your texting and phone app"),
    ("sw_texts_1_line", "The texts and calls on this phone are there straight away"),
    ("sw_texts_2", "Talk keeps them with Plenty Connect"),
    ("sw_texts_2_line", "From then on, so a new phone gets them back"),
    ("sw_photos", "Photos"),
    ("sw_photos_from", "Google Photos or OneDrive"),
    ("sw_photos_1", "Download your photos"),
    ("sw_photos_1_line", "takeout.google.com › Google Photos, or OneDrive › Download"),
    ("sw_photos_2", "Copy them into this phone's Pictures folder"),
    ("sw_photos_3", "They stay on your phone"),
    ("sw_photos_3_line", "Only photos you send to family pass through Plenty Connect"),
    ("sw_photos_web", "Open takeout.google.com"),
    ("sw_notes", "Notes and to-dos"),
    ("sw_notes_from", "Keep, OneNote, To Do"),
    ("sw_notes_1", "Export them"),
    ("sw_notes_1_line", "takeout.google.com › Keep, or OneNote and To Do's own export"),
    ("sw_notes_2", "Bring them into Plenty Notes and Plenty To Do"),
    ("sw_notes_2_line", "Settings › Your data › Bring in from other apps"),
    ("sw_notes_web", "Open takeout.google.com"),
    ("sw_open", "Open %1$s"),
    ("sw_get", "Get %1$s"),
    ("sw_step_word", "Step"),
    ("sw_done_word", "done"),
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
    /// Someone already on the server the pack is for (0.36.7, `member-pack-person`): their id. None for someone new.
    person: Option<String>,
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
    page == AWAY || page == FRIENDS || page.starts_with(FRIEND) || page == PACK || page == DAV
}

/// Builds one of these pages.
pub fn page(app: &App, id: &str) -> Page {
    if id == AWAY {
        away(app)
    } else if id == PACK {
        pack(app)
    } else if id == DAV {
        dav(app)
    } else if let Some(f) = id.strip_prefix(FRIEND) {
        friend(app, f)
    } else {
        friends(app)
    }
}

/// Whether People's Add a person opens the new member pack (the server has it; 0.36.7).
pub fn has_pack(app: &App) -> bool {
    has(app, "member-pack")
}

/// Whether a person's ⋮ offers Make a welcome pack (0.36.7: the server makes one for someone already there).
pub fn has_pack_for_someone(app: &App) -> bool {
    has(app, "member-pack-person")
}

/// Opens the member pack, fresh: for someone new (None), or for someone already on the server (their id and name).
pub fn open_pack(app: &Rc<App>, person: Option<(String, String)>) {
    let draft = match person {
        Some((id, name)) => Pack {
            person: Some(id),
            name,
            ..Pack::default()
        },
        None => Pack::default(),
    };
    app.admin.borrow_mut().guest_draft.pack = draft;
    super::super::open(app, PACK.to_string());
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
    if has(app, "friend-copy") {
        let paired: Vec<String> = get(app, FRIENDS_PATH)
            .map(|d| {
                list(Some(&d), "friends")
                    .into_iter()
                    .filter(|f| s(f, "state") == Some("paired"))
                    .filter_map(|f| s(f, "name").map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let summary = if paired.is_empty() {
            rw("fr_row_info")
        } else {
            rfill("fr_count", &[&paired.join(", ")])
        };
        sections.push(Section {
            label: Some(rw("fr_label")),
            rows: vec![page_row(
                rw("fr_row"),
                "backup",
                FRIENDS.into(),
                Some(summary),
            )],
        });
    }
    sections
}

// ------------------------------------------------------------------ a friend's Plenty Connect (K3)

fn room_words(gb: i64) -> String {
    if gb == 0 {
        rw("fr_room_none")
    } else {
        rfill("fr_room_gb", &[&gb.to_string()])
    }
}

fn friend_state(f: &Value) -> String {
    match s(f, "state") {
        Some("half") => rw("fr_state_half"),
        Some("waiting") => rw("fr_state_waiting"),
        _ => rfill(
            "fr_state_paired",
            &[&room_words(int(f, "give")), &room_words(int(f, "gets"))],
        ),
    }
}

fn friends(app: &App) -> Page {
    let sections = match get(app, FRIENDS_PATH) {
        None => waiting(app, FRIENDS_PATH),
        Some(d) => {
            let mut out = Vec::new();
            if s(&d, "address").is_none() {
                out.push(note(rw("fr_no_address")));
            }
            let mut rows: Vec<Row> = list(Some(&d), "friends")
                .into_iter()
                .map(|f| {
                    action_with(
                        s(f, "name").unwrap_or("?").to_string(),
                        "rest_m_fr_open",
                        Some(friend_state(f)),
                        None,
                        false,
                    )
                })
                .collect();
            if rows.is_empty() {
                rows.push(Row::Note {
                    text: rw("fr_none"),
                });
            }
            out.push(Section {
                label: Some(rw("fr_friends")),
                rows,
            });
            let mut pair = Vec::new();
            if let Some(c) = d.get("code").filter(|c| !c.is_null()) {
                pair.push(action_with(
                    rw("fr_code_now"),
                    "rest_m_fr_show_code",
                    Some(rfill("fr_code_until", &[&date(app, int(c, "until"))])),
                    s(c, "code").map(str::to_string),
                    false,
                ));
            }
            pair.push(action_with(
                rw("fr_pair"),
                "rest_m_fr_pair",
                Some(rw("fr_pair_info")),
                None,
                false,
            ));
            pair.push(action_with(
                rw("fr_have_code"),
                "rest_m_fr_join",
                Some(rw("fr_have_code_info")),
                None,
                false,
            ));
            out.push(Section {
                label: None,
                rows: pair,
            });
            let cap = int(&d, "cap");
            out.push(Section {
                label: Some(rw("fr_how")),
                rows: vec![
                    Row::Choice {
                        title: rw("fr_cap"),
                        info: Some(rw("fr_cap_info")),
                        key: "rest_m_fr_cap",
                        options: CAPS
                            .iter()
                            .map(|c| {
                                let words = if *c == 0 {
                                    rw("fr_cap_none")
                                } else {
                                    rfill("fr_cap_mbit", &[&c.to_string()])
                                };
                                (V::Text(c.to_string()), words)
                            })
                            .collect(),
                        chosen: V::Text(cap.to_string()),
                    },
                    Row::Toggle {
                        title: rw("fr_all_day"),
                        info: Some(rw("fr_all_day_info")),
                        key: "rest_m_fr_all_day",
                        on: flag(&d, "allDay"),
                        summary: None,
                    },
                ],
            });
            out
        }
    };
    Page {
        id: FRIENDS.into(),
        title: rw("fr_title"),
        description: rw("fr_desc"),
        sections,
    }
}

/// A friend from the list (the server's answer, as last fetched).
fn friend_of(app: &App, id: &str) -> Option<Value> {
    let d = get(app, FRIENDS_PATH)?;
    list(Some(&d), "friends")
        .into_iter()
        .find(|f| s(f, "id") == Some(id))
        .cloned()
}

fn friend(app: &App, id: &str) -> Page {
    let name = friend_of(app, id)
        .and_then(|f| s(&f, "name").map(str::to_string))
        .unwrap_or_default();
    let sections = match (get(app, FRIENDS_PATH), friend_of(app, id)) {
        (None, _) => waiting(app, FRIENDS_PATH),
        (Some(_), None) => vec![note(rw("fr_none"))],
        (Some(_), Some(f)) => {
            let mut out = Vec::new();
            if let Some(days) = f.get("silentDays").and_then(Value::as_i64) {
                out.push(note(rfill("fr_silent", &[&name, &days.to_string()])));
            }
            let theirs = f.get("theirs").filter(|t| !t.is_null());
            let mine = f.get("mine").filter(|m| !m.is_null());
            let mine_words = match mine {
                Some(m) if s(m, "problem").is_some() => {
                    rfill("fr_mine_problem", &[s(m, "problem").unwrap_or("")])
                }
                Some(m) if flag(m, "ok") => rfill(
                    "fr_mine_ok",
                    &[s(m, "date").unwrap_or(""), &size(int(m, "size"))],
                ),
                _ => rw("fr_nothing"),
            };
            let mut rows = vec![
                value_row(rw("fr_state"), friend_state(&f)),
                Row::Choice {
                    title: rw("fr_give"),
                    info: Some(rw("fr_room_pick_info")),
                    key: "rest_m_fr_room",
                    options: ROOMS
                        .iter()
                        .map(|g| (V::Text(format!("{id}:{g}")), room_words(*g)))
                        .collect(),
                    chosen: V::Text(format!("{id}:{}", int(&f, "give"))),
                },
                value_row(rw("fr_gets"), room_words(int(&f, "gets"))),
                value_row(
                    rw("fr_theirs"),
                    theirs.map_or_else(
                        || rw("fr_nothing"),
                        |t| {
                            rfill(
                                "fr_theirs_line",
                                &[s(t, "date").unwrap_or(""), &size(int(t, "size"))],
                            )
                        },
                    ),
                ),
                value_row(rw("fr_mine"), mine_words),
            ];
            if let Some(c) = f.get("check").filter(|c| !c.is_null()) {
                let when = date(app, int(c, "at"));
                let words = if flag(c, "ok") {
                    rfill("fr_check_ok", &[&when])
                } else {
                    rfill("fr_check_bad", &[&when])
                };
                rows.push(value_row(rw("fr_check"), words));
            }
            if f.get("heard").and_then(Value::as_i64).is_some() {
                rows.push(value_row(rw("fr_heard"), date(app, int(&f, "heard"))));
            }
            out.push(Section { label: None, rows });
            let mut acts = Vec::new();
            if s(&f, "state") == Some("half") {
                acts.push(action_with(
                    rw("fr_confirm"),
                    "rest_m_fr_confirm",
                    None,
                    None,
                    false,
                ));
            }
            if s(&f, "state") == Some("paired") {
                acts.push(action_with(
                    rw("fr_send"),
                    "rest_m_fr_send",
                    Some(rw("fr_send_info")),
                    None,
                    false,
                ));
                if theirs.is_some() {
                    acts.push(action_with(
                        rw("fr_handback"),
                        "rest_m_fr_handback",
                        Some(rw("fr_handback_info")),
                        None,
                        false,
                    ));
                }
                if f.get("silentDays").and_then(Value::as_i64).is_some() {
                    acts.push(action_with(
                        rw("fr_keep"),
                        "rest_m_fr_keep",
                        Some(rw("fr_keep_info")),
                        None,
                        false,
                    ));
                }
                if theirs.is_some() {
                    acts.push(action_with(
                        rw("fr_delete"),
                        "rest_m_fr_delete",
                        None,
                        None,
                        true,
                    ));
                }
            }
            acts.push(action_with(
                rw("fr_unpair"),
                "rest_m_fr_unpair",
                None,
                None,
                true,
            ));
            out.push(Section {
                label: None,
                rows: acts,
            });
            out
        }
    };
    Page {
        id: format!("{FRIEND}{id}"),
        title: if name.is_empty() {
            rw("fr_title")
        } else {
            name
        },
        description: rw("fr_desc"),
        sections,
    }
}

/// Which room to give: then `go` with it.
fn pick_room(app: &App, go: fn(&Rc<App>, i64)) {
    let choices: Vec<(String, String, bool, dialog::Then)> = ROOMS
        .iter()
        .map(|g| {
            let g = *g;
            let then: dialog::Then = Box::new(move |app: &Rc<App>| go(app, g));
            (room_words(g), String::new(), false, then)
        })
        .collect();
    dialog::choose(app, rw("fr_room_pick"), rw("fr_room_pick_info"), choices);
}

fn fr_pair(app: &Rc<App>, give: i64) {
    change(
        app,
        "POST",
        format!("{FRIENDS_PATH}/code"),
        Some(json!({ "give": give })),
        &[FRIENDS_PATH],
        |app, out| {
            let steps = rfill("fr_code_steps", &[s(&out, "address").unwrap_or("")]);
            show_text_code(
                app,
                &rw("fr_code_title"),
                s(&out, "code").unwrap_or(""),
                &steps,
            );
        },
    );
}

fn fr_join(app: &Rc<App>, give: i64) {
    let fields = vec![
        Field {
            help: rw("fr_address_hint"),
            ..Field::new("address", rw("fr_address"))
        },
        Field {
            help: rw("fr_code_hint"),
            ..Field::new("code", rw("fr_code"))
        },
    ];
    form(
        app,
        rw("fr_have_code"),
        None,
        fields,
        rw("fr_join_go"),
        call("POST", format!("{FRIENDS_PATH}/join"), &[FRIENDS_PATH]),
        move |v| {
            json!({
                "address": v.first().cloned().unwrap_or_default(),
                "code": v.get(1).cloned().unwrap_or_default(),
                "give": give,
            })
        },
        |app, out| {
            let name = s(&out, "name").unwrap_or("").to_string();
            show_text_code(
                app,
                &rfill("fr_back_title", &[&name]),
                s(&out, "code").unwrap_or(""),
                &rfill("fr_back_steps", &[&name]),
            );
        },
    );
}

fn fr_confirm(app: &Rc<App>, id: String) {
    let name = friend_of(app, &id)
        .and_then(|f| s(&f, "name").map(str::to_string))
        .unwrap_or_default();
    let fields = vec![Field {
        help: rw("fr_code_hint"),
        ..Field::new("code", rw("fr_code"))
    }];
    form(
        app,
        rw("fr_confirm"),
        Some(rfill("fr_confirm_intro", &[&name])),
        fields,
        rw("fr_join_go"),
        call(
            "POST",
            format!("{FRIENDS_PATH}/{id}/confirm"),
            &[FRIENDS_PATH],
        ),
        |v| json!({ "code": v.first().cloned().unwrap_or_default() }),
        move |app, _| say(app, &rfill("fr_paired", &[&name])),
    );
}

fn fr_open(app: &Rc<App>, r: usize) {
    let d = get(app, FRIENDS_PATH).unwrap_or(Value::Null);
    let Some(f) = list(Some(&d), "friends").get(r).copied().cloned() else {
        return;
    };
    let id = s(&f, "id").unwrap_or("").to_string();
    let name = s(&f, "name").unwrap_or("").to_string();
    match s(&f, "state") {
        Some("half") => fr_confirm(app, id),
        Some("waiting") => dialog::problem(app, &name, &rfill("fr_waiting_words", &[&name])),
        _ => super::super::open(app, format!("{FRIEND}{id}")),
    }
}

fn fr_post(app: &Rc<App>, id: &str, what: &str, words: Option<String>) {
    change(
        app,
        "POST",
        format!("{FRIENDS_PATH}/{id}/{what}"),
        Some(json!({})),
        &[FRIENDS_PATH, OVERVIEW],
        move |app, _| {
            if let Some(w) = words {
                say(app, &w);
            }
        },
    );
}

fn fr_handback(app: &Rc<App>, id: &str) {
    let name = friend_of(app, id)
        .and_then(|f| s(&f, "name").map(str::to_string))
        .unwrap_or_default();
    change(
        app,
        "POST",
        format!("{FRIENDS_PATH}/{id}/handback"),
        Some(json!({})),
        &[FRIENDS_PATH],
        move |app, out| {
            show_text_code(
                app,
                &rfill("fr_handback_title", &[&name]),
                s(&out, "code").unwrap_or(""),
                &rw("fr_handback_steps"),
            );
        },
    );
}

fn fr_delete(app: &Rc<App>, id: String, unpair: bool) {
    let name = friend_of(app, &id)
        .and_then(|f| s(&f, "name").map(str::to_string))
        .unwrap_or_default();
    let (title, sure, yes) = if unpair {
        ("fr_unpair", "fr_unpair_sure", "fr_unpair_yes")
    } else {
        ("fr_delete", "fr_delete_sure", "fr_delete_yes")
    };
    dialog::ask(
        app,
        rw(title),
        rfill(sure, &[&name]),
        rw(yes),
        true,
        move |app| {
            let path = if unpair {
                format!("{FRIENDS_PATH}/{id}")
            } else {
                format!("{FRIENDS_PATH}/{id}/copy")
            };
            change(
                app,
                "DELETE",
                path,
                None,
                &[FRIENDS_PATH, OVERVIEW],
                move |app, _| {
                    if unpair {
                        super::super::finish_page(app);
                    }
                },
            );
        },
        |_| {},
    );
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
    let (person, name, role, simple, ticks, not_offered) = {
        let a = app.admin.borrow();
        let p = &a.guest_draft.pack;
        (
            p.person.clone(),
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
            // for someone already on the server: their name, and no role to pick (0.36.7)
            let who = if person.is_some() {
                vec![Row::Note {
                    text: format!("{}. {}", rfill("pack_for", &[&name]), rw("pack_for_line")),
                }]
            } else {
                vec![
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
                ]
            };
            let mut out = vec![
                Section {
                    label: None,
                    rows: who,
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
    let (title, description) = if person.is_some() {
        (rw("pack_for_title"), rw("pack_for_desc"))
    } else {
        (rw("pack"), rw("pack_desc"))
    };
    Page {
        id: PACK.into(),
        title,
        description,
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
    let (person, name, role, simple, ticks, not_offered) = {
        let a = app.admin.borrow();
        let p = &a.guest_draft.pack;
        (
            p.person.clone(),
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
    let body = pack_body(person.as_deref(), &name, &role, simple, share, apps);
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

/// What Make the QR code sends: someone new's name and role, or (0.36.7) the id of someone already on the server.
fn pack_body(
    person: Option<&str>,
    name: &str,
    role: &str,
    simple: bool,
    share: Vec<Value>,
    apps: Vec<&str>,
) -> Value {
    match person {
        Some(id) => json!({ "person": id, "simple": simple, "share": share, "apps": apps }),
        None => {
            json!({ "name": name, "role": role, "simple": simple, "share": share, "apps": apps })
        }
    }
}

// ------------------------------------------------------------------ the switching guide (X14)

/// The guide (0.36.6: Plenty Core 0.35.3's GuideScreen, the redesign's page 29), with each step done or not as the
/// server says.
pub fn draw_guide(app: &App) {
    let Some(win) = app.w.upgrade() else { return };
    let got = get(app, SWITCH_PATH);
    let steps: Vec<crate::GuideStep> = STEPS
        .iter()
        .map(|(id, title, from, _)| {
            let done = got.as_ref().is_some_and(|d| {
                list(Some(d), "steps")
                    .iter()
                    .any(|x| s(x, "id") == Some(*id) && flag(x, "done"))
            });
            crate::GuideStep {
                title: rw(title).into(),
                line: rw(from).into(),
                done,
            }
        })
        .collect();
    win.set_gd_title(rw("switching").into());
    win.set_gd_heading(rw("switching_desc").into());
    win.set_gd_line(rw("switching_intro").into());
    win.set_gd_steps_title(rw("switching_steps").into());
    win.set_gd_steps(slint::ModelRc::new(slint::VecModel::from(steps)));
    win.set_gd_footnote(rw("switching_web").into());
    win.set_gd_step_word(rw("sw_step_word").into());
    win.set_gd_done_word(rw("sw_done_word").into());
}

/// The server's answer for the guide came: drawn again, when it's showing.
pub fn guide_arrived(app: &App, key: &str) {
    if key == SWITCH_PATH {
        draw_guide(app);
    }
}

/// Opens the guide, over whatever was showing (Settings); Back goes back there.
pub fn open_guide(app: &Rc<App>) {
    let Some(win) = app.w.upgrade() else { return };
    draw_guide(app);
    {
        let mut a = app.admin.borrow_mut();
        let from = win.get_screen();
        if from != 10 && from != 11 {
            a.guide_from = Some(from);
        }
    }
    win.set_screen(10);
}

/// Opens step `i`.
pub fn open_step(app: &Rc<App>, i: usize) {
    let Some(win) = app.w.upgrade() else { return };
    let Some((id, title, _, lines)) = STEPS.get(i).copied() else {
        return;
    };
    let instructions: Vec<crate::GuideInstruction> = (1..=lines)
        .map(|n| crate::GuideInstruction {
            title: rw(&format!("sw_{id}_{n}")).into(),
            line: rw(&format!("sw_{id}_{n}_line")).into(),
        })
        .collect();
    let (main, second) = step_labels(app, i);
    win.set_gs_title(rw(title).into());
    win.set_gs_instructions(slint::ModelRc::new(slint::VecModel::from(instructions)));
    win.set_gs_note(rw(&format!("sw_{id}_note")).into());
    win.set_gs_main(main.into());
    win.set_gs_second(second.into());
    app.admin.borrow_mut().guide_step = Some(i);
    win.set_screen(11);
}

/// Step `i`'s buttons: Open (or Get) its app, and its web page.
fn step_labels(app: &App, i: usize) -> (String, String) {
    let Some((id, to, _)) = STEP_ACTIONS.get(i).copied() else {
        return (String::new(), String::new());
    };
    let main = to.map_or_else(String::new, |(key, name)| {
        let here = crate::apps::installed_package(&app.sys.installed(), key).is_some();
        rfill(if here { "sw_open" } else { "sw_get" }, &[name])
    });
    (main, rw(&format!("sw_{id}_web")))
}

/// The step's main button: its app opened, or got from the Plenty store.
pub fn step_main(app: &Rc<App>) {
    let Some(i) = app.admin.borrow().guide_step else {
        return;
    };
    let Some((_, Some((key, _)), _)) = STEP_ACTIONS.get(i).copied() else {
        return;
    };
    let Some(pkg) = crate::apps::package_of(key) else {
        return;
    };
    if let Some(here) = crate::apps::installed_package(&app.sys.installed(), key) {
        app.sys.open_app(&here);
    } else {
        app.sys.install(pkg);
    }
}

/// The step's second button: its web page, in the browser.
pub fn step_second(app: &Rc<App>) {
    let Some(i) = app.admin.borrow().guide_step else {
        return;
    };
    if let Some((_, _, Some(url))) = STEP_ACTIONS.get(i).copied() {
        app.sys.open_link(url);
    }
}

/// Back from a step: the guide.
pub fn step_back(app: &Rc<App>) {
    app.admin.borrow_mut().guide_step = None;
    open_guide(app);
}

/// Back from the guide: where it was opened from.
pub fn guide_back(app: &Rc<App>) {
    let Some(win) = app.w.upgrade() else { return };
    let from = app.admin.borrow_mut().guide_from.take().unwrap_or(1);
    win.set_screen(from);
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

/// An action row of these was tapped (its id starts `rest_m_`) on `page`.
pub fn act(app: &Rc<App>, page: &str, id: &str, r: usize) {
    let friend = page.strip_prefix(FRIEND).unwrap_or("").to_string();
    match id {
        "rest_m_fr_open" => fr_open(app, r),
        "rest_m_fr_pair" => pick_room(app, fr_pair),
        "rest_m_fr_join" => pick_room(app, fr_join),
        "rest_m_fr_show_code" => {
            let d = get(app, FRIENDS_PATH).unwrap_or(Value::Null);
            let code = d
                .pointer("/code/code")
                .and_then(Value::as_str)
                .unwrap_or("");
            let steps = rfill("fr_code_steps", &[s(&d, "address").unwrap_or("")]);
            show_text_code(app, &rw("fr_code_title"), code, &steps);
        }
        "rest_m_fr_confirm" => fr_confirm(app, friend),
        "rest_m_fr_send" => fr_post(app, &friend, "send", Some(rw("fr_sending"))),
        "rest_m_fr_keep" => fr_post(app, &friend, "keep", None),
        "rest_m_fr_handback" => fr_handback(app, &friend),
        "rest_m_fr_delete" => fr_delete(app, friend, false),
        "rest_m_fr_unpair" => fr_delete(app, friend, true),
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
        "rest_m_fr_all_day" => change(
            app,
            "PUT",
            FRIENDS_PATH.into(),
            Some(json!({ "allDay": on })),
            &[FRIENDS_PATH],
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
        ("rest_m_fr_cap", V::Text(c)) => {
            let Ok(cap) = c.parse::<i64>() else {
                return true;
            };
            change(
                app,
                "PUT",
                FRIENDS_PATH.into(),
                Some(json!({ "cap": cap })),
                &[FRIENDS_PATH],
                |_, _| {},
            );
        }
        ("rest_m_fr_room", V::Text(pick)) => {
            let Some((id, gb)) = pick.split_once(':') else {
                return true;
            };
            let Ok(give) = gb.parse::<i64>() else {
                return true;
            };
            change(
                app,
                "PUT",
                format!("{FRIENDS_PATH}/{id}"),
                Some(json!({ "give": give })),
                &[FRIENDS_PATH],
                |_, _| {},
            );
        }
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
        // a friend's Plenty Connect: the server's rooms and caps (friend.rs ROOMS and CAPS)
        assert_eq!(ROOMS, [0, 10, 50, 100, 250]);
        assert_eq!(CAPS, [1, 5, 20, 0]);
        assert_eq!(
            STEPS.map(|(id, _, _, _)| id),
            ["contacts", "calendar", "texts", "photos", "notes"]
        );
        assert_eq!(PACK_KINDS, ["calendars", "todo"]);
    }

    #[test]
    fn each_step_has_its_buttons() {
        // 0.36.6, Core's GuideStepScreen: the same steps in the same order, an app that's Plenty's, and a web page
        // with its own label; a web address only ever on an instruction's line, never in its bold title
        assert_eq!(
            STEP_ACTIONS.map(|(id, _, _)| id),
            STEPS.map(|(id, _, _, _)| id)
        );
        for (id, to, web) in STEP_ACTIONS {
            if let Some((key, _)) = to {
                assert!(crate::apps::package_of(key).is_some(), "{id}: {key}");
            }
            assert_eq!(
                web.is_some(),
                !rw(&format!("sw_{id}_web")).is_empty(),
                "{id}"
            );
            assert!(web.is_none_or(|u| u.starts_with("https://")), "{id}");
        }
        for (id, _, _, lines) in STEPS {
            for i in 1..=lines {
                let title = rw(&format!("sw_{id}_{i}"));
                assert!(!title.contains(".com"), "{id} {i}: {title}");
            }
        }
    }
}
