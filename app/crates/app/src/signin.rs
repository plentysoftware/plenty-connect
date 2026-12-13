//! Signing in to the server's web page with this phone (the Kotlin `SignInActivity`, like WhatsApp Web), and
//! two-step sign-in (`TwoStep`): when you sign in to the web page with your passphrase, the page shows a number and
//! this app asks "Is this you?" with three numbers to pick from, checking every few seconds while it's open.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{json, Value};

use crate::dialog;
use crate::words::{fill, w};
use crate::{later, App};

/// The app is in front (Android's Start and Stop): two-step only asks then.
pub static FOREGROUND: AtomicBool = AtomicBool::new(true);

/// What two-step has asked.
#[derive(Default)]
pub struct TwoStep {
    checking: bool,
    unsupported: bool,
    asked: BTreeSet<String>,
    skipped: BTreeSet<String>,
    was_front: bool,
}

thread_local! {
    static TIMER: RefCell<Option<slint::Timer>> = const { RefCell::new(None) };
}

/// Scan a sign-in code: the camera, then the question.
pub fn scan(app: &Rc<App>) {
    let prompt = plenty_ui::words::word("plenty_scan_signin_prompt");
    app.sys.scan(
        prompt,
        Box::new(|got| {
            if let Some(text) = got {
                later(move |app| from_link(app, &text));
            }
        }),
    );
}

/// The two parts of a sign-in link (`plentyconnect://signin?q=…&s=…`): the code and the server.
fn parts(link: &str) -> Option<(Option<String>, Option<String>)> {
    let rest = link.strip_prefix("plentyconnect://signin")?;
    let query = rest.split_once('?').map_or("", |(_, q)| q);
    let mut code = None;
    let mut server = None;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let v = v.to_string();
        match k {
            "q" => code = Some(v),
            "s" => server = Some(v),
            _ => {}
        }
    }
    Some((code, server))
}

/// A code is 12 then 24 characters of `A-Z a-z 0-9 _ -`, with a dot between.
fn good_code(code: &str) -> bool {
    let ok = |s: &str, n: usize| {
        s.len() == n
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    };
    code.split_once('.')
        .is_some_and(|(a, b)| ok(a, 12) && ok(b, 24))
}

fn problem(app: &App, words: &str) {
    dialog::problem(app, w("cn_signin_title"), words);
}

/// A scanned sign-in link: checks it, asks the server what's asking, then asks you.
pub fn from_link(app: &Rc<App>, link: &str) {
    let Some((code, server)) = parts(link) else {
        if let Some(win) = app.w.upgrade() {
            win.set_message(plenty_ui::words::word("plenty_scan_not_signin").into());
        }
        return;
    };
    let Some(p) = app.phone.clone() else { return };
    let c = &p.client;
    if !c.is_joined() {
        return problem(app, w("cn_signin_not_joined"));
    }
    let Some(code) = code.filter(|q| good_code(q)) else {
        return problem(app, w("cn_signin_not_code"));
    };
    if let (Some(s), Some(mine)) = (server.as_deref(), c.server_id()) {
        if s != mine {
            return problem(
                app,
                &fill(
                    "cn_signin_other_server",
                    &[&c.server_name().unwrap_or_default()],
                ),
            );
        }
    }
    let name = c.person_name().unwrap_or_default();
    std::thread::spawn(move || {
        let r = p
            .client
            .call("POST", "/api/v1/qr/peek", Some(&json!({ "code": code })));
        later(move |app| match r {
            Ok(out) => confirm(app, name, code, Some(out)),
            Err(e) => {
                let pr = connect_api::problem(&e);
                // 0.9.2 and older servers don't have peek ("Nothing here"): ask without saying where it's from
                if pr.status != 404 && !pr.text.to_lowercase().contains("nothing here") {
                    problem(app, &pr.text);
                } else {
                    confirm(app, name, code, None);
                }
            }
        });
    });
}

