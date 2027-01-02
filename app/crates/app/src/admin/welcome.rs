//! The family member pack arriving (0.36.4, A15; design handover 2.1.0 §4.3, the redesign's page 32): the first time
//! a phone joins as someone an admin made with the new member pack (X18), it opens on "Welcome, Mia" with "Alex set
//! this phone up for you", their role, what was shared with them, and the apps the admin picked: Get for each one not
//! on the phone, Join for one that is. Add the Plenty store and get them adds the Plenty Apps F-Droid repo. Once for
//! each server; it's the hello's `you.pack` (`byName` and `shared` from servers 0.36.4 and later).

use std::rc::Rc;

use plenty_model::source::Ledger;
use plenty_sync::family;
use plenty_ui::settings::{Page, Row, Section};
use serde_json::Value;

use super::{action_with, open};
use crate::App;

/// The welcome page.
pub const PAGE: &str = "welcome";
/// Which server's welcome this phone has shown (once for each server).
const SHOWN: &str = "connect_app.welcome_pack";
/// The Plenty Apps F-Droid repo, as its README gives it to add.
const STORE: &str = "fdroidrepos://apps.plentysoftware.org/repo?fingerprint=DA44D65827E471D60B6237021C0DF362D208F990466E1C71A360FDCD469E2A87";

const WORDS: &[(&str, &str)] = &[
    ("title", "Welcome, %1$s"),
    ("by", "%1$s set this phone up for you"),
    ("by_none", "An admin set this phone up for you"),
    ("role", "Role"),
    ("shared", "Shared with you"),
    ("shared_none", "Nothing yet"),
    ("apps", "Apps for you"),
    ("get", "Get"),
    ("join", "Join"),
    ("here", "On this phone"),
    ("not_here", "From the Plenty store"),
    ("store", "Add the Plenty store and get them"),
    (
        "store_line",
        "Adds the Plenty Apps repo to F-Droid, then offers each app",
    ),
    ("done", "Done"),
];

fn ww(k: &str) -> String {
    WORDS
        .iter()
        .find(|(n, _)| *n == k)
        .map(|(_, v)| (*v).to_string())
        .unwrap_or_default()
}

fn hello(app: &App) -> Option<Value> {
    app.home.borrow().hello.clone()
}

/// The apps the admin picked: (key, package, name).
fn apps_for_you(h: &Value) -> Vec<(String, &'static str, String)> {
    h.pointer("/you/pack/apps")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .filter_map(|k| {
                    let pkg = crate::apps::package_of(k)?;
                    let name = family::find(pkg).map_or(k, |f| f.short);
                    Some((k.to_string(), pkg, format!("Plenty {name}")))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Whether the app `pkg` (its release package) is on this phone, as its release or (a debug build's) debug app.
fn installed(app: &App, pkg: &str) -> bool {
    app.sys
        .installed()
        .iter()
        .any(|(p, _)| family::app_id(p) == family::app_id(pkg))
}

/// After each hello: the first time this phone sees its member pack on this server, the welcome opens.
pub fn arrived(app: &Rc<App>) {
    let Some(h) = hello(app) else { return };
    if !h.pointer("/you/pack").is_some_and(Value::is_object) {
        return;
    }
    let Some(p) = app.phone.as_ref() else { return };
    let server = p.client.server_id().unwrap_or_default();
    let shown = Ledger::get(p.store.as_ref(), SHOWN).ok().flatten();
    if server.is_empty() || shown.as_deref() == Some(server.as_str()) {
        return;
    }
    let _ = Ledger::put(p.store.as_ref(), SHOWN, &server);
    open(app, PAGE.to_string());
}

/// The welcome page.
pub fn page(app: &App) -> Page {
    let h = hello(app).unwrap_or(Value::Null);
    let name = h
        .pointer("/you/person/name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let by = h
        .pointer("/you/pack/byName")
        .and_then(Value::as_str)
        .map_or_else(|| ww("by_none"), |b| ww("by").replace("%1$s", b));
    let role = plenty_ui::privacy_pages::role_name(plenty_sync::privacy::Role::of(
        h.pointer("/you/role")
            .and_then(Value::as_str)
            .unwrap_or("adult"),
    ));
    let shared: Vec<&str> = h
        .pointer("/you/pack/shared")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let apps: Vec<Row> = apps_for_you(&h)
        .into_iter()
        .map(|(_, pkg, name)| {
            let here = installed(app, pkg);
            action_with(
                name,
                "wl_app",
                None,
                Some(ww(if here { "join" } else { "get" })),
                false,
            )
            .lined(&ww(if here { "here" } else { "not_here" }))
        })
        .collect();
    let mut sections = vec![Section {
        label: None,
        rows: vec![
            Row::Fixed {
                title: ww("role"),
                info: None,
                value: role,
            },
            Row::Fixed {
                title: ww("shared"),
                info: None,
                value: if shared.is_empty() {
                    ww("shared_none")
                } else {
                    shared.join(", ")
                },
            },
        ],
    }];
    if !apps.is_empty() {
        sections.push(Section {
            label: Some(ww("apps")),
            rows: apps,
        });
        sections.push(Section {
            label: None,
            rows: vec![
                action_with(ww("store"), "wl_store", None, None, false).lined(&ww("store_line"))
            ],
        });
    }
    sections.push(Section {
        label: None,
        rows: vec![action_with(ww("done"), "wl_done", None, None, false)],
    });
    Page {
        id: PAGE.into(),
        title: ww("title").replace("%1$s", &name),
        description: by,
        sections,
    }
}

/// The person's initial for the header (the page's title starts with "Welcome").
pub fn initial(app: &App) -> String {
    hello(app)
        .and_then(|h| {
            h.pointer("/you/person/name")
                .and_then(Value::as_str)
                .and_then(|n| n.chars().next())
        })
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default()
}

/// A row was tapped: `r` is the app's place in Apps for you.
pub fn act(app: &Rc<App>, id: &str, r: usize) {
    match id {
        "wl_app" => {
            let Some(h) = hello(app) else { return };
            let Some((key, pkg, _)) = apps_for_you(&h).into_iter().nth(r) else {
                return;
            };
            if let Some(here) = crate::apps::installed_package(&app.sys.installed(), &key) {
                crate::apps::open(app, key, Some(here));
            } else {
                app.sys.install(pkg);
            }
        }
        "wl_store" => app.sys.open_link(STORE),
        "wl_done" => super::back(app),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_there() {
        for (k, v) in WORDS {
            assert!(!v.is_empty(), "{k}");
        }
        assert_eq!(ww("title").replace("%1$s", "Mia"), "Welcome, Mia");
        assert!(STORE.starts_with("fdroidrepos://apps.plentysoftware.org/repo?fingerprint="));
    }

    #[test]
    fn apps_come_from_the_pack() {
        let h = serde_json::json!({ "you": { "pack": { "apps": ["talk", "no-such-app"] } } });
        let got: Vec<String> = apps_for_you(&h).into_iter().map(|(k, _, _)| k).collect();
        let want: Vec<String> = crate::apps::package_of("talk")
            .map(|_| "talk".to_string())
            .into_iter()
            .collect();
        assert_eq!(got, want, "an app Core doesn't know is left out");
    }
}
