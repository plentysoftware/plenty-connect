// The preview's calls (the move to Rust, step 16): the same calls, in step, to two servers started on two copies of
// one household's data (a nightly backup), every call and answer recorded as the black-box suite records them, so
// Plenty Core's tools/compare can say where the answers differ. Run by server/tests/preview.sh, inside a network of
// its own with no way out (the copies hold real Home Assistant, music and calendar settings: nothing may reach them).
//
//   node server/tests/preview.mjs <url A> <url B> <out folder> <admin name> <passphrase>
//
// It signs in as the admin on the web page, reads every page the web page shows and every kind of data's list and
// download, joins one test phone on each server, reads what that phone may see in every collection (and a note's
// history), writes a test note shared with the household and deletes it, leaves, then makes a backup. Nothing it does
// reaches past the copies.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { makeBox, phoneOf } from '../../test/blackbox/lib.mjs';

const [A, B, OUT, NAME, PASS] = process.argv.slice(2);
if (!A || !B || !OUT || !NAME || !PASS) {
  console.error('Usage: node server/tests/preview.mjs <url A> <url B> <out folder> <admin name> <passphrase>');
  process.exit(2);
}

/** One server as the calls see it: its own web sign-in, test phone and recorded calls. */
function side(base) {
  const T = {
    base,
    calls: [],
    cookie: '',
    async req(method, path, { body, headers = {}, raw } = {}) {
      const r = await fetch(base + path, { method, headers: { ...(body ? { 'Content-Type': 'application/json' } : {}), ...headers }, body: raw ?? (body ? JSON.stringify(body) : undefined) });
      const buf = Buffer.from(await r.arrayBuffer());
      let json = null;
      try {
        json = JSON.parse(buf.toString('utf8'));
      } catch {
        /* a file */
      }
      return { status: r.status, headers: r.headers, json, buf };
    },
  };
  T.web = async (method, path, body) => {
    const r = await T.req(method, path, { body, headers: { Cookie: T.cookie, Origin: base } });
    // a file (a download) is recorded by its type and size, not its bytes (they hold times)
    const answer = r.json ?? { file: r.headers.get('content-type'), size: r.buf.length };
    T.calls.push({ web: true, method, path, request: body ?? null, status: r.status, answer });
    return r;
  };
  T.phone = async (method, path, body) => {
    const r = await T.p.call(method, path, body);
    T.calls.push({ method, path, request: body ?? null, status: r.status, answer: r.json ?? (r.buf?.length ? { size: r.buf.length } : null) });
    return r;
  };
  return T;
}

const sides = [side(A), side(B)];
/** The same thing on both, one after the other; gives both answers. */
const each = async (fn) => {
  const out = [];
  for (const s of sides) out.push(await fn(s));
  return out;
};

const section = (name) => {
  for (const s of sides) s.mark = s.calls.length;
  return () => {
    for (const [i, s] of sides.entries()) {
      const dir = join(OUT, i === 0 ? 'a' : 'b');
      mkdirSync(dir, { recursive: true });
      writeFileSync(join(dir, `${name}.json`), JSON.stringify({ writer: 'preview', file: name, calls: s.calls.slice(s.mark) }, null, 1));
    }
  };
};

// ---- the web page, as the admin sees it
let done = section('web');
await each(async (s) => {
  const r = await s.req('POST', '/api/v1/web/login', { body: { name: NAME, passphrase: PASS }, headers: { Origin: s.base } });
  if (r.status !== 200) throw new Error(`${s.base}: sign-in ${r.status} ${JSON.stringify(r.json)}`);
  s.cookie = r.headers.get('set-cookie').split(';')[0];
});
for (const path of ['/api/v1/web/overview', '/api/v1/web/apps', '/api/v1/web/users', '/api/v1/web/warranty-defaults', '/api/v1/web/shares', '/api/v1/web/parcels', '/api/v1/web/sessions', '/api/v1/web/backups', '/api/v1/web/plants', '/api/v1/web/music', '/api/v1/web/ha', '/api/v1/web/links', '/api/v1/web/maps', '/api/v1/web/deleted', '/api/v1/web/restock', '/api/v1/web/calendar?from=1796083200000&to=1798675200000']) {
  await each((s) => s.web('GET', path));
}
done();

