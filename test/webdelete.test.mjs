// Deleting data from the web page (0.35.5, Declan, 24 Dec 2026: "you can download data, but you can't delete it"),
// and the sync's totals for "N of M". The Rust server only (features `delete-kept` and `sync-totals`).
// - An admin deletes their own things, or the household's, per kind or one at a time; never another person's.
// - Whole kinds need DELETE typed. The preview says exactly what goes, contents included.
// - "From Plenty Connect only": phones keep theirs; the delete reaches only a phone that asks with kept=1 (as
//   gone: "kept"); any send of it after (an older Core) is answered ok with dropped: true and not stored; putting it
//   back takes it off the list.
// - "Everywhere": an ordinary delete phones hear of, a calendar taking its events.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync } from './blackbox/lib.mjs';

let T;
let has = false;
before(async () => {
  T = await startServer();
  const p = await joinAs(T, 'Probe', { app: 'talk' });
  const f = (await p.call('GET', '/api/v1/hello?app=talk')).json.features ?? [];
  has = f.includes('delete-kept') && f.includes('sync-totals');
});
const only = (name, fn) => test(name, async (t) => {
  if (!has) return t.skip('this server has no delete-kept or sync-totals (older than 0.35.5)');
  return fn(t);
});
after(async () => {
  if (T) await T.close();
});

/** Every change a phone gets from the start, a page at a time, with these extra query words. */
async function pullAll(p, c, extra = '') {
  const out = [];
  let since = 0;
  for (;;) {
    const r = await p.call('GET', `/api/v1/sync?c=${c}&since=${since}&limit=500${extra}`);
    assert.equal(r.status, 200, JSON.stringify(r.json));
    out.push(...r.json.changes);
    if (!r.json.more) return out;
    since = r.json.until;
  }
}
const lastOf = (changes, id) => changes.filter((x) => x.id === id).at(-1) ?? null;
const contact = (name) => ({ kind: 'contact', name, phones: [{ number: '0400 000 000' }] });

only('hello says delete-kept and sync-totals', async () => {
  const p = await joinAs(T, 'Hal', { app: 'contacts' });
  const f = (await p.call('GET', '/api/v1/hello?app=contacts')).json.features;
  assert.ok(f.includes('delete-kept'));
  assert.ok(f.includes('sync-totals'));
});

only('the preview counts only your own; whole kinds need DELETE; another person\'s is theirs (403)', async () => {
  const mine = await joinAs(T, 'Admin phone', { person: T.adminId, app: 'talk' });
  const other = await joinAs(T, 'Olive', { app: 'talk' });
  for (const n of [1, 2, 3]) assert.equal((await sync(mine, { c: 'contacts', id: `${mine.person}.p${n}`, base: 0, data: contact(`Pat ${n}`) })).ok, true);
  const theirs = `${other.person}.o1`;
  assert.equal((await sync(other, { c: 'contacts', id: theirs, base: 0, data: contact('Oscar') })).ok, true);

  const pre = await T.web('POST', '/api/v1/web/delete/preview', { colls: ['contacts'] });
  assert.equal(pre.status, 200, JSON.stringify(pre.json));
  assert.equal(pre.json.total, 3, 'only the admin\'s own three');
  assert.equal(pre.json.kinds[0].c, 'contacts');
  assert.equal(pre.json.kinds[0].count, 3);
  assert.equal(pre.json.confirm, 'DELETE');

  const noWord = await T.web('POST', '/api/v1/web/delete', { colls: ['contacts'], where: 'connect' });
  assert.equal(noWord.status, 400);
  assert.equal(noWord.json.error, 'confirm');
  const wrong = await T.web('POST', '/api/v1/web/delete', { colls: ['contacts'], where: 'connect', confirm: 'delete' });
  assert.equal(wrong.json.error, 'confirm', 'in capitals');
  const noWhere = await T.web('POST', '/api/v1/web/delete', { colls: ['contacts'], confirm: 'DELETE' });
  assert.equal(noWhere.json.error, 'where');

  for (const where of ['connect', 'everywhere']) {
    const r = await T.web('POST', '/api/v1/web/delete', { colls: ['contacts'], ids: [theirs], where });
    assert.equal(r.status, 403, JSON.stringify(r.json));
    assert.equal(r.json.error, 'not-owner');
  }
  const peek = await T.web('POST', '/api/v1/web/delete/preview', { colls: ['contacts'], ids: [theirs] });
  assert.equal(peek.status, 403);
  assert.equal(lastOf(await pullAll(other, 'contacts'), theirs).deleted, false, 'still theirs, untouched');
  const unknown = await T.web('POST', '/api/v1/web/delete/preview', { colls: ['nope'] });
  assert.equal(unknown.status, 404);
});

