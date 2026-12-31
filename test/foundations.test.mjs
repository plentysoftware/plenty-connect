// 0.36.0, the foundations: server health on Home (K5), roles (F1), requests to the admins (F6, Declan's feedback 8),
// the household's region and defaults (K24, feedback 14), instant sync (K1), the email link (K23) and Who saw what
// (F3). Every admin route is admin only: a phone that isn't an admin's is refused, and the web page needs a sign-in.
// The Rust server only (the Node server stays 0.22.0, so these are skipped under `npm test`).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs, sync } from './blackbox/lib.mjs';

let T;
let on = false;
before(async () => {
  T = await startServer();
  on = ((await (await joinAs(T, 'Probe')).call('GET', '/api/v1/hello')).json.features ?? []).includes('roles');
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!on) return t.skip('this server has no roles yet (the Node server stays 0.22.0)');
  return fn(t);
});
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
/** Waits up to 5 s for check() to be true. */
async function until(check) {
  for (let i = 0; i < 50; i++) {
    if (await check()) return true;
    await wait(100);
  }
  return false;
}

only('hello says what this server can do, and each phone hears its role and the household defaults', async () => {
  const p = await joinAs(T, 'Hana');
  const hi = (await p.call('GET', '/api/v1/hello')).json;
  for (const f of ['push', 'roles', 'requests', 'household-defaults', 'who-saw']) assert.ok(hi.features.includes(f), f);
  assert.equal(hi.you.role, 'adult', 'Adult by default');
  assert.deepEqual(hi.household, { region: [], defaults: {} }, 'every default is the device default until set');
});

only('every admin route is admin only: a phone that is not an admin is refused, and the web needs a sign-in', async () => {
  const p = await joinAs(T, 'Ned');
  const routes = [
    ['GET', '/api/v1/web/health'],
    ['GET', '/api/v1/web/roles'],
    ['GET', '/api/v1/web/household'],
    ['PUT', '/api/v1/web/household', { region: ['AU'] }],
    ['GET', '/api/v1/web/push'],
    ['PUT', '/api/v1/web/push', { on: false }],
    ['GET', '/api/v1/web/requests'],
    ['GET', '/api/v1/web/mail'],
    ['PUT', '/api/v1/web/mail', { on: false }],
    ['POST', '/api/v1/web/mail/test', {}],
    ['PUT', `/api/v1/web/people/${p.person}/role`, { role: 'admin' }],
  ];
  for (const [method, path, body] of routes) {
    const r = await p.call(method, path, body);
    assert.ok([401, 403].includes(r.status), `${method} ${path} from a phone that isn't an admin's: ${r.status}`);
    const w = await T.req(method, path, { body, headers: { Origin: T.base } });
    assert.ok([401, 403].includes(w.status), `${method} ${path} without a sign-in: ${w.status}`);
  }
  // nothing changed
  assert.equal((await p.call('GET', '/api/v1/hello')).json.you.role, 'adult');
});

only('server health says the version, the disk, backups and what needs fixing, in words', async () => {
  const r = await T.web('GET', '/api/v1/web/health');
  assert.equal(r.status, 200, JSON.stringify(r.json));
  const h = r.json;
  assert.ok(['ok', 'update', 'problem'].includes(h.state));
  assert.equal(typeof h.version, 'string');
  assert.ok(h.disk.total > 0 && h.disk.free >= 0, JSON.stringify(h.disk));
  assert.equal(typeof h.people, 'number');
  assert.equal(typeof h.devices, 'number');
  assert.equal(typeof h.push.listening, 'number');
  for (const p of h.problems) {
    assert.ok(p.title && p.message && p.fix, JSON.stringify(p));
    assert.doesNotMatch(p.message, /[_{}]/, 'words, never a code');
  }
  // 0.36.4 (K5): Server health's rows on the phone: the weekly test, the away address, the disk check
  assert.equal(typeof h.testRestore.on, 'boolean', JSON.stringify(h.testRestore));
  assert.equal(typeof h.away.set, 'boolean', JSON.stringify(h.away));
  assert.ok(h.diskCheck === null || typeof h.diskCheck.ok === 'boolean', JSON.stringify(h.diskCheck));
  // the away address's certificate: null until the daily check has looked at the address set now
  assert.ok(h.awayCert === null || typeof h.awayCert.ok === 'boolean', JSON.stringify(h.awayCert));
});

