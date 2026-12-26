# Configuring Plenty Connect

Everything is set with environment variables (in Dockge: the stack's `environment:`). None are needed: the defaults
are safe for a server at home.

| Variable | Default | What it does |
|---|---|---|
| `PORT` | `8787` | The port the web page and the apps use. |
| `DATA_DIR` | `/data` | Where everything is kept: `plenty.db`, `keys.json`, `files/`, `backups/`, `maps/`, `restock/`. |
| `TZ` | (none) | Your time zone, for the nightly backup and calendar links, e.g. `Australia/Brisbane`. |
| `PLENTY_SETUP_CODE` | a random code | The code needed to set the server up the first time. Without it a random one is made and written to the log (`docker logs plenty-connect`, or the container's log in Dockge). It stops anyone who reaches a new server first from claiming it. |
| `PLENTY_DATA_KEY_FILE` | (none) | A file holding the data key (32 bytes, base64url). Keeps the key off the data disk, so a copy of `/data` alone can't be read. **New server:** make one with `openssl rand 32 \| basenc --base64url` (or `node -e "console.log(require('crypto').randomBytes(32).toString('base64url'))"`). **Server already running:** copy the `dataKey` value from `data/keys.json` into the file; on the next start the server checks it matches and takes it out of `keys.json`. Mount the file read-only from somewhere other than the data folder (a Docker secret, or another disk), and back it up separately. |
| `PLENTY_KEY_DIR` | (none; `/keys` in compose.yaml from 0.36.0) | A folder apart from the data where a **new** server makes its data key, `plenty-data-key` (0600), so a copy of `/data` alone can't be read. Set-up, the log and Settings › Updates and backups say where it is: keep a copy somewhere safe. **Server already running:** it keeps its key in `keys.json`; to move it, put the `dataKey` value from `keys.json` in `<PLENTY_KEY_DIR>/plenty-data-key` and restart (the server checks it matches, then takes it out of `keys.json`). A folder it can't write to never stops it starting: the key stays in `keys.json` and the log says why. `PLENTY_DATA_KEY_FILE`, when set, wins. |
| `PLENTY_REQUIRE_ENCRYPTION` | on | Phones must use the encrypted link for everything, joining too (every Plenty app since 0.2.0 does). 0.20.0: on unless set to `0`. A phone that joined before 0.2.0 is told to update or join again. |
| `PLENTY_ALLOW_OLD_SIGNATURES` | on | 0.20.0 apps sign the encrypted link's key with each request (docs/protocol.md, "Signing"); older apps don't. `0`: refuse the older kind, once every phone has 0.20.0 apps. (A phone that has signed the new way once is never taken the old way again, whatever this says.) |
| `PLENTY_TRUST_PROXY` | off | `cloudflare`: behind Cloudflare Tunnel (uses `CF-Connecting-IP`). `1`: behind your own reverse proxy (Caddy, nginx, Traefik), using the last `X-Forwarded-For` address, the one your proxy added. Either way the headers are only believed when the connection itself comes from a proxy in `PLENTY_TRUSTED_PROXIES`, so someone reaching the port directly can't make up an address. Remove the `ports:` mapping when you use a proxy, so nothing reaches the server around it. Without this, a request that came through a proxy counts as **away from home** (and the log says so once). |
| `PLENTY_TRUSTED_PROXIES` | `127.0.0.0/8, ::1/128, 172.16.0.0/12` | 0.20.0: which proxies' forwarded addresses are believed: addresses or ranges, separated by commas. The default is the server itself and Docker's own networks (a tunnel or proxy in the same stack). A proxy on another machine at home: put its address here, like `192.168.1.2`. Narrow it to your tunnel's container if other containers share the network. (Before 0.20.0 any home address was believed, so any gadget at home could make up where it was.) |
| `PLENTY_STORAGE_PER_PERSON_GB` | `20` | How much each person's phones can put on the server: pictures, recordings, phone backups and (0.20.0) their records and the map regions they add. `0` for no limit. Past it, a phone is told its space is full. 0.31.0: an admin can set one person's own amount on the web page; this is for everyone else. |
| `PLENTY_MIN_FREE_MB` | `512` | 0.20.0: with less free space than this on the data disk, the server takes nothing new (deleting still works), so a full disk can't break its database or backups. `0`: off. |
| `PLENTY_LIVE_HOLD_MS` | `25000` | 0.32.0: how long the live channel (`POST /api/v1/live`, Little Joey) holds a poll when nothing changes. Leave it as it is; the tests make it short. |
| `PLENTY_DOWNLOAD_MAX_GB` | `2` | 0.20.0: downloads on the web page are made in memory; one bigger than this (recordings, say) is refused with a note to download one person's at a time. |
| `PLENTY_BACKUP_COPY_DIR` | (none) | 0.35.0: a folder on another disk, mounted into the container, where each night's backup is really copied (see "A second copy of the backups on another disk" below). Never holds `keys.json`. |
| `PLENTY_RESTOCK_MAX_MB` | `2048` | 0.21.0: how much Restock's phones can put on the server, in all. |
| `PLENTY_UPDATE_TOKEN` | none | The updater's token, the same as `WATCHTOWER_HTTP_API_TOKEN` on the updater container. Turns on the Update button on the web page and in the Plenty Connect app. 0.20.0: 24 characters or more, random (`openssl rand -hex 24`); the compose file's example (`change-me…`) and other weak ones are refused, with a line in the log. The updater can replace containers (it holds Docker's socket), so treat the token like a root password. |
| `PLENTY_UPDATE_URL` | `http://plenty-updater:8080` | Where the updater is, on the stack's own network. |
| `PLENTY_CONTAINER_NAME` | `plenty-connect` | This container's name, so the updater only updates it. |

## Away from home

Phones try the home address first, then the away address. The away address must be `https://`: put the server
behind a reverse proxy with a certificate, a Cloudflare Tunnel, or use Tailscale (`http://100.x.y.z:8787` and
`*.ts.net` names count as home addresses, because Tailscale already encrypts them). Set both on the web page under
Settings.

## Hardening checklist

- Keep `keys.json` (and the data key: `PLENTY_KEY_DIR`'s `plenty-data-key` or the `PLENTY_DATA_KEY_FILE`) backed up and private: without it the data can't be read, and
  with it, it can.
- Run the image as it comes: it runs as an ordinary user (uid 1000), needs no extra permissions and works with
  `read_only: true` and `cap_drop: [ALL]`.
- Use https for the web page away from home: at home over http, the passphrase crosses your own network unencrypted
  (phones are different: their link is always encrypted).
- Leave `PLENTY_REQUIRE_ENCRYPTION` on (the default since 0.20.0). Once every phone has 0.20.0 apps, set
  `PLENTY_ALLOW_OLD_SIGNATURES: "0"`.
- Behind a tunnel or proxy: set `PLENTY_TRUST_PROXY`, and `PLENTY_TRUSTED_PROXIES` to just that proxy's address.
- The updater (Watchtower) holds Docker's socket, which is as good as root on the machine. Give it a long random token,
  and never publish its port. Its image is **pinned by version and digest** in `compose.yaml` and the README
  (`nickfedor/watchtower:1.25.1@sha256:…`), so a changed or taken-over `:latest` can never reach your machine by
  itself. Watchtower never updates itself either (its own label, `com.centurylinklabs.watchtower.enable: "false"`,
  stays). To move it to a newer Watchtower, change the `image:` line in your stack to the new version and digest
  (from the README of a newer Plenty Connect release, or `docker buildx imagetools inspect nickfedor/watchtower:<version>`),
  then pull and start the stack again. We check each month for a newer Watchtower (`pins.yml`) and say so in an issue;
  nothing changes the pin by itself.
- Plenty Connect's own image stays on `:latest`, so the Update button can update it (kept for 0.36.0: during the beta
  versions move often, and a pinned one would quietly leave people behind). **Want to pin it?** Name a version and
  digest (`ghcr.io/plentysoftware/plenty-connect:0.36.0@sha256:…`, from `docker buildx imagetools inspect`): nothing
  then changes without you, but the updater can't move a pin, so you update by changing the `image:` line yourself
  (the web page says so if an update didn't happen). A small Plenty updater that moves a pinned version and digest
  for you is planned.
- The data folder: the server makes its files readable by its own user only (database 0600, folders 0700). Check
  that a bind-mounted `./data` isn't readable by other users on the machine either.

```yaml
services:
  plenty-connect:
    image: ghcr.io/plentysoftware/plenty-connect:latest
    restart: unless-stopped
    read_only: true
    cap_drop: [ALL]
    security_opt: ["no-new-privileges:true"]
    ports:
      - "8787:8787"
    environment:
      TZ: Australia/Brisbane
    volumes:
      - ./data:/data
    tmpfs:
      - /tmp
```

## A second copy of the backups on another disk

Each night after 3 am the server backs everything up into `data/backups/<date>/`. Those backups sit on the same disk
as your data (the stored files in them are hard links, not copies), so a failed disk takes both. To keep a real copy
somewhere else, mount a folder on another disk into the container and name it in `PLENTY_BACKUP_COPY_DIR`:

```yaml
    environment:
      PLENTY_BACKUP_COPY_DIR: /backup-copy
    volumes:
      - ./data:/data
      - /mnt/other-disk/plenty-backups:/backup-copy
```

- Each night, after the backup, the database is copied into `<date>/plenty.db`, and every stored file that isn't
  there yet into `files/` (a stored file's name is its hash, so one that's there already is the same file). Copies
  older than the backups you keep (Settings, "Keep server backups for") go.
- `keys.json` is **never** copied there: keep it somewhere else, away from both disks' backups.
- The folder must be writable by the server's user: uid 1000 in the image, or the `user:` your compose file sets
  (for example `user: 568:568` on TrueNAS). With `read_only: true` that's fine, because the copy folder is a volume.
- The Backups page says where your backups are, when the last copy was made, and what went wrong if it couldn't copy.
