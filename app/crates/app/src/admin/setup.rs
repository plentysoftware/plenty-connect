//! Settings › Set-up, rerun (0.36.7, A14; K24; the redesign's page 41, on Plenty Core 0.35.4's `SetupRerunScreen`
//! and `plenty_ui::setup_steps`): every step of the server's set-up again, in its order, with today's values: What
//! you have, and New since you set up (each choice that came in a later Plenty Connect than the household's set-up).
//! It's a look, not a new start: Back and Next change nothing. A choice opens the page where it's changed (the web
//! page for the few that only it changes), and Back from there comes back to the same step.

use std::rc::Rc;

use plenty_ui::setup_steps::{Choice, Rerun, Step};
use serde_json::Value;

use super::{flag, get, list, rest, s, HEALTH_PATH, OVERVIEW};
use crate::App;

/// The rerun's screen.
pub const SCREEN: i32 = 12;
/// The household's region and defaults.
const HOUSEHOLD_PATH: &str = "/api/v1/web/household";
/// Calendars and contacts for other apps.
const DAV_PATH: &str = "/api/v1/web/dav";

/// What a choice opens that isn't an admin page: the People or Apps tab, or the web page (Sign in on a computer).
const TAB_PEOPLE: &str = "tab:people";
const TAB_APPS: &str = "tab:apps";
const WEB: &str = "scan_signin";

/// The Plenty Connect releases that brought set-up choices, and when each came out (UTC, ms): a household made
/// before a release's day was set up without what it brought.
const RELEASED: [(&str, i64); 2] = [
    ("0.36.0", 1_798_567_308_000), // 29 Dec 2026, 18:01 UTC
    ("0.36.2", 1_798_654_097_000), // 30 Dec 2026, 18:08 UTC
];
/// What a household made before every release in [`RELEASED`] was set up with.
const BEFORE: &str = "0.35.0";

const WORDS: &[(&str, &str)] = &[
    ("title", "Set-up"),
    ("household", "Your household"),
    ("name", "Household name"),
    ("admins", "Admins"),
    ("apps_step", "Which apps sync"),
    ("apps", "Apps on"),
    ("apps_on", "%1$s of %2$s on"),
    ("region_step", "Region"),
    ("region", "Region"),
    ("region_none", "None chosen yet"),
    ("away_step", "Away from home"),
    ("away", "Away address"),
    ("home", "Address at home"),
    ("not_set", "Not set"),
    ("instant", "Instant sync"),
    ("on", "On"),
    ("off", "Off"),
    ("instant_on", "On · %1$s listening"),
    ("backups_step", "Backups"),
    ("backups", "Backups"),
    ("offsite", "Off-site copy"),
    ("offsite_line", "A USB drive or a friend's Plenty Connect"),
    ("dav_step", "Calendars and contacts for other apps"),
    ("dav", "CalDAV and CardDAV"),
    ("signin_step", "Signing in to the web page"),
    ("signin_away", "Sign in from away from home"),
    ("two_step", "Two-step sign-in"),
    ("done_step", "Done"),
    ("defaults", "Household defaults"),
    ("defaults_none", "Each uses the device's own"),
    ("defaults_some", "%1$s set, the rest use the device's own"),
    ("loading", "Loading…"),
];

fn sw(name: &str) -> String {
    WORDS
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| (*v).to_string())
        .unwrap_or_default()
}

fn sfill(name: &str, values: &[&str]) -> String {
    let mut out = sw(name);
    for (i, v) in values.iter().enumerate() {
        out = out.replace(&format!("%{}$s", i + 1), v);
    }
    out
}

/// The version a household made at `made` (ms) was set up with: the newest release in [`RELEASED`] out by then;
/// "" when it isn't known (nothing is marked New).
pub fn set_up_with(made: Option<i64>) -> String {
    let Some(made) = made.filter(|m| *m > 0) else {
        return String::new();
    };
    RELEASED
        .iter()
        .rev()
        .find(|(_, at)| *at <= made)
        .map_or(BEFORE, |(v, _)| v)
        .to_string()
}

/// On or Off.
fn on_off(on: bool) -> String {
    sw(if on { "on" } else { "off" })
}

/// The household's region in words: each place's name from the server's list of countries.
fn region_words(h: &Value) -> String {
    let names: Vec<String> = list(Some(h), "region")
        .into_iter()
        .filter_map(|r| r.as_str().or_else(|| s(r, "code")))
        .map(|code| {
            let country = code.split('-').next().unwrap_or(code);
            list(Some(h), "countries")
                .into_iter()
                .find(|c| s(c, "code") == Some(country))
                .and_then(|c| s(c, "name"))
                .map_or_else(
                    || code.to_string(),
                    |n| {
                        if code.contains('-') {
                            format!("{n} ({code})")
                        } else {
                            n.to_string()
                        }
                    },
                )
        })
        .collect();
    if names.is_empty() {
        sw("region_none")
    } else {
        names.join(", ")
    }
}

