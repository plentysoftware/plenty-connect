// All-day events: Plenty Calendar 0.10 sends days as midnight UTC (the last day included); phones before it sent
// their own midnight (first day) and noon (last day). The .ics people download reads both as the same days.
// Black-box: a phone syncs the events, then downloads its calendar file, as people do.
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync } from './blackbox/lib.mjs';

const D = (s) => Date.parse(s);
let T;
let phone;
let n = 0;
before(async () => {
  T = await startServer();
  phone = await joinAs(T, 'Alice', { person: T.adminId, app: 'calendar' });
});
after(async () => {
  await T.close();
});

/** The days a single all-day event covers in the downloaded .ics: [first day, the day after the last]. */
async function days(e) {
  const id = `ev_allday${++n}`;
  const r = await sync(phone, { c: 'events', id, data: { title: 't', allDay: true, ...e } });
  assert.equal(r.ok, true, JSON.stringify(r));
  const file = await phone.call('GET', '/api/v1/mine/download/events');
  assert.equal(file.status, 200);
  const text = file.buf.toString('utf8');
  const block = text.split('BEGIN:VEVENT').find((b) => b.includes(id));
  assert.ok(block, `event ${id} is in the file`);
  // delete it again, so each check reads one event
  await sync(phone, { c: 'events', id, deleted: true, base: r.rev });
  return block.match(/DT(?:START|END);VALUE=DATE:(\d+)/g).map((l) => l.slice(-8));
}

test('an all-day event shows on the same days whichever Calendar sent it', async () => {
  // 5 and 6 December
  assert.deepEqual(await days({ start: D('2026-12-05T00:00:00Z'), end: D('2026-12-06T00:00:00Z') }), ['20261205', '20261207']);
  // from Brisbane before 0.10: 5 Dec 00:00 local is 4 Dec 14:00 UTC (it showed a day early)
  assert.deepEqual(await days({ start: D('2026-12-04T14:00:00Z'), end: D('2026-12-06T02:00:00Z'), tz: 'Australia/Brisbane' }), ['20261205', '20261207']);
  // from Perth, and from somewhere behind UTC
  assert.deepEqual(await days({ start: D('2026-12-04T16:00:00Z'), end: D('2026-12-06T04:00:00Z'), tz: 'Australia/Perth' }), ['20261205', '20261207']);
  assert.deepEqual(await days({ start: D('2026-12-05T08:00:00Z'), end: D('2026-12-06T20:00:00Z'), tz: 'America/Los_Angeles' }), ['20261205', '20261207']);
  // one day
  assert.deepEqual(await days({ start: D('2026-12-05T00:00:00Z') }), ['20261205', '20261206']);
});

test('a day with an unknown time zone is read in UTC, and midnight UTC is left as it is', async () => {
  // 4 Dec 14:00 UTC with a zone nobody knows: the 4th; midnight UTC in Brisbane's zone: still the 5th
  assert.deepEqual((await days({ start: D('2026-12-04T14:00:00Z'), tz: 'Not/AZone' }))[0], '20261204');
  assert.deepEqual((await days({ start: D('2026-12-05T00:00:00Z'), tz: 'Australia/Brisbane' }))[0], '20261205');
});
