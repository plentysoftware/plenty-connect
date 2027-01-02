//! What's new (Plenty Core 0.35.0, C11): after an update, before the first screen, the new version's changes on
//! Core's `WhatsNewScreen` (screen 8), with "You skipped 2 updates" when some came between; About's What's new opens
//! every version's changes. The version last seen is kept on this phone under Core's key.

use std::cell::RefCell;
use std::rc::Rc;

use plenty_model::source::Ledger;
use plenty_ui::whats_new as wn;
use slint::{Image, ModelRc, VecModel};

use crate::{App, WhatsNewRow};

/// The Connect app's notes, newest first: `[{ version, date, items: [{ icon, title, line }] }]`.
const NOTES: &str = r#"[
  {"version":"0.36.8","date":"3 January 2027","items":[
    {"icon":"shield","title":"Remove this phone only","line":"A phone you're giving away or resetting leaves; you stay on the server"},
    {"icon":"people","title":"Removed people's links end","line":"Their waiting invite and welcome-pack links end with them"}]},
  {"version":"0.36.7","date":"2 January 2027","items":[
    {"icon":"people","title":"A welcome pack for each person","line":"Role, Simple mode, what's shared and their apps, in one QR code"},
    {"icon":"history","title":"Everything on People","line":"Invite links, guests and the recycle bin are back under the people"},
    {"icon":"data","title":"One size for your server's disk","line":"Home and the Server tab now count it the same way"},
    {"icon":"download","title":"Getting your things","line":"After joining, how far every app has got and about how long is left"},
    {"icon":"gear","title":"Set-up, again","line":"Every set-up step with what you have now, and what's new since"}]},
  {"version":"0.36.6","date":"1 January 2027","items":[
    {"icon":"bell","title":"\u201cI'm OK\u201d asks you first","line":"2 hours before your check-by time, then a reminder an hour before"},
    {"icon":"apps","title":"Switching to Plenty, step by step","line":"Each step opens its Plenty app and the page to bring your things across"}]},
  {"version":"0.36.5","date":"1 January 2027","items":[
    {"icon":"check","title":"Server health at a glance","line":"Last backup, test restore, disk and version on Home, and what to fix"},
    {"icon":"globe","title":"Away from home's certificate","line":"How long until it renews, and a warning from 14 days"},
    {"icon":"bell","title":"Ring one of my phones","line":"Find a phone you've put down: it rings through Plenty Talk"},
    {"icon":"check","title":"\u201cI'm OK\u201d check","line":"Off until you turn it on; only ever says answered or not"},
    {"icon":"apps","title":"Apps, redrawn","line":"All, On and Off, who uses each, and delete an app's data"},
    {"icon":"sync","title":"Settings › Sync and My data","line":"How often, Sync now, and everything about your own data"}]},
  {"version":"0.36.3","date":"31 December 2026","items":[
    {"icon":"sos","title":"Family emergency sheet","line":"Who to call, allergies and the water main, printed or offline"},
    {"icon":"history","title":"A copy with a friend","line":"Keep each other's nightly backup, sealed so neither can read it"}]},
  {"version":"0.36.2","date":"30 December 2026","items":[
    {"icon":"sync","title":"Says when it can't reach your server","line":"An app's page shows it with Try again, never Loading for good"}]},
  {"version":"0.36.1","date":"30 December 2026","items":[
    {"icon":"sync","title":"Ready for Ring a phone and I'm OK","line":"Your server carries Plenty Talk's rings and I'm OK questions"}]},
  {"version":"0.36.0","date":"30 December 2026","items":[
    {"icon":"shield","title":"Safety reset","line":"Stop all your sharing at once, from Privacy and security"},
    {"icon":"eye-log","title":"Who saw what","line":"You're told whenever someone downloads your things"},
    {"icon":"sos","title":"Emergency access","line":"Choose who can ask for your things, and how long they wait"},
    {"icon":"history","title":"Big deletes ask first","line":"Deleting most of something waits for your yes"}]},
  {"version":"0.35.6","date":"26 December 2026","items":[
    {"icon":"sync","title":"Steadier joining","line":"Every Plenty app on this phone joins from this one"}]}
]"#;

