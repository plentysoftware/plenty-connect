// 0.9.4: a calendar link's address only reaches admins.

import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
// Black-box: the server is reached only over HTTP (test/blackbox).
import { startServer, signingString, recordAs } from './blackbox/lib.mjs';

import { join } from 'node:path';
import { generateKeyPairSync, sign, randomBytes, createHash, pbkdf2Sync, createCipheriv, createHmac } from 'node:crypto';

let T, base, cookie;
let clock = Date.now();
const env = { PLENTY_SETUP_CODE: 'ABCD-EFGH-IJKL', PLENTY_REQUIRE_ENCRYPTION: '0', PLENTY_TRUST_PROXY: '1', PLENTY_STORAGE_PER_PERSON_GB: String(4096 / 1024 ** 3) };
const haCalls = [];
const fakeFetch = async (url, opts = {}) => {
  if (String(url).startsWith('https://example.com/cal.ics')) {
    return new Response('BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:term1\r\nDTSTART;VALUE=DATE:20270128\r\nSUMMARY:Term 1\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n', { status: 200, headers: { 'Content-Type': 'text/calendar' } });
  }
  haCalls.push({ url: String(url), auth: opts.headers?.Authorization });
  return new Response(JSON.stringify([{ entity_id: 'todo.shopping', attributes: { friendly_name: 'Shopping' } }]), { status: 200 });
};

const req = async (method, path, { body, headers = {}, raw } = {}) => {
  const r = await fetch(base + path, { method, headers: { ...(body ? { 'Content-Type': 'application/json' } : {}), ...headers }, body: raw ?? (body ? JSON.stringify(body) : undefined) });
  const buf = Buffer.from(await r.arrayBuffer());
  let json = null;
  try {
    json = JSON.parse(buf.toString('utf8'));
  } catch {
    /* not JSON */
  }
  return { status: r.status, headers: r.headers, json, buf };
};
const web = (method, path, body) => req(method, path, { body, headers: { Cookie: cookie, Origin: base } });

function phone() {
  const { privateKey, publicKey } = generateKeyPairSync('ec', { namedCurve: 'prime256v1' });
  const p = { pub: publicKey.export({ type: 'spki', format: 'der' }).toString('base64url') };
  p.call = (method, path, body, rawBytes, extra = {}, hashHeader) => {
    const bytes = rawBytes ?? (body ? Buffer.from(JSON.stringify(body)) : Buffer.alloc(0));
    const t = String(clock);
    const n = randomBytes(18).toString('base64url');
    const s = sign('sha256', Buffer.from(signingString(method, path, t, n, bytes, hashHeader)), privateKey).toString('base64url');
    return req(method, path, { raw: bytes.length ? bytes : undefined, headers: { Authorization: `PlentyConnect1 d=${p.id}, t=${t}, n=${n}, s=${s}`, 'Content-Type': 'application/json', ...extra } });
  };
  return p;
}
async function member(name) {
  const inv = await web('POST', '/api/v1/web/invite', {});
  const p = phone();
  const r = await req('POST', '/api/v1/join', { body: { code: inv.json.code, name, device: { pub: p.pub, name: `${name}'s phone`, app: 'notes' } } });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  p.id = r.json.deviceId;
  p.person = r.json.person.id;
  return p;
}
const sync = async (p, change) => (await p.call('POST', '/api/v1/sync', { changes: [change] })).json.results[0];

before(async () => {
  T = await startServer({ env: env, setup: false, fetchFn: fakeFetch });
  base = T.base;
  await T.setNow(clock);
  const r = await req('POST', '/api/v1/setup', { body: { setupCode: env.PLENTY_SETUP_CODE, houseName: 'Home', yourName: 'Admin', passphrase: 'bin night kettle reef' } });
  cookie = r.headers.get('set-cookie').split(';')[0];
  await web('PUT', '/api/v1/web/addresses', { home: 'http://192.168.1.5:8787' });
});
after(async () => {
  await T.close();
});

