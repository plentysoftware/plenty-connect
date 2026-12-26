# Security and privacy

Plenty Connect is the household's own server. It's designed so that only your household's phones and its admins
(each with their own passphrase) can get at anything, and so that a copied disk or backup gives away as little as
possible: the household's data is sealed, and so is most of what's about it. What stays readable is listed below.
How much a copied disk gives away also depends on where the data key is: see "Encrypted at rest".

The people who run your server (its admins) can download a copy of your data. Each download is logged. Locked notes
and Bookmarks' locked folders are the exception: they're sealed on the phone, end to end, and a download keeps them
locked. Phones' own backups stay locked with their person's backup password.

## How it's protected

- **First set-up needs a code from the server's log** (or `PLENTY_SETUP_CODE`), so nobody who reaches a new
  server first can claim it.
- **Phones sign every request** with their own P-256 key (made in the phone's hardware keystore). Requests more
  than 10 minutes off the clock are refused, and every request's nonce is remembered (on disk, so also across
  restarts), so a captured request can't be sent again. Since 0.20.0 the signature also covers the encrypted link's
  key for that request, so nobody on the way can swap in their own and read the answer. Apps older than 0.20.0 sign
  the older way, which doesn't cover it: they're still taken until they're updated (a phone that has signed the new
  way once is never taken the old way again), and `PLENTY_ALLOW_OLD_SIGNATURES=0` refuses them altogether.
- **The encrypted link**: everything a phone sends and gets back is encrypted (a new P-256 key per request,
  HKDF-SHA256, AES-256-GCM) to the server's key, whose fingerprint is in every QR code. At home over plain http,
  nobody else on the network can read or change it. Required by default since 0.20.0, joining included
  (`PLENTY_REQUIRE_ENCRYPTION=0` turns that off).
- **Joining**: QR codes are single-use and run out. A general code always makes a new person: a phone can't join
  as someone already on the server.
- **Sharing**: every record is private, shared with picked people, or with the household, and the server checks
  that on every read and write. A record's id can't be taken first by someone else (ids say whose they are), a file
  can only be downloaded by people it was really shared with (knowing its hash isn't enough), and calendar links'
  addresses (which often carry a private token) go only to admins and the calendar's owner.
- **Calendar links can't reach your network**: a link added by someone who isn't an admin must be on the internet.
  Every address its name has is checked each time it's fetched, and every redirect too. Cloud metadata addresses are
  never fetched, not even for an admin.
- **Home Assistant** only gets to-dos everyone in the household can see, from people an admin has given Home
  Assistant; never private ones.
- **The web page**: the household passphrase is stored as an scrypt hash; sessions are random 256-bit tokens kept
  only as hashes, in `HttpOnly`, `SameSite=Strict` cookies (`Secure` over https). Requests from other sites are
  refused. Wrong passphrases are slowed down per address and per name (a name being guessed waits from away; never
  everyone, and never at home until 30 tries). Addresses from a proxy are only believed from the proxies you list
  (`PLENTY_TRUSTED_PROXIES`); a request through any other proxy counts as away from home. Sessions end after 30 days,
  or 14 days unused; turning two-step on signs out sign-ins made without it, and a recovery signs everyone out.
  Strict security headers: a Content Security Policy with no inline scripts, no framing, no referrer, HSTS over https.
- **The web page shows only what's for everyone** (0.21.0): private things, and things shared with some people, are never
  named or shown, to admins either. An admin can still download a person's data, and that's in the audit log.
- **Public links** (0.21.0) reach one calendar, note or list and nothing else: not who's in the household, whose it is, or
  files. The token is 192 random bits, in the part of the address browsers never send, so it isn't in any log. Reading,
  changing and wrong tokens are limited per address. Anyone who has the link can use it, so give it only to people you
  trust, and prefer Read only. Changes can be put back for 30 days.
- **Restock** (0.21.0) runs inside this server only while it's on. Its own sign-in page isn't served: admins use this one.
- **Encrypted at rest**: sealed with AES-256-GCM under the data key: every record, file and phone backup, every old
  version of a record, the household's settings (with Home Assistant's lists, Music's song finds and requests, and
  every key and token for Home Assistant, Lidarr, Music Assistant, Odesli, Pl@ntNet and the AI), people's names,
  phones' names and last addresses, the audit log's details, and phone backups' names. Calendar links people
  subscribe to are kept only as hashes. The database files are readable by the server's own user only, and the audit
  log is kept for 90 days.

  **Stays readable in `plenty.db`** (and its nightly backups) without the key: record ids, which collection each is
  in, who owns each record and who it's shared with, when things changed, which records are inside which (a to-do on
  a list), file sizes and types, phone backups' sizes and which app they're from, which phones belong to whom and
  which apps they run, admin flags, passphrases' scrypt hashes, hashes of web sessions and join codes, the kind of
  each audit log entry and when, and map regions (public map data).

  **Where the key is matters.** From 0.36.0 a new server set up with the compose file makes its key in `/keys`
  (`PLENTY_KEY_DIR`), apart from the data, and says where at set-up: a copied data folder or backup alone can't be
  read. A server set up before keeps its key in `keys.json`, next to `plenty.db` on the same disk, so a copy of the
  whole data folder can be read, until you move it (docs/configuration.md), or use `PLENTY_DATA_KEY_FILE`.
