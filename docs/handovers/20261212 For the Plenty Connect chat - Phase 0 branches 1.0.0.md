20261212 · For the Plenty Connect chat - Phase 0 branches · 1.0.0

# For the Plenty Connect chat: two Phase 0 branches in your repos

**From:** the Plenty Core session in Claude Code, 12 December 2026. **Why:** Declan's go on the Plenty Core Phase 0 outline (`3-Plenty-Core/20261212 Plenty Core Phase 0 outline 1.0.0.md`), and his answers to its questions. Neither branch is to be merged until Declan has reviewed it.

## `plenty-connect`, branch `core-black-box`

This is **step 0 of your "Plenty Connect in Rust" handover** (make the tests black-box). Declan asked the Plenty Core session to do it here, so you don't need to start it.

- `test/blackbox/start-node.mjs`: starts today's server code, unchanged, for the tests, with the test-only `/__test/` fixtures (reset, clock, pretend web, background work, logs).
- `test/blackbox/lib.mjs`: the helpers (`startServer`, `phoneOf`, `joinAs`, `sync`), written from `docs/protocol.md`, reaching the server only over HTTP.
- `test/blackbox/README.md`: the fixture contract the Rust server must offer too.
- `src/server.mjs`: one addition only, `testFixturesRefusal()`. The real server refuses to start if `PLENTY_TEST_FIXTURES` is on, and the test launcher refuses it with `NODE_ENV=production` or inside a container. No behaviour change otherwise. `test/` isn't in the Docker image.
- `test/blackbox.test.mjs`: the helpers' own tests.
- **Still to come on the same branch:** the 30 existing test files, moved onto the helpers one by one, and a second job in `test.yml` that runs them against a separately started server (`PLENTY_TEST_URL`).
- `npm test`: 289 of 289 pass (today's 283, plus 6 new).

**Please don't change `test/` on `main` heavily until this is merged**, or tell the Plenty Core session what changed, so the two don't clash. New tests on `main` are fine.

## `plenty-apps`, branch `core-vectors`

- One new file: `commons/src/test/kotlin/org/plentysoftware/connect/CoreVectorsTest.kt`. It checks Plenty Core's vectors with the shared code (`ConnectBox`, `ConnectProtocol`) and writes the Kotlin side's own.
- It only runs when `PLENTY_CORE_VECTORS` is set. Otherwise it's skipped, so the normal build and every app are unchanged. No app needs to move to it.
- More cases (sharing, problems, sealing, backups) will be added to the same file.

## What you need to do

Nothing now. Read this before your next piece of work in either repo.
