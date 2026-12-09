# Plenty Connect: status

## Version

0.21.1 (beta), December 2026 (server and app). Restock inside it is 1.1.0 (`vendor/restock/README.md` says how to move it on).

## What it does now

The household's own sync server and its phone app: people, devices, every Plenty app's collections, sharing, Recently deleted, backups, Files parcels, calendar links, public links, Home Assistant for apps, Jellyfin household accounts, Restock, and the web page.

## Recent

- 0.21.1: Restock's passphrase can be reset from its Settings.
- 0.21.0: the web page's side menu with only the apps that are on; app switches (`src/apps.mjs`); private things never shown; public links (`src/publiclinks.mjs`, `public/link.js`); Restock inside (`src/restock.mjs`, `public/restock.js`); Price Tracker's `pricetracker` collection; the phone app has Apps, Public link and Restock pages.
- 0.20.3: Plenty Budget, parcel limits, plain words for refusals.

## Held (waiting for Declan's go)

- Join once skips apps past 12: `/api/v1/join-codes` keeps only the first 12 (`.slice(0, 12)`), so Gallery, Plants, Mail, Weather and Price Tracker said "no code". Raise the cap, test with 20 apps.
- Restock joins with the rest: the Plenty Connect app's join list offers Restock too (a family door in Restock, its id in `PlentyApps`). Restock's own server option stays as it is.
- Restock showed "Couldn't find the household's other phones" (9 Dec): check with the Restock join.
- Shared sealing holds exports under `PlentyFiles.BIG` (64 MB) in memory: Voice Recorder's 43 MB locked export runs out of memory. Stream anything over about 8 MB.
- Family audit and unifying plan (9 Dec): code, screens, encryption, websites, F-Droid, READMEs.

- Talk's Plenty-to-Plenty messaging and duplicate-contacts tidy-up (later rounds).
- Price Tracker on the website and F-Droid: once Price Tracker 0.1.0 is out.

## Known issues

- None known.

## Click-test first

- The side menu, turning an app off and on, and a public link opened on another phone.
- Moving Restock in, then a phone syncing without joining again.

## Lists from app chats

- Price Tracker: tell its chat to move to the new shared code and turn its Household check on.
- Restock: the handover asks it to take in `vendor/restock/build/host.patch` and the tools build.
- Every app: 403 `app-off` should show the server's words and keep what's waiting to be sent.
- Maps (7 Dec): household check, Maps debug build (a place doubled after leave and rejoin). Held until Maps follows up.
