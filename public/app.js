// Plenty Connect web page. Plain JavaScript, no outside code. Every element is built with createElement, so
// names people type (phones, people, notes) are always shown as text and can never run as code.
import { qr } from './qr.js';
import { restockPage } from './restock.js';

// ------------------------------------------------------------------ little helpers
const $app = document.getElementById('app');
function h(tag, attrs = {}, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs ?? {})) {
    if (v == null || v === false) continue;
    if (k === 'class') el.className = v;
    else if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k === 'text') el.textContent = v;
    else el.setAttribute(k, v === true ? '' : v);
  }
  for (const kid of kids.flat()) if (kid != null && kid !== false) el.append(kid instanceof Node ? kid : document.createTextNode(String(kid)));
  return el;
}
const SVG = 'http://www.w3.org/2000/svg';
function icon(paths, { size = 20, stroke = 'currentColor', fill = 'none', label } = {}) {
  const s = document.createElementNS(SVG, 'svg');
  s.setAttribute('width', size);
  s.setAttribute('height', size);
  s.setAttribute('viewBox', '0 0 24 24');
  if (label) {
    s.setAttribute('role', 'img');
    s.setAttribute('aria-label', label);
  } else s.setAttribute('aria-hidden', 'true');
  for (const p of paths) {
    const el = document.createElementNS(SVG, p.c ? 'circle' : 'path');
    if (p.c) {
      el.setAttribute('cx', p.c[0]);
      el.setAttribute('cy', p.c[1]);
      el.setAttribute('r', p.c[2]);
    } else el.setAttribute('d', p);
    el.setAttribute('fill', p.c && p.fill ? p.fill : fill);
    el.setAttribute('stroke', p.c && p.fill ? 'none' : stroke);
    el.setAttribute('stroke-width', '2');
    el.setAttribute('stroke-linecap', 'round');
    el.setAttribute('stroke-linejoin', 'round');
    s.append(el);
  }
  return s;
}
const I = {
  lock: ['M5 11h14v10H5z', 'M8 11V8a4 4 0 0 1 8 0v3'],
  plus: ['M12 5v14M5 12h14'],
  down: ['M12 4v11M7 10l5 5 5-5M5 20h14'],
  phone: ['M7 3h10v18H7z', 'M11 18h2'],
  user: [{ c: [12, 8, 4] }, 'M4 21c0-4 4-6 8-6s8 2 8 6'],
  edit: ['M4 20h4L19 9l-4-4L4 16z'],
  menu: ['M4 6h16M4 12h16M4 18h16'],
  chevron: ['M6 9l6 6 6-6'],
  more: [{ c: [5, 12, 1.4, 1], fill: 'currentColor' }, { c: [12, 12, 1.4, 1], fill: 'currentColor' }, { c: [19, 12, 1.4, 1], fill: 'currentColor' }],
  link: ['M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1', 'M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1'],
  search: [{ c: [11, 11, 6] }, 'M20 20l-4.3-4.3'],
  file: ['M6 3h8l4 4v14H6z', 'M14 3v4h4'],
  home: ['M3 11l9-8 9 8v10h-6v-7H9v7H3z'],
  people: [{ c: [9, 8, 4] }, 'M2 21c0-4 3-6 7-6s7 2 7 6', 'M17 4.5a4 4 0 0 1 0 7', 'M19 15.5c2 .8 3 2.5 3 5.5'],
  house: ['M4 10l8-6 8 6v10H4z', 'M12 20v-6M9 14h6'],
  bin: ['M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13'],
  save: ['M4 3h16v5H4zM5 8h14v12a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1zM10 12h4'],
  cog: ['M9.72 5.38L10.33 2.55L13.67 2.55L14.28 5.38L16.59 6.72L19.35 5.83L21.02 8.72L18.87 10.66L18.87 13.34L21.02 15.28L19.35 18.17L16.59 17.28L14.28 18.62L13.67 21.45L10.33 21.45L9.72 18.62L7.41 17.28L4.65 18.17L2.98 15.28L5.13 13.34L5.13 10.66L2.98 8.72L4.65 5.83L7.41 6.72Z', { c: [12, 12, 3] }],
  grid: ['M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4z', 'M17 14v6M14 17h6'],
  back: ['M15 6l-6 6 6 6'],
  next: ['M9 6l6 6-6 6'],
  // 0.30: the phone app's shapes (Plenty Core's and Plenty Connect's own icons)
  tabHome: ['M4 11l8-7 8 7v9a1 1 0 0 1-1 1h-5v-6h-4v6H5a1 1 0 0 1-1-1z'],
  tabApps: ['M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z'],
  tabPeople: ['M9 11a4 4 0 1 0 0-8a4 4 0 1 0 0 8zM2 21v-1a6 6 0 0 1 12 0v1M16 3.5a4 4 0 0 1 0 7M22 21v-1a6 6 0 0 0-4-5.6'],
  tabServer: ['M4 3h16a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM4 13h16a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-6a1 1 0 0 1 1-1zM7 7h.01M7 17h.01'],
  gear: ['M9.72 5.38L10.33 2.55L13.67 2.55L14.28 5.38L16.59 6.72L19.35 5.83L21.02 8.72L18.87 10.66L18.87 13.34L21.02 15.28L19.35 18.17L16.59 17.28L14.28 18.62L13.67 21.45L10.33 21.45L9.72 18.62L7.41 17.28L4.65 18.17L2.98 15.28L5.13 13.34L5.13 10.66L2.98 8.72L4.65 5.83L7.41 6.72Z', { c: [12, 12, 3] }],
  box: ['M4 3h16v5H4zM5 8h14v12a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1zM10 12h4'],
  device: ['M8 2h8a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2zM11 18h2'],
  dots: [{ c: [12, 5, 1.6, 1], fill: 'currentColor' }, { c: [12, 12, 1.6, 1], fill: 'currentColor' }, { c: [12, 19, 1.6, 1], fill: 'currentColor' }],
  refresh: ['M20 11a8 8 0 1 0-2.3 5.7', 'M20 4v7h-7'],
  close: ['M6 6l12 12M18 6L6 18'],
  activity: ['M3 12h4l3-8 4 16 3-8h4'],
};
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
const ago = (ms) => {
  if (!ms) return 'never';
  const s = Math.round((Date.now() - ms) / 1000);
  if (s < 60) return 'just now';
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  if (s < 86400) return `${Math.round(s / 3600)} hr ago`;
  if (s < 2 * 86400) return 'yesterday';
  return au(ms, { year: new Date(ms).getFullYear() !== new Date().getFullYear() });
};
const size = (n) => (n < 1024 * 1024 ? `${Math.max(1, Math.round(n / 1024))} KB` : n < 1024 ** 3 ? `${(n / 1024 / 1024).toFixed(1)} MB` : `${(n / 1024 ** 3).toFixed(2)} GB`);
// The app keys phones send (the last part of each app's ID, org.plentysoftware.<key>), as people know the apps.
const APP_NAMES = {
  talk: 'Plenty Talk', phone: 'Plenty Phone', messages: 'Plenty Messages', contacts: 'Plenty Contacts', calendar: 'Plenty Calendar',
  notes: 'Plenty Notes', todo: 'Plenty To Do', connect: 'Plenty Connect', clock: 'Plenty Clock', recorder: 'Plenty Voice Recorder',
  wallet: 'Plenty Wallet', music: 'Plenty Music', recipes: 'Plenty Recipes', files: 'Plenty Files', maps: 'Plenty Maps',
  warranty: 'Plenty Warranty', gallery: 'Plenty Gallery', plants: 'Plenty Plants', weather: 'Plenty Weather', mail: 'Plenty Mail',
  calculator: 'Plenty Calculator', budget: 'Plenty Budget', pricetracker: 'Plenty Price Tracker', restock: 'Restock',
  littlejoey: 'Little Joey', codescanner: 'Plenty Code Scanner', bookmarks: 'Plenty Bookmarks', news: 'Plenty News',
  health: 'Plenty Health', find: 'Plenty Find', refuel: 'Plenty Refuel',
};
// Restock's phones join with their package name (org.plentysoftware.restock)
const appName = (k) => APP_NAMES[k?.replace(/^org\.plentysoftware\./, '')] ?? k ?? 'An app';
const COLL_FILE = { weather: '.zip of places and settings', alarms: '.json file', contacts: '.vcf file', calls: 'Spreadsheet (.csv)', messages: '.json file', calendars: '.json file', events: '.ics file', notes: 'Markdown files (.zip)', todo: 'Spreadsheet (.csv)', places: '.json file', tracks: '.json file', settings: '.json file', recordings: '.zip of the audio', wallet: '.zip with photos and passes', recipes: '.zip with photos', mealplan: '.json file', warranties: '.zip with receipts and a spreadsheet', photoshares: '.json file', plants: '.zip with photos', planthomes: '.json file', budget: '.json file', pricetracker: '.json file Price Tracker can restore', codes: '.zip with pictures' };

// ------------------------------------------------------------------ accessibility and look (this browser only)
const PREF_KEY = 'plenty-connect-look';
const prefs = (() => {
  try {
    return JSON.parse(localStorage.getItem(PREF_KEY)) ?? {};
  } catch {
    return {};
  }
})();
/** Accent choices: [key, name]. Each has its fill and its shade for text on dark in app.css ([data-accent]). */
const ACCENTS = [['green', 'Plenty green'], ['blue', 'Blue'], ['purple', 'Purple'], ['teal', 'Teal'], ['orange', 'Orange']];
function applyPrefs() {
  const r = document.documentElement;
  if (prefs.accent && prefs.accent !== 'green') r.dataset.accent = prefs.accent;
  else delete r.dataset.accent;
  r.style.setProperty('--scale', String(prefs.scale ?? 1));
  if (prefs.theme && prefs.theme !== 'system') r.dataset.theme = prefs.theme;
  else delete r.dataset.theme;
  r.dataset.bold = prefs.bold ? 'on' : 'off';
  r.dataset.contrast = prefs.contrast ? 'high' : 'normal';
  r.dataset.motion = prefs.motion === false ? 'off' : 'on';
}
function savePrefs() {
  try {
    localStorage.setItem(PREF_KEY, JSON.stringify(prefs));
  } catch {
    /* private browsing: the choice lasts until the page closes */
  }
  applyPrefs();
}
applyPrefs();

// ------------------------------------------------------------------ talking to the server
/**
 * 0.35.0: the thin loading bar at the top of the page, for anything that takes more than a moment (about 300 ms),
 * in place of scattered "Loading…" lines. Counted, so overlapping requests keep it up until the last one ends.
 */
const loadBar = { n: 0, el: null };
function barOn() {
  loadBar.n += 1;
  if (!loadBar.el) {
    loadBar.el = h('div', { class: 'loadbar', role: 'progressbar', 'aria-label': 'Loading' });
    document.body.append(loadBar.el);
  }
  loadBar.el.hidden = false;
}
function barOff() {
  loadBar.n = Math.max(0, loadBar.n - 1);
  if (!loadBar.n && loadBar.el) loadBar.el.hidden = true;
}
async function api(method, path, body) {
  let shown = false;
  const slow = setTimeout(() => { shown = true; barOn(); }, 300);
  try {
    return await apiCall(method, path, body);
  } finally {
    clearTimeout(slow);
    if (shown) barOff();
  }
}
async function apiCall(method, path, body) {
  const r = await fetch(path, { method, credentials: 'same-origin', headers: body ? { 'Content-Type': 'application/json' } : {}, body: body ? JSON.stringify(body) : undefined });
  let out = null;
  try {
    out = await r.json();
  } catch {
    out = null;
  }
  if (!r.ok) {
    const e = new Error(out?.message ?? 'The server didn\'t answer properly. Check it is running.');
    e.status = r.status;
    e.code = out?.error;
    throw e;
  }
  return out;
}

const state = { about: null, overview: null };
/** The pages that aren't an app's: [key, name, icon]. Apps have their own page each, under their key (#notes). */
const SERVER_PAGES = [['users', 'People and devices', 'people'], ['home-assistant', 'Home Assistant', 'house'], ['download', 'Download data', 'down'], ['deleted', 'Recently deleted', 'bin'], ['backups', 'Backups', 'save'], ['activity', 'Activity', 'activity'], ['settings', 'Settings', 'cog']];
/** Where the old addresses went (0.30: More apps is the Apps page; People and Server have their own). */
const MOVED = { phones: 'users', overview: 'home', calls: 'talk', messages: 'talk', contacts: 'talk', calendars: 'calendar', recordings: 'recorder', warranties: 'warranty', more: 'apps' };
/** The rail's four tabs and the pages each holds (0.30, layout C: the phone app's tabs). */
const TABS = [['home', 'Home', 'tabHome'], ['apps', 'Apps', 'tabApps'], ['people', 'People', 'tabPeople'], ['server', 'Server', 'tabServer']];
const SERVER_TAB = [['home-assistant', 'Home Assistant', 'house'], ['deleted', 'Recently deleted', 'bin'], ['backups', 'Backups', 'box'], ['download', 'Download data', 'down'], ['activity', 'Activity', 'activity']];
const apps = () => state.overview?.apps ?? [];
const hashNow = () => location.hash.replace(/^#\/?/, '').split('?')[0];
/** The person a #person=<id> address is for. */
const personNow = () => (hashNow().startsWith('person=') ? decodeURIComponent(hashNow().slice(7)) : null);
const pageNow = () => {
  const t = hashNow();
  if (t.startsWith('person=')) return 'person';
  const k = MOVED[t] ?? t;
  return ['apps', 'people', 'server'].includes(k) || SERVER_PAGES.some(([x]) => x === k) || apps().some((a) => a.key === k) ? k : 'home';
};
/** Which of the rail's tabs a page is under ('settings' for the cog). */
const tabOf = (k) => (k === 'settings' ? 'settings' : k === 'home' ? 'home' : k === 'apps' || apps().some((a) => a.key === k) ? 'apps' : ['people', 'users', 'person'].includes(k) ? 'people' : 'server');
const appIcon = (key, px = 28) => h('img', { class: 'app-icon', src: `/icons/${key}.svg`, alt: '', width: px, height: px });
const initial = (name, big = false) => h('span', { class: `initial${big ? ' big' : ''}`, 'aria-hidden': 'true' }, (name ?? '?').trim().charAt(0).toUpperCase() || '?');
/** A page's top: its icon, name, a line under it, and its main button (and ⋮). */
const pageHead = (title, sub, right = null, pic = null) => h('header', { class: 'page-head' }, pic, h('div', { class: 'grow' }, h('h1', {}, title), sub ? h('p', { class: 'muted' }, sub) : null), right);
/** ⋮ in a page head: the page's other actions in a menu (red for the dangerous one, always behind a dialog). */
function headMenu(forWhat, items) {
  const m = moreMenu(forWhat, items);
  const btn = m.querySelector('button');
  btn.className = 'icon-btn';
  btn.replaceChildren(icon(I.dots, { size: 22 }), h('span', { class: 'sr' }, `More options for ${forWhat}`));
  return m;
}
const headActions = (...kids) => h('div', { class: 'head-more' }, kids);

/** The second column: Apps (On, then Off), People (Everyone, then each person), Server (its four pages). */
function column(tab, now) {
  const o = state.overview;
  const row = (href, label, pic, current, extra = null, cls = '') => h('a', { class: `col-row${cls}`, href, 'aria-current': current ? 'page' : null }, pic, h('span', { class: 'grow' }, label), extra);
  if (tab === 'apps') {
    const on = apps().filter((a) => a.on);
    const off = apps().filter((a) => !a.on);
    return h('nav', { class: 'column', 'aria-label': 'Apps' }, h('h2', {}, 'Apps'),
      h('p', { class: 'column-line' }, `${on.length} of ${apps().length} on`),
      h('h3', { class: 'label' }, `On · ${on.length} of ${apps().length}`),
      on.map((a) => row(`#${a.key}`, a.name, appIcon(a.key, 24), now === a.key)),
      off.length ? h('h3', { class: 'label' }, 'Off') : null,
      off.map((a) => row(`#${a.key}`, a.name, appIcon(a.key, 24), now === a.key, a.wanted ? h('span', { class: 'asking' }, 'Asking') : null, a.wanted ? '' : ' off')));
  }
  if (tab === 'people') {
    const people = o.users ?? [];
    const devices = people.reduce((n, u) => n + u.devices.length, 0);
    const pid = personNow();
    return h('nav', { class: 'column', 'aria-label': 'People' }, h('h2', {}, o.house ?? 'People'),
      h('p', { class: 'column-line' }, `${plural(people.length, 'person', 'people')}, ${plural(devices, 'device')}`),
      row('#users', 'Everyone', icon(I.tabPeople, { size: 22 }), now === 'users' || now === 'people'),
      h('h3', { class: 'label' }, 'People'),
      people.map((p) => row(`#person=${encodeURIComponent(p.id)}`, p.id === o.me?.id ? `${p.name} (you)` : p.name, initial(p.name), pid === p.id, p.admin ? h('span', { class: 'side-note' }, 'Admin') : null)));
  }
  if (tab === 'server') {
    const enc = location.protocol === 'https:' ? 'encrypted' : 'encrypted storage';
    return h('nav', { class: 'column', 'aria-label': 'Server' }, h('h2', {}, 'Server'),
      h('p', { class: 'column-line' }, `Plenty Connect ${o.version ?? ''} · ${enc}`),
      SERVER_TAB.map(([k, l, i]) => row(`#${k}`, l, icon(I[i], { size: 22 }), now === k || (now === 'server' && k === 'home-assistant'))));
  }
  return null;
}

function shell(content) {
  const now = pageNow();
  const o = state.overview;
  const tab = tabOf(now);
  const appNow = apps().find((a) => a.key === now);
  const person = now === 'person' ? (o.users ?? []).find((u) => u.id === personNow()) : null;
  const label = appNow?.name ?? person?.name ?? (now === 'apps' ? 'Apps' : now === 'people' ? 'People' : now === 'server' ? 'Server' : SERVER_PAGES.find(([k]) => k === now)?.[1]) ?? 'Home';
  const tabLink = ([k, l, i], cls = 'rail-tab') => h('a', { class: cls, href: `#${k}`, 'aria-current': tab === k ? 'page' : null }, h('span', { class: 'pill' }, icon(I[i], { size: 22 })), h('span', {}, l));
  const enc = location.protocol === 'https:' ? 'Encrypted' : 'Encrypted storage';
  const rail = h('nav', { class: 'rail', 'aria-label': 'Sections' },
    h('img', { class: 'app-icon rail-logo', src: '/icons/connect.svg', alt: 'Plenty Connect', width: 44, height: 44 }),
    TABS.map((t) => tabLink(t)),
    h('div', { class: 'rail-foot' },
      h('a', { class: 'rail-cog', href: '#settings', title: 'Settings', 'aria-current': tab === 'settings' ? 'page' : null }, icon(I.gear, { size: 24, label: 'Settings' })),
      h('span', { class: 'rail-lock', title: enc }, icon(I.lock, { size: 16, label: enc }))));
  const col = column(tab, now);
  // on a phone the column is its own list page: chosen when an item of it is open
  const chosen = !['apps', 'people', 'server'].includes(now);
  const back = col && chosen ? h('a', { href: `#${tab}`, 'aria-label': 'Back' }, icon(I.back, { size: 24 })) : null;
  const topbar = h('header', { class: 'topbar' }, back ?? h('img', { class: 'app-icon', src: '/icons/connect.svg', alt: '', width: 32, height: 32 }),
    h('div', { class: 'grow' }, h('strong', {}, label), h('span', {}, o?.house ?? '')),
    h('a', { href: '#settings', 'aria-label': 'Settings' }, icon(I.gear, { size: 22 })));
  const bottombar = h('nav', { class: 'bottombar', 'aria-label': 'Sections' }, TABS.map((t) => tabLink(t)));
  const parts = [content].flat().filter(Boolean);
  const hasHead = parts[0]?.classList?.contains('page-head');
  const main = h('main', { id: 'main', tabindex: '-1', class: 'fade' }, hasHead ? null : pageHead(label), parts);
  $app.replaceChildren(h('div', { class: 'frame', 'data-column': col ? 'list' : 'none', 'data-chosen': String(chosen) }, rail, topbar, col, main, bottombar));
  document.title = `${label} · Plenty Connect`;
}

function card(title, body, { sub, right } = {}) {
  return h('section', { class: 'card' },
    h('div', { class: 'card-head' }, h('div', {}, h('h2', {}, title), sub ? h('p', {}, sub) : null), right ?? null),
    body);
}
function stat(label, big, sub) {
  return h('div', { class: 'card stat' }, h('span', { class: 'label' }, label), h('span', { class: 'big' }, big), sub ? h('span', { class: 'sub' }, sub) : null);
}
function message(kind, text) {
  return h('p', { class: kind, role: kind === 'error' ? 'alert' : 'status' }, text);
}
const plural = (n, one, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

// ------------------------------------------------------------------ text boxes, with their errors right next to them
let seq = 0;
const uid = (base) => `${base}-${++seq}`;
// keys and tokens: never the place for the passphrase a browser keeps, and not worth offering to save
const SECRET = { autocomplete: 'new-password', 'data-1p-ignore': 'true', 'data-lpignore': 'true', 'data-bwignore': 'true', 'data-form-type': 'other' };
// addresses: typed as they are, no capitals or spelling fixes
const ADDRESS = { autocomplete: 'off', inputmode: 'url', autocapitalize: 'off', spellcheck: 'false' };
/**
 * A labelled text box. Ids are made unique (two forms on one tab can both have a "key"). kind: 'secret' for API keys
 * and tokens, 'address' for web addresses. maxlength matches what the server takes.
 */
const field = (label, name, { type = 'text', hint, autocomplete, value, maxlength, placeholder, kind, id, required, ...more } = {}) => {
  const fid = id ?? uid(`f-${name}`);
  const extra = kind === 'secret' ? SECRET : kind === 'address' ? ADDRESS : {};
  return h('label', { class: 'field', for: fid }, label,
    h('input', { id: fid, name, type: kind === 'secret' ? 'password' : type, autocomplete, value, maxlength, placeholder, required, ...extra, ...more, 'aria-describedby': hint ? `${fid}-hint` : null }),
    hint ? h('span', { class: 'hint', id: `${fid}-hint` }, hint) : null);
};
/** Marks one box wrong, with the reason under it (read out with the box), and moves to it. */
function fieldError(input, text, { focus = true } = {}) {
  const wrap = input.closest('.field') ?? input.parentElement;
  let e = wrap.querySelector(':scope > .field-error');
  if (!e) {
    e = h('span', { class: 'field-error', id: `${input.id || uid('f')}-err`, role: 'alert' });
    input.after(e);
  }
  e.textContent = text;
  input.setAttribute('aria-invalid', 'true');
  if (!input.dataset.desc) input.dataset.desc = input.getAttribute('aria-describedby') ?? '';
  input.setAttribute('aria-describedby', `${e.id} ${input.dataset.desc}`.trim());
  if (!focus) return;
  input.focus();
  input.scrollIntoView?.({ block: 'center' });
}
function clearErrors(form) {
  for (const e of form.querySelectorAll('.field-error')) e.remove();
  for (const i of form.querySelectorAll('[aria-invalid]')) {
    i.removeAttribute('aria-invalid');
    if (i.dataset.desc != null) {
      if (i.dataset.desc) i.setAttribute('aria-describedby', i.dataset.desc);
      else i.removeAttribute('aria-describedby');
      delete i.dataset.desc;
    }
  }
}
/** Shows the server's answer by the box it's about (map: the server's error code → the box's name), else in `box`. */
function showError(form, box, ex, map = {}) {
  const name = map[ex.code] ?? ex.code;
  const input = name && form.querySelector(`[name="${name}"]`);
  if (input) {
    box?.replaceChildren();
    fieldError(input, ex.message);
  } else if (box) {
    box.replaceChildren(message('error', ex.message));
    box.scrollIntoView?.({ block: 'nearest' });
  }
}
/** How strong a new passphrase is, in words. */
function passStrength(p) {
  const len = p.trim().length;
  if (!len) return ['', 'At least 12 characters. A few random words works well.'];
  if (len < 12) return ['weak', `Too short: ${len} of at least 12 characters.`];
  const words = p.trim().split(/\s+/).length;
  const kinds = [/[a-z]/, /[A-Z]/, /[0-9]/, /[^A-Za-z0-9\s]/].filter((r) => r.test(p)).length;
  const score = (len >= 16) + (len >= 22) + (words >= 4) + (kinds >= 3);
  return score >= 2 ? ['strong', 'Strong.'] : ['ok', 'Good enough. Longer, or another word or two, is stronger.'];
}
/** A new passphrase box with a strength line under it; check() says what's wrong, or null. */
function newPassField(label, name = 'passphrase', hint = 'At least 12 characters. A few random words works well.') {
  const f = field(label, name, { type: 'password', autocomplete: 'new-password', maxlength: 200, hint });
  const input = f.querySelector('input');
  const hintEl = f.querySelector('.hint');
  const meter = h('span', { class: 'meter', 'aria-hidden': 'true' }, h('span'), h('span'), h('span'));
  f.insertBefore(meter, hintEl);
  const first = hintEl.textContent;
  input.addEventListener('input', () => {
    const [lvl, words] = passStrength(input.value);
    meter.dataset.level = lvl;
    hintEl.textContent = words ?? first;
  });
  f.check = () => (input.value.trim().length < 12 ? 'Use at least 12 characters. A few random words works well, like "bin night kettle reef".' : null);
  return f;
}

// ------------------------------------------------------------------ the page's own dialogs (never the browser's)
/** A dialog with a title, a body and a footer that stays at the bottom: Cancel on the left, the main button on the right. */
function modal(title, { wide = false, form = false } = {}) {
  const tid = uid('dlg');
  const dlg = h('dialog', { 'aria-labelledby': tid, class: wide ? 'wide' : null });
  const body = h('div', { class: 'dlg-body' }, h('h2', { id: tid }, title));
  const foot = h('div', { class: 'dlg-foot' });
  const box = h(form ? 'form' : 'div', { class: 'dlg-box', novalidate: form ? true : null }, body, foot);
  dlg.append(box);
  document.body.append(dlg);
  dlg.addEventListener('close', () => dlg.remove());
  return { dlg, body, foot, box };
}
/**
 * 0.35.0: every dialog closes with a click outside it (a <dialog> ignores one by itself). One with something typed in
 * it asks "Discard changes?" first, so a stray click loses nothing.
 */
document.addEventListener('input', (e) => {
  const d = e.target?.closest?.('dialog');
  if (d) d.dataset.dirty = '1';
});
document.addEventListener('click', async (e) => {
  const d = e.target;
  if (!(d instanceof HTMLDialogElement) || !d.open || d.dataset.stay === '1') return;
  const r = d.getBoundingClientRect();
  if (e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom) return;
  if (d.dataset.dirty === '1' && !await confirmDialog('Discard changes?', 'What you typed here isn\'t saved yet.', { ok: 'Discard', danger: true })) return;
  d.close();
});
const cancelButton = (dlg, label = 'Cancel') => h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, label);
/** Are you sure? Resolves true for the main button, false for Cancel or Escape. */
function confirmDialog(title, text, { ok = 'OK', danger = false } = {}) {
  const { dlg, body, foot } = modal(title);
  if (text) body.append(h('p', {}, text));
  let yes = false;
  const go = h('button', { class: `btn ${danger ? 'btn-danger-solid' : 'btn-primary'}`, type: 'button', onclick: () => { yes = true; dlg.close(); } }, ok);
  const no = cancelButton(dlg);
  foot.append(no, go);
  return new Promise((resolve) => {
    dlg.addEventListener('close', () => resolve(yes));
    dlg.showModal();
    (danger ? no : go).focus();
  });
}
/** Something went wrong, or something to know: one OK button. */
function noticeDialog(title, text) {
  const { dlg, body, foot } = modal(title);
  body.append(h('p', {}, text));
  const ok = h('button', { class: 'btn btn-primary', type: 'button', onclick: () => dlg.close() }, 'OK');
  foot.append(ok);
  return new Promise((resolve) => {
    dlg.addEventListener('close', () => resolve());
    dlg.showModal();
    ok.focus();
  });
}
/**
 * Asks for one thing (a name): save(value) does it; if it throws, the reason shows under the box and the dialog stays.
 * Map the server's error code to 'value' with `codes`.
 */
function askDialog(title, label, { value = '', hint, ok = 'Save', maxlength = 60, empty = 'Type a name.', save, codes = ['name'] }) {
  const { dlg, body, foot, box } = modal(title, { form: true });
  const f = field(label, 'value', { value, hint, maxlength, autocomplete: 'off' });
  const input = f.querySelector('input');
  const err = h('div');
  body.append(f, err);
  foot.append(cancelButton(dlg), h('button', { class: 'btn btn-primary', type: 'submit' }, ok));
  box.addEventListener('submit', async (e) => {
    e.preventDefault();
    clearErrors(box);
    err.replaceChildren();
    const v = input.value.trim();
    if (!v) return fieldError(input, empty);
    const btn = box.querySelector('button[type=submit]');
    btn.disabled = true;
    try {
      await save(v);
      dlg.close();
    } catch (ex) {
      if (codes.includes(ex.code)) fieldError(input, ex.message);
      else err.replaceChildren(message('error', ex.message));
    } finally {
      btn.disabled = false;
    }
  });
  dlg.showModal();
  input.focus();
  input.select();
}
/** A new passphrase for another admin: typed twice, hidden, with how strong it is. */
function passphraseDialog(p) {
  const { dlg, body, foot, box } = modal(`Set a passphrase for ${p.name}`, { form: true });
  const pass = newPassField('New passphrase');
  const again = field('Type it again', 'again', { type: 'password', autocomplete: 'new-password', maxlength: 200 });
  const show = h('input', { type: 'checkbox', id: uid('show') });
  const err = h('div');
  body.append(h('p', { class: 'muted' }, `${p.name} signs in to this page with their name and this. Tell them in person, not by text or email.`),
    pass, again, h('label', { class: 'check', for: show.id }, show, ' Show what I typed'), err);
  show.addEventListener('change', () => { for (const i of box.querySelectorAll('input[type=password], input.shown')) { i.type = show.checked ? 'text' : 'password'; i.classList.toggle('shown', show.checked); } });
  foot.append(cancelButton(dlg), h('button', { class: 'btn btn-primary', type: 'submit' }, 'Set passphrase'));
  box.addEventListener('submit', async (e) => {
    e.preventDefault();
    clearErrors(box);
    err.replaceChildren();
    const a = box.elements.passphrase;
    const b = box.elements.again;
    const problem = pass.check();
    if (problem) return fieldError(a, problem);
    if (a.value !== b.value) return fieldError(b, 'These don\'t match. Type the same passphrase twice.');
    try {
      await api('PATCH', `/api/v1/web/people/${p.id}`, { passphrase: a.value });
      dlg.close();
      await refresh();
    } catch (ex) {
      showError(box, err, ex);
    }
  });
  dlg.showModal();
  box.elements.passphrase.focus();
}

// ------------------------------------------------------------------ first visit: set up, or sign in
/** The top of a page before sign-in: the icon, a small line, the title, a line under it (handover §7.4). */
const welcomeHead = (small, title, intro) => h('header', { class: 'welcome-head' }, h('img', { class: 'app-icon', src: '/icons/connect.svg', alt: '', width: 56, height: 56 }),
  h('p', { class: 'small-line' }, small), h('h1', {}, title), intro ? h('p', { class: 'muted' }, intro) : null);
function welcome(title, intro, fields, button, submit, codes = {}, small = 'Plenty Connect') {
  const err = h('div');
  const form = h('form', { class: 'card-body', novalidate: true },
    fields, err, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, button)));
  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    err.replaceChildren();
    clearErrors(form);
    const btn = form.querySelector('button[type=submit]');
    btn.disabled = true;
    try {
      await submit(form);
      await start();
    } catch (ex) {
      err.replaceChildren(message('error', ex.message));
      const name = codes[ex.code] ?? ex.code;
      const bad = name && form.querySelector(`[name="${name}"]`);
      if (bad) {
        bad.setAttribute('aria-invalid', 'true');
        bad.focus();
      }
    } finally {
      btn.disabled = false;
    }
  });
  $app.replaceChildren(h('main', { id: 'main', class: 'welcome fade' }, welcomeHead(small, title, intro), h('section', { class: 'card' }, form)));
  form.querySelector('input')?.focus();
}

