# Plenty Connect: status

## Version
- **Released:** server `v0.36.0` and app `android-v0.36.0` (30 Dec, 2c2bf66, version code 45, on Plenty Core 0.35.0). Declan's server is his own: never touched. Earlier releases, runs and decisions: `docs/STATUS-history.md`.
- **The family checks' test server (30 Dec):** since 0.36.0 the release image has no test server (PLENTY-04), so every app's Household and Restore check failed (start-node.mjs copied it out of `:latest`). Now `start-node.mjs` uses `ghcr.io/plentysoftware/plenty-connect:fixtures`: the release's server built with its fixtures by `tools/fixtures.Dockerfile`, pushed by release.yml after each release as `:fixtures` and `:fixtures-<version>`, from the version tag only (`tools/fixtures-tag-guard.sh`). For 0.36.0, which is already out: run release.yml by hand with tag `v0.36.0` and fixtures_only. server.yml checks the release image refuses test-server and the fixtures image answers.

## What it does now
The household's own sync server and its phone app: people, devices, every Plenty app's collections, sharing, Recently deleted, backups, Files parcels, calendar links, public links, Home Assistant for apps, Jellyfin household accounts, Restock, and the admins' web page.

## Recent (0.36.0, step 1: onto Plenty Core 0.34.9)
- **App lock is Core's:** `PlentyLockHost` exported; the app's own `LockScreen`, its 20 `lock-*` properties and callbacks, and the lock's place in `depth` and Back are gone (`PlentyWindow` draws the lock over everything, hides every screen and dialog under it, and takes Back first). `wire_lock` still opens it at start; Lock again after is Core's (Android's Start), with no timer of the app's own.
- **Home and away addresses:** Settings › Plenty Connect's quiet line says which address is in use (`in_use` from `client.last_worked()`), and Home says it too. The Server addresses form, its page and Add a device's QR page use Core's words, "Server address (at home, optional)" and "Server address (away from home)", and "Either address is enough. With both, the one at home is tried first." The server already hands out both in every join link and QR code (`h` and `a`; `web::join_link`), and an invite needs only one (409 `address` with neither).
- **Header card shortcuts** (Carry row 54): a person's page has Add device · Download · Rename; a device's page Rename · Disconnect (not for this phone).

## Recent (0.36.0, step 2: the foundations, round 1)
- **Server:** `health.rs` (K5, `GET /api/v1/web/health`), `roles.rs` (F1; `you.role` in hello), `requests.rs` (F6), `household.rs` (K24; `household` in hello), `push.rs` (K1, UnifiedPush pings after a sync), `mail.rs` (K23, SMTP on the rustls already in the build), `seen.rs` (F3). Features `push`, `roles`, `requests`, `household-defaults`, `who-saw`; `docs/api.md` has them; `test/foundations.test.mjs` checks each, and that every admin route refuses a phone that isn't an admin's.
- **App:** a person's Role row; Waiting for you (Server tab, Allow or Refuse); Home's health and requests lines for admins. The Admin switch stays beside Role for now.

## Recent (0.36.0, step 2, round 2)
- **K9:** `passkeys.rs` (WebAuthn ES256, discoverable, no attestation; name-only pages over https) and `oidc.rs` (Pocket ID or any OpenID Connect sign-in: code flow with PKCE, userinfo `sub`, each admin links their own). `about.signIn` tells the sign-in page; Settings › Privacy and security adds and removes them. `test/signin.test.mjs`.
- **F4, F7 (server):** `safety.rs` (Safety reset: stop sharing, links off, other phones signed out, nothing deleted) and `emergency.rs` (Emergency access: nobody by default, a wait, the owner can refuse, then a download that shows in Who saw what). `test/family.test.mjs`.
- **Web Settings:** Household (instant sync, region, the six defaults) and Email cards; set-up's first step asks for the region (`POST /api/v1/setup` keeps it). Plenty Core pinned at 909e6be.

## Recent (0.36.0, round 3: the outside reviews, and a first-run fault)
- **PLENTY-04:** fixtures behind the `test-fixtures` feature (default on, so CI keeps them); `Dockerfile.rust` builds `--no-default-features`; CI lints that build too. **SEC-03:** `PLENTY_KEY_DIR` (compose: `/keys`): a new server makes its data key there, says where (log, set-up, Settings); a lost key file is never swapped for a new key. **First run:** compose uses Docker volumes; a data folder not the server's says "Run: sudo chown -R 1000:1000 ./data"; the log says the uid. `image.sh` checks all three. **ENG-10:** `brake.rs`: more than half of a kind (50+) deleted within an hour waits for Go ahead or Keep them; admins answer and Bring back on Recently deleted. `test/brake.test.mjs`. **PLENTY-03:** with K22 (bundle 6); no merge exists yet. **SEC-09** (`homeCert`, links carry `t`), **PRIV-02/07** (`limit` lines), **WEATHE-02** (Canberra; a CI guard). **Test image:** `gh workflow run server.yml --ref connect-0360 -f test_image=true` pushes `:test` and `:test-<commit>` after every check is green; `tools/image-tag-guard.sh` refuses anything else, and the rust job proves it.

## Recent (0.36.0, round 9: the app on Plenty Core 0.35.0)
- **Privacy and security's Plenty Connect card** (F1 to F10): Your role, Who can see my things, Who saw what, Keep for…, Emergency access (add, Say no, Ask for access, the wait, Remove), Where my data lives, Download everything and Safety reset, answered in `privacy.rs` from the server on a background thread. **What's new** (`whats_new.rs`, screen 8). **Recently deleted** shows the deletes the server holds (Go ahead or Keep them, Core's red question). **Home's** card is Core's `HealthCard` (with the instant-sync light); the Server tab has Core's `StorageMeter`; People leaves `room-under-action`. Roles use Core's names (Guest once the server has guests). The household's defaults apply once per server after the first hello. A locked Simple mode asks App lock's PIN to turn off.
- **Rounds 12 and 13 (the 6a check):** held deletes had no way in. Now Home's Needs you has a row for each one (Home asks the server itself, for everyone), and the Server tab's Recently deleted starts with What I deleted.
- **Not for Connect:** sync_job, the phone-side brake count, clashes, Undo and history, and Lock the data on this phone (the app keeps no records of its own); SetupSteps (no set-up on the phone) and a child's limits (no server side yet).

## Carry list (still open before 0.36.0)
- **Done:** 13 (Core's shared pages hide the rows Connect doesn't use), 54 (above), 90 (above), 92 (App lock is Core's). 76–89: done in 0.35.6 or with Core's pieces (see the history). **Not relevant:** 1 and 8 (the app has no Your data, export or import of its own; downloads are the server's), 2, 18 and 25 (no list acts on several at once: people and devices are changed one at a time), 91 (no switch, see above).

## Test first
- On the 6a (30 Dec, test server): checked the privacy pages, Emergency access, the Safety reset preview, What's new, the health card, the storage meter, the accent on dark, the data map at font 1.3, and Go ahead and Keep them on held deletes. Home's held-delete row comes first in Needs you (Core shows one need at a time; on 44ce31c and ceebb19 it sat behind a Join row): check it once on the release build.

## Next
- The next bundle in the work plan. The test server keeps made-up probe devices from the 0.36.0 phone check (Brake probe one to four).