thread_local! {
    /// The version seen before this one, and whether the screen was opened from Settings.
    static NOW: RefCell<(String, bool)> = const { RefCell::new((String::new(), false)) };
}

fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn seen(app: &App) -> String {
    app.phone
        .as_ref()
        .and_then(|p| Ledger::get(p.store.as_ref(), wn::SEEN_KEY).ok().flatten())
        .unwrap_or_default()
}

fn keep(app: &App, version: &str) {
    if let Some(p) = app.phone.as_ref() {
        let _ = Ledger::put(p.store.as_ref(), wn::SEEN_KEY, version);
    }
}

fn icon(name: &str) -> Image {
    plenty_ui::icons::svg(name)
        .and_then(|b| Image::load_from_svg_data(b).ok())
        .unwrap_or_default()
}

fn rows(list: Vec<wn::ScreenRow>) -> ModelRc<WhatsNewRow> {
    ModelRc::new(VecModel::from(
        list.into_iter()
            .map(|r| WhatsNewRow {
                heading: r.heading,
                icon: icon(&r.icon),
                title: r.title.into(),
                line: r.line.into(),
            })
            .collect::<Vec<_>>(),
    ))
}

/// At the start, once first open is done: What's new before the first screen after an update (kept as seen
/// straight away, so it shows once). True when it's showing.
pub fn at_start(app: &Rc<App>) -> bool {
    let notes = wn::parse(NOTES);
    let was = seen(app);
    match wn::show(&notes, &was, current()) {
        wn::Show::Seen => false,
        wn::Show::Nothing { save } => {
            keep(app, &save);
            false
        }
        wn::Show::After { save, .. } => {
            keep(app, &save);
            let Some(win) = app.w.upgrade() else {
                return false;
            };
            let Some(this) = wn::this_version(&notes, current()) else {
                return false;
            };
            let skipped = wn::skipped(&notes, &was, current());
            win.set_wn_title(wn::title(crate::words::w("app_name")).into());
            win.set_wn_version(wn::version_line(this).into());
            win.set_wn_rows(rows(wn::after_rows(this)));
            win.set_wn_skipped_title(wn::skipped_title(skipped.len()).into());
            win.set_wn_skipped_line(wn::skipped_line(&skipped).into());
            win.set_wn_every(false);
            NOW.with(|n| *n.borrow_mut() = (was, false));
            win.set_screen(8);
            true
        }
    }
}

/// About's What's new: every version's changes, newest first, under a top bar with Back.
pub fn open_every(app: &Rc<App>) {
    let Some(win) = app.w.upgrade() else { return };
    let notes = wn::parse(NOTES);
    let was = seen(app);
    win.set_wn_title(plenty_ui::words::word("plenty_about_whats_new").into());
    win.set_wn_rows(rows(wn::every_row(&notes, current(), &was, None)));
    win.set_wn_every(true);
    NOW.with(|n| *n.borrow_mut() = (was, true));
    win.set_screen(8);
}

/// "You skipped 2 updates": the skipped versions' changes, as the full list shows them.
pub fn open_skipped(app: &Rc<App>) {
    let Some(win) = app.w.upgrade() else { return };
    let notes = wn::parse(NOTES);
    let was = NOW.with(|n| n.borrow().0.clone());
    let skipped = wn::skipped(&notes, &was, current());
    win.set_wn_title(wn::skipped_title(skipped.len()).into());
    win.set_wn_rows(rows(wn::every_row(
        &notes,
        current(),
        &was,
        Some(skipped.as_slice()),
    )));
    win.set_wn_every(true);
}

/// Got it, or Back: to Settings when it was opened there, else the app.
pub fn done(app: &Rc<App>) {
    let Some(win) = app.w.upgrade() else { return };
    let from_settings = NOW.with(|n| n.borrow().1);
    win.set_screen(i32::from(from_settings));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notes_read_and_this_version_has_its_own() {
        let notes = wn::parse(NOTES);
        assert!(notes.len() >= 2);
        assert!(wn::this_version(&notes, current()).is_some());
        assert!(notes.iter().all(|v| !v.items.is_empty()));
        for v in &notes {
            for i in &v.items {
                assert!(plenty_ui::icons::svg(&i.icon).is_some(), "{}", i.icon);
            }
        }
    }
}
