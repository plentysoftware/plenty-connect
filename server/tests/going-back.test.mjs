// Going back, with released images only (plan S3, the way back without this repo's old Node code): this server fills a
// data folder, then each released image named in PLENTY_GO_BACK_IMAGES opens a copy of it, as someone who goes back to
// an older version would. The same phones and the same web sign-in carry on. Nothing is moved: each server opens what
// the other wrote.
//
// It replaces switch.test.mjs's "Node opens it again" leg and the fresh-folder check once `src/` leaves `main`. The
// images are the way back the guide gives: `:node` (Node 0.22.0) and the last release before this one.
//
// Run from server/ after `cargo build`, with Docker:
//   PLENTY_GO_BACK_IMAGES="ghcr.io/plentysoftware/plenty-connect:node ghcr.io/plentysoftware/plenty-connect:0.34.0" \
//     node --test tests/going-back.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn, execFileSync } from 'node:child_process';
import { cpSync, mkdtempSync, readdirSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { randomBytes, createHash } from 'node:crypto';

const HERE = dirname(fileURLToPath(import.meta.url));
const RUST = join(HERE, '..', 'target', 'debug', 'plenty-connect');
const IMAGES = (process.env.PLENTY_GO_BACK_IMAGES ?? '').split(/\s+/).filter(Boolean);
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

async function healthy(port, what) {
  for (let i = 0; i < 300; i++) {
    try {
      if ((await fetch(`http://127.0.0.1:${port}/api/v1/health`)).ok) return;
    } catch {
      /* not yet */
    }
    await wait(100);
  }
  throw new Error(`${what} didn't start`);
}

test('a folder this server wrote opens in each released image named, with the same phones and web sign-in', { skip: IMAGES.length === 0 && 'PLENTY_GO_BACK_IMAGES names no image' }, async () => {
  // 1. this server (the black-box test server, for setting up), and the phones
  const before = new Set(readdirSync(tmpdir()).filter((f) => f.startsWith('pc-blackbox-')));
  const rust = spawn(RUST, ['test-server', '18981'], { env: { ...process.env, PLENTY_TEST_FIXTURES: '1' }, stdio: ['ignore', 'ignore', 'inherit'] });
  const base = mkdtempSync(join(tmpdir(), 'pc-goback-'));
  try {
    await healthy(18981, 'this server');
    process.env.PLENTY_TEST_URL = 'http://127.0.0.1:18981';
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
    };
    const read = async (p, c) => (await p.call('GET', `/api/v1/sync?c=${c}&since=0&limit=500`)).json.changes;
    const bytes = randomBytes(3000);
    const up = await a.call('PUT', '/api/v1/files', null, { raw: bytes });
    assert.equal(up.status, 200, JSON.stringify(up.json));
    const hash = createHash('sha256').update(bytes).digest('base64url');
    await send(a, [
      { c: 'notes', id: ids(a, 1), share: 'household', data: { title: 'Shopping', text: 'milk' } },
      { c: 'recordings', id: ids(a, 2), data: { title: 'Voice memo', file: hash } },
      { c: 'todo', id: ids(a, 3), share: 'private', data: { title: 'Only Ann' } },
      { c: 'notes', id: ids(a, 4), share: 'household', data: { title: 'Gone soon' } },
    ]);
    const gone = (await read(a, 'notes')).find((n) => n.id === ids(a, 4));
    await send(a, [{ c: 'notes', id: ids(a, 4), base: gone.rev, deleted: true }]);
    assert.equal((await T.web('POST', '/api/v1/web/people', { name: 'Made here' })).status, 200);

    // the folder as this server left it (its test server takes its folder away when it stops, so a copy carries on)
    const made = readdirSync(tmpdir()).filter((f) => f.startsWith('pc-blackbox-') && !before.has(f)).sort((x, y) => statSync(join(tmpdir(), y)).mtimeMs - statSync(join(tmpdir(), x)).mtimeMs)[0];
    assert.ok(made, "found this server's folder");
    await wait(500);
    const folder = join(base, 'made');
    cpSync(join(tmpdir(), made), folder, { recursive: true });
    await new Promise((r) => {
      rust.once('exit', r);
      rust.kill('SIGTERM');
    });

    // 2. each image on its own copy, run as the runner's own user (who owns the copy)
    const uid = execFileSync('id', ['-u']).toString().trim();
    const gid = execFileSync('id', ['-g']).toString().trim();
    for (const [i, image] of IMAGES.entries()) {
      const dir = join(base, `copy-${i}`);
      cpSync(folder, dir, { recursive: true });
      const port = 18982 + i;
      const name = `pc-goback-${process.pid}-${i}`;
      execFileSync('docker', ['run', '-d', '--rm', '--name', name, '--user', `${uid}:${gid}`, '-p', `127.0.0.1:${port}:8787`, '-v', `${dir}:/data`, image], { stdio: ['ignore', 'ignore', 'inherit'] });
      try {
        await healthy(port, image);
        T.base = `http://127.0.0.1:${port}`;
        const notes = await read(b, 'notes');
        assert.ok(notes.some((n) => n.id === ids(a, 1) && n.data.text === 'milk'), `${image}: what this server kept is there`);
        assert.equal(notes.find((n) => n.id === ids(a, 4))?.deleted, true, `${image}: a deletion made here`);
        assert.ok(!(await read(b, 'todo')).some((n) => n.id === ids(a, 3)), `${image}: private things stay private`);
        const mine = await a.call('GET', `/api/v1/files/${hash}`);
        assert.deepEqual(mine.buf, bytes, `${image}: the file stored here opens`);
        assert.equal((await b.call('GET', `/api/v1/files/${hash}`)).status, 404, `${image}: a file only for whoever may see it`);
        const ov = await T.web('GET', '/api/v1/web/overview');
        assert.equal(ov.status, 200, `${image}: the web sign-in made here still works`);
        assert.ok(ov.json.people.some((p) => p.name === 'Made here'), image);
        // and it can write: a phone carries on there
        await send(b, [{ c: 'notes', id: ids(b, 1), share: 'household', data: { title: `Written on ${image}` } }]);
        console.log(`${image}: opened the folder, read and wrote`);
      } catch (e) {
        try {
          console.log(execFileSync('docker', ['logs', '--tail', '50', name]).toString());
        } catch {
          /* gone already */
        }
        throw e;
      } finally {
        execFileSync('docker', ['stop', name], { stdio: 'ignore' });
      }
    }
  } finally {
    if (rust.exitCode === null) rust.kill('SIGTERM');
    rmSync(base, { recursive: true, force: true });
    delete process.env.PLENTY_TEST_URL;
  }
});