async function setupPage() {
  const first = {};
  let list = [];
  try {
    list = (await api('GET', '/api/v1/apps')).apps;
  } catch {
    list = [];
  }
  const one = () => {
    welcomeStep('Your household', 'Everything stays on this server. No ads, no account with us.',
      [field('Setup code', 'setupCode', { autocomplete: 'off', value: first.setupCode, autocapitalize: 'characters', spellcheck: 'false', hint: 'From the server\'s log: in Dockge, open the container and look for "setup code". It keeps anyone else from claiming your server first.' }),
        field('Household name', 'houseName', { autocomplete: 'off', value: first.houseName, maxlength: 60, placeholder: 'Home', hint: 'Shown on every phone, like "The Plentys". Left empty, it\'s "Home".' }),
        field('Your name', 'yourName', { autocomplete: 'name', value: first.yourName, maxlength: 60 }),
        field('Region', 'region', { autocomplete: 'off', value: first.region ?? guessRegion(), maxlength: 200, placeholder: 'AU', hint: 'Where the household is: a two-letter country code like AU, or a part of one like AU-QLD; several with commas. Maps and scam lists are fetched for it. You can change it later in Settings.' }),
        newPassField('Your passphrase', 'passphrase', 'At least 12 characters. A few random words works well. You sign in to this page with your name and this. You can make other people admins later, each with their own.')],
      'Next', 'Set up Plenty Connect · step 1 of 2', (f) => {
        if (!f.setupCode.value.trim()) return fieldError(f.setupCode, 'Type the setup code.');
        if (!f.yourName.value.trim()) return fieldError(f.yourName, 'Type your name.');
        const bad = f.passphrase.closest('.field').check?.();
        if (bad) return fieldError(f.passphrase, bad);
        const region = f.region.value.split(',').map((x) => x.trim().toUpperCase()).filter(Boolean);
        if (region.some((x) => !/^[A-Z]{2}(-[A-Z0-9]{1,3})?$/.test(x))) return fieldError(f.region, 'Use two-letter country codes, like AU, or a part of one, like AU-QLD.');
        Object.assign(first, { setupCode: f.setupCode.value, houseName: f.houseName.value.trim(), yourName: f.yourName.value, passphrase: f.passphrase.value, region: f.region.value, regionList: region });
        two();
      });
    // 0.36.3 (K3): a household whose server was lost brings its copy back from a friend's Plenty Connect instead
    document.querySelector('main form')?.append(h('p', { class: 'muted forgot' }, h('a', { href: '#', onclick: (e) => {
      e.preventDefault();
      friendRestorePage();
    } }, 'Bring back from a friend\'s copy')));
  };
  const two = () => {
    const on = new Set();
    const words = () => (on.size ? `${plural(on.size, 'app')} on` : 'None ticked yet');
    const count = h('span', { class: 'muted', role: 'status' }, words());
    const err = h('div');
    const go = h('button', { class: 'btn btn-primary', type: 'button', onclick: async () => {
      go.disabled = true;
      err.replaceChildren();
      try {
        const body = { setupCode: first.setupCode, houseName: first.houseName || undefined, yourName: first.yourName, passphrase: first.passphrase, apps: [...on] };
        if (first.regionList?.length) body.region = first.regionList;
        const made = await api('POST', '/api/v1/setup', body);
        // 0.36.0 (SEC-03): the data key was made apart from the data folder: say where, and to keep a copy
        if (made.dataKey) await noticeDialog('Keep a copy of the data key', `It's in ${made.dataKey} on the server, apart from the data folder. Copy it somewhere safe (a password manager is good): without it nobody can read the data or its backups, you included.`);
        await start();
      } catch (ex) {
        go.disabled = false;
        err.replaceChildren(message('error', ex.message));
        if (['setup-code', 'setupCode', 'name', 'passphrase', 'region'].includes(ex.code)) err.append(h('button', { class: 'btn', type: 'button', onclick: one }, 'Go back and change it'));
      }
    } }, 'Finish');
    const picks = list.map((a) => {
      const id = uid('pick');
      const sw = switchBtn(id, false, () => {
        if (!on.delete(a.key)) on.add(a.key);
        sw.setAttribute('aria-checked', String(on.has(a.key)));
        const word = sw.querySelector('.switch-word');
        if (word) word.textContent = on.has(a.key) ? 'On' : 'Off';
        card.classList.toggle('on', on.has(a.key));
        count.textContent = words();
      });
      const card = h('div', { class: 'pick-app' }, appIcon(a.key, 40), h('span', { class: 'grow', id }, a.name), sw);
      return card;
    });
    $app.replaceChildren(h('main', { id: 'main', class: 'welcome wide fade', tabindex: '-1' },
      welcomeHead('Set up Plenty Connect · step 2 of 2', 'Which apps should sync?', 'Tick the apps your household uses. Any you leave unticked switch on by themselves the first time a phone syncs them; you can turn any app off under Apps. Plenty Connect itself is always on.'),
      h('div', { class: 'pick-apps' }, picks), err, h('div', { class: 'bar' }, h('span', { class: 'grow' }, count), h('button', { class: 'btn', type: 'button', onclick: one }, 'Back'), go)));
    document.getElementById('main').focus();
  };
  one();
}
/**
 * 0.36.3 (K3): a new server takes the household's copy back from a friend's Plenty Connect: the friend's address,
 * the hand-back code their admin made, this server's setup code and the old server's data key. It comes back whole
 * (people, phones, passphrases, keys) at the next start.
 */
function friendRestorePage() {
  welcomeStep('Bring back from a friend\'s copy', 'For a server that was lost. Your friend\'s admin taps Hand back their copy on their server and gives you a code. Your copy comes back whole: people, phones, things and passphrases.',
    [field('Setup code', 'setupCode', { autocomplete: 'off', autocapitalize: 'characters', spellcheck: 'false', hint: 'This new server\'s, from its log: in Dockge, open the container and look for "setup code".' }),
      field('Your friend\'s away address', 'address', { autocomplete: 'off', spellcheck: 'false', placeholder: 'https://', maxlength: 300 }),
      field('Hand-back code', 'code', { autocomplete: 'off', autocapitalize: 'characters', spellcheck: 'false', hint: 'From your friend\'s admin. It works once, for 24 hours.' }),
      field('Your data key', 'dataKey', { autocomplete: 'off', spellcheck: 'false', maxlength: 100, hint: 'The old server\'s: 43 letters and digits, from its plenty-data-key file or keys.json. Without it nobody can open the copy, your friend included.' })],
    'Bring it back', 'Set up Plenty Connect', async (f) => {
      for (const k of ['setupCode', 'address', 'code', 'dataKey']) if (!f[k].value.trim()) return fieldError(f[k], 'Fill this in.');
      const btn = f.querySelector('button[type=submit]');
      btn.disabled = true;
      try {
        await api('POST', '/api/v1/setup/from-friend', { setupCode: f.setupCode.value, address: f.address.value.trim(), code: f.code.value, dataKey: f.dataKey.value.trim() });
        friendRestoreProgress();
      } catch (ex) {
        btn.disabled = false;
        const box = { setupCode: f.setupCode, address: f.address, code: f.code, dataKey: f.dataKey }[ex.code];
        if (box) return fieldError(box, ex.message);
        f.append(message('error', ex.message));
      }
    });
  document.querySelector('main form')?.append(h('p', { class: 'muted forgot' }, h('a', { href: '#', onclick: (e) => {
    e.preventDefault();
    setupPage();
  } }, 'Set up a new household instead')));
}
/** How the copy coming back from a friend is going, every few seconds, until the server starts again with it. */
function friendRestoreProgress() {
  const line = h('p', { role: 'status' }, 'Fetching your copy…');
  $app.replaceChildren(h('main', { id: 'main', class: 'welcome fade' }, welcomeHead('Set up Plenty Connect', 'Bringing your copy back', 'Leave this page open. It can take a while for a big household.'), h('section', { class: 'card' }, h('div', { class: 'card-body' }, line))));
  const tick = async () => {
    let r;
    try {
      r = await api('GET', '/api/v1/setup/from-friend');
    } catch {
      // the server is starting again with the copy: once it answers set up, sign in
      setTimeout(tick, 4000);
      return;
    }
    if (r.state === 'getting') line.textContent = `Fetching your copy: ${r.got ?? 0} of ${r.total ?? '?'} pieces`;
    else if (r.state === 'ready') line.textContent = 'All here and opened. The server is starting again with your household…';
    else if (r.state === 'failed') {
      line.replaceChildren(message('error', r.problem ?? 'That didn\'t work.'), h('button', { class: 'btn', type: 'button', onclick: friendRestorePage }, 'Try again'));
      return;
    } else if (r.state === null) {
      location.reload();
      return;
    }
    setTimeout(tick, 4000);
  };
  setTimeout(tick, 1000);
}
/** The country this browser's language names (en-AU gives AU), or empty. */
function guessRegion() {
  const m = /-([A-Z]{2})$/i.exec(navigator.language ?? '');
  return m ? m[1].toUpperCase() : '';
}
/** A first-visit page whose button goes on to the next step (nothing is sent yet). */
function welcomeStep(title, intro, fields, button, small, next) {
  const form = h('form', { class: 'card-body', novalidate: true }, fields, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, button)));
  form.addEventListener('submit', (e) => {
    e.preventDefault();
    clearErrors(form);
    next(form);
  });
  $app.replaceChildren(h('main', { id: 'main', class: 'welcome fade' }, welcomeHead(small, title, intro), h('section', { class: 'card' }, form)));
  form.querySelector('input')?.focus();
}
function loginPage() {
  welcome(`Sign in to ${state.about.house}`, 'For admins. Scan the code with the Plenty Connect app on your phone, or use your name and passphrase.',
    [field('Your name', 'name', { autocomplete: 'username', maxlength: 60 }),
      field('Passphrase', 'passphrase', { type: 'password', autocomplete: 'current-password', maxlength: 200 })],
    'Sign in', async (f) => {
      const r = await api('POST', '/api/v1/web/login', { name: f.name.value, passphrase: f.passphrase.value });
      if (r.twoStep) await twoStepWait(r.twoStep);
    });
  const form = document.querySelector('main form');
  form?.append(h('p', { class: 'muted forgot' }, h('a', { href: '#', onclick: (e) => {
    e.preventDefault();
    recoverPage();
  } }, 'Forgot your passphrase?')));
  // 0.36.0, K9: a passkey (on a page opened by its name over https) and Pocket ID, once an admin has set them up
  const si = state.about.signIn ?? {};
  const say = h('div', { role: 'status' }, state.signInError ? message('error', state.signInError) : null);
  state.signInError = null;
  const alt = [];
  if (si.passkeys && window.PublicKeyCredential && window.isSecureContext) alt.push(h('button', { class: 'btn', type: 'button', onclick: () => passkeySignIn(say) }, icon(I.lock, { size: 20 }), 'Sign in with a passkey'));
  if (si.oidc) alt.push(h('button', { class: 'btn', type: 'button', onclick: () => oidcGo('/api/v1/web/login/oidc/start', say) }, `Sign in with ${si.oidc}`));
  if (alt.length || say.childNodes.length) form?.append(h('div', { class: 'alt-signin' }, h('p', { class: 'muted' }, alt.length ? 'Or:' : ''), h('div', { class: 'actions' }, alt), say));
  phoneSignIn();
}

/** Bytes as base64url, and back (passkeys' ids, challenges and signatures). */
const toB64u = (buf) => btoa(String.fromCharCode(...new Uint8Array(buf))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
const fromB64u = (text) => Uint8Array.from(atob(text.replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0));
/** What a passkey error means, in plain words. */
const passkeyWords = (e) => (e?.name === 'NotAllowedError' ? 'Cancelled, or there\'s no passkey for this server on this device.' : e?.message ?? 'That didn\'t work.');

/** Signs in with a passkey: the browser asks which one, and for a fingerprint, a face or a PIN. */
async function passkeySignIn(say) {
  say.replaceChildren();
  try {
    const st = await api('POST', '/api/v1/web/login/passkey/start', {});
    const cred = await navigator.credentials.get({ publicKey: { challenge: fromB64u(st.challenge), rpId: st.rpId, userVerification: 'preferred', timeout: 120000 } });
    const r = cred.response;
    await api('POST', '/api/v1/web/login/passkey', { wait: st.wait, id: toB64u(cred.rawId), clientData: toB64u(r.clientDataJSON), authData: toB64u(r.authenticatorData), signature: toB64u(r.signature) });
    await start();
  } catch (e) {
    say.replaceChildren(message('error', passkeyWords(e)));
  }
}

/** Off to Pocket ID (to sign in, or to link your account); it sends the browser back to /?signin=oidc. */
async function oidcGo(path, say) {
  say?.replaceChildren();
  try {
    const { url } = await api('POST', path, {});
    location.assign(url);
  } catch (e) {
    if (say) say.replaceChildren(message('error', e.message));
    else await noticeDialog('That didn\'t work', e.message);
  }
}

/** Settings › Privacy and security: your passkeys, and Pocket ID (the household's own sign-in). */
function signInWays() {
  const box = h('div', {}, h('p', { class: 'muted' }, 'Loading…'));
  Promise.all([api('GET', '/api/v1/web/passkeys'), api('GET', '/api/v1/web/oidc')]).then(([pk, oi]) => {
    const can = !!(window.PublicKeyCredential && window.isSecureContext && !/^\[?[0-9a-f:.]+\]?$/i.test(location.hostname));
    const rowOf = (id, name, desc, control) => h('div', { class: 'setting' },
      h('div', { class: 'grow' }, h('span', { class: 'name', id }, name), desc ? h('span', { class: 'muted' }, desc) : null), control);
    const keys = pk.passkeys.map((k) => rowOf(uid('pk'), k.name, `Added ${ago(k.made)} · ${k.used ? `last used ${ago(k.used)}` : 'not used yet'}`,
      h('button', { class: 'btn btn-small', type: 'button', onclick: async () => {
        if (!await confirmDialog(`Remove ${k.name}?`, 'It won\'t sign you in here any more. Your other ways in stay.', { ok: 'Remove' })) return;
        try {
          await api('DELETE', `/api/v1/web/passkeys/${k.key}`);
        } catch (e) {
          await noticeDialog('That didn\'t work', e.message);
        }
        route();
      } }, 'Remove')));
    const add = h('button', { class: 'btn btn-small', type: 'button', disabled: can ? null : true, onclick: async () => {
      try {
        const st = await api('POST', '/api/v1/web/passkeys/start', {});
        const cred = await navigator.credentials.create({ publicKey: {
          challenge: fromB64u(st.challenge), rp: st.rp, user: { ...st.user, id: fromB64u(st.user.id) },
          pubKeyCredParams: [{ type: 'public-key', alg: -7 }], timeout: 120000, attestation: 'none',
          authenticatorSelection: { residentKey: 'required', userVerification: 'preferred' },
          excludeCredentials: st.exclude.map((id) => ({ type: 'public-key', id: fromB64u(id) })),
        } });
        const r = cred.response;
        const made = { wait: st.wait, id: toB64u(cred.rawId), clientData: toB64u(r.clientDataJSON), authData: toB64u(r.getAuthenticatorData()), publicKey: toB64u(r.getPublicKey()), alg: r.getPublicKeyAlgorithm() };
        askDialog('Name this passkey', 'Name', { value: `Passkey ${pk.passkeys.length + 1}`, hint: 'So you can tell it apart later, like "Laptop" or "Phone".', codes: ['name'], save: async (name) => {
          await api('POST', '/api/v1/web/passkeys', { ...made, name });
          route();
        } });
      } catch (e) {
        await noticeDialog('No passkey added', passkeyWords(e));
      }
    } }, 'Add a passkey');
    const pid = uid('s-pk');
    const oid = uid('s-oidc');
    const oidcRow = rowOf(oid, oi.name, oi.on ? (oi.linked ? 'Your account is linked: the sign-in page\'s button signs you in.' : 'On. Link your own account to sign in with it.') : 'Off. Sign in with the household\'s own Pocket ID (or another OpenID Connect sign-in).',
      h('div', { class: 'actions' },
        oi.on && !oi.linked ? h('button', { class: 'btn btn-small', type: 'button', onclick: () => oidcGo('/api/v1/web/oidc/link') }, 'Link my account') : null,
        oi.on && oi.linked ? h('button', { class: 'btn btn-small', type: 'button', onclick: async () => {
          await api('DELETE', '/api/v1/web/oidc/link').catch((e) => noticeDialog('That didn\'t work', e.message));
          route();
        } }, 'Unlink') : null,
        h('button', { class: 'btn btn-small', type: 'button', onclick: () => oidcDialog(oi) }, oi.on ? 'Change' : 'Set up')));
    box.replaceChildren(
      h('h3', { class: 'sub-head' }, 'Passkeys'),
      rowOf(pid, 'Your passkeys', can ? 'Sign in with a fingerprint, your face, a phone or a security key instead of your passphrase.' : 'Open this page by its name over https (like your away-from-home address) to add one.', add),
      ...keys,
      h('h3', { class: 'sub-head' }, 'Pocket ID'),
      oidcRow);
  }).catch((e) => box.replaceChildren(message('error', e.message)));
  return box;
}

/** Turning Pocket ID on or off: the issuer's address, the client ID and its secret (kept, never shown again). */
function oidcDialog(oi) {
  const { dlg, body, foot, box } = modal('Pocket ID', { form: true });
  const err = h('div');
  body.append(
    h('p', { class: 'muted' }, 'In Pocket ID, add an OIDC client for Plenty Connect with this callback URL (one for each address you open this page by):'),
    h('pre', {}, h('code', {}, `${location.origin}${oi.back}`)),
    h('div', { class: 'form' },
      field('Issuer address', 'issuer', { value: oi.issuer, placeholder: 'https://id.example.com', kind: 'address' }),
      field('Client ID', 'clientId', { value: oi.clientId, autocomplete: 'off' }),
      field('Client secret', 'clientSecret', { kind: 'secret', autocomplete: 'new-password', placeholder: oi.hasSecret ? 'Saved: leave empty to keep it' : '' }),
      field('Button name', 'name', { value: oi.name, maxlength: 40, hint: 'The sign-in page says "Sign in with" this.' })),
    err);
  async function save(b) {
    err.replaceChildren();
    clearErrors(box);
    try {
      await api('PUT', '/api/v1/web/oidc', b);
      dlg.close();
      route();
    } catch (e) {
      showError(box, err, e);
    }
  }
  foot.append(
    oi.on ? h('button', { class: 'btn', type: 'button', onclick: () => save({ on: false }) }, 'Turn off') : null,
    cancelButton(dlg),
    h('button', { class: 'btn btn-primary', type: 'submit' }, oi.on ? 'Save' : 'Turn on'));
  box.addEventListener('submit', (e) => {
    e.preventDefault();
    const b = { on: true, issuer: box.issuer.value.trim(), clientId: box.clientId.value.trim(), name: box.name.value.trim() || 'Pocket ID' };
    if (box.clientSecret.value) b.clientSecret = box.clientSecret.value;
    save(b);
  });
  dlg.showModal();
}

/** Two-step sign-in: the number to pick in the Plenty Connect app, until the phone says yes (or no, or it runs out). */
function twoStepWait(t) {
  return new Promise((resolve, reject) => {
    const dlg = h('dialog', { 'aria-labelledby': 'ts-title' });
    const left = h('span', {});
    let stop = false;
    const end = (fn) => {
      stop = true;
      dlg.close();
      fn();
    };
    const cancel = () => api('POST', '/api/v1/web/login/cancel', { id: t.id, poll: t.poll }).catch(() => {});
    dlg.append(h('div', { class: 'dlg-box' }, h('div', { class: 'qr-wrap' },
      h('h2', { id: 'ts-title' }, 'Say yes on your phone'),
      h('p', {}, 'Open Plenty Connect on ', h('b', {}, t.phones.join(' or ')), ' and tap this number:'),
      h('p', { class: 'ts-number', 'aria-live': 'polite' }, t.number),
      h('p', { class: 'waiting' }, h('span', { class: 'pulse', 'aria-hidden': 'true' }), 'Waiting for your phone…'),
      h('p', { class: 'muted' }, left),
      h('p', {}, h('a', { href: '#', onclick: (e) => {
        e.preventDefault();
        cancel();
        end(() => { reject(new Error('Sign-in cancelled.')); recoverPage(); });
      } }, 'Can\'t say yes on your phone?'))),
    h('div', { class: 'dlg-foot' }, h('button', { class: 'btn', type: 'button', onclick: () => {
      cancel();
      end(() => reject(new Error('Sign-in cancelled.')));
    } }, 'Cancel'))));
    document.body.append(dlg);
    dlg.addEventListener('cancel', (e) => e.preventDefault());
    dlg.showModal();
    const poll = async () => {
      if (stop) return;
      left.textContent = `It runs out in ${Math.max(0, Math.round((t.expires - Date.now()) / 60000))} min.`;
      try {
        const r = await api('POST', '/api/v1/web/login/wait', { id: t.id, poll: t.poll });
        if (r.ok) return end(resolve);
      } catch (e) {
        return end(() => reject(e));
      }
      setTimeout(poll, 2000);
    };
    setTimeout(poll, 1500);
  });
}

/** Locked out: the recovery code from the server's log sets a new passphrase. */
function recoverPage(tried = false) {
  const how = h('div', { class: 'card-body' },
    h('p', {}, 'Another admin can set a new passphrase for you (People, then your name). Admins can also sign in by scanning the code on the sign-in page with the Plenty Connect app, and change their passphrase in the app without the old one.'),
    h('p', {}, 'Nobody can? Whoever runs the server can make a one-time recovery code. On the server, run:'),
    h('pre', {}, h('code', {}, 'docker exec plenty-connect touch /data/reset-passphrase')),
    h('p', { class: 'muted' }, 'Within a minute, the server\'s log (in Dockge: the container\'s log) shows "RECOVERY CODE" with a code, good for an hour, once. Use your container\'s name if it isn\'t plenty-connect. Then come back here.'),
    tried ? message('error', 'There\'s no recovery code waiting yet. Give it a minute after running the command, then try again.') : null,
    h('div', { class: 'actions end' }, h('button', { class: 'btn', onclick: () => start() }, 'Back to sign in'), h('button', { class: 'btn btn-primary', onclick: () => recoverPage(true) }, 'I have the code')));
  if (!state.about?.recovering) {
    $app.replaceChildren(h('main', { id: 'main', class: 'welcome fade' }, welcomeHead('Plenty Connect', 'Forgot your passphrase?'), h('section', { class: 'card' }, how)));
    api('GET', '/api/v1/about').then((a) => {
      state.about = a;
      if (a.recovering) recoverPage();
    }).catch(() => {});
    return;
  }
  const off = h('input', { type: 'checkbox', id: 'f-ts-off', name: 'twoStepOff' });
  welcome('Set a new passphrase', 'With the recovery code from the server\'s log. The person becomes an admin, and every browser signed in as them is signed out.',
    [field('Recovery code', 'recoveryCode', { autocomplete: 'off', hint: 'Like 1A2B-3C4D-5E6F, from the line "RECOVERY CODE" in the server\'s log.' }),
      field('Your name', 'name', { autocomplete: 'username', maxlength: 60, hint: 'As it is on the server (the People tab).' }),
      newPassField('New passphrase'),
      h('label', { class: 'field check', for: 'f-ts-off' }, off, ' Also turn off two-step sign-in (if you can\'t say yes on your phone)')],
    'Set it and sign in', (f) => api('POST', '/api/v1/recover', { recoveryCode: f.recoveryCode.value, name: f.name.value, passphrase: f.passphrase.value, twoStepOff: off.checked }));
}

/** Sign in with your phone, like WhatsApp Web: the app scans this code and asks you to say yes. */
async function phoneSignIn() {
  const box = h('section', { class: 'card' }, h('div', { class: 'card-body qr-wrap' },
    h('h2', {}, 'Sign in with your phone'),
    h('p', { class: 'muted' }, 'In Plenty Connect: Server › Sign in on a computer, then scan this.')));
  const main = document.querySelector('main');
  main?.insertBefore(box, main.querySelector('section.card'));
  const inner = box.firstChild;
  let stop = false;
  const show = async () => {
    if (stop || !document.body.contains(box)) return;
    try {
      const q = await api('POST', '/api/v1/web/qr');
      inner.querySelector('.qr')?.remove();
      inner.append(h('div', { class: 'qr' }, qrSvg(q.link)));
      const poll = async () => {
        if (stop || !document.body.contains(box)) return;
        if (Date.now() > q.expires) return show();
        try {
          const r = await api('POST', `/api/v1/web/qr/${q.id}`, { poll: q.poll });
          if (r.ok) {
            stop = true;
            return start();
          }
        } catch (e) {
          if (e.status === 404) return show();
          if (e.status === 403) return inner.append(message('error', e.message));
        }
        setTimeout(poll, 2000);
      };
      setTimeout(poll, 2000);
    } catch (e) {
      inner.append(message('error', e.message));
    }
  };
  show();
}

// ------------------------------------------------------------------ add a phone (the QR code)
function qrSvg(text) {
  const q = qr(text);
  const quiet = 2;
  const n = q.size + quiet * 2;
  const s = document.createElementNS(SVG, 'svg');
  s.setAttribute('viewBox', `0 0 ${n} ${n}`);
  s.setAttribute('role', 'img');
  s.setAttribute('aria-label', 'QR code to join this server');
  s.setAttribute('shape-rendering', 'crispEdges');
  let d = '';
  for (let y = 0; y < q.size; y++) for (let x = 0; x < q.size; x++) if (q.get(x, y)) d += `M${x + quiet} ${y + quiet}h1v1h-1z`;
  const bg = document.createElementNS(SVG, 'rect');
  bg.setAttribute('width', n);
  bg.setAttribute('height', n);
  bg.setAttribute('fill', '#ffffff');
  const p = document.createElementNS(SVG, 'path');
  p.setAttribute('d', d);
  p.setAttribute('fill', '#13233F');
  s.append(bg, p);
  return s;
}
/** The two addresses, each on its own line, saying plainly when one isn't set. */
function addressLines(a) {
  return h('div', { class: 'addr' },
    h('div', { class: 'addr-row' }, h('span', { class: 'addr-k' }, 'Server address (at home)'), h('span', { class: 'addr-v' }, a.home ?? 'Not set')),
    h('div', { class: 'addr-row' }, h('span', { class: 'addr-k' }, 'Server address (away from home)'), h('span', { class: 'addr-v' }, a.away ?? 'Not set: syncs only at home')));
}
/**
 * A choice in a dialog: resolves to the picked option's value, or null if cancelled.
 * options: [{ value, label, info, danger }]
 */
function choose(title, text, options) {
  const { dlg, body, foot } = modal(title);
  let picked = null;
  body.append(text ? h('p', {}, text) : '',
    ...options.map((o) => h('div', { class: 'choose-option' },
      h('button', { class: `btn ${o.danger ? 'btn-danger' : 'btn-primary'}`, type: 'button', onclick: () => { picked = o.value; dlg.close(); } }, o.label),
      o.info ? h('p', { class: 'muted' }, o.info) : null)));
  body.classList.add('choose');
  foot.append(cancelButton(dlg));
  return new Promise((resolve) => {
    dlg.addEventListener('close', () => resolve(picked));
    dlg.showModal();
  });
}
const dateOf = (t) => au(t);
const daysTo = (t) => Math.max(0, Math.ceil((t - Date.now()) / 86400_000));

/** Taking someone off the server: keep their data, or have it deleted in 30 days (with a last warning). */
async function removePerson(p) {
  const how = await choose(`Remove ${p.name}?`,
    `${p.name} comes off the server: their devices stop syncing and they can't sign in. They go to the recycle bin (on this page), where you can download their data or bring them back.`, [
      { value: 'keep', label: 'Remove, keep their data', info: 'What they own stays on the server, and what they shared stays shared, until you delete it from the recycle bin.' },
      { value: 'delete', label: 'Remove and delete their data', danger: true, info: 'Everything they own is deleted from the server and from everyone\'s phones in 30 days (their own phones keep their copy).' },
    ]);
  if (!how) return;
  if (how === 'delete' && !await confirmDialog(`Delete ${p.name}'s data?`, `${p.name}'s data will be deleted in 30 days. Until then it's in the recycle bin, where you can download it, keep it after all, or delete it sooner.`, { ok: 'Remove and delete', danger: true })) return;
  await act(() => api('DELETE', `/api/v1/web/people/${p.id}?data=${how}`));
}

/** The recycle bin: people who left or were removed, and their data. */
function recycleBin(removed) {
  if (!removed?.length) return null;
  return card('Recycle bin', h('div', {}, removed.map((p) => h('div', { class: 'item' },
    h('span', { class: 'ico', 'aria-hidden': 'true' }, icon(I.user, { size: 20 })),
    h('div', { class: 'grow' }, h('span', { class: 'name' }, p.name),
      h('span', { class: 'muted' }, [`Off the server ${ago(p.gone)}`, `${p.records} thing${p.records === 1 ? '' : 's'}`,
        p.deleteAt ? `deleted on ${dateOf(p.deleteAt)} (in ${daysTo(p.deleteAt)} day${daysTo(p.deleteAt) === 1 ? '' : 's'})` : 'data kept'].join(' · '))),
    h('div', { class: 'actions' },
      h('a', { class: 'btn btn-small', href: `#download?person=${encodeURIComponent(p.id)}` }, icon(I.down, { size: 16 }), 'Download', h('span', { class: 'sr' }, ` ${p.name}'s data`)),
      h('button', { class: 'btn btn-small', onclick: async () => {
        if (!await confirmDialog(`Bring ${p.name} back?`, 'Their data is kept, and you\'ll get a QR code to put them back on a device.', { ok: 'Bring back' })) return;
        await act(() => api('POST', `/api/v1/web/people/${p.id}/back`));
        await addPhone(p.id);
      } }, 'Bring back', h('span', { class: 'sr' }, ` ${p.name}`)),
      p.deleteAt
        ? h('button', { class: 'btn btn-small', onclick: () => act(() => api('POST', `/api/v1/web/people/${p.id}/keep`)) }, 'Keep their data', h('span', { class: 'sr' }, ` (${p.name})`))
        : h('button', { class: 'btn btn-small', onclick: async () => {
          if (!await confirmDialog(`Delete ${p.name}'s data in 30 days?`, 'Until then you can still download it or keep it after all.', { ok: 'Delete in 30 days', danger: true })) return;
          await act(() => api('POST', `/api/v1/web/people/${p.id}/delete-later`));
        } }, 'Delete in 30 days', h('span', { class: 'sr' }, ` (${p.name})`)),
      h('button', { class: 'btn btn-small btn-danger', onclick: async () => {
        if (!await confirmDialog(`Delete ${p.name} now?`, `${p.name} and everything they own are deleted for good, now. This can't be undone. Download their data first if you want it.`, { ok: 'Delete now', danger: true })) return;
        await act(() => api('DELETE', `/api/v1/web/people/${p.id}?now=1`));
      } }, 'Delete now', h('span', { class: 'sr' }, ` ${p.name}`)))))),
  { right: h('span', { class: 'muted' }, 'Deleted for good after 30 days, or when you delete it') });
}

async function addPhone(personId) {
  const { dlg, body, foot } = modal('Add a device');
  body.classList.add('qr-wrap');
  const people = state.overview?.people ?? [];
  const who = h('select', { id: uid('qr-who'), 'aria-describedby': 'qr-who-hint' }, h('option', { value: '' }, 'Someone new'), people.map((p) => h('option', { value: p.id, selected: p.id === personId ? true : null }, p.name)));
  const out = h('div', { class: 'qr-wrap inner' });
  const make = async () => {
    out.replaceChildren(h('p', { class: 'muted' }, 'Making a code…'));
    try {
      const r = await api('POST', '/api/v1/web/invite', { person: who.value || null });
      const copy = h('button', { class: 'btn btn-small', type: 'button', onclick: async () => {
        try {
          await navigator.clipboard.writeText(r.link);
          copy.textContent = 'Copied';
        } catch {
          copy.textContent = 'Couldn\'t copy';
        }
      } }, 'Copy link');
      out.replaceChildren(
        h('div', { class: 'qr-box' }, qrSvg(r.link)),
        h('p', {}, `On ${r.person ? `${r.person.name}'s` : 'the'} phone, open Plenty Connect (or any Plenty app: Settings › Plenty Connect) and scan this.`),
        h('p', { class: 'muted' }, 'Plenty Connect joins every Plenty app on the phone at once. Works once, for 15 minutes.'),
        addressLines(r.addresses),
        h('div', { class: 'actions center' }, copy, h('button', { class: 'btn btn-small', type: 'button', onclick: make }, 'New code')),
        h('p', { class: 'link-text' }, r.link));
    } catch (e) {
      out.replaceChildren(message('error', e.message), e.code === 'address' ? h('a', { href: '#settings', onclick: () => dlg.close() }, 'Go to Settings') : null);
    }
  };
  who.addEventListener('change', make);
  body.append(h('label', { class: 'field wide', for: who.id }, 'Whose device is it?', who,
    h('span', { class: 'hint', id: 'qr-who-hint' }, 'Someone new types their name on the device when they join.')), out);
  foot.append(h('button', { class: 'btn btn-primary', type: 'button', onclick: () => dlg.close() }, 'Done'));
  dlg.showModal();
  make();
}

// ------------------------------------------------------------------ Music (Plenty Music)
async function musicTab() {
  const st = await api('GET', '/api/v1/web/music');
  const cards = [];
  // a change that fails says why, by the card it's in, instead of doing nothing
  const tryIt = (box) => async (fn) => {
    try {
      await fn();
      await route();
    } catch (ex) {
      box.replaceChildren(message('error', ex.message));
    }
  };
  cards.push(...musicServerCards(st, tryIt));
  // Lidarr: requests
  if (!st.lidarr) {
    const err = h('div');
    const f = h('form', { class: 'card-body', novalidate: true },
      h('div', { class: 'form' },
        field('Lidarr address', 'url', { kind: 'address', placeholder: 'http://192.168.1.10:8686', hint: 'The address you open Lidarr with.' }),
        field('API key', 'key', { kind: 'secret', hint: 'In Lidarr: Settings › General › Security › API Key.' })),
      err, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Connect')));
    f.addEventListener('submit', async (e) => {
      e.preventDefault();
      clearErrors(f);
      err.replaceChildren(message('note', 'Checking Lidarr…'));
      try { await api('PUT', '/api/v1/web/music/lidarr', { url: f.url.value, key: f.key.value }); route(); } catch (ex) { showError(f, err, ex); }
    });
    cards.push(card('Requests (Lidarr)', f, { sub: 'People ask for music from Plenty Music (a song, an album, or everything by an artist) and the server adds it to Lidarr. Lidarr\'s key stays here; phones never see it.' }));
  } else {
    const L = st.lidarr;
    const ch = L.choices ?? {};
    const lerr = h('div');
    const run = tryIt(lerr);
    const select = (label, key, list, val, show) => {
      const id = uid(`mu-${key}`);
      const sel = h('select', { id, onchange: (e) => { const v = e.target.value; run(() => api('PATCH', '/api/v1/web/music', { [key]: key === 'rootFolder' ? v : Number(v) })); } },
        (list ?? []).map((x) => h('option', { value: x.id ?? x.path, selected: String(x.id ?? x.path) === String(val) }, show(x))));
      return h('div', { class: 'setting' }, h('label', { class: 'grow name', for: id }, label), sel);
    };
    const toggle = (key, name, sub) => {
      const id = uid(`mu-${key}`);
      return h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id }, name), h('span', { class: 'muted' }, sub)),
        switchBtn(id, L[key], () => run(() => api('PATCH', '/api/v1/web/music', { [key]: !L[key] }))));
    };
    cards.push(card('Requests (Lidarr)', h('div', { class: 'card-body' },
      ch.error ? message('error', ch.error) : message('good', `Connected to Lidarr ${L.version} at ${L.url}`),
      select('Root folder', 'rootFolder', ch.roots, L.rootFolder, (r) => r.path),
      select('Quality profile', 'qualityProfileId', ch.quality, L.qualityProfileId, (q) => q.name),
      select('Metadata profile', 'metadataProfileId', ch.metadata, L.metadataProfileId, (q) => `${q.name}${q.albums?.length ? ` (${q.albums.join(', ')})` : ''}`),
      toggle('approval', 'Admins approve requests first', 'Requests from people who aren\'t admins wait here until you say yes'),
      toggle('wholeArtist', 'Allow whole-artist requests', 'Everything by an artist: every studio album, and new ones as they come out'),
      lerr,
      h('div', { class: 'actions' }, h('button', { class: 'btn btn-danger', onclick: async () => {
        if (!await confirmDialog('Disconnect Lidarr?', 'Requests stop working until it\'s connected again.', { ok: 'Disconnect', danger: true })) return;
        run(() => api('DELETE', '/api/v1/web/music/lidarr'));
      } }, 'Disconnect'))),
    { sub: 'A song request gets its single if there is one, otherwise the album it\'s on (Lidarr gets whole releases). Only the requested release is monitored, so an artist\'s whole back catalogue doesn\'t come with it.' }));
    const rerr = h('div');
    const rrun = tryIt(rerr);
    // what people asked for is theirs: only the ones waiting for an admin's yes are named
    const asked = st.requests.filter((r) => r.status === 'waiting');
    const rows = asked.map((r) => h('div', { class: 'setting' },
      h('div', { class: 'grow' }, h('span', { class: 'name' }, `${r.title} · ${r.artist}`), h('span', { class: 'muted' }, `${r.kind} · ${r.who} · ${ago(Number(r.at))} · ${r.status}${r.message ? ` · ${r.message}` : ''}`),
        r.detail ? h('span', { class: 'muted' }, `Lidarr said: ${r.detail}`) : null),
      r.status === 'waiting' ? h('div', { class: 'actions' },
        h('button', { class: 'btn btn-small', onclick: () => rrun(() => api('POST', `/api/v1/web/music/requests/${r.id}/refuse`)) }, 'Refuse', h('span', { class: 'sr' }, ` ${r.title}`)),
        h('button', { class: 'btn btn-small btn-primary', onclick: () => rrun(() => api('POST', `/api/v1/web/music/requests/${r.id}/approve`)) }, 'Approve', h('span', { class: 'sr' }, ` ${r.title}`))) : null));
    cards.push(card('Requests', h('div', {}, rerr, rows.length ? rows : h('p', { class: 'empty' }, 'Nothing is waiting for a yes.'))));
  }
  // Music Assistant
  const maErr = h('div');
  const maForm = h('form', { class: 'card-body', novalidate: true },
    st.musicAssistant ? message('good', `Shared with everyone: ${st.musicAssistant.url}`) : null,
    h('div', { class: 'form' },
      field('Music Assistant address', 'url', { kind: 'address', value: st.musicAssistant?.url ?? 'http://homeassistant.local:8095', hint: 'Music Assistant 2.7 or newer.' }),
      field('Token', 'token', { kind: 'secret', hint: `In Music Assistant: Settings › Users › Create token.${st.musicAssistant ? ' Leave empty to keep the current one.' : ''}` })),
    maErr, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, st.musicAssistant ? 'Save' : 'Connect'),
      st.musicAssistant ? h('button', { class: 'btn btn-danger', type: 'button', onclick: async () => {
        if (!await confirmDialog('Stop sharing Music Assistant?', 'Phones can no longer play on its speakers from Plenty Music until it\'s set up again.', { ok: 'Stop sharing', danger: true })) return;
        tryIt(maErr)(() => api('DELETE', '/api/v1/web/music/assistant'));
      } }, 'Stop sharing') : null));
  maForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    clearErrors(maForm);
    maErr.replaceChildren(message('note', 'Checking Music Assistant…'));
    try { const r = await api('PUT', '/api/v1/web/music/assistant', { url: maForm.url.value, token: maForm.token.value }); maErr.replaceChildren(message('good', `Connected: ${plural(r.players, 'speaker')}`)); setTimeout(route, 1200); } catch (ex) { showError(maForm, maErr, ex); }
  });
  cards.push(card('Speakers (Music Assistant)', h('div', {}, maForm, st.musicAssistant ? maAccess(st.musicAssistant.access, tryIt(maErr)) : null), { sub: 'Set up once here and every phone in the household can play on Music Assistant\'s speakers and groups from Plenty Music.' }));
  // Odesli
  const oErr = h('div');
  const oForm = h('form', { class: 'card-body', novalidate: true },
    h('div', { class: 'form' }, field('Odesli API key', 'key', { kind: 'secret', hint: st.odesli ? 'A key is saved. Paste a new one to change it, or clear it with a single space.' : 'Optional. Email developers@song.link for one; without it lookups are limited.' })),
    oErr, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Save')));
  oForm.addEventListener('submit', async (e) => { e.preventDefault(); clearErrors(oForm); try { await api('PATCH', '/api/v1/web/music', { odesliKey: oForm.key.value }); route(); } catch (ex) { showError(oForm, oErr, ex, { odesliKey: 'key' }); } });
  cards.push(card('Open in other apps (Odesli)', oForm, { sub: 'When Listen finds a song, Plenty Music offers it in Apple Music, Spotify, YouTube Music and others. The server looks these up for the household with one key, and remembers them for a week.' }));
  return cards;
}