test("a calendar link's address (it can hold a private token) only goes to admins' phones", async () => {
  const sam = await member('Sam');
  // the admin's own phone
  const inv = await web('POST', '/api/v1/web/invite', { person: (await web('GET', '/api/v1/web/users')).json.users.find((p) => p.admin).id });
  const mine = phone();
  const j = await req('POST', '/api/v1/join', { body: { code: inv.json.code, device: { pub: mine.pub, name: 'Admin phone', app: 'calendar' } } });
  assert.equal(j.status, 200, JSON.stringify(j.json));
  mine.id = j.json.deviceId;
  // added on the web page, as an admin does (the pretend web serves the calendar)
  const added = await web('POST', '/api/v1/web/links', { name: 'School terms', url: 'https://example.com/cal.ics?token=secret', color: '#F2B53A', refresh: 'daily' });
  assert.equal(added.status, 200, JSON.stringify(added.json));
  const seen = async (p) => (await p.call('GET', '/api/v1/sync?c=calendars&since=0')).json.changes.find((c) => c.id === added.json.id);
  const forSam = await seen(sam);
  assert.equal(forSam.data.name, 'School terms');
  assert.equal(forSam.data.kind, 'link');
  assert.equal('url' in forSam.data, false);
  assert.equal((await seen(mine)).data.url, 'https://example.com/cal.ics?token=secret');
});

test("a full space never stops a phone's next backup: its own older backups make way", async () => {
  // this server gives each person 4096 bytes (see env)
  const p = await member('Kim');
  const put = (n) => p.call('PUT', '/api/v1/backups?app=notes', null, Buffer.alloc(n, 7), { 'Content-Type': 'application/octet-stream' });
  for (let i = 0; i < 3; i++) assert.equal((await put(1200)).status, 200);
  // 3600 used: a fourth 1200 only fits if the oldest goes
  assert.equal((await put(1200)).status, 200);
  const left = (await p.call('GET', '/api/v1/backups')).json.backups;
  assert.equal(left.length, 3);
  // bigger than the whole space: refused, and nothing deleted
  assert.equal((await put(5000)).status, 507);
  assert.equal((await p.call('GET', '/api/v1/backups')).json.backups.length, 3);
});

test("files of someone taken off for good go at the next tidy-up, without the 30 days' wait", async () => {
  // someone sends a file, then an admin takes them off the server for good
  const gone = await member('Lee');
  const upload = async (p, text) => (await p.call('PUT', '/api/v1/files', null, Buffer.from(`${text} ${randomBytes(8).toString('hex')}`), { 'Content-Type': 'image/jpeg' })).json.hash;
  const hash = await upload(gone, 'theirs');
  assert.equal((await web('DELETE', `/api/v1/web/people/${gone.person}`)).status, 200);
  assert.equal((await web('DELETE', `/api/v1/web/people/${gone.person}?now=1`)).status, 200);
  const stays = await member('Ash');
  const kept = await upload(stays, 'mine');
  await T.tidy();
  assert.equal(await T.dataFile(`files/${hash}`), null);
  assert.ok(await T.dataFile(`files/${kept}`), 'a member\'s new file waits for its record');
});

test("0.21.0: the web page never lists texts: not who they're with, not what they say", async () => {
  const p = await member('Robin');
  await sync(p, { c: 'messages', id: `${p.id.slice(0, 12)}.sms1`, base: 0, data: { thread: '1', addresses: ['0400 999 000'], type: 'in', body: 'secret words', date: clock, read: true, sim: '1', parts: [] } });
  const items = (await web('GET', '/api/v1/web/list/messages')).json.items;
  const it = items.find((i) => i.id.endsWith('.sms1'));
  assert.equal(it, undefined);
  assert.ok(!JSON.stringify(items).includes('0400 999 000'));
  assert.ok(!JSON.stringify(items).includes('secret words'));
});