only('from Plenty Connect only: phones keep theirs, an older Core\'s send is ok/dropped and not stored, kept=1 hears gone: "kept"', async () => {
  const phone = await joinAs(T, 'Kim', { person: T.adminId, app: 'contacts' });
  const id = `${phone.person}.k1`;
  const made = await sync(phone, { c: 'contacts', id, base: 0, data: contact('Kerry') });
  assert.equal(made.ok, true);
  const mark = made.rev;

  const r = await T.web('POST', '/api/v1/web/delete', { colls: ['contacts'], ids: [id], where: 'connect' });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.deleted, 1);
  assert.equal(r.json.where, 'connect');

  // an older Core (no kept=1) is never told, from the start or from where it was
  const old = await pullAll(phone, 'contacts');
  assert.equal(lastOf(old, id), null, 'never sent as a delete (a phone pulling from the start just doesn\'t get it)');
  const since = (await phone.call('GET', `/api/v1/sync?c=contacts&since=${mark}&limit=500`)).json;
  assert.ok(!since.changes.some((x) => x.id === id), 'no delete from where the phone was');

  // a newer Core hears it as kept
  const kept = lastOf(await pullAll(phone, 'contacts', '&kept=1'), id);
  assert.equal(kept.deleted, true);
  assert.equal(kept.gone, 'kept');
  assert.equal(kept.data, null);

  // an older Core sends its copy again (an edit, on its old base, last wins or not): ok, dropped, not stored
  for (const lastWins of [true, false]) {
    const again = await sync(phone, { c: 'contacts', id, base: made.rev, data: contact('Kerry changed') }, { lastWins });
    assert.equal(again.ok, true, JSON.stringify(again));
    assert.equal(again.dropped, true);
  }
  const del = await sync(phone, { c: 'contacts', id, base: made.rev, deleted: true });
  assert.equal(del.ok, true, 'its own delete after is fine too');
  const after = lastOf(await pullAll(phone, 'contacts', '&kept=1'), id);
  assert.equal(after.gone, 'kept', 'nothing was stored');
  const dl = await T.web('GET', `/api/v1/web/download/contacts?person=${phone.person}`);
  assert.ok(!dl.buf.toString('utf8').includes('Kerry'), 'not in Download data');

  // someone else's phone sending that id is refused as someone else's
  const stranger = await joinAs(T, 'Stan', { app: 'contacts' });
  const s = await sync(stranger, { c: 'contacts', id, base: 0, data: contact('Not yours') }, { lastWins: true });
  assert.equal(s.error, 'taken', JSON.stringify(s));

  // something made again on a phone has a new id: it's new, and syncs
  const fresh = await sync(phone, { c: 'contacts', id: `${phone.person}.k2`, base: 0, data: contact('Kerry') });
  assert.equal(fresh.ok, true);
  assert.equal(fresh.dropped, undefined);
});

only('putting it back takes it off the list: phones\' sends are taken again', async () => {
  const phone = await joinAs(T, 'Pip', { person: T.adminId, app: 'contacts' });
  const id = `${phone.person}.b1`;
  assert.equal((await sync(phone, { c: 'contacts', id, base: 0, data: contact('Bea') })).ok, true);
  assert.equal((await T.web('POST', '/api/v1/web/delete', { colls: ['contacts'], ids: [id], where: 'connect' })).status, 200);
  const back = await T.web('POST', '/api/v1/web/deleted/restore', { c: 'contacts', id });
  assert.equal(back.status, 200, JSON.stringify(back.json));
  const live = lastOf(await pullAll(phone, 'contacts'), id);
  assert.equal(live.deleted, false, 'back, and every phone hears it');
  assert.equal(live.data.name, 'Bea');
  const edit = await sync(phone, { c: 'contacts', id, base: live.rev, data: contact('Bea again') });
  assert.equal(edit.ok, true);
  assert.equal(edit.dropped, undefined, 'taken, not dropped');
  assert.equal(lastOf(await pullAll(phone, 'contacts'), id).data.name, 'Bea again');
});

