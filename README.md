<p align="center">
  <img src="docs/icon.svg" width="112" alt="Plenty Connect icon">
</p>

<h1 align="center">Plenty Connect</h1>

<p align="center">
  <strong>Your household's own server.</strong><br>
  Free and open source, for Android. Private by design: no account, no ads, no tracking.
</p>

<p align="center">
  <a href="https://github.com/plentysoftware/plenty-connect/releases"><img alt="Beta version" src="https://img.shields.io/github/v/release/plentysoftware/plenty-connect?include_prereleases&label=beta&color=ffcd00"></a>
  <img alt="Android 8.0 or newer" src="https://img.shields.io/badge/Android-8.0%2B-0B6E4F">
  <img alt="Licence: GPL-3.0-or-later" src="https://img.shields.io/badge/licence-GPL--3.0--or--later-0F1F3A">
  <img alt="No account, no ads, no tracking" src="https://img.shields.io/badge/no%20account%20·%20no%20ads%20·%20no%20tracking-grey">
</p>


<p align="center">
  <a href="#run-it">Run it</a> ·
  <a href="#what-it-does">What it does</a> ·
  <a href="#develop">Develop</a> ·
  <a href="docs/guide.md">Guide</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="SECURITY.md">Security</a> ·
  <a href="https://plentysoftware.org/apps/connect/">Website</a> ·
  <a href="#part-of-plenty-apps">All Plenty apps</a>
</p>


Run Plenty Connect at home, on any NAS, mini PC or old laptop with Docker, and every phone in the house syncs and backs up through it. No account, no cloud, no tracking: everything stays on your server. Rewritten in Rust from 0.30.0, with a new look for the app and the web page.

> **Beta.** Plenty Connect is in beta (versions 0.x; the badge above shows the newest). It's well tested and in daily use, but back up anything important. Update the server and the Plenty apps together.

## What it does