only('a backup counts its things and checks the disk, for Server health', async () => {
  const p = await joinAs(T, 'Tilly');
  const s = await sync(p, { c: 'notes', id: `${p.person}.h1`, base: 0, data: { title: 'Milk' } });
  assert.equal(s.ok, true, JSON.stringify(s));
  const b = await T.web('POST', '/api/v1/web/backups', {});
  assert.equal(b.status, 200, JSON.stringify(b.json));
  const h = (await T.web('GET', '/api/v1/web/health')).json;
  assert.equal(h.lastBackup.date, b.json.date);
  assert.ok(Number.isInteger(h.lastBackup.things) && h.lastBackup.things >= 1, JSON.stringify(h.lastBackup));
  assert.equal(h.diskCheck.ok, true, JSON.stringify(h.diskCheck));
  assert.ok(h.diskCheck.at > 0);
});

only('roles: Adult by default; Admin makes an admin, another role takes it away, never from the last admin', async () => {
  const p = await joinAs(T, 'Mia');
  let r = await T.web('PUT', `/api/v1/web/people/${p.person}/role`, { role: 'child' });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal((await p.call('GET', '/api/v1/hello')).json.you.role, 'child');
  r = await T.web('GET', '/api/v1/web/roles');
  assert.equal(r.json.people[p.person], 'child');
  assert.equal(r.json.people[T.adminId], 'admin');
  assert.deepEqual(r.json.roles.map((x) => x.id), ['admin', 'adult', 'teen', 'child', 'carer']);
  // a role that isn't one is refused in words
  r = await T.web('PUT', `/api/v1/web/people/${p.person}/role`, { role: 'boss' });
  assert.equal(r.status, 400);
  assert.match(r.json.message, /Choose Admin/);
  // Admin makes them an admin; Teen takes it away again
  r = await T.web('PUT', `/api/v1/web/people/${p.person}/role`, { role: 'admin' });
  assert.equal(r.status, 200);
  assert.ok((await p.call('GET', '/api/v1/web/health')).status === 200, "an admin's phone may see server health");
  r = await T.web('PUT', `/api/v1/web/people/${p.person}/role`, { role: 'teen' });
  assert.equal(r.status, 200);
  assert.equal((await p.call('GET', '/api/v1/web/health')).status, 403);
  // the last admin stays one
  r = await T.web('PUT', `/api/v1/web/people/${T.adminId}/role`, { role: 'adult' });
  assert.equal(r.status, 409);
  assert.equal(r.json.error, 'last-admin');
});

only("requests: a child's request goes to the admins only; an adult needs no OK; Allow answers it", async () => {
  const kid = await joinAs(T, 'Leo', { app: 'talk' });
  const adult = await joinAs(T, 'Ava', { app: 'talk' });
  await T.web('PUT', `/api/v1/web/people/${kid.person}/role`, { role: 'child' });
  let r = await adult.call('POST', '/api/v1/requests', { app: 'talk', what: 'Add Coach Dan to my contacts' });
  assert.equal(r.status, 200);
  assert.equal(r.json.needed, false, 'an adult needs no OK');
  r = await kid.call('POST', '/api/v1/requests', { app: 'talk', kind: 'contact', what: 'Add Coach Dan to my contacts' });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.status, 'waiting');
  const id = r.json.id;
  // only admins see it: never another phone, not even through its own list
  assert.equal((await adult.call('GET', '/api/v1/web/requests')).status, 403);
  assert.deepEqual((await adult.call('GET', '/api/v1/requests')).json.requests, []);
  r = await T.web('GET', '/api/v1/web/requests');
  assert.equal(r.json.waiting, 1);
  assert.equal(r.json.requests[0].id, id);
  assert.equal(r.json.requests[0].name, 'Leo');
  // empty or huge requests are refused in words
  assert.equal((await kid.call('POST', '/api/v1/requests', { what: '' })).status, 400);
  assert.equal((await kid.call('POST', '/api/v1/requests', { what: 'x'.repeat(201) })).status, 400);
  // Allow, once
  r = await T.web('POST', `/api/v1/web/requests/${id}/allow`, {});
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.request.status, 'allowed');
  assert.equal((await T.web('POST', `/api/v1/web/requests/${id}/refuse`, {})).status, 409);
  const mine = (await kid.call('GET', '/api/v1/requests')).json.requests;
  assert.equal(mine[0].status, 'allowed');
});

