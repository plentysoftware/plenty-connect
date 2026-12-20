// 0.35.0: a backup kept on Plenty Connect comes back on a reinstalled app or a new phone (SYNC-11), and the nightly
// backup can be copied to a second folder on another disk (SYNC-12).
// A person's backups of an app are listed and fetched by any of their devices for that app (Talk, Phone, Messages
// and Contacts count as one app), removed ones included; another person's, or another app's, never. Admins can
// download one from the web page: it stays locked with the person's backup password, and the download is logged.
// The Rust server only (feature `backups-person`); the Node server stays 0.22.0, so these are skipped there.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, existsSync, statSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { startServer, joinAs } from './blackbox/lib.mjs';

let T;
let on = false;
before(async () => {
  T = await startServer();
  const probe = await joinAs(T, 'Probe');
  on = ((await probe.call('GET', '/api/v1/hello')).json.features ?? []).includes('backups-person');
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!on) return t.skip('this server keeps backups per device only (the Node server stays 0.22.0)');
  return fn(t);
});

const small = async (p, app, text) => {
  const r = await p.call('PUT', `/api/v1/backups?app=${app}&name=${app}-backup.zip.locked`, null, { raw: Buffer.from(text) });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return r.json.id;
};
const big = async (p, app, text) => {
  const up = await p.call('PUT', '/api/v1/files', null, { raw: Buffer.from(text.repeat(40)), headers: { 'X-Plenty-Type': 'application/octet-stream' } });
  assert.equal(up.status, 200, JSON.stringify(up.json));
  const r = await p.call('POST', '/api/v1/backups/file', { app, name: `${app}-big.zip.locked`, hash: up.json.hash });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return r.json.id;
};
const listed = async (p) => {
  const r = await p.call('GET', '/api/v1/backups');
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return r.json.backups;
};

only('a removed device\'s backups come back on the same person\'s new device for the same app, and to nobody else', async () => {
  const A = await joinAs(T, 'Pat', { app: 'notes', group: 'aaaa000011112222' });
  const s1 = await small(A, 'notes', 'locked notes backup');
  const b1 = await big(A, 'notes', 'a big locked notes backup ');
  assert.equal((await T.web('DELETE', `/api/v1/web/devices/${A.id}`)).status, 200);

  const B = await joinAs(T, 'Pat', { person: A.person, app: 'notes', group: 'bbbb000011112222' });
  const list = await listed(B);
  assert.deepEqual(list.map((b) => b.id).sort(), [s1, b1].sort());
  assert.ok(list.every((b) => b.thisDevice === false && b.deviceName === "Pat's phone"), JSON.stringify(list));
  const one = await B.call('GET', `/api/v1/backups/${s1}`);
  assert.equal(one.status, 200);
  assert.equal(one.buf.toString(), 'locked notes backup');
  const file = await B.call('GET', `/api/v1/backups/${b1}`);
  assert.equal(file.status, 409);
  assert.equal(file.json.error, 'use-file');
  assert.equal((await B.call('GET', `/api/v1/files/${file.json.file}?offset=0&length=16`)).status, 200, 'the big one\'s file, in parts');

  // another person, and the same person's other app: neither sees them
  const C = await joinAs(T, 'Cal', { app: 'notes' });
  assert.deepEqual(await listed(C), []);
  assert.equal((await C.call('GET', `/api/v1/backups/${s1}`)).status, 404);
  const D = await joinAs(T, 'Pat', { person: A.person, app: 'weather', group: 'bbbb000011112222' });
  assert.deepEqual(await listed(D), []);
  assert.equal((await D.call('GET', `/api/v1/backups/${s1}`)).status, 404);
});

only('Talk, Phone, Messages and Contacts are one app: they see each other\'s backups', async () => {
  const talk = await joinAs(T, 'Tia', { app: 'talk', group: 'cccc000011112222' });
  const id = await small(talk, 'talk', 'contacts and messages');
  const contacts = await joinAs(T, 'Tia', { person: talk.person, app: 'contacts', group: 'dddd000011112222' });
  assert.deepEqual((await listed(contacts)).map((b) => b.id), [id]);
  assert.equal((await contacts.call('GET', `/api/v1/backups/${id}`)).status, 200);
});

only('an admin downloads a phone backup from the web page: still locked, and logged', async () => {
  const P = await joinAs(T, 'Dex', { app: 'notes' });
  const id = await small(P, 'notes', 'sealed by the phone');
  const b = (await T.web('GET', '/api/v1/web/backups')).json;
  const row = b.phones.find((x) => x.id === id);
  assert.equal(row.person, 'Dex');
  const before = (await T.query("SELECT COUNT(*) AS n FROM log WHERE kind = 'backup-downloaded'"))[0].n;
  const r = await T.web('GET', `/api/v1/web/backups/phone/${id}`);
  assert.equal(r.status, 200);
  assert.equal(r.buf.toString(), 'sealed by the phone', 'exactly what the phone sent: the server never opens it');
  assert.match(r.headers.get('content-disposition') ?? '', /attachment/);
  assert.equal((await T.query("SELECT COUNT(*) AS n FROM log WHERE kind = 'backup-downloaded'"))[0].n, before + 1);
  assert.equal((await T.web('GET', '/api/v1/web/backups/phone/bak_AAAAAAAAAAAA')).status, 404);
});

only('the backups say where they are: the data folder only, or copied to a second folder (a real copy)', async () => {
  assert.equal((await T.web('GET', '/api/v1/web/backups')).json.copy, null, 'no second folder: the page says the same disk');
  const dir = mkdtempSync(join(tmpdir(), 'pc-copy-'));
  try {
    assert.deepEqual(await T.restartWith({ PLENTY_BACKUP_COPY_DIR: dir }), { ok: true });
    await T.signIn();
    const P = await joinAs(T, 'Flo', { app: 'notes' });
    const up = await P.call('PUT', '/api/v1/files', null, { raw: Buffer.from('a stored file '.repeat(30)), headers: { 'X-Plenty-Type': 'application/octet-stream' } });
    assert.equal(up.status, 200);
    const date = (await T.web('POST', '/api/v1/web/backups', {})).json.date;
    const copy = (await T.web('GET', '/api/v1/web/backups')).json.copy;
    assert.equal(copy.ok, true, JSON.stringify(copy));
    assert.equal(copy.dir, dir);
    assert.ok(copy.last > 0);
    const db = join(dir, date, 'plenty.db');
    assert.ok(existsSync(db), 'the database is copied');
    assert.equal(statSync(db).nlink, 1, 'a real copy, not a hard link');
    assert.ok(readdirSync(join(dir, 'files')).includes(up.json.hash), 'and the stored files');
    assert.ok(!existsSync(join(dir, 'keys.json')) && !existsSync(join(dir, date, 'keys.json')), 'never keys.json');
    // a folder that can't be written is said plainly on the Backups page
    assert.deepEqual(await T.restartWith({ PLENTY_BACKUP_COPY_DIR: '/proc/plenty-no-such-folder' }), { ok: true });
    await T.signIn();
    await T.advance(86_400_000);
    await T.web('POST', '/api/v1/web/backups', {});
    const bad = (await T.web('GET', '/api/v1/web/backups')).json.copy;
    assert.equal(bad.ok, false);
    assert.match(bad.message, /^Copying the backup to \/proc\/plenty-no-such-folder didn't work/);
  } finally {
    await T.restartWith({});
    rmSync(dir, { recursive: true, force: true });
  }
});
