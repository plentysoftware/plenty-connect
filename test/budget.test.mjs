// 0.20.3: Plenty Budget's `budget` collection: always private, ids unique per person (not across the server), whole
// cents, no receipt pictures, the sizes it's held to, and what the web page shows (names, never amounts).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync, webOf, phoneOf } from './secure-lib.mjs';

let T;
let web;
before(async () => {
  T = await startServer();
  web = webOf(T);
});
after(async () => {
  await T.close();
});
const pull = async (p, since = 0) => (await p.call('GET', `/api/v1/sync?c=budget&since=${since}&limit=500`)).json;
const account = (over = {}) => ({ _kind: 'account', name: 'Spending', colour: -16711936, icon: 'wallet', startCents: 0, purpose: '', saving: false, daily: true, archived: false, order: 1, updated: 1, ...over });
const txn = (over = {}) => ({ _kind: 'txn', type: 'expense', cents: 1250, account: 'a_spending', toAccount: '', category: 'c_groceries', date: '2026-12-07', note: 'Milk', receipt: '', group: '', goal: '', recurring: '', updated: 1, ...over });
const put = (p, id, data, extra = {}) => sync(p, { c: 'budget', id, base: 0, share: 'private', data, ...extra }, { lastWins: true });

test('hello lists budget and its features', async () => {
  const p = await joinAs(T, 'Hettie', { app: 'budget' });
  const h = (await p.call('GET', '/api/v1/hello?app=budget&version=0.1.0')).json;
  assert.ok(h.collections.includes('budget'));
  for (const f of ['budget', 'parcel-limits', 'parcel-share-body']) assert.ok(h.features.includes(f), f);
  assert.equal((await web('GET', '/api/v1/web/overview')).json.collections.budget, 'Budget: accounts, entries, plans, bills, goals and receipt items');
});

test('two people each have their own account.a_spending: ids are unique per person, and come back as sent', async () => {
  const a = await joinAs(T, 'Bridie', { app: 'budget' });
  const b = await joinAs(T, 'Bruce', { app: 'budget' });
  const r1 = await put(a, 'account.a_spending', account({ name: 'Bridie spending' }));
  const r2 = await put(b, 'account.a_spending', account({ name: 'Bruce spending' }));
  assert.equal(r1.ok, true, JSON.stringify(r1));
  assert.equal(r2.ok, true, JSON.stringify(r2));
  assert.equal(r1.id, 'account.a_spending');
  const got = (await pull(a)).changes;
  assert.equal(got.length, 1);
  assert.equal(got[0].id, 'account.a_spending');
  assert.equal(got[0].data.name, 'Bridie spending');
  assert.equal((await pull(b)).changes[0].data.name, 'Bruce spending');
  // each can change their own (the later change wins), and a second phone of the same person sees it
  const again = await sync(a, { c: 'budget', id: 'account.a_spending', base: 0, data: account({ name: 'Bridie again' }) }, { lastWins: true });
  assert.equal(again.ok, true);
  assert.equal((await pull(a)).changes.pop().data.name, 'Bridie again');
  assert.equal((await pull(b)).changes[0].data.name, 'Bruce spending');
});

test('a second phone of the same person takes everything down; deleting goes to the other phone too', async () => {
  const a1 = await joinAs(T, 'Brenna', { app: 'budget' });
  const inv = await web('POST', '/api/v1/web/invite', { person: a1.person });
  const a2 = phoneOf(T);
  const j = await T.boxed('POST', '/api/v1/join', { code: inv.json.code, device: { pub: a2.pub, name: 'Second', app: 'budget', version: '0.1.0' } });
  a2.id = j.json.deviceId;
  a2.person = j.json.person.id;
  await put(a1, 'account.a_bills', account({ name: 'Bills' }));
  await put(a1, 'txn.t_abc', txn());
  assert.deepEqual((await pull(a2)).changes.map((c) => c.id).sort(), ['account.a_bills', 'txn.t_abc']);
  const del = await sync(a1, { c: 'budget', id: 'txn.t_abc', base: 0, deleted: true, data: null }, { lastWins: true });
  assert.equal(del.ok, true);
  assert.equal((await pull(a2)).changes.find((c) => c.id === 'txn.t_abc').deleted, true);
});

test('always private: asking to share it is refused, and it never reaches anyone else', async () => {
  const a = await joinAs(T, 'Brigid', { app: 'budget' });
  const b = await joinAs(T, 'Brodie', { app: 'budget' });
  for (const share of ['household', `people:${b.person}=edit`]) {
    const r = await put(a, 'account.a_savings', account(), { share });
    assert.equal(r.error, 'private-only', share);
    assert.match(r.message, /only ever yours/);
  }
  assert.equal((await put(a, 'account.a_savings', account())).ok, true);
  assert.equal((await pull(b)).changes.length, 0);
});