only("the household's region and defaults: checked, kept, and handed to phones that join afterwards", async () => {
  let r = await T.web('GET', '/api/v1/web/household');
  assert.equal(r.status, 200);
  assert.equal(r.json.defaults.timeFormat, 'device');
  assert.ok(r.json.countries.some((c) => c.code === 'AU' && c.name === 'Australia'));
  assert.equal((await T.web('PUT', '/api/v1/web/household', { region: ['ZZ'] })).status, 400);
  assert.equal((await T.web('PUT', '/api/v1/web/household', { defaults: { units: 'cubits' } })).status, 400);
  assert.equal((await T.web('PUT', '/api/v1/web/household', { defaults: { colour: 'red' } })).status, 400);
  r = await T.web('PUT', '/api/v1/web/household', { region: ['au-qld', 'NZ'], defaults: { timeFormat: '24', currency: 'AUD', firstDay: 'monday' }, setUp: true });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.deepEqual(r.json.region, ['AU-QLD', 'NZ']);
  assert.equal(r.json.defaults.units, 'device', 'a default not sent stays as it was');
  assert.equal(r.json.setUp.done, true);
  const p = await joinAs(T, 'Zoe');
  const hi = (await p.call('GET', '/api/v1/hello')).json;
  assert.deepEqual(hi.household, { region: ['AU-QLD', 'NZ'], defaults: { timeFormat: '24', currency: 'AUD', firstDay: 'monday' } });
  // back to the device default
  r = await T.web('PUT', '/api/v1/web/household', { defaults: { timeFormat: 'device', currency: 'device', firstDay: 'device' } });
  assert.deepEqual((await p.call('GET', '/api/v1/hello')).json.household.defaults, {});
});

only('instant sync: a change pings every other listening phone with nothing in it; never the phone that sent it', async () => {
  const seen = await T.fakeWeb(() => new Response('', { status: 201 }));
  const a = await joinAs(T, 'Ivy');
  const b = await joinAs(T, 'Ivy', { person: a.person });
  assert.equal((await a.call('PUT', '/api/v1/push', { endpoint: 'https://push.example.org/upAAA' })).status, 200);
  assert.equal((await b.call('PUT', '/api/v1/push', { endpoint: 'http://192.168.1.30:8080/upBBB' })).status, 200);
  // not a push address: refused in words
  for (const endpoint of ['http://push.example.org/up', 'ftp://192.168.1.30/up', 'nonsense']) {
    assert.equal((await a.call('PUT', '/api/v1/push', { endpoint })).status, 400, endpoint);
  }
  let h = (await T.web('GET', '/api/v1/web/push')).json;
  assert.equal(h.on, true, 'on by default');
  assert.ok(h.listening >= 2);
  await sync(a, { c: 'notes', id: `${a.id.slice(0, 12)}.n1`, share: 'private', data: { title: 'Shopping' } });
  assert.ok(await until(() => seen.some((x) => x.url === 'http://192.168.1.30:8080/upBBB')), 'the other phone heard');
  const ping = seen.find((x) => x.url === 'http://192.168.1.30:8080/upBBB');
  assert.equal(ping.method, 'POST');
  assert.equal(ping.body.toString(), 'sync', 'nothing about what changed');
  assert.ok(!seen.some((x) => x.url === 'https://push.example.org/upAAA'), 'never the phone that sent it');
  // an admin turns it off: no more pings; a phone stops listening
  h = (await T.web('PUT', '/api/v1/web/push', { on: false })).json;
  assert.equal(h.on, false);
  const before = seen.length;
  await sync(b, { c: 'notes', id: `${b.id.slice(0, 12)}.n2`, share: 'private', data: { title: 'Jobs' } });
  await wait(500);
  assert.equal(seen.length, before);
  await T.web('PUT', '/api/v1/web/push', { on: true });
  assert.equal((await a.call('DELETE', '/api/v1/push')).status, 200);
  h = (await T.web('GET', '/api/v1/web/push')).json;
  assert.ok(h.quiet.some((d) => d.id === a.id));
});

only('email: off by default; the link is checked, its password never sent back; a test email says what went wrong', async () => {
  let r = await T.web('GET', '/api/v1/web/mail');
  assert.equal(r.status, 200);
  assert.equal(r.json.on, false);
  assert.equal((await T.web('POST', '/api/v1/web/mail/test', {})).status, 409, 'nothing to test while it is off');
  r = await T.web('PUT', '/api/v1/web/mail', { on: true, host: 'smtp.example.org', port: 587, security: 'none', from: 'connect@example.org', to: ['alex@example.org'] });
  assert.equal(r.status, 400, 'no encryption away from home');
  r = await T.web('PUT', '/api/v1/web/mail', { on: true, host: 'smtp.example.org', port: 587, security: 'starttls', user: 'connect', password: 'secret words', from: 'connect@example.org', to: ['not an address'] });
  assert.equal(r.status, 400);
  r = await T.web('PUT', '/api/v1/web/mail', { on: true, host: '127.0.0.1', port: 1, security: 'none', user: 'connect', password: 'secret words', from: 'connect@example.org', to: ['alex@example.org'] });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.hasPassword, true);
  assert.ok(!JSON.stringify(r.json).includes('secret words'), 'the password is never sent back');
  assert.ok(!JSON.stringify((await T.web('GET', '/api/v1/web/mail')).json).includes('secret words'));
  // nothing listens on port 1: the test says so in words
  r = await T.web('POST', '/api/v1/web/mail/test', {});
  assert.equal(r.status, 502);
  assert.match(JSON.stringify(r.json), /Couldn't reach/);
  await T.web('PUT', '/api/v1/web/mail', { on: false });
});