/** Who gets Music Assistant's address and token on their phone: everyone, or the people picked. */
function maAccess(a0, run) {
  const a = a0 ?? { everyone: true, people: [] };
  const people = state.overview?.people ?? [];
  const save = (x) => run(() => api('PATCH', '/api/v1/web/music', { maAccess: x }));
  const rows = [h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: 'ma-all' }, 'Everyone in the household'), h('span', { class: 'muted' }, 'Turn off to pick who can play on the speakers')),
    switchBtn('ma-all', a.everyone, () => save({ everyone: !a.everyone, people: a.everyone && !a.people.length ? people.map((p) => p.id) : a.people })))];
  if (!a.everyone) {
    for (const p of people) {
      const on = a.people.includes(p.id);
      rows.push(h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: `ma-p-${p.id}` }, p.name), h('span', { class: 'muted' }, on ? 'Can play on the speakers' : 'Doesn\'t get Music Assistant')),
        switchBtn(`ma-p-${p.id}`, on, () => save({ everyone: false, people: on ? a.people.filter((x) => x !== p.id) : [...a.people, p.id] }))));
    }
  }
  return h('div', {}, h('h3', { class: 'sub-head' }, 'Who gets the speakers'), rows,
    h('p', { class: 'muted setting-note' }, 'Phones that get it keep Music Assistant\'s token, and the server can\'t take it back from a phone. Give Plenty Music a Music Assistant user of its own that isn\'t an admin there (Music Assistant: Settings › Users), and use its token here.'));
}

/** The household's Jellyfin or Emby: set up once with an admin API key (it stays here), and who's who. */
function musicServerCards(st, tryIt) {
  const servers = st.servers ?? [];
  const people = state.overview?.people ?? [];
  const err = h('div');
  const run = tryIt(err);
  const serverForm = (x) => {
    const f = h('form', { class: 'card-body', novalidate: true });
    const ferr = h('div');
    const kid = uid('jf-kind');
    const kind = h('select', { id: kid, name: 'kind' }, [['jellyfin', 'Jellyfin'], ['emby', 'Emby']].map(([v, t]) => h('option', { value: v, selected: (x?.kind ?? 'jellyfin') === v ? true : null }, t)));
    f.append(h('div', { class: 'form' },
      h('label', { class: 'field', for: kid }, 'Kind', kind),
      field('Server name', 'name', { value: x?.name ?? '', maxlength: 60, autocomplete: 'off', placeholder: 'Jellyfin', hint: 'What people see in Plenty Music.' }),
      field('Server address (at home)', 'url', { kind: 'address', value: x?.url ?? '', placeholder: 'http://192.168.1.10:8096', hint: 'The address you open it with at home.' }),
      field('Server address (away from home)', 'awayUrl', { kind: 'address', value: x?.awayUrl ?? '', placeholder: 'https://jellyfin.example.com', hint: 'Optional. An https:// address phones use when they\'re out.' }),
      field('Admin API key', 'key', { kind: 'secret', hint: `${x ? 'Leave empty to keep the current key. ' : ''}Jellyfin: Dashboard › API Keys › +. Emby: Settings › API Keys. It stays on this server: phones never get it.` })),
    ferr, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, x ? 'Save' : 'Connect')));
    f.addEventListener('submit', async (e) => {
      e.preventDefault();
      clearErrors(f);
      ferr.replaceChildren(message('note', 'Checking the server…'));
      try {
        await api('PUT', '/api/v1/web/music/servers', { id: x?.id, kind: kind.value, name: f.name.value, url: f.url.value, awayUrl: f.awayUrl.value, key: f.key.value });
        await route();
      } catch (ex) {
        showError(f, ferr, ex);
      }
    });
    return f;
  };
  const out = [];
  const blocks = servers.map((x) => {
    const pid = uid('jf-pick');
    const qc = x.kind === 'emby'
      ? message('note', 'Emby has no Quick Connect: people sign in once with their password (Plenty Music fills in the address and their name).')
      : x.quickConnect ? message('good', 'Quick Connect is on: people sign in on their phones without a password.')
        : message('note', 'Quick Connect is off, so people need their password. Turn it on in Jellyfin › Dashboard › General › Quick Connect.');
    return h('div', { class: 'server' },
      h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, x.name, h('span', { class: 'badge' }, x.kind === 'emby' ? 'EMBY' : 'JELLYFIN')),
        h('span', { class: 'muted' }, [x.url, x.awayUrl, x.version ? `version ${x.version}` : null].filter(Boolean).join(' · '))),
      h('div', { class: 'actions' },
        h('button', { class: 'btn btn-small', onclick: async () => {
          const { dlg, body, foot } = modal(`Change ${x.name}`, { wide: true });
          body.append(serverForm(x));
          foot.append(cancelButton(dlg));
          dlg.showModal();
        } }, icon(I.edit, { size: 16 }), 'Change', h('span', { class: 'sr' }, ` ${x.name}`)),
        h('button', { class: 'btn btn-small btn-danger', onclick: async () => {
          if (!await confirmDialog(`Remove ${x.name}?`, 'Phones that already signed in keep working. Who\'s who here is forgotten.', { ok: 'Remove', danger: true })) return;
          run(() => api('DELETE', `/api/v1/web/music/servers/${x.id}`));
        } }, 'Remove', h('span', { class: 'sr' }, ` ${x.name}`)))),
      x.error ? h('div', { class: 'card-body' }, message('error', x.error)) : h('div', { class: 'card-body' }, qc),
      h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: pid }, 'Let people pick who they are'), h('span', { class: 'muted', id: `${pid}-d` }, 'The first time someone adds it in Plenty Music, they pick their user from the ones nobody has yet. You can change it below.')),
        switchBtn(pid, x.selfPick, () => run(() => api('PATCH', `/api/v1/web/music/servers/${x.id}`, { selfPick: !x.selfPick })), { describedby: `${pid}-d` })),
      h('h3', { class: 'sub-head' }, 'Who\'s who'),
      people.map((p) => {
        const sid = uid('jf-who');
        const sel = h('select', { id: sid, class: 'fit', onchange: (e) => run(() => api('PATCH', `/api/v1/web/music/servers/${x.id}`, { links: { [p.id]: e.target.value || null } })) },
          h('option', { value: '' }, 'Not picked yet'),
          x.users.map((u) => h('option', { value: u.id, selected: x.links?.[p.id]?.id === u.id ? true : null }, u.name)));
        return h('div', { class: 'setting' }, h('label', { class: 'grow name', for: sid }, p.name), sel);
      }));
  });
  out.push(card('Music servers (Jellyfin or Emby)', h('div', {}, err, blocks, servers.length ? h('details', { class: 'card-body add-more' }, h('summary', {}, 'Add another music server'), serverForm(null)) : serverForm(null)),
    { sub: 'Connect the household\'s Jellyfin or Emby once. Each person then adds it in Plenty Music without typing a password (Jellyfin\'s Quick Connect), as their own user there.' }));
  return out;
}

// ------------------------------------------------------------------ the tabs
const fresh = (t) => t && Date.now() - t < 2 * 86400_000;
/** A "More" button that opens a short list of less-used actions (Escape or a click elsewhere closes it). */
function moreMenu(forWhom, items) {
  const id = uid('more');
  const list = h('div', { class: 'menu', id, hidden: true });
  const wrap = h('div', { class: 'more-wrap' });
  const btn = h('button', { class: 'btn btn-small', type: 'button', 'aria-expanded': 'false', 'aria-controls': id }, icon(I.more, { size: 16 }), 'More', h('span', { class: 'sr' }, ` for ${forWhom}`));
  const outside = (e) => { if (!wrap.contains(e.target)) close(false); };
  const close = (focus) => {
    list.hidden = true;
    btn.setAttribute('aria-expanded', 'false');
    document.removeEventListener('click', outside, true);
    if (focus) btn.focus();
  };
  btn.addEventListener('click', () => {
    if (!list.hidden) return close(true);
    list.hidden = false;
    btn.setAttribute('aria-expanded', 'true');
    list.querySelector('.menu-item')?.focus();
    document.addEventListener('click', outside, true);
  });
  wrap.addEventListener('keydown', (e) => {
    if (list.hidden) return;
    const all = [...list.querySelectorAll('.menu-item')];
    const at = all.indexOf(document.activeElement);
    if (e.key === 'Escape') { e.preventDefault(); close(true); }
    else if (e.key === 'ArrowDown') { e.preventDefault(); all[(at + 1) % all.length]?.focus(); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); all[(at - 1 + all.length) % all.length]?.focus(); }
  });
  wrap.addEventListener('focusout', (e) => { if (!list.hidden && e.relatedTarget && !wrap.contains(e.relatedTarget)) close(false); });
  for (const it of items.filter(Boolean)) {
    list.append(it.href
      ? h('a', { class: 'menu-item', href: it.href, onclick: () => close(false) }, it.icon ? icon(it.icon, { size: 16 }) : null, it.label, it.sr ? h('span', { class: 'sr' }, it.sr) : null)
      : h('button', { class: `menu-item${it.danger ? ' danger' : ''}`, type: 'button', onclick: () => { close(false); it.onclick(); } }, it.label, it.sr ? h('span', { class: 'sr' }, it.sr) : null));
  }
  wrap.append(btn, list);
  return wrap;
}

/** One device (a phone or tablet): its name and a line; it opens to show the Plenty apps on it, Rename and Remove. */
function deviceItem(d, { actions = false } = {}) {
  // Restock syncs with the Restock inside the server, not through Plenty Connect, so the server has no sync time for it
  const restock = (a) => !a.synced && /(^|\.)restock$/.test(a.app ?? '');
  const apps = d.apps.map((a) => h('span', { class: 'chip', title: restock(a) ? 'Syncs with Restock on the server' : `Synced ${ago(a.synced)}` },
    h('span', { class: `dot ${fresh(a.synced) || restock(a) ? '' : 'warn'}`, 'aria-hidden': 'true' }), `${appName(a.app)}${a.version ? ' ' + a.version : ''}`,
    h('span', { class: 'muted' }, ` · ${restock(a) ? 'syncs with Restock on the server' : ago(a.synced)}`)));
  const head = h('summary', { class: 'item device' },
    h('span', { class: 'ico', 'aria-hidden': 'true' }, icon(I.device, { size: 20 })),
    h('div', { class: 'grow' }, h('span', { class: 'name' }, d.name),
      h('span', { class: 'muted' }, `${plural(d.apps.length, 'app')} · ${d.synced ? `synced ${ago(d.synced)}` : 'not synced yet'}`)),
    icon(I.chevron, { size: 18 }));
  const body = h('div', { class: 'device-body' }, h('div', { class: 'chips' }, apps));
  if (actions) {
    body.append(h('div', { class: 'actions' },
      h('button', { class: 'btn btn-small', onclick: () => askDialog('Rename this device', 'New name', {
        value: d.name, hint: 'Every Plenty app on it shows this name.', save: async (name) => { await api('PATCH', `/api/v1/web/devices/${d.id}`, { name }); await refresh(); },
      }) }, 'Rename', h('span', { class: 'sr' }, ` ${d.name}`)),
      h('button', { class: 'btn btn-small btn-danger', onclick: async () => {
        if (!await confirmDialog(`Remove ${d.name}?`, 'Every Plenty app on this phone comes off, the Plenty Connect app too. To join again, scan a QR code (or paste a link) once in the Plenty Connect app; every other app then joins from it, no code needed. What it already shared stays on the server.', { ok: 'Remove', danger: true })) return;
        await act(() => api('DELETE', `/api/v1/web/devices/${d.id}`));
      } }, 'Remove', h('span', { class: 'sr' }, ` ${d.name}`))));
  }
  return h('details', { class: 'device-open' }, head, body);
}

/** The server's update check, if it answers quickly (Home's Needs you only; Settings has the full check). */
async function updateWaiting() {
  try {
    const u = await Promise.race([api('GET', '/api/v1/web/update'), new Promise((r) => setTimeout(() => r(null), 1500))]);
    return u?.available ? u : null;
  } catch {
    return null;
  }
}

/**
 * 0.35.0: updating the server, the same from Home and from Settings: one confirm, then the updater, then the loading
 * bar and a line that stays put while the server restarts. The wait ends when health's `started` changes (a restart),
 * never on a version string; the page then reloads and says "Updated to … · Up to date". Nothing newer: it says so
 * and the updater isn't called. No restart in 3 minutes: it says why, from the server's own check.
 */
const UPDATED_KEY = 'plenty-connect-updated';
async function startUpdate(u) {
  const to = u.latest;
  if (!await confirmDialog(to ? `Update to ${to} now?` : 'Update Plenty Connect now?', 'It restarts, and phones sync again in a minute or two. Your data stays as it is.', { ok: 'Update now' })) return;
  const line = h('p', { class: 'update-line', role: 'status' });
  const say = (text, kind) => {
    line.className = `update-line ${kind ?? ''}`.trim();
    line.textContent = text;
    if (!line.isConnected) document.body.append(line);
  };
  let before = u.started ?? null;
  try {
    if (before === null) before = (await (await fetch('/api/v1/health', { cache: 'no-store' })).json()).started ?? null;
  } catch { /* asked below */ }
  let r;
  try {
    r = await api('POST', '/api/v1/web/update', {});
  } catch (e) {
    await noticeDialog('The update didn\'t start', e.message);
    return;
  }
  if (r.upToDate) {
    await noticeDialog('Up to date', `Plenty Connect ${r.version} is the newest version. Nothing to install.`);
    await route();
    return;
  }
  const target = r.to ?? to;
  barOn();
  say(`Updating to ${target ?? 'the newest version'}… this page comes back by itself.`);
  const began = Date.now();
  const wait = async () => {
    try {
      const j = await (await fetch('/api/v1/health', { cache: 'no-store' })).json();
      const restarted = before !== null ? j.started && j.started !== before : j.version && j.version !== u.version;
      if (restarted) {
        try { sessionStorage.setItem(UPDATED_KEY, j.version ?? ''); } catch { /* the reload still shows the version */ }
        location.reload();
        return;
      }
    } catch { /* restarting */ }
    if (Date.now() - began < 3 * 60 * 1000) {
      setTimeout(wait, 4000);
      return;
    }
    barOff();
    try {
      const now = await api('GET', '/api/v1/web/update?fresh=1');
      if (now.lastUpdate?.result === 'update-not-applied') say(now.lastUpdate.message, 'error');
      else if (!now.available) say(`Nothing newer to install. Plenty Connect ${now.version} is up to date.`, 'good');
      else say('It\'s taking a while. Check the updater\'s log in Dockge (plenty-updater).', 'error');
    } catch (e) {
      say(e.message, 'error');
    }
  };
  setTimeout(wait, 6000);
}
/** After an update finished and the page reloaded: "Updated to … · Up to date", once. */
function updatedNotice() {
  let v = null;
  try {
    v = sessionStorage.getItem(UPDATED_KEY);
    sessionStorage.removeItem(UPDATED_KEY);
  } catch { /* nothing to say */ }
  return v === null ? null : message('good', `Updated to ${v || 'the newest version'} · Up to date`);
}
const DAY = 86400000;
async function homePage() {
  const o = state.overview;
  const devices = o.users.flatMap((u) => u.devices.map((d) => ({ ...d, who: u.name })));
  const on = apps().filter((a) => a.on);
  const is = (k) => on.some((a) => a.key === k);
  const asking = apps().filter((a) => a.wanted);
  const quiet = devices.filter((d) => d.synced && Date.now() - d.synced >= 3 * DAY);
  const upd = await updateWaiting();
  const latest = upd?.latest ?? null;
  const made = o.backups?.last ?? null;
  const noBackup = made ? Date.now() - made > 2 * DAY : false;
  // 0.36.0: the server's own health (a failed backup, a nearly full disk) and what teens and children asked for
  const health = await api('GET', '/api/v1/web/health').catch(() => null);
  const ill = (health?.problems ?? []).filter((p) => p.code !== 'update');
  const waiting = ((await api('GET', '/api/v1/web/requests').catch(() => null))?.requests ?? []).filter((r) => r.status === 'waiting');
  const problems = quiet.length + asking.length + (latest ? 1 : 0) + (noBackup ? 1 : 0) + ill.length + waiting.length;
  const line = !devices.length ? `${o.house} · no devices yet` : problems ? `${o.house} · ${plural(problems, 'thing needs', 'things need')} you` : `${o.house} · everything's in step`;
  const make = [is('calendar') ? ['calendars', 'Calendar'] : null, is('notes') ? ['notes', 'Note'] : null, is('todo') ? ['todo', 'To-do list'] : null, is('talk') ? ['contacts', 'Family contact'] : null].filter(Boolean);
  const num = (href, big, l) => h('a', { class: 'number', href }, h('span', { class: 'big' }, big), h('span', { class: 'label' }, l));
  const need = (text, button) => h('div', { class: 'item' }, h('span', { class: 'mark', 'aria-hidden': 'true' }, '!'), h('div', { class: 'grow' }, h('span', {}, text)), button);
  const needs = [
    ...asking.map((a) => need(`${a.wanted.name} is asking to sync ${a.name}.`, h('button', { class: 'btn btn-small btn-primary', onclick: () => setApp(a, true) }, 'Turn on', h('span', { class: 'sr' }, ` ${a.name}`)))),
    ...quiet.map((d) => need(`${d.who}'s ${d.name} hasn't synced for ${Math.floor((Date.now() - d.synced) / DAY)} days.`, h('a', { class: 'btn btn-small', href: `#person=${encodeURIComponent(d.person ?? o.users.find((u) => u.devices.some((x) => x.id === d.id))?.id ?? '')}` }, 'Open', h('span', { class: 'sr' }, ` ${d.name}`)))),
    latest ? need(`Plenty Connect ${latest} is ready to install.`, upd.canUpdate
      ? h('button', { class: 'btn btn-small btn-primary', type: 'button', onclick: () => startUpdate(upd) }, 'Update')
      : h('a', { class: 'btn btn-small', href: '#settings' }, 'How to update')) : null,
    noBackup ? need(`The last backup was ${ago(made)}. Backups run every night after 3 am.`, h('a', { class: 'btn btn-small', href: '#backups' }, 'Backups')) : null,
    ...ill.map((p) => need(`${p.title}. ${p.message}`, h('a', { class: 'btn btn-small', href: '#backups' }, 'Backups'))),
    ...waiting.map((r) => need(`${r.name ?? 'Someone'} asks: ${r.what}`, h('span', { class: 'actions' },
      h('button', { class: 'btn btn-small btn-primary', type: 'button', onclick: () => answerRequest(r, 'allow') }, 'Allow'),
      h('button', { class: 'btn btn-small', type: 'button', onclick: () => answerRequest(r, 'refuse') }, 'Refuse')))),
  ].filter(Boolean);
  const recent = [...devices].filter((d) => d.synced).sort((a, b) => b.synced - a.synced).slice(0, 5);
  return [
    pageHead('Home', line, h('button', { class: 'btn btn-primary', onclick: () => addPhone() }, icon(I.plus, { size: 18 }), 'Add a device')),
    updatedNotice(),
    !o.addresses.home && !o.addresses.away ? message('note', 'Add the server\'s address at home and away from home in Settings, so phones can find it.') : null,
    h('div', { class: 'numbers' }, num('#users', o.users.length, o.users.length === 1 ? 'Person' : 'People'), num('#users', devices.length, devices.length === 1 ? 'Device' : 'Devices'),
      num('#apps', on.length, 'Apps on'), num('#backups', made ? ago(made) : 'None yet', 'Last backup')),
    make.length ? card('Make something new', h('div', { class: 'card-body' }, h('div', { class: 'actions' }, make.map(([coll, l]) => h('button', { class: 'btn', onclick: () => itemDialog(coll) }, icon(I.plus, { size: 18 }), l)))), { sub: 'Shared with who you choose. Add a public link if you like.' }) : null,
    needs.length ? h('section', { class: 'card needs' }, h('div', { class: 'card-head' }, h('h2', {}, 'Needs you')), needs) : null,
    card('Recently synced', recent.length ? recent.map((d) => h('div', { class: 'item' }, h('span', { class: 'ico', 'aria-hidden': 'true' }, icon(I.device)), h('div', { class: 'grow' }, h('span', { class: 'name' }, `${d.who}'s ${d.name}`)), h('span', { class: 'muted' }, ago(d.synced))))
      : h('p', { class: 'empty' }, 'None yet. Use Add a device and scan the code with a Plenty app.')),
  ];
}

