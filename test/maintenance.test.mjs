// Looking after the server (step 12 of the move to Rust, written against the Node server first): the Update button's
// refusals in plain words, how long backups are kept (until deleted too), and stored files coming back with a backup.
// Black-box: the server is reached only over HTTP (test/blackbox), so it runs against Node and Rust alike.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { randomBytes, createHash } from 'node:crypto';
import { startServer, joinAs } from './blackbox/lib.mjs';

const TOKEN = '3f9c1a7e5b2d4c6e8a0b1d3f5e7c9a2b4d6f8e0a';

test('the Update button: without the updater it says how to add it; the updater\'s refusals are said in words', async () => {
  const T = await startServer();
  try {
    const st = (await T.web('GET', '/api/v1/web/update')).json;
    assert.equal(st.canUpdate, false);
    assert.equal(st.how, 'Add the updater to the stack (see the README) to update from here.');
    const no = await T.web('POST', '/api/v1/web/update', {});
    assert.equal(no.status, 409);
    assert.equal(no.json.error, 'no-updater');
    assert.deepEqual(await T.restartWith({ PLENTY_UPDATE_TOKEN: TOKEN, PLENTY_UPDATE_URL: 'http://updater.test:9090/', PLENTY_CONTAINER_NAME: 'my plenty' }), { ok: true });
    const ready = (await T.web('GET', '/api/v1/web/update')).json;
    assert.equal(ready.canUpdate, true);
    assert.equal(ready.how, null);
    // the updater says no: its token is different
    let answer = 401;
    const seen = await T.fakeWeb(() => new Response('{}', { status: answer }));
    let r = await T.web('POST', '/api/v1/web/update', {});
    assert.equal(r.status, 502);
    assert.equal(r.json.message, "The updater turned the request down: its token doesn't match PLENTY_UPDATE_TOKEN.");
    const call = seen.at(-1);
    assert.equal(call.url, 'http://updater.test:9090/v1/update?container=my%20plenty&async=true', 'its own address and container name');
    assert.equal(call.method, 'POST');
    assert.equal(call.headers.authorization, `Bearer ${TOKEN}`);
    answer = 500;
    r = await T.web('POST', '/api/v1/web/update', {});
    assert.equal(r.status, 502);
    assert.equal(r.json.message, 'The updater answered 500.');
    answer = 200;
    r = await T.web('POST', '/api/v1/web/update', {});
    assert.equal(r.status, 200);
    assert.equal(r.json.started, true);
    assert.ok(typeof r.json.version === 'string' && r.json.version.length > 0);
  } finally {
    await T.close();
  }
});

test('backups: kept 1, 3, 6 or 12 months or until deleted; nothing else is a choice', async () => {
  const T = await startServer({ now: Date.UTC(2026, 5, 1, 5, 0, 0) });
  try {
    for (const bad of [2, -1, 'forever', 0.5]) assert.equal((await T.web('PUT', '/api/v1/web/backups', { keepMonths: bad })).status, 400, String(bad));
    const first = (await T.web('POST', '/api/v1/web/backups', {})).json.date;
    assert.equal((await T.web('PUT', '/api/v1/web/backups', { keepMonths: 0 })).status, 200);
    const list = (await T.web('GET', '/api/v1/web/backups')).json;
    assert.equal(list.keepMonths, 0);
    assert.deepEqual(list.choices, [1, 3, 6, 12, 0]);
    // a year and a half on: kept, because it's until deleted
    await T.setNow(Date.UTC(2027, 11, 1, 5, 0, 0));
    await T.signIn();
    await T.web('POST', '/api/v1/web/backups', {});
    let dates = (await T.web('GET', '/api/v1/web/backups')).json.server.map((b) => b.date);
    assert.ok(dates.includes(first), 'until deleted keeps the old one');
    assert.equal(dates.length, 2);
    // three months: the old one goes as soon as it's chosen, the new one stays
    assert.equal((await T.web('PUT', '/api/v1/web/backups', { keepMonths: 3 })).status, 200);
    dates = (await T.web('GET', '/api/v1/web/backups')).json.server.map((b) => b.date);
    assert.deepEqual(dates, ['2027-12-01']);
  } finally {
    await T.close();
  }
});

test('backups: a stored file comes back with the backup it was in', async () => {
  const T = await startServer();
  try {
    const p = await joinAs(T, 'Files12');
    const bytes = randomBytes(5000);
    const hash = createHash('sha256').update(bytes).digest('base64url');
    const up = await p.call('PUT', '/api/v1/files', null, { raw: bytes });
    assert.equal(up.status, 200, JSON.stringify(up.json));
    const id = `${p.id.slice(0, 12)}.1`;
    const sent = await p.call('POST', '/api/v1/sync', { changes: [{ c: 'recordings', id, data: { title: 'Kept', file: hash } }] });
    assert.equal(sent.status, 200, JSON.stringify(sent.json));
    const date = (await T.web('POST', '/api/v1/web/backups', {})).json.date;
    assert.ok(await T.dataFile(`backups/${date}/files/${hash}`), 'the file is in the backup');
    // after the backup: the recording is deleted and the file let go
    await p.call('POST', '/api/v1/sync', { changes: [{ c: 'recordings', id, deleted: true }] });
    assert.equal((await T.web('POST', '/api/v1/web/backups/restore', { date, confirm: date })).status, 200);
    await T.restart();
    const back = await p.call('GET', `/api/v1/files/${hash}`);
    assert.equal(back.status, 200, 'the file is there again');
    assert.deepEqual(back.buf, bytes);
    const got = (await p.call('GET', '/api/v1/sync?c=recordings&since=0')).json.changes.find((x) => x.id === id);
    assert.equal(got.deleted, false, 'and the recording with it');
  } finally {
    await T.close();
  }
});
