//! Plenty Refuel's admin pages (Declan's answer R2: keys set server-wide, on the web page and here, like Home
//! Assistant): the states, each with Refuel's own outline and step-by-step how-to (the server sends the words, the
//! same as the app's Fuel data pages), the schedule and history, the chargers and Home Assistant's sensors. The same
//! routes as the web page (`/api/v1/web/refuel`); keys go to the server and never come back, only whether one is set.

use std::rc::Rc;

use plenty_ui::settings::{Page, Row, Value as V};
use serde_json::{json, Value};

use plenty_ui::settings::Section;

use super::{action_with, call, change, draw, form, get, note, page_row, s, value_row, waiting};
use crate::dialog::{self, Field};
use crate::words::w;
use crate::App;

/// The Refuel page.
pub const PAGE: &str = "refuel";
/// A state's page ("refuelstate:qld").
pub const STATE: &str = "refuelstate:";
const PATH: &str = "/api/v1/web/refuel";

/// The fuels Home Assistant's sensors can be for: (switch key, fuel id, name).
const FUELS: [(&str, &str, &str); 8] = [
    ("refuel_fuel_u91", "u91", "U91"),
    ("refuel_fuel_e10", "e10", "E10"),
    ("refuel_fuel_u95", "u95", "U95"),
    ("refuel_fuel_u98", "u98", "U98"),
    ("refuel_fuel_diesel", "diesel", "Diesel"),
    (
        "refuel_fuel_premium_diesel",
        "premium_diesel",
        "Premium diesel",
    ),
    ("refuel_fuel_lpg", "lpg", "LPG"),
    ("refuel_fuel_e85", "e85", "E85"),
];

