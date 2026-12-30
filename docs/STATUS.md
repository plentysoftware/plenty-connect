# Plenty Connect: status

## Version
- **Released:** server `v0.36.2` and app `android-v0.36.2` (31 Dec, 2588e7d, version code 47): bundle 6, the rest of Connect (K13 invite links, K25 device tidy-up, K7 history, K14 guests, K17 storage, K18 letter, K22 merge, K4 test restore, K3 the USB off-site copy, K6 away from home, X18 member pack, X14 switching guide, K2 CalDAV and CardDAV). Declan's server is his own: never touched. Earlier releases, runs and decisions: `docs/HISTORY.md`.
- **Next: 0.36.3** (branch `connect-0363`, version code 48), with Plenty Core 0.35.2 (`app/plenty-core` at `v0.35.2`, 0f766ae; the server's own Core pieces stay at `v0.34.2`):
  - **K3, a copy to a friend's Plenty Connect** (design 1.1.0 in the inbox): server `friend.rs` (`friend-copy`): pairing with a code from each admin, signed calls, 4 MB pieces sealed with a key from the data key, the newest 2 kept, rooms 0 to 250 GB, a cap, 3 to 7 am, resumable, a monthly check, a silent friend's Needs you, Hand back and `POST /api/v1/setup/from-friend`. The app's Backups › A friend's Plenty Connect. `test/friend.test.mjs` (three servers).
  - **K15, the family emergency sheet:** server `sheet.rs` (`emergency-sheet`): Core's four groups, the household's lines (admins), each person's own (up to 10), guests only when given (`PUT /api/v1/web/guests/<id>/sheet`), offline copy on and public link off by default (the link through `/link#…`, read only). The app: `admin/rest/sheet.rs`, Core's `EmergencySheetPage` over the page's rows, Print or save as PDF (`printed::EmergencySheet::pdf`, `plenty_shell::print`; Save the PDF where there's no print service), the offline copy in the app's store, from Settings › Plenty Connect, Home (everyone but admins) and the Server tab. `test/sheet.test.mjs`.
  - **Core 0.35.2's changes:** the data lock applied straight after the store opens (always off: Connect keeps no records); `app/deny.toml`'s `sqlcipher-src` exception; rusqlite 0.43 with SQLCipher in both app locks; the app's own Android Lint (`:app:lintRelease` in App's apk job, failing on any warning); StrictMode's lines from the debug build kept in phone-checks; Core's lists' room under the last row (off on This phone and an app's page, which have no round +); STATUS at most 40 lines, history in `docs/HISTORY.md`.
- **The family checks' test server (30 Dec):** `start-node.mjs` uses `ghcr.io/plentysoftware/plenty-connect:fixtures` (the release's server built with its fixtures by `tools/fixtures.Dockerfile`, pushed by release.yml from the version tag only). `GET /__test/household-messages` (0.36.1) shows every household message kept, for Talk's checks too.

## 0.36.1: household messages (TALK-03, Ring a phone and I'm OK)
- **Server:** `messages.rs`, feature `household-messages`. `ring` (only from people the owner allowed; nobody by default; 3 in 10 minutes; waits 10 minutes), `ok-ask` (anyone unless turned off; on by default; 1 an hour; waits a day), `ok-answer` (only to a waiting question, back to the asker). Each goes once every listening phone of its person has acked it, or when it runs out (nightly clean-up too). Live channel `messages` and a push ping to that person only (`push::to_person`). `docs/api.md`; `test/messages.test.mjs`.
- **Different from Talk's first proposal** (written in Talk's plan doc): the id is the server's; no parent link exists on the server, so a child rings a parent once the parent allows it, like anyone; the ring log is kept on the phone.

## What it does now
The household's own sync server and its phone app: people, devices, every Plenty app's collections, sharing, Recently deleted, backups, Files parcels, calendar links, public links, Home Assistant for apps, Jellyfin household accounts, Restock, and the admins' web page.

## Test first
- On the 6a (30 Dec, test server): checked the privacy pages, Emergency access, the Safety reset preview, What's new, the health card, the storage meter, the accent on dark, the data map at font 1.3, and Go ahead and Keep them on held deletes. Home's held-delete row comes first in Needs you (Core shows one need at a time; on 44ce31c and ceebb19 it sat behind a Join row): check it once on the release build.

## Next
- The next bundle in the work plan. The test server keeps made-up probe devices from the 0.36.0 phone check (Brake probe one to four).
