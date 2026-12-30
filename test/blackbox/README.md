# The black-box tests

The server's tests talk to a server **only over the network**. They were written that way so the same tests could check the old Node server and the Rust one; since 0.35.0 they check the Rust server (the Node server left `main`).

## Running them

```
(cd server && cargo build)                 # first
npm test                                   # each test file starts its own Rust test server

# or: one server, started separately, and every test pointed at it
PLENTY_TEST_FIXTURES=1 server/target/debug/plenty-connect test-server 18990
PLENTY_TEST_URL=http://127.0.0.1:18990 npm test
```

## The test switch, and the contract every server under test offers

With `PLENTY_TEST_FIXTURES=1`, a server under test offers these, and nothing else changes:

| Request | What it does |
|---|---|
| `POST /__test/reset` `{ "env": { … } }` | A fresh, empty server (a new data folder), with these extra settings (for example `PLENTY_STORAGE_PER_PERSON_GB`). The setup code is always `ABCD-EFGH-IJKL` |
| `POST /__test/restart` `{ "env": { … } }` | Stops the server and starts it again on the same data folder, as a real restart would, optionally with these settings instead. If it refuses to start with them: 409 `{ "error": "start", "message": … }` (the server's own words), and it comes back up as it was. The clock and the pretend web stay as they were |
| `GET /__test/clock` | `{ "now": <ms> }`: what the server's clock says |
| `POST /__test/clock` `{ "now": <ms> }` or `{ "advance": <ms> }` | Sets the server's clock, or moves it on |
| `POST /__test/web` `{ "url": "http://127.0.0.1:<port>/" }` | Sends every outgoing web request the server makes to the suite's pretend web instead. The address the server asked for goes in `X-Plenty-Test-Url`, the method in `X-Plenty-Test-Method`, and `X-Plenty-Test-Home: 1` when it fetched a calendar link the way that may reach the home network (an admin's link). `null` means no network at all (the default) |
| `POST /__test/work` | Runs the once-a-minute background work now (backups, calendar links, clean-ups) |
| `PUT /__test/data-file?name=reset-passphrase` | Puts a file into the data folder, as someone with access to the NAS would (only plain names inside the folder) |
| `GET /__test/data-file?name=plenty.db` | A file from the data folder, exactly as it is on disk (404 if there isn't one). Only plain names inside the folder. Both servers keep the same data folder (Rust plan §6, rule 2), so tests can check what's on disk, for example that people's data is sealed there |
| `GET /__test/data-list?name=backups` | `{ "names": [ … ] }`: the names in a folder inside the data folder, sorted (`name=` empty: the data folder itself; `[]` if there's no such folder). Only plain names inside the folder. For checking nothing is left behind (half-written files) and what's kept aside |
| `POST /__test/record` `{ "coll", "id", "owner", "share", "deleted", "data", "by" }` | Writes a record as an older server or app left it, the way the store writes one (sealed, a new rev, history kept), past the rules today's API keeps. For checking what today's server does with data written before a rule existed. `{ "ok": true, "rev": … }` |
| `GET /__test/data-mode?name=plenty.db` | `{ "mode": 384 }`: a file's or folder's permission bits in the data folder (384 is `0600`), 404 if there's none. For the promise that what's in `/data` is the server's alone |
| `POST /__test/tidy` | Runs the clean-up of old files and note versions now (normally done after the nightly backup) |
| `GET /__test/logs` | `{ "logs": [ … ] }`: everything logged since the last reset, so tests can check nothing personal is in them |
| `GET /__test/household-messages` | `{ "waiting": [{ "to", "id", "kind", "from" }], "open": n }`: every household message the server keeps right now (0.36.1), so a check (Connect's or Plenty Talk's) can see nothing stays once every listening phone has it |

**Safety:**
- `test/` is never copied into the Docker image.
- The server never offers the switch outside `test-server`, and `test-server` refuses to start when `NODE_ENV=production` (as the image sets) or inside a container (Docker or Podman).
- `start-node.mjs` keeps its name for the family apps' Household checks, which start the test server through it: it runs the Rust test server (built here, or copied out of `ghcr.io/plentysoftware/plenty-connect:fixtures`, the latest release built with its fixtures by `tools/fixtures.Dockerfile`; the release image itself has no test server since 0.36.0).

## Writing a test

Use `test/blackbox/lib.mjs`: `startServer`, `phoneOf`, `joinAs`, `sync`, `recordAs`, `T.web`, `T.signIn`, `T.setNow`, `T.advance`, `T.fakeWeb`, `T.work`, `T.logs`, `T.dataFile`, `T.dataList`, and `T.query` (reads a copy of the database as it is on disk, for what no API shows any more). A test that starts a second server of its own goes last in its file: against one separately started server (`PLENTY_TEST_URL`) starting another resets it. Set data up through the API (as a phone or the web page would) and check results the same way. A test that can only be done from inside the Node server stays in a Node-only file, and says why at the top.
