//! Privacy and security's Plenty Connect card in the Connect app (Plenty Core 0.35.0, F1 to F10): Core draws the card
//! and its pages; this answers them from the server (`plenty_sync::privacy`'s calls, on a background thread) and does
//! what their rows ask. Your role, Who can see my things, Who saw what, Keep for…, Emergency access, Where my data
//! lives, Download everything and Safety reset. Sharing asks first is Core's own page.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use plenty_sync::privacy as sp;
use plenty_ui::privacy_pages::{self as pp, actions, ids, keys};
use plenty_ui::settings::{Page, Row, Section, Value};
use serde_json::Value as Json;

use crate::dialog;
use crate::words::{fill, w};
use crate::{later, App};

const SEEN: &str = "/api/v1/mine/seen";
const SAFETY: &str = "/api/v1/mine/safety-reset";
const EMERGENCY: &str = "/api/v1/mine/emergency";

/// What the privacy pages know: the server's answers, kept while Settings is open.
#[derive(Default)]
pub struct Privacy {
    data: BTreeMap<&'static str, Json>,
    loading: BTreeSet<&'static str>,
    problems: BTreeMap<&'static str, String>,
    /// Safety reset's two switches (both on until turned off).
    sharing_off: bool,
    phones_off: bool,
    /// The person named for emergency access whose page is open (their place in the list).
    person: Option<usize>,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Whether page `id` is one of the card's pages answered here.
pub fn owns(id: &str) -> bool {
    [
        ids::ROLE,
        ids::WHO_SEES,
        ids::WHO_SAW,
        ids::SAFETY,
        ids::KEEP,
        ids::EMERGENCY,
        ids::EMERGENCY_PERSON,
        ids::MAP,
    ]
    .contains(&id)
}

/// Whether a tap on action `id` is answered here.
pub fn answers(id: &str) -> bool {
    id.starts_with("plenty_privacy_")
}

/// A page is opened again: what it shows is asked afresh.
pub fn forget(app: &App) {
    let mut p = app.privacy.borrow_mut();
    p.data.clear();
    p.problems.clear();
}

/// The server's answer for `path`, asking for it first if need be (the page redraws when it comes).
fn get(app: &App, path: &'static str) -> Option<Json> {
    {
        let p = app.privacy.borrow();
        if let Some(v) = p.data.get(path) {
            return Some(v.clone());
        }
        if p.loading.contains(path) || p.problems.contains_key(path) {
            return None;
        }
    }
    let phone = app.phone.clone()?;
    app.privacy.borrow_mut().loading.insert(path);
    let busy = plenty_ui::busy::start();
    std::thread::spawn(move || {
        let _busy = busy;
        let r = phone.client.call("GET", path, None);
        let r = r.map_err(|e| connect_api::problem(&e).text);
        later(move |app| {
            {
                let mut p = app.privacy.borrow_mut();
                p.loading.remove(path);
                match r {
                    Ok(v) => {
                        p.data.insert(path, v);
                    }
                    Err(e) => {
                        p.problems.insert(path, e);
                    }
                }
            }
            redraw(app);
        });
    });
    None
}

fn redraw(app: &App) {
    if crate::settings::showing(app) {
        crate::settings::draw(app);
    }
}

/// A page still waiting for the server (or what went wrong), under its own title.
fn waiting(app: &App, id: &str, title: &str, path: &'static str) -> Page {
    let text = app
        .privacy
        .borrow()
        .problems
        .get(path)
        .map(|p| fill("cn_failed", &[p]))
        .unwrap_or_else(|| w("cn_loading").into());
    Page {
        id: id.into(),
        title: plenty_ui::words::word(title).into(),
        description: String::new(),
        sections: vec![Section {
            label: None,
            rows: vec![Row::Note { text }],
        }],
    }
}

fn hello(app: &App) -> Json {
    app.home.borrow().hello.clone().unwrap_or(Json::Null)
}

/// The household's admins by name, from the last hello.
fn admins(app: &App) -> Vec<String> {
    hello(app)
        .get("people")
        .and_then(Json::as_array)
        .map(|l| {
            l.iter()
                .filter(|p| p.get("admin").and_then(Json::as_bool) == Some(true))
                .filter_map(|p| p.get("name").and_then(Json::as_str).map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Everyone else at home (id, name), from the last hello.
fn others(app: &App) -> Vec<(String, String)> {
    let me = app.phone.as_ref().and_then(|p| p.client.person_id());
    hello(app)
        .get("people")
        .and_then(Json::as_array)
        .map(|l| {
            l.iter()
                .filter_map(|p| {
                    let id = p.get("id").and_then(Json::as_str)?;
                    let name = p.get("name").and_then(Json::as_str).unwrap_or(id);
                    Some((id.to_string(), name.to_string()))
                })
                .filter(|(id, _)| me.as_deref() != Some(id.as_str()))
                .collect()
        })
        .unwrap_or_default()
}

fn emergency(app: &App) -> Option<sp::Emergency> {
    get(app, EMERGENCY).map(|v| sp::emergency_from(&v))
}

/// Page `id` ([`owns`]).
pub fn page(app: &App, id: &str) -> Option<Page> {
    let page = match id {
        ids::ROLE => {
            let name = app
                .phone
                .as_ref()
                .and_then(|p| p.client.person_name())
                .unwrap_or_default();
            pp::role_page(&name, sp::role_from(&hello(app)))
        }
        ids::WHO_SEES => pp::who_sees_page(&[], &[], &admins(app)),
        ids::WHO_SAW => match get(app, SEEN) {
            None => waiting(app, id, "plenty_core_who_saw", SEEN),
            Some(v) => {
                let t = now();
                let h24 = app.settings.borrow().shared.region.hours == "24";
                pp::who_saw_page(&sp::seen_from(&v), t, app.sys.offset(t), h24)
            }
        },
        ids::SAFETY => {
            let limit = get(app, SAFETY)
                .map(|v| sp::reset_limit(&v))
                .unwrap_or_default();
            let p = app.privacy.borrow();
            pp::safety_page(!p.sharing_off, !p.phones_off, &limit)
        }
        ids::KEEP => {
            // the Connect app keeps nothing of its own that piles up: only the note
            let mut p = pp::keep_page(&[]);
            p.sections.retain(|s| !s.rows.is_empty());
            p
        }
        ids::EMERGENCY => match emergency(app) {
            None => waiting(app, id, "plenty_core_emergency", EMERGENCY),
            Some(e) => pp::emergency_page(&e),
        },
        ids::EMERGENCY_PERSON => {
            let e = emergency(app)?;
            let at = app.privacy.borrow().person?;
            let n = e.named.get(at)?;
            pp::emergency_person_page(n, &e.waits)
        }
        ids::MAP => {
            let mut p = map_page(app);
            // Anywhere else's ⓘ beside its title and value runs past the right margin with large text: its words go
            // under it as a note instead, all still shown
            for section in &mut p.sections {
                let mut notes = Vec::new();
                for row in &mut section.rows {
                    if let Row::Fixed { info, .. } = row {
                        if let Some(text) = info.take() {
                            notes.push(Row::Note { text });
                        }
                    }
                }
                section.rows.extend(notes);
            }
            p
        }
        _ => return None,
    };
    Some(page)
}

/// Where my data lives (F10) for the Connect app: what's on this phone, on the server and in its backups.
fn map_page(app: &App) -> Page {
    let enc = app.phone.as_ref().is_some_and(|p| p.client.is_encrypted());
    let connect = if enc {
        "cn_map_connect_enc"
    } else {
        "cn_map_connect"
    };
    pp::map_page(&[
        pp::Where {
            place: pp::Place::Phone,
            how: w("cn_map_phone").into(),
            kinds: Vec::new(),
        },
        pp::Where {
            place: pp::Place::Connect,
            how: w(connect).into(),
            kinds: Vec::new(),
        },
        pp::Where {
            place: pp::Place::Backups,
            how: w("cn_map_backups").into(),
            kinds: Vec::new(),
        },
    ])
}

/// A row is tapped on Settings: an emergency contact's page remembers whose it is.
pub fn opening(app: &App, row: &Row, r: usize) {
    if let Row::Page { page, .. } = row {
        if page == ids::EMERGENCY_PERSON {
            app.privacy.borrow_mut().person = Some(r);
        } else if owns(page) {
            forget(app);
        }
    }
}

/// A switch or choice on the card's pages; false for any other key.
pub fn set(app: &Rc<App>, key: &str, v: &Value) -> bool {
    match (key, v) {
        (keys::RESET_SHARING, Value::Bool(on)) => app.privacy.borrow_mut().sharing_off = !on,
        (keys::RESET_PHONES, Value::Bool(on)) => app.privacy.borrow_mut().phones_off = !on,
        (keys::EMERGENCY_WAIT, Value::Int(days)) => {
            let (Some(e), Some(at)) = (emergency(app), app.privacy.borrow().person) else {
                return true;
            };
            let people: Vec<(String, i64)> = e
                .named
                .iter()
                .enumerate()
                .map(|(i, n)| (n.person.clone(), if i == at { *days } else { n.days }))
                .collect();
            set_named(app, people, None);
        }
        _ => return key.starts_with("plenty_privacy_"),
    }
    true
}

fn say(app: &App, words: &str) {
    if let Some(win) = app.w.upgrade() {
        win.set_message(words.into());
    }
}

/// Sends who's named for emergency access, then asks again and redraws (`then` is said when it worked).
fn set_named(app: &App, people: Vec<(String, i64)>, then: Option<String>) {
    let Some(phone) = app.phone.clone() else {
        return;
    };
    std::thread::spawn(move || {
        let r = sp::set_emergency(&phone.client, &people);
        later(move |app| {
            match r {
                Err(e) => dialog::problem(
                    app,
                    plenty_ui::words::word("plenty_core_emergency"),
                    &connect_api::problem(&e).text,
                ),
                Ok(_) => {
                    if let Some(t) = then {
                        say(app, &t);
                    }
                }
            }
            forget(app);
            redraw(app);
        });
    });
}

/// A tap on one of the card's actions ([`answers`]); `row` is the row tapped, `r` its place in its card.
pub fn act(app: &Rc<App>, id: &str, row: &Row, r: usize) {
    match id {
        actions::DOWNLOAD_ALL | actions::DOWNLOAD_KIND => crate::admin::mine_download(app),
        actions::LEAVE => crate::settings::leave_this(app),
        actions::RESET => reset(app),
        actions::ASK_WHY => {
            let who = get(app, SEEN)
                .map(|v| sp::seen_from(&v))
                .and_then(|l| l.seen.first().and_then(|s| s.by_name.clone()))
                .unwrap_or_else(|| plenty_ui::words::word("plenty_core_who_saw_someone").into());
            dialog::problem(
                app,
                &plenty_ui::words::fill("plenty_core_who_saw_ask_why", &[&who]),
                &fill("cn_ask_why_body", &[&who]),
            );
        }
        actions::MAP_PLACE => {
            if let Row::Action {
                title,
                value: Some(how),
                ..
            } = row
            {
                say(app, &format!("{title}: {how}"));
            }
        }
        actions::EMERGENCY_ADD => emergency_add(app),
        actions::EMERGENCY_REMOVE => {
            let (Some(e), Some(at)) = (emergency(app), app.privacy.borrow().person) else {
                return;
            };
            let Some(gone) = e.named.get(at).cloned() else {
                return;
            };
            let name = gone.name.clone().unwrap_or_else(|| gone.person.clone());
            let people: Vec<(String, i64)> = e
                .named
                .iter()
                .filter(|n| n.person != gone.person)
                .map(|n| (n.person.clone(), n.days))
                .collect();
            dialog::ask(
                app,
                plenty_ui::words::fill("plenty_core_emergency_remove", &[&name]),
                fill("cn_emergency_remove_sure", &[&name]),
                w("cn_remove").into(),
                true,
                move |app| {
                    app.privacy.borrow_mut().person = None;
                    crate::settings::back(app);
                    set_named(app, people, Some(fill("cn_emergency_removed", &[&name])));
                },
                |_| {},
            );
        }
        actions::EMERGENCY_REFUSE => {
            let Some(e) = emergency(app) else { return };
            let waiting: Vec<&sp::Ask> = e.asks.iter().filter(|a| a.status == "waiting").collect();
            let Some(ask) = waiting.get(r).copied().cloned() else {
                return;
            };
            let Some(phone) = app.phone.clone() else {
                return;
            };
            let who = ask.by_name.clone().unwrap_or_else(|| ask.by.clone());
            std::thread::spawn(move || {
                let got = sp::refuse_emergency(&phone.client, &ask.id);
                later(move |app| {
                    match got {
                        Err(e) => dialog::problem(
                            app,
                            plenty_ui::words::word("plenty_core_emergency"),
                            &connect_api::problem(&e).text,
                        ),
                        Ok(_) => say(app, &fill("cn_emergency_refused", &[&who])),
                    }
                    forget(app);
                    redraw(app);
                });
            });
        }
        actions::EMERGENCY_ASK => {
            let Some(e) = emergency(app) else { return };
            let Some((named, _)) = e.for_me.get(r).cloned() else {
                return;
            };
            let Some(phone) = app.phone.clone() else {
                return;
            };
            let who = named.name.clone().unwrap_or_else(|| named.person.clone());
            std::thread::spawn(move || {
                let got = sp::ask_emergency(&phone.client, &named.person);
                later(move |app| {
                    match got {
                        Err(e) => dialog::problem(
                            app,
                            plenty_ui::words::word("plenty_core_emergency"),
                            &connect_api::problem(&e).text,
                        ),
                        Ok(_) => say(app, &fill("cn_emergency_asked", &[&who])),
                    }
                    forget(app);
                    redraw(app);
                });
            });
        }
        // a shared thing's sharing and a child's apps aren't on this app's pages
        _ => say(app, w("cn_privacy_in_app")),
    }
}

/// Add a person (F7): someone at home not named yet, with the household's wait.
fn emergency_add(app: &Rc<App>) {
    let Some(e) = emergency(app) else { return };
    let named: BTreeSet<String> = e.named.iter().map(|n| n.person.clone()).collect();
    let can: Vec<(String, String)> = others(app)
        .into_iter()
        .filter(|(id, _)| !named.contains(id))
        .collect();
    if can.is_empty() {
        say(app, w("cn_emergency_no_one"));
        return;
    }
    let names: Vec<String> = can.iter().map(|(_, n)| n.clone()).collect();
    let wait = if e.default_wait > 0 {
        e.default_wait
    } else {
        7
    };
    dialog::radio(
        app,
        plenty_ui::words::word("plenty_core_emergency_add").into(),
        names,
        None,
        move |app, i| {
            let Some((id, name)) = can.get(i).cloned() else {
                return;
            };
            let mut people: Vec<(String, i64)> =
                e.named.iter().map(|n| (n.person.clone(), n.days)).collect();
            people.push((id, wait));
            set_named(app, people, Some(fill("cn_emergency_added", &[&name])));
        },
    );
}

/// Reset now (F4): the numbers first ("4 people lose access to 6 shared things now"), in red, then the reset.
fn reset(app: &Rc<App>) {
    let (sharing, phones) = {
        let p = app.privacy.borrow();
        (!p.sharing_off, !p.phones_off)
    };
    if !sharing && !phones {
        say(app, w("cn_safety_nothing"));
        return;
    }
    let preview = get(app, SAFETY)
        .map(|v| sp::reset_from(&v))
        .unwrap_or_default();
    let (title, words, yes) = pp::reset_confirm(&preview, sharing, phones);
    dialog::ask(
        app,
        title,
        words,
        yes,
        true,
        move |app| {
            let Some(phone) = app.phone.clone() else {
                return;
            };
            std::thread::spawn(move || {
                let got = sp::safety_reset(&phone.client, sharing, phones);
                later(move |app| {
                    match got {
                        Err(e) => dialog::problem(
                            app,
                            plenty_ui::words::word("plenty_core_safety_reset"),
                            &connect_api::problem(&e).text,
                        ),
                        Ok(_) => say(app, w("cn_safety_done")),
                    }
                    forget(app);
                    redraw(app);
                });
            });
        },
        |_| {},
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_pages_are_answered_here_and_consent_is_cores() {
        for id in [
            ids::ROLE,
            ids::WHO_SAW,
            ids::SAFETY,
            ids::EMERGENCY,
            ids::MAP,
        ] {
            assert!(owns(id), "{id}");
        }
        assert!(!owns(ids::CONSENT));
        assert!(answers(actions::RESET));
        assert!(!answers("sync_now"));
    }

    #[test]
    fn every_word_here_is_there() {
        for k in [
            "cn_map_phone",
            "cn_map_connect",
            "cn_map_connect_enc",
            "cn_map_backups",
            "cn_ask_why_body",
            "cn_emergency_remove_sure",
            "cn_emergency_removed",
            "cn_emergency_refused",
            "cn_emergency_asked",
            "cn_emergency_added",
            "cn_emergency_no_one",
            "cn_privacy_in_app",
            "cn_safety_nothing",
            "cn_safety_done",
            "cn_remove",
            "cn_loading",
            "cn_failed",
        ] {
            assert!(!w(k).is_empty(), "{k}");
        }
    }
}