/// This page's own words.
const WORDS: &[(&str, &str)] = &[
    ("title", "Refuel"),
    ("desc", "Fuel prices and chargers for the household"),
    ("states", "Fuel prices by state"),
    ("schedule", "Schedule and history"),
    ("interval", "Check prices"),
    ("interval_info", "Western Australia and Victoria are checked once a day: WA sets its prices once a day, and Victoria's are a day old."),
    ("history", "Keep price history"),
    ("history_info", "Only changes are kept. It's the server's, not anyone's storage."),
    ("until_deleted", "Until deleted"),
    ("months", "%1$s months"),
    ("every", "Every %1$s minutes"),
    ("refresh", "Get prices now"),
    ("nsw_calls", "NSW calls this month"),
    ("nsw_used", "%1$s of %2$s"),
    ("chargers", "Chargers"),
    ("chargers_on", "Keep a charger list for the household"),
    ("chargers_info", "Every charger location from OpenStreetMap, Open Charge Map and the government lists, merged once a week"),
    ("chargers_count", "%1$s chargers · updated %2$s"),
    ("osm", "OpenStreetMap"),
    ("osm_info", "No key needed. The server asks once a week for everyone"),
    ("gov", "Government charger lists"),
    ("gov_info", "Queensland, New South Wales and Victoria"),
    ("ocm", "Open Charge Map key"),
    ("ocm_help", "Optional. From your own Open Charge Map account: My Profile, My Apps."),
    ("ocm_open", "Open Open Charge Map"),
    ("ocm_off", "Take the Open Charge Map key off"),
    ("chargers_now", "Get chargers now"),
    ("ha", "Home Assistant"),
    ("ha_on", "Cheapest-price sensors"),
    ("ha_on_info", "The cheapest price near each person's Home and Work, for people who turn on Show in Home Assistant in Plenty Refuel"),
    ("ha_link", "Link Home Assistant first (Server, Home Assistant). Then the cheapest price near Home and Work can show in it."),
    ("ha_km", "Within"),
    ("km", "%1$s km"),
    ("ha_fuels", "Fuels"),
    ("steps", "How to get it, step by step"),
    ("set_key", "Add the key"),
    ("change_key", "Change the key"),
    ("key_off", "Take the key off"),
    ("key_off_sure", "The server stops getting its prices. Prices already here stay until they're old."),
    ("get_prices", "Get these prices"),
    ("checked", "Checked %1$s"),
    ("once_a_day", "once a day"),
    ("every_short", "every %1$s minutes"),
    ("live", "%1$s stations · updated %2$s"),
    ("save", "Save"),
    ("not_yet", "not yet"),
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

/// Whether a page is one of these.
pub fn owns(page: &str) -> bool {
    page == PAGE || page.starts_with(STATE)
}

fn on(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

fn int(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}

fn when(ms: Option<i64>) -> String {
    ms.map_or_else(|| rw("not_yet"), |m| super::ago(Some(m)))
}

fn state_of(data: &Value, id: &str) -> Option<Value> {
    data.get("states")?
        .as_array()?
        .iter()
        .find(|x| s(x, "id") == Some(id))
        .cloned()
}

fn every(m: i64) -> String {
    if m >= 1440 {
        rw("once_a_day")
    } else {
        rfill("every_short", &[&m.to_string()])
    }
}

/// The Refuel page.
pub fn page(app: &App) -> Page {
    let sections = match get(app, PATH) {
        None => waiting(app, PATH),
        Some(d) => {
            let states: Vec<Row> = d
                .get("states")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|x| {
                    let status = s(x, "statusWords").unwrap_or("");
                    let line = if s(x, "status") == Some("live") {
                        rfill(
                            "live",
                            &[
                                &int(x, "stations").to_string(),
                                &when(x.get("lastOk").and_then(Value::as_i64)),
                            ],
                        )
                    } else {
                        s(x, "line").unwrap_or("").to_string()
                    };
                    page_row(
                        s(x, "name").unwrap_or("").to_string(),
                        "key",
                        format!("{STATE}{}", s(x, "id").unwrap_or("")),
                        Some(format!("{status} · {line}")),
                    )
                })
                .collect();
            let interval = int(&d, "interval");
            let months = int(&d, "historyMonths");
            let nsw = d.get("nsw").cloned().unwrap_or(Value::Null);
            let mut schedule = vec![
                Row::Choice {
                    title: rw("interval"),
                    info: Some(rw("interval_info")),
                    key: "refuel_interval",
                    options: [15, 30, 60]
                        .iter()
                        .map(|m| (V::Int(*m), rfill("every", &[&m.to_string()])))
                        .collect(),
                    chosen: V::Int(interval),
                },
                Row::Choice {
                    title: rw("history"),
                    info: Some(rw("history_info")),
                    key: "refuel_history",
                    options: [3, 6, 12, 24, 60, 0]
                        .iter()
                        .map(|m| {
                            (
                                V::Int(*m),
                                if *m == 0 {
                                    rw("until_deleted")
                                } else {
                                    rfill("months", &[&m.to_string()])
                                },
                            )
                        })
                        .collect(),
                    chosen: V::Int(months),
                },
                action_with(rw("refresh"), "refuel_refresh", None, None, false),
            ];
            if int(&nsw, "used") > 0 {
                schedule.push(value_row(
                    rw("nsw_calls"),
                    rfill(
                        "nsw_used",
                        &[
                            &int(&nsw, "used").to_string(),
                            &int(&nsw, "limit").to_string(),
                        ],
                    ),
                ));
            }
            if let Some(line) = s(&nsw, "line") {
                schedule.push(Row::Note {
                    text: line.to_string(),
                });
            }
            let ch = d.get("chargers").cloned().unwrap_or(Value::Null);
            let mut chargers = vec![Row::Toggle {
                title: rw("chargers_on"),
                info: None,
                key: "refuel_ch_on",
                on: on(&ch, "on"),
                summary: Some(if on(&ch, "on") {
                    rfill(
                        "chargers_count",
                        &[
                            &int(&ch, "count").to_string(),
                            &when(ch.get("lastOk").and_then(Value::as_i64)),
                        ],
                    )
                } else {
                    rw("chargers_info")
                }),
            }];
            if on(&ch, "on") {
                chargers.push(Row::Toggle {
                    title: rw("osm"),
                    info: None,
                    key: "refuel_ch_osm",
                    on: on(&ch, "osm"),
                    summary: Some(rw("osm_info")),
                });
                chargers.push(Row::Toggle {
                    title: rw("gov"),
                    info: None,
                    key: "refuel_ch_gov",
                    on: on(&ch, "gov"),
                    summary: Some(rw("gov_info")),
                });
                if let Some(e) = s(&ch, "error") {
                    chargers.push(Row::Note {
                        text: e.to_string(),
                    });
                }
                let steps: Vec<String> = ch
                    .get("ocmSteps")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .enumerate()
                            .map(|(i, t)| format!("{}. {t}", i + 1))
                            .collect()
                    })
                    .unwrap_or_default();
                chargers.push(Row::Note {
                    text: steps.join("\n"),
                });
                chargers.push(action_with(
                    rw("ocm_open"),
                    "refuel_ocm_open",
                    None,
                    None,
                    false,
                ));
                chargers.push(action_with(
                    rw("ocm"),
                    "refuel_ocm",
                    None,
                    Some(
                        w(if on(&ch, "ocmKeySet") {
                            "cn_key_set"
                        } else {
                            "cn_key_not_set"
                        })
                        .into(),
                    ),
                    false,
                ));
                if on(&ch, "ocmKeySet") {
                    chargers.push(action_with(
                        rw("ocm_off"),
                        "refuel_ocm_off",
                        None,
                        None,
                        true,
                    ));
                }
                chargers.push(action_with(
                    rw("chargers_now"),
                    "refuel_chargers_now",
                    None,
                    None,
                    false,
                ));
            }
            let ha = d.get("ha").cloned().unwrap_or(Value::Null);
            let mut sensors = Vec::new();
            if !on(&ha, "linked") {
                sensors.push(Row::Note {
                    text: rw("ha_link"),
                });
            } else {
                sensors.push(Row::Toggle {
                    title: rw("ha_on"),
                    info: None,
                    key: "refuel_ha_on",
                    on: on(&ha, "on"),
                    summary: Some(rw("ha_on_info")),
                });
                if on(&ha, "on") {
                    #[allow(clippy::cast_possible_truncation)]
                    let km = ha.get("km").and_then(Value::as_f64).unwrap_or(5.0).round() as i64;
                    sensors.push(Row::Choice {
                        title: rw("ha_km"),
                        info: None,
                        key: "refuel_km",
                        options: [2, 5, 10, 20]
                            .iter()
                            .map(|k| (V::Int(*k), rfill("km", &[&k.to_string()])))
                            .collect(),
                        chosen: V::Int(km),
                    });
                    let picked: Vec<&str> = ha
                        .get("fuels")
                        .and_then(Value::as_array)
                        .map(|a| a.iter().filter_map(Value::as_str).collect())
                        .unwrap_or_default();
                    for (key, id, name) in FUELS {
                        sensors.push(Row::Toggle {
                            title: name.into(),
                            info: None,
                            key,
                            on: picked.contains(&id),
                            summary: None,
                        });
                    }
                }
            }
            vec![
                note(s(&d, "footer").unwrap_or("").to_string()),
                Section {
                    label: Some(rw("states")),
                    rows: states,
                },
                Section {
                    label: Some(rw("schedule")),
                    rows: schedule,
                },
                Section {
                    label: Some(rw("chargers")),
                    rows: chargers,
                },
                Section {
                    label: Some(rw("ha")),
                    rows: sensors,
                },
            ]
        }
    };
    Page {
        id: PAGE.into(),
        title: rw("title"),
        description: rw("desc"),
        sections,
    }
}

