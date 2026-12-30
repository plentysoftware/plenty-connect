//! This phone's Plenty Connect client: plenty-sync's client, signing with the Keystore key the Kotlin app made
//! (`plenty-connect-connect`), keeping its details in a plenty-store in the app's folder. The first time the Rust app
//! opens over the Kotlin one, the join details are brought across from the Kotlin app's `plenty_connect` preferences
//! under the same names (with `connect.` in front), so a joined phone stays joined.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use plenty_model::source::Ledger;
use plenty_store::takeover::Pref;
use plenty_sync::Client;

/// The app's short name on the server, as the Kotlin app gives it (`Connect.appKey`).
pub const APP: &str = "connect";

/// The Kotlin preferences file the join details are in.
pub const OLD_PREFS: &str = "plenty_connect.xml";

/// The Kotlin preferences file that says the welcome was done (`plenty_welcome_done` in `Prefs`).
pub const OLD_WELCOME: &str = "Prefs.xml";

/// The Kotlin app's own preferences (`sync_minutes`).
pub const OLD_APP: &str = "plenty_connect_app.xml";

/// Set once the takeover has been tried, so it never runs over newer details.
const TAKEN: &str = "connect_app.takeover_done";

/// Set once the welcome is done.
pub const WELCOME_DONE: &str = "connect_app.welcome_done";

/// The client and its store.
pub struct Phone {
    /// The client.
    pub client: Client,
    /// Where its details are kept.
    pub store: Arc<plenty_store::Store>,
}

/// Brings the Kotlin app's join details (Plenty Core's `client::take_over`) and its welcome across, once.
/// `shared_prefs` is the Kotlin app's `shared_prefs` folder; the old files are never touched. Returns how many join
/// details came across.
pub fn take_over(store: &dyn Ledger, shared_prefs: &Path) -> usize {
    if store.get(TAKEN).ok().flatten().is_some() {
        return 0;
    }
    let read = |name: &str| -> BTreeMap<String, Pref> {
        std::fs::read_to_string(shared_prefs.join(name))
            .ok()
            .and_then(|x| plenty_store::takeover::read_prefs(&x).ok())
            .unwrap_or_default()
    };
    let old: BTreeMap<String, serde_json::Value> = read(OLD_PREFS)
        .into_iter()
        .map(|(k, v)| (k, v.plain()))
        .collect();
    let n = plenty_sync::client::take_over(store, &old).unwrap_or(0);
    // the look, accessibility, region and App lock, under the Kotlin `Prefs` names (plenty-ui reads those)
    let prefs: serde_json::Map<String, serde_json::Value> = read(OLD_WELCOME)
        .into_iter()
        .map(|(k, v)| (k, v.plain()))
        .collect();
    if !prefs.is_empty() {
        let _ = store.put(
            crate::settings::PREFS,
            &serde_json::Value::Object(prefs).to_string(),
        );
    }
    if matches!(
        read(OLD_WELCOME).get("plenty_welcome_done"),
        Some(Pref::Bool(true))
    ) {
        let _ = store.put(WELCOME_DONE, "1");
    }
    // the phone's sync interval for its Plenty apps (the Kotlin app's own preferences)
    if let Some(Pref::Int(m)) = read(OLD_APP).get("sync_minutes") {
        let _ = store.put(crate::home::SYNC_MINUTES, &m.to_string());
    }
    let _ = store.put(TAKEN, "1");
    n
}