only('everywhere: phones are told, and a calendar takes its events (the preview says so)', async () => {
  const phone = await joinAs(T, 'Cal', { person: T.adminId, app: 'calendar' });
  const cal = `${phone.person}.cal1`;
  const ev = `${phone.person}.ev1`;
  assert.equal((await sync(phone, { c: 'calendars', id: cal, base: 0, data: { name: 'Work', color: '#0B6E4F' } })).ok, true);
  assert.equal((await sync(phone, { c: 'events', id: ev, base: 0, data: { calendar: cal, title: 'Stand-up', start: 1797000000000, end: 1797000900000 } })).ok, true);

  const pre = await T.web('POST', '/api/v1/web/delete/preview', { colls: ['calendars'], ids: [cal] });
  assert.equal(pre.status, 200, JSON.stringify(pre.json));
  assert.equal(pre.json.total, 2);
  const events = pre.json.kinds.find((k) => k.c === 'events');
  assert.equal(events.count, 1);
  assert.equal(events.asked, false, 'inside what goes');
  assert.equal(pre.json.confirm, null, 'single things need no typing');

  const r = await T.web('POST', '/api/v1/web/delete', { colls: ['calendars'], ids: [cal], where: 'everywhere' });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.deleted, 2);
  const cals = lastOf(await pullAll(phone, 'calendars'), cal);
  const evs = lastOf(await pullAll(phone, 'events'), ev);
  assert.equal(cals.deleted, true);
  assert.equal(cals.gone, undefined, 'an ordinary delete');
  assert.equal(evs.deleted, true, 'its event went with it');
  // and it can still be put back, events and all
  const back = await T.web('POST', '/api/v1/web/deleted/restore', { c: 'calendars', id: cal });
  assert.equal(back.status, 200, JSON.stringify(back.json));
  assert.equal(lastOf(await pullAll(phone, 'events'), ev).deleted, false);
});

only('a whole kind, everywhere, and the household\'s only for admins\' own household things', async () => {
  const phone = await joinAs(T, 'Wren', { person: T.adminId, app: 'messages' });
  for (const n of [1, 2]) assert.equal((await sync(phone, { c: 'messages', id: `${phone.person}.m${n}`, base: 0, data: { kind: 'sms', address: '0400000000', body: `Hi ${n}`, date: 1797000000000 + n } })).ok, true);
  const r = await T.web('POST', '/api/v1/web/delete', { colls: ['messages'], where: 'everywhere', confirm: 'DELETE' });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.deleted, 2);
  const all = await pullAll(phone, 'messages');
  assert.ok(all.filter((x) => x.id.startsWith(`${phone.person}.m`)).every((x) => lastOf(all, x.id).deleted), 'each told as deleted');

  const made = await T.web('POST', '/api/v1/web/items/contacts', { name: 'Family doctor', phones: ['0298765432'] });
  assert.equal(made.status, 200, JSON.stringify(made.json));
  const pre = await T.web('POST', '/api/v1/web/delete/preview', { colls: ['contacts'], whose: 'household' });
  assert.equal(pre.status, 200);
  assert.ok(pre.json.total >= 1);
  const one = await T.web('POST', '/api/v1/web/delete', { colls: ['contacts'], ids: [made.json.id], where: 'connect' });
  assert.equal(one.status, 200, 'the household\'s own, by an admin');
});

only('totals: how many are coming, right on every page', async () => {
  const p = await joinAs(T, 'Tot', { app: 'talk' });
  const other = await joinAs(T, 'Not counted', { app: 'talk' });
  for (const n of [1, 2, 3, 4, 5]) assert.equal((await sync(p, { c: 'contacts', id: `${p.person}.t${n}`, base: 0, data: contact(`T ${n}`) })).ok, true);
  for (const n of [1, 2, 3]) assert.equal((await sync(p, { c: 'calls', id: `${p.person}.c${n}`, base: 0, data: { number: '0400000000', type: 'missed', start: 1797000000000 + n, duration: 0 } })).ok, true);
  assert.equal((await sync(other, { c: 'contacts', id: `${other.person}.x1`, base: 0, data: contact('Private to them') })).ok, true);

  const plain = (await p.call('GET', '/api/v1/sync?c=contacts,calls&since=0&limit=3')).json;
  assert.equal(plain.totals, undefined, 'only when asked');
  assert.equal(plain.total, undefined);

  let since = 0;
  let got = 0;
  let first = null;
  for (let page = 0; page < 50; page++) {
    const r = (await p.call('GET', `/api/v1/sync?c=contacts,calls&since=${since}&limit=3&totals=1`)).json;
    if (first === null) {
      first = r.total;
      assert.equal(r.totals.contacts, 5);
      assert.equal(r.totals.calls, 3);
      assert.equal(r.total, 8, 'nobody else\'s private things');
    }
    assert.equal(r.total, first - got, `page ${page}: what's still coming, this page included`);
    assert.equal(r.total, r.totals.contacts + r.totals.calls);
    got += r.changes.length;
    if (!r.more) break;
    since = r.until;
  }
  assert.equal(got, first, 'N reaches M');
  const end = (await p.call('GET', `/api/v1/sync?c=contacts,calls&since=${since}&limit=3&totals=1`)).json;
  assert.ok(end.total <= 3);
});
