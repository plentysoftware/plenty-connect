// A test household for the screens check on an emulator (app.yml): sets up the test server at PLENTY_TEST_URL and
// prints a join link for its admin, with the address 127.0.0.1, which the emulator reaches through adb reverse.
// The household is seeded with made-up people and their devices (0.36.0, the seeded screen walk), so the pictures
// for the website and F-Droid look lived-in, not fresh. Names only: no phone numbers, not even made-up ones, are in
// any public picture (Declan, 26 Dec 2026).
import { startServer, webOf, phoneOf, SETUP_CODE, PASS } from '../../test/blackbox/lib.mjs';
const T = await startServer({ setup: false });
const host = T.base.replace(/^https?:\/\//, '');
const s = await T.req('POST', '/api/v1/setup', { body: { setupCode: SETUP_CODE, houseName: 'The Testers', yourName: 'Alex', passphrase: PASS, apps: ['notes', 'calendar', 'todo'] }, headers: { Host: host } });
if (s.status !== 200) throw new Error(`setup: ${JSON.stringify(s.json)}`);
T.cookie = s.headers.get('set-cookie').split(';')[0];
const web = webOf(T);
// 127.0.0.1 through adb reverse (screens-join.sh), as the phone checks do: 10.0.2.2 wasn't reachable yet while the
// emulator's network was still coming up after boot (App run 50737004221)
await web('PUT', '/api/v1/web/addresses', { home: `127.0.0.1:${new URL(T.base).port}` });

// One made-up device joins, for someone new (person null, by name) or for someone already in the household.
async function device(name, deviceName, app, person = null) {
  const inv = await web('POST', '/api/v1/web/invite', person ? { person } : {});
  if (inv.status !== 200) throw new Error(`invite for ${name}: ${JSON.stringify(inv.json)}`);
  const p = phoneOf(T);
  const r = await T.boxed('POST', '/api/v1/join', { code: inv.json.code, name, device: { pub: p.pub, name: deviceName, app, version: '0.36.0' } });
  if (r.status !== 200) throw new Error(`join for ${name}: ${JSON.stringify(r.json)}`);
  return r.json.person.id;
}
// Alex's other device, then the rest of the household: names only
await device('Alex', 'Alex’s tablet', 'calendar', s.json.person.id);
const sam = await device('Sam', 'Sam’s Pixel', 'notes');
await device('Sam', 'Sam’s tablet', 'calendar', sam);
await device('Jordan', 'Jordan’s phone', 'todo');
await device('Riley', 'Riley’s phone', 'notes');
await device('Grandma June', 'June’s phone', 'calendar');

const inv = await web('POST', '/api/v1/web/invite', { person: s.json.person.id });
if (inv.status !== 200) throw new Error(`invite: ${JSON.stringify(inv.json)}`);
console.log(inv.json.link);
