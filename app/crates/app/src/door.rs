//! Plenty Connect's door, for the other Plenty apps on the phone (the Kotlin `ConnectFamilyProvider`): its status, a
//! one-time join code for the app asking ("Use Plenty Connect?" and "Welcome back" in other apps), joining with a code
//! handed in, and leaving. It syncs nothing of its own, so sync and resync say so (Plenty Core's `answer` words it).
//!
//! 0.35.0 (plan S6, the Connect app's side): its status says when it last heard from the server (`checked`, Plenty
//! Core 0.34.0's donor order), and when the server refuses its own `join-codes` call because this phone was removed
//! or replaced, it answers the asking app with the bare word `removed` (never the server's sentence), so Core moves on
//! to the next joined app instead of showing this app's refusal as the asking app's problem.

use plenty_sync::family::{Door, Started, Status, REMOVED};
use plenty_sync::link::JoinLink;
use std::sync::Arc;

use crate::phone::Phone;

/// The door over the app's client.
pub struct ConnectDoor {
    phone: Arc<Phone>,
    group: Option<String>,
}

impl ConnectDoor {
    /// The door; `group` is this phone's group (`plenty_shell::phone::group`).
    pub fn new(phone: Arc<Phone>, group: Option<String>) -> Self {
        ConnectDoor { phone, group }
    }
}

impl Door for ConnectDoor {
    fn status(&self) -> Status {
        let c = &self.phone.client;
        Status {
            joined: c.is_joined(),
            server: c.server_id(),
            house: c.server_name(),
            person: c.person_name(),
            device: c.device_name(),
            // this app never syncs collections of its own
            last_sync: 0,
            problem: None,
            can: Vec::new(),
            group: self.group.clone(),
            // when it last heard from the server: the donor order asks this app first, then the freshest
            checked: c.last_heard(),
            ..Status::default()
        }
    }

    fn can_sync_now(&self) -> bool {
        false
    }

    // never asked (can_sync_now is false, so the door says this app can't sync from here)
    fn sync(&self, _resync: bool) -> Started {
        Started::Queued
    }

    fn code(&self, app: &str) -> Result<Option<String>, String> {
        match self.phone.client.join_codes(&[app]) {
            Ok(codes) => Ok(codes.into_iter().find(|(a, _)| a == app).map(|(_, l)| l)),
            Err(e) => Err(refusal(&e)),
        }
    }

    fn join(&self, link: &JoinLink, device: &str, _interval: Option<i32>) -> Result<(), String> {
        let device: String = device.chars().take(60).collect();
        self.phone
            .client
            .join(link, &device, None)
            .map(|_| ())
            .map_err(|e| connect_api::problem(&e).text)
    }

    fn leave(&self) {
        let _ = self.phone.client.leave(false);
    }

    // this app has no background sync to time
    fn interval(&self, _minutes: i32) {}
}

/// What the door says when the server refused a join code: the bare `removed` when this phone was taken off (or a
/// newer install replaced it), so the asking app tries the next one; otherwise the server's words.
fn refusal(e: &plenty_sync::SyncError) -> String {
    if matches!(e.code.as_str(), "removed" | "replaced") {
        REMOVED.to_string()
    } else {
        connect_api::problem(e).text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_removed_phone_answers_the_bare_word() {
        let removed =
            plenty_sync::SyncError::new("removed", "This phone was removed from the server.");
        assert_eq!(refusal(&removed), REMOVED);
        let replaced =
            plenty_sync::SyncError::new("replaced", "A newer install of this app took over.");
        assert_eq!(refusal(&replaced), REMOVED);
        let other = plenty_sync::SyncError::new("unreachable", "Can't reach the server.");
        assert_ne!(refusal(&other), REMOVED);
        // Core reads it as removed and moves on to the next app
        let mut b = plenty_sync::family::Bundle::new();
        b.insert(
            "problem".into(),
            plenty_sync::family::Value::Text(refusal(&removed)),
        );
        assert_eq!(
            plenty_sync::family::donor_says(Some(&b)),
            plenty_sync::family::DonorSays::Removed
        );
    }
}
