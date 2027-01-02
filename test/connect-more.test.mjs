// 0.36.2, bundle 6 (the rest of Connect), round 5: backups that prove themselves (K4: a weekly test restore, on),
// the off-site copy (K3: none until one is chosen), away from home made easy (K6), the new family member pack (X18)
// and the switching guide (X14). Made-up people only.
// The Rust server only (the Node server stays 0.22.0, so these are skipped under `npm test`).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { startServer, joinAs, phoneOf, sync, recordAs } from './blackbox/lib.mjs';

let T;
let has = [];
let alice;
before(async () => {
  T = await startServer();
  alice = await joinAs(T, 'x', { person: T.adminId, app: 'calendar' });
  has = (await alice.call('GET', '/api/v1/hello')).json.features ?? [];
});
after(async () => {
  if (T) await T.close();
});
const only = (feature, name, fn) => test(name, async (t) => {
  if (!has.includes(feature)) return t.skip(`this server has no ${feature} yet (older than 0.36.2)`);
  return fn(t);
});
const ok = (r) => {
  assert.equal(r.status, 200, JSON.stringify(r.json));
  return r.json;
};

/** A phone joins with [code] (an invite link's), as someone new called [name]. */
async function joinWith(code, name) {
  const p = phoneOf(T, () => T.now());
  const r = await T.boxed('POST', '/api/v1/join', { code, name, device: { pub: p.pub, name: `${name}'s phone`, app: 'calendar', version: '0.20.0' } });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  p.id = r.json.deviceId;
  p.person = r.json.person.id;
  return p;
}

// ---------------------------------------------------------------- K4, backups that prove themselves

