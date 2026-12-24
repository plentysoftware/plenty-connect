//! Joining the Plenty Connect app itself through Plenty Core's one join flow (Plenty Core 0.33.0's `join_start`, the
//! runner's pages from 0.34.0): "Use Plenty Connect?" when another Plenty app here is joined (one tap, as the same
//! person), otherwise Scan the QR code and Paste a join link on one page, the camera asked for only when Scan is
//! tapped; then the loading bar while it joins, "Got it", and Home. Nothing goes backwards (plan A1).
//!
//! The Connect app syncs nothing of its own, so its join is the join and a hello (no first round). A code made for
//! nobody in particular (a new person) needs their name: that one goes on to the app's own join screen, which asks for
//! it, instead of failing.

use std::rc::Rc;
use std::sync::Arc;

use plenty_sync::link::JoinLink;
use plenty_ui::first_open::JoinedHere;
use plenty_ui::join_start::{Done, Host, Joined, Progress, Rejoin, RejoinWhy, Scanned};
use plenty_ui::words::word;

use crate::words::w;
use crate::{later, App, System};

/// Opens Join Plenty Connect (first open's Join, Settings › Plenty Connect's Join).
pub fn open(app: &Rc<App>) {
    let Some(win) = app.w.upgrade() else { return };
    let Some(phone) = app.phone.clone() else {
        return;
    };
    crate::join_open(
        &win,
        Rc::new(ConnectJoin {
            phone,
            sys: app.sys.clone(),
        }),
    );
}

/// The Connect app's side of the flow.
struct ConnectJoin {
    phone: Arc<crate::phone::Phone>,
    sys: Arc<dyn System>,
}

/// What the flow does once the server is joined: hello (so the household, the person and the apps are known), and
/// the answer for the "Got it" page.
fn after_join(phone: &crate::phone::Phone, log: &dyn Fn(&str)) -> Joined {
    if let Err(e) = phone.client.hello() {
        log(&format!("join: joined, hello said {}", e.code));
    }
    Joined {
        house: phone.client.server_name().unwrap_or_default(),
        brought_back: 0,
        problem: None,
        // Connect writes nothing to Android, so nothing waits to go into the phone (Plenty Core 0.34.6)
        waiting: None,
    }
}

/// The server's refusal in words, with the address tried when it couldn't be reached.
fn refused(e: &plenty_sync::SyncError) -> String {
    connect_api::problem(e).text
}

impl Host for ConnectJoin {
    fn joined(&self) -> bool {
        self.phone.client.is_joined()
    }

    fn needs_rejoin(&self) -> Option<Rejoin> {
        let c = &self.phone.client;
        (c.is_joined() && c.needs_rejoin()).then(|| Rejoin {
            house: c.server_name().unwrap_or_default(),
            why: RejoinWhy::KeyUnchecked,
        })
    }

    fn joined_here(&self, then: Box<dyn FnOnce(Option<JoinedHere>) + Send + 'static>) {
        let sys = self.sys.clone();
        std::thread::spawn(move || {
            let here = sys
                .donors()
                .into_iter()
                .next()
                .map(|(pkg, status)| JoinedHere {
                    app: sys
                        .label(&pkg)
                        .unwrap_or_else(|| word("plenty_connect").to_string()),
                    house: status.house.or(status.server).unwrap_or_default(),
                    person: status.person,
                });
            then(here);
        });
    }

    fn camera_allowed(&self) -> bool {
        self.sys.has_camera()
    }

    fn scan(&self, prompt: String, then: Box<dyn FnOnce(Scanned) + Send + 'static>) {
        self.sys.scan_qr(&prompt, then);
    }

    fn clipboard(&self) -> Option<String> {
        self.sys.paste()
    }

    fn use_here(&self, progress: Progress, done: Done) {
        let (phone, sys) = (self.phone.clone(), self.sys.clone());
        std::thread::spawn(move || {
            progress(word("plenty_core_join_looking").to_string());
            let donors = sys.donors();
            let got = plenty_sync::family::code_from_donors(&donors, &mut |pkg| sys.ask_code(pkg));
            let (from, link) = match got {
                Ok(x) => x,
                Err(no) => {
                    sys.log(&format!(
                        "join: no app here gave a code ({})",
                        no.log_line()
                    ));
                    done(Err(word("plenty_core_join_no_donor").to_string()));
                    return;
                }
            };
            sys.log(&format!("join: a code from {from}"));
            progress(word("plenty_core_join_joining_any").to_string());
            match phone.client.join(&link, &sys.device_name(), None) {
                Ok(_) => done(Ok(after_join(&phone, &|l| sys.log(l)))),
                Err(e) => {
                    sys.log(&format!("join: the server said {} ({})", e.code, e.status));
                    done(Err(refused(&e)));
                }
            }
        });
    }

    fn join(&self, text: &str, progress: Progress, done: Done) {
        let Some(link) = JoinLink::read(text) else {
            self.sys.log("join: not a join link");
            done(Err(word("plenty_connect_bad_link").to_string()));
            return;
        };
        let (phone, sys) = (self.phone.clone(), self.sys.clone());
        let text = text.to_string();
        std::thread::spawn(move || {
            progress(word("plenty_core_join_joining_any").to_string());
            // a code made for nobody in particular needs the new person's name: the app's own join screen asks
            let preview = phone.client.preview(&link).ok().flatten();
            if preview.as_ref().is_some_and(|v| v.person.is_none()) {
                sys.log("join: the code needs a name, on the join screen");
                later(move |app| {
                    if let Some(win) = app.w.upgrade() {
                        crate::join_close(&win);
                    }
                    crate::open_join_link(app, &text, true);
                });
                return;
            }
            match phone.client.join(&link, &sys.device_name(), None) {
                Ok(_) => done(Ok(after_join(&phone, &|l| sys.log(l)))),
                Err(e) => {
                    sys.log(&format!("join: the server said {} ({})", e.code, e.status));
                    done(Err(refused(&e)));
                }
            }
        });
    }

    fn app_name(&self) -> String {
        w("app_name").to_string()
    }

    fn show_connect_page(&self) {
        later(|app| {
            crate::settings::open_page(app, plenty_ui::settings::ids::CONNECT);
        });
    }

    fn home(&self) {
        later(crate::finish_first_open);
    }

    fn log(&self, line: &str) {
        self.sys.log(line);
    }
}