// ---- each kind of data on the web page, its history, and its download
done = section('lists');
// the collections, as the server names them (the overview has them as an object, keyed by name)
const ov = (await sides[0].req('GET', '/api/v1/web/overview', { headers: { Cookie: sides[0].cookie, Origin: A } })).json;
const named = ov?.collections;
const colls = Array.isArray(named) ? named : named && typeof named === 'object' ? Object.keys(named) : [];
for (const c of colls.length ? colls : ['contacts', 'calls', 'messages', 'calendars', 'events', 'notes', 'todo', 'places', 'tracks', 'settings', 'alarms', 'recordings', 'wallet', 'recipes', 'mealplan', 'warranties', 'photoshares', 'planthomes', 'plants', 'weather', 'mailsettings', 'budget', 'pricetracker']) {
  await each((s) => s.web('GET', `/api/v1/web/list/${c}`));
  await each((s) => s.web('GET', `/api/v1/web/download/${c}`));
}
done();

// ---- a test phone on each server: what it may see, and a note it writes and deletes
done = section('phone');
await each(async (s) => {
  const inv = await s.web('POST', '/api/v1/web/invite', {});
  const key = (await s.req('GET', '/api/v1/box')).json.key;
  s.serverKey = () => key;
  s.p = phoneOf(s);
  const b = makeBox(key);
  const body = { code: inv.json.code, name: 'Preview phone', device: { pub: s.p.pub, name: 'Preview phone', app: 'notes', version: '0.20.0' } };
  const r = await s.req('POST', '/api/v1/join', { raw: b.seal(Buffer.from(JSON.stringify(body))), headers: { 'X-Plenty-Box': b.header, 'Content-Type': 'application/octet-stream' } });
  const j = JSON.parse(b.open(r.buf).toString('utf8'));
  s.p.id = j.deviceId;
  s.p.person = j.person.id;
  s.calls.push({ method: 'POST', path: '/api/v1/join', request: { ...body, device: { ...body.device, pub: '<key>' } }, status: r.status, answer: j });
});
await each((s) => s.phone('GET', '/api/v1/hello'));
// the first household note's history, as a phone asks for it (the same id on both: the data is the same)
const firstNote = (await sides[0].p.call('GET', '/api/v1/sync?c=notes&since=0&limit=50')).json?.changes?.find((x) => !x.deleted)?.id;
if (firstNote) await each((s) => s.phone('GET', `/api/v1/history/notes/${encodeURIComponent(firstNote)}`));
for (const c of colls.length ? colls : ['notes', 'todo', 'calendars', 'events']) {
  await each(async (s) => {
    let since = 0;
    for (let page = 0; page < 200; page++) {
      const r = await s.phone('GET', `/api/v1/sync?c=${c}&since=${since}&limit=500`);
      if (r.status !== 200 || !r.json?.more) break;
      since = r.json.until;
    }
  });
}
await each((s) => s.phone('POST', '/api/v1/sync', { changes: [{ c: 'notes', id: `${s.p.id.slice(0, 12)}.preview`, share: 'household', data: { title: 'Preview note', text: 'Made by the preview, deleted straight after.' } }] }));
await each(async (s) => {
  const cur = (await s.phone('GET', `/api/v1/sync?c=notes&since=0&limit=500`)).json?.changes?.find((x) => x.id === `${s.p.id.slice(0, 12)}.preview`);
  await s.phone('POST', '/api/v1/sync', { changes: [{ c: 'notes', id: `${s.p.id.slice(0, 12)}.preview`, base: cur?.rev ?? 0, deleted: true }] });
});
await each((s) => s.phone('POST', '/api/v1/leave', {}));
done();

// ---- a backup, as the web page's button makes it
done = section('backup');
await each((s) => s.web('POST', '/api/v1/web/backups', {}));
await each((s) => s.web('GET', '/api/v1/web/backups'));
done();
console.log(`preview: ${sides[0].calls.length} calls to each server, recorded in ${OUT}`);
