//! Which Plenty apps this household syncs (`src/apps.mjs`): the list, in the menu's order, and the app switches.

/// One app: its key, name, the app keys phones use for it, its collections and what it syncs.
pub struct AppEntry {
    /// The key (`calendar`).
    pub key: &'static str,
    /// Its name as people know it.
    pub name: &'static str,
    /// The app keys phones send for it.
    pub apps: &'static [&'static str],
    /// The collections it keeps.
    pub colls: &'static [&'static str],
    /// What it syncs, in words.
    pub syncs: &'static str,
}

macro_rules! app {
    ($k:expr, $n:expr, [$($a:expr),*], [$($c:expr),*], $s:expr) => {
        AppEntry { key: $k, name: $n, apps: &[$($a),*], colls: &[$($c),*], syncs: $s }
    };
}

/// Every app, in the order the menu shows them.
pub const APPS: [AppEntry; 26] = [
    app!(
        "calendar",
        "Calendar",
        ["calendar"],
        ["calendars", "events", "shifts"],
        "calendars, events and saved shifts"
    ),
    app!(
        "notes",
        "Notes",
        ["notes"],
        ["notes"],
        "notes and their files"
    ),
    app!(
        "todo",
        "To Do",
        ["todo"],
        ["todo"],
        "to-do and shopping lists"
    ),
    app!(
        "talk",
        "Talk",
        ["talk", "phone", "messages", "contacts"],
        ["contacts", "calls", "messages", "scam-reports", "talk-extras", "scam-list", "mycard"],
        "contacts, calls, messages, scam reports and lists, and Talk's colours and call notes"
    ),
    app!(
        "restock",
        "Restock",
        ["restock"],
        [],
        "the shopping list, pantry and prices your household finds"
    ),
    app!(
        "recipes",
        "Recipes",
        ["recipes"],
        ["recipes", "mealplan"],
        "recipes and the meal plan"
    ),
    app!(
        "wallet",
        "Wallet",
        ["wallet"],
        ["wallet"],
        "cards, passes and tickets"
    ),
    app!(
        "budget",
        "Budget",
        ["budget"],
        ["budget"],
        "accounts, entries, plans, bills and goals"
    ),
    app!(
        "pricetracker",
        "Price Tracker",
        ["pricetracker"],
        ["pricetracker"],
        "what you watch, its price history and settings"
    ),
    app!(
        "refuel",
        "Refuel",
        ["refuel"],
        ["refuel"],
        "your cars, saved stations and chargers, discounts, alerts and fill-ups"
    ),
    app!(
        "music",
        "Music",
        ["music"],
        [],
        "song finds, requests and speakers"
    ),
    app!(
        "maps",
        "Maps",
        ["maps"],
        ["places", "tracks"],
        "saved places, tracks and map files"
    ),
    app!(
        "plants",
        "Plants",
        ["plants"],
        ["planthomes", "plants"],
        "plants, homes and care journals"
    ),
    app!(
        "clock",
        "Clock",
        ["clock"],
        ["alarms"],
        "alarms, timers and world clocks"
    ),
    app!(
        "recorder",
        "Voice Recorder",
        ["recorder"],
        ["recordings"],
        "recordings and transcripts"
    ),
    app!(
        "warranty",
        "Warranty",
        ["warranty"],
        ["warranties"],
        "warranties, receipts and claims"
    ),
    app!(
        "bookmarks",
        "Bookmarks",
        ["bookmarks"],
        ["bookmarks"],
        "links, folders, the reading list and page copies"
    ),
    app!(
        "weather",
        "Weather",
        ["weather"],
        ["weather"],
        "your places and settings"
    ),
    app!(
        "mail",
        "Mail",
        ["mail"],
        ["mailsettings"],
        "a locked backup of mail settings, never mail"
    ),
    app!(
        "files",
        "Files",
        ["files"],
        [],
        "settings, and files people send each other"
    ),
    app!(
        "gallery",
        "Gallery",
        ["gallery"],
        ["photoshares"],
        "settings, and photos people send each other"
    ),
    // 0.32.0: Little Joey (a baby tracker: two parents sharing live, daycare as log only)
    app!(
        "littlejoey",
        "Little Joey",
        ["littlejoey"],
        ["littlejoey"],
        "children, entries, timers and family notes"
    ),
    // 0.34.0: Plenty Code Scanner (a scanner and maker for barcodes, QR codes and NFC tags)
    app!(
        "codescanner",
        "Code Scanner",
        ["codescanner"],
        ["codes"],
        "scanned and made codes, folders, styles, count lists, My card and search sites"
    ),
    // Plenty News 0.1.0: feeds and folders, what's read, liked and saved stories, how Today looks
    app!(
        "news",
        "News",
        ["news"],
        ["news"],
        "feeds and folders, what you've read, liked and saved stories"
    ),
    // Plenty Health: both collections under the one switch; never shown on the web page (only that its data is
    // there, with Download)
    app!(
        "health",
        "Health",
        ["health"],
        ["health", "cycle"],
        "food, water, workouts, sleep, weight, fasts and goals, and the cycle (if the person syncs it)"
    ),
    // 0.34.0: Plenty Find
    app!(
        "find",
        "Find",
        ["find"],
        ["find"],
        "where you are and your history, places and their alerts, who sees you, drives and safety alerts"
    ),
];

/// The app with this key (`appOf`).
pub fn app_of(key: &str) -> Option<&'static AppEntry> {
    APPS.iter().find(|a| a.key == key)
}

