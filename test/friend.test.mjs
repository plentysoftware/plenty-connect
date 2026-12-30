// 0.36.3 (K3): a copy to a friend's Plenty Connect. Two servers pair with a one-off code from each admin, one keeps
// the other's nightly backup sealed so it can read nothing, a dropped transfer carries on, a silent friend's copy is
// kept, a third, new server takes the copy back whole, and unpairing deletes. Made-up people and things only.
// Each server's requests to the other go through its pretend web, which hands them on as https.
// The Rust server only (the Node server stays 0.22.0, so these are skipped under `npm test`).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync, PASS, SETUP_CODE } from './blackbox/lib.mjs';

const DAY = 86_400_000;
const HOST = '192.168.1.20:8787';
let A; // the household sending its copy
let B; // the friend keeping it
let alice;
let has = [];
let idA; // the pairing, as both see it
const cut = { after: Infinity, puts: 0 };

/** The pretend web: a request to a friend's away address goes to that test server, as https. */
const forward = (to) => async (url, call) => {
  const u = new URL(url);
  const target = to[u.origin];
  if (!target) return new Response('nowhere', { status: 502 });
  if (call.method === 'PUT') {
    cut.puts += 1;
    if (cut.puts > cut.after) throw new Error('the line dropped');
  }
  const r = await fetch(target.base + u.pathname + u.search, {
    method: call.method,
    headers: { ...Object.fromEntries(Object.entries(call.headers).filter(([k]) => !['connection', 'keep-alive', 'transfer-encoding'].includes(k))), 'x-forwarded-proto': 'https' },
    body: ['GET', 'HEAD'].includes(call.method) ? undefined : call.body,
    redirect: 'manual',
  });
  return new Response(Buffer.from(await r.arrayBuffer()), { status: r.status, headers: { 'content-type': r.headers.get('content-type') ?? 'application/octet-stream' } });
};

before(async () => {
  A = await startServer();
  alice = await joinAs(A, 'x', { person: A.adminId, app: 'calendar' });
  has = (await alice.call('GET', '/api/v1/hello')).json.features ?? [];
  if (!has.includes('friend-copy')) return;
  B = await startServer({ alone: true });
  await A.fakeWeb(forward({ 'https://b.example': B }));
  await B.fakeWeb(forward({ 'https://a.example': A }));
});
after(async () => {
  if (A) await A.close();
  if (B) await B.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!has.includes('friend-copy')) return t.skip('this server has no friend\'s copy yet (older than 0.36.3)');
  return fn(t);
});
const ok = (r) => {
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return r.json;
};
const friendsOf = async (T) => ok(await T.web('GET', '/api/v1/web/friends')).friends;

only('pairing needs an away address and a one-off code from each admin', async () => {
  assert.deepEqual(await friendsOf(A), [], 'nobody until both admins pair');
  assert.equal((await A.web('POST', '/api/v1/web/friends/code', { give: 10 })).status, 409, 'no https away address yet');
  ok(await A.web('PUT', '/api/v1/web/addresses', { home: HOST, away: 'https://a.example' }));
  ok(await B.web('PUT', '/api/v1/web/addresses', { home: HOST, away: 'https://b.example' }));
  assert.equal((await A.web('POST', '/api/v1/web/friends/code', { give: 7 })).status, 400, 'only the rooms offered');
  const made = ok(await A.web('POST', '/api/v1/web/friends/code', { give: 10 }));
  assert.match(made.code, /^[A-Z2-9]{4}-[A-Z2-9]{4}-[A-Z2-9]{4}$/);
  assert.equal(made.address, 'https://a.example');
  // a wrong code from B's admin is refused, and pairs nothing
  assert.equal((await B.web('POST', '/api/v1/web/friends/join', { address: 'https://a.example', code: 'AAAA-BBBB-CCCC', give: 50 })).status, 403);
  const joined = ok(await B.web('POST', '/api/v1/web/friends/join', { address: 'https://a.example', code: made.code.toLowerCase(), give: 50 }));
  idA = joined.id;
  assert.match(idA, /^frd_/);
  assert.match(joined.code, /^[A-Z2-9]{4}-[A-Z2-9]{4}-[A-Z2-9]{4}$/);
  assert.equal((await A.web('POST', '/api/v1/web/friends/join', { address: 'https://b.example', code: made.code, give: 10 })).status, 403, "A's code worked once only");
  // A's admin types B's code: a wrong one first
  assert.equal((await friendsOf(A))[0].state, 'half');
  assert.equal((await A.web('POST', `/api/v1/web/friends/${idA}/confirm`, { code: 'AAAA-BBBB-CCCC' })).status, 403);
  ok(await A.web('POST', `/api/v1/web/friends/${idA}/confirm`, { code: joined.code }));
  const [fa] = await friendsOf(A);
  const [fb] = await friendsOf(B);
  assert.equal(fa.state, 'paired');
  assert.equal(fb.state, 'paired');
  assert.equal(fa.id, fb.id);
  assert.deepEqual([fa.give, fa.gets], [10, 50], 'A gives B 10 GB and gets 50');
  assert.deepEqual([fb.give, fb.gets], [50, 10]);
  assert.equal((await A.query("SELECT COUNT(*) AS n FROM log WHERE kind = 'friend-paired'"))[0].n, 1);
  assert.equal((await B.query("SELECT COUNT(*) AS n FROM log WHERE kind = 'friend-paired'"))[0].n, 1);
});

