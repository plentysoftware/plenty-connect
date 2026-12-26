# Plenty Connect protocol, v1

What the Plenty apps and Plenty Connect say to each other. The Kotlin side lives in `plenty-apps`
(`connect/`); this file and that code must agree.

## Finding the server: at home and away

A server has up to two addresses, set on its web page (Settings) or learnt the first time the page is opened:

- **At home**: `http://` is allowed only here (a private IP like `192.168.1.20:8787`, a `.local` name, or Tailscale `100.x`).
- **Away from home**: always `https://` (a domain behind Cloudflare Tunnel, a reverse proxy, or Tailscale Funnel).

A phone tries the home address first with a short timeout (about 2 seconds), then the away address, and
remembers which one worked so the next sync starts there. Same rules and wording as Restock.

## Joining (QR code)

The web page makes a join code (15 minutes, one use) and shows it as a QR code holding:

```
plentyconnect://join?s=<server id>&c=<code>&k=<server key fingerprint>&h=<home address>&a=<away address>
```

The phone makes its own P-256 key pair (Android Keystore; the private key never leaves the phone) and sends:

```
POST /api/v1/join
{ "code": "...", "name": "Jess",            // a new person, or "person": "<id>" for an existing one
  "device": { "name": "Jess's phone", "pub": "<SPKI, base64url>", "app": "talk", "version": "0.1.0", "group": "<Android ID>",
              "install": "<this install's own id>" } }
-> { serverId, deviceId, deviceName, person: { id, name, admin }, house, addresses: { home, away }, box: "<server key>",
     restore: [ <where this app can take its things back from, see below> ] }
```

A code made for a person (on the web page, "Add a device" for Declan) joins that person; otherwise the phone gives a name.
`POST /api/v1/join/preview { code }` says which (`{ house, person: { name } | null, addresses }`) without using the
code up, so the join screen can show the name filled in and locked.

`group` (0.6) is the phone's Android ID, which is the same for every app signed with the Plenty key on that phone
(and different for every other signer). The server keeps only sha256(server id + it), and uses it to show each
phone once, with its apps; a new app on a phone that's already joined takes that phone's name.

**Join once**: the first app to join asks `POST /api/v1/join-codes { apps: [...] }` for a 5-minute code for each
other Plenty app on the phone, and hands each over to that app (signature-protected; only apps signed with the same
key can ask or answer). Each app joins with its own key, as the same person.

Before joining, the phone fetches `GET /api/v1/box` (`{ serverId, key, fingerprint, signing }`), checks that
base64url(sha256(key)) is the `k` from the QR code, and sends the join request over the encrypted link (below).
`signing` (0.20.0) lists the request signatures the server takes (`[1, 2]`, or `[2]`): see Signing.

## The encrypted link

At home the server is often plain `http://`, so every request from a phone that knows the server's key is
encrypted as well as signed. The server keeps a long-term P-256 key (in `keys.json`); its fingerprint is in every QR
code, so a phone can't be fooled by something pretending to be the server.

For each request the phone makes a new P-256 key and works out a shared secret with the server's key (ECDH). Then
HKDF-SHA256 (salt: phone key SPKI ‖ server key SPKI) makes two AES-256-GCM keys, `info` = `plenty-connect-box-v1 request`
and `plenty-connect-box-v1 answer`.

```
X-Plenty-Box: v1 <phone's new key, SPKI, base64url>      (request header)
body: iv (12) | tag (16) | ciphertext                    (empty bodies stay empty)
X-Plenty-Box: v1                                         (answer header; every answer, errors too, is encrypted)
```

The signature covers the plain body and (version 2, 0.20.0) the `X-Plenty-Box` header, so nobody on the way can put
their own key in its place and read the answer. Only the path and timing can be seen on the network. Big map files
(`PUT /api/v1/maps/...`) are sent without it and are checked by their sha256 instead.

**0.20.0: required by default.** Every phone request (and joining) must come over the encrypted link unless the server
sets `PLENTY_REQUIRE_ENCRYPTION=0`. Anything else gets 400 `box`: "This server only takes encrypted requests. Update
the app, or join the server again with a new QR code." (An app that joined before 0.2.0 has no server key: joining
again gives it one.)

## Signing

Every phone request after joining carries:

```
Authorization: PlentyConnect1 d=<device id>, t=<unix ms>, n=<16–48 char nonce>, s=<signature>, v=2
```

`s` is ECDSA P-256 / SHA-256 (DER, base64url). **Version 2 (0.20.0)**, marked `v=2`, signs:

```
plenty-connect-v2\n<METHOD>\n<path with query>\n<t>\n<n>\n<base64url(sha256(body))>\n<box>
```

where `<box>` is the request's `X-Plenty-Box` header exactly as sent, without spaces around it (`v1 <key>`), or `-`
when the request isn't encrypted (a map upload). The body hash is of the **plain** body, as before; for a map upload
it's the `X-Content-SHA256` header's value.

**Version 1** (no `v=`) signs the first six lines only, starting `plenty-connect-v1`. It doesn't cover the box header,
so someone on the network could replace it with their own key and read the answer to a request with an empty body
(every GET). The server still takes it from apps older than 0.20.0, so they keep working until they're updated, with
these limits:

- Once a phone (one device id) has sent one version 2 request, the server remembers it and refuses version 1 in that
  phone's name for good (401 `auth`). Joining again with a new key starts afresh.
- `PLENTY_ALLOW_OLD_SIGNATURES=0` refuses version 1 altogether (426 `update-app`: "Update the app…"); `/api/v1/box` and
  `hello`'s `signing.versions` then say `[2]`. It will be the default once every app signs version 2.
- A phone uses version 2 when `GET /api/v1/box` (or `hello`) lists `2` in `signing`, and keeps using it with that
  server from then on (never going back to version 1 because an answer said so).

Why not tie version 1 to a key the phone registered: the box key is made new for every request, so there's no
"phone's box key" to compare a version 1 request's key with. The safe fix is the signature (version 2).

`hello` (0.20.0) says `signing: { versions: [1, 2], yours: 1 | 2 }`.

Refused (401): clock more than 10 minutes out (`clock`), nonce reused (`replay`), phone removed (`removed`), bad
signature or a version 1 signature from a phone that signs version 2 (`auth`). 426 `update-app`: version 1 where the
server no longer takes it.

## Calls