- **Small and plain**: since 0.35.0 the server is written in Rust, on Plenty Core (`server/`). Its libraries are
  checked by `cargo deny` (`server/deny.toml`): a known security advisory against one fails the check. Node stays in
  the image only for the Restock helper (`restock-helper.mjs`, with `vendor/restock`), which runs only while Restock
  is turned on; the server itself, and its health check, don't use it. The black-box test suite (`test/`) also runs on
  Node, on GitHub, never in the container. It runs as an ordinary user in the container, and works with a read-only
  filesystem and no capabilities.

## What it can't protect against

- **Restock's data at rest**: what's in `restock/` (its lists, prices and receipts) isn't sealed on the disk, the same as on a
  Restock server, because the server merges what phones share. Phone backups in it are locked.

- It isn't end-to-end encrypted: the server can read the household's data, so its web page can show it and let
  you download it. **An admin can see everything**: every person's private messages, notes and wallet (ID cards
  too) through downloads ("Everyone"), and an admin can make a join code that joins a phone *as* someone else. Only
  make people admins you'd trust with all of that.
- **Country maps come from Protomaps' build server.** With `maps-tiles` (Plenty Find and Refuel), the server
  itself reaches `build.protomaps.com` to cut a country's map someone in the household asked for, and weekly to
  update it. It sends nothing about anyone: only the country's area. Phones never reach Protomaps; they get maps
  from this server with a day-long map token in the address (MapLibre can't sign each tile request), which gives
  only public map data and ends by itself or when the phone is removed.
- **Music Assistant's token goes to phones.** Plenty Music talks to Music Assistant itself, so the phones of people
  an admin picks (everyone, until they pick) get its address and token, and the server can't take it back from a
  phone. Make Plenty Music a Music Assistant user of its own that isn't an admin there.
- **The updater** (Watchtower, in the compose file) holds Docker's socket, which is as good as root on the machine,
  and pulls `:latest` images. Keep its token long and secret (short or example tokens are refused) and never give it
  a port. The Update button pulls `:latest` (a choice made for 0.36.0, so people who've never run a server are never
  left behind). You can pin Plenty Connect to a version and digest instead (`ghcr.io/plentysoftware/plenty-connect:0.36.0@sha256:…`):
  then nothing changes without you, but Update can't move the pin, so you update by changing the `image:` line
  yourself. A small Plenty updater that moves a pinned version and digest is planned.
- **Safety reset** doesn't stop an admin. To be safe from an admin, take your things and leave the server.
- A note shared later shares its earlier versions too (history). Password-protected downloads use the zip format's
  own AES (PBKDF2-SHA1, 1000 rounds): use a long password.
- `GET /api/v1/about` tells anyone who can reach the server the household's name (shown on the sign-in page).
- Someone with both your data folder and its key.
- **"Who saw what" only sees what goes through the server.** Every download of someone's data is logged and
  shows in that person's own "Who saw what". But someone who reads the server's files directly, with
  the data folder and its key (an admin on the machine, or anyone who gets hold of both), leaves no entry there.
- **The encrypted link's limits.** Each request uses a new phone key, but always against the server's one long-term
  key. So there's no forward secrecy yet: if the server's private key ever leaked, recorded past requests and
  answers could be opened. There's also no way yet to change the server's key without every phone joining again.
  Over plain http at home, the request's path, its size and its timing aren't hidden either. Until a later protocol
  version fixes both, use https for the away address, so past traffic can't be recorded in bulk on the internet.
- The web page over plain http at home: the passphrase crosses your own network unencrypted. Use https if that
  matters to you.

See [docs/configuration.md](docs/configuration.md) for a hardened compose file.

## Reporting a problem

Found a way to get at someone's data, or anything else that weakens the promises above? Please tell us privately
first, through GitHub's private vulnerability reporting: the **Report a vulnerability** button on this repo's
Security tab, or [this link](https://github.com/plentysoftware/plenty-connect/security/advisories/new) (only the
maintainers can see it). Private reporting is on for every Plenty Software repo. If you'd rather not use GitHub,
email support@plentysoftware.org. Say what you found and how to repeat it. You'll get an answer within a week,
and credit in the release notes if you'd like it.

Please don't open a public issue for security problems until they're fixed.
