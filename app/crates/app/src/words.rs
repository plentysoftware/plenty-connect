//! The app's own words, as today's app has them (`android/app/src/main/res/values/strings.xml`, by the same names).
//! The shared words (joining, first open, Settings) are plenty-ui's.

/// The app's word called `name` in today's `strings.xml` (the generated `words_table`), or one of the few words it
/// takes from the shared code ("Cancel"); "" when there isn't one (never on screen: the tests check every name used).
pub fn w(name: &str) -> &'static str {
    match crate::words_table::string(name) {
        "" => match name {
            "cancel" => "Cancel",
            "ok" => "OK",
            "delete" => "Delete",
            _ => "",
        },
        s => s,
    }
}

/// `w(name)` with `%1$s`, `%2$s`... (and `%1$d`...) filled in.
pub fn fill(name: &str, values: &[&str]) -> String {
    let mut s = w(name).to_string();
    for (i, v) in values.iter().enumerate() {
        s = s
            .replace(&format!("%{}$s", i + 1), v)
            .replace(&format!("%{}$d", i + 1), v);
    }
    s
}

/// The plural called `name` for `n` whose `%1$s` is a list of names, not the count (`cn_ts_without`).
pub fn plural_names(name: &str, n: usize, names: &str) -> String {
    let (one, other) = crate::words_table::plural(name);
    if n == 1 { one } else { other }.replace("%1$s", names)
}

/// The plural called `name` for `n` ("1 person", "3 people"); `more` fills `%2$s`... after the count.
pub fn plural(name: &str, n: usize, more: &[&str]) -> String {
    let (one, other) = crate::words_table::plural(name);
    let mut s = if n == 1 { one } else { other }
        .replace("%1$d", &n.to_string())
        .replace("%d", &n.to_string());
    for (i, v) in more.iter().enumerate() {
        s = s.replace(&format!("%{}$s", i + 2), v);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_used_is_there() {
        let src = [
            include_str!("lib.rs"),
            include_str!("home.rs"),
            include_str!("apps.rs"),
            include_str!("admin.rs"),
            include_str!("signin.rs"),
            include_str!("words.rs"),
        ]
        .concat();
        // every w("…") and fill("…", …) in the app's code (not new("…") and the like)
        for call in ["w(\"", "fill(\""] {
            let mut rest = src.as_str();
            while let Some(at) = rest.find(call) {
                let before = rest[..at].chars().last();
                rest = &rest[at + call.len()..];
                if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                    continue;
                }
                let name = rest.split('"').next().unwrap_or_default();
                // plenty-ui's own words (plenty_…) are checked in Plenty Core
                if name.is_empty()
                    || name == "name"
                    || name.starts_with("plenty_")
                    || !name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
                {
                    continue;
                }
                assert!(!w(name).is_empty(), "no word for {name}");
            }
        }
    }

    #[test]
    fn every_plural_used_is_there() {
        let src = [
            include_str!("home.rs"),
            include_str!("apps.rs"),
            include_str!("admin.rs"),
        ]
        .concat();
        for part in src.split("plural(\"").skip(1) {
            let name = part.split('"').next().unwrap_or_default();
            assert!(
                !crate::words_table::plural(name).1.is_empty(),
                "no plural {name}"
            );
        }
    }

    #[test]
    fn the_subtitle_reads_as_today() {
        assert_eq!(
            fill("cn_top_admin", &["Home", "Alice"]),
            "Home · you're Alice, an admin"
        );
    }
}
