//! On Android: the app's start, the shell's hooks (the door), and the phone's side of [`crate::System`].

use std::sync::Arc;

use plenty_shell::phone::Phone as ShellPhone;

use crate::ConnectWindow;

/// The client, for the door when another app asks while this one is closed.
static CLIENT: std::sync::OnceLock<Option<std::sync::Arc<crate::phone::Phone>>> =
    std::sync::OnceLock::new();

struct Android(&'static ShellPhone);

impl crate::System for Android {
    fn arrived_link(&self) -> Option<String> {
        // a join link while the app was open: ConnectJoinActivity (Plenty Core's PlentyOpen) opens the screen again
        // with the link as its data
        if plenty_shell::widget::took_new_intent(self.0) {
            plenty_shell::widget::opened_link(self.0, "plentyconnect")
        } else {
            None
        }
    }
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
    fn others(&self) -> Vec<String> {
        plenty_shell::family::others(self.0)
    }
    fn status(&self, pkg: &str) -> Option<plenty_sync::family::Status> {
        // a short wait: a cold app after a reboot can take seconds, and Home moves on (plan A4)
        plenty_shell::family::ask_within(self.0, pkg, "status", None, None, 3_000)
            .map(|b| plenty_sync::family::Status::from_bundle(&b))
    }
    fn sync_state(&self, pkg: &str) -> Option<plenty_sync::state::SyncState> {
        // Getting your things (0.36.7, A23): the app's state, with its first pull's progress (Plenty Core 0.35.4)
        let b = plenty_shell::family::ask_within(
            self.0,
            pkg,
            plenty_sync::family::STATE,
            None,
            None,
            3_000,
        );
        plenty_sync::family::state_from(b.as_ref())
    }
    fn label(&self, pkg: &str) -> Option<String> {
        plenty_shell::family::app_label(self.0, pkg)
    }
    fn app_version(&self, pkg: &str) -> Option<i64> {
        plenty_shell::family::app_version(self.0, pkg)
    }
    fn icon(&self, pkg: &str, size: i32) -> Option<Vec<u8>> {
        plenty_shell::family::app_icon(self.0, pkg, size)
    }
    fn join_once(
        &self,
        pkg: &str,
        link: &str,
        device: &str,
        then: Box<dyn FnOnce(Option<String>) + Send>,
    ) {
        let pick = plenty_shell::files::Pick::JoinOnce(pkg.into(), link.into(), device.into());
        if let Err(e) = plenty_shell::files::pick(self.0, &pick, then) {
            self.0.log(&format!("join-once couldn't start ({e})"));
        }
    }
    fn offset(&self, at: i64) -> i64 {
        use plenty_sync::calendar_bridge::Zone;
        plenty_shell::zone::PhoneZone::new(self.0).offset(at)
    }
    fn zone_id(&self) -> String {
        use plenty_sync::calendar_bridge::Zone;
        plenty_shell::zone::PhoneZone::new(self.0).id()
    }
    fn copy(&self, text: &str) -> bool {
        plenty_shell::files::copy_text(self.0, "Plenty Connect", text).is_ok()
    }
    fn send_email(&self, url: &str) -> bool {
        plenty_shell::files::open_link(self.0, url).is_ok()
    }
    fn save_file(&self, name: &str, bytes: Vec<u8>, then: Box<dyn FnOnce(bool) + Send>) {
        let phone = self.0;
        let pick = plenty_shell::files::Pick::Create("*/*".into(), name.into());
        let _ = plenty_shell::files::pick(phone, &pick, move |got| {
            then(got.is_some_and(|address| {
                plenty_shell::files::write(phone, &address, &bytes).is_ok()
            }));
        });
    }
    fn h24(&self) -> bool {
        plenty_shell::phone::uses_24_hour(self.0)
    }
    fn print(&self, title: &str, pdf: &[u8]) -> Result<(), String> {
        if !plenty_shell::print::available(self.0) {
            return Err("This phone can't print.".into());
        }
        // a file of the app's own, kept until printing is done (the next print replaces it)
        let dir = self
            .0
            .files()
            .ok_or_else(|| "The app's folder isn't there.".to_string())?
            .join("print");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file = dir.join("emergency-sheet.pdf");
        std::fs::write(&file, pdf).map_err(|e| e.to_string())?;
        plenty_shell::print::print(self.0, &file, title)
    }
    fn pick_file(&self, then: Box<dyn FnOnce(Option<String>) + Send>) {
        let pick = plenty_shell::files::Pick::Open("*/*".into());
        if plenty_shell::files::pick(self.0, &pick, then).is_err() {
            self.0.log("the file picker couldn't be opened");
        }
    }
    fn display_name(&self, address: &str) -> Option<String> {
        plenty_shell::files::display_name(self.0, address)
    }
    fn open_read(&self, address: &str) -> Option<(Box<dyn std::io::Read + Send>, u64)> {
        let f = plenty_shell::files::open_read(self.0, address).ok()?;
        let size = f.metadata().map(|m| m.len()).unwrap_or(0);
        Some((Box::new(f), size))
    }
    fn country(&self) -> String {
        plenty_shell::phone::country(self.0).unwrap_or_else(|| "AU".into())
    }
    fn android(&self) -> String {
        // API level to Android version, for feedback's details
        match plenty_shell::phone::sdk(self.0) {
            36 => "16".into(),
            35 => "15".into(),
            34 => "14".into(),
            33 => "13".into(),
            32 | 31 => "12".into(),
            30 => "11".into(),
            29 => "10".into(),
            28 => "9".into(),
            27 => "8.1".into(),
            n => format!("API {n}"),
        }
    }
    fn sdk(&self) -> i32 {
        plenty_shell::phone::sdk(self.0)
    }
    fn model(&self) -> String {
        plenty_shell::phone::device_name(self.0)
    }
    fn open_system(&self, page: &str) {
        let _ = plenty_shell::files::open_system(self.0, page);
    }
    fn secure_screen(&self, on: bool) {
        let _ = plenty_shell::files::secure_screen(self.0, on);
    }
    fn watch_screenshots(&self) {
        let _ = plenty_shell::files::watch_screenshots(self.0);
    }
    fn screenshot_tried(&self) -> bool {
        plenty_shell::files::screenshot_tried(self.0)
    }
    fn screenshot_once(&self) {
        let _ = plenty_shell::files::screenshot_once(self.0, "Plenty Connect");
    }
    fn has_camera(&self) -> bool {
        plenty_shell::permission::has(self.0, plenty_shell::permission::CAMERA)
    }
    fn ask_camera(&self) {
        let _ = plenty_shell::permission::ask(self.0, &[plenty_shell::permission::CAMERA]);
    }
    fn ask_fingerprint(&self, then: Box<dyn FnOnce(bool) + Send>) {
        let title = plenty_ui::words::word("plenty_core_lock_fingerprint").to_string();
        let cancel = plenty_ui::words::word("cancel").to_string();
        let asked = plenty_shell::biometric::ask(self.0, &title, &cancel, move |a| {
            then(matches!(a, plenty_shell::biometric::Answer::Yes));
        });
        if asked.is_err() {
            self.0.log("the fingerprint prompt couldn't be opened");
        }
    }
    fn joined_here(&self) -> Option<(String, plenty_sync::family::Status)> {
        plenty_shell::family::joined_here(self.0)
    }
    fn code_from(&self, pkg: &str) -> Result<plenty_sync::link::JoinLink, String> {
        plenty_sync::family::code_from(
            plenty_shell::family::ask(self.0, pkg, "code", None, None).as_ref(),
        )
    }
    fn interval_to(&self, pkg: &str, minutes: i32) {
        let _ =
            plenty_shell::family::ask(self.0, pkg, "interval", Some(&minutes.to_string()), None);
    }
    fn open_app(&self, pkg: &str) {
        let _ = plenty_shell::family::open_app(self.0, pkg);
    }
    fn sync_through(&self, pkg: &str, method: &str) -> Option<String> {
        let answer = plenty_shell::family::ask(self.0, pkg, method, None, None);
        plenty_sync::family::said(answer.as_ref(), "That didn't work. Try again in a moment.")
    }
    fn leave_app(&self, pkg: &str) -> bool {
        plenty_shell::family::ask(self.0, pkg, "leave", None, None)
            .is_some_and(|b| plenty_sync::family::said(Some(&b), "").is_none())
    }
    fn donors(&self) -> Vec<(String, plenty_sync::family::Status)> {
        plenty_shell::family::donors(self.0)
    }
    fn ask_code(&self, pkg: &str) -> Option<plenty_sync::family::Bundle> {
        plenty_shell::family::ask_within(self.0, pkg, "code", None, None, 5_000)
    }
    fn scan_qr(
        &self,
        prompt: &str,
        then: Box<dyn FnOnce(plenty_ui::join_start::Scanned) + Send + 'static>,
    ) {
        // the answer goes to `then` once: from the scanner, or (when it couldn't open) straight away
        let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(then)));
        let answer = slot.clone();
        let pick = plenty_shell::files::Pick::Qr(prompt.into());
        let out = plenty_shell::files::pick(self.0, &pick, move |a| {
            let t = answer.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(t) = t {
                t(plenty_shell::join::scanned(
                    plenty_shell::scan::Qr::from_answer(a.as_deref()),
                ));
            }
        });
        if out.is_err() {
            self.0.log("join: the scanner couldn't open");
            let t = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(t) = t {
                t(plenty_ui::join_start::Scanned::Cancelled);
            }
        }
    }
    fn paste(&self) -> Option<String> {
        plenty_shell::files::paste_text(self.0)
    }
    fn installed(&self) -> Vec<(String, Option<String>)> {
        plenty_shell::family::installed(self.0)
            .into_iter()
            .map(|i| (i.package, i.label))
            .collect()
    }
    fn install(&self, package: &str) {
        if let Err(e) = plenty_shell::apps::open(self.0, package, None) {
            self.0.log(&format!("install: nothing could open ({e})"));
        }
    }
    fn files_dir(&self) -> Option<std::path::PathBuf> {
        self.0.files()
    }
    fn plan_ok_asks(&self, channel: &str, asks: &[crate::admin::okask::Ask]) {
        plan_ok(self.0, channel, asks);
    }
    fn opened_place(&self) -> Option<String> {
        plenty_shell::widget::opened_at(self.0, &[])
    }
    fn join_door(&self, pkg: &str, link: &str, device: &str, interval: i32) -> Option<String> {
        let group = plenty_shell::phone::group(self.0);
        let extras = plenty_sync::family::join_extras(link, device, interval, group.as_deref());
        let answer = plenty_shell::family::ask(self.0, pkg, "join", None, Some(&extras));
        plenty_sync::family::said(answer.as_ref(), "Couldn't join.")
    }
}

