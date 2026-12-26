//! The server's log: lines to standard error, as the Node server's `console.error`. Only ids and counts, never
//! anything personal. The black-box tests' server also keeps them for `/__test/logs`.

use std::sync::{LazyLock, Mutex};

static KEPT: LazyLock<Mutex<Option<Vec<String>>>> = LazyLock::new(|| Mutex::new(None));

/// Writes one line.
pub fn line(text: &str) {
    eprintln!("{text}");
    if let Ok(mut k) = KEPT.lock() {
        if let Some(v) = k.as_mut() {
            v.push(text.to_string());
        }
    }
}

/// Starts keeping lines (the tests' server), or clears what's kept.
#[cfg(feature = "test-fixtures")]
pub fn keep() {
    if let Ok(mut k) = KEPT.lock() {
        *k = Some(Vec::new());
    }
}

/// What's been kept since `keep`.
#[cfg(feature = "test-fixtures")]
pub fn kept() -> Vec<String> {
    KEPT.lock().ok().and_then(|k| k.clone()).unwrap_or_default()
}
