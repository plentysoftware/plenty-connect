//! Getting your things (0.36.7, A23; the redesign's §4.4, on Plenty Core 0.35.4's join-progress hook): after Join
//! all my apps, one progress card over every Plenty app's first pull ("3 of 4 apps joined", "1,204 of 1,330
//! things", "About 20 s left") and each app's own line ("Joined · 212 contacts", "Installing… joins by itself").
//! Each app is asked through its door (`state`) every 2 seconds while the page shows; the apps keep running their
//! pulls by themselves, so leaving the page changes nothing. Done goes Home.

use std::rc::Rc;
use std::time::Instant;

use plenty_sync::family;
use plenty_sync::join_progress::{app_join, joining, AppJoin};
use plenty_ui::joining::{app_line, card, page_words};

use crate::{later, App, MainRow};

/// The page's screen.
pub const SCREEN: i32 = 13;
/// How often each app is asked while the page shows.
const EVERY_MS: u64 = 2_000;
/// How long the page keeps asking at most (the apps carry on by themselves).
const AT_MOST_MS: u128 = 10 * 60_000;

/// What the page knows: each app (package, name) and where it is, and when it opened.
#[derive(Default)]
pub struct Getting {
    apps: Vec<(String, String, AppJoin)>,
    since: Option<Instant>,
    asking: bool,
}

/// Each app's own noun for what comes down ("contact", "contacts"); "thing" for the rest.
pub fn nouns(key: &str) -> (&'static str, &'static str) {
    match key {
        "talk" => ("contact", "contacts"),
        "calendar" => ("event", "events"),
        "notes" => ("note", "notes"),
        "todo" => ("list", "lists"),
        "bookmarks" => ("bookmark", "bookmarks"),
        "gallery" => ("photo", "photos"),
        "files" => ("file", "files"),
        "find" => ("place", "places"),
        "recipes" => ("recipe", "recipes"),
        _ => ("thing", "things"),
    }
}

/// The apps to show: every Plenty app on the phone (Connect itself isn't), then the apps the member pack offered
/// that aren't here yet.
pub fn apps_for(here: &[(String, String)], offered: &[String]) -> Vec<(String, String, AppJoin)> {
    let mut out: Vec<(String, String, AppJoin)> = here
        .iter()
        .filter(|(p, _)| family::app_id(p) != family::CONNECT)
        .map(|(p, n)| (p.clone(), n.clone(), AppJoin::NotJoined))
        .collect();
    for key in offered {
        let Some(pkg) = crate::apps::package_of(key) else {
            continue;
        };
        if out
            .iter()
            .any(|(p, _, _)| family::app_id(p) == family::app_id(pkg))
        {
            continue;
        }
        let name = family::find(pkg).map_or_else(|| key.clone(), |a| format!("Plenty {}", a.short));
        out.push((pkg.to_string(), name, AppJoin::NotHere));
    }
    out
}

