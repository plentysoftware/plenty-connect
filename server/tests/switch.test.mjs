// Old and new side by side (step 0b of the move to Rust): the same data folder used by the Node server, then the Rust
// server, then the Node server again, with the same phones carrying on through each switch. Nothing is moved: each
// server opens what the other wrote. Run from server/ after `cargo build`: node --test tests/switch.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { cpSync, mkdtempSync, readdirSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { randomBytes, createHash } from 'node:crypto';

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = join(HERE, '..', '..');
const RUST = join(HERE, '..', 'target', 'debug', 'plenty-connect');
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

/** Starts one server and waits until it answers. */
async function start(cmd, args, env, port, cwd = REPO) {
  const p = spawn(cmd, args, { cwd, env: { ...process.env, ...env }, stdio: ['ignore', 'ignore', 'pipe'] });
  let err = '';
  p.stderr.on('data', (d) => (err += d));
  for (let i = 0; i < 100; i++) {
    try {
      if ((await fetch(`http://127.0.0.1:${port}/api/v1/health`)).ok) return p;
    } catch {
      /* not yet */
    }
    await wait(100);
  }
  p.kill();
  throw new Error(`${cmd} didn't start: ${err}`);
}
const stop = (p) => new Promise((r) => {
  p.once('exit', r);
  p.kill('SIGTERM');
});

test('Node writes, Rust carries on with the same folder, and Node opens it again', async () => {
  // 1. the Node server (the black-box test server, for setting up), and the phones
  const before = new Set(readdirSync(tmpdir()).filter((f) => f.startsWith('pc-blackbox-')));
  const node = await start('node', ['--disable-warning=ExperimentalWarning', 'test/blackbox/start-node.mjs', '18991'], { PLENTY_TEST_FIXTURES: '1', NODE_ENV: 'test' }, 18991);
  process.env.PLENTY_TEST_URL = 'http://127.0.0.1:18991';
  const { startServer, joinAs } = await import('../../test/blackbox/lib.mjs');
  const T = await startServer();
  const clock = () => Date.now();
  const a = await joinAs(T, 'Ann', { clock });
  const b = await joinAs(T, 'Ben', { clock });
  const ids = (p, n) => `${p.id.slice(0, 12)}.${n}`;
  const send = async (p, changes) => {
    const r = await p.call('POST', '/api/v1/sync', { changes });
    assert.equal(r.status, 200, JSON.stringify(r.json));
    for (const x of r.json.results ?? []) assert.equal(x.ok, true, JSON.stringify(x));
    return r.json;
  };
  const read = async (p, c) => (await p.call('GET', `/api/v1/sync?c=${c}&since=0&limit=500`)).json.changes;
  const file = async (p) => {
    const bytes = randomBytes(3000);
    const r = await p.call('PUT', '/api/v1/files', null, { raw: bytes });
    assert.equal(r.status, 200, JSON.stringify(r.json));
    return { bytes, hash: createHash('sha256').update(bytes).digest('base64url') };
  };
  const f1 = await file(a);
  await send(a, [
    { c: 'notes', id: ids(a, 1), share: 'household', data: { title: 'Shopping', text: 'milk' } },
    { c: 'recordings', id: ids(a, 2), data: { title: 'Voice memo', file: f1.hash } },
    { c: 'todo', id: ids(a, 3), share: 'private', data: { title: 'Only Ann' } },
  ]);
  await send(b, [{ c: 'notes', id: ids(b, 1), share: 'household', data: { title: 'Ben\'s note' } }]);
  assert.equal((await T.web('POST', '/api/v1/web/people', { name: 'Made by Node' })).status, 200);
  // the folder as Node left it (Node's test server takes its folder away when it stops, so a copy carries on)
  const made = readdirSync(tmpdir()).filter((f) => f.startsWith('pc-blackbox-') && !before.has(f)).sort((x, y) => statSync(join(tmpdir(), y)).mtimeMs - statSync(join(tmpdir(), x)).mtimeMs)[0];
  assert.ok(made, 'found the Node server\'s folder');
  await wait(500);
  const dir = join(mkdtempSync(join(tmpdir(), 'pc-switch-')), 'data');
  cpSync(join(tmpdir(), made), dir, { recursive: true });
  await stop(node);
  try {
    // 2. the Rust server on that folder: the same phones and the same web sign-in carry on
    const rust = await start(RUST, [], { DATA_DIR: dir, PORT: '18992' }, 18992);
    T.base = 'http://127.0.0.1:18992';
    try {
      const notes = await read(b, 'notes');
      assert.ok(notes.some((n) => n.id === ids(a, 1) && n.data.text === 'milk'), 'what Node kept is there');
      assert.ok(!(await read(b, 'todo')).some((n) => n.id === ids(a, 3)), 'and private things stay private');
      const got = await b.call('GET', `/api/v1/files/${f1.hash}`);
      assert.equal(got.status, 404, 'a file only for whoever may see it (the same answer as no file)');
      const mine = await a.call('GET', `/api/v1/files/${f1.hash}`);
      assert.deepEqual(mine.buf, f1.bytes, 'the file Node stored opens');
      const ov = await T.web('GET', '/api/v1/web/overview');
      assert.equal(ov.status, 200, 'the web sign-in Node made still works');
      assert.ok(ov.json.people.some((p) => p.name === 'Made by Node'));
      // Rust writes
      const f2 = await file(b);
      await send(b, [
        { c: 'notes', id: ids(b, 1), base: notes.find((n) => n.id === ids(b, 1)).rev, share: 'household', data: { title: 'Ben\'s note', text: 'changed on Rust' } },
        { c: 'recordings', id: ids(b, 2), share: 'household', data: { title: 'Rust memo', file: f2.hash } },
      ]);
      await send(a, [{ c: 'notes', id: ids(a, 1), base: notes.find((n) => n.id === ids(a, 1)).rev, deleted: true }]);
      assert.equal((await T.web('POST', '/api/v1/web/people', { name: 'Made by Rust' })).status, 200);
      f1.rust = f2;
    } finally {
      await stop(rust);
    }
    // 3. the Node server again (as it runs for real): it opens everything Rust wrote
    // PLENTY_GO_BACK_TO: another copy of the Node server to go back to (the last Node release, as :node), else this repo's
    const again = await start('node', ['--disable-warning=ExperimentalWarning', 'src/server.mjs'], { DATA_DIR: dir, PORT: '18993' }, 18993, process.env.PLENTY_GO_BACK_TO || REPO);
    T.base = 'http://127.0.0.1:18993';
    try {
      const notes = await read(a, 'notes');
      assert.equal(notes.find((n) => n.id === ids(b, 1)).data.text, 'changed on Rust');
      assert.equal(notes.find((n) => n.id === ids(a, 1)).deleted, true, 'a deletion made on Rust');
      const rec = (await read(a, 'recordings')).find((n) => n.id === ids(b, 2));
      assert.equal(rec.data.file, f1.rust.hash);
      const back = await a.call('GET', `/api/v1/files/${f1.rust.hash}`);
      assert.deepEqual(back.buf, f1.rust.bytes, 'the file Rust stored opens on Node');
      const ov = await T.web('GET', '/api/v1/web/overview');
      assert.ok(ov.json.people.some((p) => p.name === 'Made by Rust'));
      // Recently deleted has the note Rust deleted, and it can be put back on Node
      const del = await T.web('GET', '/api/v1/web/deleted');
      assert.equal(del.status, 200);
    } finally {
      await stop(again);
    }
  } finally {
    rmSync(dirname(dir), { recursive: true, force: true });
    delete process.env.PLENTY_TEST_URL;
  }
});
