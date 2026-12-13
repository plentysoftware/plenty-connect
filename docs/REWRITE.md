# Plenty Connect phone app in Rust: the inventory (the definition of done)

The outline's Part B, step 1 (`docs/20261213 Plenty Connect Rust outline 1.1.0.md`; Plenty Core guide §17, "a rewrite is not
a feature release"). Everything today's Kotlin app (0.22.0, version code 30) does, as read from its code on 13 December
2026, with file and line for each thing so it can be checked. The Rust app is done when it does all of this, looks as today's
does with Plenty Core's look (`20261214 For the Plenty Connect chat - Plenty Core look changes 1.2.0`), and nothing else.

- **The picture of done:** the screen check on `ci-results`: `screens/` (`report.md`, `shots/`) and its five variants
  (`screens-dim-dark`, `screens-large-text`, `screens-sideways`, `screens-small-phone`, `screens-tablet`), and the joined
  household check (`household/`, `household-release`). The Rust app's screens are compared with these side by side.
- **Not in scope:** the redesign (`Handovers/20261213 Plenty Connect app design handover 1.0.1.md` in the inbox) comes in the
  release after this one, with its own outline. Nothing from it goes in here.
- **Same identity:** `org.plentysoftware.connect` (debug `.debug`), the same signing key, name and icon, a higher version
  code, and an `activity-alias` for every activity and shortcut named in §1 and §7, so a joined phone stays joined.
- **The family door** (§6) must keep working both ways: the Rust app with Kotlin apps on the same phone, and today's Kotlin
  app with Rust apps.

§9 lists what looked inconsistent or unfinished in today's app. Those are noted, not fixed here: fixing them would be a change.

---

## The inventory


**Source note.** The `android/plenty-apps` submodule folder is empty in this checkout. The repo pins it at commit `9ccc65f`. The shared code was read at that commit, from a separate clone of `plenty-apps`.

**How to read the references:**
- `K/X.kt:n` is `android/app/src/main/kotlin/org/plentysoftware/connect/app/X.kt`
- `S:n` is `android/app/src/main/res/values/strings.xml`
- `M:n` is `android/app/src/main/AndroidManifest.xml`
- `PA/...` is plenty-apps `commons/src/main/kotlin/org/plentysoftware/...` at `9ccc65f`
- `PAS/<file>:n` is plenty-apps `commons/src/main/res/values/<file>`
- `PAM:n` is plenty-apps `commons/src/main/AndroidManifest.xml`

**What the resources hold:**
- There are no layouts, menus or `xml/` files in the app. Every screen is built in code.
- The app's own resources are only these:
  - `strings.xml` (717 lines)
  - `styles.xml`: `AppTheme` comes from the shared `AppTheme.Base`
  - `plenty_app_colours.xml`: navy `#13233F` and green `#2FBF71`
  - 20 vector icons named `cn_ic_*`
  - the launcher icon (adaptive, with a monochrome layer)

**What the screens are built from.** Most screens are shared "Plenty settings" pages (`PlentySettingsScreen`). Each page has:
- a search bar at the top, "Search settings", which searches every page reachable from that screen's main page
- a header card with the page name, its icon and a description
- cards of rows

The row types are:
- **Page:** opens a new copy of the screen on that page, with a chevron. Back returns.
- **Action:** a tap does something. It can show a value on the right, an ⓘ with more words, and red "danger" styling.
- **Toggle:** a switch.
- **Choice:** a picker that shows the current value.
- **Colour**
- **Note:** plain text.

Confirmations are either a Plenty dialog (title, text, Yes, Cancel) or a "choose" sheet with large option buttons that each have a second line (`PlentyDialogs.choose`). Forms (`K/Form.kt`) are dialogs with:
- a label above each box, an example as placeholder text, and help under the box
- red error text inside the dialog
- "Checking with the server…" while sending (S:298)
- "Fill in %1$s." (S:296) and "%1$s needs at least %2$d characters." (S:297)
- a Cancel button

---

## 1. Screens and tabs

### 1.1 MainActivity, the launcher screen (`K/MainActivity.kt`)

**Shell (all states):**
- Label "Connect" (`app_home_name`, S:5; M:26). The launcher label is "Plenty Connect" (S:4).
- `singleTask`.
- Top bar (`PlentyTopBar`), a scrolling list of cards, and a bottom tab bar (`PlentyBottomBar`) (`K/MainActivity.kt:77-102`).
- The first time it opens, the shared welcome runs before anything else (`:101`; see §4.1).

**Not joined** (`:167-176`), for everyone:
- Top bar: title "Plenty Connect" (S:3), no subtitle, and a cog action "Settings" (S:8) that opens ConnectSettingsActivity. No tabs.
- One card:
  - title "Join your household server" (S:10)
  - body "Plenty Connect keeps your Plenty apps in sync with your own server at home, and lets admins run it from here. Open the server's web page, select Add a device, and scan the code." (S:11)
  - filled button "Scan the server's QR code" (S:12), which opens the shared scanner in join mode
  - small text "No server yet? It runs on your own computer or NAS with Docker. See apps.plentysoftware.org/connect." (S:13). This is plain text, not a link.

**Joined** (`:178-199`):
- Four tabs: Home, Apps, People, Server (S:648-651), with icons `plenty_ic_home`, `cn_ic_apps`, `cn_ic_people`, `cn_ic_server`.
- The open tab survives rotation (`KEY_TAB`).
- Top subtitle:
  - admins: "%1$s · you're %2$s, an admin" (S:652)
  - everyone else: "%1$s · you're %2$s" (S:653)
  - The values are the household name (falling back to "Plenty Connect") and your name (`:188-190`).
- Actions: "Refresh" (S:9, sync icon) on Home only, then the "Settings" cog (`:191-192`).
- Every time the screen comes back to the front it calls hello and asks each Plenty app on the phone for its status through its door (`:109-146`).

**Home tab** (`drawHome`, `:203-251`), for everyone. Title "Plenty Connect".

Server card:
- **Title:**
  - "Can't reach the server" (S:655), or
  - "Checking the server…" (S:17), or
  - "Connected" (S:654)
- **Line:**
  - Problem: "Can't reach the server: %1$s" (S:27).
  - OK: "Connected · Plenty Connect %1$s" (S:18), plus " · N person/people" (S:23-26), plus "  ·  Encrypted link" (S:28) when encrypted.
- **Address lines:** "Local (at home): %1$s" (S:320) and "Public (away from home): %1$s" (S:321), each only if set (`:207-224`).

Label "APPS ON THIS PHONE" (S:656). Labels are shown in capitals with wide letter spacing (`:333-339`).

Apps card. One row per Plenty app installed on the phone, with Restock included only if its signing key is the pinned one (`:451-464`):
- Each row shows the app's own icon, its name, and one of these status lines:
  - "Synced %1$s" (S:657)
  - "Already joined" (S:38)
  - "Not joined yet" (S:35)
  - "Joining…" (S:36)
  - "Joined" (S:37)
  - "Didn't join: %1$s" (S:39), in hard-coded red
  - "Update this app to join it from here" (S:40)
