// Tests that can only be done from inside the Node server (test/blackbox/README.md): each says why. They run with
// `npm test`, and are skipped when the suite is pointed at another server (PLENTY_TEST_URL), such as the Rust one.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { openStore } from '../src/store.mjs';
import { hashPassphrase } from '../src/auth.mjs';

const skip = process.env.PLENTY_TEST_URL ? 'Node-only: inside the Node server' : false;

// Why Node-only: a migration from data older than today's (0.4 moved the household passphrase to the first admin).
// Every server running today has already done it; the Rust server only opens today's data (Rust plan §6, rule 2).
test('an old household passphrase becomes the first admin\'s', { skip }, () => {
  const d = mkdtempSync(join(tmpdir(), 'pc-old-'));
  try {
    const S = openStore(d, { env: {} });
    const old = hashPassphrase('the old household one');
    const p = S.addPerson('Declan', true);
    S.addPerson('Emily');
    S.setHouse({ name: 'Home', pass: old });
    assert.equal(S.migratePassphrase(), true);
    assert.equal(S.house().pass, undefined, 'household passphrase dropped');
    assert.deepEqual(S.passOf(p.id), old);
    assert.equal(S.migratePassphrase(), false, 'only once');
    S.db.close();
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});
