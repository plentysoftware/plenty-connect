20261213 · Plenty Connect Rust outline · 1.1.0

# Plenty Connect in Rust: the outline

**For:** Declan. **From:** the Plenty Connect session in the build session, 13 December 2026. **Go given** 13 December 2026. **What's new in 1.1.0:** your answers (nobody runs apps older than 0.20.0; the preview off the NAS), the preview now runs on this Fedora computer (step 16), and the work carries on by itself (§10).

**The job:** the Plenty Connect server and the Plenty Connect phone app, rewritten in Rust on Plenty Core. No new features, no design changes. Both must work exactly as they do today.

**Read for this:** plenty-core `the working notes`, `PLAN.md`, the guide (1.5.0), `PLENTY-CORE-PLAIN.md`, `STATUS.md`, `SETUP-FEDORA.md` and `HANDOVER-PLENTY-CONNECT.md`; the inbox README and log, the Standard 2.4.0, this app's card, both handovers (`20261210 Plenty Connect in Rust handover 1.0.1`, `20261212 Plenty Connect rewrite handover 1.1.0`), the Phase 0 branches note and the look changes 1.2.0; and this repo: `the working notes`, `docs/STATUS.md`, `src/`, `test/`, `test/blackbox/README.md`, the Dockerfile, `compose.yaml` and draft PR #2.

---

## 1. The one rule: old apps keep syncing the whole time

Every step below follows these five promises. If a step can't keep one, it stops and goes on the Held list.

1. **Your real server keeps running today's Node image until you say switch.** The Rust server never goes out as `:latest` or as a version tag until 0.30.0, and that needs your go. Your updater only follows `:latest`, so nothing I publish before then reaches your NAS.
2. **Same protocol, same answers.** Every path, header, JSON name, status code, error code and `message` word stays the same, and so does `hello.features`. Checked three ways: the black-box suite runs against both servers on every push; every recorded call in Plenty Core's `vectors/protocol` gets the same answer; and the comparison tool sends the same calls to both servers on the same copy of the data.
3. **Same data folder, both ways. No move.** The Rust server opens today's `/data` as it is: `plenty.db` with the same tables, columns and PRAGMAs, `keys.json`, the data key (AES-256-GCM, same layout), stored files, parcels, backups and Restock's folder. It never adds a table, a column or an index, and never changes what a value means. So the Node server can open the folder again after the Rust one has used it, and **going back is just changing the tag back**. You mentioned a possible one-time move: I recommend none, because a move is the one thing that would make going back hard. Decided unless you say otherwise.
4. **Same settings and Docker setup.** The same image name (`ghcr.io/plentysoftware/plenty-connect`), port 8787, `/data`, uid 1000, read-only root filesystem, health check path, every `PLENTY_` setting with the same default, and `compose.yaml` and the updater left as they are. Your Dockge file doesn't change by a single line.
5. **Old and new apps side by side.** Every check runs with today's Kotlin apps and with Rust apps (Plenty Core's sample, then the Rust Plenty Connect app) on the same server, both servers. Anything that only exists for old apps (version 1 signatures, fields old apps leave out, the 0.4 passphrase migration and the like) is kept exactly as it is. Clean-up comes in Phase 7, once every app has moved.

## 2. What exists today (what I found)