/// How many household defaults an admin has set.
fn defaults_words(h: &Value) -> String {
    let set = h.get("defaults").and_then(Value::as_object).map_or(0, |d| {
        d.values().filter(|v| v.as_str() != Some("device")).count()
    });
    if set == 0 {
        sw("defaults_none")
    } else {
        sfill("defaults_some", &[&set.to_string()])
    }
}

/// Every step with today's values, from what the server has said (`None` for what hasn't come yet).
pub fn steps_from(
    o: Option<&Value>,
    health: Option<&Value>,
    household: Option<&Value>,
    dav: Option<Option<&Value>>,
    backups: Option<String>,
) -> Vec<Step> {
    let loading = sw("loading");
    let c = |id: &str, title: &str, value: String, since: &str| {
        Choice::new(id, &sw(title), &value, since)
    };
    let (house, admins, apps, away, home, signin, two) = match o {
        Some(o) => {
            let admins: Vec<&str> = list(Some(o), "people")
                .into_iter()
                .filter(|p| flag(p, "admin"))
                .filter_map(|p| s(p, "name"))
                .collect();
            let all = list(Some(o), "apps");
            let on = all.iter().filter(|a| flag(a, "on")).count();
            let addr = |k: &str| {
                o.pointer(&format!("/addresses/{k}"))
                    .and_then(Value::as_str)
                    .filter(|a| !a.is_empty())
                    .map_or_else(|| sw("not_set"), str::to_string)
            };
            (
                s(o, "house").unwrap_or("").to_string(),
                admins.join(", "),
                sfill("apps_on", &[&on.to_string(), &all.len().to_string()]),
                addr("away"),
                addr("home"),
                on_off(flag(o, "signInAway")),
                on_off(o.pointer("/twoStep/on").and_then(Value::as_bool) == Some(true)),
            )
        }
        None => (
            loading.clone(),
            loading.clone(),
            loading.clone(),
            loading.clone(),
            loading.clone(),
            loading.clone(),
            loading.clone(),
        ),
    };
    let instant = health.map_or_else(
        || loading.clone(),
        |h| {
            if h.pointer("/push/on").and_then(Value::as_bool) == Some(true) {
                let n = h
                    .pointer("/push/listening")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                sfill("instant_on", &[&n.to_string()])
            } else {
                on_off(false)
            }
        },
    );
    let (region, defaults) = household.map_or_else(
        || (loading.clone(), loading.clone()),
        |h| (region_words(h), defaults_words(h)),
    );
    let mut out = vec![
        Step::new(
            &sw("household"),
            vec![
                c("name", "name", house, ""),
                c("admins", "admins", admins, ""),
            ],
        ),
        Step::new(&sw("apps_step"), vec![c("apps", "apps", apps, "")]),
        Step::new(
            &sw("region_step"),
            vec![c("region", "region", region, "0.36.0")],
        ),
        Step::new(
            &sw("away_step"),
            vec![
                c("away", "away", away, ""),
                c("home", "home", home, ""),
                c("instant", "instant", instant, "0.36.0"),
            ],
        ),
        Step::new(
            &sw("backups_step"),
            vec![
                c(
                    "backups",
                    "backups",
                    backups.unwrap_or_else(|| loading.clone()),
                    "",
                ),
                c("offsite", "offsite", sw("offsite_line"), "0.36.2"),
            ],
        ),
    ];
    // only a server with calendars and contacts for other apps has this step
    if let Some(d) = dav {
        let value = d.map_or_else(|| loading.clone(), |d| on_off(flag(d, "on")));
        out.push(Step::new(
            &sw("dav_step"),
            vec![c("dav", "dav", value, "0.36.2")],
        ));
    }
    out.push(Step::new(
        &sw("signin_step"),
        vec![
            c("signin_away", "signin_away", signin, ""),
            c("two_step", "two_step", two, ""),
        ],
    ));
    out.push(Step::new(
        &sw("done_step"),
        vec![c("defaults", "defaults", defaults, "0.36.0")],
    ));
    out
}

/// What a choice opens: an admin page, a tab, or the web page.
pub fn opens(id: &str, away_guide: bool) -> &'static str {
    match id {
        "admins" => TAB_PEOPLE,
        "apps" => TAB_APPS,
        "away" if away_guide => rest::more::AWAY,
        "away" | "home" => super::ADDRESSES,
        "instant" => super::health::INSTANT,
        "backups" | "offsite" => super::BACKUPS,
        "dav" => rest::more::DAV,
        "signin_away" | "two_step" => super::SERVER_SETTINGS,
        _ => WEB,
    }
}

