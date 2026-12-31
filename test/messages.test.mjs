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

const ownRing = (name, fn) => test(name, async (t) => {
  const hi = (await (await joinAs(T, 'Probe Own')).call('GET', '/api/v1/hello')).json.features ?? [];
  if (!hi.includes('ring-own-phone')) return t.skip('this server has no ring to your own phone yet (older than 0.36.4)');
  return fn(t);
});

ownRing('0.36.4 (A5): a ring to one of your own phones reaches only that phone, once its Talk says it rings for you', async () => {
  const sam = await joinAs(T, 'Sam Own', { app: 'connect', group: 'grp-sam-a' });
  const talkA = await joinAs(T, 'Sam Own', { person: sam.person, app: 'talk', group: 'grp-sam-a' });
  const talkB = await joinAs(T, 'Sam Own', { person: sam.person, app: 'talk', group: 'grp-sam-b' });
  const alex = await joinAs(T, 'Alex Own');
  const phones = async () => (await sam.call('GET', '/api/v1/mine/household-messages')).json.phones;
  let list = await phones();
  assert.equal(list.length, 2, 'one row a phone');
  assert.ok(list.every((p) => p.canRing === false), 'no Talk has said it rings for you yet');
  const a = list.find((p) => p.talk === talkA.id);
  assert.equal(a.here, true, 'the phone asking is marked');
  // an older Talk listens but says nothing: still no
  await inbox(talkB);
  assert.equal((await phones()).find((p) => p.talk === talkB.id).canRing, false);
  let r = await talkA.call('GET', '/api/v1/household-messages?can=ring-self,ok-missed,shout');
  assert.equal(r.status, 200);
  list = await phones();
  assert.equal(list.find((p) => p.talk === talkA.id).canRing, true, 'Talk said ring-self');
  assert.equal(list.find((p) => p.talk === talkB.id).canRing, false);
  r = await send(sam, { kind: 'ring', to: sam.person, device: talkA.id });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.phones, 1, 'that phone listens');
  assert.equal((await inbox(talkB)).length, 0, 'not the other phone');
  const got = await inbox(talkA);
  assert.equal(got.length, 1);
  assert.deepEqual([got[0].kind, got[0].from], ['ring', sam.person]);
  await ack(talkA, [got[0].id]);
  assert.ok(!(await keptOn()).waiting.some((m) => m.id === got[0].id), 'gone once that phone has it');
  // only your own phones, and one named
  assert.equal((await send(sam, { kind: 'ring', to: sam.person, device: alex.id })).json.error, 'device');
  assert.equal((await send(sam, { kind: 'ring', to: sam.person })).json.error, 'device');
  assert.equal((await send(alex, { kind: 'ring', to: sam.person, device: talkA.id })).json.error, 'ring-not-allowed', 'nobody else rings it by naming the phone');
  // the same limit: 3 in 10 minutes
  for (let i = 0; i < 2; i += 1) assert.equal((await send(sam, { kind: 'ring', to: sam.person, device: talkA.id })).status, 200);
  r = await send(sam, { kind: 'ring', to: sam.person, device: talkA.id });
  assert.equal(r.status, 429);
  assert.equal(r.json.error, 'too-many');
});

const okTalk = (name, fn) => test(name, async (t) => {
  const hi = (await (await joinAs(T, 'Probe Ok Talk')).call('GET', '/api/v1/hello')).json.features ?? [];
  if (!hi.includes('ok-check-talk')) return t.skip('this server has no Talk that asks the I\'m OK check yet (older than 0.36.6)');
  return fn(t);
});

