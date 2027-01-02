# Plenty Connect: status

## Version
- **Released:** server `v0.36.7` and app `android-v0.36.7` (tagged 2 Jan on 0cb5975, version code 52): the welcome pack from People and for someone already here, Set-up again, Getting your things, one unit for disk sizes, on Plenty Core 0.35.4. 0.36.4 was tagged but never built. Declan's server is his own: never touched. Earlier releases, runs and decisions: `docs/HISTORY.md`.
- **Next: 0.36.8** (branch `connect-0368`, version code 53):
  - **A removed person's links end with them** (feature `invite-links-removed`, `invites::person_gone`): removing someone, or them leaving the server, ends every waiting invite and welcome-pack link for them (`endedWhy: "removed"`); no new link or pack can be made for them, and a link's code for someone removed is refused at the join. The web page's own QR code still brings them back from the recycle bin. `test/connect-more.test.mjs`.
  - **Remove this phone only** (Settings › Plenty Connect, just above Leave): every Plenty app on this phone leaves (`/api/v1/leave` with `all`), and the person stays with their other phones, data, role, passphrase and codes. Leave now says under it that it's every phone. A black-box test checks the admin, passphrase and an earlier code are kept.
  - **What's new shows 4 of a release's items** after an update: Core's `whats_new::MOST_AFTER` (4), by design; the rest are on the full list. Not Connect's data.
  - **Join once in debug builds:** every debug build's manifest (`app/android/app/src/debug/AndroidManifest.xml`, as Core's sample) removes the `FAMILY` and `SHARE_PAIR` permission declarations, so it installs beside the family-key apps. `PlentyJoinOnce` and the family door still need `FAMILY`, which then nobody holds, so Android refuses every join once between debug builds ("Permission Denial … requires org.plentysoftware.permission.FAMILY"), even though the Connect, Talk, Phone and Contacts debug builds on the 6a all share one key (BDEAABC0…1B39). In release builds every app declares `FAMILY` at signature level and the family key holds it, so join once works. **Test it with release builds** (Connect and the app, both from F-Droid or the release APKs); a Talk debug build won't help.
  - Then A15's join step on the 6a with Remove this phone only (the test server's 0.36.5 already has `leave` with `all`).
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
