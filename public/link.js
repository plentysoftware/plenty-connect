// The page a public link opens: one shared note, to-do list, calendar or bookmarks folder, to read, or to read and change. No sign-in and no
// other page. The link's secret is after the "#", which browsers never send; it goes to the server in a header.

const main = document.getElementById('link');
const token = location.hash.slice(1);
function h(tag, attrs = {}, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs ?? {})) {
    if (v == null || v === false) continue;
    if (k === 'class') el.className = v;
    else if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else el.setAttribute(k, v === true ? '' : v);
  }
  for (const kid of kids.flat(3)) if (kid != null && kid !== false) el.append(kid instanceof Node ? kid : document.createTextNode(String(kid)));
  return el;
}
const say = (kind, text) => h('p', { class: kind, role: kind === 'error' ? 'alert' : 'status' }, text);
async function ask(method, query = '', body) {
  let r;
  try {
    r = await fetch(`/api/v1/public${query}`, { method, cache: 'no-store', credentials: 'omit', headers: { 'X-Plenty-Link': token, ...(body ? { 'Content-Type': 'application/json' } : {}) }, body: body ? JSON.stringify(body) : undefined });
  } catch {
    throw new Error("Can't reach the server. Check your internet and try again.");
  }
  const out = await r.json().catch(() => null);
  if (!r.ok) throw Object.assign(new Error(out?.message ?? "The server didn't answer properly. Try again later."), { code: out?.error, status: r.status });
  return out;
}
const err = h('div');
const fail = (e) => {
  if (e.status === 404 && e.code === 'gone') return gone();
  err.replaceChildren(say('error', e.message));
};
function gone() {
  document.title = 'Link not working';
  main.replaceChildren(h('section', { class: 'card card-body gone' }, h('h1', {}, "This link doesn't work any more"), h('p', { class: 'muted' }, 'Ask whoever sent it for a new one.')), foot());
}
// 0.30: a navy top bar with what it is and whose; the same look and font as the web page
const WHAT = { card: ['A contact card', 'read only, a copy'], sheet: ['An emergency sheet', 'read only'], note: ['A note', 'you can change it'], list: ['A list', 'you can tick and add'], calendar: ['A calendar', 'you can add and change events'], bookmarks: ['A folder of links', 'read only'] };
const top = (d, ...more) => {
  const [what, can] = WHAT[d.kind] ?? ['Something', 'you can change it'];
  const dot = d.kind === 'calendar' ? h('span', { class: 'cal-dot', 'aria-hidden': 'true' }) : h('img', { class: 'app-icon', src: `/icons/${({ note: 'notes', bookmarks: 'bookmarks', sheet: 'connect', card: 'talk' })[d.kind] ?? 'todo'}.svg`, alt: '', width: 36, height: 36 });
  if (d.kind === 'calendar') dot.style.background = d.color;
  return [h('header', { class: 'link-bar' }, dot, h('div', { class: 'grow' }, h('h1', {}, d.name), h('p', {}, `${what} shared by ${d.house ?? 'a household'} · ${d.write ? can : 'read only'}`)), ...more), err];
};
const lock = () => {
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  s.setAttribute('viewBox', '0 0 24 24');
  s.setAttribute('width', '14');
  s.setAttribute('height', '14');
  s.setAttribute('aria-hidden', 'true');
  const p = document.createElementNS('http://www.w3.org/2000/svg', 'path');
  p.setAttribute('d', 'M5 11h14v10H5zM8 11V8a4 4 0 0 1 8 0v3');
  p.setAttribute('fill', 'none');
  p.setAttribute('stroke', 'currentColor');
  p.setAttribute('stroke-width', '2');
  s.append(p);
  return s;
};
const foot = () => h('p', { class: 'muted link-foot' }, lock(), ' Shared from a household\'s own Plenty Connect server. Nothing else of theirs is shown here.');

