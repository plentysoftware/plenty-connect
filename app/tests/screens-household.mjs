// A test household for the screens check on an emulator (rust-app.yml): sets up the test server at PLENTY_TEST_URL
// and prints a join link for its admin, with the address 127.0.0.1, which the emulator reaches through adb reverse.
import { startServer, webOf, SETUP_CODE, PASS } from '../../test/blackbox/lib.mjs';
const T = await startServer({ setup: false });
const host = T.base.replace(/^https?:\/\//, '');
const s = await T.req('POST', '/api/v1/setup', { body: { setupCode: SETUP_CODE, houseName: 'The Testers', yourName: 'Alex', passphrase: PASS, apps: ['notes', 'calendar', 'todo'] }, headers: { Host: host } });
if (s.status !== 200) throw new Error(`setup: ${JSON.stringify(s.json)}`);
T.cookie = s.headers.get('set-cookie').split(';')[0];
const web = webOf(T);
// 127.0.0.1 through adb reverse (screens-join.sh), as the phone checks do: 10.0.2.2 wasn't reachable yet while the
// emulator's network was still coming up after boot (App run 50737004221)
await web('PUT', '/api/v1/web/addresses', { home: `127.0.0.1:${new URL(T.base).port}` });
const inv = await web('POST', '/api/v1/web/invite', { person: s.json.person.id });
if (inv.status !== 200) throw new Error(`invite: ${JSON.stringify(inv.json)}`);
console.log(inv.json.link);
