20261212 · Plenty Connect rewrite handover · 1.1.0

# Plenty Connect: handover for the design chat

**For:** a new design chat that takes this app through its move to Rust. **From:** the Plenty Connect chat, 12 December 2026, after reading the app's repo and Declan's past chats.

## 1. Read this first

- **Attach to the chat:** every file at the top of `1-Standards/` (the Plenty Software Standard, the app layout sheet, the new-app starter), this app's card (`4-Apps/Plenty-Connect/README.md`) and this handover.
- **Your job:** check this app's design against the Standard and the layout sheet, settle anything Declan needs to decide, and write the **Claude Code rewrite handover** (§11). You don't write code.
- **Search past chats** for this app's name before you start: there may be decisions newer than this handover.
- **If you can open GitHub repos** (`plentysoftware/plenty-connect`), read the code and the screenshots on its `ci-results` branch (`screens-phone/`) as the guide to today's app. If you can't, ask Declan for screenshots of each screen.
- **Rules that never bend:** no Claude credit anywhere; hold ideas until Declan says "go"; outline before big work; plain Australian English ("people", never "users"); every document you give Declan is named `YYYYMMDD Title X.Y.Z` with the same as its first line.

## 2. The direction for this app (Declan, 12 December 2026)

- **It's rebuilt from scratch in Rust, in our own code.** Use today's app and its code as a **guide** to what the app does and how it looks. **Don't copy anyone else's code**, including the projects today's app was built on or borrowed from (listed in §8).
- **The design stays the same.** Same screens, same layout, same colours and icon, same words, same features. What changes is the code underneath. Anything that today breaks the Standard or the layout sheet gets fixed to match them.
- **Consistency is the main goal.** Every screen is built from Plenty Core's shared pieces (`plenty-ui`) and follows the Plenty Software Standard and the app layout sheet exactly, so this app looks and behaves like every other Plenty app.
- **Other people's Rust code is fine; other apps' code is not.** Any published Rust library (crate) may be used where it helps, as long as it integrates properly: a licence that fits GPL-3.0, it builds for Android, it follows Plenty Core's rules (plain-words problems, no crashes, nothing personal in logs), and it's credited in About. The outline names each crate and why (Standard §17 "Our own code", Plenty Core guide §6 "Crates from other people").
- **Engines (Declan, 12 December 2026):** Maps keeps the CoMaps map engine; Mail's email engine is our own, on Rust email crates; transcription, text reading and plant identification use existing Rust crates.
- **Android first.** The iPhone version comes only once the Android app is working well and at 1.0.0 or later, with Declan's go.
- **Nothing is lost.** A rewrite is not a feature release: everything in §5 must be there, the same data must come across, and the app updates in place (same app ID and signing key), as the Plenty Core guide §17 says.

## 3. What it is

The household's own sync server (today Node, in Docker on the NAS, behind a Cloudflare tunnel) and the Plenty Connect phone app. **They always share one version number.** Every Plenty app syncs through it: people, devices, each app's collections, sharing, Recently deleted, backups, Files and Gallery parcels, calendar links, public links, Home Assistant for apps, Jellyfin household accounts, and Restock (built in). The truth it must match is `docs/protocol.md` and `docs/api.md` (protocol v1).

**This one is different from the app handovers:** the server's Rust rewrite already has its own handover, `20261210 Plenty Connect in Rust handover 1.0.1` in `3-Plenty-Core/` (Plenty Core Phase 3, release 0.30.0). This handover is for the **design side**: the phone app and the web page, which are screens people use and must follow the Standard like any app.

## 4. Where it's at today (its STATUS file, 12 December 2026)