fn confirm(app: &Rc<App>, name: String, code: String, asking: Option<Value>) {
    let s = |k: &str| {
        asking
            .as_ref()
            .and_then(|a| a.get(k))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let home = asking
        .as_ref()
        .and_then(|a| a.get("home"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut body = Vec::new();
    if asking.is_some() {
        body.push(if home {
            fill("cn_signin_from_home", &[&s("browser")])
        } else {
            let address = asking
                .as_ref()
                .and_then(|a| a.get("address"))
                .and_then(Value::as_str)
                .unwrap_or("?");
            fill("cn_signin_from_away", &[&s("browser"), address])
        });
    }
    body.push(fill("cn_signin_body", &[&name]));
    dialog::ask_with_no(
        app,
        w("cn_signin_title").into(),
        body.join("\n\n"),
        w("cn_signin_yes").into(),
        w("cn_signin_no").into(),
        move |app| {
            let Some(p) = app.phone.clone() else { return };
            let code = code.clone();
            std::thread::spawn(move || {
                let r = p
                    .client
                    .call("POST", "/api/v1/qr/approve", Some(&json!({ "code": code })));
                later(move |app| match r {
                    Ok(_) => {
                        if let Some(win) = app.w.upgrade() {
                            win.set_message(w("cn_signin_done").into());
                        }
                    }
                    Err(e) => problem(app, &connect_api::problem(&e).text),
                });
            });
        },
    );
}

/// Starts two-step's check every three seconds while the app is open.
pub fn start(app: &Rc<App>) {
    let timer = slint::Timer::default();
    let weak = Rc::downgrade(app);
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(3),
        move || {
            if let Some(app) = weak.upgrade() {
                tick(&app);
            }
        },
    );
    TIMER.with(|t| *t.borrow_mut() = Some(timer));
}

fn tick(app: &Rc<App>) {
    let front = FOREGROUND.load(Ordering::Relaxed);
    {
        let mut t = app.two_step.borrow_mut();
        if front && !t.was_front {
            // closed without an answer last time: ask again now the app is open again; a server updated since can ask
            let skipped = std::mem::take(&mut t.skipped);
            t.asked.retain(|id| !skipped.contains(id));
            t.unsupported = false;
        }
        t.was_front = front;
        if !front || t.checking || t.unsupported {
            return;
        }
    }
    let Some(p) = app.phone.clone() else { return };
    if !p.client.is_joined() {
        return;
    }
    app.two_step.borrow_mut().checking = true;
    std::thread::spawn(move || {
        let r = p.client.call("GET", "/api/v1/two-step", None);
        later(move |app| {
            let waiting: Vec<Value> = match r {
                Ok(v) => v
                    .get("waiting")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default(),
                Err(e) => {
                    // an older server: no two-step there, so stop asking until the app is opened again
                    if connect_api::problem(&e)
                        .text
                        .to_lowercase()
                        .contains("nothing here")
                    {
                        app.two_step.borrow_mut().unsupported = true;
                    }
                    Vec::new()
                }
            };
            app.two_step.borrow_mut().checking = false;
            let next = {
                let t = app.two_step.borrow();
                waiting.into_iter().find(|x| {
                    x.get("id")
                        .and_then(Value::as_str)
                        .is_some_and(|id| !t.asked.contains(id))
                })
            };
            // not while another question is open
            let free = app.w.upgrade().is_some_and(|win| win.get_dialog() == 0);
            if let (Some(next), true) = (next, free) {
                ask(app, &next);
            }
        });
    });
}

fn ask(app: &Rc<App>, x: &Value) {
    let Some(id) = x.get("id").and_then(Value::as_str).map(str::to_string) else {
        return;
    };
    app.two_step.borrow_mut().asked.insert(id.clone());
    let s = |k: &str| x.get(k).and_then(Value::as_str);
    let browser = s("browser").map_or_else(|| w("cn_ts_a_browser").to_string(), str::to_string);
    let home = x.get("home").and_then(Value::as_bool).unwrap_or(false);
    let where_ = if home {
        fill("cn_ts_from_home", &[&browser])
    } else {
        fill("cn_ts_from_away", &[&browser, s("address").unwrap_or("?")])
    };
    let numbers: Vec<String> = x
        .get("choices")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|n| {
                    n.as_i64()
                        .map(|i| i.to_string())
                        .or_else(|| n.as_str().map(str::to_string))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut choices: Vec<dialog::Way> = numbers
        .into_iter()
        .map(|n| {
            let id = id.clone();
            let body = json!({ "number": n.parse::<i64>().unwrap_or(0) });
            (
                n,
                w("cn_ts_pick_info").to_string(),
                false,
                Box::new(move |app: &Rc<App>| answer(app, id, body)) as Box<dyn FnOnce(&Rc<App>)>,
            )
        })
        .collect();
    let no_id = id.clone();
    choices.push((
        w("cn_ts_no").into(),
        w("cn_ts_no_info").into(),
        true,
        Box::new(move |app: &Rc<App>| answer(app, no_id, json!({ "no": true }))),
    ));
    let skip_id = id;
    dialog::choose_or(
        app,
        w("cn_ts_title").into(),
        format!("{where_}\n\n{}", w("cn_ts_body")),
        choices,
        // closed without an answer: asked again the next time the app is opened
        move |app| {
            app.two_step.borrow_mut().skipped.insert(skip_id);
        },
    );
}

fn answer(app: &Rc<App>, id: String, body: Value) {
    let Some(p) = app.phone.clone() else { return };
    std::thread::spawn(move || {
        let r = p
            .client
            .call("POST", &format!("/api/v1/two-step/{id}"), Some(&body));
        later(move |app| match r {
            Ok(out) => {
                let signed = out
                    .get("signedIn")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if let Some(win) = app.w.upgrade() {
                    win.set_message(
                        w(if signed {
                            "cn_ts_yes_done"
                        } else {
                            "cn_ts_no_done"
                        })
                        .into(),
                    );
                }
            }
            // didn't get through: say why, in a dialog that stays until it's read
            Err(e) => dialog::problem(app, w("cn_ts_title"), &connect_api::problem(&e).text),
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_in_links_are_read_as_the_kotlin_reads_them() {
        let (q, s) =
            parts("plentyconnect://signin?q=abcdefghijkl.abcdefghijklmnopqrstuvwx&s=srv_1")
                .unwrap();
        assert!(good_code(q.as_deref().unwrap()));
        assert_eq!(s.as_deref(), Some("srv_1"));
        assert!(parts("plentyconnect://join?x=1").is_none());
        assert!(!good_code("short.code"));
    }
}