/** Allows or refuses what a teen or a child asked for (0.36.0), then shows Home again. */
async function answerRequest(r, how) {
  try {
    await api('POST', `/api/v1/web/requests/${encodeURIComponent(r.id)}/${how}`, {});
    await route();
  } catch (e) {
    await noticeDialog('That didn\'t work', e.message);
  }
}

// ------------------------------------------------------------------ apps: on, off, and each one's page
/** Turns an app on or off (off asks first), then shows its page. */
async function setApp(a, on) {
  if (!on && !await confirmDialog(`Turn off ${a.name}?`, `${a.key === 'restock' ? 'Restock' : `Plenty ${a.name}`} stops syncing on everyone's phones. Phones keep what they have, and what's on the server stays here for when you turn it back on.`, { ok: 'Turn off', danger: true })) return;
  try {
    await api('PUT', `/api/v1/web/apps/${a.key}`, { on });
    state.overview = await api('GET', '/api/v1/web/overview');
    if (location.hash === `#${a.key}`) await route();
    else location.hash = a.key;
  } catch (e) {
    await noticeDialog('That didn\'t work', e.message);
  }
}
/** The Apps page (nothing chosen in the column): On as tiles, then Off, dimmed unless phones are asking. */
function appsPage() {
  const on = apps().filter((a) => a.on);
  const off = apps().filter((a) => !a.on);
  const tile = (a) => h('a', { class: `tile${a.on ? '' : ' off'}${a.wanted ? ' wanted' : ''}`, href: `#${a.key}` }, appIcon(a.key, 52), h('span', {}, a.name), a.wanted ? h('span', { class: 'asking' }, 'Asking') : null);
  return [pageHead('Apps', `${on.length} of ${apps().length} on. Open one to see it, or to turn it on.`),
    on.length ? h('h2', { class: 'label' }, 'On') : null, on.length ? h('div', { class: 'tiles' }, on.map(tile)) : null,
    off.length ? h('h2', { class: 'label' }, 'Off') : null, off.length ? h('div', { class: 'tiles' }, off.map(tile)) : null,
    h('p', { class: 'muted' }, 'Nothing from an app is kept here until you turn it on.')];
}
const fullName = (a) => (a.key === 'restock' || a.key === 'littlejoey' ? a.name : `Plenty ${a.name}`);
function appOffPage(a) {
  return [pageHead(a.name, a.wanted ? `Off · ${a.wanted.name} is asking to sync it` : 'Off', null, appIcon(a.key, 48)),
    h('section', { class: 'card card-body' }, h('h2', {}, `Turn on ${a.name}?`),
      h('p', {}, `${fullName(a)} on your household's phones will keep ${a.syncs} on this server.`),
      a.key === 'talk' ? h('p', {}, 'This covers Plenty Phone, Messages and Contacts too.') : null,
      a.wanted ? h('p', { class: 'actions mid' }, h('span', { class: 'mark', 'aria-hidden': 'true' }, '!'), `${a.wanted.name} tried to sync it ${ago(a.wanted.at)}.`) : h('p', { class: 'muted' }, 'Nothing is sent until you turn it on.'),
      h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', onclick: () => setApp(a, true) }, `Turn on ${a.name}`)))];
}
// 0.35.0 (Declan's web page rule): only calendars, family contacts and the household's notes and lists are shown here;
// every other app's data is only counted and downloaded
const HIDDEN = { calendar: 'Private calendars are', notes: 'Private notes are', todo: 'Private lists are', talk: 'Calls, messages and private contacts are' };
const hiddenNote = (a) => h('p', { class: 'hidden-note' }, icon(I.lock, { size: 20 }), h('span', {}, `${HIDDEN[a.key] ?? 'What\'s in it is'} never shown here. Open ${HIDDEN[a.key]?.startsWith('What') || !HIDDEN[a.key] ? 'it' : 'them'} in ${fullName(a)}, or download ${HIDDEN[a.key] ? 'them' : 'it'}.`.replace(/, or download it\./, a.colls.some((c) => c !== 'mailsettings') ? ', or download it.' : '.')));
const MAKES = { calendar: ['calendars', 'New calendar'], notes: ['notes', 'New note'], todo: ['todo', 'New list'], talk: ['contacts', 'New family contact'] };
async function appParts(key) {
  switch (key) {
    case 'calendar': return calendarsTab();
    case 'notes': return listTab('Notes', [['notes', 'Shared notes', 'Household notes are in a Household folder in Plenty Notes.']], { make: 'notes', emptyText: 'No shared notes yet. Use New note, or share one with everyone in Plenty Notes.', groupWord: 'Folder' });
    case 'todo': return todoTab();
    case 'talk': return listTab('Talk', [['contacts', 'Family contacts', 'Everyone they\'re shared with sees these in Plenty Talk.']], { make: 'contacts', emptyText: 'No family contacts yet. Use New family contact.' });
    case 'warranty': return warrantiesTab();
    case 'plants': return plantsTab();
    case 'maps': return mapsTab();
    case 'music': return musicTab();
    case 'files': case 'gallery': return [card('Sending files', parcelLimits(), { sub: 'How big a file people can send each other through this server.' })];
    default: return [];
  }
}
const tabNow = () => new URLSearchParams(location.hash.split('?')[1] ?? '').get('tab');
/** Public links: each thing shared by a link, what it lets people do, who made it, Copy link and Stop the link. */
async function publicLinksTab(coll, what) {
  const { items } = await api('GET', `/api/v1/web/list/${coll}`);
  const shared = items.filter((it) => it.feed?.on);
  const path = (it) => `/api/v1/web/public/${coll}/${encodeURIComponent(it.id)}`;
  return [card('Public links', shared.length ? shared.map((it) => h('div', { class: 'item' },
    h('div', { class: 'grow' }, h('span', { class: 'name' }, shorten(coll === 'notes' ? noteName(it.label || '') : it.label || '') || '(no name)'),
      h('span', { class: 'muted' }, `${it.feed.mode === 'write' ? 'Read and write' : 'Read only'} · made by ${it.household ? 'the household' : it.owner}`)),
    h('div', { class: 'actions' },
      h('button', { class: 'btn btn-small', type: 'button', onclick: safely(async () => {
        const { link } = await api('GET', path(it));
        if (!link?.url) return noticeDialog('No address yet', 'Add the server\'s address in Settings first, so the link works.');
        await navigator.clipboard.writeText(link.url);
        await noticeDialog('Copied', 'The link is ready to paste.');
      }) }, icon(I.link, { size: 16 }), 'Copy link', h('span', { class: 'sr' }, ` for ${it.label}`)),
      h('button', { class: 'btn btn-small', type: 'button', onclick: () => linkDialog(coll, it, it.label || what) }, 'Change', h('span', { class: 'sr' }, ` the link for ${it.label}`)),
      h('button', { class: 'btn btn-small btn-danger', type: 'button', onclick: async () => {
        if (!await confirmDialog('Stop the link?', 'Nobody can open it any more. Turn it back on later and the same link works again.', { ok: 'Stop the link', danger: true })) return;
        await act(() => api('PUT', path(it), { on: false }));
      } }, 'Stop the link', h('span', { class: 'sr' }, ` for ${it.label}`)))))
    : h('p', { class: 'empty' }, `No public links yet. Open a ${what} in Shared, or make a new one with a public link.`),
  { sub: 'Anyone with a link can open it in a browser, with no app and no sign-in. Only what you share this way is shown.' })];
}
/** Every app's page in one pattern: its tabs, each [id, name, what it shows]. */
function appTabs(a) {
  const k = a.key;
  const t = [];
  const shared = { calendar: () => calendarsTab('shared'), notes: () => appParts('notes'), todo: () => todoTab(), talk: () => appParts('talk') }[k];
  if (shared) t.push(['shared', 'Shared', async () => [...await shared(), hiddenNote(a)]]);
  if (k === 'calendar') t.push(['links', 'Calendar links', () => calendarsTab('links')]);
  if (k === 'calendar') t.push(['public', 'Public links', () => publicLinksTab('calendars', 'calendar')]);
  if (k === 'notes') t.push(['public', 'Public links', () => publicLinksTab('notes', 'note')]);
  if (k === 'todo') t.push(['public', 'Public links', () => publicLinksTab('todo', 'list')]);
  if (k === 'music') t.push(['connections', 'Connections and requests', () => musicTab()]);
  if (k === 'plants') t.push(['identify', 'Identification', () => plantsTab()]);
  if (k === 'warranty') t.push(['defaults', 'Defaults', () => warrantiesTab()]);
  if (k === 'maps') t.push(['regions', 'Regions', () => mapsTab()]);
  if (k === 'find') t.push(['countries', 'Country maps', () => countryMapsTab()], ['home-assistant', 'Home Assistant', () => findHaTab()]);
  if (k === 'refuel') t.push(['prices', 'Prices and chargers', () => refuelTab()]);
  if (k === 'files' || k === 'gallery') t.push(['sending', 'Sending files', () => appParts(k)]);
  t.push(['phones', 'Phones', () => phonesTab(a)]);
  const files = [...a.colls.filter((c) => c !== 'mailsettings').map((c) => [c, state.overview.collections[c]]), ...(k === 'music' ? [['music', 'Song finds, requests and what\'s playing']] : [])];
  if (files.length) t.push(['download', 'Download', () => [card('Download', files.map(([c, name]) => h('div', { class: 'item' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, name), h('span', { class: 'muted' }, COLL_FILE[c] ?? '.json file')), h('div', { class: 'actions' }, h('a', { class: 'btn btn-small', href: `#download?coll=${c}` }, icon(I.down, { size: 16 }), 'Download', h('span', { class: 'sr' }, ` ${name}`)), deleteKindButton(c, name)))), { sub: 'Download: for everyone, or one person. Delete: yours, from Plenty Connect only or everywhere.' }), ...(shared ? [] : [hiddenNote(a)])]]);
  return t;
}
/** Phones: the phones using the app, with their last sync. */
function phonesTab(a) {
  const seen = new Map();
  for (const d of a.devices) {
    const key = `${d.name}\n${d.person}`;
    if (!seen.has(key) || (d.synced ?? 0) > (seen.get(key).synced ?? 0)) seen.set(key, d);
  }
  return [card('Phones', seen.size ? [...seen.values()].map((d) => h('div', { class: 'item' }, h('span', { class: 'ico', 'aria-hidden': 'true' }, icon(I.device)), h('div', { class: 'grow' }, h('span', { class: 'name' }, `${d.person}'s ${d.name}`), h('span', { class: 'muted' }, `${d.app ?? ''} · ${d.synced ? `synced ${ago(d.synced)}` : 'not synced yet'}`))))
    : h('p', { class: 'empty' }, `No phone has synced ${a.name} yet.`), { sub: a.key === 'talk' ? 'Plenty Talk, and Plenty Phone, Messages and Contacts.' : null })];
}
async function appPage(a) {
  if (!a.on) return appOffPage(a);
  if (a.key === 'restock') return restockPage({ h, I, icon, api, card, message, field, modal, cancelButton, confirmDialog, noticeDialog, askDialog, fieldError, clearErrors, newPassField, switchBtn, qrSvg, pageHead, appIcon, ago, size, plural, uid, dateOf, setApp, state, app: a, headMenu, headActions, rerender: () => route() });
  const mk = MAKES[a.key];
  const sub = a.synced ? `On · last synced ${ago(a.synced)}` : 'On · nothing has synced yet';
  const tabs = appTabs(a);
  const now = tabs.find(([id]) => id === tabNow()) ?? tabs[0];
  const privateOnly = !tabs.some(([id]) => !['phones', 'download'].includes(id));
  const parts = await now[2]();
  return [
    pageHead(a.name, a.key === 'talk' ? `${sub} · includes Phone, Messages and Contacts` : sub,
      headActions(mk ? h('button', { class: 'btn btn-primary', onclick: () => itemDialog(mk[0]) }, icon(I.plus, { size: 18 }), mk[1]) : null,
        headMenu(a.name, [a.colls.length ? { label: 'Put back deleted things', href: `#deleted?app=${a.key}`, icon: I.bin } : null, { label: `Turn off ${a.name}`, danger: true, onclick: () => setApp(a, false) }])),
      appIcon(a.key, 48)),
    privateOnly ? hiddenNote(a) : null,
    h('nav', { class: 'tabs', 'aria-label': `${a.name}'s parts` }, tabs.map(([id, name]) => h('a', { href: `#${a.key}?tab=${id}`, 'aria-current': id === now[0] ? 'page' : null }, name))),
    ...parts,
  ];
}

/** A person's ⋮: Rename, Make admin or Stop being admin, Set a passphrase, Download their data, Remove (red). */
function personMenu(p, { full = true } = {}) {
  const you = p.id === state.overview.me?.id;
  return headMenu(p.name, [
    { label: 'Rename', onclick: () => askDialog(`Rename ${p.name}`, 'Name', {
      value: p.name, hint: 'Shown on every phone in the household. Nobody else here can have the same name.', codes: ['name', 'name-taken'], save: async (name) => { await api('PATCH', `/api/v1/web/people/${p.id}`, { name }); await refresh(); },
    }) },
    full && !you ? { label: p.admin ? 'Stop being admin' : 'Make admin', onclick: () => toggleAdmin(p) } : null,
    full && p.admin && !you ? { label: 'Set a passphrase', onclick: () => passphraseDialog(p) } : null,
    full ? { label: 'Download their data', href: `#download?person=${encodeURIComponent(p.id)}`, icon: I.down } : null,
    !you ? { label: `Remove ${p.name}`, danger: true, onclick: () => removePerson(p) } : null,
  ]);
}
async function toggleAdmin(p) {
  if (!p.admin && !await confirmDialog(`Make ${p.name} an admin?`, 'Admins can open this page and change everything on the server, from here or from their phone, and look after the household\'s calendars, notes, lists and contacts.', { ok: 'Make admin' })) return;
  if (p.admin && !await confirmDialog(`${p.name} stops being an admin?`, 'They can no longer open this page. Their devices keep syncing.', { ok: 'Stop being admin' })) return;
  await act(() => api('PATCH', `/api/v1/web/people/${p.id}`, { admin: !p.admin }));
}
const roleLine = (p) => (p.admin ? 'Admin · can use the Plenty Connect app and this page' : 'Not an admin');
const addPersonButton = () => h('button', { class: 'btn btn-primary', onclick: () => askDialog('Add a person', 'Their name', {
  ok: 'Add', hint: 'As the household knows them. You can add their devices next.', codes: ['name', 'name-taken'], save: async (name) => { await api('POST', '/api/v1/web/people', { name }); await refresh(); },
}) }, icon(I.plus, { size: 18 }), 'Add a person');

/** People: Everyone (each person's card, with their devices). */
async function usersTab() {
  const o = state.overview;
  const { users, removed } = await api('GET', '/api/v1/web/users');
  const blocks = users.map((p) => {
    const you = p.id === o.me?.id;
    return h('section', { class: 'card user-card' },
      h('div', { class: 'card-head' },
        h('div', { class: 'head-title' }, initial(p.name),
          h('div', {}, h('h2', {}, h('a', { class: 'plain', href: `#person=${encodeURIComponent(p.id)}` }, p.name, you ? ' (you)' : '')), h('p', {}, roleLine(p)))),
        h('div', { class: 'actions mid' },
          h('button', { class: 'btn btn-small', onclick: () => addPhone(p.id) }, icon(I.plus, { size: 16 }), 'Add a device', h('span', { class: 'sr' }, ` for ${p.name}`)),
          personMenu(p))),
      p.devices.length ? p.devices.map((d) => deviceItem(d, { actions: true })) : h('p', { class: 'empty' }, `No devices yet. Use Add a device and scan the code on ${p.name}'s phone or tablet.`));
  });
  return [
    pageHead('People and devices', 'Each person, their phones and tablets, and the Plenty apps on them', addPersonButton()),
    ...blocks,
    recycleBin(removed),
  ];
}

/** A person (chosen in the column): their devices, then Access. */
async function personPage(id) {
  const o = state.overview;
  const { users } = await api('GET', '/api/v1/web/users');
  const p = users.find((u) => u.id === id);
  if (!p) return [pageHead('People'), message('note', 'That person isn\'t on this server any more.')];
  const you = p.id === o.me?.id;
  const aid = uid('admin');
  const access = [
    !you ? h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: aid }, 'Admin'), h('span', { class: 'muted', id: `${aid}-d` }, 'Can use the Plenty Connect app and this page')),
      switchBtn(aid, !!p.admin, () => toggleAdmin(p), { describedby: `${aid}-d` })) : null,
    p.admin ? h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'Passphrase for this page'), h('span', { class: 'muted' }, p.hasPassphrase ? 'Set' : 'Not set: they sign in with their phone')),
      !you ? h('button', { class: 'btn btn-small', onclick: () => passphraseDialog(p) }, p.hasPassphrase ? 'Change' : 'Set a passphrase') : h('a', { class: 'btn btn-small', href: '#settings' }, 'In Settings')) : null,
  ].filter(Boolean);
  return [
    pageHead(you ? `${p.name} (you)` : p.name, `${p.admin ? 'Admin' : 'Not an admin'} · ${plural(p.devices.length, 'device')}`,
      headActions(h('button', { class: 'btn btn-primary', onclick: () => addPhone(p.id) }, icon(I.plus, { size: 18 }), 'Add a device'), personMenu(p, { full: false })), initial(p.name, true)),
    card('Devices', p.devices.length ? p.devices.map((d) => deviceItem(d, { actions: true })) : h('p', { class: 'empty' }, `No devices yet. Use Add a device and scan the code on ${p.name}'s phone or tablet.`),
      { sub: 'Remove a device and every Plenty app on it stops syncing.' }),
    card('Access', [...access, personExtras(p)]),
    h('div', { class: 'actions' }, h('a', { class: 'btn', href: `#download?person=${encodeURIComponent(p.id)}` }, icon(I.down, { size: 18 }), 'Download their data')),
  ];
}

/**
 * Under each person: whether they may share calendar links, their Mail settings backups (phone, time, accounts: never
 * what's in them, with Delete), who they are on the music server and their Lidarr requests, and files waiting for them.
 */
function personExtras(p) {
  const rows = [];
  const lid = uid('share-links');
  rows.push(h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: lid }, 'Share calendar links'),
    h('span', { class: 'muted', id: `${lid}-d` }, 'Can make view-only links to their calendars for people outside the house. Turning it off turns their links off.')),
  switchBtn(lid, p.shareLinks !== false, () => act(() => api('PATCH', `/api/v1/web/people/${p.id}`, { shareLinks: p.shareLinks === false })), { describedby: `${lid}-d` })));
  for (const b of p.mailBackups ?? []) {
    rows.push(h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'Mail settings backup'),
      h('span', { class: 'muted' }, [b.phone ?? 'A phone', `made ${ago(b.at)}`, b.accounts != null ? plural(b.accounts, 'account') : null, 'locked with their passphrase'].filter(Boolean).join(' · '))),
    h('button', { class: 'btn btn-small btn-danger', onclick: async () => {
      if (!await confirmDialog('Delete this Mail settings backup?', `It goes to Recently deleted for 30 days. ${p.name}'s email and Plenty Mail on their phone aren't touched.`, { ok: 'Delete', danger: true })) return;
      await act(() => api('DELETE', `/api/v1/web/records/mailsettings/${encodeURIComponent(b.id)}`));
    } }, 'Delete', h('span', { class: 'sr' }, ` the Mail settings backup from ${b.phone ?? 'a phone'}`))));
  }
  const m = p.music;
  if (m?.links?.length || m?.requestCount) {
    rows.push(h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'Music'),
      m.links?.length ? h('span', { class: 'muted' }, m.links.map((l) => `${l.user} on ${l.server}`).join(' · ')) : null,
      m.requestCount ? h('span', { class: 'muted' }, plural(m.requestCount, 'request')) : null)));
  }
  // 0.31.0: what they keep on the server, and their room (an admin sets it; 0 means no limit)
  const st = p.storage;
  if (st && typeof st.used === 'number') {
    const room = st.limit ? `${size(st.used)} of ${size(st.limit)}` : `${size(st.used)} · no limit`;
    rows.push(h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'Storage on the server'),
      h('span', { class: 'muted' }, `${room}${st.ownGb == null ? ' (the server\'s own limit)' : ''}`)),
    h('button', { class: 'btn btn-small', onclick: () => askDialog(`${p.name}'s storage`, 'Gigabytes they can keep on the server', {
      value: st.ownGb == null ? '' : String(st.ownGb), ok: 'Save', maxlength: 8, empty: 'Type a number of gigabytes, or 0 for no limit.',
      hint: 'Their things, files and backups count. 0 means no limit.', codes: ['storage'],
      save: (v) => {
        const gb = Number(v.replace(',', '.'));
        if (!Number.isFinite(gb) || gb < 0) return Promise.reject(Object.assign(new Error('Type a number of gigabytes, or 0 for no limit.'), { code: 'storage' }));
        return api('PATCH', `/api/v1/web/people/${p.id}`, { storageGb: gb }).then(() => refresh());
      },
    }) }, 'Change', h('span', { class: 'sr' }, ` ${p.name}'s storage`))));
  }
  const f = p.parcels;
  if (f && (f.waiting || f.sent)) {
    rows.push(h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'Files and photos waiting'),
      h('span', { class: 'muted' }, [f.waiting ? `${f.waiting} for ${p.name} (${size(f.waitingBytes)})` : null, f.sent ? `${f.sent} sent, not picked up yet (${size(f.sentBytes)})` : null].filter(Boolean).join(' · ')))));
  }
  return h('div', { class: 'person-extra' }, rows);
}

// ------------------------------------------------------------------ sharing, the same words everywhere
const SHARES = [['private', 'Only admins'], ['household:view', 'Everyone in the household (view only)'], ['household', 'Everyone in the household (can edit)'], ['people', 'Pick people…']];
const EDIT_INFO = 'Can edit: they can add, change and delete what\'s in it. View only: they can see it, nothing else. Only the owner can change who it\'s shared with, or delete it.';
/** Splits a share into its parts (the same rules as the server's parseShare). */
function shareParts(share) {
  const [base0, extra = ''] = String(share || 'private').split(';');
  let base = base0;
  let view = false;
  if (base.endsWith(':view')) { view = true; base = base.slice(0, -5); }
  const rights = {};
  const add = (part, dflt) => { const [id, r] = part.split('='); if (id) rights[id] = r === 'view' || r === 'edit' ? r : dflt; };
  if (base === 'household') { extra.split(',').filter(Boolean).forEach((p) => add(p, view ? 'view' : 'edit')); return { kind: 'household', view, rights }; }
  if (base.startsWith('people:')) { base.slice(7).split(',').filter(Boolean).forEach((p) => add(p, view ? 'view' : 'edit')); return { kind: 'people', view, rights }; }
  return { kind: 'private', view: false, rights };
}
/**
 * Who can see it (handover §10): everyone in the household (can edit, or view only), chosen people (each can edit or
 * view only), or only admins. value() gives the share.
 */
function sharePicker(cur = 'household:view', id = uid('share')) {
  const people = state.overview?.people ?? [];
  const parts = shareParts(cur);
  const now = parts.kind === 'people' ? 'people' : cur.split(';')[0] === 'household:view' ? 'household:view' : parts.kind === 'household' ? 'household' : 'private';
  const CHOICES = [['household', 'Everyone in the household', 'Can add, change and delete'], ['household:view', 'Everyone in the household, view only', 'Can see it, nothing else'],
    ['people', 'Chosen people', 'Each person can edit or view only'], ['private', 'Only admins', 'Nobody else sees it']];
  const rows = people.map((p) => {
    const r = parts.rights[p.id] ?? 'none';
    const pid = uid('pick');
    const pick = h('select', { id: pid, 'data-person': p.id },
      [['none', 'Not shared'], ['view', 'View only'], ['edit', 'Can edit']].map(([v, t]) => h('option', { value: v, selected: v === r ? true : null }, t)));
    return h('div', { class: 'pick-row' }, h('label', { class: 'pick-name', for: pid }, p.name), pick);
  });
  const more = h('div', { class: 'pick', hidden: now !== 'people', role: 'group', 'aria-label': 'What each person can do' }, rows,
    h('p', { class: 'hint pick-note' }, 'ⓘ Edit means add, change and delete.'));
  const radios = CHOICES.map(([v, t, line]) => {
    const rid = uid('who');
    const r = h('input', { type: 'radio', name: `${id}-who`, id: rid, value: v, checked: v === now ? true : null, onchange: () => { more.hidden = v !== 'people'; } });
    return h('label', { class: 'radio-row', for: rid }, r, h('span', { class: 'grow' }, h('span', { class: 'name' }, t), h('span', { class: 'hint' }, line)));
  });
  const wrap = h('fieldset', { class: 'field wide plain who' }, h('legend', {}, 'Who can see it'), h('div', { class: 'radios' }, radios), more);
  wrap.value = () => {
    const v = wrap.querySelector('input[type=radio]:checked')?.value ?? 'household';
    if (v !== 'people') return v;
    const picked = [...more.querySelectorAll('select[data-person]')].filter((x) => x.value !== 'none').map((x) => `${x.dataset.person}=${x.value}`);
    if (!picked.length) throw Object.assign(new Error('Pick at least one person, or another choice.'), { code: 'share' });
    return `people:${picked.join(',')}`;
  };
  return wrap;
}

// ------------------------------------------------------------------ the household's own things
// the server takes names and titles up to 60 characters, a contact's notes up to 5000
const KINDS = {
  calendars: { one: 'calendar', title: 'New calendar', fields: (d) => [field('Name', 'name', { value: d.name ?? '', maxlength: 60, autocomplete: 'off', hint: 'Like "Family" or "Bins".' }), colourField(d.color ?? '#3A8F5C', 'Everyone sees this colour to start with, and can change it on their own phone.')] },
  todo: { one: 'list', title: 'New list', fields: (d) => [field('Name', 'name', { value: d.name ?? '', maxlength: 60, autocomplete: 'off', hint: 'Like "Groceries" or "Weekend jobs".' }), colourField(d.color ?? '#2FBF71', 'Shown next to the list in Plenty To Do.'), checkField('It\'s a shopping list', 'shopping', !!d.shopping, 'Shown with the other shopping lists on this page.')] },
  notes: { one: 'note', title: 'New note', codes: { name: 'title' }, fields: (d) => [field('Title', 'title', { value: d.title ?? '', maxlength: 60, autocomplete: 'off', hint: 'Up to 60 characters. In Plenty Notes, it\'s in the Household folder.' }), textArea('Note', 'text', d.text ?? '', 500000)] },
  contacts: { one: 'family contact', title: 'New family contact', fields: (d) => [field('Name', 'name', { value: d.name ?? '', maxlength: 60, autocomplete: 'off' }), field('Phone numbers', 'phones', { value: (d.phones ?? []).join(', '), type: 'tel', autocomplete: 'off', hint: 'Separate more than one with commas.' }), field('Email addresses', 'emails', { value: (d.emails ?? []).join(', '), autocomplete: 'off', autocapitalize: 'off', spellcheck: 'false', hint: 'Separate more than one with commas.' }), textArea('Notes', 'notes', d.notes ?? '', 5000)] },
};
function checkField(label, name, on, hint) {
  const id = uid(`f-${name}`);
  return h('div', { class: 'field wide' }, h('label', { class: 'check', for: id }, h('input', { id, name, type: 'checkbox', checked: on ? true : null, 'aria-describedby': hint ? `${id}-hint` : null }), ` ${label}`), hint ? h('span', { class: 'hint', id: `${id}-hint` }, hint) : null);
}
const SWATCHES = [['#3A8F5C', 'Green'], ['#2F6FDB', 'Blue'], ['#8E44AD', 'Purple'], ['#D35400', 'Orange'], ['#C0392B', 'Red']];
function colourField(v, hint) {
  const id = uid('f-color');
  const input = h('input', { id, name: 'color', type: 'color', value: v, 'aria-label': 'Another colour', 'aria-describedby': `${id}-hint` });
  const mark = () => sw.forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.c.toLowerCase() === input.value.toLowerCase())));
  const sw = SWATCHES.map(([c, name]) => {
    const b = h('button', { type: 'button', class: 'swatch', 'data-c': c, 'aria-label': name, onclick: () => { input.value = c; mark(); } });
    b.style.background = c;
    return b;
  });
  input.addEventListener('input', mark);
  mark();
  return h('div', { class: 'field' }, h('span', {}, 'Colour'), h('div', { class: 'swatches', role: 'group', 'aria-label': 'Colour' }, sw, input), h('span', { class: 'hint', id: `${id}-hint` }, hint));
}
function textArea(label, name, v, maxlength) {
  const id = uid(`f-${name}`);
  return h('label', { class: 'field wide', for: id }, label, h('textarea', { id, name, rows: 8, maxlength, text: v }));
}
const listOf = (v) => String(v ?? '').split(',').map((x) => x.trim()).filter(Boolean);
/** Make or change one of the household's things, in a dialog. */
async function itemDialog(coll, id) {
  const k = KINDS[coll];
  let cur = { data: {}, share: coll === 'notes' || coll === 'todo' ? 'household' : 'household:view' };
  if (id) cur = await api('GET', `/api/v1/web/items/${coll}/${id}`);
  const { dlg, body, foot, box: form } = modal(id ? `Change ${cur.data.name ?? cur.data.title ?? 'this'}` : k.title, { wide: true, form: true });
  const err = h('div');
  const share = sharePicker(cur.share);
  body.append(
    h('div', { class: 'form' }, k.fields(cur.data), share),
    ['calendars', 'notes', 'todo'].includes(coll) && !id ? linkPick(() => (form.elements.name ?? form.elements.title)?.value.trim()) : null,
    h('p', { class: 'muted' }, 'It belongs to the household: every admin can change, delete or re-share it, and it stays if an admin leaves. Shared with only some people, it isn\'t shown on this page: change it in its app.'),
    err);
  foot.append(cancelButton(dlg), h('button', { class: 'btn btn-primary', type: 'submit' }, id ? 'Save' : `Make ${k.one}`));
  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    err.replaceChildren();
    clearErrors(form);
    const f = form.elements;
    const first = f.name ?? f.title;
    if (first && !first.value.trim()) return fieldError(first, coll === 'notes' ? 'Give it a title.' : 'Give it a name.');
    const btn = form.querySelector('button[type=submit]');
    btn.disabled = true;
    try {
      const body2 = { share: share.value() };
      for (const n of ['name', 'title', 'text', 'color', 'notes']) if (f[n]) body2[n] = f[n].value;
      if (f.shopping) body2.shopping = f.shopping.checked;
      if (f.phones) body2.phones = listOf(f.phones.value);
      if (f.emails) body2.emails = listOf(f.emails.value);
      const made = await api(id ? 'PATCH' : 'POST', `/api/v1/web/items/${coll}${id ? `/${id}` : ''}`, body2);
      dlg.close();
      const mode = f.link?.value;
      if (!id && mode) {
        const label = body2.name ?? body2.title;
        await api('PUT', `/api/v1/web/public/${coll}/${made.id}`, { mode }).catch((e) => noticeDialog('The link wasn\'t made', e.message));
        await linkDialog(coll, { id: made.id }, label);
      }
      await route();
    } catch (ex) {
      showError(form, err, ex, k.codes ?? {});
    } finally {
      btn.disabled = false;
    }
  });
  dlg.showModal();
  form.querySelector('input')?.focus();
}

