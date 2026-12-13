# Plenty Connect 0.30.0: the redesign's definition of done

From the design handovers of 13 December 2026 (`Handovers/20261213 Plenty Connect app design handover 1.0.1.md` §12 and `… web page design handover 1.1.0.md` §14, in the inbox), with the new sync rule. Each line is ticked when it's built and has been looked at: the app on the test phone (Pixel 9a) and the takeover test, the web page in headless Chromium at 1280 px and 390 px.

## The phone app (`app/`, Rust on Plenty Core)

**Screens**
- [x] First open (one screen: scan to join, Your data, privacy; skipped when the phone is already joined)
- [x] Join (scan, paste, the check, name) and the joined message, Join all my apps
- [x] Home (Everything's in step, the three numbers, Needs you, This phone)
- [x] Apps (each app's own icon, the web page's icons for apps not on the phone; Search apps; the tab's words behind ⓘ; On then Off)
- [x] An app's page (on, off, not installed, not joined): icon, Keeps …, Sync now and Resync side by side, This phone, Phones using it, Shared with the household and New <thing>, its server pages, Your data, Turn off under ⋮
- [x] Each app's own server pages (household calendars, calendar links, public links; Notes; To Do; Talk's family contacts; Music; Plants; Warranty; Maps; parcels; Restock and its phones)
- [x] People (initials, Admin · N devices, Search people, Devices, the round + for Add a person)
- [x] A person (Devices, Add a device, Access; Rename and Remove under ⋮), Devices, a device, Add a device (code), Add a person
- [x] Server (Household: Home Assistant, Recently deleted, Backups, Download data; Server: Server settings, Sign in on a computer; the footer)
- [x] Home Assistant, Recently deleted, Backups, Download data, Server settings (the 0.22.0 pages, in Rust)
- [x] Sign in on a computer (scan) and its question; two-step "Is this you signing in?" with big number buttons and It's not me
- [x] The joined screen for people who aren't admins
- [x] Settings in the family order (Plenty Core), Settings › Plenty Connect (Join all my apps, Scan, Paste, Leave <household>; no Sync in the background)

**Features**
- [x] Join by QR or link; the key check; up to 40 apps from one join; Restock through its door
- [x] Admins only for the tabs; everyone else gets the joined screen
- [x] Sync now and Resync through each app's door
- [x] Turn apps on and off; apps asking to be turned on (Needs you)
- [x] People: add, rename, admin, passphrase, share calendar links, remove
- [x] Devices: rename, remove
- [x] Household calendars, notes, lists and family contacts: make, share, public links
- [x] Calendar links; Music; Plants; Warranty; map regions; parcel limits; Restock phones
- [x] Home Assistant; Recently deleted; Backups; Download data; server settings
- [x] Sign in to the web page from the phone; two-step's yes
- [x] Private things never shown; downloads the only way to see them
- [x] Colours (navy #0F1F3A, Plenty green #0B6E4F, #11A778 for green text on dark; old default colours moved, chosen ones kept)
- [x] The release-signed household check (14 Dec, test phone): the signed 0.30.0 APK from CI installed over the released 0.22.0, stayed joined, read every released Kotlin app through its door, and Join all my apps joined the released To Do, which synced; admin Home against a household folder written at 0.22.0

**Permissions:** internet; camera (asked when scanning). **Notifications:** none (two-step asks only while the app is open).

## The web page (`public/`)

**Before sign-in**
- [x] Set up: step 1 Your household, step 2 Which apps should sync? (a switch on each app; the new rule's words)
- [x] Sign in (the phone's code first, then name and passphrase, Forgot your passphrase?)
- [x] Two-step waiting (the big number, a pulsing dot, Can't say yes on your phone?)
- [x] Forgot your passphrase (recovery code); restore in progress (unchanged)

**Frame**
- [x] The rail (Home, Apps, People, Server; the cog; the lock)
- [x] The second column for Apps (On · N of 19, then Off, Asking), People (Everyone, each person), Server (its four pages)
- [x] Phone width: navy top bar and bottom bar; the column as its own list page
- [x] Old addresses still land (`#more` → Apps, `#phones` → People and the rest of `MOVED`)

**Pages**
- [x] Home (numbers, Make something new, Needs you, Recently synced)
- [x] The Apps page; an app that's off and turning it on
- [x] Each app's page as tabs: Shared, Calendar links, Public links, Connections and requests, Identification, Defaults, Regions, Sending files, Phones, Download; New <thing> and ⋮ (Put back deleted things, Turn off)
- [x] Private-only apps (Budget, Wallet, Price Tracker, Weather, Mail …): the private note, Phones and Download
- [x] Restock in the pattern (its own tabs as chips, Turn off under ⋮; nothing of Restock's removed)
- [x] People: Everyone; a person (Devices, Access); a device (opens to its apps, Rename, Remove)
- [x] Home Assistant (linked: tabs What apps can use, To-do lists, Calendars, Connection; Unlink under ⋮; not linked: the form)
- [x] Download data (Whose data; each kind with its app's icon)
- [x] Recently deleted (chips; shared things named with days left; private things counted, Put back all)
- [x] Backups (Back up now; the keys.json note; server backups; phone backups by phone)
- [x] Settings (header and search; Server, Make it yours, Accessibility, Privacy and security, Help and About)

**Dialogs**
- [x] Add a person, Add a device, Rename, Set a passphrase, Remove a person, Remove a device
- [x] New calendar, note, list, family contact (swatches, Who can see it, Public link with Read only / Read and write)
- [x] An event, Add a calendar link, Turn off an app, Put back, Unlink Home Assistant, Stop a public link, Put back a server backup

**Outside**
- [x] A public calendar (Month and Agenda), a public list (read only, read and write), a stopped link

**Rules**
- [x] Private things never named or shown; counted only
- [x] Shared and public things shown
- [x] Apps column: On first, then Off. First setup: the new rule (unticked apps switch on at their first sync) replaces "all off"
- [x] Create buttons with sharing and public links for Calendar, Notes, To Do and family contacts
- [x] Admins only; two-step; sign in from away; QR sign-in
- [x] Dates in Australian form whatever the browser's language (`au()` in app.js and link.js)
- [x] Colours, type and contrast (`test/webpage.test.mjs` checks true black, dark and light); real buttons and links; works at phone width
- [x] No outside requests; Inter hosted in `public/fonts/` with its licence; CSP unchanged
- [x] Pages at the largest text size in all three themes, and at phone width (headless Chromium, read on 14 December)

## Server changes the redesign needed

- The new sync rule (`apps-first-sync`): an undecided app is switched on by its first sync; an app an admin turned off stays off with plain words. Both servers, `test/v030.test.mjs`.
- A public link's answer carries `house`, the household's name (the link page says "A calendar shared by The Testers"). Both servers, `test/v030.test.mjs`.