- Tapping a row opens that app's page (AppPageActivity) (`:235-243`).
- If none are installed: "No other Plenty apps on this phone yet. Install them from F-Droid or GitHub, then come back." (S:34).
- Button (only if some apps aren't joined, or a join just ran): "Join all my apps" (S:33), or "Join %1$s" (S:658) when exactly one is waiting (`:245-249`). See §2.1.

**Apps tab** (`drawApps`, `:253-271`), for everyone. Title "Apps".
- Intro text: "An app syncs only while it's on. Tap one to see what it keeps, its phones and its settings." (S:659).
- Label "ON · %1$d OF %2$d" (S:660), then a card of the apps that are on.
- Label "MORE APPS" (S:611), then the apps that are off.
- **Admins:** the list comes from `GET /api/v1/web/apps`, loaded each time you switch to a tab other than Home. Each row shows the app's name and what it keeps (server text with a capital first letter).
- **Everyone else:** a built-in list of 19 names (`K/AppPageActivity.kt:240-245`), on or off from hello's `apps`. The second line reads "On" or "Off" (S:661-662).
- Each row shows the app's own icon if installed, otherwise a tinted `cn_ic_apps` tile (`:396-415`). Tapping opens AppPageActivity.

**People tab** (`drawPeople`, `:273-294`), for everyone. Title "People".
- Label "N PERSON/PEOPLE" (S:23-26).
- A card listing everyone from hello:
  - you are shown as "%1$s (you)" (S:304)
  - second line "Admin" (S:73) or "On the server" (S:663)
  - Rows are tappable (chevron) only for admins, and open AdminActivity's person page.
- **Admins** get a second card:
  - "Devices" (S:87), which opens AdminActivity's Devices page
  - "Add or remove people" (S:664), which opens AdminActivity's People page
- **Everyone else** gets the text "Only an admin can add, change or remove people." (S:665).

**Server tab** (`drawServer`, `:296-326`). Title "Server".

Admins:
- Label "SERVER". The card:
  - "Home Assistant" (S:101), second line "Linked" or "Not linked" (S:666-667), opens HA page
  - "Download data" (S:157), opens AdminActivity Download page
  - "Recently deleted" (S:237), opens AdminActivity Deleted page
  - "Backups" (S:121), opens AdminActivity Backups page
  - "Settings" (S:668), opens AdminActivity "Server settings" page
- Label "SIGN IN TO THE WEB PAGE" (S:44). Row "Scan a sign-in code" (S:46), second line "Scan the code on the web page" (S:670). It opens the scanner in sign-in mode (§4.4).

Not admins:
- Label "YOURS" (S:671). The card:
  - "Home Assistant" with Linked or Not linked. Not tappable.
  - "Download data", second line "Your own things" (S:672), opens MineActivity Download
  - "Recently deleted", second line "What you deleted" (S:673), opens MineActivity Deleted
- Text "An admin looks after the server. You can see what's yours here." (S:674).

Both: footer "Encrypted connection and storage" (S:675) when the link is encrypted, otherwise "Encrypted storage" (S:676).

### 1.2 AppPageActivity: one app's page (`K/AppPageActivity.kt`)

- Not exported; its parent is MainActivity (M:42-45).
- Opened from a Home row (by package) or an Apps row (by server key) (`:253-258`).
- Built as a shared settings page:
  - title: the app's name
  - icon: `cn_ic_apps`
  - description: what it keeps, falling back to "What this app keeps on the server, and how it's doing." (S:688) (`:173`)
- It reloads every time it comes to the front: the door status, then hello, then `GET /api/v1/web/apps` for admins (`:69-92`).

**If the app is installed on this phone** (`:103-136`):

First section (rows are values only, not tappable):
- "On this phone" (S:689), showing one of:
  - "Loading…" (S:64)
  - "Update this app to see how it's doing" (S:690)
  - "Joined as %1$s, on %2$s" (S:691)
  - "Not joined yet" (S:35)
- "Last synced" (S:692): a relative time or "Never" (S:98). Only when joined.
- Note "Last time: %1$s" (S:693), the app's last problem. Only when joined and there was one.
- "Keeps" (S:694), what it syncs.
- "For the household" (S:695): "On" or "Off".
- Note when off: "An admin has turned this app off on the server. What it's waiting to send stays on the phone until it's on again." (S:696).

Second section (actions):
- "Sync now" (S:697). Shows "Syncing…" (S:698) while busy. Only if joined and the app's door supports sync.
- "Resync" (S:700), with ⓘ (S:702) and a confirmation. Only if joined and supported.
- "Join %1$s" (S:704). Only if not joined, the status has been asked, and the app is on for the household.
- "Open %1$s" (S:705). Launches the app.

**If it isn't installed** (reached from the Apps tab):
- "Keeps" (if known)
- "For the household"
- Note "%1$s isn't on this phone." (S:706) (`:137-143`)

**Admins (once the server list has loaded)** (`:146-167`):
- Section "FOR THE HOUSEHOLD" (S:709): toggle "On for the household" (S:707), ⓘ S:708. Its summary is "%1$s tried to sync it" (S:613) when the server says someone wanted it.
- Section "ITS PHONES" (S:710): one row per device, "name · person · synced ago". Empty: "No phones use it yet." (S:711).
- Section "ITS SETTINGS ON THE SERVER" (S:712): links into AdminActivity pages (`AdminActivity.pagesFor`, `K/AdminActivity.kt:1749-1761`):

| App key | Links shown |
|---|---|
| calendar | Calendars, Calendar links |
| notes | Notes |
| todo | To-do lists |
| talk | Family contacts |
| music | Music |
| plants | Plants |
| warranty | Warranties |
| maps | Maps |
| files, gallery | Sending files |
| restock | Restock |

**Installed and joined:** a final red action "Leave Plenty Connect for %1$s only" (S:713) (`:170-172`).

### 1.3 MineActivity: your own things, for people who aren't admins (`K/MineActivity.kt`)

Opened from the Server tab (not admin) (`K/MainActivity.kt:318-319`).

**Recently deleted** (the DELETED page, which is also MAIN) (`:332-354`):
- Title "Recently deleted", description "What you deleted in the last 30 days. Tap one to put it back." (S:677).
- Loads `GET /api/v1/mine/deleted` on every resume. While waiting: "Loading…". On failure: "That didn't work: %1$s" (S:65).
- Note "Only your own things show here. After 30 days they're gone for good." (S:678).
- One row per item:
  - the name, or "Private" (S:618) if hidden
  - value "kind · N day(s) left" (S:679-682)
  - Tapping it confirms, then restores (§2.3).
- Empty: "Nothing deleted in the last 30 days." (S:240).

**Download data** (the DOWNLOAD page) (`:356-362`):
- Description "A copy of everything that's yours on the server, to keep or take to another app." (S:683).
- One action, "Everything of yours" (S:684), with ⓘ "One .zip with a file for each kind of thing (contacts, calendars, notes…). Only yours: nothing of the household's or anyone else's." (S:685).

### 1.4 AdminActivity: running the server, for admins (`K/AdminActivity.kt`, 1,763 lines)

- Not exported; parent MainActivity (M:36-39).
- Every page is a shared settings page.
- Every time a page comes back to the front, all cached server answers are thrown away and fetched again (`:69-75`).
- Waiting shows "Loading…". A failed load shows "That didn't work: %1$s" (`:141-142`).
- If a failed change isn't in a form, it's shown in a dialog titled "Run the server" (S:62) (`:100-110`).

**Pages in the code, and where each is reached from:**

| Page (id) | Title / description | Reached from |
|---|---|---|
| MAIN `main()` `:188-239` | household name or "Run the server" / S:63 | **Not linked from any screen.** Only reachable through the settings search bar (see §9). |
| SERVER_SETTINGS `:245-257` | "Settings" / "The server's addresses, updates, and privacy and security." (S:668-669) | Server tab |
| PEOPLE `:312-341` | "People" / S:69 | People tab, "Add or remove people" |
| PERSON:id `:343-387` | the person's name / S:71 | People tab row (admins); People page |
| BIN `:525-539` | "Recycle bin" / S:174 | People page |
| BIN_PERSON:id `:541-575` | name / S:175 | Recycle bin |
| PHONES `:578-590` | "Devices" / S:88 | People tab, "Devices" |
| PHONE:id `:592-618` | device name / S:89 | Devices; person page |
| HA `:645-710` | "Home Assistant" / S:102 | Server tab |
| MUSIC `:767-893` | "Music" / S:372 | App page (music) |
| PLANTS `:975-1023` | "Plants" / S:424 | App page (plants) |
| WARRANTIES `:1026-1073` | "Warranties" / S:454 | App page (warranty) |
| PARCELS `:420-438` | "Sending files" / S:561 | App page (files, gallery) |
| SESSIONS `:441-456` | "Where the web page is signed in" / S:570 | Server settings |
| FEED:id `:462-508` | "Share link for %1$s" / S:582 | Household calendar item (servers older than 0.21) |
| PUBLIC:coll:id `:1218-1258` | "Public link" / S:621 | Household calendar, list or note (0.21+) |
| LINKS `:1443-1466` | "Calendar links" / S:118 | App page (calendar) |
| LINK:id `:1473-1514` | the link's name / S:118 | Calendar links |
| BACKUPS `:1517-1547` | "Backups" / S:122 | Server tab |
| DELETED `:1166-1186` | "Recently deleted" / S:238 | Server tab |
| APPS `:1192-1215` | "Apps that sync" / S:609 | **Only from MAIN** (so effectively search only) |
| RESTOCK `:1274-1294` | "Restock" / S:629 | App page (restock) |
| RESTOCK_PHONE:id `:1296-1321` | phone name / "Restock" | Restock |
| HOUSE:coll `:1323-1351` | Calendars, Notes, To-do lists or Family contacts / S:217 | App page |
| ITEM:coll:id `:1353-1410` | the item's name / collection name | House page |
| MAPS `:1552-1579` | "Maps" / S:131 | App page (maps) |
| ADDRESSES `:1582-1602` | "Server address" / S:150 | Server settings (and the "Set the server address" button in Add a device) |
| DOWNLOAD and DOWNLOAD:id `:1647-1668` | "Download data" / S:158 | Server tab; person page; recycle-bin person |

**What each page shows, top to bottom** (the rows' actions and server calls are in §2.4):

**MAIN** (unreachable in practice):
- PEOPLE AND DEVICES: People (count), Devices (count), Add a device
- APPS: Apps that sync ("N on"), Restock
- THE HOUSEHOLD'S THINGS: Calendars, Calendar links, Notes, To-do lists, Family contacts. Each shows only if its app is on.
- FOR THE PLENTY APPS: Home Assistant, Music, Plants, Warranties, Maps, Sending files
- SERVER: Server address, Update server
- PRIVACY AND SECURITY
- YOUR DATA: Recently deleted, Backups, Download data

**SERVER_SETTINGS:**
- Section "SERVER" (S:137): "Server address" (S:136) page; "Update server" row (S:138).
- Section "PRIVACY AND SECURITY" (S:326), from `securitySection`, `:263-304`:
  - On a server older than 0.13: note "Update the server to Plenty Connect 0.13 for two-step sign-in." (S:263).
  - Otherwise, toggle "Two-step sign-in (recommended)" (S:257), ⓘ S:258.
  - When two-step is on, two more toggles:
    - "Away from home (https)" (S:259), ⓘ S:260
    - "At home (http)" (S:261), ⓘ S:262
  - Also when it's on, a note listing admins without the app (S:265-268).
  - Toggle "Sign in with a phone from away from home" (S:339), ⓘ S:340. Only if the server reports it.
  - Page "Where the web page is signed in" (S:569).
  - Action "Your passphrase" (S:204), ⓘ S:205.

**PEOPLE:**
- One row per person: "Name" or "Name (you)", summary "Admin · N device(s)".
- Then a card with:
  - "Add someone" (S:72), ⓘ "They get a QR code to join with their phone straight away. Their name is how they show up on everyone's phones." (S:328)
  - "Recycle bin" (S:173), summary = how many are in it

**PERSON** (all rows in one card, then extras, then devices):
- "Rename" (S:74), value = name
- Toggle "Admin" (S:76), ⓘ S:77. Hidden for yourself.
- "Passphrase for the web page" (S:79), ⓘ S:80, value "Set" or "Not set" (S:82-83). Only for admins who aren't you.
- "Add a device for %1$s" (S:84), ⓘ S:91
- "Download their data" (S:162)
- Extras (`:393-417`):
  - toggle "Share calendar links" (S:542), ⓘ S:543
  - one "Mail settings backup" (S:544) row per backup, with line "phone · made X · N account(s) · locked with their passphrase" (S:545-553)
  - a note per music server "%1$s: they're %2$s there" (S:539)
  - note "N file(s) or photo(s) waiting for them (size)" (S:554-557)
- Section "THEIR DEVICES" (S:85): one row per device, summary "apps · last synced". Empty: "No devices yet." (S:305).
- Red "Remove from the server" (S:163), ⓘ S:164. Hidden for yourself.

**BIN:**
- Rows per removed person, summary "Data deleted on %1$s" (S:179) or "Data kept" (S:178).
- Empty: "Nobody here." (S:176).
- Note S:177.

**BIN_PERSON:**
- Note: deleted-on date or "Data kept"
- "Download their data"
- "Bring back" (S:180), ⓘ S:181
- "Keep their data" (S:183) if deletion is scheduled, otherwise "Delete their data in 30 days" (S:184)
- Red "Delete now" (S:186)

**PHONES:**
- Every device, summary "person · apps". Empty: "No devices yet."
- Action "Add a device" (S:90), ⓘ S:91.

**PHONE:**
- "Last seen" (S:97), value only
- "Rename"
- Section "APPS" (S:99): notes "%1$s %2$s · synced %3$s" (S:211). Empty: "No Plenty apps on it." (S:306).
- Red "Remove from the server" (S:95). Hidden for the phone you're holding (`:597`, `:610`).

**HA, not connected:**
- Note S:362
- Action "Connect Home Assistant" (S:103)

**HA, connected:**
- Status note: "Connected to %1$s · last synced %2$s. Syncs every minute: due dates sync; reminders and repeats stay on each phone." (S:365), or "That didn't work: <error>"
- "Sync now" (S:106)
- Section "WHO GETS HOME ASSISTANT" (S:230):
  - toggle "Everyone in the household" (S:231), ⓘ S:232
  - when it's off: a toggle per person, plus "New people get access" (S:233), ⓘ S:368
- Section "TO-DO LISTS" (S:111):
  - toggle "Add new lists by themselves" (S:109), ⓘ S:110
  - a toggle per list (name, with the entity id as ⓘ)
  - Empty: "Home Assistant has no to-do lists." (S:367).
- Section "CALENDARS" (S:112):
  - toggle "Show Home Assistant calendars" (S:113), ⓘ S:114
  - when it's on, a toggle per calendar, ⓘ "entity · N event(s)"
  - note "Notes don't sync with Home Assistant: it has no notes." (S:115)
- Section "FOR APPS" (S:494):
  - note S:495, plus "N thing(s) ticked." (S:496-499) or "Nothing is ticked yet." (S:500)
  - tip note S:501
- Sections "SCENES", "LIGHTS", "SCRIPTS", "SWITCHES" (S:502-505), each a toggle per entity. Switches start with the warning note S:506. If there are none at all: S:507.
- Red "Disconnect" (S:107).

**MUSIC:**
- Section "REQUESTS (LIDARR)" (S:373):
  - Not connected: note S:374, action "Connect Lidarr" (S:375).
  - Connected:
    - note "Connected to Lidarr %1$s at %2$s" (S:379)
    - choices "Root folder" (S:380), "Quality profile" (S:381) and "Metadata profile" (S:382). The options come from Lidarr; the default is the first.
    - toggles "Admins approve requests first" (S:383), ⓘ S:384, and "Allow whole-artist requests" (S:385), ⓘ S:386
    - note S:387
    - red "Disconnect Lidarr" (S:388)
  - When connected, also a section "REQUESTS" (S:391):
    - waiting requests are tappable rows titled "%1$s · %2$s" with value "Waiting"
    - others are notes with "kind · who · when · state · message"
    - States: "Waiting", "Refused", "Sent to Lidarr", "Didn't work" (S:394-397)
    - Empty: "No requests yet." (S:392)
- Section "SPEAKERS (MUSIC ASSISTANT)" (S:400):
  - note "Shared: %1$s" (S:402), or S:401
  - action "Connect Music Assistant" (S:403) or "Change Music Assistant" (S:404)
  - when shared: toggle "Everyone in the household" (S:410), ⓘ S:411, and a toggle per person when it's off
  - red "Stop sharing" (S:412)
- Section "MUSIC SERVERS (JELLYFIN OR EMBY)" (S:510):
  - note S:511
  - action "Add a music server" (S:512) or "Add another music server" (S:513)
- Then one section per server, "%1$s: who's who" (S:518):
  - note "Jellyfin/Emby · address · away address · version %1$s" (S:520-524)
  - note: S:525 (Emby), S:526 (Quick Connect on) or S:527 (off), or the error
  - toggle "Let people pick who they are" (S:528), ⓘ S:529
  - a Choice per person (their user there, or "Not picked yet" S:530)
  - "Change %1$s" (S:514)
  - red "Remove" (S:515)
- Section "OPEN IN OTHER APPS (ODESLI)" (S:415):
  - note S:416
  - "Odesli API key" (S:417), value "Set" or "Not set" (S:307-308)
  - red "Remove the key" (S:419), only when set

**PLANTS:**
- Section "IDENTIFY PLANTS" (S:425):
  - note S:427 or S:426
  - "Pl@ntNet API key" (S:428), value Set or Not set
  - red "Stop identifying plants" (S:430), when set
- Section "HOUSEHOLD AI" (S:433):
  - note "Using %1$s at %2$s" (S:435) or S:434
  - "Connect your AI" (S:436) or "Change your AI" (S:437)
  - red "Stop using the household AI" (S:445), when set
- Section "SOIL SENSORS" (S:448): note S:449 or S:450.

**WARRANTIES:**
- Note S:455.
- Choice "Usual warranty length" (S:456), ⓘ S:457. Options 3, 6, 12, 24, 36 or 60 months (S:277-280). Default 12.
- Section "REMIND PEOPLE BEFORE A WARRANTY ENDS" (S:458): toggles for 90, 60, 30, 14, 7, 3 and 1 day(s) before (S:281-284), and "On the day it ends" (S:459). At most 6 can be on (`:1040-1058`, `:1715`).
- Choice "At about" (S:461): 6:00 to 21:00 in the phone's time format. Default 9.
- Choice ""Ending soon" means" (S:462), ⓘ S:463: 7, 14, 30, 60 or 90 "days or less" (S:464). Default 30.
- Toggle "Also tell people once a warranty has ended" (S:465). Default on.
- Choice "Nudge about open claims" (S:466): "Never" (S:467), or "Every %1$d days" (S:468) for 7, 14 or 30. Default 14.
- Choice "New warranties go" (S:469): "To the person who adds them" (S:470) or "To the household" (S:471). Default private.

**PARCELS:**
- Note S:562.
- Choice "Biggest file or video" (S:563): 256 MB, 512 MB, 1, 2, 4 or 8 GB. Default 2 GB.
- Choice "Waiting for one person" (S:564), ⓘ S:565: 1, 2, 5, 10, 20 or 50 GB. Default 10 GB.
- Note S:566.

**SESSIONS:**
- One row per browser: title = browser, ⓘ "%1$s · signed in %2$s · last used %3$s" (S:571), value "Sign out" (S:572).
- Empty: "No browser is signed in." (S:576).
- Note "Sign-ins end after 30 days, or 14 days unused." (S:577).

**FEED** (older servers):
- Note S:585.
- No link yet:
  - Choice "Stops working after" (S:586): Never, 1 day, 1 week, 1 month, 3 months, 1 year (S:587-591)
  - "Make a link" (S:592)
- Link exists:
  - note with the URL, or S:598, plus "made X · last used X / not used yet · stops working on X / works until turned off · only works at home until…" (S:593-597)
  - "Copy link" (S:349)
  - section "A NEW LINK" (S:599): the same Choice, and "New link" (S:600), ⓘ S:601
  - red "Turn off the link" (S:603)

**PUBLIC:**
- No link: note S:621, "Make a link".
- Otherwise:
  - toggle "Link is on" (S:622)
  - when on:
    - Choice "People with the link can": "Read only" or "Read and write" (S:623-625)
    - Choice "Stops working after", where the first option is the current end date or "Never"
    - note S:626 when the mode is write
    - URL note
    - "Copy link"
    - "Copy calendar subscription" (S:627)
    - red "New link"

**LINKS:**
- Rows per link, summary = error, or "N event(s) · checked X" (S:269-272).
- Empty: "No calendar links yet." (S:478).
- "Add a calendar link" (S:119).

**LINK:**
- Status note
- "Check now" (S:188)
- Choice "Check for changes" (S:189): "Every hour", "Every day" (the default) or "Every week" (S:190-192)
- "Who sees it" (S:234), ⓘ S:235, opens the shared Share sheet
- "Rename"
- Red "Remove this link" (S:193)

**BACKUPS:**
- "Back up now" (S:123)
- Choice "Keep backups for" (S:124), ⓘ S:125: 1, 3, 6 or 12 months, or "Until deleted" (S:126). Default 3.
- Section "SERVER BACKUPS" (S:127): a row per night, title = date, ⓘ "Tap a backup to put the server back to that night." (S:196), value = size.
- Section "PHONE BACKUPS" (S:128): notes "phone · app · date · size", not actionable.
- Each empty section: "None yet." (S:485).

**DELETED** (admin):
- Note S:239.
- Rows: name or "Private", ⓘ "kind · owner · deleted X by Y · an old install's copy…" (S:241-243).
- Empty: S:240.

**APPS** (unreachable): sections "YOUR APPS" (S:610) and "MORE APPS". A toggle per app, ⓘ "It keeps %1$s on this server." (S:612), summary "%1$s tried to sync it" or "Synced %1$s" (S:613-614).

**RESTOCK:**
- Section "PHONES AND TABLETS" (S:630): active phones, summary "Admin · last seen". Empty: "None yet." (S:474).
- "Add a phone or tablet" (S:631).
- Note S:636.

**RESTOCK_PHONE:**
- "Rename"
- Toggle "Admin phone" (S:637), ⓘ S:638, or the note "This is the only admin phone, so it stays an admin and can't be removed." (S:639)
- Note "Restock <version> · Synced X"
- Red "Remove this phone" (S:640). Hidden for the only admin.

**HOUSE:**
- Household items, summary = the share wording from the server. Empty: "None yet."
- Note S:619.
- "New" (S:218).

**ITEM:**
- "Name" (S:219) or "Title" (S:220, notes)
- Colour (S:223), ⓘ S:475, for calendars and lists
- "Public link" page (0.21+ servers; calendars, lists, and notes that aren't locked), or "Share link" (S:580) with "On" or "No link" (S:583-584) on older servers for calendars
- Notes: "Note" (S:221)
- Contacts: "Phone numbers (separate with commas)" (S:222), "Email addresses" (S:476), "Notes" (S:477)
- Choice "Who can see it" (S:224): "Only admins", "Everyone in the household (view only)" or "Everyone in the household (can change)" (S:225-227). Default view only.
- Note S:217.
- Red "Delete" (S:228).

**MAPS:**
- Toggle "Get maps from the server first" (S:132), ⓘ S:133.
- Section "ON THE SERVER" (S:486): a row per region (name without ".mwm", value = size). Empty: S:487.
- "Add a map file" (S:199), ⓘ S:200.

**ADDRESSES:**
- "Local (at home)" (S:151) and "Public (away from home)" (S:152), values or "Not set" (S:155). Either one opens the same form.
- Note S:358.

**DOWNLOAD:**
- Choice "Whose" (S:161): "Everyone" (S:159), or any person, including removed people. When opened from a person it's preselected to them.
- One row per collection, with the labels supplied by the server. Value = count, only for "Everyone".

### 1.5 ConnectSettingsActivity: the app's Settings (`K/ConnectSettingsActivity.kt`)

- Opened by the top-bar cog. Also by Android's "App settings" button through the exported alias `.SettingsEntry`, which always lands on the main page (M:65-82).
- Parent MainActivity. See §3.

### 1.6 SignInActivity (`K/SignInActivity.kt`)

- See-through, not exported, left out of Recents.
- Only shows dialogs, then closes (M:51-63). See §4.4.

### 1.7 Shared screens the app uses (from plenty-apps)

- **PlentyScanActivity:** the camera QR scanner (`PA/share/PlentyScanActivity.kt`; PAM:114-117).
- **ConnectJoinActivity:** the join screen (`PA/connect/ConnectJoinActivity.kt`; exported, PAM:170-180).
- **PlentyWelcomeActivity:** first start (`PA/welcome/PlentyWelcome.kt`).
- **Shared settings pages and dialogs.**
- **ShareSheet:** used for "Who sees it".

**Back navigation:** every settings-style page is its own copy of the activity, so system Back pops one level. All app activities name MainActivity as parent (M:39, 45, 49, 71).

---

## 2. Every button, dialog and confirmation, with server calls

All calls are signed and sent over the encrypted link (`K/Api.kt:22-50`).

### 2.1 MainActivity

| Element | Words | Does / call |
|---|---|---|
| Top action | "Refresh" (S:9) | hello: `GET /api/v1/hello?app=connect&version=…&group=…&install=…` (`PA/connect/ConnectClient.kt:265-267`), plus a door "status" to each installed app (`K/MainActivity.kt:121-146`) |
| Top action | "Settings" (S:8) | opens ConnectSettingsActivity |
| Button (not joined) | "Scan the server's QR code" (S:12) | scanner, join mode (§4.2) |
| Button | "Join all my apps" (S:33) / "Join %1$s" (S:658) | `POST /api/v1/join-codes {apps:[package ids]}` (`:472`), then each app in turn. Restock goes through its door ("join"). The others get the `JOIN_ONCE` intent (`:484-515`). Each row's state updates as it goes. At the end a toast: "Done: %1$d joined, %2$d already were." (S:41). On failure every row shows "Didn't join: …". |
| Tabs | Home, Apps, People, Server | Switching to anything but Home (admins) calls `GET /api/v1/web/apps` (`:149-157`) |
| Rows | see §1.1 | open AppPageActivity, AdminActivity pages, MineActivity pages, or the sign-in scanner |

### 2.2 AppPageActivity

| Element | Words | Does / call |
|---|---|---|
| Sync now | "Sync now" (S:697) | door call "sync" to `content://<pkg>.plentyconnect` (`PA/connect/ConnectFamily.kt:358-361`). Toast "%1$s is syncing" (S:699), or a dialog with the app's name and the problem. |
| Resync | "Resync" (S:700) | Dialog title "Resync %1$s?" (S:701), text S:702, yes "Resync", Cancel. Then door "resync". Toast "%1$s is resyncing" (S:703). |
| Join | "Join %1$s" (S:704) | `POST /api/v1/join-codes {apps:[id]}`, then Restock's door "join" (toast "Joined") or the `JOIN_ONCE` intent. Failure: a dialog with the problem, or "Update this app to join it from here" (S:40). |
| Open | "Open %1$s" (S:705) | launches the app |
| Toggle | "On for the household" (S:707) | Turning it on: `PUT /api/v1/web/apps/{key} {on:true}` straight away. Turning it off: dialog "Turn off %1$s?" (S:615), text S:616, yes "Turn off" (S:617), Cancel, then `PUT … {on:false}` (`:149-155`). |
| Admin links | page names | open the AdminActivity page |
| Leave | "Leave Plenty Connect for %1$s only" (S:713) | Dialog with the same title, text S:714, yes "Leave" (S:715), Cancel. Then door "leave" to that app, which calls `POST /api/v1/leave` itself. Toast "%1$s left Plenty Connect" (S:716). Failure: "Update this app…" (`:220-233`). |

### 2.3 MineActivity

| Element | Words | Call |
|---|---|---|
| Deleted item row | name | Dialog "Put back" (S:244), "Put %1$s back on every phone it was on?" (S:245), yes "Put back", Cancel. Then `POST /api/v1/mine/deleted/restore {c,id}`. Toast "%1$s is back." (S:483). Error dialog titled "Recently deleted". |
| Everything of yours | S:684 | Toast "Getting %1$s from the server…" (S:490), then a download `GET /api/v1/mine/download/all`, then Android's save-as with the name `plenty-mine-YYYY-MM-DD.zip`. Toast "Saved" (S:160), or the dialog "It couldn't be saved there. Try another folder." (S:491) (`:364-379`). |

### 2.4 AdminActivity (paths start `/api/v1/web/`)

**Add a device** (`JoinQr`, `K/JoinQr.kt`). Used by Add a device, Add a device for X, after Add someone, after Bring back, and by two-step's "Add a device".

It's a dialog titled "Add a device" (S:90) with:
1. A row "Whose device is it?" (S:92), value "Someone new" (S:93) or a name, with a chevron. Tapping it opens a single-choice list with the same title and Cancel. Changing the person makes a new code.
2. Hint "Someone new types their name on the device when they join." (S:343).
3. "Making a code…" (S:344), then `POST invite {person}` (`:119`).
4. The QR code: 240 dp on a white square, described for screen readers as "QR code to join this server" (S:345).
5. Text S:94.
6. "Local (at home)" with its value, or "Not set". "Public (away from home)" with its value, or "Not set: syncs only at home" (S:348).
7. "Joins as %1$s. Works once, for 15 minutes." (S:346), or "Works once, for 15 minutes." (S:347).
8. Outlined buttons "Copy link" (S:349), which changes to "Copied" or "Couldn't copy" (S:350-351), and "New code" (S:352).
9. The link as selectable small text.
10. Button "Done" (S:66).

On error it shows red text. If the server's error code is `address`, it also shows the button "Set the server address" (S:353).

**Changes and their calls:**

| Row (page) | Confirmation / form | Call |
|---|---|---|
| Two-step toggle on (needs your own app) | dialog "Two-step sign-in (recommended)" / S:338 / "Add a device" / Cancel | opens Add a device for you |
| Two-step toggle | none | `PUT two-step {on, away:true}`; `{away}`; `{home}` |
| Sign in with a phone from away | none | `PUT signin-away {on}` |
| Your passphrase | form "Your passphrase", intro S:336, box "New passphrase" (S:81), help S:333, minimum 12 with message S:334, button "Change passphrase" (S:337) | `POST passphrase {passphrase}`; toast "Passphrase changed." (S:335) |
| Add someone | form "Add someone", box "Name" (S:75), help S:329, maximum 60, button "Add" (S:330) | `POST people {name}`, then Add a device for them |
| Rename (person) | form "Rename", Name, "Save" (S:299) | `PATCH people/{id} {name}` |
| Admin toggle on | dialog "Admin" / "Make %1$s an admin? They'll be able to change everything on the server." (S:78) / "Make admin" (S:331) / Cancel | `PATCH people/{id} {admin:true}`. Off: `{admin:false}` without asking. |
| Passphrase for the web page | form, intro "A passphrase for %1$s to sign in to the web page with." (S:332), "Save" | `PATCH people/{id} {passphrase}`; toast "Passphrase changed." |
| Download their data | none | opens DOWNLOAD:id |
| Share calendar links toggle | none | `PATCH people/{id} {shareLinks}` |
| Mail settings backup row | dialog "Delete this Mail settings backup?" (S:546) / S:547 / "Delete" (S:228) / Cancel | `DELETE records/mailsettings/{id}` |
| Remove from the server (person) | choose sheet "Remove %1$s?" (S:166), text S:165. Choice "Remove, keep their data" (S:167, second line S:168). Danger choice "Remove and delete their data" (S:169, S:170), then dialog "Are you sure?" (S:171) / S:172 / "Remove and delete their data" / Cancel | `DELETE people/{id}?data=keep` or `?data=delete`; the page closes |
| Bring back | dialog "Bring back" / S:182 / "Bring back" / Cancel | `POST people/{id}/back`, then Add a device for them, then the page closes |
| Keep their data | none | `POST people/{id}/keep` |
| Delete their data in 30 days | dialog with the same title / S:185 / same yes / Cancel | `POST people/{id}/delete-later` |
| Delete now | dialog "Are you sure?" / S:187 / "Delete now" / Cancel | `DELETE people/{id}?now=1` |
| Rename (device) | form | `PATCH devices/{id} {name}` |
| Remove from the server (device) | dialog "Remove from the server" / S:96 / same / Cancel | `DELETE devices/{id}` |
| Connect Home Assistant | form: "Home Assistant address" (S:363), prefilled `http://homeassistant.local:8123`, help S:364; "Long-lived access token" (S:104, secret), help S:105; button "Connect" (S:300) | `PUT ha {url, token, auto:true}` |
| HA Sync now | none | `POST ha/sync`; toast "Done: %1$d sent to Home Assistant, %2$d read back." (S:366), or a dialog titled "Home Assistant" with the error |
| HA toggles (auto, lists, calendars, access, people, new people, entities) | none | `PATCH ha` with `{auto}`, `{lists:{entity:on}}`, `{calendarSync}` (then `POST ha/sync` when turned on), `{calendars:{…}}`, `{access:{everyone, people, newUsers}}`, `{control:{entity:on}}` |
| Disconnect (HA) | dialog "Disconnect" / S:108 / "Disconnect" / Cancel | `DELETE ha` |
| Connect Lidarr | form: "Lidarr address" (S:376), example `http://192.168.1.10:8686`, help S:377; "API key" (S:309), help S:378; "Connect" | `PUT music/lidarr {url,key}` |
| Lidarr choices and toggles | none | `PATCH music {rootFolder|qualityProfileId|metadataProfileId|approval|wholeArtist}` |
| Disconnect Lidarr | dialog "Disconnect Lidarr?" (S:389) / S:390 / "Disconnect" / Cancel | `DELETE music/lidarr` |
| Waiting request row | choose sheet titled with the request, details as text. "Approve" (S:398); danger "Refuse" (S:399) | `POST music/requests/{id}/approve` or `/refuse` |
| Connect or Change Music Assistant | form, intro S:405. "Music Assistant address" (S:406), prefilled `http://homeassistant.local:8095`, help S:407. "Token" (S:310), help S:408, or S:409 when changing (optional). Button "Connect" or "Save". | `PUT music/assistant {url, token}`; toast "Connected: N speaker(s)" (S:285-288) |
| MA access toggles | none | `PATCH music {maAccess:{everyone, people}}` |
| Stop sharing | dialog "Stop sharing Music Assistant?" (S:413) / S:414 / "Stop sharing" / Cancel | `DELETE music/assistant` |
| Add a music server | choose sheet "Add a music server" / "Which kind of music server is it?" (S:519): "Jellyfin" (S:520, S:521) or "Emby" (S:522, S:523). Then a form: "Name" (example Jellyfin or Emby, help S:531, maximum 60); "Address at home" (S:532), example `http://192.168.1.10:8096`, help S:533; "Address away from home" (S:534), example `https://jellyfin.example.com`, optional, help S:535; "Admin API key" (S:536), help S:537, or S:538 (optional) when changing. "Connect" or "Save". | `PUT music/servers {id, kind, name, url, awayUrl, key}` |
| Let people pick / who's who | none | `PATCH music/servers/{id} {selfPick}` or `{links:{personId:userId}}` |
| Remove (music server) | dialog "Remove %1$s?" (S:516) / S:517 / "Remove" / Cancel | `DELETE music/servers/{id}` |
| Odesli API key | form, box with the same name, help S:418, "Save" | `PATCH music {odesliKey}` |
| Remove the key | dialog "Remove the key" / S:420 / same / Cancel | `PATCH music {odesliKey:""}` |
| Pl@ntNet API key | form, help S:429, "Save" | `PUT plants/identify {plantnetKey}` |
| Stop identifying plants | dialog S:431 / S:432 / "Stop" (S:301) / Cancel | `PUT plants/identify {plantnetKey:""}` |
| Connect or Change your AI | form: "AI address" (S:438), example `http://192.168.1.10:11434`, help S:439; "Model" (S:440), example `gemma3`, help S:441; "Key" (S:442), optional, help S:443 or S:444 | `PUT plants/ai {url, model, key}` |
| Stop using the household AI | dialog S:446 / S:447 / "Stop" / Cancel | `PUT plants/ai {url:""}` |
| Warranty rows | Too many reminders: dialog titled S:458, text "Up to %1$d reminders. Turn one off first." (S:460) | `PUT warranty-defaults` with the whole set `{remind, hour, soonDays, expired, claimDays, newPlace, defaultMonths}` |
| Parcels choices | none | `PUT parcels {maxBytes, perPersonBytes}` |
| Session row | dialog "Sign out %1$s?" (S:573) / "%1$s will need to sign in again there." (S:574) / "Sign out" / Cancel | `DELETE sessions/{id}`; toast "Signed out." (S:575) |
| Make a link (feed) | none | `POST feeds/calendars/{id} {renew:false, expiresDays}` |
| New link (feed) | dialog "New link" / S:602 / "New link" / Cancel | `POST … {renew:true, expiresDays}` |
| Turn off the link | dialog with the same title / S:604 / same / Cancel | `DELETE feeds/calendars/{id}` |
| Copy link / Copy calendar subscription | none | clipboard; toast "Copied", or a dialog "Couldn't copy" |
| Public link: Make a link / toggle / mode / stops / New link | New link asks (as above) | `PUT public/{coll}/{id}` with `{mode:"read"}`, `{on}`, `{mode}`, `{expiresDays}` or `{renew:true}` |
| Add a calendar link | form: "Name" (example "School terms", S:479), "Web address" (S:480), example `https://example.com/calendar.ics`, help S:481; "Add" (S:482) | `POST links {name,url}` |
| Check now | none | `POST links/{id}/refresh` |
| Check for changes | none | `PATCH links/{id} {refresh}` |
| Who sees it | shared ShareSheet | `PATCH links/{id} {share}` |
| Rename (link) | form | `PATCH links/{id} {name}` |
| Remove this link | dialog / "Remove %1$s? It goes from every phone." (S:194) | `DELETE links/{id}` |
| Back up now | none | `POST backups`; toast "Backed up." (S:484) |
| Keep backups for | none | `PUT backups {keepMonths}` |
| A server backup row | dialog "Put back" (S:195) / S:197 / "Put back" / Cancel | `POST backups/restore {date, confirm:date}`, then dialog "Put back" / S:198 / OK |
| Map region row | dialog titled with the file name / "Delete %1$s from the server?" (S:134) / "Delete" / Cancel | `DELETE maps/{name}` |
| Get maps from the server first | none | `PUT maps {preferServer}` |
| Add a map file | Android file picker. If no picker: dialog S:489. Not a `.mwm`: dialog S:201. Toast "Sending %1$s…" (S:202). | streamed `PUT maps/{name}` with a sha256 (`:1605-1644`); toast "%1$s is on the server." (S:488) |
| Server address rows | form "Server address", intro S:150. "Local (at home)": example "192.168.1.20:8787" (S:153), help S:356, optional. "Public (away from home)": example "https://connect.example.com" (S:154), help S:357, optional. "Save". | `PUT addresses {home, away}`; toast "Saved. New QR codes use these addresses." (S:359) |
| Update server | If the server can't update: dialog "Update server" with the server's `how` text, or S:149. Otherwise: dialog "Update server" / "Update Plenty Connect from %1$s to %2$s? The server restarts, which takes a minute or so." (S:144), or S:145 when already newest / "Update" (S:143) / Cancel. | `POST update`. The row then reads "Updating…" (S:142) and the app polls `GET /api/v1/health` every 4 seconds. When the server is back, an OK dialog: "The server is back, on %1$s." (S:146) or "…still on %1$s." (S:147). After 5 minutes: S:148 (`:1087-1143`). The row's value is "%1$s is out" (S:140) or "Up to date (%1$s)" (S:141). Loaded from `GET update`. |
| Deleted (admin) row | dialog "Put back" / S:245 | `POST deleted/restore {c,id}`; toast S:483 |
| Apps page toggle (unreachable) | same as the app page | `PUT apps/{key} {on}` |
| Restock: Add a phone or tablet | form "Add a phone or tablet", "Name", help S:632, button "Make the code" (S:633) | `POST restock/api/phones {label}`, then a QR dialog "Scan this on %1$s" (S:634), steps S:635, the code as text, "Done" |
| Restock rename / admin phone | form / toggle | `PATCH restock/api/phones/{device} {label}` or `{role:"admin"|"user"}` |
| Remove this phone | dialog "Remove this phone" / S:641 | `DELETE restock/api/phones/{device}` (with an empty JSON body) |
| House "New" | form "New", intro S:217. "Title" (notes) or "Name". Maximum 60. Button "Make it" (S:302). | `POST items/{coll}`. Bodies: notes `{title, text:"", share:"household"}`; calendars `{name, color:"#3A8F5C", share:"household:view"}`; todo `{name, color:"#2FBF71", share:"household"}`; contacts `{name, share:"household:view"}`. Then opens the new item. |
| Item: name, colour, text, phones, emails, notes, share | forms or pickers | `PATCH items/{coll}/{id}`. Phones and emails are sent as lists (split at commas). |
| Item Delete | dialog "Delete" / "Delete %1$s? It goes from every phone." (S:229) | `DELETE items/{coll}/{id}` |
| Download rows | none | Toast "Getting %1$s from the server…", then `GET download/{coll}[?person=]`, then save as `plenty-<coll>-YYYY-MM-DD.<vcf|ics|csv|zip|json>` (`:1670-1692`) |

**Page loads (GETs):** `overview`, `users`, `update`, `ha`, `ha/entities`, `music`, `plants`, `warranty-defaults`, `links`, `list/{calendars|notes|todo|contacts}`, `items/{coll}/{id}`, `feeds/calendars/{id}`, `public/{coll}/{id}`, `backups`, `maps`, `parcels`, `sessions`, `deleted`, `restock/api/phones` (`:1694-1723`).

### 2.5 Shared dialogs (words in §4)

- Two-step sign-in prompt
- QR sign-in confirmation
- Leave the server
- Disconnect this app
- Paste a join link
- Welcome steps

---

## 3. Settings (ConnectSettingsActivity and shared settings pieces)

The app has **no setting of its own** apart from what the shared pages give it. `appSections` is empty (`K/ConnectSettingsActivity.kt:129`). Built with `SharedPages.main` (`:120-142`), using `bin=false`, `moveData=false` and `notifications=false`.

The main page is titled "Settings", with description "Your server, how Plenty Connect looks, privacy and help." (S:208). It shows, in order (`PA/settings/SharedPages.kt:546-711`):

### 3.1 "Plenty Connect" (`PA/settings/ConnectPage.kt`)

Description "Your household's own server. Keeps your phones in step, and keeps a copy at home." (`PAS/plenty_connect_strings.xml:5`). Its first note is S:314: "Plenty Connect keeps nothing of its own to sync. It joins your other Plenty apps and runs the server: Sync now checks the server."

**Not joined:**
- If another Plenty app on the phone is joined, a "Welcome back, %1$s" card (`:83`), text `:84`, and action "Connect this app" (`:85`).
- Section (titled "Or scan a different QR code" `:89` when the card above shows):
  - Note `:21`
  - "Scan the QR code" (`:23`), ⓘ `:24`
  - "Paste a join link" (`:22`): a dialog with a box, hint `plentyconnect://join?…`, OK and Cancel. It opens the join screen.
  - (`ConnectPage.kt:94-115`, `:387-405`)

**Joined:**
- Status card:
  - headline "Syncing…", "Problem", "Not synced yet", "Synced" or "Connected" (`:38`, `:39`, `:91-93`)
  - "%1$s · as %2$s" (`:94`)
  - "This phone: %1$s" (`:95`)
  - "Last sync: %1$s" (`:97`)
  - the problem, if any
- If it must rejoin: note `PAS/plenty_settings_strings.xml:17` and "Scan the QR code".
- "Sync now" (`:37`). For this app it runs `checkServer()`, which calls hello. Toast "The server is fine." (S:316), or a dialog "Checking the server" (S:317) with the problem (`K/ConnectSettingsActivity.kt:145-159`).
- Choice "Sync in the background" (`:98`), ⓘ `:99`. Options: Every 15 minutes, 30 minutes, hour, 6 hours, 12 hours, Once a day (`:100-105`). **Default 15 minutes** (`PA/connect/Connect.kt:71-73`).
- "Encrypted link" (`:25`), ⓘ `:26`. Value-only: "On", "On (key not checked)", "Join again" or "Waiting: update your server to 0.2.0".
- "Local (at home)" and "Public (away from home)" addresses, selectable text, or "None set" or "Not set: syncs only at home".
- "What this app sends": empty for this app, so the section isn't drawn (empty sections are skipped, `PSS.kt:125-131`).
- Red "Disconnect this app" (`:41`): a confirmation with `:119`, then only this app leaves (`POST /api/v1/leave`).
- Red "Leave the server" (`:106`), ⓘ `:109`. See §4.5.

### 3.2 Permissions

The page lists "Camera" (`plenty_perm_camera`) with the app's own reason, "To scan the server's QR codes: joining it, and signing in to its web page." (S:315; `K/ConnectSettingsActivity.kt:123`). The value is "Allowed" or "Not allowed". Then "App permissions", which opens Android's page (`PA/settings/PlentyPermissions.kt:228-245`).

### 3.3 Look and feel (all stored on the phone; defaults from `PA/theme/PlentyTheme.kt`)

**Make it yours:**
- "Light or dark": Follow phone (default), Light, Dark
- "Style": Plenty (default) or Simple
- "True black in dark mode": default on; only with the Plenty style
- "Colour band in dark mode": default on; only with Simple
- COLOURS:
  - "Use the Plenty Apps colours": default off
  - "Accent colour": default green `#2FBF71`
  - "Theme colour": default navy `#13233F`, from `plenty_app_colours.xml`
  - "App icon matches the top bar" and "App icon colour": only if the icon variants are available
  - "Back to the app's own colours"
- LAYOUT:
  - "Corners": Square, A little round, Round (default), Extra round
  - "Spacing": Compact, Normal (default), Roomy
  - "Names under the tabs": Always (default) or Only the open tab

**Accessibility:**
- SEEING:
  - "Text size": Small, Normal, Large, Extra large (Fossify's default)
  - "Bold text", "High contrast", "Easier reading spacing", "Show ticks on switches"
- MOVING AND TOUCHING: "Bigger buttons", "No swiping", "Less motion", "Messages stay longer". All default off.
- A screen-reader note, and "Phone's accessibility settings".

**Language and region:**
- "Language": English only
- "Region": the phone's region (default) or any country
- A link to Format

**Format** (each starts from the region): Units, Temperature, Currency, Date format, Time format, First day of the week.

(`SharedPages.kt:89-512`; strings in `PAS/plenty_strings.xml`)

### 3.4 Privacy and security

- "App lock": On or Off (fingerprint, PIN or pattern)
- "Lock again after": Straight away, 1 minute, 5 minutes, 30 minutes. Only when the lock is on.
- "Hide from screenshots": default off
- "Our promise": a note

(`SharedPages.kt:966-1046`)

### 3.5 Help and About

- "Help": opens `https://github.com/plentysoftware/plenty-connect#help`
- "Send feedback"
- "About":
  - the extra note S:209 ("No ads, no account, no analytics, no tracking. Plenty Connect only talks to your own server, over an encrypted link.")
  - Version (tap to copy)
  - Made by Plenty Software
  - Privacy, Licence, Source code
  - What's new (the repo's releases)
  - Fossify credits

(`K/ConnectSettingsActivity.kt:135-140`, `:162`)

### 3.6 Hidden in this app

These are hidden on purpose (`K/ConnectSettingsActivity.kt:84-90`):
- Your data, Backups and Recycle bin
- Notifications
- Advanced
- Other ways to sync (only appears if registered)

---

## 4. Joining, signing in, leaving, rejoining

### 4.1 First start (shared welcome, `PA/welcome/PlentyWelcome.kt`)

The steps, each a full screen with dots (`:254-260`):

1. **Welcome**
   - "Welcome to %s" (`PAS/plenty_strings.xml:173`), with the body and "Free · Open source · No ads · No account"
   - button "Let's start"
2. **Privacy**
   - "Your privacy, in plain words", with four points
   - buttons "I agree, carry on" and "Read the full privacy policy"
3. **"Use Plenty Connect?"**, only if another Plenty app on the phone is already joined
   - body "%1$s is already connected to %2$s on this phone. Use it here too…", plus "Connecting as %1$s"
   - buttons "Yes, use Plenty Connect" and "No, set it up another way"
   - (`:193-199`)
4. **Bring in a backup?**
   - body "If you've used %s before, bring in a backup file…"
   - Only the "Start fresh" button, because this app registers no data (`:304-323`)
5. **Join your household server?**
   - body `:201`
   - buttons "Not now" (main) and "Scan the QR code"
   - If another app is joined and step 3 wasn't asked, this becomes "Welcome back, %1$s" with "Connect this app", "No, leave separate" and "Or scan a different QR code" (`:387-439`).

### 4.2 Scanning the join QR code

- From the main card, Settings › Plenty Connect, or the welcome, the app opens `PlentyScanActivity` in join mode.
- The camera prompt reads "Point at the QR code on your Plenty Connect server's web page" (`PAS/plenty_share_strings.xml:13`).
- The camera permission is asked only at that moment.
- If the code isn't a join link, a long toast: "That isn't a Plenty Connect code. On the server's web page, tap Add a device." (`:15`).
- A valid code opens ConnectJoinActivity, marked as coming from inside the app (`PlentyScanActivity.kt:254-270`).

### 4.3 The join screen (`PA/connect/ConnectJoinActivity.kt`)

The `plentyconnect://join` deep link also lands here. It's exported and BROWSABLE, so it opens from the phone's camera or a tapped link (PAM:170-180). The screen's top bar says "Plenty Connect". It's one card (strings in `PAS/plenty_connect_strings.xml` unless noted):

**Card states:**
- Not a valid link: "That isn't a Plenty Connect join link. On the server's web page, tap Add a device for a new one." (`:6`)
- Already joined: "Already connected to %1$s" (`:7`) and "To join a different server, leave this one first in Plenty Connect settings." (`:8`)

**Otherwise, the join form:**
- Heading "Join your Plenty Connect server" (`:9`).
- Line: "Checking the code…" (`:51`), then "Joining %1$s" (`:48`).
- Text `:10`.
- Address box: "Local (at home)" with host:port or "None set"; "Public (away from home)" with host or "Not set: syncs only at home" (`:52-54`).
- A line saying whether the key was verified (`:45`) or not (`:46`).
- **Opened from outside the app** (a link from another app or a web page):
  - nothing is sent to the server yet
  - the line shows "Not checked yet" (settings strings `:14`), with "This link came from another app or a web page. Nothing has been sent to its server…" (`:15`)
  - an outlined button "Check this server" (`:16`)
  - Opened from inside (scan or paste), it checks straight away: `POST /api/v1/join/preview`.
- Box "Your name" (`:11`), note `:12`. If the code was made for someone, the box is filled in, locked and dimmed, and the note becomes "This code was made for %1$s, so the name comes from the server." (`:50`).
- "Connect the other Plenty apps on this phone too" (`:55`), text `:56`. Then a checkbox per Plenty app on the phone, ticked unless it is "Already connected" (`:57`) or needs "Update this app to connect it here" (`:58`). Under each, what it syncs (`:59-81`).
- Button "Join" (`:13`), with a spinner while working.
  - Calls `POST /api/v1/join`, then `POST /api/v1/join-codes`, then each ticked app's door "join".
  - Success: "Joined %1$s. Your data will start syncing now." (`:15`), "Also connected: %1$s." (`:16`), and "%1$s: %2$s" for each failure (`:17`). The button becomes "Got it", which closes the screen.
  - Failure: the error text. Fallback: "Couldn't join. Check the phone can reach the server and try again." (`:14`).
- (`ConnectJoinActivity.kt:67-273`)

### 4.4 Signing in to the web page by QR (admins), and two-step

**QR sign-in:**
1. Server tab › "Scan a sign-in code" opens the scanner in sign-in mode. Prompt: "Point the camera at the code on the Plenty Connect sign-in page" (`PAS/plenty_share_strings.xml:50`).
2. Anything that doesn't start with `plentyconnect://signin` gets a toast: "That isn't a Plenty Connect sign-in code. Open the server's web page and scan the code under Sign in with your phone." (`:51`).
3. A sign-in code opens SignInActivity inside this app only (`PlentyScanActivity.kt:258-265`).
4. SignInActivity checks (`K/SignInActivity.kt:22-37`):
   - Not joined: dialog "Sign in on the web page?" (S:48) / "Join your server first, then scan the sign-in code." (S:56) / OK
   - Code isn't the right shape (`q` must be 12 + "." + 24 characters): S:322
   - A different server (`s` ≠ this server's id): "That code is for another server, not %1$s." (S:55)
5. `POST /api/v1/qr/peek {code}`. A 404 or "Nothing here" from an old server is tolerated; any other error is shown in the dialog.
6. Confirmation dialog "Sign in on the web page?" (S:48). The message is the location line, a blank line, then the body:
   - at home: "Asking: %1$s, at home." (S:50)
   - away: "Asking: %1$s, from outside your home (%2$s). If you didn't open that page yourself just now, say No." (S:51)
   - body: "The web page that showed this code will be signed in as you, %1$s, and can change everything on the server. Only say yes if you're looking at that page right now, on a computer you trust." (S:49)
   - Buttons "Yes, sign in" (S:52) and "No" (S:53).
7. Yes sends `POST /api/v1/qr/approve {code}`, then a toast "Signed in. Look at the web page." (S:54). Errors appear in the same-titled dialog. The screen closes either way.

**Two-step** (`K/TwoStep.kt`):
- While any app screen except SignInActivity is in front, the app polls `GET /api/v1/two-step` every 3 seconds (`:182`, `:198-231`). It stops for the session if the server says "Nothing here".
- Each waiting sign-in becomes a choose sheet titled "Signing in to the web page?" (S:247). The message is the location line, a blank line, then S:248:
  - at home: "%1$s, at home, with your name and passphrase." (S:250)
  - away: S:251
  - browser fallback: "A web browser" (S:249)
- Options: three number buttons, each with the second line "The number on the web page" (S:252), and a danger option "No, block it" (S:253), second line "It wasn't me" (S:254).
- Answer: `POST /api/v1/two-step/{id}` with `{number}` or `{no:true}`. Toast "Signed in. Look at the web page." (S:255) or "Blocked. That web page isn't signed in." (S:256). Errors go in a dialog titled S:247.
- Closing the sheet without answering means it asks again the next time the app is opened (`:243-245`).

### 4.5 Leaving

**This app only** (Settings › Plenty Connect):
- "Disconnect this app" shows the confirmation "Only this app will stop syncing with %1$s. The other Plenty apps on this phone stay connected, and your data on the server stays." (`PAS/plenty_connect_strings.xml:119`), with buttons "Disconnect this app" and "Cancel".
- Then `POST /api/v1/leave`. The phone forgets its settings and key, and the app turns off "Welcome back" for itself (`ConnectPage.kt:166-178`).

**Leave the server:**
1. Choose sheet "Leave %1$s?" (`:108`), text `:107`.
2. Option "Leave, keep my data" (`:110`, second line `:111`), or danger option "Leave, delete my data" (`:112`, second line `:113`).
3. The delete option asks again: "Are you sure?" (`:114`) with `:115`.
4. Then `POST /api/v1/leave {everywhere:true, deleteData}`. Every other trusted Plenty app on the phone is told "leave" through its door.
5. Toast "You've left the server. Your data is kept there." (`:117`) or "…will be deleted in 30 days." (`:118`).
6. On failure, a dialog: "Couldn't leave: %1$s Nothing has changed." (`:116`) (`ConnectPage.kt:241-274`; `ConnectClient.kt:310-317`).

**Another app only:** from its page here (§2.2), "Leave Plenty Connect for %1$s only".

### 4.6 Rejoining

- After leaving, the main screen goes back to the "Join your household server" card. Settings › Plenty Connect shows the scan and paste options, or "Welcome back, …" if another app is still joined.
- An admin can bring a removed person back from the Recycle bin. That gives a new QR code (§2.4).
- Joined before encryption: Settings shows the "Join again" note (`PAS/plenty_settings_strings.xml:17`) and the Encrypted link value "Join again". The join screen allows joining again.
- If the server answers `removed` or `replaced` over an encrypted or https link, the phone forgets its join (`PA/connect/ConnectClient.kt:737`) and the app shows the not-joined state.

---

## 5. What's kept on the phone, and what's fetched each time

**Shared preferences "plenty_connect"** (`PA/connect/ConnectClient.kt:29`, keys `:768-793`):
- `server`: the server id
- `device`: the device id. Its presence means "joined".
- `house`, `person`, `person_name`
- `home`, `away`, `last_worked`
- `box_key`: the server's encryption key
- `box_tried`, `box_checked`, `no_box`, `rejoin`, `signs_v2`
- `device_name`
- `apps_here`: the apps on this device, from hello
- `heard`
- `people`: JSON from hello
- `restore`

**Shared preferences "plenty_connect_app"** (`PA/connect/Connect.kt:72-85`; `ConnectWelcomeBack.kt`):
- `sync_minutes`: default 15
- `last_sync`, `last_problem`
- `send_<kind>`: none for this app
- `welcome_back_never`

**Shared preferences "Prefs":**
- every look and accessibility choice (`PlentyTheme.kt:98`)
- `plenty_welcome_done`
- Fossify's settings: app lock hash and type, text size and so on

**Other storage:**
- Android Keystore key pair `plenty-connect-connect`. P-256; the private key never leaves the phone (`ConnectClient.kt:30`, `ConnectKeys.kt`).
- File `noBackupFilesDir/plenty_connect_install`: the install id (`Connect.kt:50-68`).
- In memory only: the last hello, the open tab (saved over rotation), two-step "asked" ids, and downloads held in memory until saved.
- No database or files of the app's own. Downloads are written only where you choose.
- Android backup is off: `allowBackup="false"`, with the shared backup and extraction rules (M:16-18). I didn't read those XMLs.
- Unclear: whether the shared sync engine (`ConnectPush`) creates outbox files for this app. Nothing is registered to sync, so probably not, but I didn't confirm it.

**Fetched from the server:**
- **hello**, on every main-screen resume, on Refresh, after joining apps, on every app-page load, and on Settings › Sync now. The UI uses these fields:
  - `version`
  - `people[]` (id, name, admin)
  - `you.person.{id,admin}`
  - `you.apps[].app`
  - `apps{key:bool}`
  - `ha.connected`
  - `house`
  - `signing.versions`
- **`/api/v1/web/apps`**, on admin tab switches and app pages.
- **Admin page data**, every time a page is shown. Nothing is cached between visits (`K/AdminActivity.kt:69-75`).
- **Two-step polling**, every 3 seconds while the app is in front.
- **`GET /api/v1/box`**, the server key, when needed (`ConnectClient.kt:77`).

---

## 6. How other Plenty apps talk to it

**The door (content provider):**
- `org.plentysoftware.connect.ConnectFamilyProvider`, authority **`${applicationId}.plentyconnect`**, so `org.plentysoftware.connect.plentyconnect` (debug: `.debug.plentyconnect`).
- Exported with no manifest permission. `call()` lets in only apps signed with the Plenty key, or Restock with its pinned key, and only matching debug or release builds (PAM:182-189; `ConnectFamily.kt:470-484`; `ConnectTrust.kt:166-207`).
- Methods (`ConnectFamily.kt:486-565`):

| Method | What it does |
|---|---|
| `status` | Returns joined, server, house, person, device, lastSync, problem, `can` (empty for this app, since it registers no sync) and group |
| `code` | Gives the calling app a one-time join code from the server (`POST /api/v1/join-codes`). This is how "Use Plenty Connect?" and "Welcome back" in other apps join through this one. |
| `join` | Joins with a code handed in, with device, interval and group |
| `leave` | Forgets the server |
| `interval` | Sets the background sync interval |
| `sync`, `resync` | This app answers "This app can't sync from here. Open it and sync from its settings." |

**The same door, used outward.** This app calls these methods on `content://<pkg>.plentyconnect` in other apps for: status, sync, resync, join (Restock), leave and interval (`K/MainActivity.kt:133`, `:494`; `K/AppPageActivity.kt:182`, `:224`).

**Join-once screen:**
- Activity `org.plentysoftware.connect.ConnectAutoJoinActivity`, action **`org.plentysoftware.connect.JOIN_ONCE`**.
- Exported, protected by the signature permission `org.plentysoftware.permission.FAMILY`. It also checks the caller's signature.
- Extras: `plenty_connect_link` and `plenty_connect_device_name`. Results: `plenty_connect_problem` and `plenty_connect_already` (PAM:191-203; `ConnectAutoJoinActivity.kt:143-149`).
- This app sends that intent to the other apps (`K/MainActivity.kt:504-506`).

**Deep links:**
- `plentyconnect://join`: VIEW, DEFAULT and BROWSABLE, handled by ConnectJoinActivity (exported).
- `plentyconnect://signin`: filter on SignInActivity, which is not exported and not BROWSABLE, so only the app's own scanner can open it (M:51-63).

**Other exported pieces:**
- Settings alias `.SettingsEntry` for `android.intent.action.APPLICATION_PREFERENCES` (M:73-82).

From the shared manifest (PAM):
- `PlentyPairProvider` (`.plentypair`, permission SHARE_PAIR)
- `PlentyFamilyProvider` (`.family`, permission FAMILY)
- `PlentyCheckReceiver` (`org.plentysoftware.CHECK`, adb only via DUMP)
- `<queries>` listing every Plenty package and its debug twin (PAM:7-56)

"Use Plenty Connect?" and "Welcome back" are words other apps show (`PAS/plenty_strings.xml:193-199`; `PAS/plenty_connect_strings.xml:83-89`), fed by this app's door `status` and `code`.

---

## 7. Manifest facts

| Item | Value |
|---|---|
| App ID | `org.plentysoftware.connect` (`gradle.properties` `APP_ID`); debug `.debug` (`app/build.gradle.kts:45-47`); flavour `foss` |
| Version | 0.22.0 (30) |
| minSdk / target / compile | 26 / 36 / 36 (`gradle/libs.versions.toml:5-7`) |
| Application class | `.ConnectApp`, which extends `FossifyApp` (`K/ConnectApp.kt`) |
| App category | productivity |
| Cleartext traffic | allowed (`usesCleartextTraffic="true"`, from shared PAM:110-112) |

**Activities:**
- `MainActivity`: launcher, exported, `singleTask`
- `AdminActivity`, `AppPageActivity`, `MineActivity`, `SignInActivity`, `ConnectSettingsActivity`: not exported
- Alias `SettingsEntry`: exported

**Permissions:**
- From the app: INTERNET, CAMERA. USE_FINGERPRINT is removed (M:5-9).
- From the shared library: USE_BIOMETRIC, CHANGE_WIFI_MULTICAST_STATE, ACCESS_WIFI_STATE, `org.plentysoftware.permission.FAMILY` and `SHARE_PAIR` (both signature-level). Camera hardware is marked not required.

**Notifications:** none. `notifications=false`, and the code builds none.

**Widgets, app shortcuts, services, workers of its own:** none in the app. The shared `ConnectSync.schedule` is called on join, but this app registers no sync.

---

## 8. Words and states

**Loading:**
- "Loading…" (S:64)
- "Checking the server…" (S:17)
- "Checking with the server…" (S:298)
- "Making a code…" (S:344)
- "Joining…" (S:36)
- "Syncing…" (S:698)
- "Updating…" (S:142)
- "Getting %1$s from the server…" (S:490)
- "Sending %1$s…" (S:202)
- "Checking the code…" (shared)

**Empty states:**

| String | Where |
|---|---|
| "No other Plenty apps on this phone yet. Install them from F-Droid or GitHub, then come back." (S:34) | Home |
| "Nothing deleted in the last 30 days." (S:240) | Recently deleted |
| "Nobody here." (S:176) | Recycle bin |
| "No devices yet." (S:305) | Devices, person page |
| "No Plenty apps on it." (S:306) | Device page |
| "None yet." (S:474, S:485) | House, Restock, Backups |
| "No calendar links yet." (S:478) | Calendar links |
| "No map regions on the server yet." (S:487) | Maps |
| "No requests yet." (S:392) | Music requests |
| "No browser is signed in." (S:576) | Sessions |
| "No phones use it yet." (S:711) | App page |
| "Home Assistant has no to-do lists." (S:367) | HA |
| "Home Assistant has no lights, scenes, scripts or switches." (S:507) | HA |
| "Nothing is ticked yet." (S:500) | HA, For apps |
| "That isn't on the server any more." (S:303) | person, device, link, Restock phone gone |

**Errors in the app's own words** (`K/Api.kt:66-77`):

| Server answer | Words |
|---|---|
| 426 or `update-app` | "Your Plenty Connect server is newer than this app. Update Plenty Connect on this phone, then try again." (S:293) |
| 400 `box` | "This server only takes encrypted requests. Update the app, or join the server again with a new QR code." (S:292) |
| `name-taken` | "Someone on this server already has that name (or one that looks the same). Use another, like adding an initial." (S:294) |
| 429 or `slow` | "That's been done a lot just now. Wait a little while, then try again." (S:295) |
| Nothing at all | "Something went wrong, and the server didn't say what. Try again." (S:291) |
| Anything else | the server's own `message` is shown as is, or "The server answered N." (`ConnectClient.kt:733`) |

**Specific cases:**
- **Offline:** the Home card shows "Can't reach the server" and "Can't reach the server: <exception text>". The plain-words mapping for offline, timeout and certificate errors (`ConnectPage.plainProblem`, `PAS/plenty_connect_strings.xml:120-122`) is used only on the Settings status card, not on the main screen.
- **App turned off (403):** the app has no wording of its own. Any 403 shows the server's message. The App page has the note S:696.
- **Not an admin:** the UI hides admin things based on hello's `admin`. Non-admins see S:665 and S:674. If an admin route refuses, the server's message appears in a "Run the server" dialog.
- **Two-step:** S:263 on old servers, and S:338 if you try to turn it on without your own joined app.
- **Forms:** S:296, S:297 and S:334. The server's error code highlights the matching box.
- **Other:** S:201 (not a map), S:489 (no file picker), S:491 (couldn't save), S:351 (couldn't copy).

---

## 9. Inconsistent or unfinished (observations from reading the code; noted, not fixed)

**Duplicate or unreachable screens:**
- AdminActivity's `MAIN` page ("Run the server", `:188-239`) and its `APPS` page ("Apps that sync", `:1192-1215`) aren't opened by any button. They show up only through the settings search bar. The search walks every page linked from MAIN, so a search can probably reach them, and it likely loads each page's server data as it goes. I haven't run it to confirm.
  - They duplicate the Apps tab plus the App-page toggle, and Server settings.
  - The strings `cn_admin` and `cn_admin_desc` survive only for this page.
  - Server address and Update server are defined twice (MAIN and SERVER_SETTINGS).
- There are two "Apps" lists with different sources: the Apps tab uses `/web/apps`; the hidden APPS page uses `overview.apps`.
- There are two "Recently deleted" screens (admin vs your own) and two "Download data" screens. They are deliberately different, but look alike.
- There are two "Settings": the top-bar cog (the app's Settings) and the Server tab's "Settings" row (S:668, the server's settings). Same word, different things.

**Unused strings:** `cn_status_title`, `cn_status_you`, `cn_status_admin`, `cn_apps_title`, `cn_apps_body`, `cn_web_body`, `cn_web_not_admin`, `cn_admin_title`, `cn_admin_body`, `cn_admin_open` (S:14-16, 31-32, 45, 47, 59-61). They look like leftovers from before 0.22's tabs.

**Mixed wording:**
- **Device vs phone:**
  - "Devices" (S:87), "Their devices" (S:85) and "Add a device" (S:90)
  - against "Its phones" (S:710), "No phones use it yet." (S:711), "Phones and tablets" (S:630) and "Remove this phone" (S:640)
  - Internal ids are PHONES and PHONE.
- **Joined vs connected:**
  - the app's own words are "Joined", "Already joined" and "Not joined yet"
  - the shared join screen says "Already connected" and "Also connected", and Settings says "Disconnect this app"
  - The Home card says "Connected".
- **Leaving:** "Leave Plenty Connect for %1$s only" with "Leave", against "Disconnect this app", against "Leave the server".
- **"Remove from the server"** is used for both a person (S:163) and a device (S:95).
- **Join headings:** "Join your household server" (S:10, main), "Join your household server?" (welcome) and "Join your Plenty Connect server" (join screen).
- **Sign-in titles:** "Sign in to the web page" (S:44), "Sign in on the web page?" (S:48, QR) and "Signing in to the web page?" (S:247, two-step). The confirmation strings S:54 and S:255 are separate but identical.
- **Name of the app:** the launcher label is "Plenty Connect", but MainActivity's label is "Connect" (S:5, used in Recents). The Home tab's title is "Plenty Connect".
- **Bin vs deleted:** "Recycle bin" (people) sits next to "Recently deleted" (things).
- **Reused button words:** the Lidarr disconnect dialog's yes button is the HA string "Disconnect" (`:816`). The public link reuses "Make a link" from the old feed.
- **Same action, different styling:** "New link" is red (danger) on the Public link page (`:1251`) but not on the Share link page (`:495`).
- **"Stops working after":** shows "Never" for the old feed, but the current date for public links.
- **Footer claim:** the Server tab's "Encrypted connection and storage" or "Encrypted storage" (S:675-676) is fixed text, not something the server reports. Whether storage is really encrypted can't be checked from the app.

**Hard-coded colours:**
- Red `0xFFC62828`: `K/Form.kt:58`, `K/JoinQr.kt:123`, `K/MainActivity.kt:391`
- Default household green `0xFF3A8F5C`: `K/AdminActivity.kt:1163`
- New-item colours `"#3A8F5C"` and `"#2FBF71"`: `K/AdminActivity.kt:1341-1342`
- White behind the QR codes: `K/JoinQr.kt:147`, `:208`

**Hard-coded English outside strings.xml:**
- App names: `AppPageActivity.NAMES` (`:240-245`) and `AdminActivity.appName` (`:1414-1440`). Note "Plenty Talk" here versus "Talk" in NAMES.
- `"Restock $it"` (`:1312`).
- Example addresses in forms (`:655`, `:781`, `:845`, `:959-960`, `:1003-1004`, `:1457`).
- The shared door messages, such as "This app needs updating first." (`ConnectFamily.kt:359`, `:370`, `:510-511`).
- `"?"` fallbacks, `" · "` separators, the clipboard label "Plenty Connect" (`K/JoinQr.kt:228`).

**Stale comments:**
- SignInActivity's KDoc says it opens "from the scanner in this app, or the phone's camera" (`K/SignInActivity.kt:8-9`). The manifest deliberately makes it unreachable from the camera (M:51-53).
- ConnectSettingsActivity's KDoc still lists "Run the server" in Settings (`:85-89`), but `appSections` is empty.
- AdminActivity's KDoc (`:24-33`) describes the old single main page.

**Gaps and oddities:**
- An unjoined Connect app's main screen offers only "Scan". "Welcome back" (one-tap join through another joined app) and "Paste a join link" exist only under Settings › Plenty Connect, or the first-run welcome.
- Only admins have a way into QR sign-in (Server tab). There's no explanation for non-admins; `cn_web_not_admin` is unused.
- With no hello yet (offline at first open), the Apps tab shows every app as "On" (hello `apps` missing counts as on, `K/MainActivity.kt:260`), and People shows "0 people".
- The welcome's "Bring in a backup?" step still appears ("If you've used Plenty Connect before…") with only "Start fresh", though the app keeps nothing to back up (`PlentyWelcome.kt:304-323`; `offerJoin` isn't turned off).
- The Home "Join all my apps" button stays visible after a join run (`appState` isn't empty). Tapping it re-sends codes for every installed app, and they answer "Already joined" (`K/MainActivity.kt:246-248`).
- Only Restock's key is checked when listing apps on Home (`:458`). Other apps aren't checked for the Plenty key here, while the shared `ConnectFamily.others` checks every app. Calls to an untrusted app would just fail, so this is cosmetic.
- Every admin page refetches everything on each resume, so coming back from a dialog-free sub-page reloads the parent.
- Bulk admin pages such as Phone backups show rows you can't act on, styled like the other rows.
- Welcome text says "Settings › Plenty Connect", but the Add-device dialog says "(or any Plenty app: Settings › Plenty Connect)" (S:94). That's consistent; I'm only noting it as the one place a menu path is spelt out.
- The Plenty Connect settings page of this app is the shared one. So "Sync now" here really means "check the server", and it relies on the note S:314 to explain that.
