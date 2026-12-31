//! Ring one of my phones and the "I'm OK" check (0.36.4, A5 and A6; the redesign's page 39), for everyone, from Home
//! (and an admin's own page). Both use the household messages on the server (`messages.rs`): a ring to one of your
//! own phones rings through Plenty Talk on it, once that Talk says it rings for you (Talk 0.25.7); and the I'm OK
//! check, off by default, tells the people you pick only "not answered by" your time. It never says when the phone
//! was last unlocked or anything else it did, and only you can turn it on.

use std::rc::Rc;

use plenty_ui::settings::{Page, Row, Section, Value as V};
use serde_json::{json, Value};

use super::{change, flag, get, list, open, s, say, waiting};
use crate::dialog;
use crate::App;

/// Ring one of my phones.
pub const RING: &str = "ring";
/// The "I'm OK" check.
pub const OK: &str = "okcheck";
pub const MINE_PATH: &str = "/api/v1/mine/household-messages";
const SEND_PATH: &str = "/api/v1/household-messages";
pub const OK_PATH: &str = "/api/v1/mine/ok-check";
pub const OK_ANSWER_PATH: &str = "/api/v1/mine/ok-check/ok";
/// The check-by times offered: every half hour from 6 am to 10 pm.
const FIRST: i64 = 6 * 60;
const LAST: i64 = 22 * 60;

const WORDS: &[(&str, &str)] = &[
    ("ring_title", "Ring one of my phones"),
    ("ring_desc", "Find a phone you've put down. It rings through Plenty Talk on that phone, even on silent, for up to 10 minutes."),
    ("ring_line", "Rings it even on silent"),
    ("ring_here", "This phone"),
    ("ring_seen", "Seen %1$s"),
    ("ring_no_talk", "No Plenty Talk on this phone, so it can't ring"),
    ("ring_old_talk", "Talk on this phone can't ring yet"),
    ("ring_ready", "Rings through Plenty Talk"),
    ("ring_note", "At most 3 rings in 10 minutes. Nobody else can ring your phones unless you allow them in Plenty Talk."),
    ("ring_none", "No phones of yours are joined yet."),
    ("ring_ask", "Ring %1$s?"),
    ("ring_ask_body", "It rings loudly, even on silent, until someone stops it or 10 minutes pass."),
    ("ring_now", "Ring now"),
    ("ring_cant", "Can't ring %1$s"),
    ("ring_cant_no_talk", "%1$s has no Plenty Talk, and Talk is what rings. Install Plenty Talk on it and join it to your household."),
    ("ring_cant_old", "Plenty Talk on %1$s can't ring yet. Update it to Plenty Talk 0.25.7 or later, open it once, and try again."),
    ("ring_sent", "Ringing %1$s."),
    ("ring_waits", "%1$s isn't listening right now. It rings as soon as it's back online, for 10 minutes."),
    ("ok_title", "\u{201c}I'm OK\u{201d} check"),
    ("ok_desc", "If you haven't tapped I'm OK by the time you choose, the people you pick get a gentle notice. It only ever says \u{201c}not answered by\u{201d} that time."),
    ("ok_switch", "\u{201c}I'm OK\u{201d} check"),
    ("ok_switch_line", "Only you can turn it on. Default: off"),
    ("ok_by", "Check by"),
    ("ok_by_info", "Each day, if it isn't answered by then, the people below are told."),
    ("ok_told", "Who's told"),
    ("ok_nobody", "There's nobody else in the household to tell yet."),
    ("ok_using", "Using the phone counts"),
    ("ok_using_line", "Opening a Plenty app or the screen answers it, with the phone unlocked"),
    ("ok_button", "I'm OK"),
    ("ok_button_line", "Answers today's check"),
    ("ok_answered", "Answered today"),
    ("ok_thanks", "Thanks. Today's check is answered."),
    ("ok_pick_first", "Pick who's told first"),
    ("ok_pick_first_body", "Choose at least one person to tell before you turn the check on."),
    ("ok_note", "Nothing else is sent: not when you last used your phone, and nothing it did. Answering needs the phone unlocked. This isn't an emergency service: in an emergency, call 000."),
    ("home_off", "Off"),
    ("home_on", "On · by %1$s"),
];

