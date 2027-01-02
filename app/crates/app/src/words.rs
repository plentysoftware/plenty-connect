//! The app's own words, as today's app has them (`android/app/src/main/res/values/strings.xml`, by the same names).
//! The shared words (joining, first open, Settings) are plenty-ui's.

/// The app's word called `name` in today's `strings.xml` (the generated `words_table`), or one of the few words it
/// takes from the shared code ("Cancel"); "" when there isn't one (never on screen: the tests check every name used).
pub fn w(name: &str) -> &'static str {
    if let Some((_, v)) = NEW.iter().find(|(k, _)| *k == name) {
        return v;
    }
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

/// The redesign's new and changed words (0.30.0, from the app design handover 1.0.1), checked before today's.
const NEW: &[(&str, &str)] = &[
    // Help's own questions (0.35.3, Plenty Core's HelpScreen; from the README's Help, for a phone)
    ("cn_help_q_join", "How do I join my household?"),
    ("cn_help_a_join", "Ask an admin for a code: they add you under People, then Add a device. Tap Join your household and scan the QR code, or open the join link they sent. It works once and runs out in 15 minutes. Then Join all my apps connects every Plenty app on this phone."),
    ("cn_help_q_add", "How do I add someone, or another phone?"),
    ("cn_help_a_add", "Admins only: People, then the round + to add someone, or a person's page and Add a device. The new phone scans the QR code within 15 minutes."),
    ("cn_help_q_lost", "I lost a phone"),
    ("cn_help_a_lost", "An admin opens People, the person, then that phone, and taps Remove. Every Plenty app on it stops syncing straight away. What it already synced stays on the server, ready for the new phone."),
    ("cn_help_q_admin", "How do I make someone an admin?"),
    ("cn_help_a_admin", "On the web page, open them under People and turn on Admin. Admins can change everything; someone always has to be an admin."),
    ("cn_help_q_two_step", "What is two-step sign-in?"),
    ("cn_help_a_two_step", "A yes on your phone when you sign in to the web page: the page shows a number, and you tap the same one here. Turn it on in the web page's Settings, under Sign-in and security. Only the web page uses it; phones keep syncing as they are."),
    ("cn_help_q_backup", "Is my household backed up?"),
    ("cn_help_a_backup", "The server backs itself up every night and keeps the copies as long as an admin chooses (Server, then Backups). Keep the server's keys.json file safe somewhere else too: without it, the data and backups can't be read."),
    ("cn_help_q_update", "How do I update the server?"),
    ("cn_help_a_update", "Admins: Home shows when a newer server is out; tap Update. That needs the updater the server's guide adds. Without it, pull the newest image and restart it."),
    // an app's page when the server couldn't be reached (0.36.2)
    ("cn_page_unreached", "Couldn't reach your server"),
    ("cn_page_unreached_line", "Check this phone is online, then try again."),
    ("cn_page_try_again", "Try again"),
    // Plenty Refuel's page (its own words are in admin/refuel.rs)
    ("cn_refuel_prices", "Prices and chargers"),
    ("rd_fo_body", "Your household's own server keeps your Plenty apps in step and keeps a copy at home. Nothing goes to us, and there are no ads, tracking or accounts."),
    ("rd_fo_privacy", "Read the privacy policy"),
    ("rd_fo_join", "Join your household"),
    ("rd_fo_backup", "Bring in a backup"),
    ("rd_fo_footer", "No server yet? It runs on your own computer or NAS."),
    ("rd_fo_footer_link", "How to set one up"),
    ("rd_home", "Home"),
    ("rd_in_step", "Everything's in step"),
    ("rd_last_backup", "last backup %1$s"),
    ("rd_you_admin", "you're an admin"),
    ("rd_apps_on", "Apps on"),
    ("rd_needs_you", "Waiting for you"),
    ("rd_see_all", "See all"),
    ("rd_app_on_nobody", "On · nobody uses it yet"),
    ("rd_app_off_nobody", "Off · nobody has used it"),
    ("rd_app_off_wanted", "Off · %1$s used it on their phone"),
    ("rd_apps_of", "%1$s of %2$s apps on"),
    ("rd_chip_all", "All"),
    ("rd_joined_on", "joined %1$s"),
    ("rd_sc_ring", "Ring"),
    ("rd_sc_devices", "Devices"),
    ("rd_sc_shares", "Shares"),
    ("rd_devices", "Devices"),
    ("rd_persons_devices", "%1$s's devices"),
    ("rd_persons_devices_desc", "Each device signed in as them. Disconnecting signs a device out; no data is deleted."),
    ("rd_connected_to", "Connected to %1$s"),
    ("rd_changes_seconds", "Changes arrive in seconds"),
    ("rd_my_apps", "My apps"),
    ("rd_my_data_line", "Download your own things, who can see them"),
    ("rd_admins_are", "Your admins are %1$s. They can download a copy of your things, and each time they do it shows in Who saw what."),
    ("rd_admin_is", "Your admin is %1$s. They can download a copy of your things, and each time they do it shows in Who saw what."),
    ("rd_help_feedback", "Help and feedback"),
    ("rd_sync", "Sync"),
    ("rd_sync_desc", "How this phone's Plenty apps keep in step with your server."),
    ("rd_sync_instant", "Instant"),
    ("rd_sync_wifi_only", "Only on Wi-Fi"),
    ("rd_sync_any_network", "Wi-Fi and mobile data"),
    ("rd_sync_instant_on", "instant sync on"),
    ("rd_sync_instant_off", "instant sync off"),
    ("rd_sync_every_info", "Each Plenty app on this phone also checks this often, in case a change was missed."),
    ("rd_my_data", "My data"),
    ("rd_my_data_desc", "Your own things on the server: download them, see who sees them, and choose how long they're kept."),
    ("rd_my_data_note", "Only admins can download other people's data, and each time it shows in that person's Who saw what."),
    ("rd_notifications_note", "Plenty Connect tells you when something's waiting for you or the server needs a hand. On each phone it also keeps one quiet notice, so every Plenty app gets changes straight away."),
    ("rd_keeps_label", "What it keeps here"),
    ("rd_on_household", "On for the household"),
    ("rd_on_first_use", "Default: on at first use"),
    ("rd_synced_ago", "synced %1$s"),
    ("rd_sc_who", "Who uses it"),
    ("rd_chip_on", "On"),
    ("rd_chip_off", "Off"),
    ("rd_see_fewer", "Show fewer"),
    ("rd_need_join", "%1$s isn't joined on this phone yet"),
    ("rd_need_asking", "%1$s's phone is asking to turn on %2$s"),
    ("rd_need_friend_silent", "%1$s's server hasn't been heard from for %2$s days. Their copy is kept here in case they need it back."),
    ("rd_need_friend_behind", "Your copy hasn't reached %1$s's server for %2$s nights"),
    ("rd_join", "Join"),
    ("rd_this_phone", "This phone"),
    ("rd_joined_title", "This phone is joined"),
    ("rd_joined_line", "You're %1$s, in %2$s. Your Plenty apps keep their things on your household's server."),
    ("rd_your_apps", "Your Plenty apps"),
    ("rd_an_admin", "An admin"),
    ("rd_admins_look_after", "%1$s looks after the server. Ask an admin to add people, turn apps on or change the server."),
    ("rd_keeps", "Keeps %1$s on the server."),
    ("rd_turn_on", "Turn on %1$s"),
    ("rd_turn_off", "Turn off %1$s"),
    ("rd_phones_using", "Phones using it"),
    ("rd_shared_household", "Shared with the household"),
    ("rd_new_calendar", "New calendar"),
    ("rd_new_note", "New note"),
    ("rd_new_list", "New list"),
    ("rd_new_contact", "New family contact"),
    ("rd_your_data", "Your data"),
    ("rd_download_app", "Download %1$s"),
    ("rd_put_back_things", "Put back deleted things"),
    ("rd_every_device", "Every phone and tablet"),
    ("rd_add_person", "Add a person"),
    ("rd_household", "Household"),
    ("rd_server", "Server"),
    ("rd_server_settings", "Server settings"),
    ("rd_sign_in_computer", "Sign in on a computer"),
    ("rd_last_backup_line", "Last backup %1$s"),
    ("rd_plenty_connect_version", "Plenty Connect %1$s"),
    ("rd_person_desc", "Their devices, whether they're an admin, and their passphrase for the web page."),
    ("rd_access", "Access"),
    ("rd_admin_line", "Can use this app and the web page"),
    ("rd_remove_person", "Remove %1$s"),
    ("rd_welcome_pack", "Make a welcome pack"),
    ("rd_people_more", "More"),
    // People's + (0.36.7, the redesign's §4.5): one centred menu
    ("rd_add_title", "Add"),
    ("rd_add_person", "Add a person"),
    ("rd_add_person_line", "Prepare their phone with one QR code"),
    ("rd_add_invite", "Invite link"),
    ("rd_add_invite_line", "Works once, ends in 48 hours"),
    ("rd_add_guest", "Add a guest"),
    ("rd_add_guest_line", "Ends by itself on a date"),
    ("rd_synced", "synced %1$s"),
    ("rd_ts_title", "Is this you signing in?"),
    ("rd_ts_home", "%1$s on a computer at home wants to open the web page as you. Tap the number it shows."),
    ("rd_ts_away", "%1$s from outside your home (%2$s) wants to open the web page as you. If you didn't open that page yourself just now, tap It's not me."),
    ("rd_ts_not_me", "It's not me"),
    ("rd_ts_signed_in", "Signed in. Look at the web page."),
    ("rd_ts_not_signed", "Not signed in."),
    ("rd_leave_house", "Leave %1$s"),
    ("rd_leave_house_info", "Take yourself off %1$s, on every phone of yours. You choose whether your data on it stays or goes."),
    ("rd_leave_phone", "Remove this phone only"),
    ("rd_leave_phone_info", "This phone stops syncing, with every Plenty app on it. You stay on %1$s, with your other phones, your data and your role."),
    ("rd_leave_phone_title", "Remove this phone from %1$s?"),
    ("rd_leave_phone_confirm", "Every Plenty app on this phone stops syncing with %1$s. You stay on it: your other phones, your data, your role and your web page passphrase are kept. What's on this phone stays on this phone. To join again, scan a code for yourself from Add a device on another of your phones, or ask an admin."),
    ("rd_leave_phone_go", "Remove this phone"),
    ("rd_left_phone", "This phone is off %1$s. You're still on it."),
    ("rd_left_phone_failed", "This phone couldn't forget %1$s. Nothing has changed. Try again."),
    ("rd_join_all", "Join all my apps"),
    ("rd_join_all_info", "Each Plenty app on this phone that isn't joined yet joins the household."),
    ("rd_scan_other", "Scan another household's code, or a new one from your admin."),
    ("rd_house_calendars", "Household calendars"),
    ("rd_house_notes", "Household notes"),
    ("rd_house_lists", "Household lists"),
    ("rd_house_contacts", "Family contacts"),
    ("rd_not_synced_yet", "not synced yet"),
    ("rd_whose_phone", "%1$s's %2$s"),
    ("rd_app_not_synced", "%1$s %2$s · not synced yet"),
    ("rd_app_restock_own", "%1$s %2$s · syncs with Restock on the server"),
    // 0.35.0: the Apps tab's Open, the server's two addresses (CORE-37, STD-08), Update in one step (plan S2)
    ("rd_open", "Open %1$s"),
    ("rd_install", "Install %1$s"),
    // the shortcuts on an app page's header card (0.35.1): short, as the card already names the app
    ("rd_sc_open", "Open"),
    ("rd_sc_turn_on", "Turn on"),
    ("rd_sc_install", "Install"),
    // a person's and a device's header card shortcuts (0.36.0, the Carry list's row 54); "Disconnect" for devices
    ("rd_sc_add_device", "Add device"),
    ("rd_sc_download", "Download"),
    ("rd_sc_disconnect", "Disconnect"),
    // 0.36.0, the foundations: roles (F1), requests to the admins (F6, Declan's feedback 8)
    ("rd_role", "Role"),
    ("rd_role_info", "What they can do. Admins run the server; teens and children ask an adult before some things; a carer helps one person."),
    ("rd_role_admin", "Admin"),
    ("rd_role_adult", "Adult"),
    ("rd_role_teen", "Teen"),
    ("rd_role_child", "Child"),
    ("rd_role_carer", "Carer"),
    ("rd_requests", "Waiting for you"),
    ("rd_requests_desc", "What teens and children asked for. Only admins see these."),
    ("rd_requests_none", "Nothing is waiting. When a teen or a child asks for something, it shows here."),
    ("rd_request_title", "%1$s asks: %2$s"),
    ("rd_request_waiting", "Waiting"),
    ("rd_request_allowed", "Allowed"),
    ("rd_request_refused", "Refused"),
    ("rd_request_sure", "It needs an adult's OK. They hear your answer in their app."),
    ("rd_request_allow", "Allow"),
    ("rd_request_allow_info", "They can go ahead."),
    ("rd_request_refuse", "Refuse"),
    ("rd_request_refuse_info", "Their app says no."),
    ("cn_home_line", "Server address (at home): %1$s"),
    ("cn_away_line", "Server address (away from home): %1$s"),
    ("cn_addresses", "Server addresses"),
    ("cn_home_help", "For example, http://192.168.1.20:8787, a .local name or a Tailscale address. http:// is fine at home."),
    ("cn_away_help", "For example, https://connect.example.com, behind Cloudflare Tunnel. Leave it empty if phones only sync at home."),
    ("cn_feed_home_only", "only works at home until the server has an address away from home"),
    ("cn_feed_no_public", "Add the server address (away from home) first, so the link works from anywhere."),
    // every server form in the family's words (Plenty Core 0.34.0's ServerForm): Server name, the two server
    // addresses with examples. Jellyfin and Home Assistant are reached by the server itself, at home, so the address
    // at home is the one they need
    ("cn_server_name", "Server name"),
    ("cn_music_name_help", "For example, Music at home. It's what people see in Plenty Music."),
    ("cn_music_url", "Server address (at home)"),
    ("cn_music_url_help", "For example, http://192.168.1.10:8096. Plenty Connect reaches it from home, so this one's needed."),
    ("cn_music_away_url", "Server address (away from home)"),
    ("cn_music_away_help", "Optional. For example, https://music.example.com, for phones when they're out."),
    ("cn_ha_url", "Server address (at home)"),
    ("cn_ha_url_help", "For example, http://homeassistant.local:8123: the address you open Home Assistant with at home."),
    // removing a phone says what happens, as the web page does (plan S6)
    ("cn_remove_phone_sure", "Remove %1$s? Every Plenty app on this phone comes off, the Plenty Connect app too. To join again, scan a QR code (or paste a link) once in the Plenty Connect app; every other app then joins from it, no code needed. What it already shared stays on the server."),
    // the privacy line (EXT-H1, plan S9): the admins can download a copy, and each download is logged
    ("cn_download_desc", "Everyone's data, or one person's, as files your other apps can open. Each download is logged."),
    ("cn_update_check", "Check for an update"),
    ("cn_update_done", "Updated to %1$s · Up to date"),
    ("cn_update_none", "Nothing newer to install. Up to date (%1$s)."),
    ("cn_update_same", "The server restarted, still on %1$s: the updater didn't install the new version. Check the server's compose file names :latest, then try again."),
    ("cn_update_slow", "The server hasn't restarted after 3 minutes, so the update didn't happen. Check the updater in Dockge, then try again."),
    // Privacy and security's Plenty Connect card (Plenty Core 0.35.0's privacy pages, 0.36.0)
    ("cn_map_phone", "Join details only"),
    ("cn_map_connect", "Synced, at home"),
    ("cn_map_connect_enc", "Encrypted at rest"),
    ("cn_map_backups", "Nightly, at home"),
    ("cn_ask_why_body", "Ask %1$s why they downloaded your things: in person, by text or in Plenty Talk. Who saw what keeps every download, so you can show them."),
    ("cn_remove", "Remove"),
    ("cn_emergency_remove_sure", "%1$s can no longer ask for your things. Anything they already have stays with them."),
    ("cn_emergency_removed", "%1$s is off emergency access"),
    ("cn_emergency_refused", "Said no. %1$s doesn't get access."),
    ("cn_emergency_asked", "Asked. %1$s is told straight away, and you get access after the wait unless they say no."),
    ("cn_emergency_added", "%1$s can ask for access now"),
    ("cn_emergency_no_one", "Everyone at home is named already, or there's no one else yet."),
    ("cn_privacy_in_app", "That's in the app the thing belongs to."),
    ("cn_safety_nothing", "Turn on at least one of the two first."),
    ("cn_safety_done", "Done. Your sharing is reset."),
    // the brake on mass deletes (0.36.0): what the server holds for your answer, on Recently deleted
    ("cn_held_title", "Waiting for you"),
    ("cn_held_from", "From %1$s"),
    ("cn_held_went", "Gone ahead. They're deleted."),
    ("cn_deleted_mine", "What I deleted"),
    // the storage meter on the Server tab (Plenty Core 0.35.0's StorageMeter)
    ("cn_meter_backups", "Backups"),
    ("cn_meter_else", "Everything else"),
    ("rd_admins_look_after_many", "%1$s look after the server. Ask an admin to add people, turn apps on or change the server."),
    // Recently deleted, several at once (0.36.4, A25: the SelectBar)
    ("rd_sync_each_app", "Instant sync, Only on Wi-Fi and Only while charging are each app's own: open the app, then Settings › Plenty Connect."),
    ("rd_del_select", "Select several"),
    ("rd_del_select_info", "Tick the ones to bring back, then Bring back them all at once"),
    ("rd_sel_close", "Stop selecting"),
    ("rd_sel_all", "Select all"),
    ("rd_sel_none", "Select none"),
    ("rd_del_back_title", "Bring back"),
    ("rd_del_some_back", "%1$s of %2$s are back. The rest couldn't be: %3$s"),
];