only("a whole copy goes to the friend, and the friend's server can read nothing in it", async () => {
  allOk(await sync(alice, [
    { c: 'calendars', id: 'fc_cal_secret', share: 'private', data: { name: 'Zebra calendar (made up)', kind: 'own' } },
    { c: 'events', id: 'fc_ev_secret', share: 'private', data: { calendar: 'fc_cal_secret', title: 'Platypus picnic (made up)', start: 1767225600000, end: 1767229200000 } },
  ]));
  const date = ok(await A.web('POST', '/api/v1/web/backups', {})).date;
  ok(await A.web('POST', `/api/v1/web/friends/${idA}/send`));
  await A.work();
  const [fa] = await friendsOf(A);
  assert.equal(fa.mine?.ok, true, JSON.stringify(fa.mine));
  assert.equal(fa.mine.date, date);
  assert.equal(fa.check?.ok, true, 'the pieces taken back open');
  const [fb] = await friendsOf(B);
  assert.equal(fb.theirs.date, date);
  assert.ok(fb.used > 0);
  // nothing in the friend's folder is readable: no names, ids, words or hashes, and the pieces' names say only the date
  const names = await B.dataList(`friends/${idA}`);
  assert.ok(names.length >= 3, JSON.stringify(names));
  for (const n of names) assert.match(n, /^(d-\d{4}-\d\d-\d\d-\d{5}|[km]-\d{4}-\d\d-\d\d|f-[0-9a-f]{32})$/, n);
  for (const n of names) {
    const bytes = (await B.dataFile(`friends/${idA}/${n}`)).toString('latin1');
    for (const secret of ['Platypus', 'Zebra', 'fc_ev_secret', 'fc_cal_secret', 'Alice', alice.person, 'SQLite format', 'boxKey', 'loginSecret']) {
      assert.equal(bytes.includes(secret), false, `${n} shows ${secret}`);
    }
  }
  assert.equal((await A.query("SELECT COUNT(*) AS n FROM log WHERE kind = 'friend-copy-sent'"))[0].n, 1);
  assert.equal((await B.query("SELECT COUNT(*) AS n FROM log WHERE kind = 'friend-copy-kept'"))[0].n, 1);
});

only('a transfer that drops carries on where it stopped', async () => {
  await A.advance(DAY);
  await A.signIn();
  const date = ok(await A.web('POST', '/api/v1/web/backups', {})).date;
  ok(await A.web('POST', `/api/v1/web/friends/${idA}/send`));
  cut.puts = 0;
  cut.after = 1;
  await A.work();
  let [fa] = await friendsOf(A);
  assert.notEqual(fa.mine.date, date, 'not whole yet');
  assert.ok(fa.mine.problem, 'and it says why');
  const sentFirst = cut.puts;
  cut.after = Infinity;
  cut.puts = 0;
  await A.work();
  [fa] = await friendsOf(A);
  assert.equal(fa.mine.date, date, JSON.stringify(fa.mine));
  assert.equal(fa.mine.problem, null);
  const names = await B.dataList(`friends/${idA}`);
  const piecesOfDate = names.filter((n) => n.includes(date)).length;
  assert.ok(cut.puts < piecesOfDate, `the piece already there isn't sent again (${cut.puts} of ${piecesOfDate}; ${sentFirst} tried first)`);
  const [fb] = await friendsOf(B);
  assert.equal(fb.theirs.date, date);
});

