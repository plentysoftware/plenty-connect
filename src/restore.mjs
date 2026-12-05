// Putting a server backup back. The current plenty.db and files/ are moved to DATA_DIR/before-restore-<time>/
// first, so nothing is lost. keys.json must be the same one the backup was made with (it is, on the same server).
// From the web page or the app the server can't swap its own database while it's open, so it notes the backup
// (restore-pending.json), restarts, and puts it back as it starts up (Docker brings it back straight away).
import { existsSync, renameSync, mkdirSync, cpSync, readFileSync, rmSync, writeFileSync, chmodSync } from 'node:fs';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';

const PENDING = 'restore-pending.json';
export const DATE = /^\d{4}-\d{2}-\d{2}$/;

export function hasBackup(dataDir, date) {
  return DATE.test(String(date ?? '')) && existsSync(join(dataDir, 'backups', date, 'plenty.db'));
}

/** Puts the backup from [date] back now (the server must not have the database open). Returns where the old data went. */
export function restoreBackup(dataDir, date, at = new Date()) {
  if (!hasBackup(dataDir, date)) throw new Error(`There's no backup from ${date} in ${join(dataDir, 'backups')}.`);
  const from = join(dataDir, 'backups', date);
  const keep = join(dataDir, `before-restore-${at.toISOString().replace(/[:.]/g, '-')}`);
  mkdirSync(keep, { recursive: true });
  for (const f of ['plenty.db', 'plenty.db-wal', 'plenty.db-shm', 'files']) if (existsSync(join(dataDir, f))) renameSync(join(dataDir, f), join(keep, f));
  cpSync(join(from, 'plenty.db'), join(dataDir, 'plenty.db'));
  try {
    chmodSync(join(dataDir, 'plenty.db'), 0o600);
  } catch {
    /* not ours to change */
  }
  if (existsSync(join(from, 'files'))) cpSync(join(from, 'files'), join(dataDir, 'files'), { recursive: true });
  else mkdirSync(join(dataDir, 'files'), { recursive: true });
  keepAccess(join(keep, 'plenty.db'), join(dataDir, 'plenty.db'));
  return keep;
}

/**
 * Who may get in stays as it is now, not as it was that night (0.20.0): a phone removed (or replaced) since stays
 * removed, a phone given a new key keeps it, someone who left or was removed stays off, passphrases and who's an admin
 * stay as they are now, and every web sign-in and join code ends. Only the household's data goes back.
 */
export function keepAccess(nowDb, backupDb) {
  if (!existsSync(nowDb)) return;
  const cur = new DatabaseSync(nowDb, { readOnly: true });
  const db = new DatabaseSync(backupDb);
  try {
    const cols = (d, t) => new Set(d.prepare(`PRAGMA table_info(${t})`).all().map((c) => c.name));
    const dc = cols(db, 'devices');
    const pc = cols(db, 'people');
    const cdc = cols(cur, 'devices');
    const cpc = cols(cur, 'people');
    db.exec('BEGIN');
    // phones
    const nowDevices = new Map(cur.prepare('SELECT * FROM devices').all().map((d) => [d.id, d]));
    for (const d of db.prepare('SELECT id FROM devices').all()) {
      const n = nowDevices.get(d.id);
      if (!n) {
        // a phone that's gone from the server altogether since
        db.prepare('UPDATE devices SET removed = COALESCE(removed, ?) WHERE id = ?').run(Date.now(), d.id);
        continue;
      }
      db.prepare('UPDATE devices SET pub = ?, removed = ? WHERE id = ?').run(n.pub, n.removed ?? null, d.id);
      if (dc.has('replaced_by') && cdc.has('replaced_by')) db.prepare('UPDATE devices SET replaced_by = ? WHERE id = ?').run(n.replaced_by ?? null, d.id);
      if (dc.has('sig') && cdc.has('sig')) db.prepare('UPDATE devices SET sig = ? WHERE id = ?').run(n.sig ?? null, d.id);
    }
    // phones that joined since the backup: they have no records in it, but they keep working
    const names = [...cdc].filter((c) => dc.has(c));
    for (const [id, n] of nowDevices) {
      if (db.prepare('SELECT 1 FROM devices WHERE id = ?').get(id)) continue;
      if (!db.prepare('SELECT 1 FROM people WHERE id = ?').get(n.person)) continue;
      db.prepare(`INSERT INTO devices (${names.join(', ')}) VALUES (${names.map(() => '?').join(', ')})`).run(...names.map((c) => n[c] ?? null));
    }
    // people
    const nowPeople = new Map(cur.prepare('SELECT * FROM people').all().map((p) => [p.id, p]));
    for (const p of db.prepare('SELECT id FROM people').all()) {
      const n = nowPeople.get(p.id);
      if (!n) {
        // deleted for good since: off the server (their data from that night stays until an admin deletes it)
        if (pc.has('gone')) db.prepare('UPDATE people SET gone = COALESCE(gone, ?), admin = 0 WHERE id = ?').run(Date.now(), p.id);
        if (pc.has('pass')) db.prepare('UPDATE people SET pass = NULL WHERE id = ?').run(p.id);
        db.prepare('UPDATE devices SET removed = COALESCE(removed, ?) WHERE person = ?').run(Date.now(), p.id);
        continue;
      }
      db.prepare('UPDATE people SET admin = ? WHERE id = ?').run(n.admin ?? 0, p.id);
      if (pc.has('pass') && cpc.has('pass')) db.prepare('UPDATE people SET pass = ? WHERE id = ?').run(n.pass ?? null, p.id);
      if (pc.has('gone') && cpc.has('gone')) db.prepare('UPDATE people SET gone = ? WHERE id = ?').run(n.gone ?? null, p.id);
      if (pc.has('leave_at') && cpc.has('leave_at')) db.prepare('UPDATE people SET leave_at = ? WHERE id = ?').run(n.leave_at ?? null, p.id);
    }
    // every web sign-in and join code ends; requests already used stay used
    db.exec('DELETE FROM sessions');
    db.exec('DELETE FROM invites');
    try {
      const put = db.prepare('INSERT OR IGNORE INTO nonces (k, expires) VALUES (?, ?)');
      for (const x of cur.prepare('SELECT k, expires FROM nonces WHERE expires > ?').all(Date.now())) put.run(x.k, x.expires);
    } catch {
      /* a server from before nonces were kept */
    }
    db.exec('COMMIT');
  } catch (e) {
    try {
      db.exec('ROLLBACK');
    } catch {
      /* nothing to roll back */
    }
    throw e;
  } finally {
    cur.close();
    db.close();
  }
}

/** Asks for the backup from [date] to be put back when the server next starts. */
export function askRestore(dataDir, date) {
  if (!hasBackup(dataDir, date)) throw new Error(`There's no backup from ${date}.`);
  writeFileSync(join(dataDir, PENDING), JSON.stringify({ date }), { mode: 0o600 });
}

/** At start-up: puts back a backup that was asked for. Returns { date, keep } or null. */
export function restorePending(dataDir, log = () => {}) {
  const p = join(dataDir, PENDING);
  if (!existsSync(p)) return null;
  let date = null;
  try {
    date = JSON.parse(readFileSync(p, 'utf8')).date;
  } catch {
    /* unreadable: dropped below */
  }
  rmSync(p, { force: true }); // once only, even if it fails, so a bad backup can't stop the server starting
  if (!hasBackup(dataDir, date)) return null;
  const keep = restoreBackup(dataDir, date);
  log(`plenty-connect: put back the backup from ${date}; the data from before is in ${keep}`);
  return { date, keep };
}