/// The redesign's new plurals ("one" and "other", with `%d`).
const NEW_PLURALS: &[(&str, &str, &str)] = &[
    ("rd_bin_count", "%d person", "%d people"),
    (
        "rd_need_quiet",
        "%2$s hasn't synced for %d day",
        "%2$s hasn't synced for %d days",
    ),
    ("rd_apps_joined", "%d app joined", "%d apps joined"),
    (
        "rd_requests_waiting",
        "%d request waiting for you",
        "%d requests waiting for you",
    ),
    // Home's app rows (0.35.3): "Synced 20 minutes ago · 14 things"
    ("cn_app_things", "%d thing", "%d things"),
    ("rd_apps_count", "%d app", "%d apps"),
    ("rd_phones_n", "%d phone", "%d phones"),
    ("rd_connections_n", "%d connection", "%d connections"),
    // the Apps tab's lines (0.36.4, A21): "On · 6 people"
    ("rd_app_on_people", "On · %d person", "On · %d people"),
    ("rd_devices_n", "%d device", "%d devices"),
    ("rd_n_selected", "%d selected", "%d selected"),
    ("rd_del_back_n", "Bring back %d", "Bring back %d"),
    (
        "rd_del_back_sure",
        "Put %d thing back on every phone it was on?",
        "Put these %d things back on every phone they were on?",
    ),
    (
        "rd_del_back_done",
        "%d thing is back.",
        "%d things are back.",
    ),
];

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
    let (one, other) = NEW_PLURALS
        .iter()
        .find(|(k, _, _)| *k == name)
        .map_or_else(|| crate::words_table::plural(name), |(_, o, m)| (*o, *m));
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
                !crate::words_table::plural(name).1.is_empty()
                    || NEW_PLURALS.iter().any(|(k, _, _)| *k == name),
                "no plural {name}"
            );
        }
    }

    #[test]
    fn help_has_every_question_and_answer() {
        for (q, a) in crate::settings::HELP {
            assert!(!w(q).is_empty(), "{q}");
            assert!(w(a).len() > 20, "{a}");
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