- **Server:** 8,383 lines of Node in `src/` (`api.mjs` 2,573, `store.mjs` 1,448, then 21 smaller files), no npm packages, about 130 `/api/v1` paths. SQLite via `node:sqlite`, `PRAGMA journal_mode = WAL; foreign_keys = ON`. 19 tables, plus 21 columns added over time by "add it if it's missing" lines. Those lines are the reason going back works: Node only ever adds what's missing.
- **Restock inside:** `src/restock.mjs` loads Restock's own server code (`vendor/restock`, 1.4.0) inside the Node process (`/api/v3`, its web pages, passphrase checks, restore).
- **Web page:** `public/`, served as it is.
- **The phone app is in this repo:** `android/`, Kotlin, 3,617 lines (`AdminActivity` 1,763, `MainActivity` 545, then `AppPageActivity`, `JoinQr`, `Form`, `MineActivity`, `TwoStep`, `ConnectSettingsActivity`, `SignInActivity`, `Ui`, `Api`), on `plenty-apps` (submodule at 9ccc65f), app ID `org.plentysoftware.connect`, 0.22.0 (version code 30).
- **Black-box suite (PR #2, branch `core-black-box`, now mine):** the helpers, the `/__test/` fixtures, `PLENTY_RECORD`, and a CI job against a separately started server. 12 files still to move onto the helpers: `budget`, `collections020`, `features`, `household`, `music`, `musicaccounts`, `parcels`, `restore`, `security2`, `sharing`, `v021`, `webdata020`. (`webpage` checks the page's own files and `node-only` holds tests that can only run inside Node; both stay as they are.)
- **Plenty Core 0.10.x** already has, for the server: the box's server half (`boxv1::server_keys`), signing strings v1 and v2, checking signatures, share strings and rights (`plenty-model`), feature names, sealing formats, and the vectors (box, signing, errors, share, rights, ids, backup with a real `plenty.db`, parcels, protocol: 162 real calls).
- **Not found:** the server handover says the Node server "refuses to start if the folder was written by a newer server". I found no such check in today's code. The Rust server won't invent one (that would be a new behaviour). It's safe anyway, because neither server changes the schema. Noted in STATUS.

## 3. The order of work

Each step ends with its black-box tests passing against **both** servers, then one push. The steps are the server handover's §8 with what I found folded in.

### Part A: the server (branch `rust-server`, from `core-black-box`; Rust in `server/`)

| Step | What | Done when |
|---|---|---|
| 0 | **Finish the black-box suite:** move the 12 files onto the helpers; record their calls as more protocol vectors for Plenty Core | All files pass against Node, in-process and separately started; the vectors are on a Plenty Core branch (§5) |
| 0b | **Old-and-new tests**, new to the suite: a server switch in the middle of a test (Node writes, Rust carries on, Node opens it again) | Ready for when the Rust server exists |
| 1 | `server/docs/DATA.md`: every table, column, index, PRAGMA, file and folder in `/data`, what the data key seals, file modes. A Rust tool opens a copy read-only and prints the same summary as `tools/check-data.mjs` | Matches Node on Plenty Core's backup vector and on test data |
| 2 | The spine: settings, `keys.json` and the data key file, `/api/v1/health`, `/api/v1/box`, the box, signatures v1 and v2, nonces, the 10-minute clock rule, trusted proxies (`addr`, `net`), the `/__test/` fixtures with the same safety rules (refused in production and in a container) | `box`, `security`, `security2`; box and signing vectors |
| 3 | Setup code, join, join preview, join codes (40 apps), `restock.code`, hello, leave | `core`, `features`, `household` |
| 4 | Sync: read and send, revs, conflicts, `lastWins`, shares, things inside things, id ownership, private-only, kept fields and explicit `null`, limits, `507 full` | `sharing`, `collections020`, `fixes*`, `allday`; share, rights, ids and protocol vectors |
| 5 | Files (streamed, never held whole), phone backups, history, moves, restore, Recently deleted, removing people and phones | `restore`, `people` |
| 6 | Web sign-in, two-step, sessions, admin calls, `/api/v1/mine/*`, downloads (same zip), audit log, the web page's headers (CSP, caching, types) | `twostep`, `webpage`, `webdata020`, `v022`; the web page clicked through |
| 7 | App switches (`app-off`), public links, calendar links, repeat rules, `fetchguard` | `links020`, `v021` |
| 8 | Parcels and photo shares | `parcels`, `photoshares` |
| 9 | Budget, recipes, warranty, plants, maps, weather, mail settings, price tracker, settings copy | `budget`, `recipes`, `warranty`, `plants` |
| 10 | Music: Lidarr, Music Assistant, Jellyfin accounts, now playing | `music`, `musicaccounts` |
| 11 | Home Assistant (every minute, ticked entities only, `plenty_*` events) | `hacontrol` |
| 12 | Nightly backups after 3 am, keep rules, `restore-pending.json`, the Update button (`PLENTY_UPDATE_*`) | New black-box tests, written against Node first |
| 13 | Restock inside, as agreed: Restock's own server runs as a **helper program** (`node vendor/restock/...`) on a local socket inside the container; the Rust server passes `/api/v3` and its pages through, and stops it when Restock is off | Restock's own tests through the Rust server |
| 14 | The Docker image: the same labels, user, volume, port and health check (`plenty-connect health`, no Node needed for it); Alpine, x86_64 and arm64; Node stays in the image only for the Restock helper | An image test: read-only root, uid 1000, `0600` files; `compose.yaml` runs it unchanged |
| 15 | **The comparison tool** (`plenty-core/tools/compare`, on a Plenty Core branch): the same calls to both servers from one copy of the data, ignoring times and random values | No differences on test data and on Plenty Core's backup vector |
| 16 | **The preview, on this Fedora computer, not the NAS** (your wish, 13 Dec): you copy last night's server backup (`backups/<date>/` and `keys.json`) to this computer once (I'll give you the exact commands; it only reads files the server already made, nothing on the NAS changes or restarts). Here, in Podman, today's Node image and the Rust image each start on their own copy; the comparison tool sends both the same calls (joining its own test phones identically on both, then syncing, sharing, the web page's calls, downloads, backups). The emulator and the test phone, with today's released apps, also sync against the Rust copy (over USB with `adb reverse`). A fresh copy every few days, if you're happy to make one | Two weeks, no differences. Your data never leaves your machines, and the copies are deleted at the end |
| 17 | **The switch, 0.30.0** (your go): backup first, then the normal image becomes the Rust server; the Node image stays as `:node` for one more release | Every phone in the house syncs (the first time real phones meet the Rust server, so it's done when you're home to watch, with the way back written in the release note: change the tag back) |