| Call | What |
|---|---|
| `GET /api/v1/hello?app=&version=&group=&install=` | Who I am (`you.prefix`), the household's people (for sharing), addresses, current `rev`, what I can take back (`restore`) |
| `GET /api/v1/sync?c=contacts,calls&since=<rev>&limit=500` | Changes after `since` that this person can see. `{ changes, until, more }`. Keep asking with `since=until` while `more`. 0.35.5: `&totals=1` adds `totals` and `total` (how many are coming, for "N of M"); `&kept=1` says the app understands `gone: "kept"` (see the end). |
| `POST /api/v1/sync` `{ changes: [...] }` | Send changes (max 1000). Each result is `{ok, rev}`, `{conflict, current}` or `{error}` |
| `PUT /api/v1/files` (raw bytes, `Content-Type`) | Store a picture or attachment, `{ hash }` (sha256, base64url) |
| `GET /api/v1/files/<hash>` | Get it back |
| `POST /api/v1/move` `{ moves }` | Take things over from an old install or phone (0.11, see the end) |
| `POST /api/v1/leave` `{ all }` | This app leaves the server; with `all: true`, every Plenty app on this phone |
| `POST /api/v1/join-codes` `{ apps }` | Join-once codes for the other Plenty apps on this phone |
| `GET /api/v1/history/notes/<id>` | Old versions of a note (kept 30 days), newest first |
| `PUT /api/v1/backups?app=&name=` (raw bytes) | Keep one of this phone's backup files on the server (last 10 per app) |
| `GET /api/v1/backups`, `GET /api/v1/backups/<id>` | This phone's backup files, and one of them |
| `GET /api/v1/maps` | Map regions on the server, and whether phones should get maps here first |
| `GET /api/v1/maps/<name>.mwm` | Download a region |
| `PUT /api/v1/maps/<name>.mwm?version=` | Upload a region, streamed. Sign the `X-Content-SHA256` header (the file's sha256, base64url) in place of the body hash |
| `POST /api/v1/links/refresh` `{ calendar }` | Fetch a calendar link again now (10 an hour per person) |

`hello` (0.20.0) says `features`: what this server can do, so an app checks for a feature rather than comparing
version numbers (compare versions number by number if you must: 0.20.0 is newer than 0.17.0). Today:
`weather`, `mailsettings`, `parcels`, `ha-control`, `music-accounts`, `nowplaying`, `links`, `history-names`, `call-notes`,
`keep-left-out`, `feed-expiry`, `container-delete`; 0.20.3: `budget`, `parcel-limits`, `parcel-share-body`, `budget-receipt-photos`. Older servers have
no `features` (and answer 404 for routes they don't have). `collections` lists `weather`, `mailsettings` and `budget` too.
0.20.3: `hello` also says `limits: { parcels: { maxBytes, perPersonBytes } }`. A server answers `unknown-collection` for a collection it doesn't have (0.20.3 on: reads
are a 400, sends a per-change `error`); 0.20.2 and older answered 400 `collections` for reads and `bad` for sends, so an
app that is newer than its server checks `hello.features` first.

`hello` also says which Plenty apps on this phone are joined (`you.apps`) and its name (`you.deviceName`), and whether Home Assistant is connected (and which to-do lists), so Plenty To Do can show the
Home Assistant badge and leave Home Assistant to the server.

### A change

```
{ "c": "notes", "id": "<app's own id>", "base": <rev it was based on, 0 or missing if new>,
  "share": "private" | "household" | "household:view" | "people:<id>=edit,<id>=view"
           | "household:view;<id>=edit"  (everyone, with exceptions),
  "deleted": false, "data": { ... } }
```

- `base` must match the server's current `rev` for that record, or the answer is a **conflict** with the server's copy.
  The app then merges (or keeps both, for notes) and sends again with the new `base`.
- **0.6: the last change wins.** Send `{ lastWins: true, changes }` and a change based on an old `rev` replaces the
  server's copy anyway (`{ ok, rev, replaced: true }`); what it replaced is kept in the record's versions
  (`GET /api/v1/history/<collection>/<id>`). View-only records still can't be changed.
- Only the owner (the person whose phone first sent it) can change `share` or delete.
- `owner: "household"`: the household's things (made on the web page, or sent by an admin with `"owner": "household"`).
  Every admin owns them (change, delete, re-share); others get what the share says, and with "can change" they can
  delete them too. They stay when an admin is taken off. Home Assistant's things are owned by `"ha"`, shared with
  whoever an admin has given Home Assistant.
- **0.9: each person their own rights.** `people:<id>=edit,<id>=view`: Emily can edit (add, change, delete what's in
  it), Dad can only see it. `household:view;<id>=edit`: everyone can see it, Emily can edit too. The 0.8 forms still
  work: `people:<id>,<id>` (everyone listed can edit), ending `:view` (everyone listed can only see); the server keeps
  them in the new form.
- **0.9: things inside things.** An event in a calendar (`calendar`), a to-do on a list (`listId`), a note in a shared
  folder (`folder`, a `notes` record `{ kind: "folder", name }`), a place on a list (`listId`) and a contact in a group
  (`group`, a `contacts` record `{ kind: "group", name }`) are shared the way their parent is, whatever the phone
  says, and follow it when it's re-shared. Something added to another person's calendar or list by someone who can
  edit it belongs to that calendar's owner; someone who can only view it gets `view-only`.
- **0.32.0: log only, and Little Joey's children.** Everything logged for a Little Joey child (`littlejoey` records
  with `childId`) follows the child's record (`{ kind: "child", name }`). On a child, `<id>=log` (feature
  `log-only`) lets that person (daycare, on their own phone) see the child and its records, add records under it
  with `by` set to themselves, and change or delete only what they logged themselves; anything else is `view-only`.
  Only Little Joey's children have the level. Deleting a child takes its records to Recently deleted with it.
- When someone can't see a record any more (its share changed), their next sync gets it as
  `{ deleted: true, data: null, gone: "unshared" }`, so their phones drop it.
- **0.20.0: whose ids are whose.** Making a record (or making a deleted one again) is refused with `taken` when its id
  says it's someone else's: `dev_xxxxxxxx.<n>` (a phone's own records: only that phone's person), `per_xxxxxxxx.<…>` and
  `<app>-per_xxxxxxxx` (Weather's places, Files' and Gallery's settings: only that person), `household.<…>` (only
  admins), `ha.`, `ha_`, `link_` (only the server). `__proto__`, `constructor` and `prototype` are never ids (`bad`).
  Other ids are as before.
- **0.20.0: sizes.** A record is at most 2 MB of JSON (a note 6 MB): `too-big`. Records (and their kept copies) count
  towards each person's space on the server (`PLENTY_STORAGE_PER_PERSON_GB`) with their files, backups and the map
  regions they added: past it, `full` (deleting always works). Below the server's free-space floor
  (`PLENTY_MIN_FREE_MB`) nothing new is taken: 507 `disk-full`.
- **0.20.0: files.** A file hash in a record only lets people who can see that record download the file when whoever
  wrote it could download it themselves (they sent it, or can see something that uses it). `POST /api/v1/uploads`
  answers `done` only to someone who may already have the file; anyone else sends it like a new one.