/** Which phone something came from: " · from Pixel 8", and whether that phone's copy is waiting to come back. */
function phoneWords(it) {
  if (!it.phone) return '';
  if (it.phoneGone === 'replaced') return ` · from an old install on ${it.phone} (comes back when the app is updated)`;
  if (it.phoneGone === 'removed') return ` · from ${it.phone}, which is off the server`;
  return ` · from ${it.phone}`;
}
/** A long name shortened at a word, with "…" (the server sends at most 120 characters). */
const shorten = (t, max = 90) => {
  if (t.length <= max) return t;
  const cut = t.slice(0, max);
  const at = cut.lastIndexOf(' ');
  return `${(at > max * 0.6 ? cut.slice(0, at) : cut).replace(/[\s.,;:–-]+$/, '')}…`;
};
/** A note's photos and files: each downloads as a file (never opened on this page); a locked note's stay locked. */
function noteFiles(it) {
  return h('span', { class: 'files' }, it.files.map((f) => (f.hash
    ? h('a', { class: 'chip file', href: `/api/v1/web/files/${f.hash}?name=${encodeURIComponent(f.name)}`, download: f.name }, icon(I.down, { size: 14 }), f.name, h('span', { class: 'muted' }, ` · ${size(f.size || 0)}`), h('span', { class: 'sr' }, ' (download)'))
    : h('span', { class: 'chip file' }, icon(I.lock, { size: 14 }), f.name, h('span', { class: 'sr' }, ' (locked)')))));
}
/** A note's name as people know it: the file name, without its folder or ".md". */
const noteName = (label) => String(label).split('/').pop().replace(/\.md$/i, '');

/**
 * Lists of things on the server, one card per collection: [coll, heading, sub]. Rows line up in columns (what it is,
 * who sees it, and the buttons when the card has any).
 */
async function listTab(title, colls, { emptyText, groupWord, make, keep }) {
  const parts = [];
  for (const [coll, heading, sub0] of colls) {
    let items = [];
    let sub = sub0;
    try {
      const res = await api('GET', `/api/v1/web/list/${coll}`);
      items = res.items;
      // Notes' templates are their owners' own: counted, never listed
      if (res.templates) sub = sub0;
    } catch (e) {
      parts.push(message('error', e.message));
      continue;
    }
    if (make && coll === make) items = items.filter((it) => !(coll === 'calendars' && it.kind === 'link'));
    if (keep) items = items.filter(keep);
    const meId = state.overview.me?.id;
    const withActs = (make === coll && items.some((it) => it.household)) || items.some((it) => meId && it.ownerId === meId);
    const rows = items.map((it) => {
      const dot = it.color ? h('span', { class: 'dot', 'aria-hidden': 'true' }) : null;
      if (dot) dot.style.background = it.color;
      const mine = make === coll && it.household;
      const ownOnly = !mine && meId && it.ownerId === meId;
      const full = coll === 'notes' ? noteName(it.label || '') : it.label || '';
      const label = shorten(full) || '(no name)';
      return h('div', { class: `item cols${withActs ? ' with-acts' : ''}` },
        h('div', { class: 'grow' },
          h('span', { class: 'name', title: label !== full ? full : null }, dot, label, it.locked ? h('span', { class: 'badge' }, 'LOCKED') : null, it.household ? h('span', { class: 'badge' }, 'HOUSEHOLD') : null, it.feed?.on ? h('span', { class: 'badge' }, it.feed.mode === 'write' ? 'PUBLIC, READ AND WRITE' : 'PUBLIC LINK') : null),
          it.group && groupWord && !it.household ? h('span', { class: 'muted' }, `${groupWord}: ${it.group}`) : null,
          it.sub ? h('span', { class: 'muted' }, it.sub) : null,
          it.phones?.length || it.emails?.length ? h('span', { class: 'muted' }, [...(it.phones ?? []), ...(it.emails ?? [])].join(' · ')) : null,
          it.nutrition && Object.keys(it.nutrition).length ? h('span', { class: 'muted' }, `Per serve: ${Object.entries(it.nutrition).map(([k, v]) => `${k} ${v}`).join(' · ')}`) : null,
          it.files?.length ? noteFiles(it) : null),
        h('div', { class: 'grow' }, h('span', {}, it.share), h('span', { class: 'muted' }, `${it.owner}${phoneWords(it)} · changed ${ago(it.updated)}`)),
        withActs ? h('div', { class: 'actions' }, mine ? [
          // a locked note is changed only in Plenty Notes (saving over it here would lose it)
          it.locked ? h('span', { class: 'muted' }, 'Change it in Plenty Notes') : h('button', { class: 'btn btn-small', onclick: () => itemDialog(coll, it.id) }, icon(I.edit, { size: 16 }), 'Change', h('span', { class: 'sr' }, ` ${label}`)),
          coll === 'calendars' ? h('button', { class: 'btn btn-small', onclick: () => eventDialog(it) }, icon(I.plus, { size: 16 }), 'Event', h('span', { class: 'sr' }, ` in ${label}`)) : null,
          !it.locked && ['calendars', 'notes', 'todo'].includes(coll) ? h('button', { class: 'btn btn-small', onclick: () => linkDialog(coll, it, label) }, icon(I.link, { size: 16 }), 'Public link', h('span', { class: 'sr' }, ` for ${label}`)) : null,
          h('button', { class: 'btn btn-small btn-danger', onclick: () => deleteDialog({ colls: [coll], ids: [it.id], whose: 'household', what: `“${label}”${coll === 'calendars' ? ' and its events' : coll === 'todo' ? ' and its to-dos' : ''}` }) }, 'Delete', h('span', { class: 'sr' }, ` ${label}`))]
          : ownOnly ? [h('button', { class: 'btn btn-small btn-danger', onclick: () => deleteDialog({ colls: [coll], ids: [it.id], what: `“${label}”` }) }, 'Delete', h('span', { class: 'sr' }, ` ${label}`))] : null) : null);
    });
    parts.push(card(heading, rows.length ? rows : h('p', { class: 'empty' }, emptyText), { sub }));
  }
  return parts;
}

// ------------------------------------------------------------------ deleting data (0.35.5, Declan: "you can download data, but you can't delete it")
/**
 * Delete data: one or more kinds ("All my contacts"), or single things where the page lists them. Says exactly what
 * goes (asked of the server first), offers Download a copy first, and lets the person choose: from Plenty Connect only
 * (phones keep theirs and never send them again) or everywhere (phones take theirs off, into the app's bin where it has
 * one). A whole kind needs DELETE typed. Only your own things, or the household's, can be deleted.
 */
async function deleteDialog({ colls, ids = null, whose = 'mine', what }) {
  const ask = { colls, ...(ids ? { ids } : {}), whose };
  let pre;
  try {
    pre = await api('POST', '/api/v1/web/delete/preview', ask);
  } catch (e) {
    return noticeDialog('That can\'t be deleted', e.message);
  }
  if (!pre.total) return noticeDialog('Nothing to delete', whose === 'household' ? 'The household has none of that on this server.' : 'You have none of that on this server.');
  const all = !ids;
  const { dlg, body, foot, box } = modal(`Delete ${what}?`, { form: true, wide: true });
  const lines = pre.kinds.filter((k) => k.count).map((k) => h('li', {}, `${k.count.toLocaleString()} · ${k.name}${k.asked ? '' : ' (inside what goes)'}`));
  body.append(h('p', {}, `This deletes ${plural(pre.total, 'thing').replace(/^\d+/, (n) => Number(n).toLocaleString())} ${whose === 'household' ? 'of the household\'s' : 'of yours'} from Plenty Connect:`), h('ul', { class: 'del-list' }, lines));
  const me = state.overview.me?.id;
  const dl = h('div', { class: 'actions' }, [...new Set(pre.kinds.filter((k) => k.count).map((k) => k.c))].filter((c) => c !== 'mailsettings').slice(0, 4).map((c) => h('a', {
    class: 'btn btn-small', href: `#download?coll=${encodeURIComponent(c)}${whose === 'mine' && me ? `&person=${encodeURIComponent(me)}` : ''}`, onclick: () => dlg.close(),
  }, icon(I.down, { size: 16 }), 'Download a copy first', h('span', { class: 'sr' }, ` of ${pre.kinds.find((k) => k.c === c)?.name ?? c}`))));
  body.append(dl);
  const CHOICES = [
    ['connect', 'Delete from Plenty Connect only', 'Your phones keep their copies and won\'t send these again. Something made again later on a phone is new, so it syncs as usual.'],
    ['everywhere', 'Delete everywhere', 'Phones take theirs off at their next sync, into the app\'s bin where it has one.'],
  ];
  const name = uid('del-where');
  const radios = CHOICES.map(([v, l, line], i) => {
    const rid = uid('del');
    return h('label', { class: 'radio-row', for: rid }, h('input', { type: 'radio', name, id: rid, value: v, checked: i === 0 ? true : null }), h('span', { class: 'grow' }, h('span', { class: 'name' }, l), h('span', { class: 'hint' }, line)));
  });
  body.append(h('fieldset', { class: 'field wide plain' }, h('legend', {}, 'Where to delete it'), h('div', { class: 'radios' }, radios)));
  body.append(h('p', { class: 'muted' }, 'It goes to Recently deleted on this server for 30 days, where you can put it back.'));
  const typed = all ? field('Type DELETE to confirm', 'confirm', { autocomplete: 'off', maxlength: 10, hint: 'In capitals.' }) : null;
  if (typed) body.append(typed);
  const err = h('div');
  body.append(err);
  const go = h('button', { class: 'btn btn-danger-solid', type: 'submit' }, 'Delete');
  const no = cancelButton(dlg);
  foot.append(no, go);
  box.addEventListener('submit', async (e) => {
    e.preventDefault();
    clearErrors(box);
    err.replaceChildren();
    const where = box.querySelector(`input[name="${name}"]:checked`)?.value;
    const input = typed?.querySelector('input');
    if (input && input.value.trim() !== pre.confirm) return fieldError(input, `Type ${pre.confirm} to delete all of it.`);
    go.disabled = true;
    try {
      const r = await api('POST', '/api/v1/web/delete', { ...ask, where, ...(input ? { confirm: input.value.trim() } : {}) });
      dlg.close();
      await noticeDialog('Deleted', `${plural(r.deleted, 'thing')} deleted ${where === 'connect' ? 'from Plenty Connect. Your phones keep theirs.' : 'everywhere. Phones take theirs off at their next sync.'}`);
      await refresh();
    } catch (ex) {
      go.disabled = false;
      err.replaceChildren(message('error', ex.message));
    }
  });
  return new Promise((resolve) => {
    dlg.addEventListener('close', () => resolve());
    dlg.showModal();
    no.focus();
  });
}
/** A kind's Delete button, beside its Download. */
const deleteKindButton = (c, name, whose = 'mine') => h('button', { class: 'btn btn-small btn-danger', type: 'button', onclick: () => deleteDialog({ colls: [c], whose, what: `${whose === 'household' ? 'the household\'s' : 'all your'} ${name.toLowerCase()}` }) }, icon(I.bin, { size: 16 }), 'Delete', h('span', { class: 'sr' }, ` ${name}`));

function downloadTab() {
  const o = state.overview;
  const want = new URLSearchParams(location.hash.split('?')[1] ?? '').get('person');
  const who = h('select', { id: 'dl-who', class: 'fit' }, h('option', { value: '*' }, 'Everyone'), [...o.people, ...(o.removed ?? [])].map((p) => h('option', { value: p.id, selected: p.id === want ? true : null }, p.gone ? `${p.name} (recycle bin)` : p.name)));
  // a password on the file: recommended (it may be copied to a phone, emailed or left in Downloads), but it can be skipped
  const protect = h('input', { type: 'checkbox', id: 'dl-protect', checked: true });
  const pass = h('input', { type: 'password', id: 'dl-pass', name: 'password', autocomplete: 'new-password', maxlength: 200, 'aria-describedby': 'dl-pass-hint', ...{ 'data-1p-ignore': 'true', 'data-lpignore': 'true' } });
  const passField = h('label', { class: 'field wide fit', for: 'dl-pass' }, 'Password for the file', pass,
    h('span', { class: 'hint', id: 'dl-pass-hint' }, 'At least 8 characters; 12 or more (a few words) is much harder to guess. The file comes as an encrypted .zip: open it with this password in 7-Zip, a phone\'s file manager, or the zip tools on a Mac or Linux. Windows\' own File Explorer can\'t open it: use 7-Zip.'));
  const out = h('div');
  const form = h('form', { class: 'card-body', novalidate: true });
  const passProblem = () => (protect.checked && pass.value.length < 8 ? 'Choose a password of at least 8 characters, or untick Lock the file with a password.' : null);
  protect.addEventListener('change', () => {
    passField.hidden = !protect.checked;
    clearErrors(form);
  });
  // checked as you type (once something's typed), and again before each download
  pass.addEventListener('input', () => {
    if (pass.getAttribute('aria-invalid') && !passProblem()) clearErrors(form);
  });
  pass.addEventListener('blur', () => { if (pass.value && passProblem()) fieldError(pass, passProblem(), { focus: false }); });
  // Enter in the password: check it, then on to the list of files
  pass.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    clearErrors(form);
    const problem = passProblem();
    if (problem) return fieldError(pass, problem);
    out.replaceChildren(message('good', 'Password set. Now pick what to download.'));
    form.querySelector('.dl')?.focus();
  });
  const go = async (coll) => {
    out.replaceChildren();
    clearErrors(form);
    const q = who.value === '*' ? '' : `?person=${encodeURIComponent(who.value)}`;
    if (!protect.checked) {
      if (!await confirmDialog('Download without a password?', 'Anyone who gets the file can read it. A password is recommended if it will be copied, emailed or shared.', { ok: 'Download' })) return;
    } else {
      const problem = passProblem();
      if (problem) return fieldError(pass, problem);
      if (pass.value.length < 12 && !await confirmDialog('Use a short password?', 'Passwords under 12 characters are much easier to guess. A few random words, like "bin night kettle reef", is better.', { ok: 'Use it anyway' })) return;
    }
    // fetched (not just opened), so when it can't be made (too big: 413) the reason shows here
    out.replaceChildren(message('note', 'Making the file…'));
    try {
      const r = protect.checked
        ? await fetch(`/api/v1/web/download/${coll}`, { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ person: who.value, password: pass.value }) })
        : await fetch(`/api/v1/web/download/${coll}${q}`, { credentials: 'same-origin' });
      if (!r.ok) {
        const e = await r.json().catch(() => null);
        throw Object.assign(new Error(e?.message ?? 'The server didn\'t answer properly. Check it is running.'), { code: e?.error });
      }
      const name = /filename="([^"]+)"/.exec(r.headers.get('content-disposition') ?? '')?.[1] ?? `plenty-${coll}.zip`;
      const url = URL.createObjectURL(await r.blob());
      const a = h('a', { href: url, download: name });
      document.body.append(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 60_000);
      out.replaceChildren(message('good', protect.checked ? `Downloaded ${name}, protected with your password.` : `Downloaded ${name}.`));
    } catch (ex) {
      showError(form, out, ex);
    }
  };
  form.addEventListener('submit', (e) => {
    e.preventDefault();
    if (e.submitter?.value) go(e.submitter.value);
  });
  // Mail's backups are locked with each person's passphrase: there's nothing readable to download
  const appOf = (coll) => (coll === 'all' ? 'connect' : coll === 'music' ? 'music' : apps().find((x) => x.colls.includes(coll))?.key ?? 'connect');
  const buttons = [['all', 'Everything'], ...Object.entries(o.collections).filter(([coll]) => coll !== 'mailsettings'), ['music', 'Music: song finds, requests and what\'s playing']].map(([coll, name]) => h('button', { class: `dl${coll === 'all' ? ' dl-all' : ''}`, type: 'submit', name: 'coll', value: coll },
    appIcon(appOf(coll), 32),
    h('span', { class: 'dl-text' }, h('span', { class: 'dl-name' }, name), h('span', { class: 'sr' }, ', '), h('span', { class: 'muted' }, coll === 'all' ? 'Every kind below in one .zip' : COLL_FILE[coll] ?? '.json file')),
    icon(I.down, { size: 20 })));
  form.append(
    h('h2', {}, 'Whose data'),
    h('label', { class: 'field wide fit', for: 'dl-who' }, 'Whose', who),
    h('label', { class: 'check', for: 'dl-protect' }, protect, ' Lock the file with a password (recommended)'),
    passField,
    out,
    h('h2', { class: 'dl-head' }, 'Choose what to download'),
    h('div', { class: 'downloads', role: 'group', 'aria-label': 'Choose what to download' }, buttons),
    h('p', { class: 'muted' }, 'Files go straight to this computer. Locked notes stay locked (Plenty Notes opens them with their password). Mail settings backups aren\'t here: only Plenty Mail can open them.'),
    h('p', { class: 'muted' }, 'The people who run this server (its admins) can download a copy of anyone\'s data. Each download is logged.'));
  const one = new URLSearchParams(location.hash.split('?')[1] ?? '').get('coll');
  if (one) queueMicrotask(() => { const b = form.querySelector(`.dl[value="${CSS.escape(one)}"]`); b?.classList.add('dl-all'); b?.scrollIntoView({ block: 'center' }); });
  // 0.35.5: deleting, per kind: yours or the household's
  const delWhose = h('select', { id: 'del-whose', class: 'fit' }, h('option', { value: 'mine' }, 'Mine'), h('option', { value: 'household' }, 'The household\'s'));
  const kinds = Object.entries(o.collections);
  const delRows = kinds.map(([c, name]) => h('div', { class: 'item' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, name)),
    h('button', { class: 'btn btn-small btn-danger', type: 'button', onclick: () => deleteDialog({ colls: [c], whose: delWhose.value, what: `${delWhose.value === 'household' ? 'the household\'s' : 'all your'} ${name.toLowerCase()}` }) }, icon(I.bin, { size: 16 }), 'Delete', h('span', { class: 'sr' }, ` ${name}`))));
  const delCard = h('section', { class: 'card' }, h('div', { class: 'card-body' },
    h('h2', {}, 'Delete data'),
    h('p', { class: 'muted' }, 'Delete your own things, or the household\'s, from this server: from Plenty Connect only (phones keep theirs) or everywhere. You\'re asked which each time, and shown exactly what goes first. Other people\'s things are theirs to delete.'),
    h('label', { class: 'field wide fit', for: 'del-whose' }, 'Whose', delWhose)), ...delRows);
  return [pageHead('Download data', 'The only way to see private things outside their apps'), h('section', { class: 'card' }, form), delCard];
}

function settingsTab() {
  const o = state.overview;
  // Server addresses: at home and away from home, the same words as the join code
  const err = h('div');
  const home = field('Server address (at home)', 'home', { kind: 'address', value: o.addresses.home ?? '', placeholder: '192.168.1.20:8787', hint: 'Like 192.168.1.20:8787, a .local name or a Tailscale address. http:// is fine at home.' });
  const away = field('Server address (away from home)', 'away', { kind: 'address', value: o.addresses.away ?? '', placeholder: 'https://connect.example.com', hint: 'An https:// address, like a domain behind Cloudflare Tunnel. Leave empty if phones only sync at home.' });
  // 0.36.0 (SEC-09): a home server with its own certificate: phones pin its fingerprint, as they pin the server's key
  const cert = field('Home certificate fingerprint (optional)', 'homeCert', { value: o.addresses.homeCert ?? '', placeholder: 'AB:CD:EF:…', hint: 'Only if the address at home is https:// with your own certificate: its SHA-256 fingerprint. New QR codes carry it, so phones trust that certificate and no other.' });
  const addrForm = h('form', { class: 'card-body', novalidate: true }, h('div', { class: 'form' }, home, away, cert), err, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Save addresses')));
  addrForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    err.replaceChildren();
    clearErrors(addrForm);
    try {
      await api('PUT', '/api/v1/web/addresses', { home: addrForm.home.value, away: addrForm.away.value, homeCert: addrForm.homeCert.value });
      err.replaceChildren(message('good', 'Saved. New QR codes use these addresses.'));
      await refresh(false);
    } catch (ex) {
      showError(addrForm, err, ex);
    }
  });

  // Your passphrase
  const perr = h('div');
  const newPass = newPassField('New passphrase');
  const passForm = h('form', { class: 'card-body', novalidate: true },
    h('p', { class: 'muted' }, `For signing in as ${o.me?.name ?? 'you'}. Changing it signs you out of every browser. Phones keep syncing.`),
    h('div', { class: 'form' }, field('Current passphrase', 'current', { type: 'password', autocomplete: 'current-password', maxlength: 200 }), newPass),
    perr, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Change passphrase')));
  passForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    perr.replaceChildren();
    clearErrors(passForm);
    if (!passForm.current.value) return fieldError(passForm.current, 'Type your current passphrase.');
    const problem = newPass.check();
    if (problem) return fieldError(passForm.passphrase, problem);
    try {
      await api('POST', '/api/v1/web/passphrase', { current: passForm.current.value, passphrase: passForm.passphrase.value });
      await start();
    } catch (ex) {
      // a wrong current passphrase comes back as 401 "passphrase": it's the current box that's wrong
      showError(passForm, perr, ex, ex.status === 401 ? { passphrase: 'current' } : {});
    }
  });

  // Accessibility (this browser)
  const seg = (name, options, cur, onpick) => h('div', { class: 'seg', role: 'group', 'aria-label': name },
    options.map(([v, label]) => h('button', { type: 'button', 'aria-pressed': String(cur === v), onclick: () => {
      onpick(v);
      savePrefs();
      route();
    } }, label)));
  const row = (id, name, desc, control) => h('div', { class: 'setting' },
    h('div', { class: 'grow' }, h('span', { class: 'name', id }, name), desc ? h('span', { class: 'muted', id: `${id}-d` }, desc) : null), control);
  const toggle = (name, desc, key, defaultOn = false) => {
    const on = prefs[key] ?? defaultOn;
    return row(`t-${key}`, name, desc, switchBtn(`t-${key}`, on, () => {
      prefs[key] = !on;
      savePrefs();
      route();
    }, { describedby: `t-${key}-d` }));
  };
  const look = h('div', {},
    h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'Theme'), h('span', { class: 'muted' }, 'True black is easiest on the eyes at night')),
      seg('Theme', [['black', 'True black'], ['dark', 'Dark'], ['light', 'Light']], ['dark', 'light'].includes(prefs.theme) ? prefs.theme : 'black', (v) => { prefs.theme = v; })),
    h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'Accent'), h('span', { class: 'muted' }, 'Buttons, switches and chosen things')),
      seg('Accent', ACCENTS.map(([k, l]) => [k, l]), prefs.accent ?? 'green', (v) => { prefs.accent = v; })));
  const access = h('div', {},
    h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'Text size'), h('span', { class: 'muted' }, 'Bigger text on this page')),
      seg('Text size', [[1, 'Normal'], [1.15, 'Large'], [1.3, 'Larger'], [1.5, 'Largest']], prefs.scale ?? 1, (v) => { prefs.scale = v; })),
    toggle('Bold text', 'Heavier text that\'s easier to read', 'bold'),
    toggle('High contrast', 'Stronger text and borders', 'contrast'),
    row('t-less-motion', 'Less motion', 'Stops things sliding and fading', switchBtn('t-less-motion', prefs.motion === false, () => {
      prefs.motion = prefs.motion === false;
      savePrefs();
      route();
    }, { describedby: 't-less-motion-d' })));

  // updating the server, from here (the updater container does the work)
  const upd = h('div', { class: 'card-body' }, h('p', { class: 'muted' }, 'Checking for a newer version…'));
  // Keep server backups for (the same as on Backups)
  const keepRow = h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: 's-keep' }, 'Keep server backups for')));
  api('GET', '/api/v1/web/backups').then((b) => {
    const keep = h('select', { class: 'fit', 'aria-labelledby': 's-keep' }, b.choices.map((m) => h('option', { value: m, selected: m === b.keepMonths ? true : null }, m ? plural(m, 'month') : 'Until deleted')));
    keep.addEventListener('change', () => act(() => api('PUT', '/api/v1/web/backups', { keepMonths: Number(keep.value) })));
    keepRow.append(keep);
  }).catch(() => {});
  const showUpdate = (u) => {
    const line = u.available ? `Version ${u.latest} is out. This server is on ${u.version}.` : u.latest ? `Up to date (${u.version}).` : `This server is on ${u.version}. Couldn't check for a newer one just now.`;
    const last = u.lastUpdate?.result === 'update-not-applied' ? h('span', { class: 'error' }, u.lastUpdate.message) : null;
    const check = h('button', { class: 'icon-btn', type: 'button', title: 'Check now', 'aria-label': 'Check for a newer version now', onclick: async () => {
      check.disabled = true;
      try {
        showUpdate(await api('GET', '/api/v1/web/update?fresh=1'));
      } catch (e) {
        upd.replaceChildren(h('p', { class: 'error' }, e.message));
      }
    } }, icon(I.refresh, { size: 20 }));
    const btn = u.available && u.canUpdate ? h('button', { class: 'btn btn-primary', type: 'button', onclick: () => startUpdate(u) }, `Update to ${u.latest}`) : null;
    upd.replaceChildren(h('div', { class: 'setting flat' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'Updates'), h('span', { class: 'muted' }, line), last, u.canUpdate ? null : h('span', { class: 'muted' }, u.how)), btn ?? check));
  };
  api('GET', '/api/v1/web/update').then(showUpdate).catch((e) => upd.replaceChildren(h('p', { class: 'error' }, e.message)));

  // Privacy and security: two-step sign-in, signing in with a phone, your passphrase
  const ts = o.twoStep ?? { on: false, home: false, away: true, yours: false, adminsWithout: [] };
  const canTurnOn = ts.on || ts.yours;
  const sw = (id, label, info, on, change, { disabled = false, note } = {}) => h('div', { class: 'setting' },
    h('div', { class: 'grow' }, h('span', { class: 'name', id }, label), h('span', { class: 'muted', id: `${id}-d` }, info), note ?? null),
    switchBtn(id, on, () => act(change), { disabled, describedby: [`${id}-d`, note ? `${id}-n` : null].filter(Boolean).join(' ') }));
  const security = h('div', {},
    sw('t-2step', 'Two-step sign-in (recommended)', 'Signing in to this page with a name and passphrase also needs a yes in the Plenty Connect app: the page shows a number, and you tap the same one on your phone. Only for this web page; phones keep syncing as they are.',
      ts.on, () => api('PUT', '/api/v1/web/two-step', { on: !ts.on, away: true }), {
        disabled: !canTurnOn,
        note: !canTurnOn ? h('span', { class: 'setting-hint', id: 't-2step-n' }, 'To turn it on, join the Plenty Connect app on your phone first: it\'s where you say yes. ',
          h('a', { href: '#', onclick: (e) => { e.preventDefault(); addPhone(o.me?.id); } }, 'Add a device')) : null,
      }),
    ts.on ? sw('t-2step-away', 'Away from home (https)', 'Signing in from outside your home network, like your Cloudflare or other https address. On when two-step is on.', ts.away, () => api('PUT', '/api/v1/web/two-step', { away: !ts.away })) : null,
    ts.on ? sw('t-2step-home', 'At home (http)', 'Signing in on your own network too. Off: at home the passphrase alone is enough, so a lost phone can\'t lock you out at home.', ts.home, () => api('PUT', '/api/v1/web/two-step', { home: !ts.home })) : null,
    ts.on && ts.adminsWithout?.length ? h('p', { class: 'error setting-note' }, `${ts.adminsWithout.join(', ')} ${ts.adminsWithout.length === 1 ? 'is an admin' : 'are admins'} without the Plenty Connect app, so can't sign in with a passphrase where two-step asks. Add a device for them, or they can sign in at home.`) : null,
    sw('t-signin-away', 'From away from home too', 'Off: the sign-in QR code only shows when this page is opened at home. Someone outside can\'t then send an admin a sign-in link to tap. Signing in with your name and passphrase works anywhere either way.',
      o.signInAway, () => api('PUT', '/api/v1/web/signin-away', { on: !o.signInAway })),
    h('h3', { class: 'sub-head' }, 'Your passphrase'),
    passForm,
    h('p', { class: 'muted setting-note' }, 'Locked out? See "Forgot your passphrase?" on the sign-in page.'));

  const link = (href, text) => h('a', { href, rel: 'noopener', target: '_blank' }, text);
  const about = h('div', {},
    row('s-help', 'Help', 'How to set up and look after the server', link('https://github.com/plentysoftware/plenty-connect/blob/main/docs/guide.md', 'Open help')),
    row('s-feedback', 'Send feedback', 'Something wrong, or an idea? Tell us on GitHub', link('https://github.com/plentysoftware/plenty-connect/issues/new', 'Send feedback')),
    h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'About'),
      h('span', { class: 'muted' }, `Plenty Connect ${o.version} · Made by Plenty Software · Free and open source (GPL-3.0-or-later)`),
      h('span', { class: 'muted' }, link('https://github.com/plentysoftware/plenty-connect', 'Source code'), ' · ', link('https://github.com/plentysoftware/plenty-connect/releases', 'What\'s new')),
      h('span', { class: 'muted' }, 'Credits: the Inter typeface by Rasmus Andersson (', link('/fonts/Inter-LICENSE.txt', 'SIL Open Font Licence 1.1'), ')'))),
    row('s-privacy', 'Privacy', 'Nothing leaves your server. No ads, no tracking, no account with us', link('https://apps.plentysoftware.org/privacy/', 'Privacy policy')));
  // the family order: Server, Make it yours, Accessibility, Privacy and security, Help and About
  const filter = () => {
    const q = search.value.trim().toLowerCase();
    clear.hidden = !search.value;
    for (const c of grid.querySelectorAll('.card')) {
      let any = false;
      for (const r of c.querySelectorAll('.setting, .card-body > .form > .field, .card-body > .form > label, .form-wrap > .form > .field')) {
        const hit = !q || r.textContent.toLowerCase().includes(q) || c.querySelector('h2').textContent.toLowerCase().includes(q);
        r.hidden = !hit;
        any ||= hit;
      }
      c.hidden = !any && !!q;
    }
    const none = !!q && [...grid.querySelectorAll('.card')].every((c) => c.hidden);
    nothing.hidden = !none;
  };
  const search = h('input', { type: 'search', class: 'search', placeholder: 'Search settings', 'aria-label': 'Search settings', oninput: filter });
  const clear = h('button', { class: 'icon-btn search-clear', type: 'button', 'aria-label': 'Clear the search', hidden: true, onclick: () => { search.value = ''; filter(); search.focus(); } }, icon(I.close, { size: 20 }));
  const nothing = h('p', { class: 'empty', hidden: true }, 'Nothing matches. ', h('a', { href: '#', onclick: (e) => { e.preventDefault(); search.value = ''; filter(); search.focus(); } }, 'Show every setting'));
  // 0.36.0: eight tiles (3 + 3 + 2, 2 + 2 + 2 + 2), in the family Settings order; Household and Email before Help
  const grid = h('div', { class: 'settings-grid' },
    card('Server addresses', addrForm, { sub: 'Phones try the address at home first, then the one away from home.' }),
    card('Updates and backups', h('div', {}, upd, keepRow, dataKeyRow()), { sub: 'The updater installs new versions; backups run every night after 3 am.' }),
    card('Make it yours', look, { sub: 'Saved in this browser only.' }),
    card('Accessibility', access, { sub: 'Saved in this browser only.' }),
    card('Privacy and security', h('div', {}, security, signInWays(), h('h3', { class: 'sub-head' }, 'Signed in now'), sessionsList(o)), { sub: 'How admins sign in to this page.' }),
    card('Household', householdBody(), { sub: 'For people who join from now on, and the countries the server fetches data for.' }),
    card('Email', mailBody(), { sub: 'Off until you link a mail server. Admins\' notices come by email.' }),
    card('Help and About', about));
  return [
    h('section', { class: 'card page-head settings-head' }, h('span', { class: 'gear-tile', 'aria-hidden': 'true' }, icon(I.gear, { size: 28 })), h('h1', {}, 'Settings'),
      h('p', { class: 'muted' }, 'The server\'s addresses and updates, how this page looks, and who can sign in')),
    h('div', { class: 'search-wrap' }, search, clear),
    nothing,
    grid,
  ];
}

