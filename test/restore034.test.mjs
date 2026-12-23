// 0.35.0 (plan S8): what Plenty Core 0.34.0's join runner and restoring sync rely on, pinned down by test.
//
// The runner's calls, in order: join → hello → sync GET from 0, a page at a time → the restore list (in the join
// answer and in hello). Nothing new on the server; these tests say what Core may count on:
//   1. a reinstall on the same phone: the old install is "replaced", its things are listed for the new one
//      (samePhone), and every one of them comes down in the first full pull;
//   2. a replaced phone (the old one lost and removed from the web page): its Talk contacts are listed for the new
//      phone's Talk (not samePhone) and come down there too (decision 8);
//   3. two live phones of one person: each sees and changes the other's own records, because sync GET filters by
//      person and share, never by the install's prefix (decision 7: Notes stays in step); nothing is offered to
//      "restore" from a phone that is still there;
// plus one timing check on a filled folder (5,000 records), so the runner's loading bar has a known wait. Its
// numbers go in the job summary.
// The Rust server only (the Node server stays 0.22.0): skipped there, as the other 0.35.0 tests.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { randomBytes } from 'node:crypto';
import { appendFileSync } from 'node:fs';
import { startServer, phoneOf, sync } from './blackbox/lib.mjs';

let T;
let on = false;
let skew = 0;
before(async () => {
  T = await startServer();
  // the phones sign with the server's clock (held by the test fixtures), read once so the timing has no extra calls
  skew = (await T.now()) - Date.now();
  on = ((await T.req('GET', '/api/v1/health')).json?.version ?? '0').split('.').map(Number)[1] >= 35;
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!on) return t.skip('the Node server stays 0.22.0');
  return fn(t);
});

const invite = async (person) => (await T.web('POST', '/api/v1/web/invite', person ? { person } : {})).json.code;
/** An app joining as a fresh install (apps since 0.11 say which install they are), as the join runner does. */
async function join({ person = null, name = 'Pia', app, group, install = randomBytes(16).toString('base64url') }) {
  const p = phoneOf(T, () => Date.now() + skew);
  const r = await T.boxed('POST', '/api/v1/join', { code: await invite(person), name, device: { pub: p.pub, name: 'Pixel 9a', app, version: '0.23.0', group, install } });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  p.id = r.json.deviceId;
  p.person = r.json.person.id;
  p.joined = r.json;
  p.pre = `${r.json.deviceId.slice(0, 12)}.`;
  return p;
}
/** The first full pull, a page at a time, as the runner does it: every live record of these collections. */
async function pullAll(p, colls, limit = 500) {
  const out = new Map();
  let since = 0;
  let pages = 0;
  for (;;) {
    const r = await p.call('GET', `/api/v1/sync?c=${colls}&since=${since}&limit=${limit}`);
    assert.equal(r.status, 200, JSON.stringify(r.json));
    pages += 1;
    for (const ch of r.json.changes) {
      if (ch.deleted) out.delete(ch.id);
      else out.set(ch.id, ch);
    }
    if (!r.json.more) return { records: out, pages };
    since = r.json.until;
  }
}
const removePhone = async (p) => assert.equal((await T.web('DELETE', `/api/v1/web/devices/${p.id}`)).status, 200);

only('1. a reinstall on the same phone: the old install is listed (replaced, samePhone) and all its things come down in the first pull', async () => {
  const g = 'a1a1a1a1a1a1a1a1';
  const old = await join({ app: 'notes', group: g, name: 'Ria' });
  const res = await sync(old, [
    { c: 'notes', id: `${old.pre}f1`, base: 0, data: { kind: 'folder', name: 'Recipes' } },
    { c: 'notes', id: `${old.pre}1`, base: 0, data: { kind: 'note', title: 'Shopping', folder: `${old.pre}f1` } },
    { c: 'notes', id: `${old.pre}2`, base: 0, share: 'household', data: { kind: 'note', title: 'Bin night' } },
  ]);
  assert.ok(res.every((x) => x.ok), JSON.stringify(res));

  const fresh = await join({ person: old.person, app: 'notes', group: g });
  assert.notEqual(fresh.id, old.id);
  const want = { prefix: old.pre, replaced: true, samePhone: true, records: 3 };
  const pick = (x) => ({ prefix: x.prefix, replaced: x.replaced, samePhone: x.samePhone, records: x.records });
  assert.deepEqual(fresh.joined.restore.map(pick), [want], 'the join answer lists the old install');
  const hello = await fresh.call('GET', '/api/v1/hello?app=notes');
  assert.equal(hello.status, 200);
  assert.deepEqual(hello.json.restore.map(pick), [want], 'hello lists it too (a runner that missed the join answer)');
  const { records } = await pullAll(fresh, 'notes');
  assert.deepEqual([...records.keys()].sort(), [`${old.pre}1`, `${old.pre}2`, `${old.pre}f1`].sort(), 'everything of the old install, private and shared');
  assert.equal(records.get(`${old.pre}1`).owner, old.person);
});