/// One state's page: what it gives, the steps, the sign-up page, the key and its switch, the credit.
pub fn state_page(app: &App, id: &str) -> Page {
    let Some(d) = get(app, PATH) else {
        return Page {
            id: format!("{STATE}{id}"),
            title: rw("title"),
            description: String::new(),
            sections: waiting(app, PATH),
        };
    };
    let x = state_of(&d, id).unwrap_or(Value::Null);
    let mut top: Vec<Row> = Vec::new();
    if s(&x, "status") == Some("error") {
        if let Some(e) = s(&x, "error") {
            top.push(Row::Note {
                text: e.to_string(),
            });
        }
    }
    for t in x
        .get("outline")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
    {
        if let Some(t) = t.as_str() {
            top.push(Row::Note {
                text: t.to_string(),
            });
        }
    }
    let steps: Vec<Row> = x
        .get("steps")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .enumerate()
                .map(|(i, t)| Row::Note {
                    text: format!("{}. {t}", i + 1),
                })
                .collect()
        })
        .unwrap_or_default();
    let has_fields = x
        .get("fields")
        .and_then(Value::as_array)
        .is_some_and(|f| !f.is_empty());
    let set = on(&x, "set");
    let mut key_rows = vec![action_with(
        s(&x, "signupWords").unwrap_or("").to_string(),
        "refuel_signup",
        None,
        None,
        false,
    )];
    if has_fields {
        key_rows.push(action_with(
            rw(if set { "change_key" } else { "set_key" }),
            "refuel_key",
            None,
            Some(w(if set { "cn_key_set" } else { "cn_key_not_set" }).into()),
            false,
        ));
        if set {
            key_rows.push(action_with(
                rw("key_off"),
                "refuel_key_off",
                None,
                None,
                true,
            ));
        }
    }
    if id == "wa" || (set && has_fields) {
        key_rows.push(Row::Toggle {
            title: rw("get_prices"),
            info: None,
            key: "refuel_state_on",
            on: on(&x, "on"),
            summary: Some(rfill("checked", &[&every(int(&x, "every"))])),
        });
    }
    let mut sections = vec![Section {
        label: None,
        rows: top,
    }];
    if !steps.is_empty() {
        sections.push(Section {
            label: Some(rw("steps")),
            rows: steps,
        });
    }
    sections.push(Section {
        label: None,
        rows: key_rows,
    });
    sections.push(note(s(&x, "credit").unwrap_or("").to_string()));
    Page {
        id: format!("{STATE}{id}"),
        title: s(&x, "name").unwrap_or("").to_string(),
        description: format!(
            "{} · {}",
            s(&x, "statusWords").unwrap_or(""),
            s(&x, "line").unwrap_or("")
        ),
        sections,
    }
}

