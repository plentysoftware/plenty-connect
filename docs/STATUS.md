# Plenty Connect: status

## Version
- **Released:** server `v0.36.3` and app `android-v0.36.3` (31 Dec, f6bccf6, version code 48): K3 a copy with a friend, K15 the emergency sheet, X7 each person's own card, K16 card links, Plenty Core 0.35.2. Declan's server is his own: never touched. Earlier releases, runs and decisions: `docs/HISTORY.md`.
- **Next: 0.36.4** (branch `connect-0364`, version code 49): the phone app drawn as the approved Connect pages (31–42), in rounds. Progress: the inbox's `4-Apps/Plenty-Connect/20261231 Plenty Connect 0.36.4 progress 1.0.0.md`.
  - **Round 1:** Home's health card for admins (the problem first with its fix as the main button, then Last backup, Test restore, Disk and Version; tapping it opens Server health); Waiting for you with See all; This phone as "6 apps joined · Synced just now"; the Server health page (`admin/health.rs`: Running, Version, Disk, Disk health, Last backup, Test restore, Away address, Instant sync, Update at the foot only when newer); the household's Storage clean-up. Server: health's `lastBackup.things`, `diskCheck`, `testRestore`, `away`; hello's `limits.brake`. App: a bounded emulator shutdown (`app/tests/emulator-stop.sh`).
  - **Round 2:** the away address's certificate (`awaycert.rs`: TLS to the away address once a day, notAfter read, "Certificate renews in N days", from 14 days in Waiting for you); the Server tab as drawn (Server health, Backups, Devices, Away from home, Storage clean-up; Activity log, Download data, Emergency sheet and the rest); Devices off the People tab, "N people · N devices", invite links waiting; Room on the server on a person's page; Undo on the merge message; Server health and the activity log pictured in `screens-detail.sh`.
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
