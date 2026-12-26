// 0.36.0 (SEC-09): a home server with its own certificate. The admin gives its SHA-256 fingerprint with the
// addresses; new join links and QR codes carry it as `t`, so phones can pin it as they pin the server's key.
// Made-up addresses only. The Rust server only (skipped on the Node server, which stays 0.22.0).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startServer, joinAs } from './blackbox/lib.mjs';

let T;
let on = false;
before(async () => {
  T = await startServer();
  on = ((await (await joinAs(T, 'Probe')).call('GET', '/api/v1/hello')).json.features ?? []).includes('home-cert');
});
after(async () => {
  if (T) await T.close();
});

const FP = Array.from({ length: 32 }, (_, i) => (i * 7 % 256).toString(16).padStart(2, '0').toUpperCase()).join(':');
const HEX = FP.replaceAll(':', '').toLowerCase();

test('the home certificate goes in join links, and comes off again', async (t) => {
  if (!on) return t.skip('this server has no home certificate pin yet');
  const put = (body) => T.web('PUT', '/api/v1/web/addresses', { home: '192.168.1.20:8787', away: 'https://connect.example.com', ...body });
  const bad = await put({ homeCert: 'not a fingerprint' });
  assert.equal(bad.status, 400);
  assert.equal(bad.json.error, 'homeCert');
  const ok = await put({ homeCert: FP });
  assert.equal(ok.status, 200, JSON.stringify(ok.json));
  assert.equal(ok.json.addresses.homeCert, HEX, 'kept as 64 lowercase letters');
  const inv = await T.web('POST', '/api/v1/web/invite', {});
  assert.ok(new URL(inv.json.link).searchParams.get('t') === HEX, inv.json.link);
  assert.equal((await put({})).json.addresses.homeCert, HEX, 'left out: kept');
  const off = await put({ homeCert: '' });
  assert.equal(off.json.addresses.homeCert, undefined, 'empty: taken off');
  const later = await T.web('POST', '/api/v1/web/invite', {});
  assert.equal(new URL(later.json.link).searchParams.get('t'), null);
});
