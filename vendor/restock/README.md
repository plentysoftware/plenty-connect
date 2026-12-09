# Restock, inside Plenty Connect

The Restock server's own code (plentysoftware/restock-server 1.1.0, GPL-3.0), with one patch. `src/restock.mjs` runs it.

- `src/`, `package.json`, `public/setup/strength.js`, `test/client.mjs`: from restock-server.
- `core/restock-core.mjs`: the core the Restock repo builds for its server.
- `build/host.patch`: what's changed in `src/`: an admin Plenty Connect has already checked can call the API in-process.
- `build/connect-tools.ts`, `build/vite.connect.config.mjs`: built in the Restock repo, they make `public/restock-tools.js` and
  `public/assets/pbkdf2.worker-*.js` (spreadsheets, importing and phone backups for the Restock page).

**For each Restock release:** copy the same files from restock-server's new tag, run `git apply --directory=vendor/restock
vendor/restock/build/host.patch`, rebuild the core and the tools from Restock's tag, then run `npm test`.