test('what each kind must be: _kind, an id that starts with it, and whole cents from 0 to 9,999,999,999,999', async () => {
  const p = await joinAs(T, 'Bernie', { app: 'budget' });
  assert.equal((await put(p, 'txn.t_1', { ...txn(), _kind: undefined })).error, 'bad');
  assert.equal((await put(p, 'txn.t_1', { ...txn(), _kind: 'shoe' })).error, 'bad');
  assert.equal((await put(p, 'account.t_1', txn())).error, 'bad', 'the id says another kind');
  assert.equal((await put(p, 'txn.t_1', txn({ cents: 12.5 }))).error, 'bad');
  assert.equal((await put(p, 'txn.t_1', txn({ cents: -1 }))).error, 'bad');
  assert.equal((await put(p, 'txn.t_1', txn({ cents: '1250' }))).error, 'bad');
  assert.equal((await put(p, 'txn.t_1', txn({ cents: 9_999_999_999_999 + 1 }))).error, 'bad');
  assert.equal((await put(p, 'account.a_x', account({ startCents: 1.5 }))).error, 'bad');
  assert.equal((await put(p, 'goal.g_1', { _kind: 'goal', name: 'Car', targetCents: 100, savedCents: -5, account: '', by: '', done: false, updated: 1 })).error, 'bad');
  assert.equal((await put(p, 'plan.p_1', { _kind: 'plan', period: '2026-12-01', account: '', category: 'c_x', cents: 500, typedSpent: 3.5, updated: 1 })).error, 'bad');
  // good ones: the biggest amount, zero, and a plan with no typed amount
  assert.equal((await put(p, 'txn.t_2', txn({ cents: 9_999_999_999_999 }))).ok, true);
  assert.equal((await put(p, 'account.a_zero', account({ startCents: 0 }))).ok, true);
  assert.equal((await put(p, 'plan.p_2', { _kind: 'plan', period: '2026-12-01', account: '', category: 'c_x', cents: 500, typedSpent: null, updated: 1 })).ok, true);
  assert.equal((await put(p, 'plan.p_3', { _kind: 'plan', period: '2026-12-01', account: '', category: 'c_x', cents: 500, typedSpent: 300, updated: 1 })).ok, true);
});

test('too big: a record over 16 KB, text over 200 letters, a receipt with more than 200 items (the usual too-big answer)', async () => {
  const p = await joinAs(T, 'Barney', { app: 'budget' });
  const long = await put(p, 'txn.t_long', txn({ note: 'x'.repeat(201) }));
  assert.equal(long.error, 'too-big');
  assert.equal((await put(p, 'txn.t_ok', txn({ note: 'x'.repeat(200) }))).ok, true);
  const item = (i) => ({ name: `Item ${i}`, cents: 100, category: 'c_groceries', account: 'a_spending' });
  const base = { _kind: 'receipt', shop: 'Coles', date: '2026-12-07', totalCents: 500, updated: 1 };
  assert.equal((await put(p, 'receipt.x_200', { ...base, items: Array.from({ length: 200 }, (_, i) => item(i)) })).ok, true);
  assert.equal((await put(p, 'receipt.x_201', { ...base, items: Array.from({ length: 201 }, (_, i) => item(i)) })).error, 'too-big');
  // many short fields that add up to over 16 KB
  const bloated = txn({ extra: Array.from({ length: 400 }, (_, i) => `field number ${i} with some words in it`) });
  assert.equal((await put(p, 'txn.t_bloat', bloated)).error, 'too-big');
});