- **Apps switch on as you use them**: The first time anyone's phone syncs an app, it switches on. Turn off any you don't want, and phones are told in plain words.
- **One look, app and web page**: Home, Apps, People and Server in both, in navy and Plenty green: what needs you, each app's page with Sync now and Resync, and everyone else sees a simple joined screen.
- **Every app**: Contacts, call history, texts, your own scam reports (Plenty Talk; private, never shown on the web page), calendars, notes, to-do lists, alarms and timers, saved places, cards and passes, voice recordings, recipes and the meal plan, warranties with their receipts and claims, plants with their care journals, photos you send your family (they go straight into Pictures › Shared with me on their phones, and the server keeps them only until then), music finds and requests, Plenty Code Scanner's codes, folders and styles (never shown on the web page), Little Joey's feeds, sleeps and nappies (shared live between parents, with Log only for daycare; never shown on the web page), Plenty Bookmarks' links, folders and reading list (locked folders sealed so the server can't read them; a shared folder can have a public page and RSS feed), Plenty Health's food, water, workouts, sleep, weight and cycle (private to each person, never shared or shown on the web page; in Download data), Plenty News' feeds, folders and saved stories (what you've read stays your own), Plenty Find's places and where the family is (each person chooses who sees what; a share-for-a-while link is the only page a browser can open), Plenty Refuel's cars and fill-ups (a car can be shared), Weather's places, a locked backup of Plenty Mail's settings (never mail or passwords), and Plenty Files' settings and saved clouds (never your files or passwords).
- **Fuel prices and chargers for Plenty Refuel**: An admin adds each state's key once, on the web page or in the Plenty Connect app, and the server fetches prices and chargers for every phone in the house (the keys never leave the server).
- **Country maps for Plenty Find and Plenty Refuel**: Anyone can ask for their country's map; the server gets it once and every phone in the house reads it from there.
- **Join once for the whole phone**: Scan the QR code in any Plenty app and tick the other Plenty apps on the phone: they all join. An app installed later says Welcome back and joins with a tap. Each app signs every request with its own key.
- **People and devices**: Each person with each of their phones and tablets once, the Plenty apps on it, their versions and when each last synced.
- **The household's things**: Calendars (with a colour each person can change), notes, to-do lists and family contacts made on the server: every admin can change them, and everyone else gets what the share says.
- **Calendar links for everyone**: Anyone can share a calendar link (school terms, sport) with the family and the server fetches it for everyone; view-only links for other calendar apps can stop working after a day, a week or a year.
- **The web page**: Only what's for the family: calendars shared with everyone (or view only) and their month, family contacts, the household's notes (locked ones stay locked) and lists, and public links (a calendar's, a note's or list's, Bookmarks' public folders and RSS, Find's share-for-a-while link). Every other app's data is there to sync and download, not to look at: each app's page says what's there and has Download and Delete. Plus the admin pages, Download everything, and a list of where the page is signed in.
- **Delete your data from the web page**: All your contacts, all your call history, any kind, or one thing at a time where the page lists them. The warning says exactly what goes and offers a download first; deleting a whole kind needs DELETE typed. Choose each time: **from Plenty Connect only** (your phones keep theirs and don't send them again) or **everywhere** (phones take theirs off, into the app's bin). It waits in Recently deleted for 30 days. Only your own things, or the household's; other people's are theirs to delete.
- **Send files**: Plenty Files sends a file to someone in the household at full quality, sealed on the phone so the server can't read it or its name. It waits up to 7 days, then it's gone.
- **Music for the household**: Connect your Jellyfin once and everyone signs in to Plenty Music without a password; requests go to Lidarr, and Carry on elsewhere picks up the same song on your other device.
- **Encrypted**: Data is encrypted on the server's disk, and the link between phone and server is encrypted too, even at home: from 0.20.0 it's required. Names, settings and the activity log (kept 90 days) are sealed on disk, and 0.20.0 had a full security review with every finding fixed.
- **Country maps for Plenty Find and Refuel**: the server cuts a country's map out of Protomaps' daily build when someone in the household is there, keeps it up to date weekly, and phones get their map from home. The server, never a phone, reaches Protomaps' build server (`build.protomaps.com`) for this; country maps don't count to anyone's storage, and only an admin removes one.
- **Home and away**: Phones try the home address first, then the away address (Cloudflare Tunnel, a reverse proxy or Tailscale).
- **Share in the household**: Keep things to yourself, share with everyone (view only or can change), or with picked people. Taking a share away takes it off their phones.
- **The Plenty Connect app**: Join once and every Plenty app on the phone joins with it. Admins run the whole server from their phone, and sign in to the web page by scanning its code: "Is this you signing in?", with big number buttons.
- **Everyone their own passphrase**: Each person has their own. Admins (you pick them) open the web page; everyone else just syncs.
- **Two-step sign-in**: Signing in to the web page can also need a yes in the Plenty Connect app: tap the number the page shows. Off until you turn it on; then away from home, and at home too if you like. Locked out? A one-time recovery code from the server.
- **Home Assistant**: Household to-do lists in step with Home Assistant, both ways, and Home Assistant's calendars in Plenty Calendar (two-way where Home Assistant can change them).
- **Home Assistant for apps**: Tick the scenes, lights and scripts people may use, and Plenty Clock can start one when an alarm rings. Nothing else in Home Assistant is reachable from a phone.
- **Your data, your way**: Download contacts (.vcf), calls and lists (.csv), calendars (.ics) and notes (.md), everyone's or one person's.
- **Nightly backups**: A copy of everything every night, kept as long as you choose, and put back from the web page or the app in a tap. Optionally copied to a second folder on another disk ([how](docs/configuration.md#a-second-copy-of-the-backups-on-another-disk)). A phone's own backups come back on the same person's reinstalled app or new phone.
- **Honest about admins**: The people who run your server (its admins) can download a copy of your data. Each download is logged.
- **Room for everyone**: Each person gets 20 GB on the server for their things, pictures, recordings and phone backups (of any size). An admin changes one person's room on the web page, or gives them no limit.
- **Leaving and removing**: Leave keeping your data, or have it deleted after 30 days. People an admin takes off wait in a recycle bin for 30 days, their data kept or deleted.
- **Updates in a tap**: Update the server from its web page or the app, with the small updater container beside it.
- **Small and quick**: Written in Rust, on Plenty Core: the server uses about 32 MB of memory, and the app updates in place and stays joined.
- **Careful by default**: Downloads protected by a password, phone sign-in to the web page only at home unless you allow it, each person their own space, and calendar link addresses only shown to admins.

## Run it

> **From 0.30, `:latest` is the Rust server.** It opens the same `data` folder as the Node server. Copy your `data`
> folder before you update. To go back, use `ghcr.io/plentysoftware/plenty-connect:node` (the last Node server,
> 0.22.0) and restart.

Plenty Connect runs in Docker. Add this to Dockge, Portainer or a `compose.yaml` and start it:

```yaml
services:
  plenty-connect:
    image: ghcr.io/plentysoftware/plenty-connect:latest
    restart: unless-stopped
    ports:
      - "8787:8787"
    environment:
      TZ: Australia/Brisbane
      PLENTY_KEY_DIR: /keys
    volumes:
      - plenty-data:/data
      - plenty-keys:/keys

volumes:
  plenty-data:
  plenty-keys:
```

The data and its key are in two Docker volumes, which belong to the server (uid 1000) from the start, so there's
nothing to set up. **Want the data in a folder of your own** (a NAS share, say)? Use `- ./data:/data` and
`- ./keys:/keys` instead, and first run `mkdir -p data keys && sudo chown -R 1000:1000 data keys`: a folder Docker
makes by itself belongs to root, and the server stops with "Run: sudo chown -R 1000:1000 ./data, then restart".

Open `http://<your server>:8787`. The first time, it asks for the **setup code** from the server's log (in Dockge:
open the container's log and look for "setup code"; or set `PLENTY_SETUP_CODE`), so nobody else can claim your
server first. Then set up your household and your own passphrase (you're the first admin).

On each phone, install the **Plenty Connect app** from the Plenty F-Droid repo (add
`https://apps.plentysoftware.org/repo?fingerprint=DA44D65827E471D60B6237021C0DF362D208F990466E1C71A360FDCD469E2A87`
in your F-Droid client, or open [apps.plentysoftware.org](https://apps.plentysoftware.org/)) or from the
[releases](https://github.com/plentysoftware/plenty-connect/releases) marked "Android app", scan the QR code from the web
page's **Add a device**, then tap **Join all my apps**: every Plenty app on the phone joins as you, no more scanning.
You can still join one app on its own from its Settings → Plenty Connect.

Admins can make other people admins and give them a passphrase, and anyone who's an admin can sign in to the web page
with their name and passphrase, or by scanning its code with the Plenty Connect app.

Every option is in [docs/configuration.md](docs/configuration.md), with a hardened compose file; every route is in
[docs/api.md](docs/api.md).

Behind Cloudflare Tunnel, add `PLENTY_TRUST_PROXY: "cloudflare"` (behind your own reverse proxy, `"1"`), so the server
sees each visitor's real address for its wrong-passphrase limits and for telling home from away.

**The data key** (0.36.0): a new server makes it in `/keys/plenty-data-key`, apart from the data, so a copy of the data
alone can't be read. Set-up and Settings › Updates and backups say where it is. Keep a copy somewhere safe (a password
manager is good; `docker cp plenty-connect:/keys/plenty-data-key .`): without it nobody can read the data or its
backups. A server set up before 0.36.0 keeps its key in `keys.json` until you move it
([how](docs/configuration.md)); or set `PLENTY_DATA_KEY_FILE` to a key file of your own.

### Updating from the web page

To update with a button (on the web page's Settings, or in the Plenty Connect app), add the small updater container
to the same stack. It's [Watchtower](https://github.com/nicholas-fedor/watchtower), and it only updates containers
labelled for it. Plenty Connect asks it to pull the new image and restart; Plenty Connect itself never touches Docker.
Both read the same long random token from the stack's `.env` file (in Dockge, the **.env** box under the compose
file), so it never sits in the compose file itself: make one with `echo "PLENTY_UPDATE_TOKEN=$(openssl rand -hex 24)"`
and paste the line it prints there.

```yaml
services:
  plenty-connect:
    image: ghcr.io/plentysoftware/plenty-connect:latest
    container_name: plenty-connect
    restart: unless-stopped
    ports:
      - "8787:8787"
    environment:
      TZ: Australia/Brisbane
      PLENTY_REQUIRE_ENCRYPTION: "1"
      PLENTY_UPDATE_TOKEN: ${PLENTY_UPDATE_TOKEN}
    labels:
      com.centurylinklabs.watchtower.enable: "true"
    volumes:
      # keep the data where yours already is: ./data here, or plenty-data:/data on a new server (as above)
      - ./data:/data
    read_only: true
    tmpfs:
      - /tmp
    security_opt:
      - no-new-privileges:true
    cap_drop:
      - ALL

  plenty-updater:
    # pinned by version and digest (it holds Docker's socket): see docs/configuration.md to move it
    image: nickfedor/watchtower:1.25.1@sha256:9d46211c4dcdb089b8a7e5245feb4be86e5c7c8ea099c13366cbd73db46106b6
    container_name: plenty-updater
    restart: unless-stopped
    volumes:
      - /var/run/docker.sock:/var/run/docker.sock
    environment:
      WATCHTOWER_HTTP_API_ENDPOINTS: update
      WATCHTOWER_HTTP_API_TOKEN: ${PLENTY_UPDATE_TOKEN}
      WATCHTOWER_LABEL_ENABLE: "true"
      WATCHTOWER_CLEANUP: "true"
    labels:
      com.centurylinklabs.watchtower.enable: "false"
```

Without it, update the usual way: pull the newest image and restart (in Dockge: **Update**).

**Adding it to a server you already have running** (in Dockge: open the stack, **Edit**):

1. Make a token: run `echo "PLENTY_UPDATE_TOKEN=$(openssl rand -hex 24)"` and paste the line it prints into the
   stack's `.env` (in Dockge, the **.env** box).
2. Under `plenty-connect:` › `environment:`, add `PLENTY_UPDATE_TOKEN: ${PLENTY_UPDATE_TOKEN}`, lined up with the other
   environment lines.
3. Under `plenty-connect:`, at the same indent as `environment:`, add the `labels:` lines shown above.
4. Add the whole `plenty-updater:` block inside `services:`, 2 spaces in, lined up with `plenty-connect:`. It must go
   above anything else at the top level (like `networks:`).
5. Keep everything else you already had (your ports, data folder, `user:`, other settings) as it was.
6. **Save**, then **Update** (or `docker compose up -d` from the stack's folder). The web page's Settings › Update
   card should then say it's up to date. From then on, update from that card or the Connect app.

Indentation matters in compose files: each level is 2 more spaces, and tabs aren't allowed. If Dockge won't save, the
error usually points to a line that's indented one step too far or not far enough.

### Calendar links

Anyone can subscribe to one of your calendars (view only) with a link from Plenty Calendar: the calendar's Share
button, then **Link for any calendar app**. For the link to work away from home, set the server's **Away from home**
address (Settings on the web page) to one people outside your house can reach, like a domain behind Cloudflare Tunnel.

Every app works fully without a server; Plenty Connect is optional.

## Help

The full **[Plenty Connect guide](docs/guide.md)** covers everything step by step: setting it up, people and admins, passphrases, phones, sharing, backups, updates, Home Assistant, getting to it away from home and fixing problems. The usual questions:

<details>
<summary><b>What do I need to run it?</b></summary>

Any computer or NAS that runs Docker and stays on, such as an old laptop, a Proxmox mini PC, TrueNAS, Unraid or a Raspberry Pi 4 or newer; dedicated installs are coming. It's light: a little memory, and disk space for your things and backups.

</details>

<details>
<summary><b>How do I set it up the first time?</b></summary>

Start the container, open `http://<server>:8787`, and enter the **setup code** from the container's log. Then name your household and set your own passphrase: you're the first admin.

</details>

<details>
<summary><b>How do I add people and phones?</b></summary>

On the web page (or in the Plenty Connect app as an admin): **People › Add a person**, then **Add a device** for them. The new phone scans the QR code in the Plenty Connect app (or any Plenty app) within 15 minutes.

</details>

<details>
<summary><b>How do I make someone an admin?</b></summary>

Open them under **People** and turn on **Admin**. Admins can open the web page and change everything; someone always has to be an admin. Give them a passphrase there too, or they can sign in by scanning the web page's code with the Plenty Connect app.

</details>

<details>
<summary><b>Someone forgot their passphrase, or nobody can sign in</b></summary>

Any admin can set a new one: **People ›** the person **› Passphrase** (it signs them out of every browser). An admin who forgot their own can set a new one in the Plenty Connect app (**Run the server › Your passphrase**): the phone proves it's them. **Nobody can sign in?** On the server, run `docker exec plenty-connect touch /data/reset-passphrase`. Within a minute the log shows a one-time **RECOVERY CODE**: on the sign-in page, tap **Forgot your passphrase?** and use it to set a new passphrase (and turn two-step sign-in off, if you've lost your phone).

</details>

<details>
<summary><b>What is two-step sign-in?</b></summary>

A yes on your phone when you sign in to the web page, like GitHub: the page shows a number, and you tap the same one in the Plenty Connect app. Turn it on under **Settings › Sign-in and security**. It's off until you do, and then asks away from home (https) but not at home (http) unless you tick that too. Only the web page uses it: phones keep syncing as they are.

</details>

<details>
<summary><b>I lost a phone</b></summary>

On the web page, **People ›** the person **›** that phone **› Remove from the server**. Every Plenty app on it stops syncing straight away. What it already synced stays on the server, ready for the new phone.

</details>

<details>
<summary><b>How do I back it up, and put a backup back?</b></summary>

It backs itself up every night, kept as long as you choose (**Backups**). Tap a backup to put the server back to that night (changes since are set aside, not deleted). **Also keep `data/keys.json` safe**, somewhere off the server: without it, the data and backups can't be read.

</details>

<details>
<summary><b>How do I update it?</b></summary>

With the updater container added (see the README), tap **Update** on the web page's Settings or in the Plenty Connect app. Without it: pull the newest image and restart (Dockge: **Update**).

</details>

<details>
<summary><b>How do phones reach it away from home?</b></summary>

Give it an **away address** (Settings): a Cloudflare Tunnel, your own reverse proxy with a certificate, or Tailscale. Phones try home first, then away. Behind Cloudflare, set `PLENTY_TRUST_PROXY: "cloudflare"`; behind your own proxy, `"1"`. A proxy on another machine at home also needs its address in `PLENTY_TRUSTED_PROXIES`.

</details>

<details>
<summary><b>How do I connect Home Assistant?</b></summary>

In Home Assistant, make a long-lived access token (your profile › Security). On the web page or Connect app, **Home Assistant › Connect Home Assistant**, with its address and the token. Then choose who gets its to-do lists and calendars.

</details>

<details>
<summary><b>Can Plenty apps use my lights and scenes?</b></summary>

Only what an admin ticks. On the **Home Assistant** tab, tick the scenes, lights and scripts people may use (switches only if you tick them too), and give Home Assistant to the people who should have it. Plenty Clock can then start a scene when an alarm rings. Tip: set up a few scenes in Home Assistant, like "Wake up" and "Bedtime", and tick those.

</details>

Still stuck? [Open an issue](https://github.com/plentysoftware/plenty-connect/issues/new) or email [support@plentysoftware.org](mailto:support@plentysoftware.org).

## Develop

- **The server** is in [`server/`](server), in Rust (`cd server && cargo build`, then `cargo test`). It serves the web
  page from [`public/`](public): HTML, CSS and JavaScript, no outside code. The old Node server left `main` in 0.35.0
  (it's on the branch `old/node-and-kotlin`); its image `:node` stays the way back.
- **The tests** are black-box: after `cd server && cargo build`, `npm test` runs them against the Rust server's test
  mode (Node 22.13 or newer, no npm packages); with `PLENTY_TEST_URL` set, against a server started separately
  (`PLENTY_TEST_FIXTURES=1 server/target/debug/plenty-connect test-server 18990`). [docs/protocol.md](docs/protocol.md) is what the apps and the
  server agree on, including the encrypted link.
- **The phone app** is in [`app/`](app), in Rust on [Plenty Core](https://github.com/plentysoftware/plenty-core) (the
  `app/plenty-core` submodule): `cd app/crates/app && cargo test`, and for a phone `cargo ndk --platform 26 -t arm64-v8a
  -o jniLibs build --release`, then `app/android/gradlew -p app/android assembleDebug`. Slint comes from Plenty Core's
  `app/plenty-core/tools/slint.sh`. The Kotlin app it replaced left `main` in 0.35.0 (branch `old/node-and-kotlin`).
- **Releases:** the server's version is raised in `server/Cargo.toml` only (the server reads it when it's built);
  pushing the `v<version>` tag makes a server release and image, once the tag matches it, the Server checks pass and
  the built image reports that version. The app's release is tagged `android-v<version>`, which the F-Droid repo picks
  up. Both always share one version number.

## Credits

Parts of the sync, address and file handling come from [Restock server](https://github.com/plentysoftware/restock-server).

Country maps: [go-pmtiles](https://github.com/protomaps/go-pmtiles) (BSD-3-Clause) and the Noto Sans label fonts from [Protomaps' basemaps-assets](https://github.com/protomaps/basemaps-assets) (OFL-1.1); map data © OpenStreetMap contributors (ODbL), via [Protomaps](https://protomaps.com); countries' cells from [country-boundaries](https://github.com/westnordost/country-boundaries-rust) (Apache-2.0).

## Part of Plenty Apps

<p align="center"><a href="https://plentysoftware.org/apps/"><img src="https://plentysoftware.org/apps/brand/plenty-apps-logo.svg" width="300" alt="Plenty Apps"></a></p>

<p align="center">A family of free, open-source, local-first Android apps. Private by design, open for anyone to
check, and built to keep working for years without anyone's cloud.</p>

<p align="center"><a href="https://plentysoftware.org/apps/talk/"><img src="https://plentysoftware.org/apps/brand/icons/talk.svg" width="52" alt="Plenty Talk" title="Plenty Talk"></a> <a href="https://plentysoftware.org/apps/phone/"><img src="https://plentysoftware.org/apps/brand/icons/phone.svg" width="52" alt="Plenty Phone" title="Plenty Phone"></a> <a href="https://plentysoftware.org/apps/messages/"><img src="https://plentysoftware.org/apps/brand/icons/messages.svg" width="52" alt="Plenty Messages" title="Plenty Messages"></a> <a href="https://plentysoftware.org/apps/contacts/"><img src="https://plentysoftware.org/apps/brand/icons/contacts.svg" width="52" alt="Plenty Contacts" title="Plenty Contacts"></a> <a href="https://plentysoftware.org/apps/calendar/"><img src="https://plentysoftware.org/apps/brand/icons/calendar.svg" width="52" alt="Plenty Calendar" title="Plenty Calendar"></a> <a href="https://plentysoftware.org/apps/notes/"><img src="https://plentysoftware.org/apps/brand/icons/notes.svg" width="52" alt="Plenty Notes" title="Plenty Notes"></a> <a href="https://plentysoftware.org/apps/to-do/"><img src="https://plentysoftware.org/apps/brand/icons/to-do.svg" width="52" alt="Plenty To Do" title="Plenty To Do"></a> <a href="https://plentysoftware.org/apps/clock/"><img src="https://plentysoftware.org/apps/brand/icons/clock.svg" width="52" alt="Plenty Clock" title="Plenty Clock"></a> <a href="https://plentysoftware.org/apps/calculator/"><img src="https://plentysoftware.org/apps/brand/icons/calculator.svg" width="52" alt="Plenty Calculator" title="Plenty Calculator"></a> <a href="https://plentysoftware.org/apps/voice-recorder/"><img src="https://plentysoftware.org/apps/brand/icons/voice-recorder.svg" width="52" alt="Plenty Voice Recorder" title="Plenty Voice Recorder"></a> <a href="https://plentysoftware.org/apps/wallet/"><img src="https://plentysoftware.org/apps/brand/icons/wallet.svg" width="52" alt="Plenty Wallet" title="Plenty Wallet"></a> <a href="https://plentysoftware.org/apps/music/"><img src="https://plentysoftware.org/apps/brand/icons/music.svg" width="52" alt="Plenty Music" title="Plenty Music"></a> <a href="https://plentysoftware.org/apps/recipes/"><img src="https://plentysoftware.org/apps/brand/icons/recipes.svg" width="52" alt="Plenty Recipes" title="Plenty Recipes"></a> <a href="https://plentysoftware.org/apps/files/"><img src="https://plentysoftware.org/apps/brand/icons/files.svg" width="52" alt="Plenty Files" title="Plenty Files"></a> <a href="https://plentysoftware.org/apps/weather/"><img src="https://plentysoftware.org/apps/brand/icons/weather.svg" width="52" alt="Plenty Weather" title="Plenty Weather"></a> <a href="https://plentysoftware.org/apps/warranty/"><img src="https://plentysoftware.org/apps/brand/icons/warranty.svg" width="52" alt="Plenty Warranty" title="Plenty Warranty"></a> <a href="https://plentysoftware.org/apps/gallery/"><img src="https://plentysoftware.org/apps/brand/icons/gallery.svg" width="52" alt="Plenty Gallery" title="Plenty Gallery"></a> <a href="https://plentysoftware.org/apps/mail/"><img src="https://plentysoftware.org/apps/brand/icons/mail.svg" width="52" alt="Plenty Mail" title="Plenty Mail"></a> <a href="https://plentysoftware.org/apps/maps/"><img src="https://plentysoftware.org/apps/brand/icons/maps.svg" width="52" alt="Plenty Maps" title="Plenty Maps"></a> <a href="https://plentysoftware.org/apps/plants/"><img src="https://plentysoftware.org/apps/brand/icons/plants.svg" width="52" alt="Plenty Plants" title="Plenty Plants"></a> <a href="https://plentysoftware.org/apps/camera/"><img src="https://plentysoftware.org/apps/brand/icons/camera.svg" width="52" alt="Plenty Camera" title="Plenty Camera"></a> <a href="https://plentysoftware.org/apps/budget/"><img src="https://plentysoftware.org/apps/brand/icons/budget.svg" width="52" alt="Plenty Budget" title="Plenty Budget"></a></p>

<p align="center"><a href="https://plentysoftware.org/apps/">See all the apps</a> · <a href="https://github.com/plentysoftware/plenty-apps">The shared code</a></p>

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).