fn cw(name: &str) -> String {
    WORDS
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| (*v).to_string())
        .unwrap_or_default()
}

fn cfill(name: &str, values: &[&str]) -> String {
    let mut out = cw(name);
    for (i, v) in values.iter().enumerate() {
        out = out.replace(&format!("%{}$s", i + 1), v);
    }
    out
}

/// "10:00" to "10:00 am".
pub fn time_words(hhmm: &str) -> String {
    let Some((h, m)) = hhmm.split_once(':') else {
        return hhmm.to_string();
    };
    let (Ok(h), Ok(m)) = (h.parse::<i64>(), m.parse::<i64>()) else {
        return hhmm.to_string();
    };
    let half = if h < 12 { "am" } else { "pm" };
    let h12 = match h % 12 {
        0 => 12,
        x => x,
    };
    format!("{h12}:{m:02} {half}")
}

/// Home's rows (for everyone but admins): Ring one of my phones, and the check with its value, when the server
/// has them. Asks the server for the check once (Home is drawn again when it answers).
pub fn home_rows(app: &App) -> (String, String, String) {
    let ring = if super::rest::has(app, "ring-own-phone") {
        cw("ring_title")
    } else {
        String::new()
    };
    let (ok, value) = if super::rest::has(app, "ok-check") {
        let v = get(app, OK_PATH);
        if let Some(v) = &v {
            keep_zone(app, v);
        }
        let value = match v {
            Some(v) if flag(&v, "on") => cfill(
                "home_on",
                &[&time_words(s(&v, "checkBy").unwrap_or("11:00"))],
            ),
            _ => cw("home_off"),
        };
        (cw("ok_title"), value)
    } else {
        (String::new(), String::new())
    };
    (ring, ok, value)
}

/// The rows for an admin's own page: the same two, as rows that open them.
pub fn own_rows(app: &App) -> Vec<Row> {
    let mut rows = Vec::new();
    if super::rest::has(app, "ring-own-phone") {
        rows.push(Row::Page {
            title: cw("ring_title"),
            icon: "bell",
            page: RING.into(),
            summary: None,
        });
    }
    if super::rest::has(app, "ok-check") {
        rows.push(Row::Page {
            title: cw("ok_title"),
            icon: "check",
            page: OK.into(),
            summary: None,
        });
    }
    rows
}

/// Whether page `id` is one of these.
pub fn owns(id: &str) -> bool {
    id == RING || id == OK
}

pub fn page(app: &App, id: &str) -> Page {
    if id == RING {
        ring_page(app)
    } else {
        ok_page(app)
    }
}

/// One of my phones, as the server lists it.
fn phone_line(p: &Value) -> String {
    let mut parts = Vec::new();
    if flag(p, "here") {
        parts.push(cw("ring_here"));
    } else if let Some(t) = p.get("seen").and_then(Value::as_i64).filter(|t| *t > 0) {
        parts.push(cfill("ring_seen", &[&super::ago(Some(t)).to_lowercase()]));
    }
    parts.push(if p.get("talk").is_none_or(Value::is_null) {
        cw("ring_no_talk")
    } else if flag(p, "canRing") {
        cw("ring_ready")
    } else {
        cw("ring_old_talk")
    });
    parts.join(" · ")
}

fn ring_page(app: &App) -> Page {
    let sections = match get(app, MINE_PATH) {
        None => waiting(app, MINE_PATH),
        Some(v) => {
            let phones = list(Some(&v), "phones");
            let rows: Vec<Row> = phones
                .iter()
                .map(|p| {
                    Row::Action {
                        title: s(p, "name").unwrap_or("?").to_string(),
                        info: None,
                        id: "care_ring",
                        value: None,
                        danger: false,
                        icon: Some("device"),
                    }
                    .lined(&phone_line(p))
                })
                .collect();
            let rows = if rows.is_empty() {
                vec![Row::Note {
                    text: cw("ring_none"),
                }]
            } else {
                rows
            };
            vec![
                Section { label: None, rows },
                Section {
                    label: None,
                    rows: vec![Row::Note {
                        text: cw("ring_note"),
                    }],
                },
            ]
        }
    };
    Page {
        id: RING.into(),
        title: cw("ring_title"),
        description: cw("ring_desc"),
        sections,
    }
}

