20261210 · Plenty Connect in Rust handover · 1.0.1

# Plenty Connect in Rust: handover

**Rewriting the Plenty Connect server in Rust, and later its phone app**

10 December 2026 · from the Plenty Connect chat · for the chat that does this work

Attach with this: the Plenty Software Standard (edition 2), the Plenty Rust plan (`PLAN.md`) and the Plenty Core guide (`PLENTY-CORE.md`).

> **The plan is approved** (10 December 2026). Your first job is still an outline for Declan: what you'll build first, what you'll research, how long, how much effort. **The outline and any design work happen in this chat; the building happens in Claude Code on Declan's Fedora computer** (§20).

---

## Contents

1. [The job in one paragraph](#1-the-job-in-one-paragraph)
2. [Standing rules](#2-standing-rules)
3. [What exists today](#3-what-exists-today)
4. [The promises the new server must keep](#4-the-promises-the-new-server-must-keep)
5. [How the new server is put together](#5-how-the-new-server-is-put-together)
6. [The data folder](#6-the-data-folder)
7. [Settings (environment variables)](#7-settings-environment-variables)
8. [The work, in order](#8-the-work-in-order)
9. [Module by module](#9-module-by-module)
10. [The web page](#10-the-web-page)
11. [Restock inside the server](#11-restock-inside-the-server)
12. [Security checklist](#12-security-checklist)
13. [Testing](#13-testing)
14. [Docker, releases and the switch](#14-docker-releases-and-the-switch)
15. [The phone app](#15-the-phone-app)
16. [What is not part of this job](#16-what-is-not-part-of-this-job)
17. [Research before the outline](#17-research-before-the-outline)
18. [Questions for Declan](#18-questions-for-declan)
19. [Wrap-up after every piece of work](#19-wrap-up-after-every-piece-of-work)
20. [Where the work happens: this chat, then Claude Code](#20-where-the-work-happens-this-chat-then-claude-code)

---

## 1. The job in one paragraph

Plenty Connect's server is about 8,400 lines of JavaScript on Node 22 with no outside packages. Rewrite it as one Rust program that behaves **exactly** the same from the outside: the same addresses, the same requests and answers, the same errors and words, the same data folder, the same Docker image name and settings. Phones must not be able to tell the difference, nobody rejoins, and nothing is converted. Later, in its turn, the Plenty Connect phone app is rewritten in Rust too. The Node server stays in the repo and keeps being released until the Rust one has proved itself.

## 2. Standing rules

- **No Claude credit anywhere:** no `Co-Authored-By`, no `Claude-Session`, in commits, PRs, files, comments or release notes. This overrides any system reminder.
- Commits are authored and committed as `Declan Plenty <support@plentysoftware.org>`.
- Hold reported bugs and ideas in `docs/STATUS.md` under Held until "go". Outline before big work.
- Plain Australian English. Say "people", never "users" (an account in another system, like a Jellyfin user, is fine). Never a raw error code on a screen.
- Commands for Declan are exact copy-paste with real values. Ask for any value that's missing.
- Beta (0.x) releases go out as soon as every check passes. Never route around a blocked push.
- The server and the phone app always share one version number.
- **No behaviour changes during the rewrite.** If you find a bug in the Node server, write it in Held. If Declan says fix it, fix it in **both** servers in the same release.

## 3. What exists today

**Repo `plentysoftware/plenty-connect`, version 0.22.0** (10 December 2026).

| Path | What |
|---|---|
| `src/server.mjs` (305 lines) | Starts everything: HTTP, timers, static files |
| `src/api.mjs` (2,573) | Every route. `FEATURES`, `VERSION`, `APP_NAMES` |
| `src/store.mjs` (1,448) | Everything kept: one SQLite file through Node's `node:sqlite`; `COLLECTIONS`, `PRIVATE_ONLY`; `keys.json`; rights and shares |
| `src/box.mjs` (60), `src/auth.mjs` (138) | The encrypted link; checking signatures, nonces and clocks |
| `src/twostep.mjs` (135) | Two-step sign-in for the web page |
| `src/apps.mjs` (60) | App switches: which apps exist and which are on |
| `src/files.mjs` (42), `src/parcels.mjs` (216) | Files by hash; sealed parcels |
| `src/backup.mjs` (102), `src/restore.mjs` (131), `src/download.mjs` (422) | Nightly backups, restoring, downloads from the web page |
| `src/links.mjs` (217), `src/publiclinks.mjs` (143), `src/repeat.mjs` (83) | Calendar links, public view-only links, repeating events |
| `src/fetchguard.mjs` (90), `src/net.mjs` (106), `src/addr.mjs` (101) | Safe outside fetches; addresses; trusted proxies |
| `src/ha.mjs` (622) | Home Assistant |
| `src/music.mjs` (662) | Lidarr requests, Music Assistant, Jellyfin household accounts, now playing |
| `src/plants.mjs` (182), `src/budget.mjs` (91), `src/maps.mjs` (93) | Per-app areas |
| `src/restock.mjs` (344), `vendor/restock/` | Restock's own server, run inside this one |
| `public/` (360 KB of JavaScript) | The web page: `index.html`, `app.js`, `app.css`, `link.*`, `restock*.js`, `qr.js` |
| `test/*.test.mjs` (30 files) | The tests |
| `docs/protocol.md` (488 lines), `docs/api.md`, `docs/guide.md`, `docs/configuration.md` | The written truth |
| `android/` | The phone app (Kotlin): `MainActivity`, `AdminActivity`, `AppPageActivity`, `MineActivity`, `SignInActivity`, `TwoStep`, `JoinQr`, `Api`, `Form`, `Ui`, `ConnectSettingsActivity`, `ConnectApp` |
| `Dockerfile` | `node:22-alpine`, runs as uid 1000, `/data`, port 8787, read-only root filesystem works, health check on `/api/v1/health` |

**Declan's own setup:** Dockge on TrueNAS, behind a Cloudflare tunnel.

## 4. The promises the new server must keep

1. **Protocol v1, exactly** (`docs/protocol.md`, `docs/api.md`). Same paths, methods, headers, JSON names, status codes, error codes and `message` words. The same `FEATURES` list in `hello`.
2. **The same data folder, both ways.** It opens today's `/data` as it is. After it has run, the Node server can still open that folder. So: **no table changes, no new columns, no changed meanings** until the Node server is retired.
3. **The same settings**, the same defaults, the same port and paths.
4. **The same image name and tags**, so "Update" in Dockge or from the web page just works.
5. **Old apps keep working,** including version 1 signatures under today's rules, and every app older than 0.20.0 that today's server still accepts.
6. **The same limits:** 1000 changes a send; parcels 2 GB each, 10 GB waiting per person, 7 days; audit log 90 days; note history 30 days; the last 10 backup files per app per phone; nightly backups after 3 am kept 1, 3, 6 or 12 months or until deleted; the rate limits in `protocol.md` (identifications 30 a day, calendar link refreshes 10 an hour, and the rest).
7. **The same decisions that stick** (from the repo's `CLAUDE.md`): phones must use the box by default; fields an older app leaves out are kept and explicit `null` clears; apps detect features with `hello.features`; Home Assistant only for entities an admin ticks and events `plenty_*` only; non-admins can't link calendars to private addresses and every fetch and redirect goes through the fetch guard; mail backups private-only and never readable; weather records always private; locked notes never shown or changed on the web.

## 5. How the new server is put together

- **Where:** `plenty-connect/server/` (a Cargo project), beside `src/`.
- **Built with:** `tokio` (async), `axum` (HTTP), `rusqlite` with bundled SQLite (the database), `rustls` (outside HTTPS), `serde`. From Plenty Core: `plenty-model`, `plenty-crypto`, `plenty-protocol`, `plenty-backup`. Pinned to an exact Plenty Core version.
- **One module per area, with the same names as today** so anyone can find the old code beside the new: `api`, `store`, `auth`, `box_`, `twostep`, `apps`, `files`, `parcels`, `backup`, `restore`, `download`, `links`, `publiclinks`, `repeat`, `fetchguard`, `net`, `addr`, `ha`, `music`, `plants`, `budget`, `maps`, `restock`.
- **The database** is used from a small pool of blocking threads (`spawn_blocking`), one writer at a time, in the same journal mode the Node server sets (read `store.mjs` for the exact `PRAGMA` lines and copy them).
- **Timers** (every-minute Home Assistant, calendar link refreshes, nightly backup, clean-ups) are `tokio` tasks with the same timings.
- **Outside requests** (calendar links, Home Assistant, Lidarr, Jellyfin, Music Assistant, Pl@ntNet, Open-Meteo, weather) all go through one `fetchguard` module with the same rules: which addresses are allowed, redirects checked each hop, size and time limits.
- **Rust rules** are the Plenty Core guide's §6: no `unsafe`, no `unwrap` outside tests, one error type per module mapping to a protocol error, nothing personal in logs.
- **Logging:** the same lines an admin sees today where they're documented in `docs/guide.md`; otherwise ids and counts only.

## 6. The data folder

Read `store.mjs` from the top before writing a line. What's known:

| File in `/data` | What |
|---|---|
| `plenty.db`, `plenty.db-wal`, `plenty.db-shm` | SQLite: people, devices, records, versions, files' details, sessions, audit log and more |
| `keys.json` | The server's long-term P-256 key (for the box) and the data key. `PLENTY_DATA_KEY_FILE` can hold the data key off the data disk; if both exist they must match |
| `restore-pending.json` | A restore waiting for the next start |
| stored files, map files, backup files, parcels, Restock's data | In folders under `/data`; list them from the code and write the list into `server/docs/DATA.md` |

- All of these are kept at mode `0600` on start (the Node server does this).
- **First task of Phase 3:** write `server/docs/DATA.md`: every table, column, index and file, what encrypts what with the data key, and every `PRAGMA`. Declan and later chats will rely on it.
- The Rust server must refuse to start, with plain words, if the folder was written by a **newer** server than it understands, exactly as the Node one does.

## 7. Settings (environment variables)

Copy names, meanings and defaults exactly from `docs/configuration.md` and the code. The names in use today:

`PORT` (8787) · `DATA_DIR` (/data) · `PLENTY_SETUP_CODE` · `PLENTY_DATA_KEY_FILE` · `PLENTY_REQUIRE_ENCRYPTION` · `PLENTY_ALLOW_OLD_SIGNATURES` · `PLENTY_TRUSTED_PROXIES` · `PLENTY_TRUST_PROXY` · `PLENTY_STORAGE_PER_PERSON_GB` · `PLENTY_MIN_FREE_MB` · `PLENTY_DOWNLOAD_MAX_GB` · `PLENTY_RESTOCK_MAX_MB` · `PLENTY_UPDATE_TOKEN` · `PLENTY_UPDATE_URL` · `PLENTY_CONTAINER_NAME`

An unknown `PLENTY_` setting is ignored, as now. No new settings during the rewrite.

## 8. The work, in order

Each step ends with its black-box tests passing against the Rust server.

| Step | What | Tests that must pass |
|---|---|---|
| 0 | **Make the tests black-box** (in the Node repo, before any Rust): each test talks to a server at `PLENTY_TEST_URL` over HTTP and sets up its data through the API or a small test-only start-up fixture. Record real requests and answers as vectors for Plenty Core | All 30 files, against Node |
| 1 | `DATA.md`. Open the database read-only from Rust and print a summary that matches the Node server's | — |
| 2 | The spine: config, `keys.json`, `/api/v1/health`, `/api/v1/box`, the box, signatures (v1 and v2 rules), nonces, clocks | `box`, `security`, `security2` |
| 3 | Setup code, join, join preview, join-codes (40 apps), hello, leave | `core`, `features`, `household` |
| 4 | Sync: read and send, revs, conflicts, `lastWins`, shares, things inside things, id ownership, private-only, limits | `sharing`, `collections020`, `fixes*`, `allday` |
| 5 | Files, backups from phones, history, moves and restore, Recently deleted, removing people and phones | `restore`, `people` |
| 6 | Web page sign-in, two-step, sessions, admin calls, `/api/v1/mine/*`, downloads, the audit log | `twostep`, `webpage`, `webdata020`, `v022` |
| 7 | App switches, public links, calendar links, repeat rules | `links020`, `v021` |
| 8 | Parcels and photo shares | `parcels`, `photoshares` |
| 9 | Budget, recipes, warranty, plants, maps, weather, mail settings, price tracker, settings copy | `budget`, `recipes`, `warranty`, `plants` |
| 10 | Music: Lidarr, Music Assistant, Jellyfin accounts, now playing | `music`, `musicaccounts` |
| 11 | Home Assistant | `hacontrol` |
| 12 | Nightly backups, restore-pending, updates from the web page | — (new tests) |
| 13 | Restock inside (§11) | Restock's own tests through the Rust server |
| 14 | Docker image, health check, read-only root filesystem, uid 1000 | image test |
| 15 | Preview on Declan's NAS beside the real one, on a copy of the data; the comparison tool | no differences for two weeks |

Push once per batch. The GitHub queue is shared.

## 9. Module by module

For each: read the Node file fully, list its routes and timers in your outline, port it, and keep the function names where you can.

- **`store`**: the heart. Records with `rev`, `owner`, `share`, `deleted`, versions kept for history; who can see, change, delete and re-share; children following parents; "unshared" tombstones; per-person storage limits and the free-space floor (`507 full`, `disk-full`). Use `plenty-model` for shares, ids and rights so phone and server agree by construction.
- **`auth` and `box_`**: use `plenty-crypto`. Remember which devices have sent a version 2 signature and refuse version 1 from them afterwards. Nonce memory and the 10-minute clock rule as now.
- **`api`**: one `axum` route per route in `api.mjs`. Every error leaves as `{ error, message }`, encrypted when the request was. Write a table in your outline of every route, and tick each off.
- **`twostep`**: the same codes, timings and lock-outs (`429 slow` per address and per name).
- **`apps`**: the app list (key, name, app keys, collections, the `syncs` line) and switches. While an app is off: 403 `app-off` for everything except hello, joining and leaving.
- **`files` and `parcels`**: stream everything. Never hold a whole file in memory. The server can't read a parcel or its file names.
- **`links`, `publiclinks`, `repeat`**: fetches through `fetchguard`; events written `readOnly`; non-admins can't use private addresses.
- **`ha`**: every minute; only ticked entities and lists; events `plenty_*`; records it writes have `by: "ha"`; the token never leaves the server.
- **`music`, `plants`**: per-person rate limits exactly as documented.
- **`backup`, `restore`, `download`**: the same file formats, so a backup made by either server restores on either.

## 10. The web page

- `public/` is served **as it is**. Do not rewrite or restyle it in this job.
- Serve it with the same headers the Node server sends (Content-Security-Policy, caching, content types). Copy them from `server.mjs`.
- Its API calls are part of step 6. If the web page breaks, the Rust server is wrong, not the page.

## 11. Restock inside the server

Today `src/restock.mjs` runs Restock's own JavaScript server (`vendor/restock`) inside the Node process, at `/api/v3` on the same addresses, and hands a `restock.code` back when Restock joins (feature `restock-join`).

A Rust program can't run that JavaScript inside itself. Agreed in the plan:

- **(a) To start with:** the Rust server starts Restock's server as a **helper program** (`node vendor/restock/...`) listening only on a local socket inside the container, passes `/api/v3` and Restock's web pages through to it, and stops it when Restock is switched off. Node stays in the Docker image for this only. `PLENTY_RESTOCK_MAX_MB` still applies. Join codes for Restock are made by calling the helper, as `restock.mjs` does in-process today.
- **(b) Later:** the Restock chat ports the Restock server to Rust, and it's linked in as a crate. Then Node leaves the image.

Either way, **every Restock release still moves `vendor/restock` on with the same version number** (Declan's standing rule), and nothing about Restock's features changes.

## 12. Security checklist

- [ ] The box is required by default; plain requests get 400 `box`.
- [ ] Signature version 2 covers the box header; version 1 is refused for any device that has used version 2.
- [ ] Nonces can't be replayed; clocks more than 10 minutes out are refused.
- [ ] Every error answer to an encrypted request is itself encrypted.
- [ ] Ids can't be claimed across people (`taken`); `__proto__`, `constructor`, `prototype` are refused (keep the check even though Rust doesn't have that weakness, so answers match).
- [ ] Private-only collections never appear for anyone else, on the web page, in downloads or in public links.
- [ ] Locked notes and mail backups are never opened, shown or put in a download.
- [ ] Every outside fetch and every redirect goes through `fetchguard`.
- [ ] Trusted proxy handling matches `addr.mjs` (who the real caller is decides the rate limits).
- [ ] Files in `/data` are mode `0600`; the process runs as uid 1000; the root filesystem can be read-only.
- [ ] Nothing personal in logs. Keys and passphrases are wiped from memory after use.
- [ ] `cargo deny` and `cargo audit` clean; fuzz targets for the box opener, the JSON body reader and the multipart or raw upload paths.
- [ ] Constant-time comparison for codes, tokens and passphrases.

## 13. Testing

1. **The black-box suite** (step 0) runs against both servers on every push (`test.yml` gets a second job).
2. **Rust unit tests** for every module's logic.
3. **The comparison tool** (`plenty-core/tools/compare`): same requests to both servers from the same copy of the data; any difference is a bug in the Rust server unless Declan says otherwise.
4. **The family's household check** (`plenty-apps/tools/household.mjs`) pointed at the Rust server, with today's released apps.
5. **A copy of Declan's real data** (he supplies it when asked, and it never leaves his machines: give him commands that run the comparison on the NAS).
6. **Load:** a large household (20 people, 200,000 records, a 2 GB parcel) to check memory stays small and nothing is held whole.

## 14. Docker, releases and the switch

- **Image:** multi-stage build. Stage one compiles the Rust program for `x86_64` and `arm64`. The final image is Alpine with `tzdata`, the program, `public/`, and (while §11 option (a) lasts) Node and `vendor/restock`. Same labels, `USER`, `VOLUME /data`, `EXPOSE 8787` and health check path. The health check uses the program itself (`plenty-connect health`), not Node.
- **Tags during the preview:** the Rust server is published as `:rust-preview` beside the normal tags. Declan runs it on a different port against a **copy** of `/data`.
- **The switch:** when the "done when" line of the plan's Phase 3 is met, release **0.30.0** where the normal image is the Rust server. The release note says so in plain words, says nothing needs doing, and names the Node image tag to go back to. The Node server is still published as `:node` for one more release.
- **Going back:** stop the container, change the tag to the last Node version, start. Because no table changed, the data opens.
- **Versions** are raised together as now: `package.json`, `VERSION` in `src/api.mjs` (while it exists), `server/Cargo.toml` and `android/gradle.properties`.
- Give Declan the exact Dockge lines for the preview and for the switch at the time, with real values.

## 15. The phone app

The Plenty Connect phone app is Kotlin on the shared code today. It is **not** part of the server rewrite. It is rewritten in Rust in its turn (fourth in the plan's order, after Calculator, Clock and To Do have proved `plenty-ui` and the shell), following the Plenty Core guide §17.

Until then:
- It stays Kotlin and keeps being released with the server under one version number.
- It must keep working against the Rust server with no changes. It is part of the server's test list.

When its turn comes:
- Its screens are rebuilt from `plenty-ui`: Home, Apps, People, Server, a page per app (Sync now, Resync), Mine, Sign in, Two-step, Join QR, Settings.
- The admin calls it makes move into a small Rust module of its own, on Plenty Core's client.
- The family door (join-once codes for up to 40 apps, `sync`, `resync`) is the shell's, shared by every Rust app, and must keep working with Kotlin apps on the same phone.
- It takes over in place from the Kotlin version: the same app ID and key, and the phone stays joined.

## 16. What is not part of this job

- New features, new settings, new error codes or changed words.
- Changing the web page.
- Changing the protocol or anything on disk.
- Rewriting the Restock server.
- Little Joey's server needs (`littlejoey` collection, sharing per child, fast receiving): those are their own held item, added to **both** servers when Declan says go.

## 17. Research before the outline

1. Read all of `docs/protocol.md`, `docs/api.md`, `docs/configuration.md` and the repo's `CLAUDE.md`.
2. Read `store.mjs` and `api.mjs` fully. List every table and every route.
3. How the tests set up their data today, and the smallest change that makes them black-box.
4. `rusqlite` opening a database made by `node:sqlite`: journal mode, `PRAGMA`s, and anything Node sets by default.
5. How the data key is used (what is encrypted at rest, with what method) from `store.mjs`.
6. `axum` body limits and streaming for 2 GB uploads; time-outs that match today's.
7. Cross-building for `arm64` in GitHub Actions, and the image size reached.
8. How the web page's "Update" (`PLENTY_UPDATE_URL`, `PLENTY_UPDATE_TOKEN`, `PLENTY_CONTAINER_NAME`) works, so it keeps working.

## 18. Already decided, and still to ask

**Decided (plan §11):** the Rust server lives in this repo; Restock inside starts as a helper program; the first Rust release is 0.30.0.

**Ask Declan with your outline:**
- Which machine can run the preview beside the real server, and on which port?
- Does anyone in the household still run apps older than 0.20.0? (It decides how long version 1 signatures matter.)

## 19. Wrap-up after every piece of work

1. Update `docs/STATUS.md` (under 40 lines).
2. Tell Declan: what was released (versions and changes), what's held, what to click-test first, and anything still open, including lists for the Plenty Core chat and the Restock chat.

---

## 20. Where the work happens: this chat, then Claude Code

**In this chat (a normal Claude chat):** the outline (§17 and §18), the research, and any design work. The web page keeps its current look in the rewrite. If anything on it is to change, it's designed here with mock-ups first.

**The Claude Code handover:** when Declan says he's happy with the whole outline, write one handover for Claude Code. Claude Code can't see this chat, past chats or Claude's memory, so the handover holds everything: this document's promises and order of work, every decision made in the outline and why, the research results, the module order, the tests, and the open questions. Name it `YYYYMMDD Plenty Connect Rust server Claude Code handover 1.0.0.md` (Standard §2) and tell Declan to save it into `/srv/plenty-inbox/4-Apps/Plenty-Connect/Handovers/`.

**In Claude Code, on Declan's Fedora computer:** all the building: the Rust server, the tests, the comparison runs, the Docker image, the releases.

- **Where your papers are:** this handover is in `/srv/plenty-inbox/4-Apps/Plenty-Connect/Handovers/`, the plan and the Plenty Core guide in `3-Plenty-Core/`, and the Standard in `1-Standards/`. Copy this handover into `plenty-connect/docs/handovers/` and commit it before starting. Check the inbox again whenever Declan says he's added something, and keep it tidy at the end of each piece of work (guide §25.4).

- **If setup hasn't been done yet,** do it first, exactly as the Plenty Core guide §25 says: tell Declan each step with copy-paste Fedora commands, say what each download is, why, how big and where from, and wait for his yes; never run `sudo` yourself; explain every permission; turn off Claude's credit on commits first and prove it with a test commit.
- **What the server needs on top:** Node 22 (the old server's tests and the comparison tool), Podman with `podman-docker` (building and running the image), and the `sqlite` command-line tool (looking inside test databases). Ask before each.
- **Running the preview beside the real server** happens on the NAS, not on Fedora. Give Declan the exact Dockge lines; never reach into the NAS yourself.
- **Releases** still run in GitHub Actions (`release.yml`), so the image is built and signed there, not on the computer.
- Anything the handover doesn't cover goes in `docs/STATUS.md` under Open questions, and Declan takes it back to this chat.