only('test-restore', 'a test restore opens the newest backup closed off, counts every kind and changes nothing', async () => {
  const st = ok(await T.web('GET', '/api/v1/web/test-restore'));
  assert.equal(st.on, true, 'on by default');
  assert.equal(st.every, 'week');
  if (ok(await T.web('GET', '/api/v1/web/backups')).server.length === 0) {
    assert.equal((await T.web('POST', '/api/v1/web/test-restore/now')).status, 409, 'nothing to test before a backup');
  }
  await sync(alice, [
    { c: 'calendars', id: 'tr-home', data: { name: 'Home (made up)' } },
    { c: 'calendars', id: 'tr-sport', data: { name: 'Sport (made up)' } },
  ]);
  const date = ok(await T.web('POST', '/api/v1/web/backups', {})).date;
  const rev = (await T.query('SELECT MAX(rev) AS r FROM records'))[0].r;
  const r = ok(await T.web('POST', '/api/v1/web/test-restore/now'));
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.equal(r.from, date);
  const cals = r.kinds.find((k) => k.c === 'calendars');
  assert.ok(cals.count >= 2, 'every kind with its count');
  assert.equal(cals.name, 'Calendars');
  assert.ok(cals.opened >= 2, 'and opened with the data key');
  assert.equal((await T.query('SELECT MAX(rev) AS r FROM records'))[0].r, rev, 'nothing on the server changes');
  assert.deepEqual(ok(await T.web('GET', '/api/v1/web/test-restore')).last, r, '"Last test restore" is kept');
  // a backup that isn't whole says so plainly
  await T.putDataFile(`backups/${date}/plenty.db`, Buffer.from('not a database at all '.repeat(40)));
  const bad = ok(await T.web('POST', '/api/v1/web/test-restore/now'));
  assert.equal(bad.ok, false);
  assert.match(bad.problem, /^The backup's database/);
  assert.equal((await T.query("SELECT COUNT(*) AS n FROM log WHERE kind = 'test-restore-failed'"))[0].n, 1);
  // put a whole one back for the tests after
  await T.advance(86_400_000);
  await T.signIn();
  ok(await T.web('POST', '/api/v1/web/backups', {}));
  // it can be turned off, and only with true or false
  assert.equal((await T.web('PUT', '/api/v1/web/test-restore', { on: 'no' })).status, 400);
  assert.equal(ok(await T.web('PUT', '/api/v1/web/test-restore', { on: false })).on, false);
  assert.equal(ok(await T.web('PUT', '/api/v1/web/test-restore', { on: true })).on, true);
  const sam = await joinAs(T, 'Sam Notadmin');
  assert.ok((await sam.call('GET', '/api/v1/web/test-restore')).status >= 400, 'admins only');
});

// ---------------------------------------------------------------- K3, the off-site copy

only('offsite', 'the off-site copy is none until chosen; the drive needs its folder, and None stops the copies', async () => {
  const st = ok(await T.web('GET', '/api/v1/web/offsite'));
  assert.equal(st.kind, 'none', 'none by default');
  assert.deepEqual(st.kinds, ['none', 'usb']);
  assert.equal(st.drive, null);
  assert.equal((await T.web('PUT', '/api/v1/web/offsite', { kind: 'cloud' })).status, 400);
  const nodrive = await T.web('PUT', '/api/v1/web/offsite', { kind: 'usb' });
  assert.equal(nodrive.status, 409, 'no drive folder yet');
  assert.match(nodrive.json.message, /PLENTY_BACKUP_COPY_DIR/);
  const dir = mkdtempSync(join(tmpdir(), 'pc-offsite-'));
  try {
    assert.deepEqual(await T.restartWith({ PLENTY_BACKUP_COPY_DIR: dir }), { ok: true });
    await T.signIn();
    const was = ok(await T.web('GET', '/api/v1/web/offsite'));
    assert.equal(was.kind, 'usb', 'a server that had the folder set keeps copying there');
    assert.equal(was.drive, dir);
    assert.equal(ok(await T.web('PUT', '/api/v1/web/offsite', { kind: 'none' })).kind, 'none');
    await T.advance(86_400_000);
    await T.signIn();
    const d1 = ok(await T.web('POST', '/api/v1/web/backups', {})).date;
    assert.equal(existsSync(join(dir, d1)), false, 'None: nothing leaves');
    assert.equal(ok(await T.web('PUT', '/api/v1/web/offsite', { kind: 'usb' })).kind, 'usb');
    await T.advance(86_400_000);
    await T.signIn();
    const d2 = ok(await T.web('POST', '/api/v1/web/backups', {})).date;
    assert.ok(existsSync(join(dir, d2, 'plenty.db')), 'the drive: copied there');
    assert.equal(ok(await T.web('GET', '/api/v1/web/offsite')).last.ok, true);
  } finally {
    await T.restartWith({});
    await T.signIn();
    rmSync(dir, { recursive: true, force: true });
  }
});

// ---------------------------------------------------------------- K6, away from home

only('away-guide', 'away from home: three ways with their steps, the ones the server can see tick themselves, and the phone test says how it came', async () => {
  const g = ok(await T.web('GET', '/api/v1/web/away'));
  assert.equal(g.method, null, 'none picked yet');
  assert.deepEqual(g.methods.map((m) => m.id), ['tailscale', 'cloudflare', 'router']);
  assert.ok(g.methods.every((m) => m.steps.length >= 3 && m.name && m.what));
  assert.equal((await T.web('PUT', '/api/v1/web/away', { step: 'server', done: true })).status, 400, 'a way first');
  assert.equal((await T.web('PUT', '/api/v1/web/away', { method: 'carrier-pigeon' })).status, 400);
  ok(await T.web('PUT', '/api/v1/web/away', { method: 'tailscale' }));
  const t1 = ok(await T.web('PUT', '/api/v1/web/away', { step: 'server', done: true }));
  assert.equal(t1.method, 'tailscale');
  const ts = t1.methods.find((m) => m.id === 'tailscale');
  assert.equal(ts.steps.find((s) => s.id === 'server').done, true);
  const phones = ts.steps.find((s) => s.id === 'phones');
  assert.equal(phones.byItself, true, 'the phones step ticks itself');
  assert.match(phones.line, /^0 of \d+ phones$/);
  assert.equal(ts.steps.find((s) => s.id === 'address').byItself, true);
  assert.equal((await T.web('PUT', '/api/v1/web/away', { step: 'nope', done: true })).status, 400);
  const un = ok(await T.web('PUT', '/api/v1/web/away', { step: 'server', done: false }));
  assert.equal(un.methods.find((m) => m.id === 'tailscale').steps.find((s) => s.id === 'server').done, false, 'and unticks');
  // Test from outside, from a phone
  const plain = ok(await alice.call('GET', '/api/v1/away/check'));
  assert.equal(plain.ok, true);
  assert.ok(['home', 'away'].includes(plain.via), plain.via);
  const cf = ok(await alice.call('GET', '/api/v1/away/check', null, { headers: { 'cf-connecting-ip': '203.0.113.9' } }));
  assert.equal(cf.via, 'cloudflare', 'through a Cloudflare Tunnel');
  assert.ok([400, 401].includes((await T.req('GET', '/api/v1/away/check')).status), 'only a joined phone, over the encrypted link');
});

// ---------------------------------------------------------------- X18, the new family member pack

only('member-pack', 'the new member pack makes the person, shares what was ticked, and one QR code joins their phone with its pack', async () => {
  const cal = await sync(alice, { c: 'calendars', id: 'mp-family', share: 'private', data: { name: 'Family calendar (made up)' } });
  await sync(alice, { c: 'todo', id: 'mp-shop', share: 'household', data: { title: 'Shopping (made up)', kind: 'list' } });
  const ben = await joinAs(T, 'Ben Other', { app: 'calendar' });
  await sync(ben, { c: 'calendars', id: 'mp-bens', share: 'private', data: { name: 'Ben\'s (made up)' } });
  const offer = ok(await T.web('GET', '/api/v1/web/member-pack'));
  assert.deepEqual(offer.roles.map((r) => r.key), ['admin', 'adult', 'teen', 'child', 'carer']);
  assert.ok(offer.roles.every((r) => r.line), 'each role in plain words');
  assert.equal(offer.hours, 48);
  const apps = offer.apps.slice(0, 2).map((a) => a.key);
  const base = { name: 'Mia Pack', role: 'teen', simple: true, apps };
  assert.equal((await T.web('POST', '/api/v1/web/member-pack', { ...base, role: 'guest' })).status, 400, 'a guest comes with Add a guest');
  assert.equal((await T.web('POST', '/api/v1/web/member-pack', { ...base, simple: 'yes' })).status, 400);
  assert.equal((await T.web('POST', '/api/v1/web/member-pack', { ...base, apps: ['no-such-app'] })).status, 400);
  assert.equal((await T.web('POST', '/api/v1/web/member-pack', { ...base, share: [{ c: 'calendars', id: 'mp-family', right: 'all' }] })).status, 400);
  assert.equal((await T.web('POST', '/api/v1/web/member-pack', { ...base, share: [{ c: 'calendars', id: 'mp-bens', right: 'view' }] })).status, 403, 'only the admin\'s own');
  const made = ok(await T.web('POST', '/api/v1/web/member-pack', {
    ...base,
    share: [{ c: 'calendars', id: 'mp-family', right: 'edit' }, { c: 'todo', id: 'mp-shop', right: 'edit' }],
  }));
  assert.equal(made.person.name, 'Mia Pack', 'nothing was made by the refused ones, so the name was free');
  assert.equal(made.role, 'teen');
  assert.deepEqual(made.shared, [{ c: 'calendars', id: 'mp-family', right: 'edit' }]);
  assert.deepEqual(made.already, [{ c: 'todo', id: 'mp-shop' }], 'the household sees it already');
  assert.ok(made.code && made.url.includes(made.code), 'the QR code\'s link');
  assert.equal(made.link.person, made.person.id);
  assert.equal(made.link.expires - made.link.made, 48 * 3_600_000, 'works once, ends in 48 hours');
  assert.equal((await T.web('POST', '/api/v1/web/member-pack', base)).status, 409, 'the name is taken now');
  const mia = await joinWith(made.code, 'Mia Pack');
  assert.equal(mia.person, made.person.id, 'the phone joins as her');
  const hello = ok(await mia.call('GET', '/api/v1/hello'));
  // 0.36.4 (A15): who made it and the names of what it gave her, for the welcome on her phone
  assert.deepEqual(hello.you.pack, { simple: true, apps, byName: 'Alice', shared: ['Family calendar (made up)', 'Shopping (made up)'] });
  assert.equal(hello.you.role, 'teen');
  const seen = await recordAs(mia, 'calendars', 'mp-family');
  assert.equal(seen?.data?.name, 'Family calendar (made up)', 'she sees the shared calendar');
  assert.ok(seen.rev > cal.rev);
  assert.match(seen.share, new RegExp(`${made.person.id}=edit`));
  assert.equal(Boolean((await recordAs(mia, 'calendars', 'mp-bens'))?.data), false, 'and nothing else');
  assert.equal((await joinWith(made.code, 'Again').catch(() => null)), null, 'the code works once');
  assert.equal(ok(await alice.call('GET', '/api/v1/hello')).you.pack, null, 'someone added another way has no pack');
});

only('member-pack-person', 'a welcome pack for someone already on the server keeps their name and role, and its QR code joins another phone as them', async () => {
  const theo = await joinAs(T, 'Theo Later', { app: 'calendar' });
  // 0.36.7 (A14): the overview says when the household was set up, for Settings › Set-up, rerun
  assert.equal(typeof ok(await T.web('GET', '/api/v1/web/overview')).made, 'number');
  assert.equal((await T.web('PUT', `/api/v1/web/people/${theo.person}/role`, { role: 'carer' })).status, 200);
  await sync(alice, { c: 'calendars', id: 'mp-later', share: 'private', data: { name: 'Later calendar (made up)' } });
  const apps = ok(await T.web('GET', '/api/v1/web/member-pack')).apps.slice(0, 1).map((a) => a.key);
  assert.equal((await T.web('POST', '/api/v1/web/member-pack', { person: 'per_nobody12', apps })).status, 400, 'someone not on the server');
  const gone = await joinAs(T, 'Gone Later', { app: 'calendar' });
  assert.equal((await T.web('DELETE', `/api/v1/web/people/${gone.person}`)).status, 200);
  assert.equal((await T.web('POST', '/api/v1/web/member-pack', { person: gone.person, apps })).status, 400, 'someone removed');
  const made = ok(await T.web('POST', '/api/v1/web/member-pack', {
    person: theo.person, name: 'Not Theo', role: 'child', simple: true, apps,
    share: [{ c: 'calendars', id: 'mp-later', right: 'view' }],
  }));
  assert.equal(made.person.id, theo.person, 'no one new is made');
  assert.equal(made.person.name, 'Theo Later', 'their name stays');
  assert.equal(made.role, 'carer', 'their role stays');
  assert.deepEqual(made.shared, [{ c: 'calendars', id: 'mp-later', right: 'view' }]);
  assert.equal(made.link.person, theo.person);
  const second = await joinWith(made.code, 'Theo Later');
  assert.equal(second.person, theo.person, 'the second phone joins as him');
  const hello = ok(await second.call('GET', '/api/v1/hello'));
  assert.deepEqual(hello.you.pack, { simple: true, apps, byName: 'Alice', shared: ['Later calendar (made up)'] });
  assert.equal(hello.you.role, 'carer');
  assert.equal((await recordAs(second, 'calendars', 'mp-later'))?.data?.name, 'Later calendar (made up)');
});

// ---------------------------------------------------------------- X14, the switching guide

only('switching-guide', 'the switching guide ticks each step once something of that kind came in', async () => {
  const p = await joinAs(T, 'Sam Switch', { app: 'contacts' });
  const g = ok(await p.call('GET', '/api/v1/switching'));
  assert.deepEqual(g.steps.map((s) => s.id), ['contacts', 'calendar', 'texts', 'photos', 'notes']);
  assert.equal(g.steps.find((s) => s.id === 'contacts').done, false);
  assert.equal(g.steps.find((s) => s.id === 'photos').done, null, 'photos are ticked on the phone');
  await sync(p, { c: 'contacts', id: 'sw-gran', data: { name: 'Gran (made up)' } });
  const g2 = ok(await p.call('GET', '/api/v1/switching'));
  const c = g2.steps.find((s) => s.id === 'contacts');
  assert.equal(c.done, true);
  assert.equal(c.count, 1, 'only their own');
  assert.equal(g2.steps.find((s) => s.id === 'calendar').done, false);
});