only('2. a replaced phone: the lost phone is removed, and its Talk contacts are listed for the new phone and come down there', async () => {
  const lost = await join({ app: 'talk', group: 'b2b2b2b2b2b2b2b2', name: 'Sol' });
  const res = await sync(lost, [
    { c: 'contacts', id: `${lost.pre}1`, base: 0, data: { name: { given: 'Nan', family: 'Reid' }, phones: [{ type: 'mobile', number: '0400 000 000' }] } },
    { c: 'contacts', id: `${lost.pre}2`, base: 0, data: { name: { given: 'Dr', family: 'Lee' }, phones: [{ type: 'work', number: '07 3000 0000' }] } },
    { c: 'calls', id: `${lost.pre}c1`, base: 0, data: { number: '0400 000 000', at: 1766000000000, kind: 'in', seconds: 42 } },
  ]);
  assert.ok(res.every((x) => x.ok), JSON.stringify(res));
  await removePhone(lost);

  const fresh = await join({ person: lost.person, app: 'talk', group: 'c3c3c3c3c3c3c3c3' });
  const listed = fresh.joined.restore.find((x) => x.prefix === lost.pre);
  assert.ok(listed, `the lost phone's Talk is listed: ${JSON.stringify(fresh.joined.restore)}`);
  assert.equal(listed.samePhone, false);
  assert.equal(listed.replaced, false, 'removed, not replaced: it was another phone');
  assert.equal(listed.records, 3);
  const { records } = await pullAll(fresh, 'contacts,calls');
  assert.deepEqual([...records.keys()].sort(), [`${lost.pre}1`, `${lost.pre}2`, `${lost.pre}c1`].sort());
  // and the new phone may take them over as its own (Core's restoring sync moves them)
  const moved = await fresh.call('POST', '/api/v1/move', { moves: [{ c: 'contacts', from: `${lost.pre}1`, to: `${fresh.pre}1` }] });
  assert.equal(moved.status, 200);
  assert.ok(moved.json.results[0].ok, JSON.stringify(moved.json));
});

only('3. two live phones of one person: each sees and changes the other\'s own records; nothing to restore; nobody else sees them', async () => {
  const a = await join({ app: 'notes', group: 'd4d4d4d4d4d4d4d4', name: 'Tam' });
  const b = await join({ person: a.person, app: 'notes', group: 'e5e5e5e5e5e5e5e5' });
  assert.deepEqual(b.joined.restore, [], 'a phone that is still there is a phone of its own, not something to restore');
  const put = await sync(a, { c: 'notes', id: `${a.pre}1`, base: 0, data: { kind: 'note', title: 'Gift ideas' } });
  assert.equal(put.ok, true, JSON.stringify(put));

  const onB = (await pullAll(b, 'notes')).records.get(`${a.pre}1`);
  assert.ok(onB, 'the other phone gets a private note made on the first');
  assert.equal(onB.data.title, 'Gift ideas');
  const edit = await sync(b, { c: 'notes', id: `${a.pre}1`, base: onB.rev, data: { ...onB.data, title: 'Gift ideas (Mum)' } });
  assert.equal(edit.ok, true, JSON.stringify(edit));
  assert.equal((await pullAll(a, 'notes')).records.get(`${a.pre}1`).data.title, 'Gift ideas (Mum)', 'and the first phone gets the change back');

  const other = await join({ app: 'notes', group: 'f6f6f6f6f6f6f6f6', name: 'Uma' });
  assert.equal((await pullAll(other, 'notes')).records.has(`${a.pre}1`), false, 'another person never sees a private note');
});