fn ok_page(app: &App) -> Page {
    let sections = match get(app, OK_PATH) {
        None => waiting(app, OK_PATH),
        Some(v) => {
            let on = flag(&v, "on");
            let by = s(&v, "checkBy").unwrap_or("11:00").to_string();
            let told: Vec<String> = list(Some(&v), "tell")
                .into_iter()
                .filter_map(|p| s(p, "id").map(str::to_string))
                .collect();
            let mut times: Vec<(V, String)> = (FIRST..=LAST)
                .step_by(30)
                .map(|m| {
                    let t = format!("{:02}:{:02}", m / 60, m % 60);
                    (V::Text(t.clone()), time_words(&t))
                })
                .collect();
            if !times.iter().any(|(t, _)| *t == V::Text(by.clone())) {
                times.push((V::Text(by.clone()), time_words(&by)));
            }
            let mut out = vec![Section {
                label: None,
                rows: vec![
                    Row::Toggle {
                        title: cw("ok_switch"),
                        info: None,
                        key: "care_ok_on",
                        on,
                        summary: Some(cw("ok_switch_line")),
                    },
                    Row::Choice {
                        title: cw("ok_by"),
                        info: Some(cw("ok_by_info")),
                        key: "care_ok_by",
                        options: times,
                        chosen: V::Text(by),
                    },
                    Row::Toggle {
                        title: cw("ok_using"),
                        info: None,
                        key: "care_ok_using",
                        on: v.get("usingAnswers") != Some(&Value::Bool(false)),
                        summary: Some(cw("ok_using_line")),
                    },
                ],
            }];
            let people = list(Some(&v), "people");
            let tell_rows: Vec<Row> = if people.is_empty() {
                vec![Row::Note {
                    text: cw("ok_nobody"),
                }]
            } else {
                people
                    .iter()
                    .map(|p| {
                        let id = s(p, "id").unwrap_or("");
                        Row::Toggle {
                            title: s(p, "name").unwrap_or("?").to_string(),
                            info: None,
                            key: "care_ok_tell",
                            on: told.iter().any(|t| t == id),
                            summary: None,
                        }
                    })
                    .collect()
            };
            out.push(Section {
                label: Some(cw("ok_told")),
                rows: tell_rows,
            });
            if on {
                out.push(Section {
                    label: None,
                    rows: vec![Row::Action {
                        title: cw("ok_button"),
                        info: None,
                        id: "care_ok",
                        value: flag(&v, "answeredToday").then(|| cw("ok_answered")),
                        danger: false,
                        icon: Some("check"),
                    }
                    .lined(&cw("ok_button_line"))],
                });
            }
            out.push(Section {
                label: None,
                rows: vec![Row::Note {
                    text: cw("ok_note"),
                }],
            });
            out
        }
    };
    Page {
        id: OK.into(),
        title: cw("ok_title"),
        description: cw("ok_desc"),
        sections,
    }
}

/// A tapped row: a phone to ring (row `r` of its list), or I'm OK.
pub fn act(app: &Rc<App>, id: &str, r: usize) {
    match id {
        "care_ring" => ring(app, r),
        "care_ok" => change(
            app,
            "POST",
            OK_ANSWER_PATH.into(),
            Some(json!({ "zone": app.sys.zone_id() })),
            &[OK_PATH],
            |app, _| say(app, &cw("ok_thanks")),
        ),
        _ => {}
    }
}

