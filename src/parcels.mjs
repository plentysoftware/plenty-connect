// Sending files through Plenty Connect (Plenty Files 0.4.0): a mailbox for handing a file to someone in the
// household, not storage. The sending phone seals the file and its name end to end (a fresh key per file, wrapped for
// each of the recipient's devices with that device's inbox key), so the server never sees what's in it or what it's
// called. It keeps the sealed bytes as they come (DATA_DIR/parcels/<id>) until the recipient picks them up, turns them
// down, the sender cancels, or 7 days pass. Parcels skip Recently deleted: nobody but the recipient could open them.
//
//   PUT  /api/v1/inbox-key          { key, app }   a device's inbox public key (P-256 SPKI, base64url)
//   GET  /api/v1/people                            who can be sent to, and their devices' inbox keys
//   POST /api/v1/parcels            { to, keys, name, size, sha256, sameBodyAs? } -> { id, expires, uploaded? }
//                                   (0.20.3: sameBodyAs is one of your own waiting parcels with the same sealed bytes:
//                                   the body is kept once for all of them, so it's sent once, not for each person)
//   PUT  /api/v1/parcels/<id>/body  the sealed bytes, streamed (signed by their sha256, X-Content-SHA256)
//   GET  /api/v1/parcels            what's waiting for this device
//   GET  /api/v1/parcels/limits     { maxBytes, perPersonBytes }: so an app can say no before it seals a big send (0.20.3)
//   GET  /api/v1/parcels/<id>/body  the sealed bytes, streamed down
//   DELETE /api/v1/parcels/<id>     picked up, turned down, or cancelled
//
// Limits (an admin sets them on the web page): the biggest parcel (2 GB) and how much may wait for one person, and
// from one person (10 GB each). What someone has sent and is still waiting counts toward their space on the server.

