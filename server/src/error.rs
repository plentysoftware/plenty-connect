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

/// A value that couldn't be sealed (Plenty Core 0.34.2's seal functions give an error, never empty bytes or a bare
/// `"s1:"`): nothing is stored or sent, and it's the Node server's 500.
impl From<plenty_crypto::CryptoError> for HttpError {
    fn from(e: plenty_crypto::CryptoError) -> HttpError {
        crate::log::line(&format!("plenty-connect: couldn't seal: {e}"));
        server_error()
    }
}

/// The same for the store's own functions, which answer in `rusqlite::Error`: the statement is never run, so nothing
/// unsealed is written.
pub fn not_sealed(e: plenty_crypto::CryptoError) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(Box::new(e))
}

/// The Node server's words for something gone wrong inside it.
pub fn server_error() -> HttpError {
    HttpError::new(
        500,
        "server",
        "Something went wrong on the server. Check its log.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use plenty_crypto::CryptoError;

    #[test]
    fn a_value_that_cannot_be_sealed_is_the_servers_500_and_never_stored() {
        let e = HttpError::from(CryptoError::TooBig);
        assert_eq!((e.status, e.code.as_str()), (500, "server"));
        assert!(matches!(
            not_sealed(CryptoError::TooBig),
            rusqlite::Error::ToSqlConversionFailure(_)
        ));
        let e = HttpError::from(not_sealed(CryptoError::TooBig));
        assert_eq!(e.status, 500);
    }
}
