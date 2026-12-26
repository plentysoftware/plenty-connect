# Plenty Connect: status

## Version
- **Released:** server `v0.35.5` (24 Dec, main ab3be3b) and app `android-v0.35.5` (24 Dec, 23ebba3, version code 43, on Plenty Core 0.34.6). Declan's server is his own: never touched. Earlier releases, runs and decisions: `docs/STATUS-history.md`.
- **Ready to release: app 0.35.6** (`android-v0.35.6`; bundle 2, "the new look"; branch `connect-app-0356` from main 23ebba3). Version 0.35.6 everywhere (one version for server and app; the server's code is unchanged and isn't released with it), version code 44. Step 1 on Plenty Core v0.34.7 (1fec6ea, commit 4466777). Step 2 on Core 0.34.8 (core-0348 c192a27 until Core's tag): the new look. Green on be3f196 (App 51850572266, Server 51850572159); App lock's fix checked on the 3a with 376c716 (away past Lock again after, the lock covers the page); Core c192a27 now owns it. The release commit joins it to main on `connect-app-0356-release`.

## What it does now
The household's own sync server and its phone app: people, devices, every Plenty app's collections, sharing, Recently deleted, backups, Files parcels, calendar links, public links, Home Assistant for apps, Jellyfin household accounts, Restock, and the admins' web page.

## Recent (0.35.6, step 1: onto Plenty Core 0.34.7)
- **Join page:** `PlentyWindow` draws Join Plenty Connect now; the app's own `if PlentyJoin.open: JoinStart {}` is gone (Back and `depth` keep `PlentyJoin`).
- **Overlays hide what's under them** (Standard §6.7b point 12): the screens sit in one group marked `plenty-covered` while the app's own dialog, share sheet or lock is over them; the dialogs in another, covered under the lock. An app's page and This phone's apps were drawn over the dialogs and the lock before (a question from an app's page, such as Turn off, opened behind it): every screen now sits under them.
- **The screenshot notice:** Core's `watch_for_screenshots` and `open_screenshot_notice` (`ask_glue!`, `PlentyAskHost` exported), answered with `screenshots::answer`, then `secure_screen`. The old one-time "Allow screenshots?" page (screen 9 and its timer) is gone. A second screenshot while the notice is open doesn't open it again.
- **Back rule:** the admin pages' stack is `plenty_ui::pages::Stack` (a page already open is gone back to). Settings keeps Core's `Nav`.
- **Rust pinned:** `app/rust-toolchain.toml` (1.101.0, Core's), installed from `app/`; android-release.yml's build checks "The release note names this version" first.

## Recent (0.35.6, step 2: Core 0.34.8's new look)
- Large titles on Home, Apps and People (`TopBar` `large`, shrinking once the list scrolls); Server keeps the bar's own. People's rows are Core's `PeopleRow`.
- Icons in `IconTile`s (`Row` `tile`), apps in their own colours; the joined card's round tick is a big `IconTile`; Home's card takes `card-corner`. The app's own apps, people, device and download icons went for Core's. The Add a device and sign-in QR codes are Core's `QrCode` with the Plenty Connect logo (a unit test keeps the logo under a tenth of the code; Core's code mends a quarter).
- Dialog and form titles and main buttons go through `words::no_lone_word`. Allow screenshot once: `plenty_shell::files::screenshot_once(phone, "Plenty Connect")`, nothing else changes. The app's own guard for a second screenshot went (Core's `ask::replaced_answer`). Core's LockScreen now says "N digits entered" and fits sideways (both found in this round's sideways walk). App lock now locks again when the app comes back after Lock again after: Core's shell and `lock_glue!` do it for every app since c192a27, so Connect's own `lifecycle` went (it locked only at a cold start before; found on the 3a, Carry row 85). Lock again after shows the stored choice (After 30 seconds, the default, showed as Straight away). Going online says it reaches only the household's Plenty Connect server (`Ctx.joined: true`).

## Carry list (Core 0.34.7 and 0.34.8 rows)
- **Done:** 21b (covered overlays), 31 (release note), 32 (Rust pin), 37b (screenshot notice), 38 and 38b (Back rule), 40b (margins: Core's walk checks them).
- **Not relevant:** 4a and 7 (N of M: the app syncs nothing of its own, no `SyncApp`), 27 (Restore: nothing synced to restore), 33 (shared Household: plenty-apps' Household checks the Connect app with the family; the shared one's Connect-app-first leg is held in Core), 36b and 46 (no bulk actions), 39b (nothing to share with the share menu yet), 75 (no scrolling popup of its own: its dialogs are Core's `Dialog` and `ShareSheet`, already marked `plenty-clip`), 23, 24, 34b, 35b (no reminders).
- **0.34.8 rows:** 48, 49, 51, 52, 53, 55, 76 done (with Core's pieces); 54 (the four header shortcuts) for 0.36.0's pages; 56 done (both QR codes carry the Plenty Connect logo); 50, 57, 77 not relevant (no sheet, no notices, no dial pad). Earlier rows: `docs/STATUS-history.md` (1, 2, 8, 11, 13, 18, 25 still to do).

## Decisions made for Declan
- The Rust pin sits in `app/`, not the repo's top, so the server's build is untouched in an app round; the server takes it in its own round.
- The screenshot notice replaces the one-time question; anyone who answered that keeps their answer.

## Held
- Nothing.

## Test first
- On the 6a (the test phone, GrapheneOS; the 3a is retired): take a screenshot in the app (the notice, its three choices, Allow screenshot once saves one, Do not show again); the large titles scrolling; an app's page › Turn off asks in front of the page; the lock over an app's page; Back from a person's page and a device's page.

## Next
- Pin Core's v0.34.8 tag if it isn't 8bcef8e, release `android-v0.35.6` from the release commit (on main), then 0.36.0 (bundle 3).
