//! On Android: the app's start, the shell's hooks (the door), and the phone's side of [`crate::System`].

use std::rc::Rc;

use plenty_shell::phone::Phone as ShellPhone;

use crate::ConnectWindow;

/// The phone, kept for the door and for answers that come later (the scanner's).
static PHONE: std::sync::OnceLock<ShellPhone> = std::sync::OnceLock::new();

/// The client, for the door when another app asks while this one is closed.
static CLIENT: std::sync::OnceLock<Option<std::sync::Arc<crate::phone::Phone>>> =
    std::sync::OnceLock::new();

struct Android(&'static ShellPhone);

impl crate::System for Android {
    fn scan(&self, prompt: &str, then: Box<dyn FnOnce(Option<String>) + Send>) {
        let pick = plenty_shell::files::Pick::Code(prompt.into());
        if plenty_shell::files::pick(self.0, &pick, then).is_err() {
            self.0.log("the scanner couldn't be opened");
        }
    }
    fn device_name(&self) -> String {
        plenty_shell::phone::device_name(self.0)
    }
    fn open_link(&self, url: &str) {
        let _ = plenty_shell::files::open_link(self.0, url);
    }
    fn dark(&self) -> bool {
        true
    }
    fn log(&self, line: &str) {
        self.0.log(line);
    }
}

#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let app2 = app.clone();
    if slint::android::init(app).is_err() {
        return;
    }
    let Ok(made) = ShellPhone::from_app(&app2) else {
        return;
    };
    let phone: &'static ShellPhone = PHONE.get_or_init(|| made);
    let client = CLIENT
        .get_or_init(|| crate::phone::Phone::open(phone))
        .clone();
    if client.is_none() {
        phone.log("the Plenty Connect client couldn't be made");
    }
    let opened = plenty_shell::widget::opened_link(phone, "plentyconnect");
    if let Ok(w) = ConnectWindow::new() {
        crate::run(&w, client, Rc::new(Android(phone)), opened);
        let _ = slint::ComponentHandle::run(&w);
    }
}

/// The door, for the other Plenty apps on the phone; it works with the app closed too (the shell starts the library).
fn door(phone: &ShellPhone) -> Option<Box<dyn plenty_sync::family::Door + '_>> {
    let client = CLIENT
        .get()
        .cloned()
        .flatten()
        .or_else(|| crate::phone::Phone::open(phone))?;
    Some(Box::new(crate::door::ConnectDoor::new(
        client,
        plenty_shell::phone::group(phone),
    )))
}

plenty_shell::app_hooks! {
    background: plenty_shell::defaults::background,
    door: door,
    notification: plenty_shell::defaults::notification,
}