/// The entry for a phone's app key or whole id (`org.plentysoftware.notes.debug`), if the list has it (`entryFor`).
pub fn entry_for(app: &str) -> Option<&'static AppEntry> {
    let k = app.strip_prefix("org.plentysoftware.").unwrap_or(app);
    let k = k.strip_suffix(".debug").unwrap_or(k);
    APPS.iter().find(|a| a.apps.contains(&k))
}

/// Whether an app is on in the household's settings (`isOn`).
pub fn is_on(house: Option<&serde_json::Value>, key: &str) -> bool {
    house.and_then(|h| h.get("apps")).and_then(|a| a.get(key))
        == Some(&serde_json::Value::Bool(true))
}

/// On (`Some(true)`), off (`Some(false)`: an admin turned it off) or not decided yet (`None`), as `state` (0.30.0).
pub fn state(house: Option<&serde_json::Value>, key: &str) -> Option<bool> {
    house
        .and_then(|h| h.get("apps"))
        .and_then(|a| a.get(key))
        .and_then(serde_json::Value::as_bool)
}

/// What a phone may do with its app (`allowed`): sync, be refused (an admin turned it off), or switch an undecided app
/// on by syncing it (0.30.0: anyone's phone switches an app on the first time it syncs it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum May {
    /// It may sync.
    Yes,
    /// An admin turned it off.
    Off,
    /// Nobody has decided: this sync switches it on.
    SwitchOn(&'static str),
}

/// Whether a phone's app may sync: Plenty Connect, apps the list doesn't have, and a server with no list may.
pub fn allowed(house: Option<&serde_json::Value>, app: &str) -> May {
    let Some(e) = entry_for(app) else {
        return May::Yes;
    };
    let map = house.and_then(|h| h.get("apps")).filter(|a| !a.is_null());
    if map.is_none() {
        return May::Yes;
    }
    match state(house, e.key) {
        Some(true) => May::Yes,
        Some(false) => May::Off,
        None => May::SwitchOn(e.key),
    }
}

/// What a phone is told when an admin has turned its app off (0.30.0).
pub fn off_words(name: &str) -> String {
    format!("Can't sync {name}. Your admin has turned it off on this server. Ask them to turn it on. Nothing on this phone is lost.")
}

/// Switches an undecided app on, as its first sync does, with the audit log's note (`device`: which phone, if known).
pub fn switch_on(
    s: &mut crate::store::Store,
    key: &str,
    device: Option<&str>,
) -> Result<(), crate::error::HttpError> {
    let mut h = s.house()?.unwrap_or_else(|| serde_json::json!({}));
    let mut apps = h
        .get("apps")
        .and_then(serde_json::Value::as_object)
        .cloned()
        .unwrap_or_default();
    apps.insert(key.to_string(), serde_json::Value::Bool(true));
    crate::json::set(&mut h, "apps", serde_json::Value::Object(apps));
    s.meta_set("house", &h)?;
    s.note(
        "app-on",
        &serde_json::json!({ "app": key, "device": device, "first": true }),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use plenty_model::family::FAMILY;
    use std::collections::BTreeSet;

    /// The app key a phone sends for a family package (`org.plentysoftware.notes` → `notes`).
    fn key_of(package: &str) -> &str {
        package
            .strip_prefix("org.plentysoftware.")
            .unwrap_or(package)
    }

    /// One family list (plan S8, SYNC-06, CORE-03): every Plenty app that syncs, in Plenty Core's generated list at
    /// the pinned tag, has an entry here, and every app key here is a family app that syncs. The next new app can't
    /// be missing from either side again.
    #[test]
    fn apps_agree_with_core() {
        let core: BTreeSet<&str> = FAMILY
            .iter()
            .filter(|a| a.syncs)
            .map(|a| key_of(a.package))
            .collect();
        let here: BTreeSet<&str> = APPS.iter().flat_map(|e| e.apps.iter().copied()).collect();
        let missing_here: Vec<_> = core.difference(&here).collect();
        let missing_in_core: Vec<_> = here.difference(&core).collect();
        assert!(
            missing_here.is_empty(),
            "Plenty Core's family list has apps that sync, with no entry in APPS: {missing_here:?}"
        );
        assert!(
            missing_in_core.is_empty(),
            "APPS has app keys that aren't family apps that sync in Plenty Core's list: {missing_in_core:?}"
        );
        // an app that doesn't sync (Plenty Connect itself, Calculator, Camera) has no entry
        for a in FAMILY.iter().filter(|a| !a.syncs) {
            assert!(entry_for(a.package).is_none(), "{}", a.package);
        }
    }

    /// Once Plenty Core lists an app's collections (the data-kind contract), they are the ones the server keeps for
    /// it: each package's are among its entry's, and together the entry's packages name all of them.
    #[test]
    fn collections_agree_with_core() {
        for e in &APPS {
            let mut named = BTreeSet::new();
            for a in FAMILY
                .iter()
                .filter(|a| e.apps.contains(&key_of(a.package)))
            {
                for c in a.collections {
                    assert!(
                        e.colls.contains(c),
                        "{} names collection {c}, which the server's {} entry doesn't keep",
                        a.package,
                        e.key
                    );
                    named.insert(*c);
                }
            }
            if !named.is_empty() {
                let here: BTreeSet<&str> = e.colls.iter().copied().collect();
                assert_eq!(
                    named, here,
                    "{}: Plenty Core's collections and the server's differ",
                    e.key
                );
            }
        }
    }
}