- **0.20.0: calendar links.** A `calendars` record `{ kind: "link", url }` from someone who isn't an admin must point at
  the internet: an address at home, on this server, or a name that only means something at home is refused
  (`link-address`; `link-url` for something that isn't an http(s) or webcal link). The server checks every address
  the name has, every time it fetches it, and every redirect (at most 3). Admins' (and the household's) links may
  reach home. The link's address is only sent to admins and the calendar's owner (in sync, conflicts and history); a
  phone that changes the calendar without it keeps the address it has. `/api/v1/links/refresh` tells someone who
  isn't an admin only that it didn't work.
- **0.20.0:** JSON with a key `__proto__`, `constructor` or `prototype` anywhere is refused (400 `json`).
- **0.20.0: only ever the owner's.** `weather` records are always private, whatever `share` says; their ids must be
  `<your person id>.places` or `<your person id>.settings` (else `taken`). A `mailsettings` record asking for any share
  but `private` is refused (`private-only`; leaving `share` out is fine), and its id must be the phone's own
  (`dev_xxxxxxxx.<…>`, Mail uses `<prefix>backup`). Notes' templates (`kind: "template"`) and Wallet's ID cards are
  always private.
- **0.20.0: a call's note.** `calls` may carry `note`, words up to 1000 characters; anything longer (or not words) is
  refused with `note-too-long` (not cut short, so the phone and the server agree).
- **0.20.0: keys an older app leaves out are kept.** When a change leaves one of these keys out altogether, the server
  keeps the one it has: `recordings`: `transcript, markers, format, rate, channels, bitrate, author, device, place`;
  `calls`: `note`; `notes`: `files`; `recipes`: `nutrition, ownShare, bookShares`. **To remove one, send it as `null`**
  (an explicit null clears it). Every other key is still stored exactly as sent.
- **0.20.0: where a recording was made** (`place`) only goes to its owner: never to people it's shared with (in sync,
  conflicts and history), to the web page, or into anyone's download but the owner's own. A change from someone who
  hasn't got it keeps the owner's (above).
- **0.20.0: deleting a container takes its contents.** Deleting a calendar, a to-do list (`kind: "list"`), a notes folder
  (`kind: "folder"`) or a list of places (`kind: "list"`) deletes what's still in it too, by the same hand, so it's all in
  Recently deleted and comes back together. Deleting something that's already deleted answers `ok` (with its `rev`),
  so a phone deleting a calendar and then its events gets no conflicts.
- **0.20.0: sizes and space, in words.** A recording may be 6 MB of JSON like a note (transcripts). `too-big` and `full`
  results carry a `message` to show; 507 `full` answers too (and `used`, `limit`).
- **0.20.0: which collections a device syncs** (what it asks for and sends) is noted, so the web page can say which
  devices use each kind.