fn patch(app: &Rc<App>, body: Value) {
    change(app, "PATCH", PATH.into(), Some(body), &[PATH], |_, _| {});
}

/// An action row on these pages.
pub fn act(app: &Rc<App>, page: &str, id: &str) {
    let data = get(app, PATH).unwrap_or(Value::Null);
    match (page.strip_prefix(STATE), id) {
        (None, "refuel_refresh") => change(
            app,
            "POST",
            format!("{PATH}/refresh"),
            Some(json!({})),
            &[PATH],
            |_, _| {},
        ),
        (None, "refuel_chargers_now") => change(
            app,
            "POST",
            format!("{PATH}/refresh"),
            Some(json!({ "chargers": true })),
            &[PATH],
            |_, _| {},
        ),
        (None, "refuel_ocm_open") => {
            if let Some(u) = data.pointer("/chargers/ocmSignup").and_then(Value::as_str) {
                app.sys.open_link(u);
            }
        }
        (None, "refuel_ocm") => form(
            app,
            rw("ocm"),
            None,
            vec![Field {
                help: rw("ocm_help"),
                secret: true,
                ..Field::new("ocmKey", rw("ocm"))
            }],
            rw("save"),
            call("PATCH", PATH.into(), &[PATH]),
            |v| json!({ "chargers": { "ocmKey": v.first() } }),
            |_, _| {},
        ),
        (None, "refuel_ocm_off") => patch(app, json!({ "chargers": { "ocmKey": "" } })),
        (Some(st), "refuel_signup") => {
            if let Some(u) = state_of(&data, st).and_then(|x| s(&x, "signup").map(str::to_string)) {
                app.sys.open_link(&u);
            }
        }
        (Some(st), "refuel_key") => {
            let x = state_of(&data, st).unwrap_or(Value::Null);
            let fields: Vec<Field> = x
                .get("fields")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|f| {
                    let key: &'static str = if s(f, "name") == Some("secret") {
                        "secret"
                    } else {
                        "key"
                    };
                    Field {
                        secret: true,
                        ..Field::new(key, s(f, "label").unwrap_or("").to_string())
                    }
                })
                .collect();
            let names: Vec<&'static str> = fields.iter().map(|f| f.key).collect();
            form(
                app,
                s(&x, "name").unwrap_or("").to_string(),
                None,
                fields,
                rw("save"),
                call("PUT", format!("{PATH}/states/{st}"), &[PATH]),
                move |v| {
                    let mut o = serde_json::Map::new();
                    for (k, val) in names.iter().zip(v) {
                        o.insert((*k).to_string(), json!(val));
                    }
                    Value::Object(o)
                },
                |_, _| {},
            );
        }
        (Some(st), "refuel_key_off") => {
            let x = state_of(&data, st).unwrap_or(Value::Null);
            let body: serde_json::Map<String, Value> = x
                .get("fields")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|f| s(f, "name").map(|n| (n.to_string(), json!(""))))
                        .collect()
                })
                .unwrap_or_default();
            let path = format!("{PATH}/states/{st}");
            dialog::ask(
                app,
                rw("key_off"),
                rw("key_off_sure"),
                rw("key_off"),
                true,
                move |app| {
                    change(
                        app,
                        "PUT",
                        path,
                        Some(Value::Object(body)),
                        &[PATH],
                        |_, _| {},
                    )
                },
                |_| {},
            );
        }
        _ => {}
    }
}

