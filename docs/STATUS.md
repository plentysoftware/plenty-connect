# Plenty Connect: status

## Version

0.20.3 (beta, not released yet: waiting on the Maps check), December 2026 (server and app). Shared code: plenty-apps c516082.

## What it does now

The household's own sync server and its phone app: people, devices, every Plenty app's collections, sharing, Recently deleted, backups, Files parcels, calendar links, Home Assistant for apps, Jellyfin household accounts, and the web page.

## Recent

- 0.20.3: Plenty Budget's `budget` collection (private, ids per person, whole cents); a Budget receipt can keep up to 4 photos (`files`, up to 8 MB each, feature `budget-receipt-photos`), in backups and downloads; wording for Gallery's photos and videos; phone-readable parcel limits (`hello.limits`, `GET /api/v1/parcels/limits`); one stored body for several parcels (`sameBodyAs`); `unknown-collection`; plain words for refusals that had none (`bad`, `taken`, `view-only`, `not-owner`, `no-data`).
- 0.20.2: the web page's Users tab is now People; the app is on shared code 807f0c0.
- 0.20.1: phones fetch sent files without the encrypted link (the body is sealed already).
- 0.20.0: security review, signing v2, encryption required, sealed data at rest, 90-day audit log, every handover feature.

## Held (waiting for Declan's go)

- Talk's Plenty-to-Plenty messaging and duplicate-contacts tidy-up (later rounds).

## Known issues

- None known.

## Click-test first

- Web page: the People tab, and a non-admin's passphrase help.
- Files: Send through Plenty Connect (needs 0.20.1 or newer).
- Music: Add from Plenty Connect with Quick Connect.

## Lists from app chats

- Maps (7 Dec): household check, Maps debug build (a place doubled after leave and rejoin). Held until Maps follows up.
- Camera 0.3.1 has no Plenty Connect (no sync, no INTERNET). Camera is out of plenty-apps' app list and its listing says so; Camera must still pass `connect = false` to the shared main settings page.
- Work branches, all `p3-*-0203`, none on main yet: plenty-apps (CI would not start: startup_failure on GitHub, nothing to do with the code), plenty-fdroid (Budget listing and icon, Camera, Gallery, Talk, Maps, Connect wording), plentysoftware.org (Budget on the apps page), .github (profile). Merge them with 0.20.3.
- Budget 0.2.0 keeps receipt photos and sends them to the server (the server side is in this 0.20.3). Its README, SECURITY.md and Help now say so.
- Maps' 28 settings keys were checked against the shared secret and this-phone-only rules: none are caught. The server has no settings-file allow-list.
