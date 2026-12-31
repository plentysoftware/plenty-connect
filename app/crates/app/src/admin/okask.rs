//! The "I'm OK" check asked on this phone (0.36.6): 2 hours before the person's check-by time a notice asks them
//! ("Are you OK today?"), 1 hour before a reminder comes, and at the check-by time the server tells the people they
//! picked (9:00, 10:00 and 11:00 with the 11:00 check-by; the 27 Dec timing, the same in Plenty Talk). A phone whose
//! Plenty Talk says it asks the check itself (`canOk` on the server's list of your phones) gets Talk's notices only,
//! so a phone with both apps is asked once. The setting stays in both apps.
//!
//! The notices have no buttons: a tap opens Plenty Connect, which Android does only once the phone is unlocked, on
//! Core's full-screen I'm OK (`ImOkScreen`). So the check is answered only on an unlocked phone and never gets in the
//! way of unlocking. Nothing about the phone is sent: only that today's check is answered.
//!
//! The plan is kept in a small file in the app's files ([`STATE_FILE`]) so the shell's reminder hook plans the next
//! days with the app closed (after each notice, a restart or a time-zone change).

use std::rc::Rc;

use serde_json::{json, Value};

use super::{flag, list, s};
use crate::App;

/// The reminders' id prefix (Core's `remind::plan_kind` kind).
pub const KIND: &str = "imok:";
/// The notices' channel.
#[cfg(target_os = "android")]
pub const CHANNEL: &str = "imok";
/// The file the plan is kept in, in the app's files.
pub const STATE_FILE: &str = "imok-check.json";
/// The place a notice's tap opens: `imok:<when it was due>`.
pub const PLACE: &str = "imok:";

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// The ask, 2 hours before the check-by time.
const ASK_BEFORE: i64 = 2 * HOUR;
/// The reminder, 1 hour before.
const REMIND_BEFORE: i64 = HOUR;
/// How many days ahead are planned (the hook plans more after each notice).
const DAYS_AHEAD: i64 = 2;

pub const WORDS: &[(&str, &str)] = &[
    ("ok_channel", "\u{201c}I'm OK\u{201d} check"),
    ("ok_ask_title", "Are you OK today?"),
    ("ok_ask_text", "Tap to let %1$s know you're OK"),
    ("ok_remind_title", "Still to answer: I'm OK"),
    (
        "ok_remind_text",
        "If it isn't answered by %1$s, %2$s will be told",
    ),
    ("ok_greeting", "Good morning, %1$s"),
    ("ok_greeting_later", "Hello, %1$s"),
    ("ok_screen_line", "Tap to let %1$s know you're OK today"),
    ("ok_not_now", "Not now"),
    ("ok_next", "Asked again tomorrow at %1$s"),
    ("ok_done", "%1$s know you're OK"),
    ("ok_done_one", "%1$s knows you're OK"),
    ("ok_them", "the people you picked"),
];

fn ow(name: &str) -> String {
    WORDS
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| (*v).to_string())
        .unwrap_or_default()
}

fn ofill(name: &str, values: &[&str]) -> String {
    let mut out = ow(name);
    for (i, v) in values.iter().enumerate() {
        out = out.replace(&format!("%{}$s", i + 1), v);
    }
    out
}