fn ring(app: &Rc<App>, r: usize) {
    let v = app.admin.borrow().data.get(MINE_PATH).cloned();
    let Some(v) = v else { return };
    let Some(p) = list(Some(&v), "phones").get(r).cloned().cloned() else {
        return;
    };
    let name = s(&p, "name").unwrap_or("?").to_string();
    // said plainly before anything is sent: no Talk, or a Talk that can't ring yet
    let talk = p.get("talk").and_then(Value::as_str).map(str::to_string);
    let Some(talk) = talk.filter(|_| flag(&p, "canRing")) else {
        let why = if p.get("talk").is_none_or(Value::is_null) {
            "ring_cant_no_talk"
        } else {
            "ring_cant_old"
        };
        dialog::problem(app, &cfill("ring_cant", &[&name]), &cfill(why, &[&name]));
        return;
    };
    let me = app
        .phone
        .as_ref()
        .and_then(|p| p.client.person_id())
        .unwrap_or_default();
    dialog::ask(
        app,
        cfill("ring_ask", &[&name]),
        cw("ring_ask_body"),
        cw("ring_now"),
        false,
        move |app| {
            let body = json!({ "kind": "ring", "to": me, "device": talk });
            change(
                app,
                "POST",
                SEND_PATH.into(),
                Some(body),
                &[],
                move |app, out| {
                    let heard = out.get("phones").and_then(Value::as_u64).unwrap_or(0) > 0;
                    let words = if heard { "ring_sent" } else { "ring_waits" };
                    say(app, &cfill(words, &[&name]));
                },
            );
        },
        |_| {},
    );
}

/// A switch on the I'm OK page: on or off, using the phone, or one person told (row `r` of Who's told).
pub fn toggled(app: &Rc<App>, key: &str, r: usize, on: bool) {
    let v = app.admin.borrow().data.get(OK_PATH).cloned();
    let Some(v) = v else { return };
    let body = match key {
        "care_ok_on" => {
            if on && list(Some(&v), "tell").is_empty() {
                dialog::problem(app, &cw("ok_pick_first"), &cw("ok_pick_first_body"));
                super::draw(app);
                return;
            }
            json!({ "on": on })
        }
        "care_ok_using" => json!({ "usingAnswers": on }),
        "care_ok_tell" => {
            let Some(id) = list(Some(&v), "people")
                .get(r)
                .and_then(|p| s(p, "id"))
                .map(str::to_string)
            else {
                return;
            };
            let mut tell: Vec<String> = list(Some(&v), "tell")
                .into_iter()
                .filter_map(|p| s(p, "id").map(str::to_string))
                .filter(|t| *t != id)
                .collect();
            if on {
                tell.push(id);
            }
            json!({ "tell": tell })
        }
        _ => return,
    };
    put(app, body);
}

/// The check-by time picked.
pub fn chose(app: &Rc<App>, key: &str, v: &V) -> bool {
    match (key, v) {
        ("care_ok_by", V::Text(t)) => {
            put(app, json!({ "checkBy": t }));
            true
        }
        _ => false,
    }
}

/// Every change says the phone's zone too, so the check-by time and "today" are the person's own.
fn put(app: &App, mut body: Value) {
    if let Some(o) = body.as_object_mut() {
        o.insert("zone".into(), json!(app.sys.zone_id()));
    }
    change(
        app,
        "PUT",
        OK_PATH.into(),
        Some(body),
        &[OK_PATH],
        |_, _| {},
    );
}

/// The zone this phone last sent by itself (so a refused one isn't sent again and again).
static SENT_ZONE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// A check that's on and kept in another zone than the phone's now (summer time is the same zone; travel isn't):
/// the phone's zone is sent once, so the time follows the person.
fn keep_zone(app: &App, v: &Value) {
    let here = app.sys.zone_id();
    if !flag(v, "on") || s(v, "zone") == Some(here.as_str()) {
        return;
    }
    let Ok(mut sent) = SENT_ZONE.lock() else {
        return;
    };
    if *sent == here {
        return;
    }
    sent.clone_from(&here);
    drop(sent);
    put(app, json!({}));
}

/// Opens one of the pages (from Home).
pub fn open_page(app: &Rc<App>, id: &str) {
    open(app, id.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_and_times() {
        for (k, v) in WORDS {
            assert!(!v.is_empty(), "{k}");
        }
        assert_eq!(time_words("10:00"), "10:00 am");
        assert_eq!(time_words("00:30"), "12:30 am");
        assert_eq!(time_words("12:00"), "12:00 pm");
        assert_eq!(time_words("22:30"), "10:30 pm");
    }
}