The words for a share are the same everywhere: "Only Declan" (the owner; "Only admins" for the household's),
"Everyone in the household (view only)", "Everyone in the household (can edit)", or the people's names with what they
can do: "Emily (can edit), Dad (view only)".

### Calendar links (0.9)

A calendar's owner can make a view-only link anyone can subscribe to in any calendar app:

- `GET /api/v1/feeds/calendars/<id>`: the link, if it has one (`{ token: null }` if not).
- `POST /api/v1/feeds/calendars/<id>` `{ renew?: true }`: makes it (or a new one; the old one stops working). Answers
  `{ token, url, webcal, outside }`. `url` uses the server's away-from-home address when it has one (`outside: true`).
- `DELETE /api/v1/feeds/calendars/<id>`: turns it off.
- 0.20.0: `POST` takes `expiresDays: 1 | 7 | 30 | 90 | 365` (left out or null: never); the answer and `GET` say `expires`
  (ms, or null). After that the link stops working by itself. Giving `expiresDays` to a calendar with a link makes a new
  one. An admin can turn **Share calendar links** off for a person: their links stop working, and `POST` answers 403
  `share-links-off`. The web page makes the household's calendars' links (`/api/v1/web/feeds/calendars/<id>`).

### Calendar links anyone can add (0.20.0)

- `POST /api/v1/links { name, url, color?, refresh?, share?, owner? }`: anyone in the household adds a link the server
  fetches (it checks it first). Shared with the household, view only, unless `share` says otherwise (always made view
  only). An admin may say `owner: "household"`. Someone who isn't an admin can only use internet addresses
  (`link-address`, `link-url`, with plain words). 20 a person. Plenty Calendar's **Share with family** sends a link that
  was only on the phone this way (then drops its own copy).
- `PATCH /api/v1/links/<id> { name, color, refresh, share }` and `DELETE /api/v1/links/<id>`: its owner only (admins for
  the household's). Deleting takes its events.
- `GET /api/v1/sync` gives the link's `url` to its owner and admins only, as before.

### Sending files, photos and videos to someone (0.20.0, Plenty Files; 0.20.2, Plenty Gallery)

A mailbox for handing over, not storage. Each device that can take files publishes an inbox key
(`PUT /api/v1/inbox-key { key, app }`, P-256 SPKI base64url). The server accepts any app name for an inbox key (cut to 40
characters, then only lower-case letters, digits and dots kept), and each app lists only the devices with its own name
(`files`, `gallery`), so one app's parcels never show in another. The sender picks a person from `GET /api/v1/people`,
seals the file and its name on the phone (a fresh file key, wrapped for each of their devices), and sends:

1. `POST /api/v1/parcels { to, keys: { deviceId: wrappedKey }, name, size, sha256 }` → `{ id, expires }`
2. `PUT /api/v1/parcels/<id>/body` with the sealed bytes, streamed, signed like a map upload (sign the
   `X-Content-SHA256` header, which must be the parcel's `sha256`). Not over the encrypted link: it's sealed already.
3. The recipient's device lists `GET /api/v1/parcels` (only ones with a key for it), gets
   `GET /api/v1/parcels/<id>/body` (streamed, not boxed), then `DELETE /api/v1/parcels/<id>`.

The server keeps the bytes as they came and never sees the file or its name. A parcel goes 7 days after it's sent;
an upload that never finished goes after a day. Limits (admin): the biggest parcel (2 GB), and what may wait for one
person and from one person (10 GB each): 413 with words to show. What you sent counts toward your space until it's
picked up (507 `full`). Removing a device removes its inbox key; deleting a person deletes their parcels both ways.

0.20.3:

- **Limits phones can read.** `GET /api/v1/parcels/limits` → `{ maxBytes, perPersonBytes }`, and the same in `hello` as
  `limits.parcels`, so an app can say no before it spends a long time sealing a big send. Check `hello.features` for
  `parcel-limits`.
- **One body for several people.** A big video sent to three people is sealed once and sent once: the first
  `POST /api/v1/parcels` goes as before; each later one adds `sameBodyAs: <that parcel's id>` (same `size` and `sha256`, same
  sender) and gets its own `keys` and `name`. The bytes are kept once, ready for all as soon as they're in (the answer
  has `uploaded: true` when they already are, so there's nothing to upload), and removed when the last parcel using them
  goes. A body someone shares counts once toward what the sender has waiting; each person's own waiting still counts in
  full for them. 409 `body-gone` when the earlier parcel has gone, or isn't the sender's or these bytes: send it whole.
  Check `hello.features` for `parcel-share-body`.

### Budget (0.20.3, Plenty Budget)

The `budget` collection (`hello.features` has `budget`): accounts, categories, entries (`txn`), plans, bills, goals and
the items read off receipts, always private to the person (asking to share is refused: `private-only`; admins don't
see amounts or notes on the web page, only the names of accounts, goals and bills and a count of the rest). Records say
what they are in `data._kind`, and their ids are `<kind>.<local id>` (up to 115 characters). Budget's starter accounts
and categories have the same id for everyone, so the server keeps each record under `<person id>.<id>` and takes the
person's id off again on the way out: ids are unique per person, and phones always send and get the id Budget uses.
Money is a whole number of cents (0 to 9,999,999,999,999). A record over 16 KB, text over 200 letters or a receipt with
more than 200 items is `too-big`. A receipt can carry its photos (`hello.features` has `budget-receipt-photos`): a
`files` list of up to 4 `{ id, name, mime, size, hash }`, each a JPEG, PNG or WebP of up to 8 MB (`too-big` over that),
uploaded first with `PUT /api/v1/files` and kept by hash like Warranty's, only ever its owner's. `image`, `text` and a
bare `hash` on a receipt, and any picture field on an item, are refused (`bad`). It's in server backups (photos
included), in a person's download (`budget`, as `.json`, or a `.zip` with `budget.json` and `receipt-photos/` when
receipts have photos), and goes 30 days after the person is removed with their data, like the rest.

### Home Assistant for apps (0.20.0, Plenty Clock)

Only for people an admin gave Home Assistant (403 `ha-access`), and only when it's connected (409 `ha-off`):

- `GET /api/v1/ha/entities?domains=light,scene,script,switch` → `{ entities: [{ entity, name, domain }] }`: only entities an
  admin ticked on the web page's Home Assistant tab (**For apps**).
- `POST /api/v1/ha/service { domain, service, data }`: `turn_on`, or `turn_off` (not scenes), on one ticked entity
  (`data.entity_id`); lights may add `brightness_pct` (0–100, whole) and `transition` (0–7200 s). Anything else is 400;
  not ticked is 403 `not-allowed`.
- `POST /api/v1/ha/tag { tag }` (0.34.0, feature `ha-tags`): a Home Assistant tag read on the phone, passed on as a tag
  scan, only when an admin allows tag scans (see 0.34.0: Plenty Code Scanner).
- `POST /api/v1/ha/event { type, data }`: `type` matches `^plenty_[a-z_]{1,40}$`; `data` is flat (words, numbers,
  true/false, names of letters, digits and `_`), under 2 KB. The server adds `person` (the person's name), replacing any
  the phone sent.
- 30 of these a minute per person (429 `slow`).

### Music servers and Carry on (0.20.0, Plenty Music)

`GET /api/v1/music/accounts`, `POST /api/v1/music/accounts/link`, `PUT` and `GET /api/v1/music/nowplaying`: see
[api.md](api.md). The admin key never leaves the server. When Jellyfin won't let the server approve a Quick Connect code
with the admin key, the answer is 409 `quick-connect-failed`: show the password form (filled in from `me`). Emby is 409
`no-quick-connect`. What's playing is kept sealed per person and `deviceId`, 7 days, at most 400 songs; it isn't a sync.

### Price Tracker (0.21.0, Plenty Price Tracker)

Collection `pricetracker` (feature `pricetracker`), always private, ids per person: `<person>.t-<thing id>`
(`{ kind: "thing", … }`) and `<person>.settings` (`{ kind: "settings", changed, settings }`). The server keeps them as they
come. It never looks up a product or a price, and never fetches a thing's `url` or `image`.

### Apps turned off (0.21.0)

`hello.apps` is the apps that are on (feature `app-switches`). An app that's off gets 403 `app-off` with words to show, from
everything but hello, leaving and joining. Keep what's waiting to be sent: it goes when an admin turns the app on.

0.30.0 (feature `apps-first-sync`): each app is on, off, or not decided yet. Apps left unticked at setup are undecided. The first time any phone syncs an undecided app (anything but hello, leaving and joining), the server switches it on and the sync goes through; the audit log notes `app-on` with `{ app, device, first: true }`. An app an admin turned off stays off: its phones get 403 `app-off` with "Can't sync <App>. Your admin has turned it off on this server. Ask them to turn it on. Nothing on this phone is lost." Restock follows the same rule when it joins. `hello.apps` still says `true` only for apps that are on, so an undecided app reads `false` until its first sync.

### 0.31.0

- **`shifts`** (feature `shifts`): Plenty Calendar's saved shifts (name, start, end, which calendar, colour). Always the person's own: any share asked for is kept `private`, as `weather`. They have their own collection because Calendar 0.20.x turns every `calendars` record into a calendar; old phones never see them. Download data includes them under Calendar.
- **Storage per person** (feature `storage-per-person`): an admin sets each person's room in gigabytes on the web page (`PATCH /api/v1/web/people/<id>` with `storageGb`: a number from 0 to 100000, `0` for no limit, `null` for the server's own `PLENTY_STORAGE_PER_PERSON_GB`, 20 to start). It's kept in `meta` (`storage-limit:<person>`), so the database's tables don't change. Records, files, map regions and backups all count. Past it a phone gets `full`: "…ask whoever runs the server to give you more room."
- **Backups of any size** (feature `backup-any-size`): a phone sends a big backup as a file (`PUT /api/v1/files`, which can be sent in parts), then `POST /api/v1/backups/file` with `{ app, name, hash }`. The list (`GET /api/v1/backups`) gives `file` for these; `GET /api/v1/backups/<id>` answers 409 `use-file` with `file`, and the phone reads it through `/api/v1/files/<hash>` (in parts with `offset` and `length`). It counts once (as the file). The newest 10 per app are kept, as before. Going back to 0.30 leaves these rows unreadable there (a 0.30 server can't serve them); everything else reads as before.
- **Music requests ready** (feature `music-requests-ready`): a sent request becomes `ready`, with `readyAt`, once Lidarr has every track of the album (or the artist's albums) asked for. Checked when the phone asks for its requests, at most every 5 minutes.
- **Warranty receipts** in Download data: receipts kept on their own (`kind: "receipt"`) go in `receipts.json`, with their files under `files/`.

### 0.32.0: Little Joey

- **`littlejoey`**: Little Joey's children (`{ kind: "child", name, … }`) and everything logged for them (entries, timers, family notes, Need a hand? calls), one collection with a `kind` in each record. A record with `childId` follows its child's share and belongs to the child's owner (as an event in a calendar); deleting a child takes what's logged for it to Recently deleted. The web page never names or shows any of it, even shared with everyone: an admin sees that Little Joey has data, its phones, and Download data.
- **Log only** (feature `log-only`): see Sharing. `<person>=log` on a child, kept as written. Apps that don't know the level read it as their share's default; the server never lets a log only person change what they didn't log.
- **The live channel** (feature `live`): `POST /api/v1/live` with `{ since, c: [collections] }` (up to 20), signed and sealed as every call. It answers at once when something this person can see changed since `since`, else waits up to about 25 seconds (`PLENTY_LIVE_HOLD_MS`) for a change, with `{ changed: [collections], nudges: [{ id, data }], cursor }`. `nudges` are Little Joey's `nudge` records from or to this person. Carry on from `cursor`, then pull with `GET /api/v1/sync` as usual. One waiting poll per phone: a newer one answers the older at once. 400 `collections` with no known collection, 400 `since` for anything but a whole number.

### 0.33.0: Plenty Bookmarks

- **`bookmarks`** (features `bookmarks`, `public-folders`): Plenty Bookmarks' links (`kind: link`, in `folder`), folders (`kind: folder`, in `parent`), smart folders, Rules, separators, each person's own `mine` records (`<person>.<link>`: reading list, favourites, where they're up to) and their `lock` record. A link follows its folder's share and a folder follows the folder it's in; `unsorted` is every person's own and never a container. `mine`, `lock`, `rule` and `smart` records are always private. A locked folder's records keep `kind`, `folder`, `parent` and `locked` in the open and the rest in `sealed` (end to end: the server can't read it). A shared folder may have a read-only public link (titles, addresses, sites, tags and dates; never notes or page copies) with an RSS feed.

### 0.34.0: Plenty Code Scanner, Plenty News, Plenty Health, Plenty Find and Plenty Refuel

- **`codes`**: Plenty Code Scanner's scanned and made codes, folders, styles, count lists, My card and search sites, one collection with a `kind` in each record (`code`, `folder`, `style`, `count`, `mycard`, `searchsite`). Private unless the phone shares it (Code Scanner 0.1.0 shares nothing). Centre pictures go up as files (`PUT /api/v1/files`) and are named in the record by their hash, so they're counted in the person's storage and only someone who can see the record can get them. Deleting goes to Recently deleted, as everywhere. The web page never names or shows any of it: it says Code Scanner has data, lists its phones, and has Download (a `.zip` with `codes.json` and the pictures under `pictures/`). App key `codescanner` (`org.plentysoftware.codescanner`).
- **Home Assistant tags** (feature `ha-tags`): `POST /api/v1/ha/tag` with `{ tag }` (a Home Assistant tag's id, up to 200 characters; `/api/ha/tag` is the same call), signed and sealed as every call. The server passes it on to Home Assistant as a tag scan: the `tag_scanned` event with `{ tag_id, person, device }` (the person's and the phone's names), which Home Assistant's tag automations listen for. Only when an admin has ticked **Allow tag scans** on the web page's Home Assistant tab (`PATCH /api/v1/web/ha { tags: true }`; `GET /api/v1/web/ha` says `tags`), off until then; otherwise 403 `ha-tags-off`: "Tag scans through Plenty Connect are off. An admin can turn them on in Plenty Connect's Home Assistant settings." Only for people who have Home Assistant (403 `ha-access`); 400 `tag` for a missing or too long id; 30 a minute per person with the other Home Assistant calls. `hello`'s `homeAssistant` says `tags: true | false` when it's connected, so the app can tell before trying.
- **`news`** (feature `news`): Plenty News' feeds (`kind: feed`, in `folder`), folders (`kind: folder`, with `icon` and `colour`), and each person's own `read` (story keys per feed per month), `like`, `saved`, `history` and `today` records, which are always private. A feed follows its folder's share. A feed's `login` comes sealed end to end and is kept as it came. The web page never names or shows any of it; Download has `news.json` and `news.opml` (the feeds in their folders, never a login).
- **`health`** and **`cycle`**: Plenty Health's food, water, workouts, sleep, weight, fasts, goals and what a phone read from Health Connect (`kind: reading`), and the cycle in its own collection, both under the one Health switch. Both are **private only**: a share asked for is kept private, as Weather's records and Calendar's shifts are. The web page never shows any of it, only that it's there, with Download data. Health checks `hello.collections` for `health` (and `cycle`) before it syncs.
- **`find`** (features `find`, `people-photos`, `maps-tiles`): Plenty Find's records, each filtered for its reader by the owner's visibility record; watching through the live channel; share-for-a-while links (a plain page that ends by itself, the one thing of Find's a browser shows); person photos; country maps for Find and Refuel served by range under a day-long map token; Home Assistant home-or-away for people an admin ticks; the nightly clean-up by each person's Keep. Details in api.md. The web page never shows Find's records.
- **`refuel`** (features `refuel`, `refuel-prices`, `refuel-chargers`): Plenty Refuel's cars, saved places, discounts, alerts and fill-ups, private unless shared (a car can be shared with the household). The server fetches fuel prices and chargers with keys an admin sets for each state on the web page or in the Plenty Connect app (never sent to phones) and serves them under `/api/v1/refuel/…` (api.md). The web page never shows Refuel's records.

### Next batched update: Plenty Talk's scam reports

- **`scam-reports`** (feature `scam-reports`): Plenty Talk's own "This is a scam" numbers, `{ number: <the last nine digits>, at: <ms> }`, one record per number, under Talk's switch. **Private only**: a share asked for is kept private, as Health's records are; the person's other phones get them, nobody else does. The web page never names or shows them, only that Talk has data, with Download data. Talk checks `hello.collections` for `scam-reports` before it syncs them; on an older server they wait on the phone and contacts, calls and texts sync as before.

### 0.35.3: Plenty Talk's colours and call notes

- **`talk-extras`** (feature `talk-extras`): Plenty Core 0.34.3's family store for Plenty Talk, shared by Talk, Phone, Messages and Contacts on one phone: a person's colours and call notes, one record per key, id `<person>.<key>` with keys `colour:<…>` and `note:<the last nine digits>:<start ms>` (a long or odd key is hashed into the id by Core), data `{ value, changed }` where the newest `changed` wins on the phone and a `null` value is a removal that travels. Under Talk's switch. **Private only**: a share asked for is kept private, as scam reports are; the person's other phones get them, nobody else does. The web page never names or shows them, only that Talk has data, with Download data. Core checks `hello.collections` for `talk-extras` before it syncs them; on an older server they stay on the phone.

### 0.36.0: the household's scam list

- **`scam-list`** (feature `scam-list`, X4): the numbers someone in the household marked as a scam with "Warn my household" ticked, `{ number: <the last nine digits>, at: <ms> }`, one record per number, shared with the household (`share: "household"`), under Talk's switch. Everyone's Talk warns on them; a person's own reports stay in `scam-reports`. The web page never names or shows them, only that Talk has data, with Download data. Talk checks `hello.collections` for `scam-list` before it syncs it.

### 0.35.3: each app's last sync in hello

- **Feature `sync-report`:** hello's `you.apps[]` (each Plenty app on this phone) has, beside `app`, `version` and `synced`, the app's last sync as the server saw it: `got` (records in its last fetch, every page of it), `sent` (changes in its last send) and `refused` (of those, refused). The Plenty Connect app's Home says "Synced 20 minutes ago · 14 things" from it (Plenty Core's `client::app_reports`) without asking each app. Kept until the server restarts; until an app syncs again it's 0.

### Public links (0.21.0)

Feature `public-links`: `/api/v1/public-links/<calendars|notes|todo>/<id>` (api.md). The page is `<server>/link#<token>`.
What someone changes through a link arrives as an ordinary change (new things have ids starting `pub_`).

### Who changed a note (0.20.0)

`GET /api/v1/history/<collection>/<id>`: each version has `byName` (the person's name, even if that phone was removed;
"the web page", "Home Assistant" or "a calendar link"), `deviceName` and `app` (the app's name), beside `by` as before.
- `GET /api/v1/feed/<token>.ics`: the calendar as iCalendar, no sign-in (the token is the key).

## What's in a record

| Collection | `data` |
|---|---|
| `contacts` | `{ name: {given, family, middle, prefix, suffix, display}, phones: [{type, number}], emails: [{type, address}], addresses: [{type, street, city, region, postcode, country}], org, birthday, notes, groups: [], photo: <file hash>, starred }` |
| `calls` | `{ number, name, type: incoming\|outgoing\|missed\|rejected\|blocked, start: <ms>, duration: <s>, sim, note: <up to 1000 characters, 0.20.0> }` |
| `messages` | `{ thread, addresses: [], type: in\|out, body, date: <ms>, read, sim, parts: [{type, file: <hash>, name}] }` |
| `calendars` | `{ name, color, kind: own\|household\|link\|ha\|holidays\|birthdays, url (links), refresh }` (each phone can show its own colour) |
| `events` | `{ calendar, title, start: <ms>, end: <ms>, allDay, tz, location, notes, rrule, reminders: [<minutes before>] }` |
| `notes` | `{ title, path: "Folder/Sub/Title.md", text, tags: [], pinned, modified, folder, locked, files: [{ name, hash, size, type }] }` (locked notes: `text` and the files are sealed on the phone; the server never opens them, and the web page never shows or changes them). A folder: `{ kind: "folder", name, path }`. A template (0.20.0, always private): `{ kind: "template", name, path: ".templates/<name>.md", text, files }` |
| `todo` | `{ list, listId, title, done, due: <ms>, notes, order, ha: <Home Assistant item uid> }`, or a list itself: `{ kind: "list", name, list, color, shopping: true (0.20.0: a shopping list, shown in the web page's shopping view) }`. Plenty Recipes' shopping items (ids `<prefix>shop<16 hex>`) count as shopping too. |
| `contacts` (family) | the household's: `{ name, phones: [], emails: [], notes, family: true }` |
| `places` | `{ list, name, lat, lon, note, color }` |
| `tracks` | `{ name, file: <hash of .gpx>, length, start }` |
| `settings` | `{ app, values: {...} }` |
| `alarms` | an alarm `{ kind: "alarm", hour, minute, days: [1-7, Monday first], label, on, sound, vibrate, snooze }`, a saved timer `{ kind: "timer", label, seconds }`, a world clock `{ kind: "city", zone, name, order }`, and (Clock 0.5) an alarm group `{ kind: "group", name }`, saved stopwatch times `{ kind: "laps", label, laps }` and Clock's settings `{ kind: "settings", … }` (one per phone; not shown on the web page) |
| `recordings` | `{ name, file: <hash of the audio>, ext, seconds, made: <ms>, size, starred, note }`, and (Voice Recorder 0.5) `transcript: [[startMs, endMs, "text"]], markers: [ms], format, rate, channels, bitrate, author, device, place: "lat,lon"` (`place` only ever goes to the owner) |
| `weather` | (0.20.0, always private) `<person id>.places`: `{ kind: "places", changed, places: [{ id, name, area, lat, lon, mine, geohash }] }`; `<person id>.settings`: `{ kind: "settings", changed, weather, look, radarKm }` |
| `mailsettings` | (0.20.0, private only) one per phone, id `<prefix>backup`: `{ v, at, device, accounts, salt, iter, iv, box }`. `box` is sealed on the phone with the person's passphrase; the server never opens it, never shows it, and never puts it in a download |
| `wallet` | a card, pass or ID card: `{ kind: "card"\|"pass"\|"id", name, number, format: <ZXing barcode format, or "NONE">, shown, colour: "#RRGGBB", group, note, balance, unit, from: <ms>, expiry: <ms>, starred, archived, front: <hash of a photo>, back: <hash of a photo>, pass: <hash of the .pkpass>, when: <ms, for passes>, where, made: <ms> }`. An ID card is always private: the server ignores any other share for it. |
| `recipes` | a recipe (Plenty Recipes): `{ name, description, ingredients: [<line as written; "## " starts a heading>], steps: [<text>], notes, prepMinutes, cookMinutes, totalMinutes, serves, yield, effort: "easy"\|"medium"\|"project", tags: [], books: [], sourceUrl, sourceName, photoFile: <hash of the photo>, created: <ms>, modified: <ms> }` |
| `mealplan` | a meal on the plan: `{ day: "yyyy-MM-dd", slot: "breakfast"\|"lunch"\|"dinner"\|"other", text, recipe: <the recipe's record id>, serves, name: <a label for the web page> }`. Shared with the household when the phone's Family meal plan is on. |
| `warranties` | a warranty (Plenty Warranty): `{ kind: "warranty", name, brand, model, serials: [], category, tags: [], vendor: <where it was bought>, type, purchaseDate: "yyyy-MM-dd", price, currency, lifetime, years, months, days, expiresOn: <an end date typed in, wins over the length>, expires: <the end worked out, "yyyy-MM-dd", "lifetime" or "">, url, notes, archived, remind: [<days before>] or absent for the usual, cover: <a file's id>, files: [{ id, name, kind: "receipt"\|"photo"\|"manual"\|"other", mime, size, hash }], claims: [{ id, date, status: "Submitted"\|"In Progress"\|"Approved"\|"Denied"\|"Resolved"\|"Cancelled", number, description, resolution, resolvedDate, files: [...] }], created, updated }`. Also in this collection: `household.warranty-defaults` (owned by the household, `household:view`: `{ kind: "defaults", remind, hour, soonDays, expired, claimDays, newPlace, defaultMonths }` (0.20.0: `defaultMonths`, how long a new warranty lasts to start with, 1–1200, 12 by default), the reminder settings an admin sets for everyone, from the web page or the app) and each person's own `<device>.reminders` (`{ kind: "prefs", ... }`, private). |
| `photoshares` | photos sent to family (Plenty Gallery): `{ kind: "photos", name, files: [{ id, name, mime, size, hash, taken }], to: [<person ids>], got: [<person ids who have them>], sent: <ms> }`, shared with those people "can edit" (so each can tick themselves off in `got`) or the household. The sender's phone deletes it once everyone in `to` is in `got`, or after 30 days, and the files go with it. Plenty Gallery never backs photos up to the server. |
| `planthomes` | a home in Plenty Plants: `{ name, place, lat, lon, climate, spots: [{ id, name, light, outdoors, lux, luxAt }], created }` (0.16) |
| `plants` | a plant (Plenty Plants): `{ name, scientific, family, homeId, spotId, status, careKey, every: {}, last: {}, snoozed: {}, toxicity, lightNeed, potCm, notes, photos: [hash], log: [{ id, kind, at, by, text, photo }], parentId, sensor, dryBelow, created, changed }`. `homeId` and `parentId` are record ids (0.16) |

## Done by the server

- **Home Assistant**: every minute. To-dos on Home Assistant lists (`haList` is the list's entity, `ha` the item's uid)
  are sent to Home Assistant first, then Home Assistant is read back. Records it writes have `by: "ha"`. 0.20.0: only
  Home Assistant's own to-dos, and ones shared with the household by someone an admin has given Home Assistant, go to
  Home Assistant; one that stops being shared with the household is taken out of it.
- **Calendar links**: a `calendars` record with `kind: "link"` and `url` is fetched on its `refresh`
  (`hourly`, `daily`, `weekly`); its events are written as `events` with `readOnly: true`, shared view-only.
- **Backups**: every night after 3 am, kept 1/3/6/12 months or until deleted.

## Errors

Every error is `{ error: <code>, message: <plain words to show the person> }` with an HTTP status.

0.20.0 adds: 400 `box` (needs the encrypted link), 426 `update-app` (needs a newer app), 409 `name-taken` (someone on
the server already has that name or one that looks the same), 429 `slow` (too many tries: wrong passphrases per
address and per name; and per person, Pl@ntNet identifications 30 a day, AI questions 20 an hour, calendar link
refreshes 10 an hour, music requests 30 an hour, Home Assistant calendar changes 30 a minute), 507 `full` / `disk-full`,
413 `too-big` (a download over `PLENTY_DOWNLOAD_MAX_GB`). In sync results: `taken`, `too-big`, `full`, `link-address`,
`link-url`; and (later in 0.20.0) `private-only`, `note-too-long`. Also 0.20.0: 413 `too-many-waiting` / `too-much-sent`
(parcels), 403 `share-links-off`, `ha-access`, `not-allowed`, `not-linked`, `taken`, `quick-connect-off`, 409 `ha-off`,
`quick-connect-failed`, `no-quick-connect`, `locked` (the web page changing a locked note), 429 `slow` also for Home
Assistant for apps (30 a minute), music sign-ins (10 a minute), new calendar links (10 an hour) and parcels (60 an hour).


## Leaving, removing people, and the recycle bin (0.9.1)

- `POST /api/v1/leave` (signed): no body, just this app; `{ "all": true }`, every app on this phone;
  `{ "everywhere": true, "deleteData": false|true }`, the person leaves the server altogether (every phone of theirs).
  Their data is kept, or deleted 30 days later (`deleteAt` in the answer). The only admin can't leave altogether.
- `DELETE /api/v1/web/people/<id>?data=keep|delete` (admin): the same, done by an admin. `?now=1` deletes someone
  already in the recycle bin for good, straight away.
- `POST /api/v1/web/people/<id>/keep|delete-later|back` (admin): keep their data after all, have it deleted in 30
  days, or bring them back onto the server (their data kept). A QR code made for someone in the bin brings them back too.
- The overview and users lists carry `removed`: the recycle bin, each with `gone` (when), `deleteAt` (or null) and
  `records` (how many things they own). The server deletes anyone whose `deleteAt` has passed, once a minute.
- An app joining again on a phone it was on before (same phone group, person and app) gets its old device record
  back, with the new key, so what it already put on the server is still its own and nothing is copied. The old key
  stays shut out. From 0.11 only the **same install** does (see below).
- Device lists asked for from a phone mark that phone's entry `here: true`, so it isn't offered for removing.

## Reinstalls, the new app ID and new phones: your things come back (0.11)

Each app names the records it sends `<device id, first 12 characters>.<the phone's own id>`. The phone's own ids are
its database's, so a reinstalled app numbers its things from 1 again. Before 0.11 a reinstall on the same phone was
given the old install's device back, thought the old install's things were its own and already on the phone, skipped
them, and wrote its new things over them.

- **`install`**: each app makes a random id once (16–64 characters of `A–Z a–z 0–9 _ -`) and keeps it until it's
  uninstalled. It's sent when joining (`device.install`) and with `hello` (`?install=`).
- **The same install** joining again (it left, or was removed) gets its old device back, as before.
- **A new install** (reinstalled, or the new app ID, on the same phone: the same `group`, person and app) gets a device
  of its own, and the old installs of that app on that phone are **replaced**: taken off the server (their requests get
  401 `replaced`), left out of the phone lists, and never "your other phone". A reinstall that joined on 0.10 (two
  devices for one app on one phone) is sorted out the same way the first time the 0.11 app says `hello` with its install.
- **`restore`** (in the join answer and in `hello`): where this app can take its things back from: the person's devices
  for the same app that are off the server (replaced, left or removed) and still own things there.
  `[{ prefix: "dev_abcdefgh.", name, removed, replaced, samePhone, records }]`.
- **`you.prefix`** (in `hello`): the start of this device's own record ids.

### Taking things over

The app pulls from `since=0`, and for each record it owns whose id starts with a `restore` prefix (or with its own
prefix, but isn't on the phone and wasn't sent from it: a reinstall that joined on 0.10 was given its old device),
it makes the thing again on the phone, then moves the record onto its own name:

```
POST /api/v1/move  { moves: [{ c, from, to }] }        (max 1000)
-> { results: [{ c, from, to, ok, rev, merged } | { c, from, to, error }], rev }
```

- `from`: a record this person owns, from a `restore` prefix or this device's own. `to`: an id starting with this
  device's prefix. Errors: `bad`, `not-yours` (someone else's, or a phone of yours that's still on the server: a
  phone of its own), `gone`, `taken` (`to` is someone else's).
- The record keeps its data, owner, sharing, history (notes' old versions) and calendar link. What's inside it comes
  with it: a calendar's events, a list's to-dos and places, a folder's notes, a group's contacts, and the meals on the
  meal plan that use a recipe now name `to`. Move parents before what's in them.
- If `to` is already there (the app made the same thing again before restoring, like the default "Local calendar"),
  the two are **merged**: `from` goes (its copy is kept in `to`'s versions), and what was inside it moves to `to`.
- Every phone that could see `from` is told it's deleted, and gets `to` as a new record.

## Nothing goes for good straight away (0.11.1)

The server keeps a copy, for 30 days, of anything that's **deleted** (from any app, the web page or Home Assistant)
and of anything **written over by another phone or person** (a reinstall sending its own over the old install's,
a change that won over someone else's). Notes keep every change, as before. Ordinary changes a phone makes to its
own things aren't copied, and calendar link events aren't kept (they're fetched again from the link). Files a
deleted thing used (photos, recordings) wait 30 days too. The copies are in Recently deleted on the web page and in
the Plenty Connect app (Run the server), with Put back. A person deleted from the recycle bin goes with their copies.

## All-day events (0.12)

An all-day event's `start` and `end` are midnight UTC of its first and last day (the last day included), as Plenty
Calendar 0.10 and later send them. Phones before that sent their own midnight (first day) and noon (last day); the
server reads a day that isn't midnight UTC in the event's `tz` (the server's own time zone if it has none), so the
.ics, calendar feeds and Home Assistant show both on the right days.

## Too big (0.12)

A request bigger than its limit is answered `413 { error: "too-big" }` (with `Connection: close`), not a dropped
connection: a phone can tell "too big for this server" from "can't reach the server".

## Big files (0.12)

A phone sends a file up to 8 MiB with `PUT /api/v1/files` as before. Bigger files (a long recording, up to 4 GiB) go
in pieces of 4 MiB, each a request of its own, so a dropped connection costs at most one piece:

1. `POST /api/v1/uploads { size, sha, type }`, where `sha` is the file's SHA-256 in base64url. The answer is
   `{ id, offset, size, piece }`, or `{ done: true, hash }` when the server already has that file. Asking again for
   the same file from the same phone gives back the same upload and how far it got.
2. `PUT /api/v1/uploads/<id>?offset=<n>` with the raw bytes of the piece that starts at `n`. Every piece but the last
   is exactly `piece` bytes. A piece at the wrong place is answered `409 { error: "offset", offset }`: carry on from
   that offset. After the last piece the server checks the SHA-256 and answers `{ done: true, hash }`, or
   `400 { error: "checksum" }` (start again).
3. Use `hash` in the record like any other file.

The room an upload takes counts against the person's space from the start. Uploads nobody finishes are dropped after
7 days.

Getting a file: `GET /api/v1/files/<hash>` gives it whole up to 48 MiB (bigger ones are `413 too-big`).
`GET /api/v1/files/<hash>/info` gives `{ hash, size, type, piece }`; then `GET /api/v1/files/<hash>?offset=&length=`
gives a part of up to 8 MiB at a time. Plenty Apps' shared code (`ConnectClient.uploadFile` and `downloadFile`) does
all of this.

## 0.35.3: the activity log on the web page (`activity-log`)

`GET /api/v1/web/activity` (admins only, on the web page or an admin's phone) reads the activity log the server has kept since 0.1 (90 days): newest first, each line in plain words with today's names for the people and phones it names, filtered by person, phone, app and time, searched, and given a page at a time (`before` is the last line's `id`). It shows only what the log holds: what was done and by whom, never a title, a note or anything else from anyone's data. See api.md for the query and the answer.

## 0.35.5: "N of M" (`sync-totals`)

`GET /api/v1/sync?c=…&since=…&limit=…&totals=1` adds, beside `changes`, `until` and `more`:

```
"totals": { "contacts": 1204, "calls": 5120 },   // every asked collection, 0 included
"total": 6324
```

- **What it counts:** the changes this person gets in each asked collection with a rev after the request's `since`, **this page included**: every page still to come from where this request starts. It counts the way `changes` sends them (yours, what's shared with you, the household's for admins, "unshared" removals; a delete made from Plenty Connect only only with `kept=1`). Nothing is opened to count, so it is quick even on a first sync.
- **Never fewer than will come.** Plenty Find's per-reader visibility can leave out a few more than counted; the app treats the last page (`more: false`) as done whatever the count says.
- **How the app uses it** (Plenty Core): ask with `totals=1` (on every page, or the first page only). At a page with `total = T`, after `N` records already received in this pull, the whole pull is `M = N + T`; show "N of M", and "N so far" on a server without the feature (no `totals` in the answer). The restore after joining is the same `GET /api/v1/sync` from `since=0`, so the same words apply to it. Without `totals=1` the answer is as before.
- Feature check: `hello.features` contains `sync-totals`.

## 0.35.5: deleting from Plenty Connect only (`delete-kept`)

The web page can delete data (api.md, `/api/v1/web/delete`): **everywhere** (an ordinary delete; phones take theirs off at their next sync) or **from Plenty Connect only** (phones keep theirs, and never send them again). For the second:

- The record is deleted on the server (Recently deleted for 30 days), and kept on the server's `dropped` list.
- **An app that doesn't ask with `kept=1`** (every Plenty Core so far) is never sent that delete, so it keeps its copy. If it sends the record again (an edit, a resend, its own delete), the answer is `{ c, id, ok: true, rev, owner, share, dropped: true }` and nothing is stored. An app takes `ok` as sent, so it never sends it again. A person who couldn't see it gets `taken`.
- **An app that asks with `kept=1`** gets the delete as `{ c, id, rev, owner, share, deleted: true, data: null, gone: "kept" }`. It keeps its copy, forgets the server's rev for it, and marks it as only on this phone (Plenty Core's `removed_here`-style ledger the other way round: never sent, still shown), so it isn't sent again. A fresh install pulling from 0 gets only that line, and has nothing to keep.
- **Putting it back** (Recently deleted on the web page or a phone), or anything else that makes the record live again, takes it off the list: it comes down to every phone as a change, and phones' sends of it are taken again.
- Something made again on a phone (for example a fresh install reading the phone's own contacts again) has a new id: it is new to the server, and syncs as usual.
- Feature check: `hello.features` contains `delete-kept`.
