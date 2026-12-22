**Plenty Connect 0.35.2 (beta): security work, on Plenty Core 0.34.2**

Nothing you see changes, and nothing about syncing changes. Under the hood:

- **Newer security libraries:** the app and the server use the newer P-256 encryption library, and the app the newer SQLite, past the published advisories for the old ones.
- **Never sent unlocked:** if something ever can't be encrypted, it isn't stored or sent at all; the request stops with an error instead.
- **Android's own backup and device transfer are off** for the app: your data leaves the phone only the Plenty ways (Plenty Connect, Transfer between devices, Bring in).
- **Only the permissions it lists:** every build checks that the app asks for nothing beyond its list, each permission with its reason.
- **Signed apart:** app releases are signed in a locked-down step of their own, and every library is checked for advisories and licences on each change.

Server and app: 0.35.2. Built on Plenty Core 0.34.2.