only('timing: join → hello → the first full pull → the restore list on a folder of 5,000 records', async () => {
  const g = 'a7a7a7a7a7a7a7a7';
  const old = await join({ app: 'notes', group: g, name: 'Vic' });
  const N = 5000;
  for (let i = 0; i < N; i += 1000) {
    const batch = [];
    for (let j = i; j < Math.min(N, i + 1000); j += 1) {
      batch.push({ c: 'notes', id: `${old.pre}${j + 1}`, base: 0, data: { kind: 'note', title: `Note ${j + 1}`, text: 'Milk, bread, eggs and a long enough line to be like a real note on a phone.' } });
    }
    const res = await sync(old, batch);
    assert.ok(res.every((x) => x.ok), JSON.stringify(res.find((x) => !x.ok)));
  }

  const t0 = performance.now();
  const fresh = await join({ person: old.person, app: 'notes', group: g });
  const t1 = performance.now();
  const hello = await fresh.call('GET', '/api/v1/hello?app=notes');
  assert.equal(hello.status, 200);
  const t2 = performance.now();
  const { records, pages } = await pullAll(fresh, 'notes');
  const t3 = performance.now();
  // (the household's shared notes from the tests above come down too)
  assert.equal([...records.keys()].filter((id) => id.startsWith(old.pre)).length, N, 'every record came down');
  assert.equal(hello.json.restore.find((x) => x.prefix === old.pre)?.records, N);

  const ms = (x) => Math.round(x);
  const line = `Join runner on ${N} records: join ${ms(t1 - t0)} ms, hello ${ms(t2 - t1)} ms, first full pull ${ms(t3 - t2)} ms (${pages} pages of 500), all ${ms(t3 - t0)} ms`;
  console.log(line);
  if (process.env.GITHUB_STEP_SUMMARY) {
    try {
      appendFileSync(process.env.GITHUB_STEP_SUMMARY, `\n${line}\n`);
    } catch {
      /* no summary outside a job */
    }
  }
  // a guard, not the measure: a GitHub runner does it in a few seconds; a minute means something went badly wrong
  assert.ok(t3 - t0 < 60_000, line);
});

only("4. Talk's four apps (0.35.3): a removed Contacts or Phone install is offered to the person's new Talk, and its things come down there", async () => {
  const oldContacts = await join({ app: 'contacts', group: 'd4d4d4d4d4d4d4d4', name: 'Ren' });
  const oldPhone = await join({ person: oldContacts.person, app: 'phone', group: 'd4d4d4d4d4d4d4d4' });
  const notes = await join({ person: oldContacts.person, app: 'notes', group: 'd4d4d4d4d4d4d4d4' });
  let res = await sync(oldContacts, [{ c: 'contacts', id: `${oldContacts.pre}1`, base: 0, data: { name: { given: 'Ada', family: 'Ng' }, phones: [{ type: 'mobile', number: '0400 111 111' }] } }]);
  assert.ok(res.every((x) => x.ok), JSON.stringify(res));
  res = await sync(oldPhone, [{ c: 'calls', id: `${oldPhone.pre}c1`, base: 0, data: { number: '0400 111 111', at: 1766000000000, kind: 'out', seconds: 9 } }]);
  assert.ok(res.every((x) => x.ok), JSON.stringify(res));
  res = await sync(notes, [{ c: 'notes', id: `${notes.pre}n1`, base: 0, data: { kind: 'note', title: 'Not Talk' } }]);
  assert.ok(res.every((x) => x.ok), JSON.stringify(res));
  for (const p of [oldContacts, oldPhone, notes]) await removePhone(p);

  const talk = await join({ person: oldContacts.person, app: 'talk', group: 'e5e5e5e5e5e5e5e5' });
  const prefixes = talk.joined.restore.map((x) => x.prefix).sort();
  assert.deepEqual(prefixes, [oldContacts.pre, oldPhone.pre].sort(), `Contacts and Phone are offered, Notes isn't: ${JSON.stringify(talk.joined.restore)}`);
  const hello = await talk.call('GET', '/api/v1/hello?app=talk');
  assert.deepEqual(hello.json.restore.map((x) => x.prefix).sort(), prefixes, 'hello lists them too');
  const { records } = await pullAll(talk, 'contacts,calls');
  assert.ok(records.has(`${oldContacts.pre}1`) && records.has(`${oldPhone.pre}c1`), 'their things come down in the first pull');

  // the other way round: a new Plenty Contacts is offered the removed Talk's things, and an unrelated app nothing
  await removePhone(talk);
  const contacts = await join({ person: oldContacts.person, app: 'contacts', group: 'f6f6f6f6f6f6f6f6' });
  assert.ok(contacts.joined.restore.some((x) => x.prefix === oldContacts.pre), JSON.stringify(contacts.joined.restore));
  const notes2 = await join({ person: oldContacts.person, app: 'notes', group: 'f6f6f6f6f6f6f6f6' });
  assert.deepEqual(notes2.joined.restore.map((x) => x.prefix), [notes.pre], 'Notes is offered only Notes');
});