/// A switch on these pages.
pub fn toggled(app: &Rc<App>, page: &str, key: &str, now_on: bool) {
    if let Some(st) = page.strip_prefix(STATE) {
        if key == "refuel_state_on" {
            change(
                app,
                "PUT",
                format!("{PATH}/states/{st}"),
                Some(json!({ "on": now_on })),
                &[PATH],
                |_, _| {},
            );
        }
        return;
    }
    match key {
        "refuel_ch_on" => patch(app, json!({ "chargers": { "on": now_on } })),
        "refuel_ch_osm" => patch(app, json!({ "chargers": { "osm": now_on } })),
        "refuel_ch_gov" => patch(app, json!({ "chargers": { "gov": now_on } })),
        "refuel_ha_on" => patch(app, json!({ "ha": { "on": now_on } })),
        _ => {
            let Some((_, fuel, _)) = FUELS.iter().find(|(k, _, _)| *k == key) else {
                draw(app);
                return;
            };
            let data = get(app, PATH).unwrap_or(Value::Null);
            let mut fuels: Vec<String> = data
                .pointer("/ha/fuels")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .filter(|f| f != fuel)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            if now_on {
                fuels.push((*fuel).to_string());
            }
            patch(app, json!({ "ha": { "fuels": fuels } }));
        }
    }
}

/// A choice row on these pages; `false` when the key isn't one of them.
pub fn chose(app: &Rc<App>, key: &str, v: &V) -> bool {
    let V::Int(n) = v else { return false };
    match key {
        "refuel_interval" => patch(app, json!({ "interval": n })),
        "refuel_history" => patch(app, json!({ "historyMonths": n })),
        "refuel_km" => patch(app, json!({ "ha": { "km": n } })),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_used_is_there() {
        let src = include_str!("refuel.rs");
        for call in ["rw(\"", "rfill(\""] {
            for part in src.split(call).skip(1) {
                let name = part.split('"').next().unwrap_or_default();
                if name == "name" || name.is_empty() {
                    continue;
                }
                assert!(!rw(name).is_empty(), "no word for {name}");
            }
        }
        assert!(owns("refuelstate:qld") && owns(PAGE) && !owns("plants"));
    }
}
