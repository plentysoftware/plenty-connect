# The Plenty Connect API

Every route, who may use it, and what it does. The wire format, signing and the encrypted link are in
[protocol.md](protocol.md). All answers are JSON unless they are a file; errors are `{ "error": code, "message": text }`.

| Method | Path | Who | What |
|---|---|---|---|
| GET | `/api/v1/health` | Anyone | Is the server running, and its version. |
| GET | `/api/v1/box` | Anyone | The server's key for the encrypted link, and its fingerprint. |
| GET | `/api/v1/about` | Anyone | Name, version, server id, whether it is set up. |
| POST | `/api/v1/setup` | Anyone | First set-up: needs the setup code from the log. |
| POST | `/api/v1/web/login` | Anyone | An admin signs in with their name and passphrase (slowed down after wrong tries). With two-step sign-in asking, the answer is `{ twoStep: { id, poll, number, phones, expires } }` instead of a session. |
| POST | `/api/v1/web/login/wait` | Anyone with the poll key | `{ id, poll }`: waiting, the session once the Plenty Connect app said yes, 403 if it said no, 410 when it ran out. |
| POST | `/api/v1/web/login/cancel` | Anyone with the poll key | Stops waiting. |
| GET | `/api/v1/two-step` | A Plenty Connect app (signed) | Its person's sign-ins waiting for a yes: `{ id, choices: [3 numbers], browser, home, address, asked, expires }`. |
| POST | `/api/v1/two-step/<id>` | A Plenty Connect app (signed) | `{ number }` (the right one signs the page in; another blocks it) or `{ no: true }`. |
| POST | `/api/v1/recover` | Anyone with the recovery code | `{ recoveryCode, name, passphrase, twoStepOff }`: after `touch /data/reset-passphrase`, sets a new passphrase and makes that person an admin. |
| PUT | `/api/v1/web/two-step` | Admins | `{ on, away, home }`: two-step sign-in for this page. Turning it on needs a Plenty Connect app of your own. |
| POST | `/api/v1/web/qr` | Anyone at home (or anywhere, if an admin turned that on) | A sign-in QR code for this page, and the poll key only this page holds. |
| POST | `/api/v1/web/qr/([A-Za-z0-9_-]{12})` | Anyone with the poll key | Waiting, or the session once an admin's phone said yes. |
| POST | `/api/v1/qr/peek` | An admin's phone (signed) | What's asking to sign in (browser, at home or not, address), shown before saying yes. |
| POST | `/api/v1/qr/approve` | An admin's phone (signed) | Say yes to a sign-in QR code it scanned. |
| PUT | `/api/v1/web/signin-away` | The web page (signed in) | Allow signing in with a phone from away from home (`{ on }`). |
| POST | `/api/v1/join` | Anyone | Join with a code from a QR code. 0.22.0: Restock (`device.app` `org.plentysoftware.restock`) gets `restock: { code }` too, a one-time code for the Restock inside, tied to its device (403 `app-off` while Restock is off; 0.30.0: an undecided Restock is switched on by joining). |
| POST | `/api/v1/join/preview` | Anyone | Before joining: the household and who the code is for (the name is filled in and locked), without using the code. |
| GET | `/api/v1/hello` | A joined phone (signed) | Who am I, the household, addresses, settings, and what this app can take back from an old install or phone. 0.20.0: `features` (see protocol.md). 0.20.3: `limits.parcels`. 0.36.4: `limits.brake: { min, share, windowMinutes }`, the admin's delete-brake limits, so a phone's own brake stops where the server's does. |
| GET | `/api/v1/sync` | A joined phone (signed) | GET: changes since a revision. POST: send changes. |
| POST | `/api/v1/sync` | A joined phone (signed) | GET: changes since a revision. POST: send changes. |
| POST | `/api/v1/live` | A joined phone (signed) | 0.32.0, `live` in hello.features: `{since, c: [collections]}`; answers as soon as something the person can see changes there (or after about 25 seconds with nothing) with `{changed: [collections], nudges: [{id, data}], cursor}`. One waiting poll per device. |
| PUT | `/api/v1/files` | A joined phone (signed, raw bytes) | Upload a picture or attachment (stored encrypted, by sha256). |
| GET | `/api/v1/files/([A-Za-z0-9_-]{43})` | A joined phone (signed): whoever sent it, or someone who can see a record that uses it | Download a picture or attachment by its sha256. Up to 48 MiB whole; any size with `?offset=&length=` (up to 8 MiB a part, 0.12). |
| GET | `/api/v1/files/([A-Za-z0-9_-]{43})/info` | The same | `{ hash, size, type, piece }`, before getting a big file in parts (0.12). |
| POST | `/api/v1/uploads` | A joined phone (signed) | Start sending a big file `{ size, sha, type }` -> `{ id, offset, size, piece }`, or `{ done, hash }` if the server has it already (0.12). |
| GET | `/api/v1/uploads/(up_[A-Za-z0-9_-]{16})` | The phone that started it | How far it got `{ id, offset, size, piece }` (0.12). |
| PUT | `/api/v1/uploads/(up_[A-Za-z0-9_-]{16})` | The phone that started it (signed, raw bytes) | One piece `?offset=` -> `{ offset, done }`, and `hash` when the last piece is in (0.12). |
| GET | `/api/v1/web/deleted` | Admin (web or phone) | Recently deleted: everything deleted in the last 30 days that has a kept copy, newest first (0.11.1). |
| POST | `/api/v1/web/deleted/restore` | Admin (web or phone) | Put back `{ c, id }`: as its owner, shared as it was; its calendar, list or folder comes back first if that went too, and what was deleted with a calendar, list or folder comes back in it. |
| GET | `/api/v1/web/activity` | Admin (web or phone) | 0.35.3 (`activity-log`): the activity log, newest first. Query: `person`, `device`, `app`, `since`, `until` (ms), `q` (every word, any case), `before` (the last line's `id`) and `limit` (1 to 200, 50 by default). `{ items: [{ id, at, kind, text, people: [{ id, name }], device, app }], more, next, total, days, people, devices, apps }`: each line in plain words with today's names; the last three are the filters' choices. Only what the log holds (ids and counts), never anyone's data. |
| GET | `/api/v1/music/finds` | A joined phone (signed) | This person's song finds `{ finds: [{ title, artist, album, year, isrc, at, by, cover }] }`, newest first (0.12). |
| POST | `/api/v1/music/finds/remove` | A joined phone (signed) | Remove this person's finds `{ finds: [{ at, title }] }` (0.12). |
| POST | `/api/v1/move` | A joined phone (signed) | Take your things back from an old install or phone: moves a record onto this app's own name (0.11, see protocol.md). |
| POST | `/api/v1/join-codes` | A joined phone (signed) | Join once: a code for each other Plenty app on the phone (Restock too), joining as the same person. |
| GET | `/api/v1/mine/deleted` | A joined phone (signed) | 0.22.0: what this person deleted in the last 30 days (only their own). |
| POST | `/api/v1/mine/deleted/restore` | A joined phone (signed) | 0.22.0: put one of their own things back: `{ c, id }`. |
| GET, POST | `/api/v1/mine/download/<kind>` | A joined phone (signed) | 0.22.0: their own things (`all`: everything in one .zip); POST with `{ password }` for a locked one. |
| POST | `/api/v1/leave` | A joined phone (signed) | This app leaves the server; with all: true, every Plenty app on this phone (the Connect app's Remove this phone only, 0.36.8): the person stays, with their other phones, data, role, passphrase and codes. With everywhere: true (and deleteData), the person leaves the server altogether: every phone of theirs comes off, their admin role, passphrase, codes and waiting links go, and the last admin is refused with 409 `last-admin`. |
| POST | `/api/v1/web/logout` | The web page (signed in) | Web page: logout |
| GET | `/api/v1/web/overview` | The web page (signed in) | The household at a glance. 0.20.0: `using: { coll: [{ name, person, app }] }` (devices that sync each kind), `storage` with `phoneBackups`, `parcels` and `maps`. 0.36.7: `made`, when the household was set up (ms), for Settings › Set-up, rerun. |
| POST | `/api/v1/web/invite` | The web page (signed in) | Web page: invite |
| PUT | `/api/v1/web/addresses` | The web page (signed in) | Web page: addresses |
| PATCH | `/api/v1/web/phones/(dev_[A-Za-z0-9_-]{12})` | The web page (signed in) | Rename or remove one app's join (the People tab works on whole devices). |
| DELETE | `/api/v1/web/phones/(dev_[A-Za-z0-9_-]{12})` | The web page (signed in) | Rename or remove one app's join (the People tab works on whole devices). |
| POST | `/api/v1/web/people` | The web page (signed in) | Add a person (they get Home Assistant if new people do). |
| GET | `/api/v1/web/users` | The web page (signed in) | Everyone, each of their devices once, and the Plenty apps on each (version, last sync), and whether they have Home Assistant. 0.20.0: `shareLinks`, `mailBackups: [{ id, phone, at, accounts }]`, `music: { links, requests }`, `parcels: { waiting, waitingBytes, sent, sentBytes }`. |
| PATCH | `/api/v1/web/devices/(dev_[A-Za-z0-9_-]{12})` | The web page (signed in) | Rename (PATCH) or remove (DELETE) a whole device: every Plenty app on it. |
| DELETE | `/api/v1/web/devices/(dev_[A-Za-z0-9_-]{12})` | The web page (signed in) | Rename (PATCH) or remove (DELETE) a whole device: every Plenty app on it. |
| POST | `/api/v1/web/items/([a-z]+)` | The web page (signed in) | Make one of the household's things: a calendar, note, to-do list or family contact, owned by the household. |
| GET | `/api/v1/web/items/([a-z]+)/([A-Za-z0-9_.:-]{1,128})` | The web page (signed in) | Read, change (and re-share) or delete one of the household's things. A calendar takes its events with it; a list its to-dos. |
| PATCH | `/api/v1/web/items/([a-z]+)/([A-Za-z0-9_.:-]{1,128})` | The web page (signed in) | Read, change (and re-share) or delete one of the household's things. A calendar takes its events with it; a list its to-dos. |
| DELETE | `/api/v1/web/items/([a-z]+)/([A-Za-z0-9_.:-]{1,128})` | The web page (signed in) | Read, change (and re-share) or delete one of the household's things. A calendar takes its events with it; a list its to-dos. |
| GET | `/api/v1/web/shares` | The web page (signed in) | The share choices, in the same words everywhere, and the people who can be picked. |
| PATCH | `/api/v1/web/people/(per_[A-Za-z0-9_-]{8})` | The web page (signed in) | Rename someone, make them an admin or not (never the last one), set their passphrase. 0.20.0: `shareLinks: false` stops them making view-only calendar links (and turns theirs off). 0.31.0: `storageGb` (0 to 100000, 0 for no limit, `null` for the server's own); `GET /api/v1/web/users` gives each person's `storage: { used, limit, ownGb }`. |
| DELETE | `/api/v1/web/people/(per_[A-Za-z0-9_-]{8})` | The web page (signed in) | Take someone off the server, with their phones and everything they own (download it first if wanted). |
| POST | `/api/v1/web/passphrase` | The web page (signed in) | Change your own passphrase (needs the current one in a browser). |
| GET | `/api/v1/history/([a-z]+)/([A-Za-z0-9_.:-]{1,128})` | A joined phone (signed) | Old versions of a record it can see (notes, and anything a later change replaced). 0.20.0: each version also has `byName` (the person, or "the web page", "Home Assistant", "a calendar link"), `deviceName` and `app`; `by` is as before. |
| PUT | `/api/v1/backups` | A joined phone (signed, raw bytes) | This phone's own backup files. |
| GET | `/api/v1/backups` | A joined phone (signed) | This phone's own backup files. |
| GET | `/api/v1/backups/(bak_[A-Za-z0-9_-]{12})` | A joined phone (signed) | This phone's own backup files. 0.31.0: 409 `use-file` with `file` for a backup kept as a file. |
| POST | `/api/v1/backups/file` | A joined phone (signed) | 0.31.0 (`backup-any-size`): keep a file already sent (`{ app, name, hash }`) as a backup of any size. |
| GET | `/api/v1/maps` | A joined phone (signed) | Offline map regions kept on the server. |
| GET | `/api/v1/maps/([^/]+)` | A joined phone (signed, streamed down) | Offline map regions kept on the server. |
| PUT | `/api/v1/maps/([^/]+)` | A joined phone (streamed up, checked by sha256) | Offline map regions kept on the server. |
| POST | `/api/v1/ha/calendar` | A joined phone (signed) | Add, change or delete an event in a Home Assistant calendar that allows it (people with Home Assistant only). |
| POST | `/api/v1/links/refresh` | A joined phone (signed) | Fetch calendar links again now. |
| GET | `/api/v1/music/config` | A joined phone (signed) | Plenty Music: whether requests are set up (and need approval, allow whole artists), and the household's Music Assistant (`null` for someone an admin hasn't given it, 0.20.0). |
| POST | `/api/v1/music/requests` | A joined phone (signed) | Plenty Music: request a song (its single, else its album), an album, or everything by an artist from Lidarr. |
| GET | `/api/v1/music/requests` | A joined phone (signed) | Plenty Music: this person's requests and where they're at. 0.31.0: `ready` with `readyAt` once Lidarr has it all. |
| POST | `/api/v1/music/links` | A joined phone (signed) | Plenty Music: "open in" links for a song found with Listen (Odesli, one key for the household, cached a week). |
| POST | `/api/v1/music/finds` | A joined phone (signed) | Plenty Music: save a song found with Listen to this person's finds. |
| GET | `/api/v1/plants/sensors` | A joined phone (signed) | Plenty Plants: the household's Home Assistant soil moisture sensors `{ sensors: [{ entity, name, value }] }` (device_class moisture, in %), for people allowed Home Assistant; an empty list without Home Assistant (0.16). |
| POST | `/api/v1/plants/identify` | A joined phone (signed) | Plenty Plants: `{ images: [base64 JPEG, up to 5], organs: [] }` → `{ results: [{ scientific, common, family, score }] }` through the household's Pl@ntNet key; 404 when none is set (0.16). |
| POST | `/api/v1/plants/ai` | A joined phone (signed) | Plenty Plants: `{ prompt, image? }` → `{ text }` from the household's own AI (Ollama); 404 when none is set (0.16). |
| GET | `/api/v1/web/plants` | The web page (signed in) | Plants tab: whether identify and the AI are set up, and whether Home Assistant is connected. |
| PUT | `/api/v1/web/plants/identify` | The web page (signed in) | `{ plantnetKey }` sets the household's Pl@ntNet key (sealed on disk, never sent to a phone); empty takes it off. |
| PUT | `/api/v1/web/plants/ai` | The web page (signed in) | `{ url, model, key? }` checks the AI has the model and keeps it; an empty url takes it off. |
| GET | `/api/v1/web/music` | The web page (signed in) | Music tab: Lidarr, Music Assistant, Odesli and the requests. |
| PUT | `/api/v1/web/music/lidarr` | The web page (signed in) | Connect Lidarr (address and API key, sealed on disk; never sent to phones). |
| PUT | `/api/v1/web/music/assistant` | The web page (signed in) | Share Music Assistant (address and token) with the household. |
| PATCH | `/api/v1/web/music` | The web page (signed in) | Root folder, profiles, approval, whole-artist requests, Odesli key. 0.20.0: `maAccess: { everyone, people: [ids] }`, who gets Music Assistant's address and token on their phone (everyone until an admin picks); the Music tab's `musicAssistant.access` says who. |
| DELETE | `/api/v1/web/music/(lidarr\|assistant)` | The web page (signed in) | Disconnect Lidarr, or stop sharing Music Assistant. |
| POST | `/api/v1/web/music/requests/(req_[A-Za-z0-9_-]{8})/(approve\|refuse)` | The web page (signed in) | Approve or refuse a waiting request. |
| GET | `/api/v1/web/backups` | The web page (signed in) | Web page: backups |
| POST | `/api/v1/web/backups` | The web page (signed in) | Web page: backups |
| POST | `/api/v1/web/backups/restore` | The web page (signed in) | Web page: restore |
| PUT | `/api/v1/web/backups` | The web page (signed in) | Web page: backups |
| GET | `/api/v1/web/ha` | The web page (signed in) | Home Assistant: status (GET), connect (PUT), lists, calendars and who gets it (PATCH access), disconnect (DELETE). |
| PUT | `/api/v1/web/ha` | The web page (signed in) | Home Assistant: status (GET), connect (PUT), lists, calendars and who gets it (PATCH access), disconnect (DELETE). |
| PATCH | `/api/v1/web/ha` | The web page (signed in) | Home Assistant: status (GET), connect (PUT), lists, calendars and who gets it (PATCH access), disconnect (DELETE). |
| POST | `/api/v1/web/ha/sync` | The web page (signed in) | Web page: ha sync |
| DELETE | `/api/v1/web/ha` | The web page (signed in) | Home Assistant: status (GET), connect (PUT), lists, calendars and who gets it (PATCH access), disconnect (DELETE). |
| POST | `/api/v1/web/links` | The web page (signed in) | Web page: links |
| GET | `/api/v1/web/links` | The web page (signed in) | Web page: links |
| POST | `/api/v1/web/links/(cal_[A-Za-z0-9_-]{12})/refresh` | The web page (signed in) | Check a calendar link now, or change how often it's checked. |
| PATCH | `/api/v1/web/links/(cal_[A-Za-z0-9_-]{12})` | The web page (signed in) | Web page: (cal_[A-Za-z0-9_-]{12}) |
| DELETE | `/api/v1/web/links/(cal_[A-Za-z0-9_-]{12})` | The web page (signed in) | Stop showing a calendar link: the calendar and its events go from every phone. |
| GET | `/api/v1/web/maps` | The web page (signed in) | Web page: maps |
| PUT | `/api/v1/web/maps` | The web page (signed in) | Web page: maps |
| PUT | `/api/v1/web/maps/([^/]+)` | The web page (signed in, streamed up) | Add a map region from the web page or the app (a .mwm file from Plenty Maps or CoMaps). |
| DELETE | `/api/v1/web/maps/([^/]+)` | The web page (signed in) | Web page: maps |
| GET | `/api/v1/web/list/([a-z][a-z-]*)` | The web page (signed in) | One kind of data, by name and who has it (never its contents). 0.20.0: notes by name (no folder or ".md", shortened at a word) with `files: [{ name, hash, size, type }]` (`hash` null for a locked note's) and `templates` (how many, never listed); recordings with `format`, `seconds`, `hasTranscript`, `markers` (never `place`); Clock's things with `sub` (settings records left out); settings with their app; to-dos with `shopping`, `done`, `listId`; recipes with `nutrition`; calendars with `feed`. |
| GET | `/api/v1/web/download/([a-z][a-z-]*)` | The web page (signed in) | One kind of data as a file (`?person=`); 0.20.0: `all` is every kind in one .zip. `mailsettings` is never downloaded (404). 0.20.3: `budget` is a `.json` file with the ids Budget uses, or a `.zip` with `budget.json` and `receipt-photos/` when receipts have photos. |
| POST | `/api/v1/web/download/([a-z][a-z-]*)` | The web page (signed in) | The same with `{ person, password }`: an AES-256 encrypted .zip. |
| POST | `/api/v1/web/delete/preview` | The web page (signed in) | 0.35.5 (`delete-kept`): exactly what a delete would take, nothing changed. `{ colls: [..], ids?: [..], whose?: "mine" \| "household" }` (whole kinds of yours, or the household's; or up to 1000 single things of one kind, yours or the household's). `{ kinds: [{ c, name, count, asked }], total, confirm }`: `asked: false` for what goes because it's inside something asked for (a calendar's events); `confirm` is `"DELETE"` for whole kinds, `null` for single things. 403 `not-owner` for another person's thing; 404 `not-found` for an unknown kind or a thing no longer there. |
| POST | `/api/v1/web/delete` | The web page (signed in) | 0.35.5: the same body with `where: "connect" \| "everywhere"`, and `confirm: "DELETE"` for whole kinds (400 `confirm` without it, 400 `where` without a choice). **everywhere:** an ordinary delete phones hear of at their next sync (into the app's bin where it has one); containers take what's in them. **connect:** the records go from the server (Recently deleted for 30 days) but phones keep theirs: the delete is sent only to a phone that asks with `kept=1` (as `gone: "kept"`), and any later send of one of them is answered `{ ok: true, rev, dropped: true }` and not stored, until it's put back. `{ ok, deleted, where, kinds }`. Logged as `data-deleted`. |
| GET | `/api/v1/people` | A joined phone (signed) | 0.20.0, Plenty Files and Plenty Gallery: `{ people: [{ id, name, devices: [{ id, key, app }] }] }`: everyone on the server; `devices` only those with an inbox key. `app` is the name the device gave its key: `files` (Plenty Files) and `gallery` (Plenty Gallery) so far. Each app keeps only the devices with its own name. |
| PUT | `/api/v1/inbox-key` | A joined phone (signed) | 0.20.0: `{ key, app }` this device's inbox key (P-256 SPKI, base64url), replacing any earlier one; gone when the device is removed or leaves. `app` is any name (cut to 40 characters, then only lower-case letters, digits and dots kept; `files` if left out). |
| POST | `/api/v1/parcels` | A joined phone (signed) | 0.20.0: `{ to, keys: { deviceId: wrappedKey }, name, size, sha256 }` → `{ id, expires }`. 0.20.3: add `sameBodyAs: <the id of one of your own waiting parcels with the same size and sha256>` and the sealed bytes are kept once for all of them: nothing to upload when the answer has `uploaded: true`, and the bytes go when the last parcel does (409 `body-gone` when that earlier one has gone: send this one with its own body). What you have waiting counts a shared body once; what waits for each person still counts for them. `keys` only for `to`'s devices with an inbox key (else 400). Over the biggest parcel, or what may wait for them or from you: 413 with words to show; past your space: 507. 60 an hour. |
| PUT | `/api/v1/parcels/(pcl_…)/body` | The sending device (streamed up, signed by `X-Content-SHA256`) | 0.20.0: the sealed bytes, once. Must be exactly `size` bytes with that SHA-256, else 400 and nothing is kept; again: 409. |
| GET | `/api/v1/parcels/limits` | A joined phone (signed) | 0.20.3: `{ maxBytes, perPersonBytes }` (what the web page's Sending files sets), so an app can say no before it seals a big send. |
| GET | `/api/v1/parcels` | A joined phone (signed) | 0.20.0: `{ parcels: [{ id, from, fromName, size, sent, expires, key, name }] }`: uploaded ones for this person that have a key for this device. |
| GET | `/api/v1/parcels/(pcl_…)/body` | The recipient's devices (signed, streamed down, not boxed) | 0.20.0: the sealed bytes (`X-Content-SHA256` says their hash). The same 404 for anyone else. |
| DELETE | `/api/v1/parcels/(pcl_…)` | The recipient, or the sender (signed) | 0.20.0: picked up, turned down or cancelled. Parcels also go 7 days after they're sent (unfinished uploads after a day). |
| GET | `/api/v1/web/parcels` | The web page (signed in) | 0.20.0: `{ limits: { maxBytes, perPersonBytes } }` (2 GB, 10 GB to start). |
| PUT | `/api/v1/web/parcels` | The web page (signed in) | 0.20.0: change them (1 MB to 1024 GB; the biggest no more than what may wait). |
| GET | `/api/v1/ha/entities?domains=light,scene,script,switch` | A joined phone (signed), people with Home Assistant | 0.20.0, Plenty Clock: `{ entities: [{ entity, name, domain }] }`: only what an admin ticked, of the domains asked for (any other domain: 400). 409 `ha-off` without Home Assistant, 403 `ha-access` without access. |
| POST | `/api/v1/ha/service` | The same | 0.20.0: `{ domain, service, data: { entity_id, brightness_pct?, transition? } }`. `turn_on` (or `turn_off`, not for scenes) on one ticked light, scene, script or switch; lights may add `brightness_pct` (whole number 0–100) and `transition` (0–7200 s). Anything else: 400; not ticked: 403 `not-allowed`. 30 a minute per person. |
| POST | `/api/v1/ha/event` | The same | 0.20.0: `{ type: "plenty_…", data: { flat strings, numbers, booleans } }`, under 2 KB (413). The server sets `person` to the person's name. 30 a minute per person (with service). |
| POST | `/api/v1/ha/tag` | The same | 0.34.0, `ha-tags` in hello.features: `{ tag }`, passed on to Home Assistant as a tag scan (`tag_scanned` with `tag_id`, `person`, `device`). Only when an admin ticked Allow tag scans (`PATCH /api/v1/web/ha { tags }`), else 403 `ha-tags-off`. `/api/ha/tag` is the same call. 30 a minute per person (with service and event). |
| GET | `/api/v1/web/ha/entities` | The web page (signed in) | 0.20.0: Home Assistant's lights, scenes, scripts and switches, each with `on` (ticked for apps). Tick with `PATCH /api/v1/web/ha { control: { "<entity>": true \| false } }`; `GET /api/v1/web/ha` says `control: [ticked entities]`. |
| GET | `/api/v1/music/accounts` | A joined phone (signed) | 0.20.0, Plenty Music: `{ accounts: [{ id, kind, name, url, awayUrl, me: { id, name } \| null, users: [{ id, name }], selfPick, quickConnect }] }`. `users`: only users nobody has, only while `selfPick` is on and `me` is null. Empty list when none is set up. Never the key. |
| POST | `/api/v1/music/accounts/link` | A joined phone (signed) | 0.20.0: `{ account, code, userId? }` → `{ ok, user }`. Uses `me`; otherwise claims `userId` (with `selfPick` on and nobody else having it), then approves the Quick Connect code for that user with the admin key. 403 `not-linked` / `taken` / `quick-connect-off`; 409 `no-quick-connect` (Emby) or `quick-connect-failed` (Jellyfin wouldn't approve it with the key): fall back to the password form. 10 a minute per person. |
| PUT | `/api/v1/music/nowplaying` | A joined phone (signed) | 0.20.0: `{ deviceId (8–64 of A–Z a–z 0–9 _ -), device, items: [{ server, id, title, artist, album, durationMs }] (≤ 400), index, positionMs, at, from }`, replacing that device's last. Not a sync. 60 a minute per person. |
| GET | `/api/v1/music/nowplaying` | A joined phone (signed) | 0.20.0: `{ sessions: [...] }` this person's, newest first; older than 7 days go. |
| PUT | `/api/v1/web/music/servers` | The web page (signed in) | 0.20.0: `{ id?, kind: jellyfin\|emby, name, url, awayUrl, key }` add or change a music server (key checked with `/System/Info` and `/Users`, sealed; empty keeps it for the same address). Answers the Music tab. |
| PATCH | `/api/v1/web/music/servers/(jf_…)` | The web page (signed in) | 0.20.0: `{ selfPick, name, awayUrl, links: { personId: userId \| null } }` (one person to a user). |
| DELETE | `/api/v1/web/music/servers/(jf_…)` | The web page (signed in) | 0.20.0: remove one. `GET /api/v1/web/music` has `servers: [{ id, kind, name, url, awayUrl, version, selfPick, users, quickConnect, links, error }]`. |
| GET | `/api/v1/refuel/sources` | A joined phone (signed) | Plenty Refuel (`refuel-prices` in hello.features): every state's source, `status` (`live`, `waiting`, `error` with `error` words, `off`, `not-set`, `not-offered`), `has` (this server has its prices), `every` (minutes), `updated`, station count, credit and report page; the NSW counter; the chargers' state; `historyMonths`; `now`. Never a key. |
| GET | `/api/v1/refuel/stations?state=` | A joined phone (signed) | A state's stations (`QLD`, `NSW`, `ACT`, `TAS`, `VIC`, `SA`, `WA`, `NT`), as Refuel's engine reads them. ETag; 304 with `If-None-Match`. |
| GET | `/api/v1/refuel/prices?state=&since=` | A joined phone (signed) | A state's prices changed after `since` (the `now` of the last answer; none for all): `{station, fuel, price (tenths of a cent), at, day (today, tomorrow for WA, yesterday for Victoria), out}`. |
| GET | `/api/v1/refuel/history?station=&fuel=&days=` | A joined phone (signed) | One station's price changes for a fuel (changes only), the one in effect at the start first. `days` 1 to 3660 (30 unless given). |
| GET | `/api/v1/refuel/area?lat=&lon=&km=&fuel=&days=` | A joined phone (signed) | Trends: each day's average, lowest, highest and cheapest station within `km` (0.5 to 50, 5 unless given) of a place in Australia, `days` 1 to 366. The position is used for the answer and never kept. |
| GET | `/api/v1/refuel/chargers?state=` | A joined phone (signed) | `refuel-chargers`: the state's merged charger list (OpenStreetMap, Open Charge Map, government lists), made once a week. ETag; 304 with `If-None-Match`. |
| GET | `/api/v1/web/refuel` | An admin | Refuel's section: each state with Refuel's own outline, steps, sign-up page, credit, key fields (`set`, never the key), status and `on`; the interval, history kept, NSW counter, chargers and Home Assistant's sensors. |
| PATCH | `/api/v1/web/refuel` | An admin | `{interval: 15/30/60, historyMonths: 0 to 120 (0 = until deleted), chargers: {on, osm, gov, ocmKey}, ha: {on, fuels, km}}`, any of them. |
| PUT | `/api/v1/web/refuel/states/<qld\|nsw\|wa\|sa\|vic>` | An admin | `{key, secret (NSW), on}`: a state's keys (empty takes them off; sealed on the server) and its switch (WA has no key, only the switch). A state just set is fetched straight away. |
| POST | `/api/v1/web/refuel/refresh` | An admin | Fetches every state that's on now (and the chargers with `{chargers: true}`). |
| POST | `/api/v1/links` | A joined phone (signed) | 0.20.0, Plenty Calendar: `{ name, url, color?, refresh?: hourly\|daily\|weekly, share? (household:view), owner?: "household" (admins) }` → `{ id, share, owner, ok, count }`. The server checks and fetches it; shared view only. Not an admin: internet addresses only (400 `link-address` / `link-url`, plain words). 20 per person (409), 10 new an hour. Also "Share with family" for a phone's own link. |
| PATCH | `/api/v1/links/(cal_…)` | Its owner (signed) | 0.20.0: `{ name, color, refresh, share }`. Others it's shared with: 403. |
| DELETE | `/api/v1/links/(cal_…)` | Its owner (signed) | 0.20.0: the calendar and its events go. |
| GET/POST/DELETE | `/api/v1/web/feeds/calendars/<id>` | The web page (signed in) | 0.20.0: a household calendar's view-only link, as the phones' `/api/v1/feeds/calendars/<id>`. POST `{ renew?, expiresDays?: 1\|7\|30\|90\|365 }` (null: never); answers `expires`. `GET /api/v1/web/list/calendars` has each calendar's `feed: { made, used, expires } \| null`. |
| GET | `/api/v1/web/files/<hash>?name=` | The web page (signed in) | 0.20.0: a photo or file a note (not locked) uses, always as a download (`Content-Disposition: attachment`, `application/octet-stream`); up to 48 MiB. |
| GET | `/api/v1/web/recordings/<id>/transcript?as=txt\|srt` | The web page (signed in) | 0.20.0: a recording's transcript as text or subtitles. 404 `no-transcript`. |
| GET | `/api/v1/web/recordings/search?q=` | The web page (signed in) | 0.20.0: `{ items: [{ id, label, owner, matches: [{ at, text }] }] }`, words in names, notes and transcripts (2–100 characters). |
| DELETE | `/api/v1/web/records/mailsettings/<id>` | The web page (signed in) | 0.20.0: delete one Mail settings backup (to Recently deleted). Only Mail backups. |
| GET | `/api/v1/web/sessions` | The web page (signed in) | 0.20.0: `{ sessions: [{ id, person, browser, made, seen, expires, current }] }`. |
| DELETE | `/api/v1/web/sessions/<id>` | The web page (signed in) | 0.20.0: sign one out. |

| GET | `/api/v1/apps` | Anyone | 0.21.0: `{ apps: [{ key, name }] }`, what the setup page offers. |
| POST | `/api/v1/setup` | Anyone with the setup code | 0.21.0: takes `apps: [keys]`, the apps to turn on (left out: every app but Restock). |
| GET | `/api/v1/web/apps` | The web page (signed in) | 0.21.0: `{ apps: [{ key, name, syncs, on, colls, synced, devices, wanted }] }` (also in `/web/overview`). |
| PUT | `/api/v1/web/apps/<key>` | The web page (signed in) | 0.21.0: `{ on }`. While off, that app's phones get 403 `app-off` for everything but hello, leaving and joining. 0.30.0: an app nobody has decided on (unticked at setup) is switched on by the first phone that syncs it; off stays off. |
| GET/PUT/DELETE | `/api/v1/web/public/(calendars\|notes\|todo)/<id>` | The web page (signed in) | 0.21.0: a public link. PUT `{ on?, mode?: read\|write, expiresDays?: 1\|7\|30\|90\|365\|null, renew? }` → `{ link: { url, subscribe, mode, on, made, used, expires, outside } \| null }`. |
| GET/PUT/DELETE | `/api/v1/public-links/(calendars\|notes\|todo\|bookmarks\|contacts\|mycard)/<id>` | Its owner's phone (signed) | 0.21.0: the same, for a person's own things. A Plenty Bookmarks folder (`public-folders`): read only, never a locked folder; `link.subscribe` is its RSS feed. A contact card (0.36.3, K16, `card-links`): a copy, read only, 1 to 7 days; see Card links. |
| GET | `/api/v1/feed/<token>.rss` | Anyone with the link | `public-folders`: a public Bookmarks folder's newest 50 links as RSS 2.0 (titles, addresses, sites, tags, dates; never notes). |
| GET, POST | `/api/v1/public` | Anyone with a link (`X-Plenty-Link: <token>`) | 0.21.0: what the link opens (`?from=&to=` for a calendar, up to 100 days), and changes to it when it's read and write: `{ op: save\|add\|set\|remove, … }`. 0.30.0: the answer also has `house`, the household's name (the link page shows it, and nothing else of theirs). |
| GET | `/api/v1/web/calendar?from=&to=` | The web page (signed in) | 0.21.0: shared calendars' events, for the month view. |
| POST | `/api/v1/web/inside/(calendars\|todo)/<id>` | The web page (signed in) | 0.21.0: add, change or remove an event or to-do in one of the household's own. |
| GET | `/api/v1/web/list/<collection>` | The web page (signed in) | 0.21.0: only what's for everyone or has a public link; `private` is how many aren't shown. `/web/deleted` names hidden things "Private" (`hidden: true`). |
| various | `/api/v1/web/restock…` | The web page (signed in) | 0.21.0: Restock's page. `/web/restock/api/<path>` passes an allow-listed part of the Restock server's own API on; risky ones need `connectPass` (the admin's passphrase). |
| various | `/api/v3/…`, `/api/v2/…` | Restock's phones | 0.21.0: the Restock server's protocol, while Restock is on (503 `off` otherwise). |

"The web page (signed in)" means an admin: signed in in a browser, or an admin's phone (the Plenty Connect app)
sending a signed request to the same route. Anyone who isn't an admin gets 401 (browser) or 403 (phone).

Routes for "the web page" also refuse requests whose `Origin` is another site. Phone routes refuse a request
more than 10 minutes off the server clock, or one whose nonce was used before (remembered across restarts).

## Plenty Find (0.34.0, feature `find`)

- Collection `find` (app `find`): one collection, a `kind` in each record (§9.3 of the Find handover). Phones share
  their records with the household; the server applies the owner's `<person>.vis` record to every `find` record
  before it goes to anyone else (sync pulls and the live channel alike): `where` off hides `location` and
  `history`; `drives` off hides `drive`; `reports` off empties a drive's `events`; `battery` off removes
  `battery_pct` and `charging`. While `<person>.area` is on (`until` in the future) others get the circle (`state:
  "area"`, `centre`, `radius_m`) instead of the spot, and no `history`. `alertevent` crash, help and ok always go.
  `visibility`, `sharelink` and `maprequest` reach only their owner.
- `POST /api/v1/find/watch {person}` (signed): someone opened this person in Find. Keeps `watch.<person>.<viewer>`
  (`kind: "watch"`, `until` = now + 10 minutes) and a `look`; the watched person's phones hear it as a live channel
  nudge (`POST /api/v1/live` answers `nudges: [{ id, data: { kind: "watch", person, by, until } }]`).
- `POST /api/v1/find/share {label, minutes (1–1440), show: "spot" | "area"}` (signed): a share-for-a-while link;
  answers `{ token (128-bit), path, expires }`. The token is kept only as its hash.
- `GET /api/v1/find/s/<token>` (open): a plain page with the person's first name, where they are (or "Showing an
  area"), "Updated N sec ago" and when the link ends; refreshes every 15 seconds; no cookies, no scripts, the server's strict CSP. Ended, stopped or unknown links say "This link has ended".
- **Home Assistant** (web page, Find › Home Assistant; `GET`/`PUT /api/v1/web/find/ha {people, events}`): for each
  person an admin ticks, `device_tracker.plenty_find_<person id>` is `home` (at a place whose kind is Home) or
  `not_home`, set through Home Assistant's `POST /api/states/…`, sent when it changes and every 30 minutes; never a
  position. With events on, `plenty_find_arrived`, `plenty_find_left`, `plenty_find_help` and `plenty_find_crash`
  fire with `{ person (name), place (name) }`.
- **Nightly clean-up:** once a day each person's `history` (`<p>.h.<day>.<n>`) and `drive` (`<p>.d.<start>`) records
  older than their Keep setting go to Recently deleted (30 days). The Keep setting comes in their own `visibility`
  record (`keep_days`, `drives_keep_days`; 0 = until deleted); without it the phone clears its own.

## Person photos (0.34.0, feature `people-photos`)

- `PUT /api/v1/people/photo` (signed, the body is a JPEG, PNG or WebP of at most 64 KB): this person's photo.
  `DELETE /api/v1/people/photo`: back to initials.
- `GET /api/v1/people/photos` (signed): `{ photos: [{ person, hash, updated }] }`, so phones fetch only what changed.
- `GET /api/v1/people/<person id>/photo` (signed, sent as it is) and `GET /api/v1/web/people/<id>/photo` (the web
  page). Kept in the database (so in the nightly backup); doesn't count to anyone's storage.

## Country maps (0.34.0, feature `maps-tiles`; Plenty Find and Plenty Refuel)

- `GET /api/v1/maps/countries` (signed): `{ countries: [{ code, name, bytes, updated, status: "ready" |
  "downloading" | "waiting", updating, percent?, error? }], token, expires, base }`. Each call gives a new
  **map token** (128-bit, a day long, kept only as its hash, four per phone at most, and only while the phone is
  joined).
- `POST /api/v1/maps/country {code}` (signed; anyone joined): `{ status: "getting" | "ready" | "full" }`. `full`
  (with `message`) when the disk would have under 10 GB free.
- `GET /api/v1/maps/t/<token>/<CC>.pmtiles` (open, the token is the key): the country's Protomaps file, with range
  requests (`Range: bytes=a-b` gives 206 and `Content-Range`). `GET /api/v1/maps/t/<token>/fonts/<font>/<range>.pbf`:
  the label fonts (Noto Sans Regular and Medium, from Protomaps' basemaps-assets, OFL-1.1).
- Web page (Find › Country maps): `GET /api/v1/web/maps/countries` (with `total`, `free`, `day`), `POST {code}` to
  add, `DELETE /api/v1/web/maps/countries/<CC>` to remove (admins only), `PUT {day}` (0 Sunday to 6 Saturday, or
  null) for the weekly update day.
- **How:** the server runs Protomaps' own `pmtiles extract` (go-pmtiles 1.31.2, BSD-3-Clause, in the image as
  `/app/pmtiles`) on Protomaps' newest daily build, with the country's 1° cells (from `country-boundaries`' raster
  of OpenStreetMap's borders) as the region. One country at a time; a failed cut is tried again after an hour; the
  new file replaces the old one only once it's checked. Country maps don't count to anyone's storage.
- **The outside address:** the server (never a phone) reaches **Protomaps' build server, `build.protomaps.com`**,
  only to cut a country someone asked for and to update it weekly. Phones get their maps only from this server.

## The foundations (0.36.0, features `push`, `roles`, `requests`, `household-defaults`, `who-saw`)

Every `/api/v1/web/…` route below is for admins only: the web page signed in, or an admin's phone (signed). A
phone that isn't an admin's gets 403, the web page without a sign-in 401. Everything is kept in `meta`, so the data
folder's shape doesn't change.

- **Server health (K5):** `GET /api/v1/web/health`: `{ state: "ok" | "update" | "problem", version, latest,
  available, started, runningDays, disk: { total, free, used, backups }, lastBackup: { date, made, size } | null,
  backupFailed, people, devices, push: { on, listening, devices, quiet }, dataKey: { file, apart },
  problems: [{ code, title, message, fix }] }`. `dataKey.file` is where the data key is when it's apart from the data
  folder (`PLENTY_KEY_DIR`'s or `PLENTY_DATA_KEY_FILE`), else null (in `keys.json`); `POST /api/v1/setup`'s answer
  has the same as `dataKey`, for set-up to say where to copy it from (0.36.0, SEC-03).
  `latest` comes from the update check's last answer (no new request). Problems, most urgent first:
  `backup-failed` (fix `backup`), `disk-low` (under 10 GB free, or a twentieth of a smaller disk; fix `storage`),
  `update` (fix `update`). Every `title` and `message` is plain words.
  0.36.4 (the phone app's Server health page): `lastBackup.things` (how many things the newest backup holds, counted
  as it was made; null for a backup made before 0.36.4), `diskCheck: { at, ok } | null` (SQLite's quick check of the
  database on the disk, made before each backup; meta `disk-check`), `testRestore: { on, at, ok, from }` (the weekly
  test's last result, `at` null before the first) and `away: { method, name, set }` (the way chosen in Away from home,
  and whether the away address is set). `awayCert: { ok, notAfter, days, warn, problem, checked } | null`: once a day
  (an hour after a check that couldn't finish, at once for a new address) the server opens TLS to its own away address,
  checks the certificate against the public authorities and reads its notAfter; nothing is sent and no body read
  (`awaycert.rs`, meta `away-cert`). `warn` from 14 days left; `problem` is "Couldn't check the certificate"; null with
  no away address or none checked yet for the address there now.
- **Roles (F1, Adult by default):** `GET /api/v1/web/roles`: `{ people: { <id>: role }, roles: [{ id, name, line }],
  default: "adult" }`, roles `admin`, `adult`, `teen`, `child`, `carer`. `PUT /api/v1/web/people/<id>/role {role}`:
  Admin makes them an admin; any other role takes admin away (409 `last-admin` for the last one). Each phone hears
  its own in hello's `you.role`.
- **Requests to the admins (F6):** `POST /api/v1/requests {app?, kind?, what, detail?}` (signed): for a teen or a
  child `{ ok, id, status: "waiting" }`; anyone else `{ ok, needed: false }`. `what` up to 200 characters, `detail`
  up to 4 KB of JSON. It goes to the admins only: their phones are pinged (instant sync) and, with the email link's
  notices on, emailed. `GET /api/v1/requests` (signed): this person's own, newest first. `GET /api/v1/web/requests`:
  `{ requests: [...], waiting }`, waiting ones first, each with the asker's `name`. `POST
  /api/v1/web/requests/<id>/allow` or `/refuse`: `{ ok, request }`; 409 `answered` if an admin already has. The
  newest 500 are kept, answered ones for 30 days.
- **The household's region and defaults (K24):** `GET /api/v1/web/household`: `{ region: ["AU", "AU-QLD", …],
  defaults: { timeFormat, dateFormat, units, currency, firstDay, theme }, setUp, countries, choices }`; each
  default is `"device"` (Use device default) until set. `PUT {region?, defaults?, setUp?}` changes only what's sent
  (up to 50 countries or parts of one; a currency is three capital letters). Phones hear `household: { region,
  defaults }` in hello, with only the defaults that are set; apps read them once, when they join.
- **Instant sync (K1, on by default):** `PUT /api/v1/push {endpoint}` (signed): this phone's UnifiedPush address
  (https, or http only to a server at home); `{endpoint: null}` or `DELETE /api/v1/push` stops it. After a sync that
  changed something, every other listening phone gets `POST <endpoint>` with the body `sync` and nothing else, so
  its apps sync within seconds; phones that don't listen sync every 15 minutes as before. `GET /api/v1/web/push`:
  `{ on, listening, devices, quiet: [{ id, name, person }] }`; `PUT {on}` turns it on or off for the household.
- **Email (K23, off by default):** `GET /api/v1/web/mail`: `{ on, host, port, security, user, hasPassword, from,
  to, notices }` (never the password). `PUT` the same with `password` (left out keeps the one kept); `security` is
  `tls` (465), `starttls` (587) or `none` (only to a mail server at home). `POST /api/v1/web/mail/test {to?}`:
  sends a test email now, or 502 with what went wrong in words. The password is kept sealed.
- **Who saw what (F3):** `GET /api/v1/mine/seen` (signed): `{ seen: [{ at, kind, name, by, byName, everyone,
  password }], days: 90 }`, newest first: each time someone else downloaded this person's things (one kind, or
  everyone's). Never what was in it.
- **Set-up's region (K24):** `POST /api/v1/setup` takes `region` (two-letter country codes, or a part of one like
  `AU-QLD`), checked before anything is kept (400 `region`), and keeps it as the household's region.

## Other ways in for the web page (0.36.0, K9, features `passkeys`, `pocket-id`)

`GET /api/v1/about` says which the sign-in page offers: `signIn: { passkeys, oidc }` (`passkeys` true once an
admin has one; `oidc` the button's name once it's on and an admin has linked, else null). Neither skips the
admin check: only an admin gets in. Both are kept in `meta` (`passkeys`, `oidc`; challenges and states in
`signin-waits`, five minutes each, once). Wrong tries count towards the same brakes as passphrases.

- **Passkeys:** WebAuthn with ES256 only, no attestation, discoverable passkeys. Only on a page opened by a name
  (not an address like 192.168.1.20; 409 `passkey-address`), and browsers allow them only over https or on
  localhost. `GET /api/v1/web/passkeys` (yours: `{ passkeys: [{ key, name, made, used }], admins }`), `POST
  /api/v1/web/passkeys/start` (`{ wait, challenge, rp, user, exclude }`), `POST /api/v1/web/passkeys` `{ wait,
  id, clientData, authData, publicKey (SPKI, from getPublicKey()), alg: -7, name? }`, `DELETE
  /api/v1/web/passkeys/<key>`. Signing in: `POST /api/v1/web/login/passkey/start` (`{ wait, challenge, rpId }`)
  then `POST /api/v1/web/login/passkey` `{ wait, id, clientData, authData, signature }`. The signature is checked
  over the authenticator data and the client data's hash; a passkey whose count doesn't go up is refused as a
  copy. A passkey is enough on its own (no two-step). Someone who stops being an admin loses theirs.
- **Pocket ID (or any OpenID Connect sign-in):** off by default. `GET` and `PUT /api/v1/web/oidc` `{ on, name?,
  issuer, clientId, clientSecret? }` (the secret is never sent back; turning it on fetches the issuer's
  `/.well-known/openid-configuration` first, 502 if it can't). The issuer is https, or http only to a server at
  home. The code flow with PKCE (S256); the browser comes back to `/?signin=oidc`, and the page sends `POST
  /api/v1/web/login/oidc` `{ code, state }`. The server swaps the code at the token endpoint itself (client
  secret by HTTP Basic) and reads `sub` from userinfo. `POST /api/v1/web/oidc/link` (signed in) links your own
  account; `DELETE /api/v1/web/oidc/link` unlinks it; `POST /api/v1/web/login/oidc/start` signs in, and only a
  linked admin gets in (401 `oidc`).

## Safety reset and Emergency access (0.36.0, F4 and F7, features `safety-reset`, `emergency-access`)

- **Safety reset (F4):** `GET /api/v1/mine/safety-reset` (signed): `{ things, people, links, phones }`, what a reset
  would do now. `POST /api/v1/mine/safety-reset` `{ sharing?, phones? }` (both unless sent as false): every live
  thing the person shared goes back to `private` (a new rev, so others' phones hear `gone: "unshared"`), their
  public and calendar links are switched off (not deleted), and their other phones are signed out (this phone's
  apps stay). Nothing is deleted. The activity log says only `safety-reset` with the numbers.
- **Emergency access (F7):** nobody by default. `GET /api/v1/mine/emergency` (`{ contacts, asks, forMe, waits,
  default }`), `PUT /api/v1/mine/emergency` `{ contacts: [{ person, days }] }` (up to 5 people; days 1, 3, 7, 14 or
  30, 7 unless picked), `POST /api/v1/mine/emergency/<ask>/refuse` (the owner says no, any time).
  `POST /api/v1/emergency/<person>/ask` (only someone named; the owner's phones are pinged, the wait starts) and
  `GET /api/v1/emergency/<person>/download/<kind>` (only once the wait is over and the owner hasn't said no; the
  same download the owner would get, and it shows in the owner's Who saw what).

## The mass-delete brake (0.36.0, ENG-10, feature `delete-brake`)

- **In a sync:** a phone that deletes 50 or more of one kind of a person's things within an hour, and more than half
  of that kind (theirs and the household's), is stopped. Those deletes come back `{ c, id, error: "held", hold,
  message }` ("This phone wants to delete 2400 of 2500 contacts. Go ahead?"), nothing is deleted, and the phone
  sends them again later. After **Keep them**, for an hour they come back `error: "kept"`: the things stay on the
  server, and the phone gets them back at its next full sync. After **Go ahead**, that phone's deletes of that kind
  go through for an hour.
- **The person:** `GET /api/v1/mine/deletes/held` (signed): `{ held: [{ id, device, deviceName, person, personName,
  c, count, total, at, state }] }`; `POST /api/v1/mine/deletes/held/<id>` `{ go: true | false }`: `{ ok, state:
  "allowed" | "kept" }` (404 for someone else's).
- **Admins:** `GET /api/v1/web/deletes/held` (every waiting one) and `POST /api/v1/web/deletes/held/<id>`, the same.
  `POST /api/v1/web/deleted/bring-back` `{ person, since }` (ms, in the past): puts back everything that person's
  phones deleted since then, from the server's copies (kept 30 days): `{ ok, back, notKept }`. Logged as
  `delete-held`, `delete-answered` and `brought-back`. The web page shows both on Recently deleted.

## A home server's own certificate (0.36.0, SEC-09, feature `home-cert`)

`PUT /api/v1/web/addresses` also takes `homeCert`: the SHA-256 fingerprint of the home address's own https
certificate (64 hex letters; colons, spaces and capitals are fine). It's kept as 64 lowercase letters, shown in
`addresses.homeCert`, and left as it is when `homeCert` isn't sent; `""` takes it off (400 `homeCert` for anything
else). Join links and QR codes then carry it as `t`, beside `k` (the server's box key), so a phone can trust that
certificate at home, and no other.

**Limits, said in words (0.36.0, PRIV-02, PRIV-07):** `GET /api/v1/mine/safety-reset` and `GET /api/v1/mine/seen`
each carry `limit`, one line for their page to show: a safety reset doesn't stop an admin; Who saw what can't see
someone opening the server's files directly.

**Phones in my name (0.36.0, PRIV-02):** `GET /api/v1/mine/phones` (signed): `{ phones: [{ id, name, app, added,
this }] }`, newest first. When a phone joins as someone already on the server, their other phones get a sync ping,
so the app can tell them. **The brake's limits:** `GET` and `PUT /api/v1/web/delete-brake` `{ min, share }` (admins):
at least 20, 50 (the default), 100 or 250 things, and more than 25, 50 (the default), 75 or 90 per cent.

## Household messages: Ring a phone and I'm OK (0.36.1, TALK-03, feature `household-messages`)

A small relay between people on the same server, for Plenty Talk. Nothing else is kept: a message goes from the
server once every listening phone of its person has it, or when it runs out.

- **Kinds:** `ring` (only from someone the owner allowed; nobody by default; at most 3 in 10 minutes from one person
  to another; waits 10 minutes), `ok-ask` (from anyone in the household unless the owner turned I'm OK questions off;
  on by default; at most 1 an hour from one person to another; waits a day) and `ok-answer` (only to a question still
  waiting, back to whoever asked; it says nothing but that it was answered, and when).
- **Your settings:** `GET /api/v1/mine/household-messages` (signed): `{ ring: [{ id, name }], okAsks, people: [{ id,
  name, role, canRing, canAsk }], limits }`: who may ring your phones, whether questions are on, and everyone else in
  the household with whether you may ring them and ask them. `PUT` the same path `{ ring?: [person ids], okAsks? }`
  (up to 20 others on the server; `[]` is nobody; 400 `ring` or `okAsks` otherwise). Rings waiting from someone taken
  off the list go at once, and so do waiting questions when they're turned off. Logged as
  `household-messages-changed` with the numbers only.
- **Send:** `POST /api/v1/household-messages` `{ kind, to, body? }` for a ring or a question, `{ kind: "ok-answer",
  re, body? }` for an answer: `{ ok, message: { id, kind, from, fromName, at, until, re? }, to, phones }` (`id` is the
  server's, `hm_…`; `phones` is how many of their phones listen, and 0 means it waits until one does). Refused: 400
  `kind`, `to` (yourself, or no one on the server), `body` (text up to 2048 characters, passed on as it came and never
  read); 403 `ring-not-allowed` ("Sam hasn't let you ring their phone."), `ok-asks-off`; 404 `re` (no such question
  waiting for you); 429 `too-many` with `retryAt` (ms).
- **Receive:** `GET /api/v1/household-messages` (signed): `{ messages: [{ id, kind, from, fromName, at, until, re?,
  body? }] }`, oldest first. Asking makes the phone one that listens: from then on, what's sent to its person waits
  until it has it too. `POST /api/v1/household-messages/ack` `{ ids }`: this phone has them (`{ ok, waiting }`).
  Answering a question takes it off the person's other phones.
- **At once:** the live channel (`POST /api/v1/live`) of a listening phone answers at once with `messages` (each
  offered there once; still `ack` it), and a phone with a push address (`PUT /api/v1/push`) hears the usual empty
  ping. Otherwise the app asks at its next sync.
- **The test server:** `GET /__test/household-messages`: `{ waiting: [{ to, id, kind, from }], open }`, everything
  kept right now.
- **What a phone understands (0.36.4):** `GET /api/v1/household-messages?can=ring-self,ok-missed` says so, and it's
  kept until that phone next asks (a phone that says nothing understands neither). Plenty Talk 0.25.7 says both.
  From 0.36.6 (feature `ok-check-talk`) a Talk can also say `ok-check`: it asks its own person the I'm OK check on
  that phone itself, so Plenty Connect there doesn't ask as well. The phone's row shows it as `canOk`, for 2
  days from when that Talk last said it (a Talk that's removed hands the check back to Connect). Only this GET reads
  `can`: sends, acks and the live channel never change it.
- **A ring to one of your own phones (0.36.4, A5, feature `ring-own-phone`):** `POST /api/v1/household-messages`
  `{ kind: "ring", to: <you>, device: <that phone's Talk> }`. It reaches only that phone and waits only for it; the
  same 3-in-10-minutes limit counts it; 400 `device` for a phone that isn't yours. `GET
  /api/v1/mine/household-messages` adds `phones: [{ id, name, here, seen, talk, talkVersion, canRing, canOk }]`, one row a phone,
  with `canRing` only when its Talk listens and said `ring-self`, and `canOk` (0.36.6) only when it listens and said
  `ok-check`. From 0.36.6 each counts for 2 days from that Talk's last GET that said it.
- **The I'm OK check (0.36.4, A6, X13, feature `ok-check`; off by default):** `GET /api/v1/mine/ok-check` (signed):
  `{ on, checkBy, tell: [{ id, name }], usingAnswers, zone, answeredToday, people }`. `PUT` the same path `{ on?,
  checkBy? ("HH:MM"), tell? (up to 20 others, not guests), usingAnswers?, zone? }`; only the person sets their own.
  `zone` is the phone's time zone by name ("Australia/Melbourne"; 400 `zone` otherwise): the check-by time and
  "today" are the person's own there, summer time included, and the zone the phone last sent is the one used (the
  app sends it with every change and again when the phone's zone changes, so travel follows the person; the
  server's own zone until a phone has sent one). `POST /api/v1/mine/ok-check/ok` `{ zone? }`: today's check is
  answered (`{ ok, answeredToday }`). Each minute, a check
  that's on, past its time and not answered today sends each person in `tell` one message `{ id, kind: "ok-missed",
  from, fromName, at, until, by }` (a day to collect): who, and the check-by time. Only the day it was last answered
  is kept, never a time, an unlock or anything else the phone did; `usingAnswers` is the phone's own choice, kept so
  every phone of the person agrees. Turned on after today's time, the first check is tomorrow. Logged as
  `ok-check-changed` (on or off only). The check-by time is 11:00 until the person picks another (0.36.6; it was
  10:00). The person's own phone asks them first: 2 hours before the check-by time, then a reminder 1 hour before
  (9:00 and 10:00 for 11:00), from Plenty Talk when its row says `canOk`, else from Plenty Connect.

## Invite links that end (0.36.2, K13, feature `invite-links`)

A link an admin shares with someone (or makes for someone already on the server). It works once and ends after 48
hours, or sooner if an admin ends it. The QR code on the web page (`POST /api/v1/web/invite`) still lasts 15 minutes.

- **Make one:** `POST /api/v1/web/invite-links` (admins) `{ label?, role?, person? }`: `{ link, code, url }`. `url` is
  the join link to share, and it's shown only now. `label` can be up to 60 characters. `role` is `adult` (the default),
  `teen`, `child` or `carer`, and someone new who joins with it gets that role (an admin is made on their page, and a
  guest with Add a guest). `person` makes it a link for someone already on the server. Refused: 400 `label`, `role`,
  `person`; 409 `address` before the server has an address.
- **The list:** `GET /api/v1/web/invite-links`: `{ links: [{ id, label, role, made, expires, person, personName, by,
  status, usedAt?, usedBy?, usedByName?, endedAt? }], hours: 48 }`, newest first. `status` is `waiting`, `used` or
  `ended`. A link's code and hash are never listed. Used and ended links stay on the list for 30 days.
- **End one early:** `POST /api/v1/web/invite-links/<id>/end`: `{ ok, link }`, and its code stops working at once.
  404 `not-found`; 409 `not-waiting` if it was already used or has ended.
- Joining with it is the usual `POST /api/v1/join` with its `code`; a used, ended or run-out link gets 403 `code`.
  Logged as `invite-link-made` and `invite-link-ended`.
- **A removed person's links (0.36.8, feature `invite-links-removed`):** when a person is removed
  (`DELETE /api/v1/web/people/<id>`) or leaves the server (`POST /api/v1/leave` with `everywhere`), every link for them
  still waiting ends with them: `status` `ended`, `endedAt`, and `endedWhy: "removed"` (logged once as
  `invite-links-ended` with how many). This covers welcome-pack links too. Making a link (or a pack) for someone
  removed is refused with 400 `person`, and a link's code whose person is removed gets 403 `code` at the join, even if
  it was somehow still kept. An admin's own QR code from the person's page (`POST /api/v1/web/invite`) still brings
  someone back from the recycle bin.

## The old devices tidy-up (0.36.2, K25, feature `device-tidy`)

A device here is one phone: every Plenty app joined from it (one group), or a single app that joined on its own.
Disconnecting signs it out of Plenty Connect (its calls get 401 `removed`). No data is deleted, and it can join again
from any Plenty app on it.

- **The choices:** `GET /api/v1/web/device-tidy` (admins): `{ quietOff, quietDays, askMany, many, devices, people,
  quiet }`. Disconnect quiet devices (`quietOff`) is **off** by default; `quietDays` is 90 unless chosen (30 to 730).
  Ask when someone has many (`askMany`) is on, from `many` (4) devices. `devices`, `people` and `quiet` are counts.
  `PUT` the same path `{ quietOff?, quietDays?, askMany? }`; what isn't sent stays as it is (400 otherwise).
- **One person's devices:** `GET /api/v1/web/people/<id>/devices`: `{ phones: [{ key, name, apps, seen,
  mostRecent, quiet }], ask, quiet }`, the most recently seen first. `ask` says to offer "Disconnect old ones".
- **Disconnect:** `POST /api/v1/web/people/<id>/devices/disconnect` `{ keep: "recent" }` (keep the most recent,
  disconnect the others) or `{ phones: [key…] }` (pick each one): `{ ok, disconnected, undoUntil }`. 400 `phones`
  (none picked, or not all theirs), 400 `keep`. Logged as `devices-disconnected`. "Delete their data too?" is
  `deleteData: true`, unticked (false) unless sent: those phones' backups on the server are deleted too, and Undo
  doesn't bring them back (400 `deleteData` if it isn't true or false). The night's tidy-up never deletes data.
- **Undo:** `POST /api/v1/web/devices/undo` within 10 minutes brings back what the last disconnect took off, parcel
  keys included: `{ ok, back }`; 409 `no-undo` otherwise. Restock's own phone inside isn't brought back (a Restock
  joins again by itself).
- **In the night:** with `quietOff` on, every device not in touch for `quietDays` is disconnected (logged as
  `devices-disconnected` by "quiet devices").

## History on the server (0.36.2, K7, feature `server-history`)

On by default. A change to an everyday thing keeps the version before it for 30 days, as notes always did. The
everyday things are contacts, calendars, events, notes, lists, places, alarms, Wallet, recipes, meal plans,
warranties, plants and their homes, Budget, saved shifts, Little Joey, bookmarks and codes. Texts, calls, tracks,
settings and other things that change all the time don't keep versions, and nor do events from calendar links.

- **Versions:** `GET /api/v1/history/<coll>/<id>` (as before): each with who and where.
- **Put one back:** `POST /api/v1/history/<coll>/<id>/put-back` `{ rev }`, from someone who can change it: `{ ok,
  rev }`. The thing as it was becomes a version too, so nothing is lost. 400 `rev`; 403 `view-only`; 404 `not-found`
  (or not theirs to see), `no-version`; 409 `deleted` (put it back from Recently deleted instead). Logged as
  `version-put-back`.
- **On or off:** `GET /api/v1/web/history` (admins): `{ on, days, kinds, versions }`. `PUT` the same path `{ on }`.
  With it off, only notes keep versions, and the ones already kept go after their 30 days. Logged as
  `history-changed`.

## Guests with an end date (0.36.2, K14, feature `guests`)

A guest (a babysitter, a house-sitter, a visiting relative) never sees household shares. They see their own things and
what's on their allow list, each with the right it was given, and nothing else. Their role is `guest` (hello's
`you.role`, `GET /api/v1/web/roles`). It can't be changed, and a guest is never made an admin (409 `guest`).

- **The allow list:** `{ c, id, right }`, `right` being `view` (View only: no writes at all) or `edit` (Can change).
  A calendar on it covers that calendar's events, those added later too; a list covers its items, and a folder what's
  in it. It's checked by record id in sync (`changes`, `totals` and writes), history, calendar links and files. Only
  someone who can change a thing may put it on, and the server checks that each time (403 `not-yours`). Budget, Mail
  settings and Health are never given (400 `private-only`). A guest's own download is only ever their own things.
- **Add a guest:** `POST /api/v1/web/guests` (admins) `{ name, ends, sees: [{ c, id, right }] }`. `ends` (ms) is from
  a day to a year away (400 `ends`), with up to 100 things (400 `sees`). Answer: `{ guest, code, link, expires }`;
  the code joins her phone (the QR code) and lasts 15 minutes. The owners of what she was given hear of it (a push),
  and it's logged as `guest-added`.
- **The guests:** `GET /api/v1/web/guests`: `{ guests: [{ id, name, ends, ended, made, by, byName, sees: [{ c, id,
  right, label }], gone }], mostDays }`. `POST /api/v1/web/guests/<id>/end` ends one now.
- **The share sheet:** `GET /api/v1/guests/on?c=&id=` (someone who can change the thing): `{ guests: [{ id, name, ends,
  right }] }`, for "Guest: Priya, until 12 Jan". `POST /api/v1/guests/<id>/sees` `{ c, id, right }` gives one more
  thing (again: changes the right). `DELETE /api/v1/guests/<id>/sees?c=&id=` takes one back (`{ ok, taken }`), and
  her phone is told it's gone (`gone: "unshared"`), with what's inside it. 404 `not-found`; 409 `ended`. Logged as
  `guest-given` and `guest-taken-back`.
- **The end date:** once it passes, every request from her phones is refused with 401 `guest-ended`, even where
  something still names her. The every-minute work then deletes her allow list, disconnects her phones and puts her in
  People's bin, logged as `guest-ended`. Her own things stay until an admin deletes them.
- **People:** a guest sees only herself, whoever made her a guest and the owners of what she was given (hello's
  `people`, `GET /api/v1/people`, `GET /api/v1/people/photos` and each photo). Guests take no part in household
  messages: a guest can't send them (403 `guest`), nobody can send one to a guest (400 `to`), and a guest's list of
  people there is empty.

## Deleted for good (0.36.2, feature `delete-forget`)

`POST /api/v1/mine/deleted/forget` `{ c, id }`, or `{ items: [{ c, id }] }` for a whole bin (up to 500): deleted
things go for good. Their kept copy and every version go at once, so they leave Recently deleted and can't be put
back. This is how an emptied bin on a phone is gone from the server too. The record stays as a delete with no data,
so other phones still hear it went. Only the owner, or someone who can change it, may do this; a guest never can.
Nothing is forgotten unless all of them can be: 400 `bad`; 403 `not-yours`; 409 `not-deleted` (delete it first).
Answer: `{ ok, forgotten }`. Logged as `deleted-forgotten`. Apps call it only when hello's features say
`delete-forget`.

## Storage clean-up helper (0.36.2, K17, feature `storage-tidy`)

Admins. `GET /api/v1/web/storage/people/<id>`: `{ used, limit, lines }` (`limit` 0: no limit). Each line is
`{ kind, bytes, count }`:
- `backups`: backups from that person's phones that are disconnected or quiet (not in touch for the tidy-up's quiet
  time), with `phones`;
- `deleted`: their deleted things' kept copies and versions, with `goesInDays` (when the oldest goes by itself);
- `other`: the rest of what they use (nothing to tidy).

`POST /api/v1/web/storage/people/<id>/tidy` `{ kind: "backups" | "deleted" }` deletes those backups, or empties
Recently deleted for good (as `delete-forget` does): `{ ok, freed, count }`; 400 `kind`; 404 `not-found`. Logged as
`storage-tidied`. The app asks first.

## The admin's letter (0.36.2, K18, feature `admin-letter`)

Admins. **Off** by default and silent until turned on: nothing is written, kept or sent before then.
`GET /api/v1/web/letter`: `{ on, every, since, letters, choices }`. `PUT` the same path `{ on?, every? }` (`every`:
`week`, `month` or `quarter`; 400 otherwise); what isn't sent stays. Turning it off deletes the letters kept.

Once a whole period (the week from Monday, the calendar month or quarter, UTC) has passed since it was turned on,
the every-minute work writes that period's letter: `{ title, every, from, to, made, joined: [{ name, guestEnds }],
backups: { ok, failed }, updates, version, storage: { used, free }, signIns, held }`. The newest 12 are kept, newest
first. Letters are read in the Plenty Connect app; nothing is pushed.

## Move or merge (0.36.2, K22, feature `merge-people`)

Admins. `GET /api/v1/web/people/<from>/merge?into=<id>`: the preview, `{ from, into, duplicates, confirm }`, each
person with `{ id, name, things, devices }`, and each thing both have (same kind and name) as `{ c, name, from, into,
fromUpdated, intoUpdated }`.

`POST /api/v1/web/people/<from>/merge` `{ into, duplicates?, picks?, replace?, confirm? }`:
- everything `from` owns (deleted things too), their files and their phones move to `into`; `from` goes to People's
  recycle bin;
- `duplicates`: `both` (default), `newest`, `target`, or `pick` with `picks: [{ c, from, keep: "from" | "into" |
  "both" }]` for every thing both have (400 `picks` otherwise). A thing not kept is deleted the usual way, into
  Recently deleted;
- `replace: true` (off unless sent) needs `confirm: "REPLACE"` (400 `confirm`): `into`'s own things are deleted
  first, then everything moves in;
- a full snapshot of the data (`snapshots/merge-<time>/`: the database and the stored files) is made before anything
  changes, and kept 30 days.

Answer: `{ ok, moved, deleted, devices, snapshot, undoUntil }`. 400 `into` (the same person), 404 `not-found`, 409
`guest`. Logged as `people-merged`.

`POST /api/v1/web/merge/undo`, within an hour, reverses only what the merge did, never the snapshot: things, files
and phones go back, what was deleted is put back, and `from` comes out of the bin. Every change made since is kept: a
moved thing changed since goes back with that change, and one whose owner or deletion changed since stays as it is;
both are listed. `{ ok, back, changedSince: [{ c, id, kept: "change" | "owner" | "live" }] }`; 409 `no-undo`
otherwise.

## Backups that prove themselves (0.36.2, K4, feature `test-restore`)

Admins. **On** by default: each Sunday from 3 am (the server's time), after the night's backup, the newest backup is
opened read-only, apart from the live data, and checked: the database's integrity check, every kind counted, up to 20
of each kind opened with the data key, and every stored file it names found beside it. Nothing on the server changes.
The data key is the server's own at-rest key (`keys.json`'s `dataKey`), the one it already uses for its live
data and its backups; the test never needs, asks for or keeps a key only the phones hold, and things a phone sealed
itself (its phone backups) aren't opened. Nothing of what's in a record is logged or answered: the result is only
counts, the kinds' names and pass or fail, with a plain problem line that names no contents.
`GET /api/v1/web/test-restore`: `{ on, every: "week", last }`, `last` being `{ at, from, ok, kinds: [{ c, name, count,
opened }], files, problem }` or null. `PUT` the same path `{ on }` (400 otherwise). `POST /api/v1/web/test-restore/now`
tests now and answers `last`; 409 `no-backup` before any backup. Logged as `test-restore-ok` or `test-restore-failed`.

## The off-site copy (0.36.2, K3, feature `offsite`)

Admins. **None** until one is chosen. `GET /api/v1/web/offsite`: `{ kind, kinds, drive, last }`; `kinds` are `none`
and `usb` (a drive on the server: the folder given as `PLENTY_BACKUP_COPY_DIR`, mounted from the drive); `drive` is that
folder or null; `last` is how the last copy went (`{ dir, last, ok, files, message }`). `PUT` the same path `{ kind }`:
400 `kind`; 409 `no-drive` for `usb` with no folder set. With `usb`, each night's backup is copied there (never the
key). A server that had the folder set before 0.36.2 reads `usb` until an admin changes it. A friend's Plenty Connect
(0.36.3, below) works beside it: either, both or neither.

## Away from home (0.36.2, K6, feature `away-guide`)

Admins. `GET /api/v1/web/away`: `{ method, methods, away }`; `methods` are Tailscale, Cloudflare Tunnel and a port on
the router, each `{ id, name, what, steps: [{ id, words, done, byItself, line }] }`; `method` is null until one is
picked; `away` is the away address. Steps the server can see tick themselves (`byItself`): the away address set, and
every phone reaching it through Tailscale (`line`: "4 of 6 phones"). `PUT` the same path `{ method }` or `{ step, done }`
(400 `method` or `step`).

Phones: `GET /api/v1/away/check` (Test from outside): `{ ok, via, home, at }`, `via` being `tailscale` (an address in
100.64.0.0/10), `cloudflare` (a `cf-connecting-ip` header), `away` or `home`. Each phone's last answer is kept for the
guide.

## The new family member pack (0.36.2, X18, feature `member-pack`)

Admins. `GET /api/v1/web/member-pack`: `{ roles: [{ key, name, line }], apps: [{ key, name }], kinds, hours }` (only
the apps that are on). `POST` the same path `{ name, role, simple?, share?: [{ c, id, right }], apps?: [key] }` makes
the person with that role, shares each of the admin's own calendars and lists ticked with them (`view` or `edit`;
something the household already sees needs nothing and is listed in `already`), keeps their pack, and makes their QR
code: an invite link for them that works once and ends in 48 hours. `{ person, role, shared, already, link, code, url }`.
Everything is checked first and nothing changes when any is refused: 400 `name`, `role`, `simple`, `share` or `apps`;
403 `not-yours`; 409 `name-taken` or `address`. Logged as `member-pack-made`. Their phone hears the pack in hello's
`you.pack` (`{ simple, apps, byName, shared }`; null for someone added another way; 0.36.4 adds `byName`, the admin who made it, and `shared`, the names of what it gave them, for the welcome their phone opens on): the Plenty Connect app turns Simple mode on when
it's asked, and offers those apps.

**For someone already on the server (0.36.7, feature `member-pack-person`):** `POST` with `person` (their id) makes a
pack for them instead of someone new: no `name` or `role` is read, and theirs stay as they are (change a role on their
page). Everything else is the same: what's shared, the apps, Simple mode, and the QR code (a link for them that works
once and ends in 48 hours, so another phone joins as them and opens on their welcome). 400 `person` for someone not on
the server or removed. A new pack replaces one they had.

## The switching guide (0.36.2, X14, feature `switching-guide`)

Phones, everyone. `GET /api/v1/switching`: `{ steps: [{ id, kinds, count, done }] }` for `contacts`, `calendar`,
`texts`, `photos` and `notes`: how many of the asker's own things of those kinds the server holds, and `done` once
something came in (null for photos, which stay on the phone and are ticked there). The steps' words are in the app
and in `docs/switching.md`.

## Calendars and contacts in other apps (0.36.2, K2, feature `dav`)

CalDAV and CardDAV, built in and **off** until an admin turns it on. Then other apps (Thunderbird, GNOME, KDE, an
iPhone, DAVx⁵) reach the household's calendars and contacts at `<address>/dav/`, each with an app password its person
made. A person's app sees and changes exactly what their phones do: every write goes through the same checks as a
phone's sync (`sync::change_for`: rights, versions as ETags, the mass-delete brake, room, instant sync to the phones).
Never "last wins": a change made since is `412`.

- **Admins:** `GET /api/v1/web/dav` gives `{ on, address }`; `PUT /api/v1/web/dav` `{ on }` (400 `on`; logs
  `dav-changed`). Off, every `/dav/` and `/.well-known/` request is `404` and every app password stops (they stay,
  so on again needs no new ones).
- **Each person, for themselves (phones):** `GET /api/v1/mine/dav` gives `{ on, address, user, passwords: [{ id,
  label, made, used }] }`; `POST /api/v1/mine/dav/passwords` `{ label }` (up to 60 characters) gives `{ id, label,
  password, user, address }`, the password shown only then (24 letters in six groups; only its SHA-256 is kept, sealed
  with the other settings); `DELETE /api/v1/mine/dav/passwords/<id>` (their own only, else 404). 403 `guest` (a guest
  never has one), 409 `off`, 409 `too-many` (20). Safety reset with `phones` also removes the person's app passwords
  (`otherApps` in its answer).
- **Signing in:** HTTP Basic, the user name being the person's id or their name, and an app password. A removed
  person or a guest is refused. Away from home only over https (`X-Forwarded-Proto: https`); plain http only from
  home. 20 wrong passwords from one address wait 10 minutes (`429`).
- **The tree:** `/dav/principals/<person>/` (`current-user-principal`, `calendar-home-set`, `addressbook-home-set`),
  `/dav/calendars/<person>/<calendar>/<event>.ics` (the calendars the person can see; a calendar link or a view-only
  share is read-only), `/dav/contacts/<person>/all/<contact>.vcf` (every contact the person can see). Another person's
  part of the tree is `403`. `/.well-known/caldav` and `carddav` lead to `/dav/`.
- **Methods:** `OPTIONS`, `PROPFIND` (Depth 0 or 1), `REPORT` (`calendar-multiget`, `calendar-query`,
  `addressbook-multiget`, `addressbook-query`; a query gives the whole collection, its filters aren't applied),
  `GET`, `HEAD`, `PUT` (`If-Match`, `If-None-Match: *`) and `DELETE`. ETags are record revs; `getctag` is the server's
  rev. A `PUT` changes only the fields another app knows (title, start, end, all day, time zone, location, notes,
  repeat rule and UID; a contact's names, phones, emails, addresses, organisation, birthday, notes and groups) and
  keeps Plenty's own. A new file's name is its record id (letters, digits and `_ . : -`); a name already used by
  something the person can't see is `409`. The other app's UID is kept and given back. An event's own exceptions
  (RECURRENCE-ID) aren't kept. Nothing an app sends is written to the log.

## A copy to a friend's Plenty Connect (0.36.3, K3, feature `friend-copy`)

Two households keep each other's nightly backup. Off until both admins pair; up to 3 friends. The friend's server
sees only how many pieces there are, how big they are and the date: every piece is sealed (`atrest`, label
`friend/<name>`) with a key from the sender's data key (HKDF, `plenty-friend-copy`, `v1/seal`), which is never sent.
A stored file's piece is named by an HMAC of its name (`v1/names`), so no record, id, name, count or file hash shows.

- **Admins, `/api/v1/web/friends`:** `GET` gives `{ address, cap, allDay, rooms, caps, friends: [{ id, name, address,
  state (half, waiting, paired), give, gets, heard, quietDays, silentDays, theirs: { date, size, at }, used, mine:
  { date, at, ok, size, secs, problem, failedNights, trying }, check: { at, ok }, handBack }], code }`. `PUT` `{ cap,
  allDay }` (cap 1, 5 (the default), 20 Mbit/s or 0 for none; it sends 3 to 7 am unless `allDay`).
- **Pairing:** A: `POST …/code` `{ give }` (0, 10, 50, 100 or 250 GB) gives `{ code, address, until }` (30 minutes,
  once; 409 `no-address` without an https away address, 409 `too-many`). B: `POST …/join` `{ address, code, give }`
  asks A's server and gives `{ id, name, code }`, B's own code. A: `POST …/<id>/confirm` `{ code }` proves the
  pairing's secret to B's server; both are then `paired`. 403 `code` (5 wrong ones end a half-made pairing), 502
  `unreachable`. The secret is HKDF over both servers' P-256 agreement (their box keys) and both codes.
- **Each friend:** `PUT …/<id>` `{ give }` (less room drops the oldest copies kept here first); `POST …/<id>/send`
  (now, whatever the hour); `POST …/<id>/keep` (a silent friend's copy stays; Needs you is quiet for 30 days);
  `POST …/<id>/handback` gives `{ code, until }` (24 hours, once) for the friend's new server; `DELETE …/<id>/copy`
  deletes what's kept here; `DELETE …/<id>` unpairs: what each keeps for the other is deleted, here at once and there
  when the friend's server answers (told again in the every-minute work for 30 days). `{ ok, told }`.
- **Between the two servers, `/api/v1/friend/`** (https only, read raw up to 5 MB): `pair`, `confirm`, `back` and
  `back/<token>/<name>` take a code or token; everything else carries `X-Plenty-Friend: id=<id>, n=<counter>,
  sig=<HMAC-SHA256(secret, "plenty-friend-v1\n<METHOD>\n<path>\n<n>\n<b64u(sha256(body))>")>`, the counter only
  going up (a call sent twice is `401`). `POST hello` `{ name, give }` gives `{ name, room, used, free, held, give }`;
  `POST have` `{ names }` gives `{ have }`; `PUT o/<name>` (`507 full` past the room given or the disk's reserve; the
  older copy goes first when the new one needs the room); `GET o/<name>`; `POST commit` `{ date, names }` (409
  `missing`; the newest 2 whole copies are kept); `POST unpair`. 20 wrong codes from one address wait 10 minutes.
- **Sending:** in the every-minute work, 50 seconds at a time under the cap, 4 MB pieces of `plenty.db`, the stored
  files, `keys.json` without the data key and a manifest. It asks what the friend has first, so a dropped night
  carries on. A copy that won't fit isn't sent and says why. Monthly it takes 3 pieces back and opens them.
- **A silent friend:** their copy is never deleted by itself. After 14 days without a word, the overview's `friends`
  (Home's Needs you) and the admin's letter say so, again every 30 days until Keep, Delete their copy or Unpair.
  Our copy 3 nights behind shows there too (`kind: behind`).
- **Bringing it back:** on a new server not set up yet, `POST /api/v1/setup/from-friend` `{ setupCode, address, code,
  dataKey }` (403 `setupCode` or `code`, 400 `dataKey` when it doesn't open the copy's manifest, 502). The rest comes
  in the every-minute work; `GET /api/v1/setup/from-friend` gives `{ state (getting, ready, failed), got, total, size,
  from, problem }`. Once every piece opens, the copy is written as a backup and the server starts again (exit 75 in
  Docker); at the start `keys.json` comes back (its box key too, so phones and the friend still know it) and the data
  key goes where this server keeps it (`PLENTY_DATA_KEY_FILE` must already hold it; `PLENTY_KEY_DIR` gets it), then
  the copy goes in whole (sign-ins and invites end; what was there goes to `before-restore-*`).

## The family emergency sheet (0.36.3, K15, feature `emergency-sheet`)

One page with who to call first, the doctor, each person's allergies and where the water main is, printed or saved
as a PDF in the app (Plenty Core's `plenty_ui::printed`). It starts with Core's four groups (`call` CALL FIRST,
`doctor` DOCTOR, `allergies` ALLERGIES "each person chose", `water` WATER MAIN). Admins keep the household's lines;
each person adds their own, shown with their name ("Leo Child: peanuts"). Everyone at home reads it; a guest only
once an admin gives it to them. Kept sealed in `meta` like every meta value.

- **Everyone, `/api/v1/mine/sheet`:** `GET` gives `{ household, groups: [{ id, heading, note, lines: [{ left, right,
  who? }] }], changed, offline, public, mine: [{ group, left, right }], admin, guest }` (`who` is the person a line of
  their own came from; 403 `not-given` for a guest without it). `PUT` `{ lines: [{ group, left, right }] }` sets this
  person's own lines: up to 10 (400 `lines`), each under one of the sheet's groups (400 `group`), each side up to 120
  characters (400 `too-long`); an empty list takes them all off. Guests can't (403 `guest`). Logged as `sheet-mine`.
- **Admins, `/api/v1/web/sheet`:** `GET` gives `{ groups, offline, public, link, people: [{ id, name, lines }], sheet,
  most }` (`sheet` is the whole sheet as `GET /api/v1/mine/sheet` gives it; `people` who added lines of their own).
  `PUT` `{ groups: [{ id?, heading, note?, lines: [{ left, right }] }] }` sets the household's groups in order: up to
  12 with a heading each (400 `groups`), 30 lines each (400 `lines`); a group without an id is new (`grp_…`). A group
  taken off takes people's lines under it off the sheet too (they're kept, and show again under a group with that
  id). Logged as `sheet-changed`.
- **The two switches:** `PUT /api/v1/web/sheet/settings` `{ offline?, public?, newLink? }`. **Offline copy, on by
  default:** the app keeps the last sheet it read on the phone and opens it with no internet; turned off, phones drop
  their copy at their next look. **Public link, off by default:** on, `link` is `<address>/link#<token>` and anyone
  with it reads the sheet with no sign-in (`GET /api/v1/public` with `X-Plenty-Link`: `{ kind: "sheet", name,
  household, groups, write: false }`, never `who`); off, it stops at once (404 `gone`); `newLink` replaces it. Logged
  as `sheet-offline`, `sheet-link-on` and `sheet-link-off`.
- **Guests:** `POST /api/v1/web/guests` takes `sheet: true` (off unless ticked), and `PUT
  /api/v1/web/guests/<id>/sheet` `{ on }` gives it or takes it back (`{ guest }`, with `sheet`; 409 `ended`). Logged as
  `guest-sheet`.

## Each person's own card (0.36.3, X7, feature `my-card`)

A person's own contact card, for everyone at home: a record of kind `mycard` in its own collection, `mycard`, under
the id `mycard-<their person id>` (Plenty Core's ids keep `<app>-per_xxxxxxxx` that person's). It travels like any
record, through `POST` and `GET /api/v1/sync?c=mycard` and the instant sync (the push ping and the live channel), so
phones hear a change at once.

- **Only phones that ask for it:** Talk 0.25.5 and older sync `contacts` and would take a family member's card for an
  ordinary contact, so a card is never in `contacts`: not in its changes, totals, history, downloads or CardDAV. A
  `contacts` record of kind `mycard` is refused (`mycard`). A phone checks hello's `collections` for `mycard` (and
  `features` for `my-card`) before it syncs it.

- **Who sees it:** everyone at home, read only. The server keeps it shared `household:view` whatever the phone asks
  (the answer's `share` says so). Only its owner changes or deletes it. A guest never sees one, even listed by id
  (`POST /api/v1/web/guests` refuses it, `400 mycard`), and a guest can't make one (`guest`).
- **What's on it:** `{ kind: "mycard", name, photo?, show?, phones?, emails?, addresses?, org?, birthday? }`, the
  fields in `download`'s vCard shapes (`phones: [{ number, type }]`, `emails: [{ address, type }]`, `addresses: [{
  street, city, region, postcode, country, type }]`). The name is always on, and needed (`name`). The photo (a file
  hash) is on unless `show.photo` is `false`. Every other field is off until `show.<field>` is `true`.
- **The photo:** send it first with `PUT /api/v1/files` (`X-Plenty-Type: image/jpeg`, `image/png` or
  `image/webp`, at most 1 MB), then put its hash in `photo`. It's read like any record's file (`GET
  /api/v1/files/<hash>`) by everyone who may read the card: everyone at home, never a guest, and only a phone that
  syncs `mycard` ever learns its hash. Refused: a hash nobody sent or that isn't the person's (`photo-missing`),
  another type (`photo-type`), over 1 MB (`photo-too-big`). A card that changes or drops its photo, or is deleted,
  takes the old photo's file with it at once (unless something else still uses that file).
- **Only what's on is kept:** a card carrying a field that's off is refused (`not-shown`), and so is any other field
  (`mycard-field`), a `show` that isn't `{ field: true|false }` (`mycard-show`), someone else's id, an owner other
  than the person, or a group (`mycard`). The phone keeps the rest of its own card to itself, so nothing the owner
  didn't turn on is ever on the server, in a backup, a download or CardDAV.

## Card links (0.36.3, K16, feature `card-links`)

A public link to one contact card, for someone without Plenty: `PUT /api/v1/public-links/contacts/<id>` from the
contact's owner's phone (or `/api/v1/public-links/mycard/<id>` for the person's own card), `{ on, mode: "read",
expiresDays: 1–7, renew }`; the answer is `{ link }`, as for other
public links. A group (`kind: "group"`) has none (404 `not-found`). A card the phone hasn't sent yet answers 404
`not-synced`, so the app can say to wait for the sync.

- **A copy:** the link keeps the card as it was when the link was made (the name, phones, emails, addresses,
  organisation and birthday; never notes, groups or the record's id, and the vCard's UID is new). Later changes
  never show through it; `renew: true` makes a new link with a new copy, and the old one stops.
- **The photo only when chosen:** `photo: true` copies the card's photo into the link too (a JPEG, PNG or WebP of
  up to 1 MB; `no-photo` 404 without one, `photo-type` 409, `photo-too-big` 413). The page then has `photo` (a
  `data:` address) and the vCard a `PHOTO` line; without it, neither.
- **Read only, 7 days at most:** `mode: "write"` is refused (409); `expiresDays` is 1 to 7 (7 when left out). A
  change to `expiresDays` never takes it past 7 days from when it was made.
- **Ended early:** `DELETE /api/v1/public-links/contacts/<id>` stops it at once. Its copy (sealed in `meta`,
  `card-link:<coll>:<id>`) goes with the link: ended, renewed, run out (the next time it's looked at, and every night) or
  its contact deleted.
- **The page:** `GET /api/v1/public` (the `X-Plenty-Link` header, limited by address like every public link)
  answers `{ kind: "card", name, lines: [{ label, value }], photo, vcf, made, write: false }`; `/link#…` shows a small card
  with Save contact (the `.vcf`).
- **Nothing kept about who opened it:** only the link's last use, as a date. The log notes `card-link-made` and
  `card-link-changed` with who and how many days, never the card.

