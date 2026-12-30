// 0.36.1 (TALK-03): household messages, for Plenty Talk's Ring a phone and I'm OK. A ring goes only from someone the
// owner allowed (nobody by default), at most 3 in 10 minutes; "Are you OK?" goes from anyone in the household unless
// the owner turned it off, at most 1 an hour; an answer only to a question still waiting. Each message reaches every
// listening phone of its person and is gone from the server once each has it, or when it runs out (a ring after 10
// minutes, a question after a day). Made-up people only.
// The Rust server only (the Node server stays 0.22.0, so these are skipped under `npm test`).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs } from './blackbox/lib.mjs';

const MINUTE = 60_000;
let T;
let on = false;
before(async () => {
  T = await startServer({ env: { PLENTY_LIVE_HOLD_MS: '3000' } });
  on = ((await (await joinAs(T, 'Probe')).call('GET', '/api/v1/hello')).json.features ?? []).includes('household-messages');
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!on) return t.skip('this server has no household messages yet (older than 0.36.1)');
  return fn(t);
});

const send = (p, body) => p.call('POST', '/api/v1/household-messages', body);
const inbox = async (p) => {
  const r = await p.call('GET', '/api/v1/household-messages');
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return r.json.messages;
};
const ack = async (p, ids) => {
  const r = await p.call('POST', '/api/v1/household-messages/ack', { ids });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return r.json;
};
const allow = async (p, ring) => {
  const r = await p.call('PUT', '/api/v1/mine/household-messages', { ring: ring.map((x) => x.person) });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return r.json;
};
const keptOn = async () => {
  const r = await T.req('GET', '/__test/household-messages');
  assert.equal(r.status, 200, 'the test server has the household messages fixture');
  return r.json;
};

only('hello says household-messages; nobody may ring by default and I\'m OK questions are on', async () => {
  const sam = await joinAs(T, 'Sam One');
  const alex = await joinAs(T, 'Alex One');
  const hi = (await sam.call('GET', '/api/v1/hello')).json;
  assert.ok(hi.features.includes('household-messages'));
  const r = await sam.call('GET', '/api/v1/mine/household-messages');
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.deepEqual(r.json.ring, [], 'nobody may ring by default');
  assert.equal(r.json.okAsks, true, 'I\'m OK questions are on by default');
  const a = r.json.people.find((x) => x.id === alex.person);
  assert.deepEqual([a.name, a.role, a.canRing, a.canAsk], ['Alex One', 'adult', false, true]);
  assert.ok(!r.json.people.some((x) => x.id === sam.person), 'not yourself');
  assert.deepEqual(r.json.limits, { rings: 3, ringMinutes: 10, asks: 1, askMinutes: 60, ringLastsMinutes: 10, askLastsMinutes: 1440 });
});

only('a ring is refused until the owner allows it, then reaches each of their listening phones and goes once both have it', async () => {
  const sam = await joinAs(T, 'Sam Two');
  const sam2 = await joinAs(T, 'Sam Two', { person: sam.person });
  const alex = await joinAs(T, 'Alex Two');
  const kim = await joinAs(T, 'Kim Two');
  await inbox(sam);
  await inbox(sam2);
  let r = await send(alex, { kind: 'ring', to: sam.person });
  assert.equal(r.status, 403, JSON.stringify(r.json));
  assert.equal(r.json.error, 'ring-not-allowed');
  assert.match(r.json.message, /Sam Two hasn't let you ring their phone/);
  const put = await allow(sam, [alex]);
  assert.deepEqual(put.ring, [alex.person]);
  assert.equal((await alex.call('GET', '/api/v1/mine/household-messages')).json.people.find((x) => x.id === sam.person).canRing, true);
  assert.equal((await send(kim, { kind: 'ring', to: sam.person })).status, 403, 'only the people allowed');
  r = await send(alex, { kind: 'ring', to: sam.person });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.phones, 2, 'both of Sam\'s phones listen');
  const m = r.json.message;
  assert.deepEqual([m.kind, m.from, m.fromName], ['ring', alex.person, 'Alex Two']);
  assert.match(m.id, /^hm_[A-Za-z0-9_-]{12}$/);
  assert.equal(m.until - m.at, 10 * MINUTE, 'a ring waits 10 minutes');
  const [a] = await inbox(sam);
  assert.deepEqual([a.id, a.kind, a.fromName], [m.id, 'ring', 'Alex Two']);
  assert.equal(a.got, undefined, 'no bookkeeping leaves the server');
  assert.deepEqual(await inbox(kim), [], 'nobody else hears it');
  assert.deepEqual(await inbox(alex), [], 'nor the one who rang');
  assert.equal((await ack(sam, [m.id])).waiting, 1, 'still waiting for the other phone');
  assert.deepEqual(await inbox(sam), [], 'this phone has it');
  assert.equal((await inbox(sam2)).length, 1);
  assert.ok((await keptOn()).waiting.some((x) => x.id === m.id));
  assert.equal((await ack(sam2, [m.id])).waiting, 0);
  assert.ok(!(await keptOn()).waiting.some((x) => x.id === m.id), 'nothing kept once every phone has it');
  // taken off the list: refused again, and a ring still waiting goes at once
  await send(alex, { kind: 'ring', to: sam.person });
  await allow(sam, []);
  assert.deepEqual(await inbox(sam), []);
  assert.equal((await send(alex, { kind: 'ring', to: sam.person })).status, 403);
});

