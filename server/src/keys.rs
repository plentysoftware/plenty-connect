//! `keys.json` and the data key (`server/docs/DATA.md`, "keys.json"). Reading only, for now.

use plenty_crypto::encoding::unb64u;
use plenty_crypto::keys::Key;
use serde_json::Value;
use std::path::Path;

/// Something wrong with the server's keys, in plain words.
#[derive(Debug, thiserror::Error)]
pub enum KeysError {
    /// `keys.json` isn't there or can't be read.
    #[error("{0} can't be read. Without it the server can't read its data.")]
    Unreadable(String),
    /// `keys.json` isn't JSON (the Node server's words).
    #[error(
        "{0} is damaged. Restore it from a backup: without it the server can't read its data."
    )]
    Damaged(String),
}

/// What `keys.json` holds (the data key separately: it may come from `PLENTY_DATA_KEY_FILE`).
pub struct Keys {
    /// The whole file, as JSON.
    pub json: Value,
    /// The data key, if there is one that's 32 bytes.
    pub data_key: Option<Key>,
}

impl Keys {
    /// Reads `<dir>/keys.json`, and the data key from `PLENTY_DATA_KEY_FILE` when that's set, as the Node server does.
    pub fn read(dir: &Path) -> Result<Keys, KeysError> {
        let file = dir.join("keys.json");
        let name = file.display().to_string();
        let text =
            std::fs::read_to_string(&file).map_err(|_| KeysError::Unreadable(name.clone()))?;
        let json: Value = serde_json::from_str(&text).map_err(|_| KeysError::Damaged(name))?;
        let encoded = match std::env::var("PLENTY_DATA_KEY_FILE") {
            Ok(path) => std::fs::read_to_string(path)
                .ok()
                .map(|s| s.trim().to_string()),
            Err(_) => json
                .get("dataKey")
                .and_then(Value::as_str)
                .map(str::to_string),
        };
        let data_key = encoded
            .and_then(|s| unb64u(&s).ok())
            .and_then(|b| Key::from_slice(&b).ok());
        Ok(Keys { json, data_key })
    }

    /// Whether `keys.json` has a field.
    pub fn has(&self, field: &str) -> bool {
        self.json
            .get(field)
            .is_some_and(|v| !v.is_null() && v != &Value::Bool(false) && v != "")
    }
}
