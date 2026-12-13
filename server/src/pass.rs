//! Each person's passphrase (`auth.mjs`): scrypt (N 2^15, r 8, p 1, 32 bytes) over its NFKC form, only the hash kept.

use plenty_crypto::encoding::{b64u, same, unb64u};
use serde_json::{json, Value};
use unicode_normalization::UnicodeNormalization;

fn stretch(pass: &str, salt: &[u8]) -> Option<Vec<u8>> {
    let params = scrypt::Params::new(15, 8, 1, 32).ok()?;
    let mut out = vec![0u8; 32];
    let text: String = pass.nfkc().collect();
    scrypt::scrypt(text.as_bytes(), salt, &params, &mut out).ok()?;
    Some(out)
}

/// `{ salt, hash }`, as the Node server keeps it (`hashPassphrase`).
pub fn hash(pass: &str) -> Value {
    let salt = plenty_crypto::keys::random_bytes(16);
    let h = stretch(pass, &salt).unwrap_or_default();
    json!({ "salt": b64u(&salt), "hash": b64u(&h) })
}

/// Whether `pass` matches what's kept (`checkPassphrase`), compared in constant time.
pub fn check(pass: &str, stored: &Value) -> bool {
    let (Some(salt), Some(want)) = (
        stored.get("salt").and_then(Value::as_str),
        stored.get("hash").and_then(Value::as_str),
    ) else {
        return false;
    };
    let (Ok(salt), Ok(want)) = (unb64u(salt), unb64u(want)) else {
        return false;
    };
    stretch(pass, &salt).is_some_and(|h| h.len() == want.len() && same(&h, &want))
}

/// What's wrong with a new passphrase, in words, or `None` (`passphraseProblem`).
pub fn problem(pass: &str) -> Option<&'static str> {
    if crate::jsstr::js_len(crate::jsstr::js_trim(pass)) < 12 {
        return Some("Use at least 12 characters. A few random words works well, like \"bin night kettle reef\".");
    }
    if crate::jsstr::js_len(pass) > 200 {
        return Some("That's too long. Keep it under 200 characters.");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_passphrase_hashed_by_node_checks_here() {
        // made by auth.mjs hashPassphrase (Node 22.23, 13 Dec 2026); the second only matches through NFKC
        let node = json!({ "salt": "Lu8YP6nMIloBbz_UYr5hrg", "hash": "FQNWxhq7dkGEzkLxRO8MA0LqJbbgtQj2rkbieovI84w" });
        assert!(check("bin night kettle reef", &node));
        let wide = json!({ "salt": "zv91klzl6-sBI5ZDKxGg9g", "hash": "t1OfAhumaBk_cRHUSDIv_nulUHDjEE06xej14mW-Qoc" });
        assert!(check("Ｃafé ｐass phrase ok", &wide));
        assert!(check("Café pass phrase ok", &wide), "the same once NFKC");
        let h = hash("bin night kettle reef");
        assert!(check("bin night kettle reef", &h));
        assert!(!check("bin night kettle reed", &h));
        assert!(problem("short").is_some());
        assert!(problem("bin night kettle reef").is_none());
    }
}
