# Plenty Connect: status

## Version
- **Released:** server `v0.36.5` and app `android-v0.36.5` (1 Jan, 972c77f, version code 50): the phone app drawn as the approved Connect pages (31–42), Ring one of my phones and the I'm OK check (in the person's own zone), Recently deleted several at once, the member pack's welcome, and the 6a's fixes. 0.36.4 was tagged but never built (its tags sit on a `[skip ci]` commit); its changes shipped as 0.36.5. Declan's server is his own: never touched. Earlier releases, runs and decisions: `docs/HISTORY.md`.
- **Next: 0.36.6** (branch `connect-0366`, version code 51), in one big batch:
  - **The I'm OK check asked on this phone** (`admin/okask.rs`): 2 hours before the check-by time a notice asks, 1 hour before a reminder, at the check-by time the server tells the people picked (9:00, 10:00, 11:00 with the new 11:00 default; the same timing as Talk). Core's reminders (`PlentyReminder`, `SCHEDULE_EXACT_ALARM`), no buttons: a tap opens Core's full-screen `ImOkScreen` (screen 9), so it's answered only unlocked. A phone whose Talk says `?can=ok-check` is asked by Talk only (`canOk` on your phones, feature `ok-check-talk`, `test/messages.test.mjs`); `canOk` and `canRing` last 2 days from that Talk's last GET that said them.
  - **The switching guide (X14) on Core 0.35.3's `GuideScreen` and `GuideStepScreen`** (screens 10 and 11; `admin/rest/more.rs`), Connect's own words, web addresses on the line, never the bold title; each step opens or gets its app and its web page. On Plenty Core 0.35.3 (pinned). StrictMode in phone-checks: the first Connect process 10 → 7 (both 27 → 24); library lookups 21 → 3 with Core's PlentyStart; what's left is Android's own NativeActivity start. Then A14 and A23 with Core 0.35.4. A15's phone check waits for the test server's 0.36.3.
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