only("a silent friend's copy is kept until the keeper's admin chooses", async () => {
  await B.advance(15 * DAY);
  await B.signIn();
  let [fb] = await friendsOf(B);
  assert.ok(fb.silentDays >= 14, JSON.stringify(fb));
  const ov = ok(await B.web('GET', '/api/v1/web/overview'));
  assert.ok(ov.friends.some((f) => f.kind === 'silent' && f.id === idA), 'Needs you says so');
  ok(await B.web('POST', `/api/v1/web/friends/${idA}/keep`));
  [fb] = await friendsOf(B);
  assert.equal(fb.silentDays, null, 'quiet for a month after Keep');
  await B.advance(31 * DAY);
  await B.signIn();
  [fb] = await friendsOf(B);
  assert.ok(fb.silentDays >= 45, 'and asked again a month later');
  assert.ok(fb.used > 0, 'the copy is still here: nothing deletes it by itself');
  assert.ok(fb.theirs?.date);
});

only('a new server takes the copy back whole with the hand-back code and its own data key', async () => {
  const dataKey = JSON.parse((await A.dataFile('keys.json')).toString('utf8')).dataKey;
  assert.ok(dataKey, "the test server keeps its key in keys.json");
  const handBack = () => B.web('POST', `/api/v1/web/friends/${idA}/handback`).then(ok);
  const C = await startServer({ alone: true, setup: false });
  try {
    await C.fakeWeb(forward({ 'https://b.example': B }));
    const ask = (body) => C.req('POST', '/api/v1/setup/from-friend', { body });
    let code = (await handBack()).code;
    assert.equal((await ask({ setupCode: 'WRONG-CODE', address: 'https://b.example', code, dataKey })).status, 403);
    const wrongKey = Buffer.alloc(32, 9).toString('base64url');
    const r1 = await ask({ setupCode: SETUP_CODE, address: 'https://b.example', code, dataKey: wrongKey });
    assert.equal(r1.status, 400, JSON.stringify(r1.json));
    assert.equal(r1.json.error, 'dataKey');
    assert.equal((await ask({ setupCode: SETUP_CODE, address: 'https://b.example', code, dataKey })).status, 403, 'a hand-back code works once');
    code = (await handBack()).code;
    const started = ok(await ask({ setupCode: SETUP_CODE, address: 'https://b.example', code, dataKey }));
    assert.equal(started.state, 'getting');
    let st = started;
    for (let i = 0; i < 5 && st.state === 'getting'; i += 1) {
      await C.work();
      st = ok(await C.req('GET', '/api/v1/setup/from-friend'));
    }
    assert.equal(st.state, 'ready', JSON.stringify(st));
    await C.restart();
    // A's household, whole: its admin signs in with A's passphrase, its things and its keys are there
    const login = await C.req('POST', '/api/v1/web/login', { body: { name: 'Alice', passphrase: PASS } });
    assert.equal(login.status, 200, JSON.stringify(login.json));
    const ids = (await C.query("SELECT id FROM records WHERE coll IN ('calendars', 'events')")).map((r) => r.id);
    assert.ok(ids.includes('fc_ev_secret') && ids.includes('fc_cal_secret'), JSON.stringify(ids));
    const keysA = JSON.parse((await A.dataFile('keys.json')).toString('utf8'));
    const keysC = JSON.parse((await C.dataFile('keys.json')).toString('utf8'));
    assert.equal(keysC.boxKey.pub, keysA.boxKey.pub, "the phones' encrypted link still knows it");
    assert.equal(keysC.dataKey, keysA.dataKey);
    assert.equal(keysC.serverId, keysA.serverId);
  } finally {
    await C.close();
  }
});

only('less room drops copies, and unpairing deletes what each keeps for the other', async () => {
  ok(await B.web('PUT', `/api/v1/web/friends/${idA}`, { give: 0 }));
  let [fb] = await friendsOf(B);
  assert.equal(fb.used, 0);
  assert.equal(fb.theirs, null);
  assert.deepEqual(await B.dataList(`friends/${idA}`), []);
  ok(await B.web('PUT', `/api/v1/web/friends/${idA}`, { give: 10 }));
  await A.advance(DAY);
  await A.signIn();
  ok(await A.web('POST', '/api/v1/web/backups', {}));
  ok(await A.web('POST', `/api/v1/web/friends/${idA}/send`));
  await A.work();
  [fb] = await friendsOf(B);
  assert.ok(fb.used > 0, 'a copy again');
  const gone = ok(await A.web('DELETE', `/api/v1/web/friends/${idA}`));
  assert.equal(gone.told, true);
  assert.deepEqual(await friendsOf(A), []);
  assert.deepEqual(await friendsOf(B), [], 'the friend forgot the pairing');
  assert.deepEqual(await B.dataList(`friends/${idA}`), [], 'and deleted the copy');
  assert.equal((await B.query("SELECT COUNT(*) AS n FROM log WHERE kind = 'friend-unpaired'"))[0].n, 1);
});

function allOk(results) {
  assert.ok(results.every((x) => x.ok), JSON.stringify(results));
}
