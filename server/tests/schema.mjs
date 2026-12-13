// Prints a data folder's schema (every table, index and column, in order) and its meta keys: for checking that a
// folder the Rust server makes is the one the Node server makes (server/docs/DATA.md, rule 2). Read only.
//   node server/tests/schema.mjs <data folder>
import { DatabaseSync } from 'node:sqlite';
import { join } from 'node:path';

const db = new DatabaseSync(join(process.argv[2], 'plenty.db'), { readOnly: true });
for (const r of db.prepare('SELECT type, name, sql FROM sqlite_master ORDER BY rowid').all()) console.log(r.type, r.name, r.sql);
// setup_code is made when the server starts not set up (both servers do), not when the store opens
console.log('meta', db.prepare("SELECT k FROM meta WHERE k != 'setup_code' ORDER BY rowid").all().map((r) => r.k).join(','));
db.close();
