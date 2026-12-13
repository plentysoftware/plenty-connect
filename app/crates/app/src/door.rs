//! Plenty Connect's door, for the other Plenty apps on the phone (the Kotlin `ConnectFamilyProvider`): its status, a
//! one-time join code for the app asking ("Use Plenty Connect?" and "Welcome back" in other apps), joining with a code
//! handed in, and leaving. It syncs nothing of its own, so sync and resync say so (Plenty Core's `answer` words it).

use plenty_sync::family::{Door, Status};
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
        }
    }

    fn can_sync_now(&self) -> bool {
        false
    }

    fn sync(&self, _resync: bool) {}

    fn code(&self, app: &str) -> Result<Option<String>, String> {
        match self.phone.client.join_codes(&[app]) {
            Ok(codes) => Ok(codes.into_iter().find(|(a, _)| a == app).map(|(_, l)| l)),
            Err(e) => Err(connect_api::problem(&e).text),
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
