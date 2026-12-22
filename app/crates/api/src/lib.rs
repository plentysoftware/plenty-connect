//! Plenty Connect's own calls to the server (today's `Api.kt`): every request is signed with this phone's key and goes
//! over the encrypted link (Plenty Core's [`Client`]). The admin side uses the same routes as the web page
//! (`/api/v1/web/…`): the server lets an admin's phone use them, and nobody else's.

use plenty_sync::{Client, SyncError};
use serde_json::{Map, Value};

/// What went wrong, in words for people (`Api.Problem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The server's error code (which field was wrong, `name-taken`, `slow`…), when it said one.
    pub code: Option<String>,
    /// Its HTTP status, 0 when the server wasn't reached.
    pub status: u16,
    /// What to show.
    pub text: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

impl std::error::Error for Problem {}

/// The words the app says itself (`Api.wordsFor`): the encrypted link is needed (400 `box`), the app is older than
/// the server's signatures (426), the name is taken, too many tries for now. `None`: the server's own words say it.
pub fn words_for(code: Option<&str>, status: u16) -> Option<&'static str> {
    if status == 426 || code == Some("update-app") {
        Some("Your Plenty Connect server is newer than this app. Update Plenty Connect on this phone, then try again.")
    } else if status == 400 && code == Some("box") {
        Some("This server only takes encrypted requests. Update the app, or join the server again with a new QR code.")
    } else if code == Some("name-taken") {
        Some("Someone on this server already has that name (or one that looks the same). Use another, like adding an initial.")
    } else if status == 429 || code == Some("slow") {
        Some("That's been done a lot just now. Wait a little while, then try again.")
    } else {
        None
    }
}

const UNKNOWN: &str = "Something went wrong, and the server didn't say what. Try again.";

/// A problem from Plenty Core's client, in the app's words (`Api.problem`).
pub fn problem(e: &SyncError) -> Problem {
    let code = (!e.code.is_empty()).then(|| e.code.clone());
    let text = match words_for(code.as_deref(), e.status) {
        Some(own) => own.to_string(),
        None if !e.message.trim().is_empty() => e.message.clone(),
        None => UNKNOWN.to_string(),
    };
    Problem {
        code,
        status: e.status,
        text,
    }
}

/// The app's calls, on a joined client.
pub struct Api<'a> {
    client: &'a Client,
}

impl<'a> Api<'a> {
    /// The calls for this phone.
    pub fn new(client: &'a Client) -> Api<'a> {
        Api { client }
    }

    /// Any call (`Api.call`): its answer as an object (an empty one when the server sent something else).
    pub fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Map<String, Value>, Problem> {
        match self.client.call(method, path, body) {
            Ok(Value::Object(m)) => Ok(m),
            Ok(_) => Ok(Map::new()),
            Err(e) => Err(problem(&e)),
        }
    }

    /// The web page's routes, for an admin's phone: `path` is what follows `/api/v1/web/` (`overview`, `people/per_…`).
    pub fn web(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Map<String, Value>, Problem> {
        self.call(
            method,
            &format!("/api/v1/web/{}", path.trim_start_matches('/')),
            body,
        )
    }

    /// The things a person who isn't an admin may see of their own (`/api/v1/mine/…`).
    pub fn mine(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Map<String, Value>, Problem> {
        self.call(
            method,
            &format!("/api/v1/mine/{}", path.trim_start_matches('/')),
            body,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_apps_own_words_for_four_answers_and_the_servers_for_the_rest() {
        assert!(words_for(None, 426)
            .is_some_and(|w| w.starts_with("Your Plenty Connect server is newer")));
        assert!(words_for(Some("box"), 400).is_some());
        assert!(words_for(Some("name-taken"), 409).is_some());
        assert!(words_for(Some("slow"), 429).is_some());
        assert_eq!(words_for(Some("not-found"), 404), None);
        let p = problem(
            &SyncError::new("not-found", "That person isn't on this server.").with_status(404),
        );
        assert_eq!(p.text, "That person isn't on this server.");
        assert_eq!(problem(&SyncError::new("", " ")).text, UNKNOWN);
    }

    #[test]
    fn a_request_the_phone_could_not_lock_says_plenty_cores_words() {
        // Plenty Core 0.34.2: a request that can't be sealed isn't sent (no status), and isn't the server's 400 `box`
        let words = "This phone couldn't lock the request, so it wasn't sent. Try again.";
        assert_eq!(problem(&SyncError::new("box", words)).text, words);
    }
}