/// Opens the page after joining, and starts asking.
pub fn open(app: &Rc<App>) {
    let offered: Vec<String> = app
        .home
        .borrow()
        .hello
        .as_ref()
        .and_then(|h| h.pointer("/you/pack/apps"))
        .and_then(serde_json::Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|k| k.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let apps = apps_for(app.home.borrow().apps(), &offered);
    if apps.is_empty() {
        return;
    }
    {
        let mut g = app.getting.borrow_mut();
        g.apps = apps;
        g.since = Some(Instant::now());
    }
    draw(app);
    if let Some(win) = app.w.upgrade() {
        win.set_screen(SCREEN);
    }
    ask(app);
}

/// Whether the page is showing.
fn showing(app: &App) -> bool {
    app.w.upgrade().is_some_and(|w| w.get_screen() == SCREEN)
}

/// Asks every app here through its door, then draws and asks again in 2 seconds while the page shows, until every
/// app has joined or 10 minutes have gone.
fn ask(app: &Rc<App>) {
    let pkgs: Vec<String> = {
        let mut g = app.getting.borrow_mut();
        if g.asking {
            return;
        }
        g.asking = true;
        g.apps
            .iter()
            .filter(|(_, _, a)| !matches!(a, AppJoin::Joined { .. }))
            .map(|(p, _, _)| p.clone())
            .collect()
    };
    let here: Vec<String> = app.sys.installed().into_iter().map(|(p, _)| p).collect();
    let sys = app.sys.clone();
    std::thread::spawn(move || {
        let answers: Vec<(String, AppJoin)> = pkgs
            .into_iter()
            .map(|pkg| {
                let on_phone = here
                    .iter()
                    .any(|h| family::app_id(h) == family::app_id(&pkg));
                let at = if on_phone {
                    app_join(sys.sync_state(&pkg).as_ref())
                } else {
                    AppJoin::NotHere
                };
                (pkg, at)
            })
            .collect();
        std::thread::sleep(std::time::Duration::from_millis(EVERY_MS));
        later(move |app| {
            let again = {
                let mut g = app.getting.borrow_mut();
                g.asking = false;
                for (pkg, at) in answers {
                    if let Some(a) = g.apps.iter_mut().find(|(p, _, _)| *p == pkg) {
                        a.2 = at;
                    }
                }
                let all_in = g
                    .apps
                    .iter()
                    .all(|(_, _, a)| matches!(a, AppJoin::Joined { .. }));
                let young = g
                    .since
                    .is_some_and(|t| t.elapsed().as_millis() < AT_MOST_MS);
                !all_in && young
            };
            draw(app);
            if again && showing(app) {
                ask(app);
            }
        });
    });
}

/// Draws the card and each app's line.
pub fn draw(app: &App) {
    let Some(win) = app.w.upgrade() else { return };
    let house = app
        .phone
        .as_ref()
        .and_then(|p| p.client.server_name())
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| crate::words::w("app_name").to_string());
    let g = app.getting.borrow();
    let states: Vec<AppJoin> = g.apps.iter().map(|(_, _, a)| a.clone()).collect();
    let all = joining(&states);
    let elapsed = g.since.map_or(0, |t| {
        u64::try_from(t.elapsed().as_millis()).unwrap_or(u64::MAX)
    });
    let c = card(
        &all,
        plenty_ui::joining::seconds_left(all.so_far, all.of, elapsed),
    );
    let (title, line) = page_words(&house);
    win.set_gt_title(title.into());
    win.set_gt_line(line.into());
    win.set_gt_card_title(c.title.into());
    win.set_gt_fraction(c.fraction);
    win.set_gt_left(c.left_line.into());
    win.set_gt_right(c.right_line.into());
    let h = app.home.borrow();
    let rows: Vec<MainRow> = g
        .apps
        .iter()
        .map(|(pkg, name, a)| {
            let (one, many) = nouns(&crate::apps::key_of(pkg));
            MainRow {
                // the app's own icon when it's here and drawn, else the apps icon
                icon: h.icon(pkg).unwrap_or_else(|| crate::icon("apps")),
                title: name.as_str().into(),
                line: app_line(a, one, many).into(),
                opens: false,
                id: pkg.as_str().into(),
                initial: slint::SharedString::new(),
                value: slint::SharedString::new(),
            }
        })
        .collect();
    win.set_gt_apps(slint::ModelRc::new(slint::VecModel::from(rows)));
    win.set_gt_done_label(crate::words::w("cn_done").into());
}

/// An app's row: opens it when it's here, or offers it from the Plenty store when it isn't.
pub fn tapped(app: &Rc<App>, i: usize) {
    let pkg = app.getting.borrow().apps.get(i).map(|(p, _, _)| p.clone());
    let Some(pkg) = pkg else { return };
    let key = crate::apps::key_of(&pkg);
    match crate::apps::installed_package(&app.sys.installed(), &key) {
        Some(here) => app.sys.open_app(&here),
        None => app.sys.install(family::app_id(&pkg)),
    }
}

/// Done (or Back): Home. The apps carry on getting their things by themselves.
pub fn done(app: &Rc<App>) {
    if let Some(win) = app.w.upgrade() {
        win.set_screen(0);
    }
    crate::home::check(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plenty_app_here_and_each_offered_one_on_its_way() {
        let here = vec![
            (
                "org.plentysoftware.connect".to_string(),
                "Plenty Connect".to_string(),
            ),
            (
                "org.plentysoftware.notes".to_string(),
                "Plenty Notes".to_string(),
            ),
        ];
        let apps = apps_for(
            &here,
            &["notes".into(), "calendar".into(), "no-such-app".into()],
        );
        assert_eq!(
            apps.len(),
            2,
            "Connect isn't listed, Notes once, the unknown app not at all"
        );
        assert_eq!(apps[0].0, "org.plentysoftware.notes");
        assert_eq!(apps[0].2, AppJoin::NotJoined);
        assert_eq!(
            apps[1].2,
            AppJoin::NotHere,
            "offered and not here: installing, joins by itself"
        );
        assert_eq!(nouns("talk"), ("contact", "contacts"));
        assert_eq!(nouns("weather"), ("thing", "things"));
        let line = app_line(&AppJoin::Joined { got: 212 }, "contact", "contacts");
        assert!(line.contains("212 contacts"), "{line}");
    }
}