/** Where the data key is (0.36.0, SEC-03): apart from the data folder, or in keys.json inside it. */
function dataKeyRow() {
  const desc = h('span', { class: 'muted' }, 'Loading…');
  api('GET', '/api/v1/web/health').then((hl) => {
    desc.textContent = hl.dataKey?.apart
      ? `In ${hl.dataKey.file}, apart from the data folder. Keep a copy somewhere safe: without it nobody can read the data or its backups.`
      : 'In keys.json, inside the data folder, so a copy of the folder can be read. To keep it apart, set PLENTY_KEY_DIR (see the help).';
  }).catch((e) => { desc.textContent = e.message; });
  return h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'The data key'), desc));
}

/** The household's region and defaults, and instant sync (0.36.0, K24 and K1): each default is "Use device default"
 * until set, and applies to people who join afterwards. */
function householdBody() {
  const body = h('div', { class: 'card-body' }, h('p', { class: 'muted' }, 'Loading…'));
  const NAMES = {
    timeFormat: ['Time format', { 12: '12-hour', 24: '24-hour' }],
    dateFormat: ['Date format', { dmy: 'Day, month, year', mdy: 'Month, day, year', ymd: 'Year, month, day' }],
    units: ['Units', { metric: 'Metric', imperial: 'Imperial' }],
    currency: ['Currency', {}],
    firstDay: ['First day of the week', { monday: 'Monday', sunday: 'Sunday', saturday: 'Saturday' }],
    theme: ['Theme', { black: 'True black', dark: 'Dark', light: 'Light' }],
  };
  Promise.all([api('GET', '/api/v1/web/household'), api('GET', '/api/v1/web/push')]).then(([hh, push]) => {
    const err = h('div');
    const region = field('Region', 'region', { value: hh.region.join(', '), placeholder: 'AU, NZ', hint: 'Two-letter country codes, or a part of one like AU-QLD, separated by commas. Maps and scam lists are fetched for these.' });
    const choice = (k) => {
      const [label, names] = NAMES[k];
      const cur = hh.defaults[k] ?? 'device';
      if (k === 'currency') return field(label, k, { value: cur === 'device' ? '' : cur, placeholder: 'AUD', maxlength: 3, hint: 'Three letters, like AUD. Empty: each device\'s own.' });
      const fid = uid(`f-${k}`);
      return h('label', { class: 'field', for: fid }, label, h('select', { id: fid, name: k },
        h('option', { value: 'device', selected: cur === 'device' ? true : null }, 'Use device default'),
        (hh.choices[k] ?? []).map((v) => h('option', { value: v, selected: cur === v ? true : null }, names[v] ?? v))));
    };
    const form = h('form', { class: 'form-wrap', novalidate: true }, h('div', { class: 'form' }, region, Object.keys(NAMES).map(choice)), err,
      h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Save household defaults')));
    form.addEventListener('submit', async (e) => {
      e.preventDefault();
      err.replaceChildren();
      clearErrors(form);
      const defaults = {};
      for (const k of Object.keys(NAMES)) defaults[k] = k === 'currency' ? (form[k].value.trim().toUpperCase() || 'device') : form[k].value;
      const codes = form.region.value.split(',').map((c) => c.trim()).filter(Boolean);
      try {
        await api('PUT', '/api/v1/web/household', { region: codes, defaults, setUp: true });
        err.replaceChildren(message('good', 'Saved. People who join from now on start with these.'));
      } catch (ex) {
        showError(form, err, ex);
      }
    });
    const sid = uid('s-push');
    const pushRow = h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: sid }, 'Instant sync'),
      h('span', { class: 'muted' }, `Phones that listen sync within seconds of a change; the rest every 15 minutes. ${push.listening} of ${push.devices} listening now.`)),
      switchBtn(sid, push.on, async () => {
        try {
          await api('PUT', '/api/v1/web/push', { on: !push.on });
          await route();
        } catch (ex) {
          await noticeDialog('That didn\'t work', ex.message);
        }
      }));
    body.replaceChildren(pushRow, form);
  }).catch((e) => body.replaceChildren(message('error', e.message)));
  return body;
}

/** The email link (0.36.0, K23; off by default): the household's own mail server or an email service, by SMTP, and a
 * test email. The password is never shown again; leave it empty to keep the one saved. */
function mailBody() {
  const body = h('div', { class: 'card-body' }, h('p', { class: 'muted' }, 'Loading…'));
  api('GET', '/api/v1/web/mail').then((m) => {
    const err = h('div');
    const fid = uid('f-security');
    const security = h('label', { class: 'field', for: fid }, 'Encryption', h('select', { id: fid, name: 'security' },
      [['starttls', 'STARTTLS (port 587)'], ['tls', 'TLS (port 465)'], ['none', 'None (a mail server at home only)']]
        .map(([v, l]) => h('option', { value: v, selected: (m.security || 'starttls') === v ? true : null }, l))));
    const form = h('form', { class: 'form-wrap', novalidate: true }, h('div', { class: 'form' },
      field('Mail server', 'host', { value: m.host, placeholder: 'smtp.example.org' }),
      field('Port', 'port', { value: String(m.port || 587), inputmode: 'numeric', maxlength: 5 }),
      security,
      field('User name', 'user', { value: m.user, autocomplete: 'off' }),
      field('Password', 'password', { kind: 'secret', autocomplete: 'new-password', placeholder: m.hasPassword ? 'Saved: leave empty to keep it' : '' }),
      field('From', 'from', { value: m.from, placeholder: 'connect@example.org' }),
      field('Admins\' notices go to', 'to', { value: (m.to ?? []).join(', '), placeholder: 'you@example.org', hint: 'Up to 10 addresses, separated by commas.' })),
      err,
      h('div', { class: 'actions' },
        h('button', { class: 'btn btn-primary', type: 'submit' }, m.on ? 'Save' : 'Turn on and save'),
        m.on ? h('button', { class: 'btn', type: 'button', onclick: () => send({ on: false }, 'Email is off.') }, 'Turn off') : null,
        m.on ? h('button', { class: 'btn', type: 'button', onclick: test }, 'Send a test email') : null));
    async function send(change, done) {
      err.replaceChildren();
      clearErrors(form);
      try {
        await api('PUT', '/api/v1/web/mail', change);
        err.replaceChildren(message('good', done));
      } catch (ex) {
        showError(form, err, ex);
      }
    }
    async function test() {
      err.replaceChildren();
      try {
        const r = await api('POST', '/api/v1/web/mail/test', {});
        err.replaceChildren(message('good', `Sent to ${r.to.join(', ')}. Check the inbox.`));
      } catch (ex) {
        err.replaceChildren(message('error', ex.message));
      }
    }
    form.addEventListener('submit', (e) => {
      e.preventDefault();
      const change = { on: true, host: form.host.value.trim(), port: Number(form.port.value) || 587, security: form.security.value,
        user: form.user.value.trim(), from: form.from.value.trim(), to: form.to.value.split(',').map((x) => x.trim()).filter(Boolean), notices: true };
      if (form.password.value) change.password = form.password.value;
      send(change, 'Saved. Send a test email to check it works.').then(() => route());
    });
    body.replaceChildren(form);
  }).catch((e) => body.replaceChildren(message('error', e.message)));
  return body;
}

/** The biggest file (or video) Plenty Files and Plenty Gallery may send, and how much may wait for (and from) one person. */
function parcelLimits() {
  const body = h('div', { class: 'card-body' }, h('p', { class: 'muted' }, 'Loading…'));
  const GB = 1024 ** 3;
  const opts = (vals, cur) => [...new Set([...vals, cur])].sort((a, b) => a - b).map((v) => h('option', { value: v, selected: v === cur ? true : null }, v >= GB ? `${Math.round((v / GB) * 10) / 10} GB` : `${Math.round(v / 1024 / 1024)} MB`));
  api('GET', '/api/v1/web/parcels').then(({ limits }) => {
    const err = h('div');
    const one = h('select', { id: 'pl-max', name: 'maxBytes', class: 'fit' }, opts([256 * 1024 * 1024, GB / 2, GB, 2 * GB, 4 * GB, 8 * GB], limits.maxBytes));
    const all = h('select', { id: 'pl-person', name: 'perPersonBytes', class: 'fit' }, opts([GB, 2 * GB, 5 * GB, 10 * GB, 20 * GB, 50 * GB], limits.perPersonBytes));
    const save = () => act(async () => {
      err.replaceChildren();
      await api('PUT', '/api/v1/web/parcels', { maxBytes: Number(one.value), perPersonBytes: Number(all.value) });
    });
    one.addEventListener('change', save);
    all.addEventListener('change', save);
    body.replaceChildren(
      h('div', { class: 'setting flat' }, h('label', { class: 'grow name', for: 'pl-max' }, 'Biggest file or video'), one),
      h('div', { class: 'setting flat' }, h('label', { class: 'grow name', for: 'pl-person' }, 'Waiting for one person (and from one person)'), all),
      err, h('p', { class: 'muted' }, 'The People tab shows how many files and photos are waiting for each person, and how big. Never their names: the server can\'t read them.'));
  }).catch((e) => body.replaceChildren(message('error', e.message)));
  return body;
}

/** Where this page is signed in, with Sign out for each (this browser's signs you out here). */
function sessionsList(o) {
  const body = h('div', {}, h('p', { class: 'muted card-body' }, 'Loading…'));
  api('GET', '/api/v1/web/sessions').then(({ sessions }) => {
    body.replaceChildren(...sessions.map((x) => h('div', { class: 'item' },
      h('div', { class: 'grow' }, h('span', { class: 'name' }, x.browser, x.current ? h('span', { class: 'badge' }, 'THIS BROWSER') : null),
        h('span', { class: 'muted' }, `${x.person} · signed in ${dateOf(x.made)} · last used ${ago(x.seen)}`)),
      h('button', { class: `btn btn-small${x.current ? '' : ' btn-danger'}`, onclick: async () => {
        if (x.current) {
          await api('POST', '/api/v1/web/logout');
          await start();
          return;
        }
        if (!await confirmDialog(`Sign out ${x.browser}?`, `${x.person} will need to sign in again there.`, { ok: 'Sign out', danger: true })) return;
        await act(() => api('DELETE', `/api/v1/web/sessions/${x.id}`));
      } }, 'Sign out', h('span', { class: 'sr' }, ` ${x.browser} (${x.person})`)))),
    h('p', { class: 'muted setting-note' }, `Signed in as ${o.me?.name ?? 'an admin'} in this browser. Sign-ins end after 30 days, or 14 days unused.`));
  }).catch((e) => body.replaceChildren(h('div', { class: 'card-body' }, message('error', e.message))));
  return body;
}


// ------------------------------------------------------------------ Home Assistant
/** An on/off switch: a track with a knob (green and to the right when on) and the word, named by the row's label. */
const switchBtn = (labelId, on, onclick, { disabled = false, describedby } = {}) => h('button', {
  class: 'switch', type: 'button', role: 'switch', 'aria-checked': String(!!on), 'aria-labelledby': labelId,
  'aria-describedby': describedby || null,
  disabled: disabled ? true : null, onclick,
}, h('span', { class: 'track', 'aria-hidden': 'true' }, h('span', { class: 'knob' })), h('span', { class: 'switch-word', 'aria-hidden': 'true' }, on ? 'On' : 'Off'));
// ------------------------------------------------------------------ Plenty Warranty
/** When Plenty Warranty's reminders come for everyone until each person picks their own. The warranties themselves
 * are never shown here (0.35.0, Declan's web page rule): Download data has them, with their receipts. */
async function warrantiesTab() {
  let d = null;
  try {
    d = (await api('GET', '/api/v1/web/warranty-defaults')).defaults;
  } catch (e) {
    return [message('error', e.message)];
  }
  // when reminders come, for everyone (each person can still pick their own in the app)
  const err = h('div');
  const days = [90, 60, 30, 14, 7, 3, 1, 0];
  const checks = days.map((v) => h('label', { class: 'check' }, h('input', { type: 'checkbox', name: `d${v}`, checked: d.remind.includes(v) ? true : null }), ` ${v === 0 ? 'On the day it ends' : `${plural(v, 'day')} before`}`));
  const select = (label, name, opts, val) => {
    const id = `wd-${name}`;
    return h('div', { class: 'setting flat' }, h('label', { class: 'grow name', for: id }, label),
      h('select', { id, name, class: 'fit' }, opts.map(([v, t]) => h('option', { value: v, selected: String(v) === String(val) ? true : null }, t))));
  };
  const hours = Array.from({ length: 16 }, (_, i) => i + 6).map((x) => [x, au(new Date(2000, 0, 1, x), { day: false, month: false, year: false, time: true })]);
  const f = h('form', { class: 'card-body', novalidate: true },
    h('fieldset', { class: 'plain' }, h('legend', { class: 'name' }, 'Remind people before a warranty ends'), h('div', { class: 'checks grid-checks' }, checks)),
    select('At about', 'hour', hours, d.hour),
    select('"Ending soon" means', 'soonDays', [7, 14, 30, 60, 90].map((x) => [x, `${x} days or less`]), d.soonDays),
    h('label', { class: 'check setting-check' }, h('input', { type: 'checkbox', name: 'expired', checked: d.expired ? true : null }), ' Also tell people once a warranty has ended'),
    select('Nudge about open claims', 'claimDays', [[0, 'Never'], [7, 'Every 7 days'], [14, 'Every 14 days'], [30, 'Every 30 days']], d.claimDays),
    select('New warranties go', 'newPlace', [['private', 'To the person who adds them'], ['household', 'To the household']], d.newPlace),
    select('A new warranty lasts, to start with', 'defaultMonths', [[3, '3 months'], [6, '6 months'], [12, '1 year'], [24, '2 years'], [36, '3 years'], [60, '5 years'], ...(![3, 6, 12, 24, 36, 60].includes(d.defaultMonths ?? 12) ? [[d.defaultMonths, `${d.defaultMonths} months`]] : [])], d.defaultMonths ?? 12),
    err, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Save for everyone')));
  f.addEventListener('submit', async (e) => {
    e.preventDefault();
    const body = {
      remind: days.filter((v) => f[`d${v}`].checked), hour: Number(f.hour.value), soonDays: Number(f.soonDays.value),
      expired: f.expired.checked, claimDays: Number(f.claimDays.value), newPlace: f.newPlace.value, defaultMonths: Number(f.defaultMonths.value),
    };
    try {
      await api('PUT', '/api/v1/web/warranty-defaults', body);
      err.replaceChildren(message('good', 'Saved. Phones pick it up at their next sync.'));
    } catch (ex) {
      err.replaceChildren(message('error', ex.message));
    }
  });
  const defaults = card('Reminders for everyone', f, { sub: 'When Plenty Warranty reminds people before their warranties end, until they pick their own in the app (Settings › Notifications), and how long a new warranty lasts to start with (1 year is the usual maker\'s warranty in Australia). Admins can change these in the app too.' });
  return [defaults];
}

/** Plants and plant homes from Plenty Plants, and what the server does for it: identifying plants with one Pl@ntNet
 * key for everyone, and the household's own AI. Soil sensors come from Home Assistant (the Home Assistant tab). */
async function plantsTab() {
  const parts = [];
  let st;
  try {
    st = await api('GET', '/api/v1/web/plants');
  } catch (e) {
    return [...parts, message('error', e.message)];
  }
  // identify: one Pl@ntNet key for the household
  const idErr = h('div');
  const idForm = h('form', { class: 'card-body', novalidate: true },
    st.identify.set ? message('good', 'Phones can identify plants through this server.') : null,
    h('div', { class: 'form' },
      field('Pl@ntNet API key', 'key', { kind: 'secret', hint: st.identify.set ? 'Leave empty and select Save to keep the current key, or Stop to take it off.' : 'Free from my.plantnet.org (Settings › API key): 500 identifications a day, shared by everyone here.' })),
    idErr, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Save'),
      st.identify.set ? h('button', { class: 'btn btn-danger', type: 'button', onclick: async () => {
        if (!await confirmDialog('Stop identifying plants?', 'The Pl@ntNet key comes off the server, and phones can\'t identify plants through it until a key is added again.', { ok: 'Stop', danger: true })) return;
        try { await api('PUT', '/api/v1/web/plants/identify', { plantnetKey: '' }); route(); } catch (ex) { idErr.replaceChildren(message('error', ex.message)); }
      } }, 'Stop') : null));
  idForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    if (!idForm.key.value.trim()) { if (st.identify.set) idErr.replaceChildren(message('good', 'Kept the current key.')); return; }
    clearErrors(idForm);
    try { await api('PUT', '/api/v1/web/plants/identify', { plantnetKey: idForm.key.value }); route(); } catch (ex) { showError(idForm, idErr, ex, { plantnetKey: 'key' }); }
  });
  // the household's AI
  const aiErr = h('div');
  const aiForm = h('form', { class: 'card-body', novalidate: true },
    st.ai.set ? message('good', `Using ${st.ai.model} at ${st.ai.url}`) : null,
    h('div', { class: 'form' },
      field('AI address', 'url', { kind: 'address', value: st.ai.url ?? '', placeholder: 'http://192.168.1.10:11434', hint: 'An Ollama server on your network (or one that works like it).' }),
      field('Model', 'model', { value: st.ai.model ?? '', autocomplete: 'off', autocapitalize: 'off', spellcheck: 'false', placeholder: 'gemma3', hint: 'A model it already has. One that understands photos (like llava or gemma3) can look at plant photos too.' }),
      field('Key', 'key', { kind: 'secret', hint: `Only if your AI needs one.${st.ai.set ? ' Leave empty to keep the current one.' : ''}` })),
    aiErr, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, st.ai.set ? 'Save' : 'Connect'),
      st.ai.set ? h('button', { class: 'btn btn-danger', type: 'button', onclick: async () => {
        if (!await confirmDialog('Stop using the household AI?', 'Plenty Plants can no longer ask it about plants until it\'s connected again.', { ok: 'Stop', danger: true })) return;
        try { await api('PUT', '/api/v1/web/plants/ai', { url: '' }); route(); } catch (ex) { aiErr.replaceChildren(message('error', ex.message)); }
      } }, 'Stop') : null));
  aiForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    aiErr.replaceChildren(message('note', 'Checking the AI…'));
    clearErrors(aiForm);
    try { await api('PUT', '/api/v1/web/plants/ai', { url: aiForm.url.value, model: aiForm.model.value, key: aiForm.key.value }); route(); } catch (ex) { showError(aiForm, aiErr, ex); }
  });
  const sensors = h('div', { class: 'card-body' }, st.sensors.haConnected
    ? message('good', 'Home Assistant is connected: people allowed to use it can link a plant to a soil moisture sensor.')
    : message('note', 'Connect Home Assistant (the Home Assistant tab) to water plants by their soil moisture sensors.'));
  return [...parts,
    card('Identify plants', idForm, { sub: 'Phones send their photos here and the server asks Pl@ntNet, so nobody needs a key of their own. The key stays on the server.' }),
    card('Household AI', aiForm, { sub: 'Lets Plenty Plants ask your own AI about a plant (choose "My Plenty Connect server" in the app\'s Sources and AI). Nothing goes to an AI company.' }),
    card('Soil sensors', sensors)];
}

async function haTab() {
  const st = await api('GET', '/api/v1/web/ha');
  if (!st.connected) {
    const err = h('div');
    const f = h('form', { class: 'card-body', novalidate: true },
      h('div', { class: 'form' },
        field('Home Assistant address', 'url', { kind: 'address', value: 'http://homeassistant.local:8123', hint: 'The address you open Home Assistant with.' }),
        field('Long-lived access token', 'token', { kind: 'secret', hint: 'In Home Assistant: your profile › Security › Long-lived access tokens › Create token.' })),
      h('label', { class: 'check' }, h('input', { type: 'checkbox', name: 'auto', checked: true }), ' Add new Home Assistant to-do lists by themselves'),
      err, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Connect')));
    f.addEventListener('submit', async (e) => {
      e.preventDefault();
      clearErrors(f);
      err.replaceChildren(message('note', 'Checking Home Assistant…'));
      try {
        await api('PUT', '/api/v1/web/ha', { url: f.url.value, token: f.token.value, auto: f.auto.checked });
        route();
      } catch (ex) {
        showError(f, err, ex);
      }
    });
    return [pageHead('Home Assistant', 'Not linked'), card('Link Home Assistant', f, { sub: 'The server talks to Home Assistant for the whole household, so phones don\'t each need a token, and lists keep syncing when you\'re away from home.' })];
  }
  const lists = st.lists.map((l) => h('div', { class: 'setting' },
    h('div', { class: 'grow' }, h('span', { class: 'name', id: `ha-${l.entity}` }, l.name), h('span', { class: 'muted' }, l.entity)),
    switchBtn(`ha-${l.entity}`, l.on, safely(async () => {
      await api('PATCH', '/api/v1/web/ha', { lists: { [l.entity]: !l.on } });
      route();
    }))));
  const out = h('div');
  const syncNow = h('button', { class: 'btn btn-primary', onclick: async () => {
    out.replaceChildren(message('note', 'Syncing…'));
    try {
      const r = await api('POST', '/api/v1/web/ha/sync');
      out.replaceChildren(r.result?.error ? message('error', r.result.error) : message('good', `Done: ${r.result?.sent ?? 0} sent to Home Assistant, ${r.result?.read ?? 0} read back.`));
    } catch (e) {
      out.replaceChildren(message('error', e.message));
    }
  } }, 'Sync now');
  const unlink = { label: 'Unlink Home Assistant', danger: true, onclick: async () => {
    if (!await confirmDialog('Unlink Home Assistant?', 'To-dos already on phones stay there.', { ok: 'Unlink', danger: true })) return;
    try { await api('DELETE', '/api/v1/web/ha'); route(); } catch (e) { out.replaceChildren(message('error', e.message)); }
  } };
  const HA_TABS = [['apps', 'What apps can use'], ['lists', 'To-do lists'], ['calendars', 'Calendars'], ['connection', 'Connection']];
  const tab = HA_TABS.find(([k]) => k === tabNow())?.[0] ?? 'apps';
  const page = location.hash.replace(/^#/, '').split('?')[0] || 'home-assistant';
  const parts = {
    connection: () => [card('Connection', h('div', { class: 'card-body' },
      st.error ? message('error', st.error) : message('good', `Connected to ${st.url} · last synced ${ago(st.lastOk)}`),
      h('p', { class: 'muted' }, 'Syncs every minute. Due dates sync; reminders and repeats stay on each phone. The token never leaves the server. To use a new address or token, unlink and link again.')))],
    apps: async () => [message('note', 'Only what you tick here shows in the apps, like Clock\'s alarms. The token never leaves the server.'), haAccessCard(st), await haAppsCard(), haTagsCard(st)],
  };
  const chosen = tab === 'connection' || tab === 'apps' ? await parts[tab]() : null;
  const all = [
    null,
    null,
    card('To-do lists', h('div', {},
      h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: 'ha-auto' }, 'Add new lists by themselves'), h('span', { class: 'muted' }, 'New Home Assistant to-do lists appear in Plenty To Do')),
        switchBtn('ha-auto', st.auto, safely(async () => {
          await api('PATCH', '/api/v1/web/ha', { auto: !st.auto });
          route();
        }))),
      lists.length ? lists : h('p', { class: 'empty' }, 'Home Assistant has no to-do lists.')), { sub: 'Lists that are on are shared with the whole household in Plenty To Do.' }),
    card('Calendars', h('div', {},
      h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: 'ha-cal' }, 'Show Home Assistant calendars'), h('span', { class: 'muted' }, 'In Plenty Calendar for everyone in the household. Two-way where Home Assistant allows it')),
        switchBtn('ha-cal', st.calendarSync, safely(async () => {
          await api('PATCH', '/api/v1/web/ha', { calendarSync: !st.calendarSync });
          if (!st.calendarSync) await api('POST', '/api/v1/web/ha/sync');
          route();
        }))),
      ...(st.calendarSync ? (st.calendars.length ? st.calendars.map((c) => h('div', { class: 'setting' },
        h('div', { class: 'grow' }, h('span', { class: 'name', id: `hac-${c.entity}` }, c.name), h('span', { class: 'muted' }, `${c.entity} · ${plural(c.count, 'event')}`)),
        switchBtn(`hac-${c.entity}`, c.on, safely(async () => {
          await api('PATCH', '/api/v1/web/ha', { calendars: { [c.entity]: !c.on } });
          route();
        })))) : [h('p', { class: 'empty' }, 'No calendars yet: press Sync now.')]) : [])),
      { sub: 'A month back to a year ahead, read every minute. Calendars Home Assistant can change (Local Calendar, CalDAV) can be changed from Plenty Calendar too; the ones it can only read (holidays, Google and others) stay view-only. Notes don\'t sync with Home Assistant: it has no notes.' }),
  ];
  return [
    pageHead('Home Assistant', st.error ? 'Linked · it isn\'t answering' : 'Linked · the server talks to it for the whole household', headActions(syncNow, headMenu('Home Assistant', [unlink]))),
    out,
    h('nav', { class: 'tabs', 'aria-label': 'Home Assistant\'s parts' }, HA_TABS.map(([k, l]) => h('a', { href: `#${page}?tab=${k}`, 'aria-current': k === tab ? 'page' : null }, l))),
    ...(chosen ?? (tab === 'lists' ? [all[2]] : [all[3]])),
  ];
}

/** "Allow tag scans" (0.34.0): Plenty Code Scanner sends Home Assistant tags read on a phone through the server. Off until ticked. */
function haTagsCard(st) {
  return card('Tag scans', h('div', {},
    h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: 'ha-tags' }, 'Allow tag scans'), h('span', { class: 'muted' }, 'Home Assistant tags read with Plenty Code Scanner go to Home Assistant as tag scans, with who read them')),
      switchBtn('ha-tags', st.tags, safely(async () => {
        await api('PATCH', '/api/v1/web/ha', { tags: !st.tags });
        route();
      })))),
  { sub: 'Only people who can use Home Assistant here. Nothing goes to home-assistant.io.' });
}

/**
 * What apps may switch (Plenty Clock's lights and wake-up scenes): only what's ticked here, and only on and off. Switches
 * stand out, because a switch can run a pump or a siren.
 */
async function haAppsCard() {
  let list;
  try {
    list = (await api('GET', '/api/v1/web/ha/entities')).entities;
  } catch (e) {
    return card('For apps', h('div', { class: 'card-body' }, message('error', e.message)));
  }
  const WORDS = { light: 'Lights', scene: 'Scenes', script: 'Scripts', switch: 'Switches' };
  const groups = ['scene', 'light', 'script', 'switch'].map((d) => [d, list.filter((e) => e.domain === d)]).filter(([, l]) => l.length);
  const rows = groups.map(([d, l]) => h('div', {},
    h('h3', { class: 'sub-head' }, WORDS[d]),
    d === 'switch' ? h('p', { class: 'muted setting-note' }, 'A switch can run anything plugged into it, like a pool pump or a siren. Only tick ones that are safe for any app to turn on and off.') : null,
    l.map((e) => {
      const id = `hae-${e.entity}`;
      return h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id }, e.name), h('span', { class: 'muted' }, e.entity)),
        switchBtn(id, e.on, () => act(() => api('PATCH', '/api/v1/web/ha', { control: { [e.entity]: !e.on } }))));
    })));
  const ticked = list.filter((e) => e.on).length;
  return card('For apps', h('div', {},
    h('div', { class: 'card-body' }, message('note', 'Tip: make a few scenes in Home Assistant, like "Wake up" (bedroom lights on slowly, blinds open) and "Bedtime" (everything off), then tick them here. Plenty Clock can run them when an alarm rings.')),
    rows.length ? rows : h('p', { class: 'empty' }, 'Home Assistant has no lights, scenes, scripts or switches.')),
  { sub: `Apps like Plenty Clock can only turn on (or off) what's ticked here, for people who have Home Assistant. ${ticked ? `${plural(ticked, 'thing')} ticked.` : 'Nothing is ticked yet.'}` });
}

/** Who gets Home Assistant: everyone, or the people picked (and whether new people get it). */
function haAccessCard(st) {
  const a = st.access ?? { everyone: true, people: [], newUsers: true };
  const people = state.overview?.people ?? [];
  const save = (x) => act(() => api('PATCH', '/api/v1/web/ha', { access: x }));
  const rows = [
    h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: 'ha-all' }, 'Everyone in the household'), h('span', { class: 'muted' }, 'Turn off to pick who gets Home Assistant\'s lists and calendars')),
      switchBtn('ha-all', a.everyone, () => save({ everyone: !a.everyone, people: a.everyone && !a.people.length ? people.map((p) => p.id) : a.people }))),
  ];
  if (!a.everyone) {
    for (const p of people) {
      const on = a.people.includes(p.id);
      rows.push(h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: `ha-p-${p.id}` }, p.name), h('span', { class: 'muted' }, on ? 'Has Home Assistant' : 'Doesn\'t see Home Assistant\'s lists or calendars')),
        switchBtn(`ha-p-${p.id}`, on, () => save({ people: on ? a.people.filter((x) => x !== p.id) : [...a.people, p.id] }))));
    }
    rows.push(h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: 'ha-new' }, 'New people get access'), h('span', { class: 'muted' }, 'Someone added to the server gets Home Assistant straight away')),
      switchBtn('ha-new', a.newUsers, () => save({ newUsers: !a.newUsers }))));
  }
  return card('Who gets Home Assistant', h('div', {}, rows), { sub: 'Taking it away takes Home Assistant\'s lists and calendars off that person\'s phones.' });
}