// ---- a note
function note(d) {
  if (!d.write) return main.replaceChildren(...top(d), h('section', { class: 'card card-body' }, h('p', { class: 'note-text' }, d.text)), foot());
  let rev = d.rev;
  const box = h('textarea', { class: 'note-box', 'aria-label': d.name, maxlength: 200000 });
  box.value = d.text;
  let saved = d.text;
  const state = h('span', { class: 'muted', role: 'status' });
  const save = h('button', { class: 'btn btn-primary', type: 'button', onclick: async () => {
    const text = box.value;
    err.replaceChildren();
    save.disabled = true;
    try {
      rev = (await ask('POST', '', { op: 'save', text, rev })).rev;
      saved = text;
      state.textContent = 'Saved';
    } catch (e) {
      fail(e);
      if (e.code === 'changed') err.append(h('button', { class: 'btn', type: 'button', onclick: () => { saved = box.value; void load(); } }, 'Load theirs'));
    }
    save.disabled = false;
  } }, 'Save');
  box.addEventListener('input', () => { state.textContent = box.value === saved ? '' : 'Not saved yet'; });
  addEventListener('beforeunload', (e) => { if (box.isConnected && box.value !== saved) e.preventDefault(); });
  main.replaceChildren(...top(d), h('section', { class: 'card card-body' }, box, h('div', { class: 'bar' }, h('span', { class: 'grow' }, state), save)), foot());
}

// ---- the family emergency sheet (0.36.3, K15): its groups and lines, read only, and Print
function sheet(d) {
  const groups = (d.groups ?? []).map((g) => h('section', { class: 'card card-body' },
    h('h2', {}, g.heading, g.note ? h('span', { class: 'muted' }, ` (${g.note})`) : null),
    g.lines.length ? g.lines.map((l) => h('div', { class: 'todo' }, h('span', { class: 'grow' }, h('strong', {}, l.left)), l.right ? h('span', {}, l.right) : null)) : h('p', { class: 'muted' }, 'Nothing yet')));
  const printing = h('button', { class: 'btn', type: 'button', onclick: () => window.print() }, 'Print');
  main.replaceChildren(...top(d, printing), h('p', { class: 'muted' }, 'Keep it where everyone at home can find it.'), ...groups, foot());
}

// ---- one contact card (0.36.3, K16): a copy taken when the link was made, and Save contact (a .vcf file)
function card(d) {
  const save = h('button', { class: 'btn btn-primary', type: 'button', onclick: () => {
    const url = URL.createObjectURL(new Blob([d.vcf], { type: 'text/vcard' }));
    const a = h('a', { href: url, download: `${(d.name || 'contact').replace(/[\\/:*?"<>|]+/g, ' ').trim() || 'contact'}.vcf` });
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  } }, 'Save contact');
  const lines = (d.lines ?? []).map((l) => h('div', { class: 'todo' }, h('span', { class: 'muted' }, l.label), h('span', { class: 'grow' }, l.value)));
  const photo = /^data:image\/(jpeg|png|webp);base64,/.test(d.photo ?? '') ? h('img', { src: d.photo, alt: `Photo of ${d.name}`, width: 96, height: 96, class: 'card-photo' }) : null;
  main.replaceChildren(...top(d), h('section', { class: 'card card-body' }, photo, lines.length ? lines : h('p', { class: 'muted' }, 'Just a name.'), h('p', {}, save)),
    h('p', { class: 'muted' }, 'A copy of the card from when the link was made. The link lasts 7 days at most.'), foot());
}

