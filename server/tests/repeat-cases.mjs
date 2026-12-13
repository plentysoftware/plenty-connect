// Makes server/tests/repeat-cases.json: events and what Node's repeat.mjs writes out for them, for the Rust copy
// to give the same (cargo test). Run with TZ=UTC: node server/tests/repeat-cases.mjs
import { writeFileSync } from 'node:fs';
import { occurrences } from '../../src/repeat.mjs';

let seed = 7;
const rnd = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
const pick = (a) => a[Math.floor(rnd() * a.length)];
const DAY = 86_400_000;
const cases = [];
for (let k = 0; k < 400; k++) {
  const allDay = rnd() < 0.3;
  const base = Date.UTC(2024, 0, 1) + Math.floor(rnd() * 1500) * DAY;
  const start = allDay ? base : base + Math.floor(rnd() * 96) * 900_000 + (rnd() < 0.1 ? 1234 : 0);
  const end = rnd() < 0.2 ? null : start + Math.floor(rnd() * 3 * DAY / 900_000) * 900_000;
  const freq = pick(['DAILY', 'WEEKLY', 'MONTHLY', 'YEARLY', 'HOURLY', '']);
  const parts = [freq ? `FREQ=${freq}` : null];
  if (rnd() < 0.4) parts.push(`INTERVAL=${pick(['2', '3', '0', 'x', '1.5', '-1'])}`);
  if (rnd() < 0.3) parts.push(`COUNT=${pick(['1', '5', '12', '0'])}`);
  if (rnd() < 0.3) parts.push(`UNTIL=${new Date(start + Math.floor(rnd() * 400) * DAY).toISOString().replace(/[-:]/g, '').replace(/\.\d{3}/, '').slice(0, pick([8, 16]))}`);
  if (freq === 'WEEKLY' && rnd() < 0.5) parts.push(`BYDAY=${pick(['MO,WE,FR', 'SU', 'TU,1MO', 'SA,SU'])}`);
  const rrule = (rnd() < 0.2 ? 'RRULE:' : '') + parts.filter(Boolean).join(';');
  const e = { start, end, allDay, tz: pick(['Australia/Sydney', 'America/New_York', 'Europe/London', 'UTC', 'Asia/Kolkata']), rrule: rnd() < 0.5 ? rrule.toLowerCase() : rrule };
  if (rnd() < 0.2) e.exceptions = [new Date(start + 7 * DAY).toISOString().slice(0, 10).replace(/-/g, '')];
  const from = start + Math.floor((rnd() - 0.3) * 300) * DAY;
  const to = from + Math.floor(rnd() * 100) * DAY;
  cases.push({ e, from, to, out: occurrences(e, from, to).map((o) => [o.start, o.end]) });
}
writeFileSync(new URL('./repeat-cases.json', import.meta.url), JSON.stringify(cases));
console.log(cases.length, 'cases,', cases.reduce((n, c) => n + c.out.length, 0), 'times');
