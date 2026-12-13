// Public links (0.21.0): a household calendar, note or to-do list that anyone with the link can open in a browser,
// to read, or to read and change. Strangers reach this, so it keeps to a few rules:
//   - the token (192 random bits) is in the part of the address after "#", which browsers never send, so it isn't in
//     any log; the page passes it in a header. Only its hash is looked up, and it can be turned off, renewed or given
//     an end date;
//   - a link reaches one thing only: never who's in the household, who owns it, other things, or files;
//   - changing needs "read and write"; every change is kept 30 days (Put back, or a note's versions), and there's a
//     limit on how many, how big, and how often;
//   - locked notes, folders, and calendars that come from somewhere else (a link, Home Assistant) can't be changed.

import { randomBytes } from 'node:crypto';
import { HttpError } from './auth.mjs';
import { HOUSEHOLD, parentRef, b64u } from './store.mjs';
import { occurrences } from './repeat.mjs';

export const LINKABLE = new Set(['calendars', 'notes', 'todo']);
const DAY = 86_400_000;
const WORDS = { calendars: 'calendar', notes: 'note', todo: 'list' };
const line = (v, max, what) => {
  const s = String(v ?? '').replace(/[\u0000-\u001f\u007f\u2028\u2029]/g, ' ').replace(/\s+/g, ' ').trim();
  if (!s) throw new HttpError(400, 'title', `Type ${what}.`);
  if (s.length > max) throw new HttpError(400, 'title', `Keep ${what} under ${max} characters.`);
  return s;
};
const block = (v, max) => {
  const s = v == null ? '' : String(v);
  if (s.length > max) throw new HttpError(413, 'text', 'That is too long.');
  return s.replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/g, '');
};

