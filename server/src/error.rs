//! A refusal, as the Node server gives it (`auth.mjs` `HttpError`): a status, a code and plain words, and sometimes
//! more for the phone beside them. It leaves as `{ ...extra, error, message }`, encrypted when the request was.

use serde_json::{Map, Value};

/// A refusal with its status, code and words.
#[derive(Debug, Clone)]
pub struct HttpError {
    /// The HTTP status.
    pub status: u16,
    /// The code (`auth`, `box`, `not-found`, …).
    pub code: String,
    /// The plain words.
    pub message: String,
    /// More for the phone, put first in the answer (`{ offset }` for an upload).
    pub extra: Option<Box<Map<String, Value>>>,
}

impl HttpError {
    /// A refusal.
    pub fn new(status: u16, code: &str, message: impl Into<String>) -> HttpError {
        HttpError {
            status,
            code: code.to_string(),
            message: message.into(),
            extra: None,
        }
    }

    /// The answer's body: `{ ...extra, error, message }`.
    pub fn body(&self) -> Value {
        let mut m = self.extra.as_deref().cloned().unwrap_or_default();
        m.insert("error".into(), Value::String(self.code.clone()));
        m.insert("message".into(), Value::String(self.message.clone()));
        Value::Object(m)
    }
}

/// Anything gone wrong inside the server that isn't a refusal: the Node server's 500.
impl From<rusqlite::Error> for HttpError {
    fn from(e: rusqlite::Error) -> HttpError {
        crate::log::line(&format!("plenty-connect: error {e}"));
        server_error()
    }
}

/// The Node server's words for something gone wrong inside it.
pub fn server_error() -> HttpError {
    HttpError::new(
        500,
        "server",
        "Something went wrong on the server. Check its log.",
    )
}