impl Phone {
    /// The client for this phone (Android), from the shell's phone, so the screen and the door (with the app closed)
    /// make it the same way: the Keystore key, the store in `files/connect`, and the takeover the first time.
    #[cfg(target_os = "android")]
    pub fn open(shell: &plenty_shell::phone::Phone) -> Option<Arc<Phone>> {
        let files = shell.files()?;
        let store = Arc::new(plenty_store::Store::open(&files.join("connect")).ok()?);
        // Plenty Core 0.35.2: the lock is applied straight after opening, before anything is read. Connect doesn't
        // offer Lock the data on this phone (it keeps no records of its own), so it's always off: a plain file stays
        // as it is, and one left sealed is opened back to plain
        if let Err(e) = plenty_shell::secret::apply_data_lock(shell, store.as_ref(), false) {
            shell.log(&format!("data lock: {e}"));
        }
        if let Some(prefs) = files.parent().map(|d| d.join("shared_prefs")) {
            let n = take_over(store.as_ref(), &prefs);
            if n > 0 {
                shell.log(&format!("brought {n} join details across from the old app"));
            }
        }
        let key =
            plenty_shell::android::KeystoreKey::for_phone(shell, &plenty_shell::key_alias(APP))
                .ok()?;
        let info = plenty_sync::AppInfo {
            app: APP.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            group: plenty_shell::phone::group(shell),
            install: plenty_shell::phone::install(shell),
        };
        let client = Client::new(
            info,
            Arc::new(plenty_sync::http::UreqHttp::new()),
            Arc::new(key),
            store.clone(),
            Arc::new(plenty_sync::SystemClock),
        );
        Some(Arc::new(Phone { client, store }))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const PREFS: &str = r#"<?xml version='1.0' encoding='utf-8' standalone='yes' ?>
<map>
    <string name="server">srv_abc</string>
    <string name="device">dev_123</string>
    <string name="house">Home</string>
    <string name="box_key">AAAA</string>
    <boolean name="signs_v2" value="true" />
    <long name="heard" value="1797134700000" />
    <string name="someone_elses">x</string>
</map>"#;

    fn store() -> (tempfile::TempDir, plenty_store::Store) {
        let d = tempfile::tempdir().unwrap();
        let s = plenty_store::Store::open(&d.path().join("connect")).unwrap();
        (d, s)
    }

    #[test]
    fn a_joined_kotlin_app_stays_joined() {
        let (d, s) = store();
        let prefs = d.path().join("shared_prefs");
        std::fs::create_dir_all(&prefs).unwrap();
        std::fs::write(prefs.join(OLD_PREFS), PREFS).unwrap();
        std::fs::write(
            prefs.join(OLD_APP),
            "<map><int name=\"sync_minutes\" value=\"60\" /></map>",
        )
        .unwrap();
        std::fs::write(
            prefs.join(OLD_WELCOME),
            "<map><boolean name=\"plenty_welcome_done\" value=\"true\" /></map>",
        )
        .unwrap();
        assert_eq!(take_over(&s, &prefs), 6); // server, device, house, box_key, signs_v2, heard
        assert_eq!(
            Ledger::get(&s, "connect.server").unwrap().as_deref(),
            Some("srv_abc")
        );
        assert_eq!(
            Ledger::get(&s, "connect.signs_v2").unwrap().as_deref(),
            Some("1")
        );
        assert_eq!(
            Ledger::get(&s, "connect.heard").unwrap().as_deref(),
            Some("1797134700000")
        );
        assert_eq!(Ledger::get(&s, "connect.someone_elses").unwrap(), None);
        assert_eq!(Ledger::get(&s, WELCOME_DONE).unwrap().as_deref(), Some("1"));
        assert_eq!(
            Ledger::get(&s, crate::home::SYNC_MINUTES)
                .unwrap()
                .as_deref(),
            Some("60")
        );
        // the old files are left as they were
        assert_eq!(
            std::fs::read_to_string(prefs.join(OLD_PREFS)).unwrap(),
            PREFS
        );
        // and it runs once: a later change on the Rust side is never written over
        Ledger::put(&s, "connect.server", "srv_new").unwrap();
        assert_eq!(take_over(&s, &prefs), 0);
        assert_eq!(
            Ledger::get(&s, "connect.server").unwrap().as_deref(),
            Some("srv_new")
        );
    }

    #[test]
    fn a_new_phone_has_nothing_to_bring() {
        let (d, s) = store();
        assert_eq!(take_over(&s, &d.path().join("shared_prefs")), 0);
        assert_eq!(Ledger::get(&s, WELCOME_DONE).unwrap(), None);
    }
}