test('never a receipt picture: image, hash and text are refused on a receipt, and items carry no pictures', async () => {
  const p = await joinAs(T, 'Bella', { app: 'budget' });
  const base = { _kind: 'receipt', shop: 'Aldi', date: '2026-12-07', totalCents: 1000, items: [{ name: 'Bread', cents: 1000, category: 'c_groceries', account: 'a_spending' }], updated: 1 };
  assert.equal((await put(p, 'receipt.x_1', base)).ok, true);
  for (const k of ['image', 'hash', 'text']) {
    const r = await put(p, `receipt.x_${k}`, { ...base, [k]: 'aGVsbG8' });
    assert.equal(r.error, 'bad', k);
    assert.match(r.message, /doesn't keep receipt pictures/);
  }
  assert.equal((await put(p, 'receipt.x_item', { ...base, items: [{ name: 'Bread', cents: 1000, image: 'aGk' }] })).error, 'bad');
  assert.equal((await put(p, 'receipt.x_cents', { ...base, items: [{ name: 'Bread', cents: 1.5 }] })).error, 'bad');
  const saved = (await pull(p)).changes.map((c) => c.id);
  assert.deepEqual(saved, ['receipt.x_1']);
});

test('ids: only ones Budget could send (up to 115 characters), and nothing that could be another person\'s', async () => {
  const p = await joinAs(T, 'Barry', { app: 'budget' });
  const q = await joinAs(T, 'Beryl', { app: 'budget' });
  assert.equal((await put(p, `txn.${'a'.repeat(115 - 4)}`, txn())).ok, true);
  assert.equal((await put(p, `txn.${'a'.repeat(115 - 3)}`, txn())).error, 'bad');
  assert.equal((await put(p, 'txn.has space', txn())).error, 'bad');
  assert.equal((await put(p, '__proto__', txn())).error, 'bad');
  // an id that looks like another person's scoped one is just an id: it lands in this person's own space
  const sneaky = await put(p, `${q.person}.txn.t_sneak`, txn());
  assert.equal(sneaky.error, 'bad', 'it doesn\'t start with its kind');
  assert.equal((await pull(q)).changes.length, 0);
});

test('the web page names accounts, goals and bills, counts the rest, and never shows an amount or a note', async () => {
  const p = await joinAs(T, 'Basil', { app: 'budget' });
  await put(p, 'account.a_bills', account({ name: 'Bills account' }));
  await put(p, 'txn.t_secret', txn({ cents: 987654, note: 'Private thing' }));
  await put(p, 'goal.g_boat', { _kind: 'goal', name: 'Boat', targetCents: 5_000_000, account: 'a_bills', savedCents: 10, by: '', done: false, updated: 1 });
  await put(p, 'bill.r_rent', { _kind: 'bill', title: 'Rent', type: 'expense', cents: 250000, account: 'a_bills', toAccount: '', category: 'c_rent', repeat: 'weekly', next: '2026-12-10', dayOfMonth: 0, auto: false, note: '', updated: 1 });
  const list = (await web('GET', '/api/v1/web/list/budget')).json;
  const mine = list.items.filter((i) => i.ownerId === p.person);
  assert.deepEqual(mine.map((i) => i.label).sort(), ['Account: Bills account', 'Bill: Rent', 'Goal: Boat']);
  assert.ok(list.entries >= 1);
  const json = JSON.stringify(list);
  for (const secret of ['987654', 'Private thing', '5000000', '250000']) assert.ok(!json.includes(secret), secret);
  // Recently deleted: an entry by its kind only
  await sync(p, { c: 'budget', id: 'txn.t_secret', base: 0, deleted: true, data: null }, { lastWins: true });
  const gone = (await web('GET', '/api/v1/web/deleted')).json.items.find((i) => i.c === 'budget' && i.id.endsWith('txn.t_secret'));
  assert.equal(gone.name, 'Entry');
  assert.ok(!JSON.stringify(gone).includes('Private thing'));
});

test('downloads: one person\'s Budget as json with the ids Budget uses; it\'s in "Everything"', async () => {
  const p = await joinAs(T, 'Beau', { app: 'budget' });
  await put(p, 'account.a_savings', account({ name: 'Savings' }));
  const r = await web('GET', `/api/v1/web/download/budget?person=${p.person}`);
  assert.equal(r.status, 200);
  const rows = JSON.parse(r.buf?.toString?.('utf8') ?? r.text ?? JSON.stringify(r.json));
  assert.equal(rows.length, 1);
  assert.equal(rows[0].id, 'account.a_savings');
  assert.equal(rows[0].name ?? rows[0].data?.name, 'Savings');
});

test('leaving: a person who goes has their Budget deleted with the rest of what they owned', async () => {
  const p = await joinAs(T, 'Bunty', { app: 'budget' });
  await put(p, 'account.a_savings', account());
  assert.equal(T.S.ownedCount(p.person) >= 1, true);
  T.S.removePerson(p.person);
  assert.equal(T.S.db.prepare("SELECT COUNT(*) AS n FROM records WHERE coll = 'budget' AND owner = ? AND deleted = 0").get(p.person).n, 0);
});

test('a collection this server doesn\'t have is said so (unknown-collection), for reads and for sends', async () => {
  const p = await joinAs(T, 'Bartle', { app: 'budget' });
  const r = await p.call('GET', '/api/v1/sync?c=nothing&since=0');
  assert.equal(r.status, 400);
  assert.equal(r.json.error, 'unknown-collection');
  assert.equal((await p.call('GET', '/api/v1/sync?c=&since=0')).json.error, 'collections');
  const s = await sync(p, { c: 'nothing', id: 'x.1', base: 0, data: { a: 1 } }, { lastWins: true });
  assert.equal(s.error, 'unknown-collection');
  assert.equal(s.id, 'x.1');
});

test('refusals that had no words now have some (a phone can show why), and ones that already had keep theirs', async () => {
  const a = await joinAs(T, 'Wilma', { app: 'notes' });
  const b = await joinAs(T, 'Winton', { app: 'notes' });
  const mine = await sync(a, { c: 'todo', id: `${a.person}.thing`, data: { title: 'x', kind: 'item' } });
  assert.equal(mine.ok, true);
  const odd = await sync(b, { c: 'notes', id: '__proto__', data: { title: 'x' } });
  assert.equal(odd.error, 'bad');
  assert.match(odd.message, /couldn't take that one/);
  const none = await sync(b, { c: 'todo', id: 'plain.one', base: 0 });
  assert.equal(none.error, 'no-data');
  assert.match(none.message, /nothing in it/);
  const long = await sync(b, { c: 'calls', id: `${b.id.slice(0, 12)}.1`, data: { note: 'x'.repeat(1001) } });
  assert.equal(long.error, 'note-too-long');
  assert.match(long.message, /1000 characters/);
});