Between steps 14 and 16 the Rust server also runs the family's **household check** (`plenty-apps/tools/household.mjs`) with today's released Kotlin apps, and a **load check** (20 people, 200,000 records, a 2 GB parcel; memory stays small).

### Part B: the phone app (branch `rust-app`; the Rust app in `app/`, the Kotlin `android/` left where it is)

Starts once the server has passed step 6, so the app's admin calls can be checked against both servers.

1. **The inventory** (`docs/REWRITE.md`, guide §17): every screen (Home, Apps, People, Server, a page per app with Sync now and Resync, Mine, Sign in, Two-step, Join QR, Public link, Restock, Settings), every admin call, every word, the shortcuts, what's kept on the phone, and the screenshots on `ci-results` (`screens-phone/`) as the picture of done.
2. **The admin calls** as a small Rust module of the app's own, on Plenty Core's client.
3. **Screens from `plenty-ui` only**, side by side with today's screenshots in all six variants. Anything today's app does that `plenty-ui` lacks goes into Plenty Core first (rule 14), on a branch.
4. **Same identity:** `org.plentysoftware.connect`, the same signing key, name and icon, a higher version code, and an `activity-alias` for every old activity name and shortcut. The phone stays joined.
5. **The takeover test** on the emulator (`plenty-pixel-9a`): install 0.22.0, join a test server, update to the Rust build, and check the phone is still joined, still an admin, and every page shows the same. Then the same on your Pixel 9a, with your go, on a test install only.
6. **The family door** keeps working both ways: the Rust Connect app with Kotlin apps on the same phone, and Kotlin Connect with Rust apps.
7. **Release:** the server and the app always share one version number. If the Rust app is ready with the switch, both go out as 0.30.0. If not, 0.30.0 carries the Kotlin app, and the Rust app follows as 0.31.0.

**One thing that differs from the plan:** the plan puts the phone app fourth, after Calculator, Clock and To Do. You've now asked for it in this job, so it goes after the Rust server here. Calculator (in flight) has already proved most of `plenty-ui` and the shell. Clock and To Do aren't needed for this app (it has no alarms, widgets or recycle bin). Decided, and recorded.

**Looks:** "no design changes" means the app looks as today's Rust apps do with Plenty Core's look (the changes already decided in "Plenty Core look changes 1.2.0", like "Sync with another device"), with its own screens exactly as today. Anything else that would look or behave differently goes to Held for you.

## 4. What I'll research, and when

