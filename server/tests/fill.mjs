// Fills a black-box test server (PLENTY_TEST_URL) with a bit of everything, all made up, for comparing the Node and
// Rust data summaries on its data folder (server/docs/DATA.md, "Checking a copy").
import { createHash, generateKeyPairSync, randomBytes } from 'node:crypto';
import { startServer, joinAs, sync } from '../../test/blackbox/lib.mjs';
const T = await startServer();
const a = await joinAs(T, 'Alice', { person: T.adminId, app: 'notes' });
const b = await joinAs(T, 'Bob', { app: 'files' });
const pre = (p) => `${p.id.slice(0, 12)}.`;
await sync(a, [{ c: 'notes', id: `${pre(a)}1`, data: { title: 'One', text: 'x' } }, { c: 'todo', id: `${pre(a)}2`, share: 'household', data: { kind: 'list', name: 'Jobs' } }]);
const r = await sync(a, { c: 'notes', id: `${pre(a)}1`, base: 1, data: { title: 'One', text: 'y' } });
await sync(b, { c: 'calendars', id: `${pre(b)}c`, data: { name: 'Bob' } });
await sync(b, { c: 'notes', id: `${pre(b)}gone`, data: { title: 'Gone' } });
await sync(b, { c: 'notes', id: `${pre(b)}gone`, base: 1, deleted: true });
const f = await a.call('PUT', '/api/v1/files', null, { raw: randomBytes(3000) });
await sync(a, { c: 'recordings', id: `${pre(a)}rec`, data: { name: 'Rec', file: f.json.hash } });
await a.call('PUT', '/api/v1/backups?app=notes&name=Backup', null, { raw: Buffer.from('backup bytes') });
await b.call('POST', `/api/v1/feeds/calendars/${encodeURIComponent(`${pre(b)}c`)}`, {});
const { publicKey } = generateKeyPairSync('ec', { namedCurve: 'prime256v1' });
await b.call('PUT', '/api/v1/inbox-key', { key: publicKey.export({ type: 'spki', format: 'der' }).toString('base64url'), app: 'files' });
const body = Buffer.from('sealed body');
const sha = createHash('sha256').update(body).digest('base64url');
const pc = await a.call('POST', '/api/v1/parcels', { to: b.person, keys: { [b.id]: 'k' }, name: 'TkFNRQ', size: body.length, sha256: sha });
await a.call('PUT', `/api/v1/parcels/${pc.json.id}/body`, null, { raw: body, box: false, bodyHash: sha, headers: { 'X-Content-SHA256': sha, 'Content-Type': 'application/octet-stream' } });
await a.call('PUT', '/api/v1/music/nowplaying', { deviceId: 'install-aaaa-1111', device: 'Phone', items: [], index: 0, positionMs: 0 });
await T.web('POST', '/api/v1/web/backups', {});
console.log('filled', r.ok);