okTalk('0.36.6: a phone whose Talk says it asks the I\'m OK check shows canOk, so Connect there doesn\'t ask as well; both it and canRing last 2 days', async () => {
  const pip = await joinAs(T, 'Pip Asks', { app: 'connect', group: 'grp-pip-a' });
  const talkA = await joinAs(T, 'Pip Asks', { person: pip.person, app: 'talk', group: 'grp-pip-a' });
  const talkB = await joinAs(T, 'Pip Asks', { person: pip.person, app: 'talk', group: 'grp-pip-b' });
  const phones = async () => (await pip.call('GET', '/api/v1/mine/household-messages')).json.phones;
  let list = await phones();
  assert.equal(list.length, 2, 'one row a phone');
  assert.ok(list.every((p) => p.canOk === false), 'no Talk has said it asks yet');
  // a Talk that says only what 0.25.7 says: still no
  await talkB.call('GET', '/api/v1/household-messages?can=ring-self,ok-missed');
  assert.equal((await phones()).find((p) => p.talk === talkB.id).canOk, false, 'ring-self and ok-missed are not ok-check');
  let r = await talkA.call('GET', '/api/v1/household-messages?can=ring-self,ok-missed,ok-check');
  assert.equal(r.status, 200);
  list = await phones();
  const a = list.find((p) => p.talk === talkA.id);
  assert.deepEqual([a.here, a.canOk, a.canRing], [true, true, true], 'this phone: its Talk asks and rings');
  assert.equal(list.find((p) => p.talk === talkB.id).canOk, false, 'the other phone still has Connect ask');
  // it lasts 2 days from when that Talk last said it: a Talk that's removed hands the check back to Connect
  // and so does ring-self: a stale phone says "can't ring yet" rather than promising a ring that won't come
  await T.advance(47 * 60 * MINUTE);
  let row = (await phones()).find((p) => p.talk === talkA.id);
  assert.deepEqual([row.canOk, row.canRing], [true, true], 'said 47 hours ago: still asks and rings');
  await T.advance(2 * 60 * MINUTE);
  row = (await phones()).find((p) => p.talk === talkA.id);
  assert.deepEqual([row.canOk, row.canRing], [false, false], 'said 49 hours ago: Connect asks again, and it can\'t ring yet');
  r = await talkA.call('GET', '/api/v1/household-messages?can=ok-check');
  assert.equal((await phones()).find((p) => p.talk === talkA.id).canOk, true, 'said again: Talk asks');
  // kept until that Talk next asks; saying nothing takes it back at once
  r = await talkA.call('GET', '/api/v1/household-messages');
  assert.equal(r.status, 200);
  assert.equal((await phones()).find((p) => p.talk === talkA.id).canOk, false, 'a Talk that stops saying it no longer counts');
  // a send, an ack or the live channel never say what a phone understands: only asking for what's waiting does
  await talkA.call('POST', '/api/v1/household-messages/ack', { ids: [] });
  assert.equal((await phones()).find((p) => p.talk === talkA.id).canOk, false, 'an ack says nothing about ok-check');
});

let okProbes = 0;
const okCheck = (name, fn) => test(name, async (t) => {
  // a name of its own each time: people's names are one per server
  const probe = `Probe Ok ${String.fromCharCode(65 + okProbes++)}`;
  const hi = (await (await joinAs(T, probe)).call('GET', '/api/v1/hello')).json.features ?? [];
  if (!hi.includes('ok-check')) return t.skip('this server has no I\'m OK check yet (older than 0.36.4)');
  return fn(t);
});

okCheck('0.36.4 (A6, X13): the I\'m OK check is off, then tells the people picked only "not answered by" its time', async () => {
  const nan = await joinAs(T, 'Nan Check', { app: 'connect' });
  const alex = await joinAs(T, 'Alex Check');
  const alexTalk = await joinAs(T, 'Alex Check', { person: alex.person, app: 'talk' });
  const kim = await joinAs(T, 'Kim Check');
  await inbox(alexTalk);
  await inbox(kim);
  const get = async () => (await nan.call('GET', '/api/v1/mine/ok-check')).json;
  const put = (b) => nan.call('PUT', '/api/v1/mine/ok-check', b);
  const missed = async (p) => (await inbox(p)).filter((m) => m.kind === 'ok-missed' && m.from === nan.person);
  let c = await get();
  assert.deepEqual([c.on, c.checkBy, c.tell, c.usingAnswers, c.answeredToday], [false, '11:00', [], true, false], 'off by default, checked by 11 am');
  assert.ok(c.people.some((p) => p.id === alex.person) && !c.people.some((p) => p.id === nan.person));
  for (const [b, error] of [[{ checkBy: '25:00' }, 'checkBy'], [{ checkBy: '9:00' }, 'checkBy'], [{ tell: [nan.person] }, 'tell'], [{ tell: ['per_nobody00'] }, 'tell'], [{ on: 'yes' }, 'on'], [{ usingAnswers: 1 }, 'usingAnswers']]) {
    const r = await put(b);
    assert.equal(r.status, 400, JSON.stringify(b));
    assert.equal(r.json.error, error);
  }
  // turned on with 00:00: today's time has passed, so the first check is tomorrow
  let r = await put({ on: true, checkBy: '00:00', tell: [alex.person] });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.deepEqual(r.json.tell.map((p) => p.id), [alex.person]);
  await T.req('POST', '/__test/work');
  assert.equal((await missed(alexTalk)).length, 0, 'nothing on the day it was turned on');
  // the next day, not answered: Alex is told once, and Kim (not picked) isn't
  await T.advance(24 * 60 * MINUTE);
  await T.req('POST', '/__test/work');
  await T.req('POST', '/__test/work');
  const m = await missed(alexTalk);
  assert.equal(m.length, 1, 'once a day');
  assert.deepEqual(Object.keys(m[0]).sort(), ['at', 'by', 'from', 'fromName', 'id', 'kind', 'until'], 'who and the check-by time, nothing about the phone');
  assert.equal(m[0].by, '00:00');
  assert.equal(m[0].fromName, 'Nan Check');
  assert.equal((await missed(kim)).length, 0);
  await ack(alexTalk, [m[0].id]);
  // the day after, answered: nobody is told
  await T.advance(24 * 60 * MINUTE);
  r = await nan.call('POST', '/api/v1/mine/ok-check/ok', {});
  assert.equal(r.status, 200);
  assert.deepEqual(Object.keys(r.json).sort(), ['answeredToday', 'ok']);
  assert.equal((await get()).answeredToday, true);
  await T.req('POST', '/__test/work');
  assert.equal((await missed(alexTalk)).length, 0, 'answered: nothing sent');
  // turned off: nothing more
  assert.equal((await put({ on: false })).json.on, false);
  await T.advance(24 * 60 * MINUTE);
  await T.req('POST', '/__test/work');
  assert.equal((await missed(alexTalk)).length, 0);
});

