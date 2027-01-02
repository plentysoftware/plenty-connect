# Plenty Connect: status

## Version
- **Released:** server `v0.36.6` and app `android-v0.36.6` (2 Jan, 47fc0fd, version code 51): the I'm OK check asked on this phone (2 hours and 1 hour before the check-by time, 11:00 by default), Talk's `canRing` and `canOk` lasting 2 days, and the switching guide on Core 0.35.3's guide pages. 0.36.4 was tagged but never built; its changes shipped as 0.36.5. Declan's server is his own: never touched. Earlier releases, runs and decisions: `docs/HISTORY.md`.
- **Next: 0.36.7** (branch `connect-0367`, version code 52):
  - **The member pack reachable (A15's phone check found it unreachable):** People's Add a person opens the pack when the server has `member-pack` (the old name-only form otherwise), and each person's ⋮ has Make a welcome pack (`member-pack-person`: `POST /api/v1/web/member-pack` with `person`, their name and role kept; `test/connect-more.test.mjs`).
  - **Nothing from before the redesign unreachable:** the old settings-style People page (`admin.rs` `people()`) is opened by nothing since 0.36.5. What only it linked is now under the people on the People tab: Invite links (always), Guests, the recycle bin of removed people, and Undo after a merge. Every other old page is linked from a tab, Settings or an app's page.
  - **One unit for sizes:** `admin::size` is Core's (powers of 1,000), the same as the Server tab's meter; Home said 8.4 TB for the disk the meter called 9.2 TB.
  - **Apps found by release or debug package** (`apps::installed_package`): the switching guide's and the welcome's Open/Join/Get see a debug build's apps, so the walks and phone checks show the true state.
  - app.yml's StrictMode line no longer names a Core version.
  - **On Core 0.35.4 (e979440):** A14 Settings › Set-up, rerun (`admin/setup.rs`, screen 12, Core's `SetupRerunScreen` and `setup_steps`; the overview's new `made` marks what came since); A23 Getting your things after Join all my apps (`getting.rs`, screen 13, each app's door `state` every 2 s, Core's `join_progress`, `joining` and `ProgressCard`); People's + as one Add menu (§4.5). Back on the People or Apps tab a set-up choice opened comes back to its step (the walks on f3c4793). The screens walk now runs in shards as Core's app-screens.yml (2 per screen, 3 for bigger text), joined by `screens (report)` with Core's `screens-merge.py` (large-text ran 102 of its 100 minutes on f3c4793). Then A15's phone check on the 6a.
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