```
# Plenty Connect: status
## Version

0.22.0 (beta), 10 December 2026 (server and app). Restock inside it is 1.4.0 (`vendor/restock/README.md` says how to move it on). Shared code: `plenty-apps` main 9ccc65f.

## What it does now

The household's own sync server and its phone app: people, devices, every Plenty app's collections, sharing, Recently deleted, backups, Files parcels, calendar links, public links, Home Assistant for apps, Jellyfin household accounts, Restock, and the web page.

## Recent

- 0.22.0: Restock joins like every Plenty app (`restock.code` in the join answer, tied to its device, removed with it; feature `restock-join`). The app in the web page's shape (Home, Apps, People, Server) with a page per app (Sync now, Resync through the door). `/api/v1/mine/*` for people who aren't admins (feature `mine`). The Restock inside uses the household's Home Assistant. Shared code: `ConnectTrust` (pinned keys), door `sync` and `resync`.
- 0.21.3: every app's settings as a private record (`settings`, feature `settings-copy`); shared code 5f724da.
- 0.21.2: joining once gives codes to up to 40 apps (was 12).
- 0.21.1: Restock's passphrase can be reset from its Settings.
- 0.21.0: the web page's side menu with only the apps that are on; app switches (`src/apps.mjs`); private things never shown; public links (`src/publiclinks.mjs`, `public/link.js`); Restock inside (`src/restock.mjs`, `public/restock.js`); Price Tracker's `pricetracker` collection; the phone app has Apps, Public link and Restock pages.
- 0.20.3: Plenty Budget, parcel limits, plain words for refusals.

## Held (waiting for Declan's go)

- Restock showed "Couldn't find the household's other phones" (9 Dec): should go with 0.22.0's join; check on Declan's phone.

- Price Tracker on the website and F-Droid: once Price Tracker 0.1.0 is out.

## Known issues

- None known.

## Click-test first

- On a phone already joined: Restock in Home's list, Join all my apps, then Restock synced with no QR code.
- Tap Notes on Home: its page, then Resync (Notes needs the new shared code for the button to show).
- The Apps, People and Server tabs, as an admin and as someone who isn't.

## Lists from app chats

- Price Tracker: tell its chat to move to the new shared code and turn its Household check on.
- Every app: move to the new shared code for the door's Sync now and Resync, and Restock's trust (Talk, Calendar, Notes, To Do, Budget, Maps, Clock, Recorder, Wallet, Music, Recipes, Files, Warranty, Gallery, Plants, Mail, Weather, Price Tracker).
- Every app: 403 `app-off` should show the server's words and keep what's waiting to be sent.
- Maps (7 Dec): household check, Maps debug build (a place doubled after leave and rejoin). Held until Maps follows up.
```

## 5. Everything it does today

- **People and phones:** add people, admins and not, join a phone by QR code or (from a joined phone) through the family door with no QR; up to 40 apps from one join; remove a phone.
- **Every app's collections**, with sharing levels (private, the household, chosen people), Recently deleted, conflicts and audit log (90 days).
- **Backups** of the server, and per app a private copy of its settings.
- **Parcels:** sealed files and photos between people (2 GB each, 10 GB waiting per person, kept 7 days).
- **Calendar links** fetched by the server (non-admins can't link private addresses), **public links** (read only, or read and write), Home Assistant entities an admin ticks, Jellyfin household accounts, Lidarr requests for Music.
- **Restock inside**, so people need only one server.
- **Web page:** a side menu (only apps that are switched on); create calendars, notes and to-do lists with sharing and an optional public link; never shows people's private things; downloads are the only way to get data.
- **Phone app:** Home, Apps, People, Server; a page per app with Sync now and Resync; non-admins get a Server tab with only their own things; Public link and Restock pages.

## 6. Screens and Settings in today's phone app

**Screens (Android activities):** MainActivity, AdminActivity, AppPageActivity, MineActivity, SignInActivity, ConnectSettingsActivity, SettingsEntry.

**Settings rows:**
(none found)

The web page lives in `public/` (`app.js`, `restock.js`, `link.js`).

## 7. Decisions Declan has made (from past chats)

- The household's own server (Docker on the NAS) and its phone app, always one version number.
- Web page: a side menu (layout A, like Restock's); only apps that are switched on show; first set-up asks which apps to sync, all off by default.
- The web page never shows people's information (no names of notes or files, no contents, no history). Downloads are the only way to get data. Things shared with the family or by public link can be seen there.
- Create calendars, notes and to-do lists from the server, with who to share with and an optional public link (read only, or read and write).
- Restock is built in, so people don't need two servers.
- The phone app has tabs like the web page: Home, Apps, People, Server, with a page per app (Sync now, Resync). Non-admins keep a Server tab showing only their own things.
- Admins can still download other people's private data.

## 8. Code it is built on or borrows

The server is our own Node code plus Restock's server (vendored), with Node libraries. The phone app is on the family's shared Kotlin code (Fossify Commons fork). **None of it is copied into the rewrite.** The server rewrite follows its own handover; the phone app becomes a Plenty Core app like every other.

## 9. The hard parts

- Exact protocol v1 compatibility: every old app must keep working while the apps move one by one (the server handover covers this).
- The web page's look must match the phones' (layout sheet), while still being a web page.
- Restock inside: Restock's own server protocol (`Restock/docs/server-protocol.md`) must keep working for every Restock phone.

## 10. Its turn in the move to Rust

The **server** is Plenty Core Phase 3 (Plenty Connect 0.30.0), and the **phone app** is turn 4 of 14. Plenty Core's own work (Phases 0 to 4) comes first, so the rewrite itself starts when this app's turn arrives. The design work in this chat can happen any time before then. Until the rewrite is released, today's app stays on the Kotlin shared code and gets fixes only.

## 11. What this chat should do

1. **Outline first** (what you'll check, what you'll ask, how long), and wait for Declan's go.
2. **Check the design** screen by screen against the layout sheet and the Standard. List every place today's app differs (bars, the cog, the Settings order, dialogs, words, colours) and how the rewrite will fix it.
3. **Write the inventory**: every screen, every setting (name, default), every feature in §5, every notification, widget and shortcut, every import and export format, what's kept on the phone and what syncs. This becomes the rewrite's definition of done (Plenty Core guide §17, `docs/REWRITE.md`).
4. **Settle the questions in §12** with Declan, and pick the crates for the hard parts in §9.
5. **Mock up** only what changes. Where nothing changes, today's screenshots are the design.
6. **Write the Claude Code rewrite handover**, named `YYYYMMDD Plenty Connect Rust rewrite handover 1.0.0.md`, holding the inventory, every decision and why, the screens (pictures for `Designs/`), the order of work, the checks and the open questions. Tell Declan it goes in `/srv/plenty-inbox/4-Apps/Plenty-Connect/Handovers/`, with pictures in `Designs/`.

## 12. Questions to settle with Declan

- Is there anything about today's app he wants changed while it's rebuilt? (Changes wait for the release after the rewrite unless he says otherwise.)
- Anything in the Held list (§4) that should be built into the rewrite instead of the old app?
- The crates for the hard parts in §9: which ones, once tested on a real phone.