okCheck('0.36.4 (A6): the check-by time and "today" are the person\'s own zone, as their phone last sent it', async () => {
  const pip = await joinAs(T, 'Pip Zone', { app: 'connect' });
  const ash = await joinAs(T, 'Ash Zone');
  const ashTalk = await joinAs(T, 'Ash Zone', { person: ash.person, app: 'talk' });
  await inbox(ashTalk);
  const work = () => T.req('POST', '/__test/work');
  const missed = async () => (await inbox(ashTalk)).filter((m) => m.kind === 'ok-missed' && m.from === pip.person);
  // 12:00 UTC on 10 January 2030: 2 am on the 11th in Kiritimati (UTC+14)
  await T.setNow(Date.UTC(2030, 0, 10, 12, 0));
  assert.equal((await pip.call('PUT', '/api/v1/mine/ok-check', { zone: 'Not/AZone' })).json.error, 'zone');
  let r = await pip.call('PUT', '/api/v1/mine/ok-check', { on: true, checkBy: '03:00', tell: [ash.person], zone: 'Pacific/Kiritimati' });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.zone, 'Pacific/Kiritimati');
  await work();
  assert.equal((await missed()).length, 0, '2 am there: not yet');
  await T.advance(60 * MINUTE);
  await work();
  let m = await missed();
  assert.equal(m.length, 1, '3 am there: told');
  assert.equal(m[0].by, '03:00');
  await ack(ashTalk, m.map((x) => x.id));
  // Pip flies to Pago Pago (UTC-11): it's 2 am on the 10th there, a day of its own, and 3 am there is what counts
  r = await pip.call('PUT', '/api/v1/mine/ok-check', { zone: 'Pacific/Pago_Pago' });
  assert.equal(r.json.zone, 'Pacific/Pago_Pago');
  assert.equal(r.json.answeredToday, false);
  await work();
  assert.equal((await missed()).length, 0, '2 am in Pago Pago: not yet');
  await T.advance(60 * MINUTE);
  await work();
  m = await missed();
  assert.equal(m.length, 1, '3 am in Pago Pago: told');
  await ack(ashTalk, m.map((x) => x.id));
  // answered with the phone's zone: that day there
  await T.advance(24 * 60 * MINUTE - 2 * 60 * MINUTE);
  r = await pip.call('POST', '/api/v1/mine/ok-check/ok', { zone: 'Pacific/Pago_Pago' });
  assert.equal(r.json.answeredToday, true);
  await T.advance(2 * 60 * MINUTE);
  await work();
  assert.equal((await missed()).length, 0, 'answered that day: nobody told');
  assert.equal((await pip.call('PUT', '/api/v1/mine/ok-check', { on: false })).json.on, false);
});
