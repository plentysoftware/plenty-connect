# Plenty Connect: status

## Version
- **Released:** server `v0.35.5` (24 Dec, ab3be3b); app `android-v0.35.6` (26 Dec, main 1796f8f, version code 44, on Plenty Core 0.34.8). Declan's server is his own: never touched. Earlier releases, runs and decisions: `docs/STATUS-history.md`.
- **In progress: 0.36.0, server and app** (bundle 3, "The foundations"; branch `connect-0360` from main 1796f8f). Version 0.36.0 everywhere, version code 45. Step 1: onto Plenty Core 0.34.9 (`core-0349` fdb7d4f until Core's tag). Step 2: bundle 3's Connect features.

## What it does now
The household's own sync server and its phone app: people, devices, every Plenty app's collections, sharing, Recently deleted, backups, Files parcels, calendar links, public links, Home Assistant for apps, Jellyfin household accounts, Restock, and the admins' web page.

## Recent (0.36.0, step 1: onto Plenty Core 0.34.9)
- **App lock is Core's:** `PlentyLockHost` exported; the app's own `LockScreen`, its 20 `lock-*` properties and callbacks, and the lock's place in `depth` and Back are gone (`PlentyWindow` draws the lock over everything, hides every screen and dialog under it, and takes Back first). `wire_lock` still opens it at start; Lock again after is Core's (Android's Start), with no timer of the app's own.
- **Deletes:** nothing to drop. The app never had the "Deletes reach Plenty Connect" switch (it keeps nothing of its own); the admin's deletes are the server's.
- **Home and away addresses:** Settings › Plenty Connect's quiet line says which address is in use (`in_use` from `client.last_worked()`), and Home says it too. The Server addresses form, its page and Add a device's QR page use Core's words, "Server address (at home, optional)" and "Server address (away from home)", and "Either address is enough. With both, the one at home is tried first." The server already hands out both in every join link and QR code (`h` and `a`; `web::join_link`), and an invite needs only one (409 `address` with neither).
- **Header card shortcuts** (Carry row 54): a person's page has Add device · Download · Rename; a device's page Rename · Disconnect (not for this phone).
- **The seeded screen walk:** the test household has Alex (two devices), Sam (two), Jordan, Riley and Grandma June, names only (no phone numbers in any picture).

## Carry list (still open before 0.36.0)
- **Done:** 13 (Core's shared pages hide the rows Connect doesn't use), 54 (above), 90 (above), 92 (App lock is Core's). 76–89: done in 0.35.6 or with Core's pieces (see the history).
- **Not relevant:** 1 and 8 (the app has no Your data, export or import of its own; downloads are the server's), 2, 18 and 25 (no list acts on several at once: people and devices are changed one at a time), 91 (no switch, see above).
- **11 (hard-to-find features):** reviewed: every action is a row, a header shortcut or the ⋮; nothing only behind a gesture or typing.

## Decisions made for Declan
- A person's header shortcuts are Add device, Download and Rename (the likely jobs; Remove stays in the ⋮, in red). A device's are Rename and Disconnect.

## Held
- Nothing.

## Test first
- On the 3a: App lock (turn on, leave, come back after Lock again after; Back on the lock leaves the app); Settings › Plenty Connect's "Using the home address now"; a person's and a device's shortcuts.

## Next
- Step 2: bundle 3's Connect features (the work plan's K1, K5, K8, K9, K23, K24, F1, F3, F4, F6, F7, F8, X4's server side).