only('Who saw what: a person sees when an admin downloaded their things, never their own downloads', async () => {
  const p = await joinAs(T, 'Rae');
  await sync(p, { c: 'notes', id: `${p.id.slice(0, 12)}.n1`, share: 'private', data: { title: 'Diary' } });
  let r = await p.call('GET', '/api/v1/mine/seen');
  assert.equal(r.status, 200);
  assert.deepEqual(r.json.seen, []);
  assert.equal((await T.web('GET', `/api/v1/web/download/notes?person=${p.person}`)).status, 200);
  r = await p.call('GET', '/api/v1/mine/seen');
  assert.equal(r.json.seen.length, 1);
  assert.equal(r.json.seen[0].kind, 'notes');
  assert.equal(r.json.seen[0].by, T.adminId);
  assert.equal(r.json.seen[0].byName, 'Alice');
  assert.ok(!JSON.stringify(r.json).includes('Diary'), 'never what was in it');
  // someone else's page: not Rae's
  const q = await joinAs(T, 'Sol');
  assert.deepEqual((await q.call('GET', '/api/v1/mine/seen')).json.seen, []);
});

only("the household's scam list: shared with the household under Talk's switch, never on the web page", async () => {
  const a = await joinAs(T, 'Wes', { app: 'talk' });
  const b = await joinAs(T, 'Uma', { app: 'talk' });
  const hi = (await a.call('GET', '/api/v1/hello?app=talk')).json;
  assert.ok(hi.collections.includes('scam-list'));
  assert.ok(hi.features.includes('scam-list'));
  const id = `${a.id.slice(0, 12)}.s412345678`;
  const r = await sync(a, { c: 'scam-list', id, share: 'household', data: { number: '412345678', at: 1 } });
  assert.equal(r.ok, true, JSON.stringify(r));
  const got = await b.call('GET', '/api/v1/sync?c=scam-list&since=0&limit=500');
  assert.equal(got.status, 200);
  assert.ok(JSON.stringify(got.json).includes('412345678'), 'the rest of the household gets it');
  const page = await T.web('GET', '/api/v1/web/overview');
  assert.ok(!JSON.stringify(page.json).includes('412345678'), 'never shown on the web page');
});

only("download permissions: only admins download anyone else's; your own download tells nobody", async () => {
  const kai = await joinAs(T, 'Kai');
  const lou = await joinAs(T, 'Lou');
  await sync(lou, { c: 'notes', id: `${lou.id.slice(0, 12)}.n1`, share: 'private', data: { kind: 'note', title: 'Lou private plans', text: 'quokkapie' } });
  await sync(kai, { c: 'notes', id: `${kai.id.slice(0, 12)}.n1`, share: 'private', data: { kind: 'note', title: 'Kai shed list', text: 'wombathinges' } });
  // a phone that isn't an admin's can't use the admins' downloads, for anyone
  for (const path of [`/api/v1/web/download/notes?person=${lou.person}`, '/api/v1/web/download/all', '/api/v1/web/download/notes']) {
    assert.equal((await kai.call('GET', path)).status, 403, path);
  }
  assert.equal((await kai.call('POST', '/api/v1/web/download/notes', { person: lou.person, password: 'kettle reef 42' })).status, 403);
  // its own download has only its own things, and nobody hears of it
  const dl = await kai.call('GET', '/api/v1/mine/download/notes?person=' + lou.person);
  assert.equal(dl.status, 200);
  const text = dl.buf.toString('utf8');
  assert.ok(text.includes('wombathinges'), `their own things: ${text.slice(0, 300)}`);
  assert.ok(!text.includes('quokkapie') && !text.includes('Lou private plans'), 'never anyone else\'s');
  assert.deepEqual((await kai.call('GET', '/api/v1/mine/seen')).json.seen, [], 'their own download tells nobody');
  assert.deepEqual((await lou.call('GET', '/api/v1/mine/seen')).json.seen, []);
});
