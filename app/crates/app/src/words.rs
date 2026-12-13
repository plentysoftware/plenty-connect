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
        "cancel" => "Cancel",
        "cn_loading" => "Loading…",
        "cn_never" => "Never",
        "cn_err_unknown" => "Something went wrong, and the server didn't say what. Try again.",
        "cn_apps_more" => "More apps",
        "cn_app_wanted" => "%1$s tried to sync it",
        "cn_app_off_title" => "Turn off %1$s?",
        "cn_app_off_sure" => "It stops syncing on everyone's phones. Phones keep what they have, and what's on the server stays there for when you turn it back on.",
        "cn_app_off" => "Turn off",
        "cn_apps_tab_info" => "An app syncs only while it's on. Tap one to see what it keeps, its phones and its settings.",
        "cn_apps_on_count" => "On · %1$d of %2$d",
        "cn_app_on" => "On",
        "cn_app_off_short" => "Off",
        "cn_page_desc" => "What this app keeps on the server, and how it's doing.",
        "cn_page_status" => "On this phone",
        "cn_page_old" => "Update this app to see how it's doing",
        "cn_page_joined_as" => "Joined as %1$s, on %2$s",
        "cn_page_last" => "Last synced",
        "cn_page_problem" => "Last time: %1$s",
        "cn_page_syncs" => "Keeps",
        "cn_page_household" => "For the household",
        "cn_page_off_note" => "An admin has turned this app off on the server. What it's waiting to send stays on the phone until it's on again.",
        "cn_page_sync" => "Sync now",
        "cn_page_syncing" => "Syncing…",
        "cn_page_sync_done" => "%1$s is syncing",
        "cn_page_resync" => "Resync",
        "cn_page_resync_title" => "Resync %1$s?",
        "cn_page_resync_info" => "Fetches everything for this app from the server again, and sends everything this phone has. Each thing is matched, so nothing doubles. Nothing is deleted, here or on the server.",
        "cn_page_resync_done" => "%1$s is resyncing",
        "cn_page_join" => "Join %1$s",
        "cn_page_open" => "Open %1$s",
        "cn_page_not_here" => "%1$s isn't on this phone.",
        "cn_page_on" => "On for the household",
        "cn_page_on_info" => "While it's off, this app's phones can't send or fetch anything. What it sent before stays on the server.",
        "cn_page_for_household" => "For the household",
        "cn_page_devices" => "Its phones",
        "cn_page_no_devices" => "No phones use it yet.",
        "cn_page_admin" => "Its settings on the server",
        "cn_page_leave" => "Leave Plenty Connect for %1$s only",
        "cn_page_leave_sure" => "%1$s stops syncing. Everything stays on this phone, and what it sent stays on the server for your other phones. The other Plenty apps stay joined.",
        "cn_page_leave_yes" => "Leave",
        "cn_page_left" => "%1$s left Plenty Connect",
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
            include_str!("apps.rs"),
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
