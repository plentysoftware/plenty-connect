# Plenty Connect: status

## Version
- **Released:** server `v0.35.5` (24 Dec, main ab3be3b) and app `android-v0.35.5` (24 Dec, 23ebba3, version code 43, on Plenty Core 0.34.6). Declan's server is his own: never touched. Earlier releases, runs and decisions: `docs/STATUS-history.md`.
- **In progress: app 0.35.6** (bundle 2, "the new look"; branch `connect-app-0356` from main 23ebba3). Version 0.35.6 everywhere (one version for server and app; the server's code is unchanged and isn't released with it), version code 44. Step 1 on Plenty Core v0.34.7 (1fec6ea, commit 4466777). Step 2 on Core 0.34.8 (core-0348 e7eac93 until Core's tag): the new look.

## What it does now
The household's own sync server and its phone app: people, devices, every Plenty app's collections, sharing, Recently deleted, backups, Files parcels, calendar links, public links, Home Assistant for apps, Jellyfin household accounts, Restock, and the admins' web page.

## Recent (0.35.6, step 1: onto Plenty Core 0.34.7)
- **Join page:** `PlentyWindow` draws Join Plenty Connect now; the app's own `if PlentyJoin.open: JoinStart {}` is gone (Back and `depth` keep `PlentyJoin`).
- **Overlays hide what's under them** (Standard §6.7b point 12): the screens sit in one group marked `plenty-covered` while the app's own dialog, share sheet or lock is over them; the dialogs in another, covered under the lock. An app's page and This phone's apps were drawn over the dialogs and the lock before (a question from an app's page, such as Turn off, opened behind it): every screen now sits under them.
- **The screenshot notice:** Core's `watch_for_screenshots` and `open_screenshot_notice` (`ask_glue!`, `PlentyAskHost` exported), answered with `screenshots::answer`, then `secure_screen`. The old one-time "Allow screenshots?" page (screen 9 and its timer) is gone. A second screenshot while the notice is open doesn't open it again.
- **Back rule:** the admin pages' stack is `plenty_ui::pages::Stack` (a page already open is gone back to). Settings keeps Core's `Nav`.
- **Rust pinned:** `app/rust-toolchain.toml` (1.101.0, Core's), installed from `app/`; android-release.yml's build checks "The release note names this version" first.

## Recent (0.35.6, step 2: Core 0.34.8's new look)
- Large titles on Home, Apps and People (`TopBar` `large`, shrinking once the list scrolls); Server keeps the bar's own.
- Icons in `IconTile`s (`Row` `tile`), apps in their own colours; the joined card's round tick is a big `IconTile`; Home's card takes `card-corner`. The app's own apps, people, device and download icons went for Core's.
- Dialog and form titles and main buttons go through `words::no_lone_word`. Allow screenshot once: `plenty_shell::files::screenshot_once(phone, "Plenty Connect")`, nothing else changes. The app's own guard for a second screenshot went (Core's `ask::replaced_answer`).

## Carry list (Core 0.34.7 and 0.34.8 rows)
- **Done:** 21b (covered overlays), 31 (release note), 32 (Rust pin), 37b (screenshot notice), 38 and 38b (Back rule), 40b (margins: Core's walk checks them).
- **Not relevant:** 4a and 7 (N of M: the app syncs nothing of its own, no `SyncApp`), 27 (Restore: nothing synced to restore), 33 (shared Household: plenty-apps' Household checks the Connect app with the family; the shared one's Connect-app-first leg is held in Core), 36b and 46 (no bulk actions), 39b (nothing to share with the share menu yet), 75 (no scrolling popup of its own: its dialogs are Core's `Dialog` and `ShareSheet`, already marked `plenty-clip`), 23, 24, 34b, 35b (no reminders).
- **0.34.8 rows:** 48, 49, 51, 52, 53, 55, 76 done (with Core's pieces); 54 (the four header shortcuts) for 0.36.0's pages; 56 (the QR logo): not done, see Decisions; 50, 57, 77 not relevant (no sheet, no notices, no dial pad). Earlier rows: `docs/STATUS-history.md` (1, 2, 8, 11, 13, 18, 25 still to do).

## Decisions made for Declan
- The Rust pin sits in `app/`, not the repo's top, so the server's build is untouched in an app round; the server takes it in its own round.
- The screenshot notice replaces the one-time question; anyone who answered that keeps their answer.
- No logo in Connect's own QR codes (join codes and sign-in codes, drawn in Rust by `plenty_ui::qr`, not Core's `PlentyQrHost`): a join code must scan every time, and these have no room set aside for a logo. Connect doesn't use the share menu yet; `set_qr_logo` comes with it.

## Held
- Sideways Screens fails on App lock's PIN keys until Core's LockScreen tells TalkBack how many digits are in and fits sideways (Core 0.34.8, reported 26 Dec); then pin that Core commit.

## Test first
- On the 3a: take a screenshot in the app (the notice, its three choices, Allow screenshot once saves one, Do not show again); the large titles scrolling; an app's page › Turn off asks in front of the page; the lock over an app's page; Back from a person's page and a device's page.

## Next
- Pin Core's v0.34.8 tag when it's out; then 0.36.0 (bundle 3).
