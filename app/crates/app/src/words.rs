//! The app's own words, as today's app has them (`android/app/src/main/res/values/strings.xml`, by the same names).
//! The shared words (joining, first open, Settings) are plenty-ui's.

/// The app's word called `name` in today's `strings.xml`; the name itself when there isn't one (never on screen in a
/// finished build: the tests check every name used).
pub fn w(name: &str) -> &'static str {
    match name {
        "app_name" => "Plenty Connect",
        "cn_settings" => "Settings",
        "cn_refresh" => "Refresh",
        "cn_start_title" => "Join your household server",
        "cn_start_body" => "Plenty Connect keeps your Plenty apps in sync with your own server at home, and lets admins run it from here. Open the server's web page, select Add a device, and scan the code.",
        "cn_start_scan" => "Scan the server's QR code",
        "cn_start_no_server" => "No server yet? It runs on your own computer or NAS with Docker. See apps.plentysoftware.org/connect.",
        "cn_status_checking" => "Checking the server…",
        "cn_tab_home" => "Home",
        "cn_tab_apps" => "Apps",
        "cn_tab_people" => "People",
        "cn_tab_server" => "Server",
        "cn_top_admin" => "%1$s · you're %2$s, an admin",
        "cn_top_you" => "%1$s · you're %2$s",
        "cn_home_connected" => "Connected",
        "cn_home_problem" => "Can't reach the server",
        "cn_status_ok_short" => "Connected · Plenty Connect %1$s",
        "cn_status_problem" => "Can't reach the server: %1$s",
        "cn_status_encrypted" => "Encrypted link",
        "cn_home_line" => "Local (at home): %1$s",
        "cn_away_line" => "Public (away from home): %1$s",
        "cn_home_apps" => "Apps on this phone",
        "cn_apps_none" => "No other Plenty apps on this phone yet. Install them from F-Droid or GitHub, then come back.",
        "cn_app_synced_when" => "Synced %1$s",
        "cn_app_waiting" => "Not joined yet",
        "cn_app_joining" => "Joining…",
        "cn_app_joined" => "Joined",
        "cn_app_already" => "Already joined",
        "cn_app_failed" => "Didn't join: %1$s",
        "cn_app_old" => "Update this app to join it from here",
        "cn_apps_join" => "Join all my apps",
        "cn_apps_join_one" => "Join %1$s",
        "cn_apps_done" => "Done: %1$d joined, %2$d already were.",
        _ => "",
    }
}

/// `w(name)` with `%1$s`, `%2$s`... filled in.
pub fn fill(name: &str, values: &[&str]) -> String {
    let mut s = w(name).to_string();
    for (i, v) in values.iter().enumerate() {
        s = s.replace(&format!("%{}$s", i + 1), v);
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
            include_str!("words.rs"),
        ]
        .concat();
        // every w("…") and fill("…", …) in the app's code
        for part in src
            .split("w(\"")
            .skip(1)
            .chain(src.split("fill(\"").skip(1))
        {
            let name = part.split('"').next().unwrap_or_default();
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

    #[test]
    fn the_subtitle_reads_as_today() {
        assert_eq!(
            fill("cn_top_admin", &["Home", "Alice"]),
            "Home · you're Alice, an admin"
        );
    }
}