import { createReadStream, createWriteStream, existsSync, renameSync, rmSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { createHash, randomBytes } from 'node:crypto';
import { pipeline } from 'node:stream/promises';
import { Transform } from 'node:stream';
import { HttpError, checkPublicKey } from './auth.mjs';
import { sealText, openText } from './store.mjs';

const GB = 1024 ** 3;
export const PARCEL_DEFAULTS = { maxBytes: 2 * GB, perPersonBytes: 10 * GB };
/** A parcel waits this long for its recipient, and an upload that never finished goes after a day. */
export const PARCEL_DAYS = 7;
const UNFINISHED_MS = 86_400_000;
/** The most parcels one person may have waiting that they sent (so nobody can fill the table with tiny ones). */
const WAITING_MAX = 200;
const DEVICE = /^dev_[A-Za-z0-9_-]{12}$/;
const PARCEL = /^pcl_[A-Za-z0-9_-]{16}$/;
const notFound = () => new HttpError(404, 'not-found', "That file isn't waiting on the server (it was picked up, cancelled or ran out of time).");
const gbOf = (n) => `${Math.round((n / GB) * 10) / 10} GB`;

export function makeParcels(S, { now = () => Date.now() } = {}) {
  const dir = join(S.dataDir, 'parcels');
  const limits = () => ({ ...PARCEL_DEFAULTS, ...(S.house()?.parcels ?? {}) });
  function setLimits({ maxBytes, perPersonBytes }) {
    const h = S.house();
    const cur = limits();
    const check = (v, what) => {
      const n = Number(v);
      if (!Number.isSafeInteger(n) || n < 1024 * 1024 || n > 1024 * GB) throw new HttpError(400, what, 'Pick a size between 1 MB and 1024 GB.');
      return n;
    };
    const next = { maxBytes: maxBytes == null ? cur.maxBytes : check(maxBytes, 'maxBytes'), perPersonBytes: perPersonBytes == null ? cur.perPersonBytes : check(perPersonBytes, 'perPersonBytes') };
    if (next.maxBytes > next.perPersonBytes) throw new HttpError(400, 'maxBytes', 'The biggest file can\'t be more than what may wait for one person.');
    h.parcels = next;
    S.setHouse(h);
    return next;
  }

  // ---------------------------------------------------------------- inbox keys
  function setInboxKey(dev, { key, app }) {
    const k = String(key ?? '').trim();
    if (k.length > 400) throw new HttpError(400, 'key', "That inbox key isn't one Plenty Connect can use.");
    checkPublicKey(k);
    const a = String(app ?? 'files').slice(0, 40).replace(/[^a-z0-9.]/g, '') || 'files';
    S.db.prepare('INSERT INTO inbox_keys (device, key, app, added) VALUES (?, ?, ?, ?) ON CONFLICT(device) DO UPDATE SET key = excluded.key, app = excluded.app, added = excluded.added').run(dev.id, k, a, now());
    return { ok: true };
  }
  /** A person's devices that can be sent to: on the server, with an inbox key. */
  const inboxesOf = (person) => S.db.prepare('SELECT k.device AS id, k.key, k.app FROM inbox_keys k JOIN devices d ON d.id = k.device WHERE d.person = ? AND d.removed IS NULL ORDER BY k.added').all(person);
  /** Everyone still on the server, with the devices that have an inbox key (none listed: they can't be sent to yet). */
  function people() {
    return { people: S.people().filter((p) => !p.gone).map((p) => ({ id: p.id, name: p.name, devices: inboxesOf(p.id).map((d) => ({ id: d.id, key: d.key, app: d.app })) })) };
  }

  // ---------------------------------------------------------------- parcels
  const rowOf = (id) => (PARCEL.test(String(id)) ? S.db.prepare('SELECT * FROM parcels WHERE id = ?').get(id) ?? null : null);
  const waitingFor = (person) => S.db.prepare('SELECT COALESCE(SUM(size), 0) AS n FROM parcels WHERE to_person = ?').get(person).n;
  // what someone has waiting: the bytes (a body shared by several parcels counts once) and how many parcels
  const waitingFrom = (person) => ({
    n: S.parcelBytesFrom(person),
    c: S.db.prepare('SELECT COUNT(*) AS c FROM parcels WHERE from_person = ?').get(person).c,
  });
  /** The id the bytes of a parcel are kept under: its own, or the one it shares with (0.20.3). */
  const bodyIdOf = (p) => p.body ?? p.id;

  /**
   * A new parcel, before its body comes. [room]: the API's check that the sender's space and the disk have room.
   * Throws 413 (with words to show) over a limit.
   */
  function create(dev, body, { room = () => {} } = {}) {
    const to = String(body.to ?? '');
    const them = S.person(to);
    if (!them || them.gone) throw new HttpError(404, 'person', "That person isn't on this server.");
    const size = Number(body.size);
    if (!Number.isSafeInteger(size) || size < 1) throw new HttpError(400, 'size', 'Say how big the sealed file is, in bytes.');
    const sha = String(body.sha256 ?? '');
    if (!/^[A-Za-z0-9_-]{43}$/.test(sha)) throw new HttpError(400, 'sha256', "Say the sealed file's SHA-256 (base64url, 43 characters).");
    const name = String(body.name ?? '');
    if (!name || name.length > 1024) throw new HttpError(400, 'name', 'Send the sealed name (up to 1 KB).');
    const keys = body.keys && typeof body.keys === 'object' && !Array.isArray(body.keys) ? body.keys : null;
    const entries = keys ? Object.entries(keys) : [];
    if (!entries.length) throw new HttpError(400, 'keys', 'Wrap the file\'s key for at least one of their devices.');
    const theirs = new Set(inboxesOf(to).map((d) => d.id));
    for (const [d, k] of entries) {
      if (!DEVICE.test(d) || !theirs.has(d)) throw new HttpError(400, 'keys', `That isn't one of ${them.name}'s devices that can take files.`);
      if (typeof k !== 'string' || !k || k.length > 1024) throw new HttpError(400, 'keys', 'Each wrapped key is a string (up to 1 KB).');
    }
    // 0.20.3: the same sealed bytes as one of the sender's other waiting parcels (kept once, however many people)
    let sameBody = null;
    if (body.sameBodyAs != null) {
      const other = rowOf(body.sameBodyAs);
      if (!other || other.from_person !== dev.person || other.expires <= now() || other.sha !== sha || other.size !== size) {
        throw new HttpError(409, 'body-gone', "That earlier file isn't waiting any more, or isn't these bytes. Send this one with its own body.");
      }
      sameBody = bodyIdOf(other);
    }
    const lim = limits();
    if (size > lim.maxBytes) throw new HttpError(413, 'too-big', `That file is too big to send through Plenty Connect (the most is ${gbOf(lim.maxBytes)}).`);
    if (waitingFor(to) + size > lim.perPersonBytes) throw new HttpError(413, 'too-much-waiting', `${them.name} has too many files waiting already (up to ${gbOf(lim.perPersonBytes)}). Try again once they've picked some up.`);
    const mine = waitingFrom(dev.person);
    if (mine.n + (sameBody ? 0 : size) > lim.perPersonBytes || mine.c >= WAITING_MAX) throw new HttpError(413, 'too-much-sent', `You have too many files waiting to be picked up already (up to ${gbOf(lim.perPersonBytes)}). Cancel some, or wait until they're picked up.`);
    // the sender's space on the server, and the disk
    room(sameBody ? 0 : size);
    const id = `pcl_${randomBytes(12).toString('base64url')}`;
    // sharing a body that's already on the server: nothing more to send, and it's waiting for them now
    const there = !!sameBody && existsSync(join(dir, sameBody));
    S.db.prepare('INSERT INTO parcels (id, from_person, from_device, to_person, keys, name, size, sha, sent, expires, uploaded, body) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)')
      .run(id, dev.person, dev.id, to, sealText(S.key, JSON.stringify(keys), `parcel-keys/${id}`), sealText(S.key, name, `parcel-name/${id}`), size, sha, now(), now() + PARCEL_DAYS * 86_400_000, there ? now() : null, sameBody);
    // (never the name, nor who it's for: only that one was sent)
    S.note('parcel-sent', { device: dev.id, size, shared: !!sameBody });
    return { id, expires: now() + PARCEL_DAYS * 86_400_000, ...(there ? { uploaded: true } : {}) };
  }

  /** The sealed bytes from the sending device, once: checked against the size and SHA-256 it said. */
  async function receive(req, id, dev, sha) {
    const p = rowOf(id);
    if (!p || p.from_device !== dev.id) throw notFound();
    if (p.uploaded) throw new HttpError(409, 'uploaded', 'That file is already on the server.');
    if (sha !== p.sha) throw new HttpError(400, 'checksum', "That isn't the file this was for (its SHA-256 is different).");
    const len = Number(req.headers['content-length'] ?? NaN);
    if (Number.isFinite(len) && len !== p.size) throw new HttpError(400, 'size', `Send exactly ${p.size} bytes for this file.`);
    const bodyId = bodyIdOf(p);
    const part = join(dir, `${id}.part`);
    const hash = createHash('sha256');
    let size = 0;
    const count = new Transform({
      transform(chunk, _e, cb) {
        size += chunk.length;
        if (size > p.size) return cb(new HttpError(400, 'size', `Send exactly ${p.size} bytes for this file.`));
        hash.update(chunk);
        cb(null, chunk);
      },
    });
    try {
      await pipeline(req, count, createWriteStream(part, { mode: 0o600 }));
      if (size !== p.size) throw new HttpError(400, 'size', `That was ${size} bytes; this file is ${p.size}. Send it again.`);
      if (hash.digest('base64url') !== p.sha) throw new HttpError(400, 'checksum', 'The file arrived damaged (its SHA-256 doesn\'t match). Send it again.');
      renameSync(part, join(dir, bodyId));
    } catch (e) {
      rmSync(part, { force: true });
      throw e;
    }
    // every parcel sharing these bytes is ready now (0.20.3)
    S.db.prepare('UPDATE parcels SET uploaded = ? WHERE id = ? OR body = ?').run(now(), bodyId, bodyId);
    return { ok: true };
  }

  const keysOf = (p) => {
    try {
      return JSON.parse(openText(S.key, p.keys, `parcel-keys/${p.id}`));
    } catch {
      return {};
    }
  };
  /** What's waiting for this device: only ones whose body is here, and that have a key for it. */
  function list(dev) {
    const names = Object.fromEntries(S.people().map((x) => [x.id, x.name]));
    const rows = S.db.prepare('SELECT * FROM parcels WHERE to_person = ? AND uploaded IS NOT NULL AND expires > ? ORDER BY sent').all(dev.person, now());
    const out = [];
    for (const p of rows) {
      const k = keysOf(p);
      if (!Object.hasOwn(k, dev.id)) continue;
      out.push({ id: p.id, from: p.from_person, fromName: names[p.from_person] ?? 'Someone', size: p.size, sent: p.sent, expires: p.expires, key: k[dev.id], name: openText(S.key, p.name, `parcel-name/${p.id}`) });
    }
    return { parcels: out };
  }
  /** The sealed bytes, streamed to the recipient (and only them). */
  function send(res, id, dev) {
    const p = rowOf(id);
    const path = join(dir, p ? bodyIdOf(p) : String(id));
    if (!p || p.to_person !== dev.person || !p.uploaded || p.expires <= now() || !existsSync(path)) throw notFound();
    const st = statSync(path);
    res.writeHead(200, { 'Content-Type': 'application/octet-stream', 'Content-Length': st.size, 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff', 'X-Content-SHA256': p.sha });
    return pipeline(createReadStream(path), res);
  }
  /** Picked up or turned down (the recipient), or cancelled (whoever sent it). */
  function remove(id, dev) {
    const p = rowOf(id);
    if (!p || (p.to_person !== dev.person && p.from_person !== dev.person)) throw notFound();
    S.dropParcel(p.id);
    return { ok: true };
  }
  /** Parcels out of time, and bodies that never finished coming. */
  function tidy() {
    const old = S.db.prepare('SELECT id FROM parcels WHERE expires <= ? OR (uploaded IS NULL AND sent < ?)').all(now(), now() - UNFINISHED_MS);
    for (const p of old) S.dropParcel(p.id);
    return old.length;
  }
  /** For the web page: counts and sizes only (never names, and never a way to download). */
  function countsFor(person) {
    const w = S.db.prepare('SELECT COUNT(*) AS n, COALESCE(SUM(size), 0) AS bytes FROM parcels WHERE to_person = ? AND uploaded IS NOT NULL').get(person);
    const s = waitingFrom(person);
    return { waiting: w.n, waitingBytes: w.bytes, sent: s.c, sentBytes: s.n };
  }
  return { limits, setLimits, setInboxKey, people, create, receive, list, send, remove, tidy, countsFor };
}
