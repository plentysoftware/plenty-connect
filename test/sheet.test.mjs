// 0.36.3 (K15): the family emergency sheet. It starts with Plenty Core's four groups (Call first, Doctor, Allergies,
// Water main); admins keep the household's lines, each person adds their own (shown with their name), everyone at
// home reads it, a guest only once it's given to them. The offline copy is on by default and the public link off;
// turned on, the link reads the sheet with no sign-in, read only, and turned off it stops at once. Made-up people
// only. The Rust server only (the Node server stays 0.22.0, so these are skipped under `npm test`).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, phoneOf } from './blackbox/lib.mjs';

const DAY = 86_400_000;
let T;
let on = false;
let alice;
before(async () => {
  T = await startServer();
  alice = await joinAs(T, 'x', { person: T.adminId });
  on = ((await alice.call('GET', '/api/v1/hello')).json.features ?? []).includes('emergency-sheet');
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!on) return t.skip('this server has no emergency sheet yet (older than 0.36.3)');
  return fn(t);
});
const ok = (r) => {
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return r.json;
};
const publicGet = (token) => T.req('GET', '/api/v1/public', { headers: { 'X-Plenty-Link': token } });

only('a new sheet has Core\'s four groups, the offline copy on and the public link off', async () => {
  const w = ok(await T.web('GET', '/api/v1/web/sheet'));
  assert.deepEqual(w.groups.map((g) => [g.id, g.heading, g.note]), [
    ['call', 'CALL FIRST', ''], ['doctor', 'DOCTOR', ''], ['allergies', 'ALLERGIES', 'each person chose'], ['water', 'WATER MAIN', ''],
  ]);
  assert.equal(w.offline, true, 'the offline copy is on by default');
  assert.equal(w.public, false, 'the public link is off by default');
  assert.equal(w.link, null);
  const mine = ok(await alice.call('GET', '/api/v1/mine/sheet'));
  assert.equal(mine.offline, true);
  assert.equal(mine.public, false);
  assert.equal(mine.admin, true);
  assert.ok(mine.groups.every((g) => g.lines.length === 0));
});

only('admins keep the household\'s lines; each person adds their own, shown with their name', async () => {
  const w = ok(await T.web('GET', '/api/v1/web/sheet'));
  const groups = w.groups.map((g) => ({ ...g }));
  groups[0].lines = [{ left: 'Alex', right: '0491 570 006' }, { left: 'Sam', right: '0491 570 157' }];
  groups[1].lines = [{ left: 'Dr Lee, Gum St Clinic', right: '(07) 5550 0101' }];
  groups[3].lines = [{ left: 'Front garden, left of the letterbox', right: '' }];
  groups.push({ heading: 'PETS', note: '', lines: [{ left: 'Biscuit the dog', right: 'Vet 0491 570 110' }] });
  const put = ok(await T.web('PUT', '/api/v1/web/sheet', { groups }));
  assert.equal(put.groups.length, 5);
  assert.match(put.groups[4].id, /^grp_/, 'a new group gets an id');
  const leo = await joinAs(T, 'Leo Child');
  let r = await leo.call('PUT', '/api/v1/mine/sheet', { lines: [{ group: 'allergies', left: 'peanuts', right: 'EpiPen, kitchen drawer' }] });
  const back = ok(r);
  assert.deepEqual(back.mine, [{ group: 'allergies', left: 'peanuts', right: 'EpiPen, kitchen drawer' }]);
  assert.equal(back.admin, false);
  const all = back.groups.find((g) => g.id === 'allergies');
  assert.deepEqual(all.lines.map((l) => [l.left, l.right]), [['Leo Child: peanuts', 'EpiPen, kitchen drawer']]);
  // a line under a group the sheet hasn't got, too many lines and a line too long are refused
  r = await leo.call('PUT', '/api/v1/mine/sheet', { lines: [{ group: 'nope', left: 'x', right: '' }] });
  assert.equal(r.status, 400);
  assert.equal(r.json.error, 'group');
  r = await leo.call('PUT', '/api/v1/mine/sheet', { lines: Array.from({ length: 11 }, () => ({ group: 'call', left: 'x', right: '' })) });
  assert.equal(r.status, 400);
  r = await leo.call('PUT', '/api/v1/mine/sheet', { lines: [{ group: 'call', left: 'x'.repeat(121), right: '' }] });
  assert.equal(r.status, 400);
  assert.equal(r.json.error, 'too-long');
  // everyone at home reads the same sheet
  const kim = await joinAs(T, 'Kim Adult');
  const k = ok(await kim.call('GET', '/api/v1/mine/sheet'));
  assert.deepEqual(k.groups.map((g) => g.heading), ['CALL FIRST', 'DOCTOR', 'ALLERGIES', 'WATER MAIN', 'PETS']);
  assert.equal(k.groups[0].lines[0].right, '0491 570 006');
  assert.deepEqual(k.mine, []);
  // the admins see who added lines
  const w2 = ok(await T.web('GET', '/api/v1/web/sheet'));
  assert.deepEqual(w2.people.map((p) => [p.name, p.lines]), [['Leo Child', 1]]);
  // a group without a heading, or more than 12, is refused
  assert.equal((await T.web('PUT', '/api/v1/web/sheet', { groups: [{ heading: '', lines: [] }] })).status, 400);
  assert.equal((await T.web('PUT', '/api/v1/web/sheet', { groups: Array.from({ length: 13 }, (_, i) => ({ heading: `G${i}`, lines: [] })) })).status, 400);
});

