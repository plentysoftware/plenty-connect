# Plenty Connect: status
## Version
0.22.0 (beta), 10 December 2026 (server and app). Restock inside it is 1.4.0 (`vendor/restock/README.md` says how to move it on). Shared code: `plenty-apps` main 9ccc65f.

## What it does now

The household's own sync server and its phone app: people, devices, every Plenty app's collections, sharing, Recently deleted, backups, Files parcels, calendar links, public links, Home Assistant for apps, Jellyfin household accounts, Restock, and the web page.

## Recent
- 0.22.0: Restock joins like every Plenty app (`restock.code` in the join answer, tied to its device, removed with it; feature `restock-join`). The app in the web page's shape (Home, Apps, People, Server) with a page per app (Sync now, Resync through the door). `/api/v1/mine/*` for people who aren't admins (feature `mine`). The Restock inside uses the household's Home Assistant. Shared code: `ConnectTrust` (pinned keys), door `sync` and `resync`.
- 0.21.3: every app's settings as a private record (`settings`, feature `settings-copy`); shared code 5f724da.
- 0.21.2: joining once gives codes to up to 40 apps (was 12). 0.21.1: Restock's passphrase can be reset from its Settings.
- 0.21.0: the web page's side menu with only the apps that are on; app switches (`src/apps.mjs`); private things never shown; public links (`src/publiclinks.mjs`, `public/link.js`); Restock inside (`src/restock.mjs`, `public/restock.js`); Price Tracker's `pricetracker` collection; the phone app has Apps, Public link and Restock pages.

## The move to Rust (branch `core-black-box`, PR #2 draft)

- 13 Dec (night): **standing go for the whole job**, no stopping to ask while every test and check passes: finish the Rust server and app (old apps keep syncing), then the redesign (web page 1.1.0, app 1.0.1, the new sync rule: anyone's phone switches an app on at its first sync, the admin can turn it off), outline to the inbox without waiting, then a beta release (main, GitHub, F-Droid, website, every page and README). Server-only household calendars and the Home Assistant link may be lost; nothing else, and never phones' data. End with exact switch steps (data folder copied first, old version ready). Stop list still applies otherwise; history rewrite after the job.
- 13 Dec: **Go given** on `docs/20261213 Plenty Connect Rust outline 1.1.0.md`; carrying on by itself (a loop in the build session). Server first (`server/`, branch `rust-server`), then the phone app (`rust-app`). Node stays the released server until 0.30.0.
- 13 Dec, **step 0 done**: every test file black-box (298 pass; one separate server 292, 6 Node-only skipped). **Steps 0 to 15 done; 295/295 black-box tests pass against Rust, and Node and Rust answer the suite's 1,298 calls the same** (branch `rust-server`): `server/docs/DATA.md`; `plenty-connect check` = `tools/data-summary.mjs`; the spine (keys, schema identical to Node's, signatures, the box, dispatch, fixtures; Node and Rust open each other's folders); setup, sign-in, join, hello, join codes, leave; sync (Node opens what Rust writes). Plenty Core branch `connect-server`: protocol vectors (688 calls), `plenty-crypto::atrest` with Node vectors. Step 7: calendar links (every address and redirect checked), feeds, public links, repeats (match Node's on 400 cases). Step 8: parcels (bodies streamed both ways, never whole in memory), photo shares. Step 9: maps, Plants (soil sensors wait for Home Assistant, step 11). Step 10: Music. Step 13: Restock as a Node helper on a Unix socket (`server/restock-helper.mjs`); Restock's own suite isn't vendored, so its check is Plenty Connect's Restock tests through Rust. 0b: `server/tests/switch.test.mjs` (Node, Rust, Node on one folder). 12: `test/maintenance.test.mjs`. 14: `Dockerfile.rust` + `server/tests/image.sh` (in CI). 15: `server/tests/compare.sh` + Plenty Core `tools/compare` (connect-server f9ffbd4); ignore list `server/tests/compare-ignore.json` (each says why). Load check (`server/tests/load.mjs`): Rust at most 32 MB, Node 193 MB. 16's live mode: `server/tests/preview.sh` (it found a zip bug, fixed). Household check: on the test phone (emulator broken since the crash). Phone app, Part B: step 1 (`docs/REWRITE.md`, the inventory) on branch `rust-app`.
- Decisions made for Declan (13 Dec): no data move (going back = the old tag); the phone app in this job, after the server; Plenty Core needs on its branch `connect-server`; no "newer server" refusal (Node has none); the data summary replaces `tools/check-data.mjs` for comparing (that one prints names, which are sealed since 0.20.0); rusqlite 0.44 (SQLite 3.55); `hyper` with Node's own route matching instead of `axum`'s router (same 404/405); store work in short locked sections, as Node's single thread; `rustix` umask 077; a folder from before 0.9.3 is refused with words (Node must open it once); `plenty-connect test-server` is the Rust start-node.mjs; step 6 before 5 (most test files need the web page's routes to set up); outside requests through `ureq` (as Core); routes run on the blocking pool; the preview on this computer on a copy of a nightly backup, not the NAS (Declan's wish); nobody runs apps older than 0.20.0, but v1 signatures stay as they are until Phase 7.

## Held (waiting for Declan's go)

- Restock's "Couldn't find the household's other phones" (9 Dec): check it's gone on his phone. Price Tracker on the website and F-Droid once 0.1.0 is out.
- **Step 16 needs Declan:** copy last night's server backup (`backups/<date>/` and `keys.json`) to the Fedora computer; exact commands once he gives the NAS's data folder path and SSH address. Then `server/tests/preview.sh` (tested, no differences).
- New app-switch rule, decided 13 Dec: anyone's first sync switches an undecided app on (apps unticked at setup count as undecided; Restock too); admin-off stays off: "Can't sync <App>. Your admin has turned it off on this server. Ask them to turn it on. Nothing on this phone is lost." No new feature switches (per-person refusals get matching words). One beta, 0.30.0: Rust server, Rust app and redesign together; Node stays as `:node`.
- Idea, after the move: reading a big household back is slow on both servers (1.15 million changes, ~8.5 min); an index on `records (rev)` would help, but the move adds none.

## Click-test first

- On a phone already joined: Restock in Home's list, Join all my apps, then Restock synced with no QR code.
- Tap Notes on Home: its page, then Resync (Notes needs the new shared code for the button). The Apps, People and Server tabs, as an admin and not.

## Lists from app chats

- Price Tracker: tell its chat to move to the new shared code and turn its Household check on.
- Every app: move to the new shared code for the door's Sync now and Resync, and Restock's trust (Talk, Calendar, Notes, To Do, Budget, Maps, Clock, Recorder, Wallet, Music, Recipes, Files, Warranty, Gallery, Plants, Mail, Weather, Price Tracker).
- Every app: 403 `app-off` should show the server's words and keep what's waiting to be sent.
- Maps (7 Dec): household check, Maps debug build (a place doubled after leave and rejoin). Held until Maps follows up.