// ------------------------------------------------------------------ Plenty Refuel
/**
 * Plenty Refuel's prices and chargers (Declan's answer R2): an admin adds each state's key once for the whole
 * household, like Home Assistant. A row a state with Refuel's own outline and step-by-step how-to (the same words as
 * the app's Fuel data pages), the key boxes, status, the NSW counter; then the schedule, the chargers and Home
 * Assistant's sensors. Keys go to the server and never come back: the page only knows whether one is set.
 */
async function refuelTab() {
  let st;
  try {
    st = await api('GET', '/api/v1/web/refuel');
  } catch (e) {
    return [message('error', e.message)];
  }
  const save = (body) => act(() => api('PATCH', '/api/v1/web/refuel', body));
  const when = (ms) => (ms ? ago(ms) : 'not yet');
  const every = (m) => (m >= 1440 ? 'once a day' : `every ${m} minutes`);
  const stateRow = (s) => {
    const kid = uid(`rf-${s.id}`);
    const pill = h('span', { class: `badge ${s.status === 'error' ? 'warn' : s.status === 'live' ? '' : 'off'}` }, s.statusWords);
    const head = h('summary', { class: 'item device' },
      h('span', { class: 'ico', 'aria-hidden': 'true' }, icon(I.lock, { size: 20 })),
      h('div', { class: 'grow' }, h('span', { class: 'name', id: kid }, s.name, ' ', pill),
        h('span', { class: 'muted' }, s.status === 'live' ? `${s.line} · ${plural(s.stations, 'station')} · updated ${when(s.lastOk)}` : s.line)),
      icon(I.chevron, { size: 18 }));
    const body = h('div', { class: 'device-body' });
    if (s.status === 'error' && s.error) body.append(message('error', s.error));
    body.append(h('div', {}, s.outline.map((t) => h('p', { class: 'muted' }, t))));
    if (s.steps.length) body.append(h('ol', { class: 'steps', 'aria-label': `How to get ${s.name}'s ${s.fields.length ? 'key' : 'prices'}` }, s.steps.map((t) => h('li', {}, t))));
    body.append(h('p', {}, h('a', { class: 'btn btn-small', href: s.signup, target: '_blank', rel: 'noopener noreferrer' }, icon(I.link, { size: 16 }), s.signupWords, h('span', { class: 'sr' }, ` for ${s.name}`))));
    if (s.id === 'nsw' && st.nsw.line) body.append(message('note', st.nsw.line));
    if (s.id === 'nsw' && s.set) body.append(h('p', { class: 'muted' }, `This month: ${st.nsw.used} of ${st.nsw.limit} free calls used (the server stays under ${st.nsw.target}).`));
    if (s.fields.length) {
      const err = h('div');
      const f = h('form', { novalidate: true },
        h('div', { class: 'form' }, s.fields.map((x) => field(x.label, x.name, { kind: 'secret', maxlength: 300, hint: s.set ? 'Set. Leave empty to keep it.' : null }))),
        err,
        h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Save', h('span', { class: 'sr' }, ` ${s.name}'s key`)),
          s.set ? h('button', { class: 'btn btn-danger', type: 'button', onclick: async () => {
            if (!await confirmDialog(`Take ${s.name}'s key off?`, 'The server stops getting its prices. Prices already here stay until they\'re old.', { ok: 'Take it off', danger: true })) return;
            const body2 = Object.fromEntries(s.fields.map((x) => [x.name, '']));
            await act(() => api('PUT', `/api/v1/web/refuel/states/${s.id}`, body2));
          } }, 'Take the key off') : null));
      f.addEventListener('submit', async (e) => {
        e.preventDefault();
        clearErrors(f);
        const vals = Object.fromEntries(s.fields.map((x) => [x.name, f[x.name].value.trim()]));
        if (Object.values(vals).every((v) => !v)) { if (s.set) err.replaceChildren(message('good', 'Kept the current key.')); return; }
        err.replaceChildren(message('note', `Checking ${s.name}…`));
        try { await api('PUT', `/api/v1/web/refuel/states/${s.id}`, vals); await refresh(); } catch (ex) { showError(f, err, ex); }
      });
      body.append(f);
    }
    if (s.id === 'wa' || (s.set && s.fields.length)) {
      const sid = uid(`rf-on-${s.id}`);
      body.append(h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: sid }, s.id === 'wa' ? 'Get Western Australia\'s prices' : `Get ${s.name}'s prices`), h('span', { class: 'muted' }, `Checked ${every(s.every)}`)),
        switchBtn(sid, s.on, () => act(() => api('PUT', `/api/v1/web/refuel/states/${s.id}`, { on: !s.on })))));
    }
    body.append(h('p', { class: 'muted' }, s.credit));
    return h('details', { class: 'device-open' }, head, body);
  };
  const refreshNow = h('button', { class: 'btn btn-small', type: 'button', onclick: async (e) => {
    e.target.disabled = true;
    await act(() => api('POST', '/api/v1/web/refuel/refresh', {}));
  } }, 'Get prices now');
  const pick = (id, label, value, options, onchange) => h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('label', { class: 'name', for: id }, label)),
    h('select', { id, class: 'fit', onchange: (e) => onchange(Number(e.target.value)) }, options.map(([v, t]) => h('option', { value: v, selected: v === value ? true : null }, t))));
  const schedule = h('div', {},
    pick('rf-interval', 'Check prices', st.interval, st.intervals.map((m) => [m, `Every ${m} minutes`]), (v) => save({ interval: v })),
    h('p', { class: 'muted setting-note' }, 'Western Australia and Victoria are checked once a day: WA sets its prices once a day, and Victoria\'s are a day old.'),
    pick('rf-history', 'Keep price history', st.historyMonths, [[3, '3 months'], [6, '6 months'], [12, '12 months'], [24, '2 years'], [60, '5 years'], [0, 'Until deleted']], (v) => save({ historyMonths: v })),
    h('p', { class: 'muted setting-note' }, `Only changes are kept: ${plural(st.historyRows, 'price change')} so far. It's the server's, not anyone's storage.`),
    h('div', { class: 'actions setting-note' }, refreshNow));
  // chargers
  const ch = st.chargers;
  const chErr = h('div');
  const ocm = h('form', { novalidate: true },
    h('ol', { class: 'steps', 'aria-label': 'How to get an Open Charge Map key' }, ch.ocmSteps.map((t) => h('li', {}, t))),
    h('p', {}, h('a', { class: 'btn btn-small', href: ch.ocmSignup, target: '_blank', rel: 'noopener noreferrer' }, icon(I.link, { size: 16 }), 'Open Open Charge Map')),
    h('div', { class: 'form' }, field('Open Charge Map API key', 'ocmKey', { kind: 'secret', maxlength: 300, hint: ch.ocmKeySet ? 'Set. Leave empty to keep it.' : 'Optional: OpenStreetMap and the government lists need no key.' })),
    chErr, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Save'),
      ch.ocmKeySet ? h('button', { class: 'btn btn-danger', type: 'button', onclick: () => save({ chargers: { ocmKey: '' } }) }, 'Take the key off') : null));
  ocm.addEventListener('submit', async (e) => {
    e.preventDefault();
    clearErrors(ocm);
    if (!ocm.ocmKey.value.trim()) return;
    try { await api('PATCH', '/api/v1/web/refuel', { chargers: { ocmKey: ocm.ocmKey.value.trim() } }); await refresh(); } catch (ex) { showError(ocm, chErr, ex); }
  });
  const chSwitch = (key, label, line) => {
    const id = uid(`rf-ch-${key}`);
    return h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id }, label), h('span', { class: 'muted' }, line)),
      switchBtn(id, ch[key], () => save({ chargers: { [key]: !ch[key] } })));
  };
  const SRC = { osm: 'OpenStreetMap', ocm: 'Open Charge Map', gov: 'Government lists' };
  const chargers = h('div', {},
    chSwitch('on', 'Keep a charger list for the household', ch.on ? `${plural(ch.count, 'charger')} · updated ${when(ch.lastOk)} · once a week` : 'Every charger location from the open lists, once a week'),
    ch.on ? chSwitch('osm', 'OpenStreetMap', 'No key needed. The server asks once a week for everyone, so phones never ask Overpass themselves') : null,
    ch.on ? chSwitch('gov', 'Government charger lists', 'Queensland, New South Wales and Victoria') : null,
    ch.on && ch.error ? h('div', { class: 'setting-note' }, message('error', ch.error)) : null,
    ch.on ? h('p', { class: 'muted setting-note' }, Object.entries(ch.sources ?? {}).map(([k, v]) => `${SRC[k] ?? k}: ${v.error ? 'not working' : plural(v.count ?? 0, 'site')}`).join(' · ') || 'Not fetched yet.') : null,
    ch.on ? h('div', { class: 'device-body' }, ocm) : null,
    ch.on ? h('div', { class: 'actions setting-note' }, h('button', { class: 'btn btn-small', type: 'button', onclick: (e) => { e.target.disabled = true; act(() => api('POST', '/api/v1/web/refuel/refresh', { chargers: true })); } }, 'Get chargers now')) : null);
  // Home Assistant's sensors
  const ha = st.ha;
  const FUELS = [['u91', 'U91'], ['e10', 'E10'], ['u95', 'U95'], ['u98', 'U98'], ['diesel', 'Diesel'], ['premium_diesel', 'Premium diesel'], ['lpg', 'LPG'], ['e85', 'E85']];
  const haId = uid('rf-ha');
  const sensors = !ha.linked ? h('div', { class: 'card-body' }, message('note', 'Link Home Assistant first (Server › Home Assistant). Then the cheapest price near each person\'s Home and Work can show in it.'))
    : h('div', {},
      h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: haId }, 'Cheapest-price sensors'), h('span', { class: 'muted' }, 'sensor.plenty_refuel_<person>_<home or work>_<fuel>_cheapest')),
        switchBtn(haId, ha.on, () => save({ ha: { on: !ha.on } }))),
      ha.on ? h('fieldset', { class: 'setting-note' }, h('legend', {}, 'Fuels'), FUELS.map(([v, t]) => h('label', { class: 'check' },
        h('input', { type: 'checkbox', checked: ha.fuels.includes(v) ? true : null, onchange: () => save({ ha: { fuels: ha.fuels.includes(v) ? ha.fuels.filter((x) => x !== v) : [...ha.fuels, v] } }) }), ` ${t}`))) : null,
      ha.on ? pick('rf-ha-km', 'Within', ha.km, [[2, '2 km'], [5, '5 km'], [10, '10 km'], [20, '20 km']], (v) => save({ ha: { km: v } })) : null,
      h('p', { class: 'muted setting-note' }, 'Only for people who turn on Show in Home Assistant on their Home or Work in Plenty Refuel.'));
  return [
    card('Fuel prices by state', [h('div', { class: 'card-body' }, message('note', st.footer)), ...st.states.map(stateRow)], { sub: 'Add each state\'s key once, here, for everyone. Tap a state for what it gives and the steps to get its key.' }),
    card('Schedule and history', schedule),
    card('Chargers', chargers, { sub: 'Every charger from OpenStreetMap, Open Charge Map and the government lists, merged. Network sites are in these lists too.' }),
    card('Home Assistant', sensors, { sub: 'The cheapest price near Home and Work, as sensors.' }),
  ];
}

// ------------------------------------------------------------------ backups
/** 0.36.0 (ENG-10): deletes the brake stopped (a phone deleting more than half of a kind at once), each with Go ahead
 * and Keep them, and Bring back: everything one person's phones deleted since a time, from the server's copies. */
async function brakeCards() {
  const [{ held }, { users }, lim] = await Promise.all([api('GET', '/api/v1/web/deletes/held'), api('GET', '/api/v1/web/users'), api('GET', '/api/v1/web/delete-brake')]);
  const answer = (x, go) => act(() => api('POST', `/api/v1/web/deletes/held/${x.id}`, { go }));
  const out = [];
  if (held.length) {
    out.push(card('Waiting deletes', held.map((x) => h('div', { class: 'item' },
      h('div', { class: 'grow' }, h('span', { class: 'name' }, `${x.personName ?? 'Someone'}'s ${x.deviceName ?? 'phone'} wants to delete ${x.count} of ${x.total} ${x.c}`),
        h('span', { class: 'muted' }, `Asked ${ago(x.at)}. Nothing is deleted until someone says go ahead.`)),
      h('button', { class: 'btn btn-small', onclick: () => answer(x, false) }, 'Keep them'),
      h('button', { class: 'btn btn-small btn-danger', onclick: async () => {
        if (await confirmDialog(`Delete ${x.count} ${x.c}?`, `They go to Recently deleted for 30 days, where you can put them back.`, { ok: 'Go ahead', danger: true })) answer(x, true);
      } }, 'Go ahead'))), { sub: 'A phone that deletes more than half of something at once is asked first.' }));
  }
  const who = h('select', { class: 'fit', 'aria-label': 'Whose phones' }, users.filter((u) => !u.gone).map((u) => h('option', { value: u.id }, u.name)));
  const when = h('select', { class: 'fit', 'aria-label': 'Deleted since' }, [['1', 'In the last hour'], ['24', 'Today and yesterday'], ['168', 'In the last 7 days'], ['720', 'In the last 30 days']].map(([v, t]) => h('option', { value: v }, t)));
  const go = h('button', { class: 'btn btn-small btn-primary', type: 'button', onclick: async () => {
    const name = who.selectedOptions[0]?.textContent ?? '';
    if (!await confirmDialog(`Bring back what ${name}'s phones deleted?`, `Everything deleted ${when.selectedOptions[0]?.textContent.toLowerCase()} comes back on every phone it was on.`, { ok: 'Bring back' })) return;
    await act(async () => {
      const r = await api('POST', '/api/v1/web/deleted/bring-back', { person: who.value, since: Date.now() - Number(when.value) * 3_600_000 });
      await noticeDialog('Brought back', `${plural(r.back, 'thing')} came back.${r.notKept ? ` ${plural(r.notKept, 'thing')} had no copy left.` : ''}`);
    });
  } }, 'Bring back');
  const saveLim = () => act(() => api('PUT', '/api/v1/web/delete-brake', { min: Number(minSel.value), share: Number(shareSel.value) }));
  const minSel = h('select', { class: 'fit', 'aria-label': 'At least this many things', onchange: saveLim }, lim.mins.map((n) => h('option', { value: n, selected: n === lim.min ? true : null }, `${n} or more`)));
  const shareSel = h('select', { class: 'fit', 'aria-label': 'More than this share', onchange: saveLim }, lim.shares.map((n) => h('option', { value: n, selected: n === lim.share ? true : null }, `more than ${n}%`)));
  out.push(card('Ask first before mass deletes', h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'When a phone deletes'), h('span', { class: 'muted' }, 'of one kind of someone\'s things within an hour, it waits for them (or an admin) to say go ahead.')), minSel, shareSel)));
  out.push(card('Bring back', h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'What one person\'s phones deleted'), h('span', { class: 'muted' }, 'From the server\'s copies, kept 30 days.')), who, when, go)));
  return out;
}

/** Recently deleted (0.11.1): everything deleted in the last 30 days, with Put back. */
async function deletedTab() {
  const d = await api('GET', '/api/v1/web/deleted');
  const q = new URLSearchParams(location.hash.split('?')[1] ?? '');
  const only = apps().find((a) => a.key === q.get('app'));
  const who = q.get('who');
  const inApp = only ? d.items.filter((it) => only.colls.includes(it.c)) : d.items;
  const owners = [...new Set(inApp.map((it) => it.owner))].sort((a, b) => (a === 'The household') - (b === 'The household') || a.localeCompare(b));
  const items = who ? inApp.filter((it) => it.owner === who) : inApp;
  const left = (it) => Math.max(0, d.days - Math.floor((Date.now() - it.deleted) / DAY));
  const base = `#deleted?${only ? `app=${only.key}&` : ''}`;
  const chips = owners.length > 1 ? h('nav', { class: 'tabs', 'aria-label': 'Whose things' },
    h('a', { href: base, 'aria-current': !who ? 'page' : null }, 'Everyone'),
    owners.map((o) => h('a', { href: `${base}who=${encodeURIComponent(o)}`, 'aria-current': who === o ? 'page' : null }, o))) : null;
  const putBack = async (all, what) => {
    if (all.length > 1 && !await confirmDialog(`Put back ${all.length} things?`, what, { ok: 'Put back' })) return;
    await act(async () => { for (const x of all) await api('POST', '/api/v1/web/deleted/restore', { c: x.c, id: x.id }); });
  };
  const shared = items.filter((it) => !it.hidden);
  // private things are never named: counted by whose and what kind, and put back together
  const priv = new Map();
  for (const it of items.filter((x) => x.hidden)) {
    const k = `${it.owner}\n${it.kind}`;
    if (!priv.has(k)) priv.set(k, { owner: it.owner, kind: it.kind, all: [] });
    priv.get(k).all.push(it);
  }
  const head = pageHead(only ? `Recently deleted: ${only.name}` : 'Recently deleted', `Kept for ${d.days} days. Putting something back brings it back on every phone it was on.`, only ? h('a', { class: 'btn', href: '#deleted' }, 'Show everything') : null);
  const brake = only ? [] : await brakeCards();
  if (!items.length) return [head, ...brake, chips, h('section', { class: 'card' }, h('p', { class: 'empty' }, `Nothing deleted in the last ${d.days} days.`))];
  return [head, ...brake, chips,
    shared.length ? card('Shared things', shared.map((it) => h('div', { class: 'item' },
      h('div', { class: 'grow' }, h('span', { class: 'name' }, shorten(it.name), it.oldInstall ? h('span', { class: 'badge warn' }, 'OLD INSTALL') : null),
        h('span', { class: 'muted' }, `${it.kind} · ${it.owner} · deleted ${ago(it.deleted)}${it.by ? ` by ${it.by}` : ''} · ${plural(left(it), 'day')} left`)),
      h('button', { class: 'btn btn-small btn-primary', onclick: () => putBack([it]) }, 'Put back', h('span', { class: 'sr' }, ` ${it.name}`))))) : null,
    priv.size ? card('Private things', [...priv.values()].map((g) => h('div', { class: 'item' },
      h('span', { class: 'ico', 'aria-hidden': 'true' }, icon(I.lock, { size: 18 })),
      h('div', { class: 'grow' }, h('span', { class: 'name' }, `${g.owner} · ${g.kind}`), h('span', { class: 'muted' }, `${plural(g.all.length, 'thing')} · names aren't shown`)),
      h('button', { class: 'btn btn-small btn-primary', onclick: () => putBack(g.all, `${g.kind}, from ${g.owner}.`) }, g.all.length > 1 ? `Put back all ${g.all.length}` : 'Put back', h('span', { class: 'sr' }, ` (${g.owner}, ${g.kind})`)))),
    { sub: 'Private things are counted, never named.' }) : null];
}

/** 0.35.3: the activity log (design: the Connect card's Designs, "Activity log reader 1.0.0"). Newest first; filters by
 * person, phone, app and time, and a search, all redrawn in place so the search keeps its focus; a page at a time. Only
 * what the log holds: what was done and by whom, never what's in anyone's things. */
const WHEN = [['', 'Any time'], ['today', 'Today'], ['7', 'Last 7 days'], ['30', 'Last 30 days']];
async function activityTab() {
  const q0 = new URLSearchParams(location.hash.split('?')[1] ?? '');
  const want = Object.fromEntries(['person', 'device', 'app', 'when', 'q'].map((k) => [k, q0.get(k) ?? '']));
  const query = (before) => {
    const p = new URLSearchParams();
    for (const k of ['person', 'device', 'app', 'q']) if (want[k]) p.set(k, want[k]);
    if (want.when) p.set('since', String(want.when === 'today' ? new Date().setHours(0, 0, 0, 0) : Date.now() - Number(want.when) * DAY));
    if (before) p.set('before', before);
    return `/api/v1/web/activity?${p}`;
  };
  const first = await api('GET', query());
  const head = pageHead('Activity', `What happened on this server in the last ${first.days} days, newest first. What was done and by whom, never what's in anyone's things.`);
  const filtered = () => Object.values(want).some(Boolean);
  if (!first.total && !filtered()) return [head, h('section', { class: 'card' }, h('p', { class: 'empty' }, 'Nothing has happened on this server yet.'))];
  let next = first.next;
  let shown = 0;
  const row = (x) => h('div', { class: 'item activity' },
    x.app ? appIcon(x.app.key, 28) : h('span', { class: 'ico', 'aria-hidden': 'true' }, icon(I.activity, { size: 18 })),
    h('div', { class: 'grow' }, h('span', { class: 'name' }, x.text),
      h('span', { class: 'muted' }, [au(x.at, { time: true }), x.device?.name, x.app?.name].filter(Boolean).join(' · '))));
  const list = h('div', { class: 'activity-list' });
  const count = h('p', { class: 'muted activity-count', 'aria-live': 'polite' });
  const older = h('button', { class: 'btn', type: 'button' }, 'Show older');
  const foot = h('div', { class: 'activity-foot' }, older);
  const results = h('section', { class: 'card' }, list, foot);
  const nothing = h('section', { class: 'card', hidden: true }, h('p', { class: 'empty' }, 'Nothing matches. ',
    h('button', { class: 'btn btn-small', type: 'button', onclick: () => clearAll() }, 'Clear search')));
  const draw = (b, add = false) => {
    if (!add) list.replaceChildren();
    list.append(...b.items.map(row));
    shown = add ? shown + b.items.length : b.items.length;
    next = b.next;
    older.hidden = !b.more;
    results.hidden = !b.items.length;
    nothing.hidden = !!b.items.length;
    count.textContent = b.total ? `${b.total === shown ? `${plural(b.total, 'thing')}` : `${shown} of ${b.total}`}` : '';
  };
  const keep = () => {
    const p = new URLSearchParams();
    for (const [k, v] of Object.entries(want)) if (v) p.set(k, v);
    history.replaceState(null, '', `#activity${p.size ? `?${p}` : ''}`);
  };
  let asked = 0;
  const reload = async () => {
    const mine = ++asked;
    keep();
    try {
      const b = await api('GET', query());
      if (mine === asked) draw(b);
    } catch (e) {
      await noticeDialog('That didn\'t work', e.message);
    }
  };
  older.addEventListener('click', async () => {
    older.disabled = true;
    try {
      draw(await api('GET', query(next)), true);
    } catch (e) {
      await noticeDialog('That didn\'t work', e.message);
    } finally {
      older.disabled = false;
    }
  });
  const choice = (k, label, options) => {
    const id = uid(`act-${k}`);
    const sel = h('select', { id }, options.map(([v, l]) => h('option', { value: v, selected: want[k] === v ? true : null }, l)));
    sel.addEventListener('change', () => { want[k] = sel.value; reload(); });
    return h('label', { class: 'field filter', for: id }, label, sel);
  };
  const selects = [
    choice('person', 'Person', [['', 'Everyone'], ...first.people.map((p) => [p.id, p.name])]),
    choice('device', 'Phone', [['', 'Every phone'], ...first.devices.map((d) => [d.id, d.name])]),
    choice('app', 'App', [['', 'Every app'], ...first.apps.map((a) => [a.key, a.name])]),
    choice('when', 'When', WHEN),
  ];
  let wait = null;
  const search = h('input', { type: 'search', class: 'search', placeholder: 'Search the activity', 'aria-label': 'Search the activity', value: want.q });
  const clear = h('button', { class: 'icon-btn search-clear', type: 'button', 'aria-label': 'Clear the search', hidden: !want.q, onclick: () => { search.value = ''; clear.hidden = true; want.q = ''; reload(); search.focus(); } }, icon(I.close, { size: 20 }));
  search.addEventListener('input', () => {
    clear.hidden = !search.value;
    clearTimeout(wait);
    wait = setTimeout(() => { want.q = search.value.trim(); reload(); }, 300);
  });
  search.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter') return;
    clearTimeout(wait);
    want.q = search.value.trim();
    reload();
  });
  const clearAll = () => {
    for (const k of Object.keys(want)) want[k] = '';
    search.value = '';
    clear.hidden = true;
    for (const l of selects) l.querySelector('select').value = '';
    reload();
    search.focus();
  };
  draw(first);
  return [head, h('div', { class: 'search-wrap' }, search, clear), h('div', { class: 'filters' }, selects), count, results, nothing];
}

async function backupsTab() {
  const b = await api('GET', '/api/v1/web/backups');
  const keep = h('select', { id: 'keep', class: 'fit' }, b.choices.map((m) => h('option', { value: m, selected: m === b.keepMonths ? true : null }, m ? plural(m, 'month') : 'Until deleted')));
  keep.addEventListener('change', () => act(() => api('PUT', '/api/v1/web/backups', { keepMonths: Number(keep.value) })));
  const out = h('div');
  // When each backup was made, in this computer's time. The server names backups by their UTC date, so a backup made
  // on a Sunday morning in Queensland is named Saturday: use the time the server gives (made), or the last backup's
  // time for the newest one, and only fall back to the name.
  const utcDay = (ms) => new Date(ms).toISOString().slice(0, 10);
  const whenOf = (x) => {
    const ms = x.made ?? (b.last && utcDay(b.last) === x.date ? b.last : null);
    if (ms) return au(ms, { weekday: true, time: true });
    return au(new Date(`${x.date}T12:00:00Z`), { weekday: true, timeZone: 'UTC' });
  };
  const backUp = h('button', { class: 'btn btn-primary', onclick: async () => {
    out.replaceChildren(message('note', 'Backing up…'));
    try {
      await api('POST', '/api/v1/web/backups');
      route();
    } catch (e) {
      out.replaceChildren(message('error', e.message));
    }
  } }, 'Back up now');
  const today = b.last && new Date(b.last).toDateString() === new Date().toDateString();
  const lastWords = !b.last ? 'no backup yet' : `last one ${au(b.last, today ? { day: false, month: false, year: false, time: true } : { time: true })}${today ? ' today' : ''}`;
  // phone backups: each phone (and whose it is), then each backup with a download for admins (0.35.0)
  const phones = new Map();
  for (const x of b.phones) {
    const k = `${x.device}`;
    if (!phones.has(k)) phones.set(k, { phone: x.phone, person: x.person, list: [] });
    phones.get(k).list.push(x);
  }
  const dl = async (x, btn) => {
    btn.disabled = true;
    try {
      barOn();
      const r = await fetch(`/api/v1/web/backups/phone/${encodeURIComponent(x.id)}`, { credentials: 'same-origin' });
      if (!r.ok) throw new Error((await r.json().catch(() => null))?.message ?? 'That download didn\'t work.');
      const blob = await r.blob();
      const name = /filename\*?=(?:UTF-8'')?"?([^";]+)"?/i.exec(r.headers.get('content-disposition') ?? '')?.[1];
      const a = h('a', { href: URL.createObjectURL(blob), download: name ? decodeURIComponent(name) : `${x.app}-backup` });
      document.body.append(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(a.href), 60000);
    } catch (e) {
      await noticeDialog('That didn\'t work', e.message);
    } finally {
      barOff();
      btn.disabled = false;
    }
  };
  const copyLine = !b.copy ? 'Backups are in the data folder, on the same disk as your data.'
    : b.copy.ok === false ? b.copy.message
    : b.copy.last ? `Backups are in the data folder, and copied to ${b.copy.dir} (last copy ${au(b.copy.last, { day: false, month: false, year: false, time: true })}${new Date(b.copy.last).toDateString() === new Date().toDateString() ? ' today' : `, ${au(b.copy.last)}`}).`
    : `Backups are in the data folder, and each night's is copied to ${b.copy.dir} (none copied yet).`;
  return [
    pageHead('Backups', `A copy of everything every night after 3 am · ${lastWords}`, backUp),
    h('p', { class: 'note gold' }, 'Backups don\'t include data/keys.json, the key that unlocks them. Keep a copy of it somewhere safe, away from the server.'),
    message(b.copy?.ok === false ? 'error' : 'muted', copyLine),
    out,
    card('Server backups', h('div', {},
      h('div', { class: 'card-body' },
        h('label', { class: 'field', for: 'keep' }, 'Keep server backups for', keep)),
      b.server.length ? b.server.map((x) => {
        const when = whenOf(x);
        return h('div', { class: 'item' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, when), h('span', { class: 'muted' }, size(x.size))),
          h('button', { class: 'btn btn-small btn-danger', onclick: async () => {
            if (!await confirmDialog(`Put back the backup from ${when}?`, 'Everything on the server goes back to how it was then: changes since are set aside (in a before-restore folder next to the data, not deleted), and phones added since will need adding again. The server restarts to do it, which takes a few seconds.', { ok: 'Put it back', danger: true })) return;
            try {
              await api('POST', '/api/v1/web/backups/restore', { date: x.date, confirm: x.date });
              out.replaceChildren(message('note', 'Restarting with that backup… this page reloads by itself.'));
              const back = async () => {
                try {
                  await api('GET', '/api/v1/about');
                  location.reload();
                } catch {
                  setTimeout(back, 1500);
                }
              };
              setTimeout(back, 2500);
            } catch (e) {
              out.replaceChildren(message('error', e.message));
            }
          } }, 'Put back', h('span', { class: 'sr' }, ` the backup from ${when}`)));
      }) : h('p', { class: 'empty' }, 'No backups yet. The first one runs tonight after 3 am, or use Back up now.')),
      { sub: 'Put back puts the server back to that night (the server restarts itself to do it; with Docker it comes straight back).' }),
    card('Phone backups', phones.size ? [...phones.values()].map((g) => h('details', { class: 'device-open' },
      h('summary', { class: 'item' }, h('span', { class: 'ico', 'aria-hidden': 'true' }, icon(I.device)),
        h('div', { class: 'grow' }, h('span', { class: 'name' }, g.person ? `${g.person}'s ${g.phone}` : g.phone), h('span', { class: 'muted' }, `${plural(g.list.length, 'file')} · ${[...new Set(g.list.map((x) => appName(x.app)))].join(', ')}`)),
        h('span', { class: 'muted' }, ago(Math.max(...g.list.map((x) => x.made ?? 0)))), icon(I.chevron, { size: 18 })),
      h('div', { class: 'device-body' }, g.list.map((x) => {
        const btn = h('button', { class: 'btn btn-small', type: 'button', onclick: () => dl(x, btn) }, icon(I.down, { size: 18 }), 'Download', h('span', { class: 'sr' }, ` ${appName(x.app)} from ${au(x.made, { time: true })}`));
        return h('div', { class: 'item' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, appName(x.app)), h('span', { class: 'muted' }, `${au(x.made, { time: true })} · ${size(x.size)}`)), btn);
      })))) : h('p', { class: 'empty' }, 'No phone backups yet.'),
      { sub: 'Locked copies the phones keep here (the last 10 for each app on each phone). The server can\'t open them: a download stays locked with that person\'s backup password, and each download is logged. Any of the same person\'s phones can bring one back.' }),
  ];
}

