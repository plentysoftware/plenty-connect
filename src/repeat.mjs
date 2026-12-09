// A calendar's events between two times, with repeating ones written out (0.21.0), for the web page's month view and
// public links. Takes iCalendar RRULEs (FREQ, INTERVAL, UNTIL, COUNT, weekly BYDAY); anything fancier shows its first day.
// Days are counted in the calendar's own time zone, so a 9 am event stays at 9 am when daylight saving changes.
import { allDayDay } from './download.mjs';

const DAY = 86_400_000;
const WEEK = ['SU', 'MO', 'TU', 'WE', 'TH', 'FR', 'SA'];
const partsIn = (ms, tz) => {
  const p = Object.fromEntries(new Intl.DateTimeFormat('en-CA', { timeZone: tz, hourCycle: 'h23', year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', second: '2-digit' }).formatToParts(new Date(ms)).map((x) => [x.type, Number(x.value)]));
  return Date.UTC(p.year, p.month - 1, p.day, p.hour, p.minute, p.second);
};
/** A wall-clock time (as if it were UTC) in [tz], as a real time. */
const fromWall = (wall, tz) => {
  let t = wall - (partsIn(wall, tz) - wall);
  t = wall - (partsIn(t, tz) - t);
  return t;
};
const zoneOf = (tz) => {
  for (const z of [tz, process.env.TZ]) {
    try {
      if (z) return new Intl.DateTimeFormat('en', { timeZone: z }).resolvedOptions().timeZone;
    } catch {
      /* not a zone */
    }
  }
  return 'UTC';
};

/** [{ start, end }] of one event between [from] and [to] (ms). At most 800. */
export function occurrences(e, from, to) {
  const allDay = !!e.allDay;
  const start = allDay ? allDayDay(e.start, e.tz) : Number(e.start);
  if (!Number.isFinite(start)) return [];
  const last = allDay ? Math.max(allDayDay(e.end ?? e.start, e.tz), start) : Math.max(Number(e.end) || start, start);
  const length = last - start;
  const inside = (s) => s <= to && s + length + (allDay ? DAY - 1 : 0) >= from;
  const rule = Object.fromEntries(String(e.rrule ?? '').replace(/^RRULE:/i, '').toUpperCase().split(';').map((x) => x.split('=')).filter((x) => x.length === 2));
  if (!['DAILY', 'WEEKLY', 'MONTHLY', 'YEARLY'].includes(rule.FREQ)) return inside(start) ? [{ start, end: last }] : [];
  const tz = allDay ? 'UTC' : zoneOf(e.tz);
  const step = Math.max(1, Math.min(Number(rule.INTERVAL) || 1, 1000));
  let until = to;
  const u = /^(\d{4})(\d{2})(\d{2})(?:T(\d{2})(\d{2})(\d{2}))?/.exec(rule.UNTIL ?? '');
  if (u) until = Math.min(until, Date.UTC(+u[1], +u[2] - 1, +u[3], u[4] ? +u[4] : 23, u[5] ? +u[5] : 59, u[6] ? +u[6] : 59));
  const count = Number(rule.COUNT) || Infinity;
  const skip = new Set(Array.isArray(e.exceptions) ? e.exceptions.map(String) : []);
  const wall = tz === 'UTC' ? start : partsIn(start, tz);
  const w = new Date(wall);
  const days = rule.FREQ === 'WEEKLY' && rule.BYDAY ? rule.BYDAY.split(',').map((d) => WEEK.indexOf(d)).filter((d) => d >= 0) : null;
  const out = [];
  let n = 0;
  const take = (at) => {
    const s = tz === 'UTC' ? at : fromWall(at, tz);
    if (s < start) return true;
    if (s > until || n >= count) return false;
    n += 1;
    if (inside(s) && !skip.has(new Date(at).toISOString().slice(0, 10).replace(/-/g, ''))) out.push({ start: s, end: s + length });
    return out.length < 800;
  };
  // a long-running daily event: start near what's asked for (only when nothing is being counted)
  let i = 0;
  const unit = rule.FREQ === 'DAILY' ? step * DAY : rule.FREQ === 'WEEKLY' ? step * 7 * DAY : 0;
  if (unit && count === Infinity) i = Math.max(0, Math.floor((from - length - start) / unit) - 1);
  for (let turns = 0; turns < 20_000; turns++, i++) {
    if (rule.FREQ === 'DAILY') {
      if (!take(wall + i * unit)) break;
    } else if (rule.FREQ === 'WEEKLY') {
      const week = wall - ((w.getUTCDay() + 6) % 7) * DAY + i * unit;
      const which = days?.length ? days.map((d) => (d + 6) % 7).sort((a, b) => a - b) : [(w.getUTCDay() + 6) % 7];
      if (!which.every((d) => take(week + d * DAY))) break;
    } else {
      const months = (rule.FREQ === 'YEARLY' ? 12 : 1) * step * i;
      const at = new Date(wall);
      at.setUTCDate(1);
      at.setUTCMonth(at.getUTCMonth() + months);
      const month = at.getUTCMonth();
      at.setUTCDate(w.getUTCDate());
      if (at.getUTCMonth() === month) {
        if (!take(at.getTime())) break;
      } else if (at.getTime() > until) break; // the 31st of a short month: skipped
    }
  }
  return out;
}
