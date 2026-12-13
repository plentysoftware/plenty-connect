//! The settings (environment variables), with the Node server's names and defaults (`docs/configuration.md`).

use std::collections::BTreeMap;

/// The environment a server starts with (the process's own, or the tests' `/__test/reset` settings).
#[derive(Clone, Default, Debug)]
pub struct Env(BTreeMap<String, String>);

impl Env {
    /// The process's environment.
    pub fn from_process() -> Env {
        Env(std::env::vars().collect())
    }

    /// From pairs (tests).
    pub fn from_pairs<I: IntoIterator<Item = (String, String)>>(pairs: I) -> Env {
        Env(pairs.into_iter().collect())
    }

    /// One setting, if it's there.
    pub fn get(&self, k: &str) -> Option<&str> {
        self.0.get(k).map(String::as_str)
    }

    /// Sets one (tests).
    pub fn set(&mut self, k: &str, v: &str) {
        self.0.insert(k.to_string(), v.to_string());
    }

    /// An on/off setting: on unless it says 0, false, no or off; `dflt` when it's empty (`envFlag`).
    pub fn flag(&self, k: &str, dflt: bool) -> bool {
        let s = self.get(k).unwrap_or("").trim().to_ascii_lowercase();
        if s.is_empty() {
            return dflt;
        }
        !matches!(s.as_str(), "0" | "false" | "no" | "off")
    }

    /// A number, as JavaScript's `Number(x ?? dflt)` reads it (`None` for not a number).
    pub fn number(&self, k: &str, dflt: f64) -> Option<f64> {
        match self.get(k) {
            None => Some(dflt),
            Some(s) => {
                let t = s.trim();
                if t.is_empty() {
                    Some(0.0)
                } else {
                    t.parse::<f64>().ok().filter(|f| f.is_finite())
                }
            }
        }
    }
}

/// Why the black-box tests' switch must not run here, or `None` (`server.mjs` `testFixturesRefusal`).
pub fn test_fixtures_refusal(env: &Env) -> Option<&'static str> {
    let on = env
        .get("PLENTY_TEST_FIXTURES")
        .map(|s| s.trim().to_ascii_lowercase());
    if !matches!(on.as_deref(), Some("1" | "true" | "yes")) {
        return None;
    }
    if env
        .get("NODE_ENV")
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
        == Some("production")
    {
        return Some("PLENTY_TEST_FIXTURES is for tests only and is never allowed with NODE_ENV=production. Remove it.");
    }
    if std::path::Path::new("/.dockerenv").exists()
        || std::path::Path::new("/run/.containerenv").exists()
    {
        return Some("PLENTY_TEST_FIXTURES is for tests only and is never allowed inside a container. Remove it.");
    }
    None
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn flags_and_numbers_read_as_the_node_server_reads_them() {
        let e = Env::from_pairs([
            ("A".into(), "off".into()),
            ("B".into(), " ".into()),
            ("N".into(), "1.5".into()),
            ("X".into(), "x".into()),
        ]);
        assert!(!e.flag("A", true));
        assert!(e.flag("B", true));
        assert!(!e.flag("MISSING", false));
        assert_eq!(e.number("N", 20.0), Some(1.5));
        assert_eq!(e.number("MISSING", 20.0), Some(20.0));
        assert_eq!(e.number("X", 20.0), None);
        let p = Env::from_pairs([
            ("PLENTY_TEST_FIXTURES".into(), "1".into()),
            ("NODE_ENV".into(), "production".into()),
        ]);
        assert!(test_fixtures_refusal(&p).is_some());
        assert!(test_fixtures_refusal(&Env::default()).is_none());
    }
}