// ------------------------------------------------------------------ maps
async function mapsTab() {
  const parts = [];
  const m = await api('GET', '/api/v1/web/maps');
  const rows = m.regions.map((r) => h('div', { class: 'item' },
    h('div', { class: 'grow' }, h('span', { class: 'name' }, r.name.replace(/\.mwm$/, '').replace(/_/g, ' ')), h('span', { class: 'muted' }, `${size(r.size)}${r.version ? ` · map data ${r.version}` : ''}`)),
    h('span', { class: 'muted' }, `added ${ago(r.added)}`),
    h('button', { class: 'btn btn-small btn-danger', onclick: async () => {
      if (!await confirmDialog(`Remove ${r.name.replace(/\.mwm$/, '').replace(/_/g, ' ')} from the server?`, 'Phones that already have it keep it.', { ok: 'Remove', danger: true })) return;
      await act(() => api('DELETE', `/api/v1/web/maps/${encodeURIComponent(r.name)}`));
    } }, 'Remove', h('span', { class: 'sr' }, ` ${r.name}`))));
  parts.push(card('Maps stored on this server', h('div', {},
    h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: 'maps-prefer' }, 'Phones get maps from this server first'), h('span', { class: 'muted' }, 'Saves mobile data and works when CoMaps\' servers are busy')),
      switchBtn('maps-prefer', m.preferServer, safely(async () => {
        await api('PUT', '/api/v1/web/maps', { preferServer: !m.preferServer });
        route();
      }))),
    rows.length ? rows : h('p', { class: 'empty' }, 'No maps here yet. When a phone downloads a map, it can save a copy here for the others.'),
    mapUpload())));
  return parts;
}

// ------------------------------------------------------------------ country maps (Find and Refuel)
const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
/** The countries' maps the server keeps (cut from Protomaps' daily build), Add and Remove, and the update day. */
async function countryMapsTab() {
  const m = await api('GET', '/api/v1/web/maps/countries');
  const regionName = (code) => { try { return new Intl.DisplayNames(['en'], { type: 'region' }).of(code); } catch { return code; } };
  const rows = m.countries.map((c) => h('div', { class: 'item' },
    h('div', { class: 'grow' }, h('span', { class: 'name' }, c.name),
      h('span', { class: 'muted' }, c.status === 'ready' ? `${size(c.bytes)} · updated ${c.updated ? ago(c.updated) : 'not yet'}${c.updating ? ' · updating now' : ''}`
        : c.status === 'downloading' ? `Getting it${c.percent != null ? ` · ${c.percent}%` : '…'}` : (c.error ?? 'Waiting to try again'))),
    h('button', { class: 'btn btn-small btn-danger', type: 'button', onclick: async () => {
      if (!await confirmDialog(`Remove ${c.name} from the server?`, 'Phones in the household get their map from OpenFreeMap there instead, until someone asks for it again. Copies on phones stay.', { ok: 'Remove', danger: true })) return;
      await act(() => api('DELETE', `/api/v1/web/maps/countries/${c.code}`));
    } }, 'Remove', h('span', { class: 'sr' }, ` ${c.name}`))));
  const pick = h('select', { id: 'country-add' }, h('option', { value: '' }, 'Pick a country'),
    [...new Set(Array.from({ length: 26 * 26 }, (_, i) => String.fromCharCode(65 + Math.floor(i / 26), 65 + (i % 26))))]
      .map((code) => [code, regionName(code)]).filter(([code, n]) => n && n !== code && !m.countries.some((c) => c.code === code))
      .sort((a, b) => a[1].localeCompare(b[1])).map(([code, n]) => h('option', { value: code }, n)));
  const day = h('select', { id: 'country-day', onchange: safely(async () => {
    await api('PUT', '/api/v1/web/maps/countries', { day: day.value === '' ? null : Number(day.value) });
    route();
  }) }, h('option', { value: '', selected: m.day == null ? true : null }, 'Any day (once a week)'), DAYS.map((d, i) => h('option', { value: String(i), selected: m.day === i ? true : null }, d)));
  return [card('Country maps on this server', h('div', {},
    rows.length ? rows : h('p', { class: 'empty' }, 'No countries yet. A country is added when anyone in the household opens Plenty Find there, or add one here.'),
    h('div', { class: 'card-body' }, h('div', { class: 'form' }, h('label', { class: 'field', for: 'country-add' }, 'Add a country', pick)),
      h('div', { class: 'actions' }, h('button', { class: 'btn', type: 'button', onclick: safely(async () => {
        if (!pick.value) return;
        await act(() => api('POST', '/api/v1/web/maps/countries', { code: pick.value }));
      }) }, icon(I.plus, { size: 18 }), 'Add')),
      h('div', { class: 'form' }, h('label', { class: 'field', for: 'country-day' }, 'Update every week on', day)),
      h('p', { class: 'muted' }, `${size(m.total || 0)} of maps${m.free != null ? ` · ${size(m.free)} free on the disk` : ''}. Country maps don't count to anyone's storage. The server keeps 10 GB free and says no to a new country before that.`),
      m.tool ? null : message('note', 'This server\'s image has no map tool yet. Update Plenty Connect to get country maps.'),
      h('p', { class: 'muted' }, 'The server gets maps from Protomaps\' daily build (build.protomaps.com). Phones get them only from this server, never from Protomaps. Map data © OpenStreetMap contributors.'))),
  { sub: 'Plenty Find and Plenty Refuel show these maps. Only an admin removes one.' })];
}

/** Home Assistant for Find: whose home or away goes, and whether arrived, left, help and crash events go. */
async function findHaTab() {
  const x = await api('GET', '/api/v1/web/find/ha');
  const save = (body) => act(() => api('PUT', '/api/v1/web/find/ha', body));
  return [card('Home Assistant', h('div', {},
    x.connected ? null : message('note', 'Connect Home Assistant first (Server › Home Assistant).'),
    x.everyone.map((p) => h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: `ha-find-${p.id}` }, p.name), h('span', { class: 'muted' }, `Home or away, as device_tracker.plenty_find_${p.id.toLowerCase().replace(/[^a-z0-9]/g, '_')}`)),
      switchBtn(`ha-find-${p.id}`, x.people.includes(p.id), safely(() => save({ people: x.people.includes(p.id) ? x.people.filter((i) => i !== p.id) : [...x.people, p.id] }))))),
    h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: 'ha-find-events' }, 'Events'), h('span', { class: 'muted' }, 'plenty_find_arrived, plenty_find_left, plenty_find_help and plenty_find_crash, with the person\'s name and the place')),
      switchBtn('ha-find-events', x.events, safely(() => save({ events: !x.events }))))),
  { sub: 'Only the people you tick here. Home Assistant never gets anyone\'s position, only home or away.' })];
}

/** Add a map region file (.mwm, from Plenty Maps or CoMaps) from this computer. */
function mapUpload() {
  const out = h('div');
  const input = h('input', { type: 'file', id: 'map-file', accept: '.mwm', class: 'sr file-input' });
  input.addEventListener('change', async () => {
    const file = input.files?.[0];
    if (!file) return;
    if (!/^[A-Za-z0-9_.\-]+\.mwm$/.test(file.name)) {
      out.replaceChildren(message('error', 'Pick a map region file: a name like Australia_Queensland.mwm.'));
      return;
    }
    out.replaceChildren(message('note', `Sending ${file.name} (${size(file.size)})…`));
    try {
      const r = await fetch(`/api/v1/web/maps/${encodeURIComponent(file.name)}`, { method: 'PUT', credentials: 'same-origin', headers: { 'Content-Type': 'application/octet-stream' }, body: file });
      if (!r.ok) throw new Error((await r.json().catch(() => null))?.message ?? 'That didn\'t work. Try again.');
      route();
    } catch (e) {
      out.replaceChildren(message('error', e.message));
    }
  });
  return h('div', { class: 'card-body' }, out, h('div', { class: 'actions' }, input,
    h('label', { class: 'btn', for: 'map-file' }, icon(I.plus, { size: 18 }), 'Add a map file')),
  h('p', { class: 'muted' }, 'A region file (.mwm) from Plenty Maps or CoMaps. Phones in the household can then get it from here.'));
}

/**
 * Who sees a calendar link: everyone in the household (the default), or just the people picked. Always view only,
 * as its events come from the website.
 */
function linkShareDialog(c) {
  const people = state.overview?.people ?? [];
  const parts = shareParts(c.shareRaw ?? 'household:view');
  const everyone = parts.kind === 'household';
  const { dlg, body, foot } = modal(`Who sees ${c.label}`);
  const name = uid('ls-who');
  const all = h('input', { type: 'radio', name, id: uid('ls-all'), checked: everyone ? true : null });
  const some = h('input', { type: 'radio', name, id: uid('ls-some'), checked: everyone ? null : true });
  const ticks = people.map((p) => {
    const id = uid('ls-p');
    return h('label', { class: 'check', for: id }, h('input', { type: 'checkbox', id, 'data-person': p.id, checked: everyone || parts.rights[p.id] ? true : null }), ` ${p.name}`);
  });
  const list = h('div', { class: 'checks stack', hidden: everyone, role: 'group', 'aria-label': 'Who sees it' }, ticks);
  all.addEventListener('change', () => { list.hidden = true; });
  some.addEventListener('change', () => { list.hidden = false; });
  const err = h('div');
  body.append(
    h('p', { class: 'muted' }, 'It shows on their phones as its own calendar, view only (its events come from the website).'),
    h('div', { class: 'radios', role: 'radiogroup', 'aria-label': 'Who sees it' },
      h('label', { class: 'check', for: all.id }, all, ' Everyone in the household'),
      h('label', { class: 'check', for: some.id }, some, ' Just these people')),
    list, err);
  foot.append(cancelButton(dlg), h('button', { class: 'btn btn-primary', type: 'button', onclick: async () => {
    let share = 'household:view';
    if (some.checked) {
      const picked = [...list.querySelectorAll('input[data-person]')].filter((x) => x.checked).map((x) => `${x.dataset.person}=view`);
      share = picked.length ? `people:${picked.join(',')}` : 'private';
    }
    try {
      await api('PATCH', `/api/v1/web/links/${c.id}`, { share });
      dlg.close();
      await refresh();
    } catch (e) {
      err.replaceChildren(message('error', e.message));
    }
  } }, 'Save'));
  dlg.showModal();
}

/** The calendar links the server checks: check now, how often, who sees it, rename, remove. */
async function linksCard() {
  const [{ items }, { status }] = await Promise.all([api('GET', '/api/v1/web/list/calendars'), api('GET', '/api/v1/web/links')]);
  const links = items.filter((c) => c.kind === 'link');
  if (!links.length) return null;
  return card('Calendar links', links.map((c) => {
    const st = status[c.id] ?? {};
    const often = h('select', { class: 'small', 'aria-label': `How often to check ${c.label}` }, [['hourly', 'Every hour'], ['daily', 'Every day'], ['weekly', 'Every week']].map(([v, t]) => h('option', { value: v, selected: v === (c.refresh ?? 'daily') ? true : null }, t)));
    often.addEventListener('change', () => act(() => api('PATCH', `/api/v1/web/links/${c.id}`, { refresh: often.value })));
    return h('div', { class: 'item' },
      h('div', { class: 'grow' }, h('span', { class: 'name' }, c.label), h('span', { class: 'muted' }, (st.error ? `Problem: ${st.error}` : `${plural(st.count ?? 0, 'event')} · checked ${ago(st.at)}`) + ` · added by ${c.household ? 'the household' : c.owner} · ${c.share}`)),
      h('div', { class: 'actions' }, often,
        h('button', { class: 'btn btn-small', onclick: () => act(() => api('POST', `/api/v1/web/links/${c.id}/refresh`)) }, 'Check now', h('span', { class: 'sr' }, ` ${c.label}`)),
        h('button', { class: 'btn btn-small', title: c.share, onclick: () => linkShareDialog(c) }, 'Who sees it', h('span', { class: 'sr' }, ` (${c.label}: ${c.share})`)),
        h('button', { class: 'btn btn-small', onclick: () => askDialog(`Rename ${c.label}`, 'Name', {
          value: c.label, hint: 'What everyone sees in Plenty Calendar.', save: async (name) => { await api('PATCH', `/api/v1/web/links/${c.id}`, { name }); await refresh(); },
        }) }, 'Rename', h('span', { class: 'sr' }, ` ${c.label}`)),
        h('button', { class: 'btn btn-small btn-danger', onclick: async () => {
          if (!await confirmDialog(`Remove ${c.label}?`, 'It goes from every phone.', { ok: 'Remove', danger: true })) return;
          await act(() => api('DELETE', `/api/v1/web/links/${c.id}`));
        } }, 'Remove', h('span', { class: 'sr' }, ` ${c.label}`))));
  }), { sub: 'Links the server checks: the household\'s, and ones people added from Plenty Calendar (anyone can add one there, and "Share with family" moves a phone\'s own link here). Admins can manage them all.' });
}

/** In "make a new one": a public link switch, then read only or read and write (a hidden "link" field holds the choice). */
function linkPick(nameOf = () => '') {
  const id = uid('f-link');
  const hidden = h('input', { type: 'hidden', name: 'link', value: '' });
  const modes = h('div', { class: 'seg', role: 'group', 'aria-label': 'What people with the link can do', hidden: true },
    [['read', 'Read only'], ['write', 'Read and write']].map(([v, t]) => h('button', { type: 'button', 'aria-pressed': String(v === 'read'), onclick: (e) => {
      hidden.value = v;
      modes.querySelectorAll('button').forEach((b) => b.setAttribute('aria-pressed', String(b === e.currentTarget)));
    } }, t)));
  const words = h('p', { class: 'hint', hidden: true });
  const sw = switchBtn(id, false, () => {
    const on = sw.getAttribute('aria-checked') !== 'true';
    sw.setAttribute('aria-checked', String(on));
    sw.querySelector('.switch-word').textContent = on ? 'On' : 'Off';
    hidden.value = on ? (modes.querySelector('[aria-pressed=true]')?.textContent === 'Read and write' ? 'write' : 'read') : '';
    modes.hidden = !on;
    words.hidden = !on;
    words.textContent = `The link page shows the name "${nameOf() || 'it has'}" and the household's name, nothing else.`;
  });
  return h('div', { class: 'field wide' }, h('div', { class: 'setting flat' }, h('div', { class: 'grow' }, h('span', { class: 'name', id }, 'Public link'), h('span', { class: 'hint' }, 'Anyone with the link can open it in a browser, with no app.')), sw), hidden, modes, words);
}
const copyButton = (text, label = 'Copy link') => {
  const b = h('button', { class: 'btn btn-small', type: 'button', onclick: async () => {
    try {
      await navigator.clipboard.writeText(text);
      b.textContent = 'Copied';
    } catch {
      // plain http pages can't use the clipboard: show it selected instead
      const i = h('input', { type: 'text', value: text, readonly: true, 'aria-label': 'The link' });
      b.replaceWith(i);
      i.select();
    }
  } }, label);
  return b;
};
/** A calendar's, note's or list's public link: on or off, read only or read and write, when it stops, a new one. */
async function linkDialog(coll, it, label) {
  const { dlg, body, foot } = modal(`Public link for ${label}`);
  const out = h('div', { class: 'feed' });
  const err = h('div');
  body.append(out, err);
  foot.append(h('button', { class: 'btn btn-primary', type: 'button', onclick: () => dlg.close() }, 'Done'));
  const done = new Promise((r) => dlg.addEventListener('close', r));
  const path = `/api/v1/web/public/${coll}/${encodeURIComponent(it.id)}`;
  const put = async (b) => {
    err.replaceChildren();
    try {
      show((await api('PUT', path, b)).link);
    } catch (e) {
      err.replaceChildren(message('error', e.message));
    }
  };
  const show = (l) => {
    if (!l) {
      out.replaceChildren(h('p', { class: 'muted' }, 'Anyone with the link can open it in a browser, with no app and no sign-in.'),
        h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'button', onclick: () => put({ mode: 'read' }) }, icon(I.link, { size: 18 }), 'Make a link')));
      return;
    }
    const sid = uid('link-on');
    const until = h('select', { id: uid('link-until'), class: 'fit' }, [['keep', l.expires ? `On ${dateOf(l.expires)}` : 'Never'], ...(l.expires ? [['0', 'Never']] : []), ['1', 'After 1 day'], ['7', 'After 1 week'], ['30', 'After 1 month'], ['90', 'After 3 months'], ['365', 'After 1 year']].map(([v, t]) => h('option', { value: v }, t)));
    until.addEventListener('change', () => until.value !== 'keep' && put({ expiresDays: Number(until.value) || null }));
    out.replaceChildren(...[
      h('div', { class: 'setting flat' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: sid }, 'Link is on')), switchBtn(sid, l.on, () => put({ on: !l.on }))),
      l.on ? [
        h('div', { class: 'seg', role: 'group', 'aria-label': 'What people with the link can do' }, [['read', 'Read only'], ['write', 'Read and write']].map(([v, t]) => h('button', { type: 'button', 'aria-pressed': String(l.mode === v), onclick: () => put({ mode: v }) }, t))),
        l.mode === 'write' ? message('note', 'Anyone who gets this link can change it. Changes can be put back for 30 days.') : null,
        l.url ? [h('p', { class: 'link-text' }, l.url), h('div', { class: 'actions' }, copyButton(l.url), l.subscribe ? copyButton(l.subscribe, 'Copy calendar subscription') : null)] : message('note', 'Add the server\'s address in Settings first, so the link works.'),
        l.subscribe ? h('p', { class: 'muted' }, 'The subscription is for calendar apps, and is always read only.') : null,
        h('label', { class: 'field fit', for: until.id }, 'Stops working', until),
        h('p', { class: 'muted' }, [l.used ? `Last opened ${ago(l.used)}` : 'Not opened yet', l.outside ? null : 'only works at home until the server has a public address'].filter(Boolean).join(', ') + '.'),
        h('div', { class: 'actions' }, h('button', { class: 'btn btn-small btn-danger', type: 'button', onclick: async () => {
          if (await confirmDialog('Make a new link?', 'The old one stops working straight away.', { ok: 'Make a new link', danger: true })) put({ renew: true });
        } }, 'Make a new link'))] : h('p', { class: 'muted' }, 'Nobody can open it. Turn it back on and the same link works again.')].flat(3).filter(Boolean));
  };
  try {
    show((await api('GET', path)).link);
  } catch (e) {
    err.replaceChildren(message('error', e.message));
  }
  dlg.showModal();
  await done;
  await refresh().catch(() => {});
}

// ------------------------------------------------------------------ calendars (with links the server subscribes to)
async function calendarsTab(which = 'shared') {
  if (which === 'shared') {
    const parts = await listTab('Calendars', [['calendars', 'Shared calendars', 'The household\'s calendars, and any that people share with everyone or by a public link.']], { make: 'calendars', emptyText: 'No shared calendars yet. Use New calendar.' });
    parts.push(monthCard());
    return parts;
  }
  const parts = [];
  const err = h('div');
  const f = h('form', { class: 'card-body', novalidate: true },
    h('div', { class: 'form' },
      field('Calendar link', 'url', { type: 'url', kind: 'address', hint: 'An .ics or webcal:// link, like school terms, sports fixtures or bin days.' }),
      field('Name', 'calname', { maxlength: 60, autocomplete: 'off', hint: 'What everyone sees, like "School terms (Qld)".' }),
      h('label', { class: 'field', for: 'refresh' }, 'Check for changes', h('select', { id: 'refresh', name: 'refresh' }, h('option', { value: 'hourly' }, 'Every hour'), h('option', { value: 'daily', selected: true }, 'Every day'), h('option', { value: 'weekly' }, 'Every week')))),
    err, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Add for the household')));
  f.addEventListener('submit', async (e) => {
    e.preventDefault();
    clearErrors(f);
    err.replaceChildren(message('note', 'Checking the link…'));
    try {
      const r = await api('POST', '/api/v1/web/links', { url: f.url.value, name: f.calname.value, refresh: f.refresh.value });
      err.replaceChildren(message('good', `Added: ${plural(r.count, 'event')}. Everyone can subscribe to it in Plenty Calendar.`));
      setTimeout(route, 1200);
    } catch (ex) {
      showError(f, err, ex, { name: 'calname' });
    }
  });
  const lc = await linksCard();
  if (lc) parts.push(lc);
  parts.push(card('Add a calendar link', f, { sub: 'The server fetches it, so every phone gets it without each phone fetching the link. Shared view-only.' }));
  return parts;
}

/** Everyone's shared events, a month at a time. */
function monthCard(at = new Date()) {
  const title = h('h2', { class: 'grow', 'aria-live': 'polite' });
  const grid = h('div', { class: 'month-scroll' });
  let shown = new Date(at.getFullYear(), at.getMonth(), 1);
  const go = async (by) => {
    shown = new Date(shown.getFullYear(), shown.getMonth() + by, 1);
    const mine = shown;
    title.textContent = au(shown, { day: false });
    const first = new Date(shown.getFullYear(), shown.getMonth(), 1 - ((shown.getDay() + 6) % 7));
    const weeks = Math.ceil((((shown.getDay() + 6) % 7) + new Date(shown.getFullYear(), shown.getMonth() + 1, 0).getDate()) / 7);
    const end = new Date(first.getFullYear(), first.getMonth(), first.getDate() + weeks * 7);
    let events = [];
    try {
      events = (await api('GET', `/api/v1/web/calendar?from=${first.getTime() - 86_400_000}&to=${end.getTime() + 86_400_000}`)).events;
    } catch (e) {
      grid.replaceChildren(message('error', e.message));
      return;
    }
    if (mine !== shown) return; // moved on meanwhile
    const key = (d) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
    const days = new Map();
    for (const e of events) {
      // all-day events are kept as days (midnight UTC), not times
      const day = (ms) => (e.allDay ? new Date(new Date(ms).getUTCFullYear(), new Date(ms).getUTCMonth(), new Date(ms).getUTCDate()) : new Date(ms));
      const last = day(e.end);
      for (let d = day(e.start), n = 0; n < 60 && (n === 0 || d <= last); n++, d = new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1)) {
        if (!days.has(key(d))) days.set(key(d), []);
        days.get(key(d)).push(e);
      }
    }
    const today = key(new Date());
    const cells = Array.from({ length: weeks * 7 }, (_, i) => {
      const d = new Date(first.getFullYear(), first.getMonth(), first.getDate() + i);
      const list = days.get(key(d)) ?? [];
      return h('div', { class: `day${d.getMonth() === shown.getMonth() ? '' : ' out'}${key(d) === today ? ' today' : ''}`, role: 'listitem', 'aria-label': au(d, { weekday: true, year: false }) },
        h('span', { class: 'num', 'aria-hidden': 'true' }, d.getDate()),
        list.slice(0, 4).map((e) => {
          const time = e.allDay ? '' : au(e.start, { day: false, month: false, year: false, time: true });
          const el = h('span', { class: 'ev', title: [time, e.title, e.location, e.calendar].filter(Boolean).join(' · ') }, e.title || '(no name)', h('span', { class: 'sr' }, ` ${time}, ${e.calendar}`));
          el.style.borderInlineStartColor = e.color;
          return el;
        }), list.length > 4 ? h('span', { class: 'muted' }, `${list.length - 4} more`) : null);
    });
    grid.replaceChildren(h('div', { class: 'month' }, ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'].map((x) => h('div', { class: 'dow', 'aria-hidden': 'true' }, x)), h('div', { class: 'month-days', role: 'list' }, cells)));
  };
  const step = (by, l, i) => h('button', { class: 'btn btn-small', type: 'button', 'aria-label': l, onclick: () => go(by) }, icon(i, { size: 18 }));
  go(0);
  return h('section', { class: 'card' }, h('div', { class: 'card-head' }, title, h('div', { class: 'actions' }, step(-1, 'Month before', I.back), step(1, 'Month after', I.next))), grid);
}
/** Adds an event to one of the household's calendars. */
function eventDialog(cal) {
  const { dlg, body, foot, box } = modal(`New event in ${cal.label}`, { form: true });
  const two = (n) => String(n).padStart(2, '0');
  const t = new Date();
  const err = h('div');
  const allId = uid('all');
  const all = h('input', { type: 'checkbox', id: allId, name: 'all', checked: true });
  const from = field('Starts', 'from', { type: 'time', value: '09:00' });
  const to = field('Ends', 'to', { type: 'time', value: '10:00' });
  const times = h('div', { class: 'form', hidden: true }, from, to);
  all.addEventListener('change', () => { times.hidden = all.checked; });
  body.append(field('What', 'title', { maxlength: 200, autocomplete: 'off' }), field('Day', 'day', { type: 'date', value: `${t.getFullYear()}-${two(t.getMonth() + 1)}-${two(t.getDate())}` }), h('label', { class: 'check', for: allId }, all, ' All day'), times, field('Where', 'location', { maxlength: 300, autocomplete: 'off' }), err);
  foot.append(cancelButton(dlg), h('button', { class: 'btn btn-primary', type: 'submit' }, 'Add event'));
  box.addEventListener('submit', async (e) => {
    e.preventDefault();
    clearErrors(box);
    const f = box.elements;
    if (!f.title.value.trim()) return fieldError(f.title, 'Type what it is.');
    if (!f.day.value) return fieldError(f.day, 'Pick a day.');
    const [y, m, d] = f.day.value.split('-').map(Number);
    const at = (v) => { const [hh, mm] = v.split(':').map(Number); return new Date(y, m - 1, d, hh || 0, mm || 0).getTime(); };
    const start = f.all.checked ? Date.UTC(y, m - 1, d) : at(f.from.value);
    const end = f.all.checked ? start : at(f.to.value);
    if (end < start) return fieldError(f.to, 'It ends before it starts.');
    try {
      await api('POST', `/api/v1/web/inside/calendars/${encodeURIComponent(cal.id)}`, { op: 'add', title: f.title.value, start, end, allDay: f.all.checked, location: f.location.value });
      dlg.close();
      await route();
    } catch (ex) {
      showError(box, err, ex, { title: 'title' });
    }
  });
  dlg.showModal();
  box.elements.title.focus();
}

// ------------------------------------------------------------------ to-do lists
/** Shared lists, with what's on each. The household's own can be added to and ticked off here. */
async function todoTab() {
  const { items } = await api('GET', '/api/v1/web/list/todo');
  const [made] = await listTab('To-do lists', [['todo', 'Shared lists', 'The household\'s lists, and any that people share with everyone or by a public link.']], { make: 'todo', keep: (it) => it.kind === 'list', emptyText: 'No shared lists yet. Use New list.' });
  const lists = new Map(items.filter((it) => it.kind === 'list').map((l) => [l.id, { ...l, things: [] }]));
  for (const it of items) {
    if (it.kind === 'list') continue;
    let l = lists.get(it.listId) ?? [...lists.values()].find((x) => x.label === it.group && x.ownerId === it.ownerId);
    if (!l) {
      const k = `${it.group || 'To do'}\n${it.ownerId}`;
      if (!lists.has(k)) lists.set(k, { id: null, label: it.group || 'To do', share: it.share, household: false, things: [] });
      l = lists.get(k);
    }
    l.things.push(it);
  }
  const cards = [...lists.values()].sort((a, b) => a.label.localeCompare(b.label)).map((l) => {
    const mine = l.household && l.id;
    const change = (b) => act(() => api('POST', `/api/v1/web/inside/todo/${encodeURIComponent(l.id)}`, b));
    const rows = l.things.sort((a, b) => Number(a.done) - Number(b.done) || a.label.localeCompare(b.label)).map((t) => {
      const id = uid('td');
      return h('div', { class: `todo${t.done ? ' done' : ''}` }, mine ? h('input', { type: 'checkbox', id, checked: t.done ? true : null, onchange: () => change({ op: 'set', id: t.id, done: !t.done }) }) : h('span', { class: 'tick', 'aria-hidden': 'true' }, t.done ? '✓' : ''), h('label', { for: mine ? id : null, class: 'grow' }, t.label || '(no name)', !mine && t.done ? h('span', { class: 'sr' }, ' (done)') : null),
        mine ? h('button', { class: 'btn btn-small btn-danger', type: 'button', onclick: () => change({ op: 'remove', id: t.id }) }, 'Remove', h('span', { class: 'sr' }, ` ${t.label}`)) : null);
    });
    let add = null;
    if (mine) {
      const input = h('input', { type: 'text', maxlength: 300, autocomplete: 'off', 'aria-label': `Add to ${l.label}`, placeholder: 'Add something' });
      add = h('form', { class: 'todo-add', onsubmit: (e) => { e.preventDefault(); if (input.value.trim()) change({ op: 'add', title: input.value }); } }, input, h('button', { class: 'btn btn-small btn-primary', type: 'submit' }, 'Add'));
    }
    return card(l.label, h('div', { class: 'card-body' }, rows.length ? rows : h('p', { class: 'muted' }, 'Nothing on it.'), add), { sub: l.share });
  });
  return [made, ...cards];
}

// ------------------------------------------------------------------ routing
/** Does something, then shows the page again; if it fails, says why in the page's own dialog. */
async function act(fn) {
  try {
    await fn();
    await refresh();
  } catch (e) {
    await noticeDialog('That didn\'t work', e.message);
  }
}
/** For buttons that do something and show the page again themselves: a failure is said, not lost. */
const safely = (fn) => async () => {
  try {
    await fn();
  } catch (e) {
    await noticeDialog('That didn\'t work', e.message);
  }
};
async function refresh(rerender = true) {
  state.overview = await api('GET', '/api/v1/web/overview');
  if (rerender) await route();
}
let turn = 0;
async function route() {
  const mine = ++turn;
  const now = pageNow();
  const a = apps().find((x) => x.key === now);
  let content;
  try {
    if (a) content = await appPage(a);
    else switch (now) {
      case 'apps': content = appsPage(); break;
      case 'people': case 'users': content = await usersTab(); break;
      case 'person': content = await personPage(personNow()); break;
      case 'server': case 'home-assistant': content = await haTab(); break;
      case 'deleted': content = await deletedTab(); break;
      case 'backups': content = await backupsTab(); break;
      case 'activity': content = await activityTab(); break;
      case 'download': content = downloadTab(); break;
      case 'settings': content = settingsTab(); break;
      default: content = await homePage();
    }
  } catch (e) {
    if (e.status === 401) return start();
    content = [message('error', e.message)];
  }
  if (mine === turn) shell(content);
}

async function start() {
  // 0.36.0, K9: back from Pocket ID (to sign in, or after linking an account in Settings)
  const back = new URLSearchParams(location.search);
  if (back.get('signin') === 'oidc') {
    history.replaceState(null, '', `/${location.hash}`);
    if (back.get('code') && back.get('state')) {
      try {
        const r = await api('POST', '/api/v1/web/login/oidc', { code: back.get('code'), state: back.get('state') });
        if (r.linked) history.replaceState(null, '', '/#settings');
      } catch (e) {
        state.signInError = e.message;
      }
    } else {
      state.signInError = 'Pocket ID didn\'t sign you in. Try again, or sign in another way.';
    }
  }
  try {
    state.about = await api('GET', '/api/v1/about');
  } catch (e) {
    $app.replaceChildren(h('main', { class: 'welcome' }, message('error', e.message)));
    return;
  }
  if (!state.about.setUp) return setupPage();
  try {
    await refresh(false);
  } catch (e) {
    if (e.status === 401) return loginPage();
    $app.replaceChildren(h('main', { class: 'welcome' }, message('error', e.message)));
    return;
  }
  await route();
}
window.addEventListener('hashchange', () => {
  if (state.overview) refresh(false).catch(() => {}).then(() => route()).then(() => {
    document.getElementById('main')?.focus({ preventScroll: true });
    scrollTo(0, 0);
  });
});
start();