only('at most 3 rings in 10 minutes and 1 question an hour, from one person to another', async () => {
  const sam = await joinAs(T, 'Sam Three');
  const alex = await joinAs(T, 'Alex Three');
  const kim = await joinAs(T, 'Kim Three');
  await allow(sam, [alex]);
  await allow(kim, [alex]);
  for (let i = 0; i < 3; i++) assert.equal((await send(alex, { kind: 'ring', to: sam.person })).status, 200);
  let r = await send(alex, { kind: 'ring', to: sam.person });
  assert.equal(r.status, 429, JSON.stringify(r.json));
  assert.equal(r.json.error, 'too-many');
  assert.match(r.json.message, /You've rung Sam Three 3 times in 10 minutes/);
  const now = await T.now();
  assert.ok(r.json.retryAt > now && r.json.retryAt <= now + 10 * MINUTE, 'it says when');
  assert.equal((await send(alex, { kind: 'ring', to: kim.person })).status, 200, 'someone else is their own count');
  await T.advance(10 * MINUTE + 1000);
  assert.equal((await send(alex, { kind: 'ring', to: sam.person })).status, 200, 'again after 10 minutes');
  assert.equal((await send(alex, { kind: 'ok-ask', to: sam.person })).status, 200);
  r = await send(alex, { kind: 'ok-ask', to: sam.person });
  assert.equal(r.status, 429);
  assert.match(r.json.message, /You asked Sam Three in the last hour/);
  assert.equal((await send(kim, { kind: 'ok-ask', to: sam.person })).status, 200, 'each person has their own hour');
  await T.advance(60 * MINUTE);
  assert.equal((await send(alex, { kind: 'ok-ask', to: sam.person })).status, 200, 'again after an hour');
});

only('I\'m OK: a question, then one answer back to whoever asked; it can be turned off', async () => {
  const sam = await joinAs(T, 'Sam Four');
  const sam2 = await joinAs(T, 'Sam Four', { person: sam.person });
  const alex = await joinAs(T, 'Alex Four');
  const kim = await joinAs(T, 'Kim Four');
  await inbox(sam);
  await inbox(sam2);
  await inbox(alex);
  const asked = await send(alex, { kind: 'ok-ask', to: sam.person });
  assert.equal(asked.status, 200, JSON.stringify(asked.json));
  const q = asked.json.message;
  assert.equal(q.until - q.at, 24 * 60 * MINUTE, 'a question waits a day');
  const [got] = await inbox(sam);
  assert.deepEqual([got.id, got.kind, got.from], [q.id, 'ok-ask', alex.person]);
  assert.equal((await send(kim, { kind: 'ok-answer', re: q.id })).status, 404, 'only the one asked answers');
  const answer = await send(sam, { kind: 'ok-answer', re: q.id });
  assert.equal(answer.status, 200, JSON.stringify(answer.json));
  assert.equal(answer.json.to, alex.person, 'back to whoever asked');
  assert.deepEqual(Object.keys(answer.json.message).sort(), ['at', 'from', 'fromName', 'id', 'kind', 're', 'until'], 'nothing but that it was answered, and when');
  assert.deepEqual(await inbox(sam2), [], 'answered on one phone: gone from the other');
  const [back] = await inbox(alex);
  assert.deepEqual([back.kind, back.re, back.fromName], ['ok-answer', q.id, 'Sam Four']);
  assert.equal((await send(sam, { kind: 'ok-answer', re: q.id })).status, 404, 'answered once');
  // turned off: refused, and a question waiting goes
  await T.advance(61 * MINUTE);
  assert.equal((await send(kim, { kind: 'ok-ask', to: sam.person })).status, 200);
  const off = await sam.call('PUT', '/api/v1/mine/household-messages', { okAsks: false });
  assert.equal(off.status, 200, JSON.stringify(off.json));
  assert.equal(off.json.okAsks, false);
  assert.deepEqual(await inbox(sam2), []);
  const r = await send(alex, { kind: 'ok-ask', to: sam.person });
  assert.equal(r.status, 403);
  assert.equal(r.json.error, 'ok-asks-off');
  assert.equal((await alex.call('GET', '/api/v1/mine/household-messages')).json.people.find((x) => x.id === sam.person).canAsk, false);
});

only('a ring that nobody fetched runs out after 10 minutes and the nightly clean-up leaves nothing', async () => {
  const sam = await joinAs(T, 'Sam Five');
  const alex = await joinAs(T, 'Alex Five');
  await allow(sam, [alex]);
  const r = await send(alex, { kind: 'ring', to: sam.person });
  assert.equal(r.status, 200);
  assert.equal(r.json.phones, 0, 'no phone of Sam\'s listens yet: it waits for one');
  assert.ok((await keptOn()).waiting.some((x) => x.id === r.json.message.id));
  await T.advance(10 * MINUTE + 1);
  await T.tidy();
  assert.ok(!(await keptOn()).waiting.some((x) => x.to === sam.person), 'gone when it ran out');
  assert.deepEqual(await inbox(sam), []);
});

only('a listening phone hears a ring on the live channel at once', async () => {
  const sam = await joinAs(T, 'Sam Six');
  const alex = await joinAs(T, 'Alex Six');
  await allow(sam, [alex]);
  await inbox(sam);
  const t0 = Date.now();
  const waiting = sam.call('POST', '/api/v1/live', { since: 10 ** 13, c: ['notes'] });
  await new Promise((ok) => setTimeout(ok, 100));
  const sent = await send(alex, { kind: 'ring', to: sam.person });
  const r = await waiting;
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.ok(Date.now() - t0 < 2500, 'at once, not after the hold');
  assert.deepEqual(r.json.messages.map((x) => [x.id, x.kind]), [[sent.json.message.id, 'ring']]);
  // offered once there; still waiting for an ack
  const again = await sam.call('POST', '/api/v1/live', { since: 10 ** 13, c: ['notes'] });
  assert.equal(again.json.messages, undefined);
  assert.equal((await inbox(sam)).length, 1);
});

only('a child rings a parent who allowed it; mistakes are refused in plain words', async () => {
  const mum = await joinAs(T, 'Mum');
  const kid = await joinAs(T, 'Kid');
  assert.equal((await T.web('PUT', `/api/v1/web/people/${kid.person}/role`, { role: 'child' })).status, 200);
  await allow(mum, [kid]);
  assert.equal((await send(kid, { kind: 'ring', to: mum.person })).status, 200);
  const seen = (await mum.call('GET', '/api/v1/mine/household-messages')).json.people.find((x) => x.id === kid.person);
  assert.equal(seen.role, 'child');
  const bad = [
    [{ kind: 'shout', to: mum.person }, 'kind'],
    [{ kind: 'ok-ask', to: kid.person }, 'to'],
    [{ kind: 'ok-ask', to: 'per_nobody00' }, 'to'],
    [{ kind: 'ok-ask' }, 'to'],
    [{ kind: 'ok-ask', to: mum.person, body: 'x'.repeat(2049) }, 'body'],
    [{ kind: 'ok-answer', re: 'hm_notaquestion' }, 're'],
  ];
  for (const [body, error] of bad) {
    const r = await send(kid, body);
    assert.ok([400, 404].includes(r.status), `${JSON.stringify(body)}: ${r.status}`);
    assert.equal(r.json.error, error);
    assert.ok(r.json.message.length > 10);
  }
  const put = (b) => mum.call('PUT', '/api/v1/mine/household-messages', b);
  assert.equal((await put({ ring: [mum.person] })).status, 400, 'not yourself');
  assert.equal((await put({ ring: ['per_nobody00'] })).status, 400, 'only people on the server');
  assert.equal((await put({ ring: 'everyone' })).status, 400);
  assert.equal((await put({ okAsks: 'yes' })).status, 400);
  const body = await send(kid, { kind: 'ok-ask', to: mum.person, body: 'sealed-by-the-phone' });
  assert.equal(body.status, 200);
  assert.equal((await inbox(mum)).find((x) => x.kind === 'ok-ask').body, 'sealed-by-the-phone', 'passed on as it came');
});