/// "Ava", "Ava and Sam", "Ava, Sam and Mia".
fn and_list(names: &[String]) -> String {
    match names {
        [] => ow("ok_them"),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// "11:00" as minutes of the day.
fn minutes_of(hhmm: &str) -> Option<i64> {
    let (h, m) = hhmm.split_once(':')?;
    let (h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

/// What this phone needs to know to ask: kept in [`STATE_FILE`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct State {
    /// The check is on and this phone asks (off, or this phone's Talk asks: nothing is planned).
    pub asks: bool,
    /// The check-by time, "HH:MM", the person's own.
    pub by: String,
    /// The local day (days since 1970 in the phone's time) it was last known answered.
    pub answered_day: Option<i64>,
    /// Who's told, for the words.
    pub told: Vec<String>,
}

impl State {
    pub fn to_json(&self) -> String {
        json!({ "asks": self.asks, "by": self.by, "answeredDay": self.answered_day, "told": self.told }).to_string()
    }

    #[cfg(any(target_os = "android", test))]
    pub fn from_json(text: &str) -> State {
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        State {
            asks: flag(&v, "asks"),
            by: s(&v, "by").unwrap_or("11:00").to_string(),
            answered_day: v.get("answeredDay").and_then(Value::as_i64),
            told: list(Some(&v), "told")
                .into_iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect(),
        }
    }
}

/// One notice to plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// Its id (starts with [`KIND`]).
    pub id: String,
    /// When it shows, ms since 1970.
    pub at: i64,
    /// Its notification number.
    pub note: i32,
    pub title: String,
    pub text: String,
    /// The place its tap opens.
    pub open: String,
}

/// The local moment `local` (ms in the phone's time) as UTC, with the offset at that moment (summer time included).
fn utc_of(local: i64, offset: &dyn Fn(i64) -> i64) -> i64 {
    let guess = local - offset(local);
    local - offset(guess)
}

/// The phone's local day of `now`.
pub fn local_day(now: i64, offset: &dyn Fn(i64) -> i64) -> i64 {
    (now + offset(now)).div_euclid(DAY)
}

/// The notices to plan from `now`: for each of the next days whose check isn't answered yet, the ask and the
/// reminder that are still to come. Nothing when this phone doesn't ask.
pub fn plan(state: &State, now: i64, offset: &dyn Fn(i64) -> i64) -> Vec<Ask> {
    let Some(by) = minutes_of(&state.by).filter(|_| state.asks) else {
        return Vec::new();
    };
    let today = local_day(now, offset);
    let who = and_list(&state.told);
    let by_words = super::care::time_words(&state.by);
    let mut out = Vec::new();
    for day in today..=today + DAYS_AHEAD {
        if state.answered_day == Some(day) {
            continue;
        }
        let check = utc_of(day * DAY + by * MINUTE, offset);
        for (what, before, title, text) in [
            (
                "ask",
                ASK_BEFORE,
                ow("ok_ask_title"),
                ofill("ok_ask_text", &[&who]),
            ),
            (
                "remind",
                REMIND_BEFORE,
                ow("ok_remind_title"),
                ofill("ok_remind_text", &[&by_words, &who]),
            ),
        ] {
            let at = check - before;
            if at <= now {
                continue;
            }
            let id = format!("{KIND}{what}:{day}");
            out.push(Ask {
                // one notification for the day's ask and reminder: the reminder replaces the ask
                note: 7_000 + i32::try_from(day.rem_euclid(1_000)).unwrap_or(0),
                open: format!("{PLACE}{at}"),
                id,
                at,
                title,
                text,
            });
        }
    }
    out
}

/// This phone's state from the server's answers: the check (`/api/v1/mine/ok-check`) and your phones
/// (`/api/v1/mine/household-messages`, whose row `here` says whether this phone's Talk asks: `canOk`).
pub fn state_from(check: &Value, mine: Option<&Value>, today: i64) -> State {
    let talk_asks = mine.is_some_and(|m| {
        list(Some(m), "phones")
            .into_iter()
            .any(|p| flag(p, "here") && flag(p, "canOk"))
    });
    State {
        asks: flag(check, "on") && !talk_asks,
        by: s(check, "checkBy").unwrap_or("11:00").to_string(),
        answered_day: flag(check, "answeredToday").then_some(today),
        told: list(Some(check), "tell")
            .into_iter()
            .filter_map(|p| s(p, "name").map(str::to_string))
            .collect(),
    }
}

/// The server answered the check or your phones: plan this phone's notices again. Asks for your phones first when
/// the server can say whether this phone's Talk asks (`ok-check-talk`), so a phone with both apps is asked once.
pub fn arrived(app: &App) {
    if !super::rest::has(app, "ok-check") {
        return;
    }
    let Some(check) = app.admin.borrow().data.get(super::care::OK_PATH).cloned() else {
        return;
    };
    let mine = if super::rest::has(app, "ok-check-talk") {
        let failed = app
            .admin
            .borrow()
            .problems
            .contains_key(super::care::MINE_PATH);
        match super::get(app, super::care::MINE_PATH) {
            Some(m) => Some(m),
            // the server couldn't say: this phone asks, as with an older server
            None if failed => None,
            // it comes in a moment, and plans then
            None => return,
        }
    } else {
        None
    };
    let sys = app.sys.clone();
    let off = move |t: i64| sys.offset(t);
    let state = state_from(&check, mine.as_ref(), local_day(super::now(), &off));
    keep(app, &state);
}

/// Keeps the state and plans from it.
fn keep(app: &App, state: &State) {
    if let Some(dir) = app.sys.files_dir() {
        let _ = std::fs::write(dir.join(STATE_FILE), state.to_json());
    }
    let sys = app.sys.clone();
    let off = move |t: i64| sys.offset(t);
    app.sys
        .plan_ok_asks(&ow("ok_channel"), &plan(state, super::now(), &off));
}

/// Asks for what's needed (on Home's draw): the check, so a phone that was asked to plan has the newest.
pub fn ask_server(app: &App) {
    if super::rest::has(app, "ok-check") {
        let _ = super::get(app, super::care::OK_PATH);
    }
}

/// Opened from a notice (`imok:<when>`): the full-screen I'm OK, once for each notice.
pub fn opened(app: &Rc<App>, place: &str) {
    if !place.starts_with(PLACE) {
        return;
    }
    {
        let mut seen = app.admin.borrow_mut();
        if !seen.ok_places.insert(place.to_string()) {
            return;
        }
    }
    show(app);
}

/// The full-screen I'm OK.
pub fn show(app: &Rc<App>) {
    let Some(win) = app.w.upgrade() else { return };
    let check = app.admin.borrow().data.get(super::care::OK_PATH).cloned();
    let name = app
        .home
        .borrow()
        .hello
        .as_ref()
        .and_then(|h| h.pointer("/you/person/name"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let first = name.split_whitespace().next().unwrap_or("").to_string();
    let initials: String = name
        .split_whitespace()
        .filter_map(|x| x.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let told: Vec<String> = check
        .as_ref()
        .map(|c| {
            list(Some(c), "tell")
                .into_iter()
                .filter_map(|p| s(p, "name").map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let by = check
        .as_ref()
        .and_then(|c| s(c, "checkBy").map(str::to_string))
        .unwrap_or_else(|| "11:00".into());
    let ask_at = minutes_of(&by).map_or(9 * 60, |m| (m - 120).rem_euclid(24 * 60));
    let ask_words = super::care::time_words(&format!("{:02}:{:02}", ask_at / 60, ask_at % 60));
    let morning = {
        let now = super::now();
        (now + app.sys.offset(now)).rem_euclid(DAY) / MINUTE < 12 * 60
    };
    let greeting = if first.is_empty() {
        ow("ok_ask_title")
    } else if morning {
        ofill("ok_greeting", &[&first])
    } else {
        ofill("ok_greeting_later", &[&first])
    };
    win.set_imok_initials(initials.into());
    win.set_imok_greeting(greeting.into());
    win.set_imok_line(ofill("ok_screen_line", &[&and_list(&told)]).into());
    win.set_imok_next(ofill("ok_next", &[&ask_words]).into());
    win.set_imok_not_now(ow("ok_not_now").into());
    let answered = check.as_ref().is_some_and(|c| flag(c, "answeredToday"));
    win.set_imok_answered(
        if answered {
            done_words(&told)
        } else {
            String::new()
        }
        .into(),
    );
    {
        let mut a = app.admin.borrow_mut();
        if a.ok_from.is_none() {
            a.ok_from = Some(win.get_screen());
        }
    }
    win.set_screen(9);
}

fn done_words(told: &[String]) -> String {
    if told.len() == 1 {
        ofill("ok_done_one", &[&and_list(told)])
    } else {
        ofill("ok_done", &[&and_list(told)])
    }
}

/// I'm OK, tapped on the full screen: today's check is answered, then the button says who knows.
pub fn ok(app: &Rc<App>) {
    let told: Vec<String> = app
        .admin
        .borrow()
        .data
        .get(super::care::OK_PATH)
        .map(|c| {
            list(Some(c), "tell")
                .into_iter()
                .filter_map(|p| s(p, "name").map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    super::change(
        app,
        "POST",
        super::care::OK_ANSWER_PATH.into(),
        Some(json!({ "zone": app.sys.zone_id() })),
        &[super::care::OK_PATH],
        move |app, _| {
            if let Some(win) = app.w.upgrade() {
                win.set_imok_answered(done_words(&told).into());
            }
        },
    );
}

/// Back, or Not now: where it was opened from.
pub fn back(app: &Rc<App>) {
    let Some(win) = app.w.upgrade() else { return };
    let from = app.admin.borrow_mut().ok_from.take().unwrap_or(0);
    win.set_screen(if from == 9 { 0 } else { from });
}

/// The shell's reminder hook, with the app closed: plan the next days from the kept state.
#[cfg(target_os = "android")]
pub fn plan_again(
    dir: Option<std::path::PathBuf>,
    now: i64,
    offset: &dyn Fn(i64) -> i64,
) -> Vec<Ask> {
    let Some(text) = dir.and_then(|d| std::fs::read_to_string(d.join(STATE_FILE)).ok()) else {
        return Vec::new();
    };
    plan(&State::from_json(&text), now, offset)
}

/// The channel's name, for the hook.
#[cfg(target_os = "android")]
pub fn channel_name() -> String {
    ow("ok_channel")
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2030-01-10 00:00 UTC, and Melbourne's summer offset (+11 hours)
    const MIDNIGHT_UTC: i64 = 1_894_233_600_000;
    const AEDT: i64 = 11 * HOUR;

    fn state(by: &str, answered: Option<i64>) -> State {
        State {
            asks: true,
            by: by.into(),
            answered_day: answered,
            told: vec!["Ava".into(), "Sam".into()],
        }
    }

    #[test]
    fn words_are_there() {
        for (k, v) in WORDS {
            assert!(!v.is_empty(), "{k}");
        }
        assert_eq!(and_list(&["Ava".into()]), "Ava");
        assert_eq!(
            and_list(&["Ava".into(), "Sam".into(), "Mia".into()]),
            "Ava, Sam and Mia"
        );
    }

    #[test]
    fn asked_2_hours_then_1_hour_before_the_check_by_time() {
        let off = |_: i64| AEDT;
        // 7:00 am in Melbourne on the 10th
        let local_midnight = MIDNIGHT_UTC - AEDT;
        let now = local_midnight + 7 * HOUR;
        let asks = plan(&state("11:00", None), now, &off);
        let today = local_day(now, &off);
        let first: Vec<(String, i64)> = asks.iter().take(2).map(|a| (a.id.clone(), a.at)).collect();
        assert_eq!(
            first,
            vec![
                (format!("imok:ask:{today}"), local_midnight + 9 * HOUR),
                (format!("imok:remind:{today}"), local_midnight + 10 * HOUR),
            ]
        );
        assert_eq!(asks.len(), 2 * 3, "today and the next 2 days");
        assert_eq!(asks[0].text, "Tap to let Ava and Sam know you're OK");
        assert_eq!(
            asks[1].text,
            "If it isn't answered by 11:00 am, Ava and Sam will be told"
        );
        assert!(asks.iter().all(|a| a.open.starts_with(PLACE)));
    }

    #[test]
    fn answered_today_starts_tomorrow_and_past_ones_are_left_out() {
        let off = |_: i64| AEDT;
        let local_midnight = MIDNIGHT_UTC - AEDT;
        let today = local_day(local_midnight + HOUR, &off);
        // answered at 8:00: nothing more today
        let asks = plan(
            &state("11:00", Some(today)),
            local_midnight + 8 * HOUR,
            &off,
        );
        assert!(asks.iter().all(|a| !a.id.ends_with(&format!(":{today}"))));
        assert_eq!(
            asks.first().map(|a| a.at),
            Some(local_midnight + DAY + 9 * HOUR)
        );
        // 9:30 and not answered: only the reminder is still to come today
        let asks = plan(
            &state("11:00", None),
            local_midnight + 9 * HOUR + 30 * MINUTE,
            &off,
        );
        assert_eq!(
            asks.first().map(|a| a.id.clone()),
            Some(format!("imok:remind:{today}"))
        );
    }

    #[test]
    fn nothing_when_off_or_when_talk_asks() {
        let off = |_: i64| AEDT;
        let mut st = state("11:00", None);
        st.asks = false;
        assert!(plan(&st, MIDNIGHT_UTC, &off).is_empty());
        let check = json!({ "on": true, "checkBy": "11:00", "answeredToday": false, "tell": [{ "id": "a", "name": "Ava" }] });
        let talk = json!({ "phones": [{ "here": true, "canOk": true }, { "here": false, "canOk": false }] });
        assert!(
            !state_from(&check, Some(&talk), 1).asks,
            "this phone's Talk asks"
        );
        let other = json!({ "phones": [{ "here": true, "canOk": false }, { "here": false, "canOk": true }] });
        assert!(
            state_from(&check, Some(&other), 1).asks,
            "another phone's Talk doesn't count"
        );
        assert!(
            state_from(&check, None, 1).asks,
            "an older server: Connect asks"
        );
        let st = state_from(&check, None, 1);
        assert_eq!(State::from_json(&st.to_json()), st);
    }
}