/// The steps as they are now, from what's loaded (asking for what isn't; the page redraws as it comes).
fn steps(app: &App) -> (Vec<Step>, String) {
    let o = get(app, OVERVIEW);
    let health = get(app, HEALTH_PATH);
    let household = get(app, HOUSEHOLD_PATH);
    let dav = rest::has(app, "dav").then(|| get(app, DAV_PATH));
    let backups = super::health::backups_line(app);
    let made = o
        .as_ref()
        .and_then(|o| o.get("made"))
        .and_then(Value::as_i64);
    let steps = steps_from(
        o.as_ref(),
        health.as_ref(),
        household.as_ref(),
        dav.as_ref().map(Option::as_ref),
        backups,
    );
    (steps, set_up_with(made))
}

/// The Settings row: "Set-up", "Walk through every option again. Changes nothing".
pub fn row_words() -> (String, String) {
    plenty_ui::setup_steps::row_words()
}

fn shown(list: Vec<&Choice>, new: bool) -> slint::ModelRc<crate::SetupChoice> {
    let rows: Vec<crate::SetupChoice> = list
        .into_iter()
        .map(|c| crate::SetupChoice {
            title: c.title.as_str().into(),
            value: c.value.as_str().into(),
            new,
        })
        .collect();
    slint::ModelRc::new(slint::VecModel::from(rows))
}

/// Draws the step showing, with today's values.
pub fn draw(app: &App) {
    let Some(win) = app.w.upgrade() else { return };
    let (steps, with) = steps(app);
    let at = app.admin.borrow().rerun_at;
    let mut r = Rerun::new(steps, &with);
    r.at = at.min(r.steps.len().saturating_sub(1));
    win.set_sr_title(sw("title").into());
    win.set_sr_step(i32::try_from(r.at + 1).unwrap_or(1));
    win.set_sr_steps(i32::try_from(r.steps.len()).unwrap_or(1));
    win.set_sr_step_words(r.step_words().into());
    win.set_sr_spoken(r.spoken().into());
    win.set_sr_have(shown(r.have(), false));
    win.set_sr_new(shown(r.new_since(), true));
    win.set_sr_next_label(r.next_label().into());
}

/// Opens the rerun at its first step, from Settings.
pub fn open(app: &Rc<App>) {
    {
        let mut a = app.admin.borrow_mut();
        a.rerun_at = 0;
        a.rerun_open = true;
    }
    app.settings.borrow_mut().open = false;
    draw(app);
    if let Some(win) = app.w.upgrade() {
        win.set_back_to_rerun(false);
        win.set_screen(SCREEN);
    }
}

/// Leaves the rerun, back to Settings.
fn leave(app: &Rc<App>) {
    app.admin.borrow_mut().rerun_open = false;
    app.settings.borrow_mut().open = true;
    crate::settings::draw(app);
    if let Some(win) = app.w.upgrade() {
        win.set_screen(1);
    }
}

/// Back and Next, a choice opened, or leaving: `what` is "back", "next", "have", "new" or "leave", `i` the choice.
pub fn pressed(app: &Rc<App>, what: &str, i: usize) {
    let (steps, with) = steps(app);
    let mut r = Rerun::new(steps, &with);
    r.at = app
        .admin
        .borrow()
        .rerun_at
        .min(r.steps.len().saturating_sub(1));
    match what {
        "next" => {
            if r.next_step() {
                app.admin.borrow_mut().rerun_at = r.at;
                draw(app);
            } else {
                leave(app);
            }
        }
        "back" => {
            if r.back_step() {
                app.admin.borrow_mut().rerun_at = r.at;
                draw(app);
            } else {
                leave(app);
            }
        }
        // Back on the People or Apps tab a choice opened: the same step again
        "return" => {
            app.admin.borrow_mut().rerun_open = true;
            app.settings.borrow_mut().open = false;
            draw(app);
            if let Some(win) = app.w.upgrade() {
                win.set_screen(SCREEN);
            }
        }
        "have" | "new" => {
            let list = if what == "have" {
                r.have()
            } else {
                r.new_since()
            };
            let Some(id) = list.get(i).map(|c| c.id.clone()) else {
                return;
            };
            open_choice(app, opens(&id, rest::has(app, "away-guide")));
        }
        _ => leave(app),
    }
}