#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let app2 = app.clone();
    // Android's Stop and Start: two-step asks only while the app is in front
    let listened = slint::android::init_with_event_listener(app, |e| {
        use slint::android::android_activity::{MainEvent, PollEvent};
        match e {
            PollEvent::Main(MainEvent::Stop) => {
                crate::signin::FOREGROUND.store(false, std::sync::atomic::Ordering::Relaxed)
            }
            PollEvent::Main(MainEvent::Start) => {
                crate::signin::FOREGROUND.store(true, std::sync::atomic::Ordering::Relaxed)
            }
            // a join link that came in while the app was open (PlentyActivity keeps the new intent)
            PollEvent::Main(MainEvent::Resume { .. }) => {
                let _ = slint::invoke_from_event_loop(crate::link_arrived);
            }
            _ => {}
        }
    });
    if listened.is_err() {
        return;
    }
    // the phone kept for the whole process, and told about this screen each time it starts (Plenty Core 0.12.0: a
    // screen started again in the same process kept the first one's, so pickers and permissions did nothing)
    let Ok(phone) = ShellPhone::kept(&app2) else {
        return;
    };
    let client = CLIENT
        .get_or_init(|| crate::phone::Phone::open(phone))
        .clone();
    if client.is_none() {
        phone.log("the Plenty Connect client couldn't be made");
    }
    let opened = plenty_shell::widget::opened_link(phone, "plentyconnect");
    if let Ok(w) = ConnectWindow::new() {
        // the start work that waits for the first frame starts once it's drawn (Plenty Core 0.34.4)
        crate::wire_first_frame(&w);
        crate::run(&w, client, Arc::new(Android(phone)), opened);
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

/// The I'm OK check's notices as Core's reminders (0.36.6): a loud channel of their own, no buttons (a tap opens the
/// app, which Android does only once the phone is unlocked).
fn plan_ok(phone: &ShellPhone, channel: &str, asks: &[crate::admin::okask::Ask]) {
    use plenty_shell::remind::{self, Reminder};
    if !asks.is_empty() {
        if let Err(e) =
            plenty_shell::notify::channel(phone, crate::admin::okask::CHANNEL, channel, true)
        {
            phone.log(&format!("I'm OK: the channel couldn't be made ({e})"));
        }
    }
    let list: Vec<Reminder> = asks
        .iter()
        .map(|a| {
            let mut r = Reminder::new(&a.id, a.at, a.note);
            r.title.clone_from(&a.title);
            r.text.clone_from(&a.text);
            r.channel = crate::admin::okask::CHANNEL.into();
            r.open.clone_from(&a.open);
            r
        })
        .collect();
    if let Err(e) = remind::plan_kind(phone, crate::admin::okask::KIND, &list) {
        phone.log(&format!("I'm OK: the notices couldn't be planned ({e})"));
    }
}

/// The shell's reminder hook, with the app open or closed: after each I'm OK notice, a restart, an update or a time
/// change, the next days are planned again from the kept state.
fn reminder(event: &plenty_shell::remind::Event, phone: &ShellPhone) {
    use plenty_shell::remind::Event;
    use plenty_sync::calendar_bridge::Zone;
    let ours = match event {
        Event::Shown { id } | Event::Late { id, .. } | Event::Missed { id, .. } => {
            id.starts_with(crate::admin::okask::KIND)
        }
        Event::Reset { .. } => true,
        Event::Older { .. } => false,
    };
    if !ours {
        return;
    }
    let zone = plenty_shell::zone::PhoneZone::new(phone);
    let off = |t: i64| zone.offset(t);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0));
    let asks = crate::admin::okask::plan_again(phone.files(), now, &off);
    plan_ok(phone, &crate::admin::okask::channel_name(), &asks);
}

plenty_shell::app_hooks! {
    background: plenty_shell::defaults::background,
    door: door,
    notification: plenty_shell::defaults::notification,
    reminder: reminder,
}
