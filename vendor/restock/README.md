# Restock, inside Plenty Connect

The Restock server's own code (plentysoftware/restock-server 1.4.0, GPL-3.0). `src/restock.mjs` runs it. The
server has its host support built in, so nothing is patched.

- `src/`, `package.json`, `public/setup/strength.js`, `test/client.mjs`: from restock-server.
- `core/restock-core.mjs`: the core the Restock repo builds for its server.
- `build/host.patch`: kept for reference: the host support restock-server now has itself (an admin Plenty Connect has
  already checked can call the API in-process). Don't apply it.
- `build/connect-tools.ts`, `build/vite.connect.config.mjs`: built in the Restock repo, they make `public/restock-tools.js` and
  `public/assets/pbkdf2.worker-*.js` (spreadsheets, importing and phone backups for the Restock page).

**For each Restock release:** copy the same files from restock-server's new tag, rebuild the core
(`RESTOCK_DIR=<Restock checkout> npm test` in restock-server makes `core/restock-core.mjs`) and the tools
(`CONNECT_TOOLS_OUT=<folder> npm run build:connect-tools` in Restock: `restock-tools.js` and its pbkdf2 worker into
`public/`) from Restock's tag, then run `npm test`.