/// Opens what a choice opens; Back from an admin page comes back to the rerun's step.
fn open_choice(app: &Rc<App>, to: &str) {
    match to {
        TAB_PEOPLE | TAB_APPS => {
            app.admin.borrow_mut().rerun_open = false;
            app.settings.borrow_mut().open = false;
            if let Some(win) = app.w.upgrade() {
                win.set_tab(if to == TAB_PEOPLE { 2 } else { 1 });
                // Back on the tab comes back to this step (the window counts it as one more page)
                win.set_back_to_rerun(true);
                win.set_screen(0);
            }
            super::draw_tabs(app);
        }
        WEB => super::tab_row(app, WEB),
        page => {
            app.admin.borrow_mut().back_to_rerun = true;
            super::open(app, page.to_string());
        }
    }
}

/// Back from the last admin page a choice opened: the rerun again, at the same step.
pub fn back_here(app: &Rc<App>) -> bool {
    if !std::mem::take(&mut app.admin.borrow_mut().back_to_rerun) {
        return false;
    }
    draw(app);
    if let Some(win) = app.w.upgrade() {
        win.set_screen(SCREEN);
    }
    true
}

/// Something the rerun shows has come from the server: redraw it while it's showing.
pub fn arrived(app: &App, key: &str) {
    let showing =
        app.admin.borrow().rerun_open && app.w.upgrade().is_some_and(|w| w.get_screen() == SCREEN);
    if showing && [OVERVIEW, HEALTH_PATH, HOUSEHOLD_PATH, DAV_PATH].contains(&key) {
        draw(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn words_are_there() {
        for (k, v) in WORDS {
            assert!(!v.is_empty(), "{k}");
        }
        let (row, line) = row_words();
        assert!(!row.is_empty() && !line.is_empty());
    }

    #[test]
    fn what_came_since_the_household_was_set_up_is_new() {
        assert_eq!(set_up_with(None), "", "not known: nothing is marked New");
        assert_eq!(set_up_with(Some(1_798_000_000_000)), "0.35.0");
        assert_eq!(set_up_with(Some(1_798_600_000_000)), "0.36.0");
        assert_eq!(set_up_with(Some(1_799_000_000_000)), "0.36.2");
        let o = json!({
            "house": "The Testers (made up)",
            "people": [{ "name": "Alex Tester", "admin": true }, { "name": "Sam Example", "admin": false }],
            "apps": [{ "key": "talk", "on": true }, { "key": "notes", "on": false }],
            "addresses": { "away": "https://connect.example.org", "home": null },
            "signInAway": true,
            "twoStep": { "on": false },
        });
        let health = json!({ "push": { "on": true, "listening": 3 } });
        let house = json!({ "region": ["AU-QLD"], "countries": [{ "code": "AU", "name": "Australia" }], "defaults": { "units": "metric", "theme": "device" } });
        let steps = steps_from(
            Some(&o),
            Some(&health),
            Some(&house),
            Some(Some(&json!({ "on": false }))),
            Some("Yesterday".into()),
        );
        assert_eq!(steps.len(), 8, "eight steps, as the set-up has");
        let mut r = Rerun::new(steps, &set_up_with(Some(1_798_600_000_000)));
        assert_eq!(r.have()[0].value, "The Testers (made up)");
        assert_eq!(r.have()[1].value, "Alex Tester", "only admins");
        assert!(r.next_step());
        assert_eq!(r.have()[0].value, "1 of 2 on");
        assert!(r.next_step());
        assert_eq!(
            r.have()[0].value,
            "Australia (AU-QLD)",
            "region came in 0.36.0, before this set-up"
        );
        assert!(r.next_step());
        assert_eq!(r.have()[0].value, "https://connect.example.org");
        assert_eq!(r.have()[1].value, "Not set");
        assert!(r.next_step());
        assert_eq!(
            r.new_since()[0].title,
            "Off-site copy",
            "0.36.2 came after a 0.36.0 set-up"
        );
        assert!(r.next_step());
        assert_eq!(r.new_since()[0].value, "Off");
        assert!(r.next_step());
        assert_eq!(r.have()[0].value, "On");
        assert!(r.next_step());
        assert_eq!(r.have()[0].value, "1 set, the rest use the device's own");
        assert!(!r.next_step(), "Done leaves");
        // a server without calendars and contacts for other apps has seven steps
        assert_eq!(steps_from(None, None, None, None, None).len(), 7);
    }

    #[test]
    fn each_choice_opens_where_it_is_changed() {
        assert_eq!(opens("away", true), rest::more::AWAY);
        assert_eq!(opens("away", false), super::super::ADDRESSES);
        assert_eq!(opens("admins", true), TAB_PEOPLE);
        assert_eq!(opens("region", true), WEB);
        assert_eq!(opens("dav", true), rest::more::DAV);
    }
}
