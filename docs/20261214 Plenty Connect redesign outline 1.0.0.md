20261214 · Plenty Connect redesign outline · 1.0.0

# Plenty Connect redesign: outline (phone app and web page, with the new sync rule)

**For:** Declan's records. Under the standing go (13 December 2026) this is written down and then built without waiting. **From:** the Plenty Connect the build session session, 14 December 2026. **Built from:** `Handovers/20261213 Plenty Connect app design handover 1.0.1.md`, `Handovers/20261213 Plenty Connect web page design handover 1.1.0.md`, the 38 pictures in `Designs/`, the new sync rule and the five answers of 13 December.

## 1. Where it starts from

- The Rust server is built (all 295 black-box tests, the 1,298-call comparison, the image), and the Rust phone app now has every 0.22.0 screen (branch `rust-app`, takeover tested on the test phone: still joined, same device). Both still look like 0.22.0, as the rewrite rules ask.
- The redesign goes on top of that, on the same branches, before the release.

## 2. What changes, and what was settled

**One release.** Your decision (13 December) replaces the handovers' "the redesign is the release after": one beta, **0.30.0**, carries the Rust server, the Rust app and the redesign. Node stays available as the `:node` image tag to go back to.

**Settled without asking (written to STATUS, for you to look at later):**
1. **The new sync rule** (your words): anyone's phone switches an app on the first time it syncs it; the admin can turn it off. Apps left unticked at first setup count as **undecided**, so their first sync switches them on; Restock follows the same rule; an app the admin has turned **off** stays off and the phone is told: "Can't sync <App>. Your admin has turned it off on this server. Ask them to turn it on. Nothing on this phone is lost." No new switch for it; per-person refusals get the same kind of words.
   - **Clash with the web page handover:** its first setup says the apps are "all off to start with". With the rule, step 2's words change to: "Tick the apps your household uses. Any you leave unticked switch on by themselves the first time a phone syncs them; you can turn any app off under Apps."
   - **On the server:** an app has three states (on, off, undecided). Undecided becomes on at its first sync from any phone (the sync goes through), and that is logged in the audit log. Old apps see nothing new: they sync, and it works. `hello.features` gains `apps-first-sync` so the app and web page can say "switched on by Emily's phone".
2. **Two-step keeps asking only while the app is open** (the app handover's open question §16): no notification permission, no new Notifications row. It can be added later if you want it.
3. **Non-admins lose the "Mine" pages**, as the approved design shows; the server keeps `/api/v1/mine/*` for older apps.
4. **Colours:** anyone on today's default colours moves to navy #0F1F3A and Plenty green #0B6E4F at the update; anyone who chose their own keeps them.
5. **Settings › Plenty Connect** loses "Sync in the background" (Connect keeps nothing of its own; each app keeps its own interval, as today).

## 3. Plenty Core first (the handovers' §13, each with tests, on Plenty Core's `connect-app` branch)

1. An **accent shade on dark**, worked out to pass 4.5:1, for accent text and icons (Connect: #0B6E4F → #11A778).
2. A **numbers row** (two to four tappable number cards).
3. A **"Needs you" card** (rows with an icon, words and one button; hidden when empty).
4. **Rows with an app's own icon** (already added for Home: `Row icon-own-colours`).
5. A **one-screen state without the bottom bar** (the joined screen for non-admins).
6. The **two-step dialog** (large number buttons and a red text action).
7. Plenty Core's **one-screen first open** with an app's own main action ("Join your household").
8. Make it yours and About as the look changes 1.2.0 say (Theme, App colour, Accent, Same colours in every Plenty app; About without Fossify, Privacy last).

## 4. The phone app (app handover §5 to §9)

In the handover's order: colours and the takeover of default colours; first open (one screen) and Join (header card, Server card, You card); the **joined screen** for people who aren't admins, and the admin check at each sync; **Home** (Everything's in step, the three numbers, Needs you, This phone); **Apps** (each app's icon, search, On then Off); **an app's page** (head with ⋮, Sync now and Resync side by side, This phone, Shared with the household, its server pages, Your data); **People** (initials, the round +), **a person** (⋮, Devices, Access); **Server** (Household, Server, footer); **Settings** in the family order with Settings › Plenty Connect as §9.2; the **two-step dialog**; a words pass. The Rust code from the rewrite stays; this changes its screens and words.

## 5. The web page (web page handover §5 to §11)

`public/` stays HTML, CSS and JavaScript, served by the Rust server: the look (tokens, **Inter** hosted in `public/fonts/`, one icon set), the **frame** (the navy rail with Home, Apps, People, Server and the cog; the second column; page head with one main button and ⋮; tabs as chips; a bottom bar below 760 px), then before sign-in (sign in, two-step waiting, first setup in two steps with the new words), Home, the Apps page and turning on, every app's page in the one pattern (Restock's tabs kept, in the new look), People, Home Assistant, Download data, Recently deleted (shared named, private counted), Backups, Settings, the dialogs (New calendar and its siblings with sharing and a public link), the public link pages, and Australian dates everywhere. Old addresses keep landing on the right page. No new server routes except the sync rule's.

## 6. Order and rough time

| Step | What | Rough time |
|---|---|---|
| 1 | The sync rule in the Rust server (and Node, while both exist), black-box tests for it | half a day |
| 2 | Plenty Core items §3, with tests | 1 day |
| 3 | The phone app's screens §4 | 2 to 3 days |
| 4 | The web page §5 | 3 to 4 days |
| 5 | Checks §7, both inventories ticked in `docs/REDESIGN.md` | 1 day |
| 6 | Release 0.30.0 beta: main, GitHub releases (server image, app APKs), F-Droid, plentysoftware.org, every page and README; then your switch steps | 1 day |

## 7. Checks before release

- Black-box suite (295 and the new sync-rule tests), the Node and Rust comparison, the switch test, the image check.
- The app: unit tests (admin check, Needs you, app list order, built words), the screens check (all six variants, as an admin and as a non-admin), the takeover test (0.22.0 to 0.30.0: still joined, same role, colours moved or kept), the household check with release builds.
- The web page: every page and dialog at 1280 px and 390 px in three themes and the largest text, no console errors, the privacy check (no private names anywhere), keyboard and contrast, dates in US English still Australian.

## 8. What you'll get at the end

The release, the switch steps for your server (a copy of the data folder first, the `:node` image kept to switch back), and the wrap-up: what changed, what to click-test first on your Pixel 9a.
