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
pub const APPS: [AppEntry; 19] = [
    app!(
        "calendar",
        "Calendar",
        ["calendar"],
        ["calendars", "events"],
        "calendars and events"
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
        ["contacts", "calls", "messages"],
        "contacts, calls and messages"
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

/// Whether a phone's app may sync: Plenty Connect, apps the list doesn't have, and a server with no list may (`allowed`).
pub fn allowed(house: Option<&serde_json::Value>, app: &str) -> bool {
    let Some(e) = entry_for(app) else { return true };
    let map = house.and_then(|h| h.get("apps")).filter(|a| !a.is_null());
    map.is_none() || is_on(house, e.key)
}