// ---- a to-do list
function list(d) {
  const change = async (b) => {
    err.replaceChildren();
    try {
      await ask('POST', '', b);
      await load();
    } catch (e) {
      fail(e);
    }
  };
  const rows = [...d.items].sort((a, b) => Number(a.done) - Number(b.done)).map((t, i) => {
    const id = `t${i}`;
    return h('div', { class: `todo${t.done ? ' done' : ''}` }, d.write ? h('input', { type: 'checkbox', id, checked: t.done, onchange: () => change({ op: 'set', id: t.id, done: !t.done }) }) : h('span', { class: 'tick', 'aria-hidden': 'true' }, t.done ? '✓' : ''),
      h(d.write ? 'label' : 'span', { class: 'grow', ...(d.write ? { for: id } : {}) }, t.title, !d.write && t.done ? h('span', { class: 'sr' }, ' (done)') : null, t.notes ? h('span', { class: 'muted block' }, t.notes) : null),
      d.write ? h('button', { class: 'btn btn-small btn-danger', type: 'button', onclick: () => change({ op: 'remove', id: t.id }) }, 'Remove', h('span', { class: 'sr' }, ` ${t.title}`)) : null);
  });
  const input = h('input', { type: 'text', id: 'add', maxlength: 300, autocomplete: 'off', placeholder: 'Add something', 'aria-label': 'Add something' });
  const add = d.write ? h('form', { class: 'todo-add', onsubmit: async (e) => {
    e.preventDefault();
    if (!input.value.trim()) return;
    await change({ op: 'add', title: input.value });
    document.getElementById('add')?.focus();
  } }, input, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Add')) : null;
  input.placeholder = 'Add an item';
  input.setAttribute('aria-label', 'Add an item');
  main.replaceChildren(...[...top(d), add ? h('section', { class: 'card card-body' }, add) : null, h('section', { class: 'card card-body' }, rows.length ? rows : h('p', { class: 'muted' }, 'Nothing on it.')), foot()].filter(Boolean));
}

// ---- a bookmarks folder (Plenty Bookmarks' public link): its links, newest first, with an RSS feed
function bookmarks(d) {
  const day = (ms) => new Date(ms).toLocaleDateString('en-AU', { day: 'numeric', month: 'long', year: 'numeric' });
  const safe = (u) => (/^https?:\/\//i.test(u) ? u : null);
  const rows = d.links.map((l) => h('div', { class: 'todo' }, h('span', { class: 'grow' },
    safe(l.url) ? h('a', { href: safe(l.url), rel: 'noopener noreferrer nofollow', target: '_blank' }, l.title) : l.title,
    h('span', { class: 'muted block' }, [l.site, ...(l.tags.length ? [l.tags.join(', ')] : []), day(l.added)].join(' · ')))));
  const rss = h('a', { class: 'btn', href: `/api/v1/feed/${encodeURIComponent(token)}.rss` }, 'RSS feed');
  main.replaceChildren(...top(d, rss), h('section', { class: 'card card-body' }, rows.length ? rows : h('p', { class: 'muted' }, 'Nothing in this folder yet.')), foot());
}

// ---- a calendar, a month at a time
let month = new Date(new Date().getFullYear(), new Date().getMonth(), 1);
const next = (n) => new Date(month.getFullYear(), month.getMonth() + n, 1);
// all-day events are days (kept as midnight UTC), not times
const dayOf = (e, ms) => (e.allDay ? new Date(new Date(ms).getUTCFullYear(), new Date(ms).getUTCMonth(), new Date(ms).getUTCDate()) : new Date(ms));
/**
 * 0.30: dates and times always in Australian form, whatever the browser's language (web page handover §12):
 * "13 December 2026", "Sunday 13 December 2026, 3:02 am", "3:02 pm".
 */
const au = (when, { weekday = false, day = true, month = 'long', year = true, time = false, timeZone } = {}) => {
  const d = when instanceof Date ? when : new Date(when);
  const o = { hour12: true, ...(timeZone ? { timeZone } : {}) };
  if (weekday) o.weekday = 'long';
  if (day) o.day = 'numeric';
  if (month) o.month = month;
  if (year) o.year = 'numeric';
  if (time) Object.assign(o, { hour: 'numeric', minute: '2-digit' });
  const p = Object.fromEntries(new Intl.DateTimeFormat('en-AU', o).formatToParts(d).filter((x) => x.type !== 'literal').map((x) => [x.type, x.value]));
  const date = [p.weekday, p.day, p.month, p.year].filter(Boolean).join(' ');
  const clock = time ? `${p.hour}:${p.minute} ${(p.dayPeriod ?? '').toLowerCase()}`.trim() : '';
  return [date, clock].filter(Boolean).join(', ');
};
const time = (ms) => au(ms, { day: false, month: false, year: false, time: true });
const longDay = (x) => au(x, { weekday: true, year: false });
let view = 'month';
/** The month as a grid, Monday first, each day with its events' names. */
function monthGrid(d, inMonth) {
  const first = new Date(month);
  const lead = (first.getDay() + 6) % 7;
  const days = [];
  for (let i = -lead; i < 42 - lead; i++) days.push(new Date(month.getFullYear(), month.getMonth(), 1 + i));
  const today = new Date().toDateString();
  const on = (day) => inMonth.filter((e) => dayOf(e, e.start) <= new Date(day.getFullYear(), day.getMonth(), day.getDate(), 23, 59) && dayOf(e, e.end) >= day);
  return h('div', { class: 'month-scroll' }, h('div', { class: 'month', role: 'list' },
    ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'].map((x) => h('div', { class: 'dow', 'aria-hidden': 'true' }, x)),
    h('div', { class: 'month-days' }, days.map((day) => h('div', { class: `day${day.getMonth() === month.getMonth() ? '' : ' out'}${day.toDateString() === today ? ' today' : ''}`, role: 'listitem', 'aria-label': longDay(day) },
      h('span', { class: 'num' }, day.getDate()),
      on(day).slice(0, 3).map((e) => {
        const el = h('span', { class: 'ev' }, e.title || '(no name)');
        el.style.borderInlineStartColor = d.color;
        return el;
      }))))));
}
function calendar(d) {
  const inMonth = d.events.filter((e) => dayOf(e, e.end) >= month && dayOf(e, e.start) < next(1));
  const days = new Map();
  for (const e of inMonth) {
    const at = dayOf(e, e.start);
    const k = new Date(Math.max(at, month));
    const key = `${k.getMonth()}-${k.getDate()}`;
    if (!days.has(key)) days.set(key, { at: k, events: [] });
    days.get(key).events.push(e);
  }
  const groups = [...days.values()].sort((a, b) => a.at - b.at);
  const item = (e) => {
    const to = dayOf(e, e.end);
    const when = e.allDay ? (to > dayOf(e, e.start) ? `All day, to ${longDay(to)}` : 'All day') : `${time(e.start)} to ${time(e.end)}`;
    const el = h('div', { class: 'item ev-row' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, e.title || '(no name)'), h('span', { class: 'muted' }, [when, e.location].filter(Boolean).join(' · ')), e.notes ? h('span', { class: 'muted note-text' }, e.notes) : null),
      d.write && !e.repeats ? h('button', { class: 'btn btn-small', type: 'button', onclick: () => eventBox(e) }, 'Change', h('span', { class: 'sr' }, ` ${e.title}`)) : null);
    el.style.borderInlineStartColor = d.color;
    return el;
  };
  const step = (n, label, word) => h('button', { class: 'btn btn-small', type: 'button', 'aria-label': label, onclick: () => { month = next(n); void load(); } }, word);
  const views = h('div', { class: 'tabs', role: 'group', 'aria-label': 'How to show it' }, [['month', 'Month'], ['agenda', 'Agenda']].map(([v, t]) => h('button', { type: 'button', 'aria-pressed': String(view === v), 'aria-selected': String(view === v), onclick: () => { view = v; calendar(d); } }, t)));
  const agenda = groups.length ? groups.map((g) => h('div', { class: 'day-group' }, h('h3', { class: 'day-head' }, longDay(g.at)), g.events.map(item))) : h('p', { class: 'empty' }, 'Nothing this month.');
  main.replaceChildren(...[...top(d, views),
    d.write ? h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'button', onclick: () => eventBox(null) }, 'Add an event')) : null,
    h('section', { class: 'card' }, h('div', { class: 'card-head' }, h('h2', {}, au(month, { day: false })), h('div', { class: 'actions' }, step(-1, 'Month before', '‹'), step(1, 'Month after', '›'))),
      view === 'month' ? monthGrid(d, inMonth) : agenda), foot()].filter(Boolean));
}
function eventBox(e) {
  const two = (n) => String(n).padStart(2, '0');
  const iso = (x) => `${x.getFullYear()}-${two(x.getMonth() + 1)}-${two(x.getDate())}`;
  const hm = (x) => `${two(x.getHours())}:${two(x.getMinutes())}`;
  const now = new Date();
  const from = e ? dayOf(e, e.start) : month.getMonth() === now.getMonth() && month.getFullYear() === now.getFullYear() ? now : month;
  const to = e ? dayOf(e, e.end) : from;
  const f = (label, name, attrs) => h('label', { class: 'field', for: `e-${name}` }, label, h('input', { id: `e-${name}`, name, ...attrs }));
  const all = h('input', { type: 'checkbox', id: 'e-all', name: 'all', checked: e ? e.allDay : true });
  const t1 = f('Starts at', 't1', { type: 'time', value: e && !e.allDay ? hm(from) : '09:00' });
  const t2 = f('Ends at', 't2', { type: 'time', value: e && !e.allDay ? hm(to) : '10:00' });
  const times = () => { t1.hidden = t2.hidden = all.checked; };
  all.addEventListener('change', times);
  times();
  const bad = h('div');
  const notes = h('textarea', { id: 'e-notes', name: 'notes', maxlength: 5000 });
  notes.value = e?.notes ?? '';
  const dlg = h('dialog', { 'aria-labelledby': 'e-title-h' });
  const send = async (b) => {
    try {
      await ask('POST', '', b);
      dlg.close();
      err.replaceChildren();
      await load();
    } catch (x) {
      bad.replaceChildren(say('error', x.message));
    }
  };
  const form = h('form', { novalidate: true, onsubmit: (ev) => {
    ev.preventDefault();
    const v = form.elements;
    if (!v.title.value.trim()) return bad.replaceChildren(say('error', 'Type what it is.'));
    if (!v.d1.value || !v.d2.value) return bad.replaceChildren(say('error', 'Pick the days.'));
    const at = (d, t) => {
      const [y, m, x] = d.split('-').map(Number);
      const [hh, mm] = t.split(':').map(Number);
      return all.checked ? Date.UTC(y, m - 1, x) : new Date(y, m - 1, x, hh || 0, mm || 0).getTime();
    };
    const start = at(v.d1.value, v.t1.value);
    const end = at(v.d2.value, v.t2.value);
    if (end < start) return bad.replaceChildren(say('error', 'It ends before it starts.'));
    void send({ op: e ? 'set' : 'add', ...(e ? { id: e.id } : {}), title: v.title.value, start, end, allDay: all.checked, location: v.location.value, notes: v.notes.value });
  } }, h('div', { class: 'dlg-body' }, h('h2', { id: 'e-title-h' }, e ? 'Change the event' : 'Add an event'), f('What', 'title', { type: 'text', maxlength: 200, value: e?.title ?? '', autocomplete: 'off' }), h('label', { class: 'check', for: 'e-all' }, all, ' All day'),
    h('div', { class: 'form' }, f('First day', 'd1', { type: 'date', value: iso(from) }), t1), h('div', { class: 'form' }, f('Last day', 'd2', { type: 'date', value: iso(to) }), t2), f('Where', 'location', { type: 'text', maxlength: 300, value: e?.location ?? '', autocomplete: 'off' }), h('label', { class: 'field', for: 'e-notes' }, 'Notes', notes), bad),
  h('div', { class: 'dlg-foot' }, e ? h('button', { class: 'btn btn-danger', type: 'button', onclick: () => send({ op: 'remove', id: e.id }) }, 'Remove') : null, h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, 'Cancel'), h('button', { class: 'btn btn-primary', type: 'submit' }, 'Save')));
  dlg.append(form);
  document.body.append(dlg);
  dlg.addEventListener('close', () => dlg.remove());
  form.elements.d1.addEventListener('change', () => { if (form.elements.d2.value < form.elements.d1.value) form.elements.d2.value = form.elements.d1.value; });
  dlg.showModal();
  form.elements.title.focus();
}

let turn = 0;
async function load() {
  if (!token) return gone();
  const mine = ++turn;
  try {
    // a month either way of a calendar's month covers time zones; other things ignore it
    const d = await ask('GET', `?from=${month.getTime() - 2 * 86_400_000}&to=${next(1).getTime() + 2 * 86_400_000}`);
    if (mine !== turn) return;
    document.title = d.name;
    ({ note, list, calendar, bookmarks, sheet, card })[d.kind]?.(d);
  } catch (e) {
    if (e.status === 404) gone();
    else if (!main.childElementCount) main.replaceChildren(h('section', { class: 'card card-body' }, say('error', e.message), h('div', { class: 'actions' }, h('button', { class: 'btn', type: 'button', onclick: () => load() }, 'Try again'))));
    else fail(e);
  }
}
addEventListener('hashchange', () => location.reload());
void load();