| What | Why | When |
|---|---|---|
| `rusqlite` (bundled SQLite) on a `node:sqlite` file: version, WAL, `foreign_keys`, locking, reading while Node holds it | Promise 3 | Step 1 |
| **JSON exactly as Node writes it:** key order (`serde_json` with `preserve_order`), numbers (JavaScript's `1` vs `1.0`, big integers), `undefined` fields left out, string escaping | The most likely source of "nearly the same" answers. Phones parse JSON, so most differences wouldn't matter, but the rule is the same answers | Step 2, with a Rust check against every protocol vector |
| Headers as Node sends them: casing, `Content-Type` charset, `Content-Length` and chunked, CSP and caching | Web page and old phones | Steps 2 and 6 |
| `axum` limits and streaming for 2 GB uploads and downloads; Node's time-outs | No whole files in memory | Step 5 |
| Time and time zones: `TZ` for 3 am backups, repeat rules, all-day events | `allday`, step 12 | Steps 4 and 12 |
| Rate limits: where Node keeps them (in memory, lost on restart) | Same answers after a restart | Step 3 |
| The Restock helper: starting, stopping, a Unix socket in a read-only container (`/tmp` is the tmpfs), passphrase checks and restore through it | Step 13 | Step 13 |
| Cross-building arm64 (musl) in GitHub Actions, and the image size | Step 14 | Step 14 |
| Crates beyond the agreed list: likely `subtle` (constant-time comparison), `multer` or our own multipart reader, `tokio-util`, `hyper-util`, `tower-http` (static files), `zip`, `flate2`. Each named with why in its pull request, `cargo deny` clean | Guide §6 | As each step needs it |

## 5. Plenty Core: what I'll need, on its own branch

The other session owns plenty-core `main`. Anything I need goes on **plenty-core branch `connect-server`**, and I tell you in each report so the two sessions don't clash. Expected:

- The **server's own error words** (status, code and words for every problem the server gives, from `vectors/errors/node.json`) in `plenty-protocol`, beside the phone words it already has.
- Anything the server needs from `plenty-model` rights or `plenty-crypto` that only the phone side has so far (I'll check in step 1; what's there looks close).
- More **protocol vectors** from the 12 files I move in step 0.
- `tools/compare` (step 15). Today it's an empty folder.

The Rust server pins an exact Plenty Core version (a tag, or the branch's commit until it's released).

## 6. How long

Honest guesses, in working sessions on this computer. The calendar time is mostly the two-week preview, which is your clock, not mine.

| Part | Work |
|---|---|
| Step 0 (12 test files, old-and-new tests) | 1 to 2 days |
| Steps 1 to 4 (data, spine, joining, sync) | 3 to 4 days |
| Steps 5 to 13 (everything else, Restock helper) | 5 to 8 days |
| Steps 14 and 15 (image, comparison tool, household and load checks) | 2 to 3 days |
| **Server ready for the preview** | **about 2 to 3 weeks** |
| Preview on this computer | 2 weeks (one copy from you to start) |
| Phone app (inventory to takeover test), overlapping the server from step 6 | 1 to 2 weeks |
| **The switch (0.30.0)** | **about 5 to 6 weeks from your go** |

The handover estimated 6 to 10 weeks for the server. Plenty Core's pace so far suggests it'll be quicker, but `api.mjs` is long and the "same answers, byte for byte" rule is strict, so I've left room.

## 7. What needs you, and when

| When | What |
|---|---|
| Now | **Your go** on this outline |
| Step 0 | Reviewing PR #2 once all the files are moved (it's yours to merge, rule 13) |
| Step 16 | One copy of last night's backup and `keys.json` onto this computer (exact commands given then). Nothing runs on the NAS. I never reach into it |
| Phone app | A test install on your Pixel 9a (emulator first), and your click-test |
| Step 17 | Your go on the switch, after a backup of `/data` (I'll give you the exact commands) and with the way back written down |

**The handover's two questions, answered (13 Dec):**
1. The preview: **not on the NAS** (it might sign you out or do odd things). It runs on this computer, on a copy (step 16).
2. **Nobody runs apps older than 0.20.0.** Version 1 signatures still stay exactly as today (no behaviour change); `PLENTY_ALLOW_OLD_SIGNATURES` can be turned off later, in Phase 7, not now.

## 8. The stop list, and where decisions go

- Never touched: your live server, its data, its container, your Dockge file, your phone's settings (Stay awake stays as it is).
- No merging into `main` and no 1.x release without you. Beta releases of the Node server don't happen in this job unless a fix you approve needs one in both servers.
- A bug found in Node goes to Held. If you say fix it, it's fixed in both servers in the same release.
- Decisions go in this repo's `docs/STATUS.md` under "Decisions made for Declan", with the date and why.
- No the build session credit anywhere. Every document named `YYYYMMDD Title X.Y.Z`. The inbox kept tidy after each piece.

## 9. Decisions made in this outline (also in STATUS)

- 13 Dec: **No data move.** The Rust server uses `/data` exactly as it is, so going back is changing the tag back.
- 13 Dec: **The phone app comes in this job, after the server** (ahead of Clock and To Do in the plan), because you asked for it here and it needs nothing Clock or To Do would prove first.
- 13 Dec: **Branches:** `rust-server` (from `core-black-box`) and `rust-app` in this repo; `connect-server` in plenty-core.
- 13 Dec: **No "newer server" refusal**, since today's Node has none (a new behaviour otherwise).
- 13 Dec: The preview is published only as `:rust-preview`, never `:latest`, until 0.30.0. Because the preview now runs here, publishing `:rust-preview` isn't needed for it; it's built locally with Podman, and the registry only sees the Rust image at 0.30.0.
- 13 Dec: **Preview on this computer, on a copy of a nightly backup**, instead of the NAS (Declan's wish). The plan's "every phone in the house syncs against it" becomes: the test phone and emulator with today's released apps on the copy, then the real phones at the switch.

## 10. Carrying on by itself

You asked for this to keep going on its own. It runs as a self-pacing loop in this the build session session: after each step it picks up the next one from this outline, pushes each batch, and writes each decision in `docs/STATUS.md` under "Decisions made for Declan". It only stops for the stop list (anything you must do yourself, merging into `main`, a release, deleting what can't be got back, Node and Kotlin disagreeing, anything people would see change). Those go under Held, and it carries on with whatever else it can. The loop ends when this session is closed; to start it again, open the build session in `~/plenty/plenty-connect` and paste the line at the bottom of the app's card.