export function makePublicLinks(S, { now = () => Date.now(), rruleOf = () => null, appOn = () => true } = {}) {
  /** What a record is to a link: 'ok', or why not. */
  const problemOf = (coll, d) => {
    if (!LINKABLE.has(coll) || !d) return 'not-found';
    if (coll === 'todo' && d.kind !== 'list') return 'not-found';
    if (coll === 'notes' && (d.kind === 'folder' || d.kind === 'template')) return 'not-found';
    if (coll === 'notes' && d.locked) return 'locked';
    return null;
  };
  const fixed = (coll, d) => coll === 'calendars' && (d.kind === 'link' || d.kind === 'ha');

  /** The thing a token opens, or 404 (the same answer whether it never was, is off, or has ended). */
  const openLink = (token) => {
    const gone = () => new HttpError(404, 'gone', 'This link has been turned off, or has run out.');
    if (!/^[A-Za-z0-9_-]{32}$/.test(String(token ?? ''))) throw gone();
    const f = S.feed(token);
    const r = f ? S.getRecord(f.coll, f.id) : null;
    if (!f || !r || r.deleted || !appOn(f.coll) || (f.owner !== HOUSEHOLD && !S.feedsAllowed(f.owner))) throw gone();
    const d = S.readData(r);
    if (problemOf(f.coll, d)) throw gone();
    return { f, r, d, write: f.mode === 'write' && !fixed(f.coll, d) };
  };
  /** What's in a calendar or list, put there by someone who may (its owner, or someone who can change it). */
  const inside = (coll, r) => {
    const cc = coll === 'calendars' ? 'events' : 'todo';
    return S.allVisible('*', cc).filter((x) => x.id !== r.id && parentRef(cc, x.data)?.[1] === r.id && x.data.kind !== 'list' && (x.owner === r.owner || S.canEdit(x.owner, r.owner, r.share)));
  };
  /** A calendar's events between two times, ready to draw. */
  const eventsOf = (r, from, to, { calendar = null, color = null } = {}) => inside('calendars', r).flatMap((e) => {
    const rrule = rruleOf(e.data);
    return occurrences({ ...e.data, rrule }, from, to).map((o) => ({
      id: e.id, title: String(e.data.title ?? '').slice(0, 300), start: o.start, end: o.end, allDay: !!e.data.allDay, repeats: !!rrule,
      location: String(e.data.location ?? '').slice(0, 300), notes: String(e.data.notes ?? '').slice(0, 5000), ...(calendar ? { calendar, color } : {}),
    }));
  }).sort((a, b) => a.start - b.start).slice(0, 3000);
  const windowOf = (from, to) => {
    const a = Number(from);
    const b = Number(to);
    if (!Number.isFinite(a) || !Number.isFinite(b) || b <= a || b - a > 100 * DAY) throw new HttpError(400, 'when', 'Ask for up to 100 days.');
    return [a, b];
  };

  // 0.30: the household's name goes with what's shared ("A calendar shared by The Testers"), and nothing else of theirs
  function read(token, q = {}) {
    const out = readThing(token, q);
    return { ...out, house: String(S.house()?.name ?? 'Home').slice(0, 200) };
  }
  function readThing(token, { from, to } = {}) {
    const { f, r, d, write } = openLink(token);
    if (f.coll === 'notes') return { kind: 'note', name: String(d.title || d.path?.split('/').pop()?.replace(/\.md$/i, '') || 'Note').slice(0, 200), text: String(d.text ?? ''), rev: r.rev, write };
    if (f.coll === 'todo') {
      return { kind: 'list', name: String(d.name ?? 'List').slice(0, 200), write, items: inside('todo', r).sort((a, b) => (a.data.order ?? 0) - (b.data.order ?? 0)).slice(0, 2000).map((x) => ({ id: x.id, title: String(x.data.title ?? '').slice(0, 500), done: !!x.data.done, notes: String(x.data.notes ?? '').slice(0, 2000) })) };
    }
    const [a, b] = windowOf(from, to);
    return { kind: 'calendar', name: String(d.name ?? 'Calendar').slice(0, 200), color: /^#[0-9a-f]{6}$/i.test(d.color ?? '') ? d.color : '#16804A', write, events: eventsOf(r, a, b) };
  }

  function change(token, body) {
    const { f, r, d, write } = openLink(token);
    if (!write) throw new HttpError(403, 'read-only', 'This link is for reading only.');
    return apply(f, r, d, body, 'public');
  }
  /** The same changes made by an admin on the web page, in one of the household's own calendars or lists. */
  function adminChange(coll, r, body) {
    const d = S.readData(r);
    if (fixed(coll, d)) throw new HttpError(409, 'mode', 'That calendar comes from somewhere else, so it can only be changed there.');
    return apply({ coll }, r, d, body, 'web');
  }
  function apply(f, r, d, body, by) {
    const put = (coll, id, data, deleted = false, owner = r.owner) => S.putRecord({ coll, id, owner, share: r.share, deleted, data, by, keep: true });
    const noted = () => by === 'public' && S.note('public-change', { coll: f.coll, id: r.id, op: String(body.op ?? '') });
    if (f.coll === 'notes') {
      if (body.op !== 'save') throw new HttpError(400, 'op', "That can't be done here.");
      if (Number(body.rev) !== r.rev) throw new HttpError(409, 'changed', 'Someone else changed this note while you were writing. Copy what you wrote, then load theirs.');
      put('notes', r.id, { ...d, text: block(body.text, 200_000) });
      noted();
      return { ok: true, rev: S.getRecord('notes', r.id).rev };
    }
    const cc = f.coll === 'calendars' ? 'events' : 'todo';
    const all = inside(f.coll, r);
    const mine = () => {
      const x = all.find((y) => y.id === String(body.id ?? ''));
      if (!x) throw new HttpError(404, 'not-found', 'That was already removed.');
      return x;
    };
    if (body.op === 'remove') {
      const x = mine();
      if (cc === 'events' && rruleOf(x.data)) throw new HttpError(409, 'repeats', 'Repeating events can only be changed in Plenty Calendar.');
      put(cc, x.id, null, true, x.owner);
      noted();
      return { ok: true };
    }
    const old = body.op === 'set' ? mine() : null;
    if (!old && body.op !== 'add') throw new HttpError(400, 'op', "That can't be done here.");
    if (!old && all.length >= 2000) throw new HttpError(409, 'full', `This ${WORDS[f.coll]} is full.`);
    let data;
    if (cc === 'todo') {
      data = old ? { ...old.data } : { list: d.name, listId: r.id, title: '', done: false, due: null, notes: null, order: all.reduce((n, x) => Math.max(n, Number(x.data.order) || 0), 0) + 1 };
      if (!old || body.title != null) data.title = line(body.title, 300, 'what to do');
      if (body.done != null) data.done = body.done === true;
    } else {
      if (old && rruleOf(old.data)) throw new HttpError(409, 'repeats', 'Repeating events can only be changed in Plenty Calendar.');
      const start = Number(body.start);
      const end = Number(body.end ?? body.start);
      const allDay = body.allDay === true;
      if (!Number.isInteger(start) || !Number.isInteger(end) || Math.abs(start) > 4e12 || end < start || end - start > 60 * DAY) throw new HttpError(400, 'start', 'Check the times: it ends before it starts, or it is too long.');
      if (allDay && (start % DAY || end % DAY)) throw new HttpError(400, 'start', 'Pick a day.');
      data = { ...(old?.data ?? { calendar: r.id, tz: null }), title: line(body.title, 200, 'a name for it'), start, end, allDay, location: block(body.location, 300) || null, notes: block(body.notes, 5000) || null };
      if (allDay) data.tz = null;
    }
    const id = old?.id ?? `pub_${b64u(randomBytes(12))}`;
    put(cc, id, data, false, old?.owner ?? r.owner);
    noted();
    return { ok: true, id };
  }

  return { read, change, adminChange, openLink, problemOf, fixed, eventsOf, windowOf };
}