only('the public link: off by default, read only once on, stopped at once when off, replaced by a new one', async () => {
  let w = ok(await T.web('PUT', '/api/v1/web/sheet/settings', { public: true }));
  assert.equal(w.public, true);
  assert.match(w.link, /\/link#[A-Za-z0-9_-]{32}$/);
  const token = w.link.split('#')[1];
  const page = await publicGet(token);
  assert.equal(page.status, 200, JSON.stringify(page.json));
  assert.equal(page.json.kind, 'sheet');
  assert.equal(page.json.write, false);
  assert.match(page.json.name, / · emergency sheet$/);
  const all = page.json.groups.find((g) => g.id === 'allergies');
  assert.equal(all.lines[0].left, 'Leo Child: peanuts');
  assert.ok(!('who' in all.lines[0]), 'the link never shows who\'s who by id');
  const write = await T.req('POST', '/api/v1/public', { body: { op: 'add', title: 'x' }, headers: { 'X-Plenty-Link': token, Origin: T.base } });
  assert.notEqual(write.status, 200, 'the sheet\'s link can\'t change anything');
  // a new link: the old one stops
  w = ok(await T.web('PUT', '/api/v1/web/sheet/settings', { newLink: true }));
  const token2 = w.link.split('#')[1];
  assert.notEqual(token2, token);
  assert.equal((await publicGet(token)).status, 404);
  assert.equal((await publicGet(token2)).status, 200);
  // off: it stops at once
  w = ok(await T.web('PUT', '/api/v1/web/sheet/settings', { public: false }));
  assert.equal(w.public, false);
  assert.equal(w.link, null);
  assert.equal((await publicGet(token2)).status, 404);
  // the offline copy turned off reaches phones
  w = ok(await T.web('PUT', '/api/v1/web/sheet/settings', { offline: false }));
  assert.equal(w.offline, false);
  assert.equal(ok(await alice.call('GET', '/api/v1/mine/sheet')).offline, false);
  w = ok(await T.web('PUT', '/api/v1/web/sheet/settings', { offline: true }));
  assert.equal(w.offline, true);
});

only('a guest reads the sheet only once it\'s given, and never adds to it', async () => {
  const ends = (await T.now()) + 3 * DAY;
  const made = ok(await T.web('POST', '/api/v1/web/guests', { name: 'Priya Sitter', ends, sees: [] }));
  assert.equal(made.guest.sheet, false, 'not given unless ticked');
  const priya = phoneOf(T, () => T.now());
  const j = await T.boxed('POST', '/api/v1/join', { code: made.code, name: 'ignored', device: { pub: priya.pub, name: 'Priya\'s phone', app: 'notes', version: '0.20.0' } });
  assert.equal(j.status, 200, JSON.stringify(j.json));
  priya.id = j.json.deviceId;
  priya.person = j.json.person.id;
  let r = await priya.call('GET', '/api/v1/mine/sheet');
  assert.equal(r.status, 403);
  assert.equal(r.json.error, 'not-given');
  const given = ok(await T.web('PUT', `/api/v1/web/guests/${made.guest.id}/sheet`, { on: true }));
  assert.equal(given.guest.sheet, true);
  r = ok(await priya.call('GET', '/api/v1/mine/sheet'));
  assert.equal(r.guest, true);
  assert.equal(r.groups[0].lines[0].left, 'Alex');
  r = await priya.call('PUT', '/api/v1/mine/sheet', { lines: [{ group: 'call', left: 'x', right: '' }] });
  assert.equal(r.status, 403);
  assert.equal(r.json.error, 'guest');
  ok(await T.web('PUT', `/api/v1/web/guests/${made.guest.id}/sheet`, { on: false }));
  assert.equal((await priya.call('GET', '/api/v1/mine/sheet')).status, 403, 'taken back');
  // a guest made with it ticked has it from the start
  const second = ok(await T.web('POST', '/api/v1/web/guests', { name: 'Omar Sitter', ends, sees: [], sheet: true }));
  assert.equal(second.guest.sheet, true);
});
