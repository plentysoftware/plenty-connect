// Plenty Connect web page. Plain JavaScript, no outside code. Every element is built with createElement, so
// names people type (phones, people, notes) are always shown as text and can never run as code.
import { qr } from './qr.js';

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
};
// drawn in currentColor: the CSS gives it the accent in the top bar and the deeper green on the sign-in pages
function logo(size = 34, color = 'currentColor') {
  const s = document.createElementNS(SVG, 'svg');
  s.setAttribute('width', size);
  s.setAttribute('height', size);
  s.setAttribute('viewBox', '0 0 24 24');
  s.setAttribute('aria-hidden', 'true');
  for (const d of ['M20.6 8.2A9.6 9.6 0 0 0 5.2 5.2', 'M5.2 2.4v2.8H8', 'M3.4 15.8a9.6 9.6 0 0 0 15.4 3', 'M18.8 21.6v-2.8H16']) {
    const p = document.createElementNS(SVG, 'path');
    p.setAttribute('d', d);
    p.setAttribute('fill', 'none');
    p.setAttribute('stroke', color);
    p.setAttribute('stroke-width', '1.6');
    p.setAttribute('stroke-linecap', 'round');
    p.setAttribute('stroke-linejoin', 'round');
    s.append(p);
  }
  for (let a = 0; a < 360; a += 45) {
    const c = document.createElementNS(SVG, 'circle');
    c.setAttribute('cx', (12 + 5.2 * Math.sin((a * Math.PI) / 180)).toFixed(2));
    c.setAttribute('cy', (12 - 5.2 * Math.cos((a * Math.PI) / 180)).toFixed(2));
    c.setAttribute('r', '1.05');
    c.setAttribute('fill', color);
    s.append(c);
  }
  const c = document.createElementNS(SVG, 'circle');
  c.setAttribute('cx', '12');
  c.setAttribute('cy', '12');
  c.setAttribute('r', '2.1');
  c.setAttribute('fill', color);
  s.append(c);
  return s;
}

const ago = (ms) => {
  if (!ms) return 'never';
  const s = Math.round((Date.now() - ms) / 1000);
  if (s < 60) return 'just now';
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  if (s < 86400) return `${Math.round(s / 3600)} hr ago`;
  return new Date(ms).toLocaleDateString(undefined, { weekday: 'short', day: 'numeric', month: 'short' });
};
const size = (n) => (n < 1024 * 1024 ? `${Math.max(1, Math.round(n / 1024))} KB` : n < 1024 ** 3 ? `${(n / 1024 / 1024).toFixed(1)} MB` : `${(n / 1024 ** 3).toFixed(2)} GB`);
// The app keys phones send (the last part of each app's ID, org.plentysoftware.<key>), as people know the apps.
const APP_NAMES = {
  talk: 'Plenty Talk', phone: 'Plenty Phone', messages: 'Plenty Messages', contacts: 'Plenty Contacts', calendar: 'Plenty Calendar',
  notes: 'Plenty Notes', todo: 'Plenty To Do', connect: 'Plenty Connect', clock: 'Plenty Clock', recorder: 'Plenty Voice Recorder',
  wallet: 'Plenty Wallet', music: 'Plenty Music', recipes: 'Plenty Recipes', files: 'Plenty Files', maps: 'Plenty Maps',
  warranty: 'Plenty Warranty', gallery: 'Plenty Gallery', plants: 'Plenty Plants', weather: 'Plenty Weather', mail: 'Plenty Mail',
  calculator: 'Plenty Calculator', budget: 'Plenty Budget',
};
const appName = (k) => APP_NAMES[k] ?? k ?? 'An app';
const COLL_FILE = { weather: '.zip of places and settings', alarms: '.json file', contacts: '.vcf file', calls: 'Spreadsheet (.csv)', messages: '.json file', calendars: '.json file', events: '.ics file', notes: 'Markdown files (.zip)', todo: 'Spreadsheet (.csv)', places: '.json file', tracks: '.json file', settings: '.json file', recordings: '.zip of the audio', wallet: '.zip with photos and passes', recipes: '.zip with photos', mealplan: '.json file', warranties: '.zip with receipts and a spreadsheet', photoshares: '.json file', plants: '.zip with photos', planthomes: '.json file', budget: '.json file' };

// ------------------------------------------------------------------ accessibility and look (this browser only)
const PREF_KEY = 'plenty-connect-look';
const prefs = (() => {
  try {
    return JSON.parse(localStorage.getItem(PREF_KEY)) ?? {};
  } catch {
    return {};
  }
})();
function applyPrefs() {
  const r = document.documentElement;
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
async function api(method, path, body) {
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
const TABS = [
  ['overview', 'Overview'], ['users', 'People'], ['calls', 'Calls'], ['messages', 'Messages'], ['contacts', 'Contacts'],
  ['calendars', 'Calendars'], ['notes', 'Notes'], ['todo', 'To-do lists'], ['recipes', 'Recipes'], ['recordings', 'Recordings'], ['clock', 'Clock'], ['warranties', 'Warranties'], ['plants', 'Plants'], ['maps', 'Maps'],
  ['home-assistant', 'Home Assistant'], ['music', 'Music'], ['deleted', 'Recently deleted'], ['backups', 'Backups'], ['download', 'Download data'], ['settings', 'Settings'],
];
const tabNow = () => {
  const t = location.hash.replace(/^#\/?/, '').split('?')[0];
  if (t === 'phones') return 'users'; // the old Phones tab
  return TABS.some(([k]) => k === t) ? t : 'overview';
};

function shell(content) {
  const tab = tabNow();
  const h_ = state.overview;
  const label = TABS.find(([k]) => k === tab)[1];
  // On a phone the 20 sections fold into one "Sections" button that opens the list; on a wide screen they're all shown.
  const list = h('div', { class: 'tabs-list', id: 'tab-list' },
    TABS.map(([k, l]) => h('a', { class: 'tab', href: `#${k}`, 'aria-current': k === tab ? 'page' : null }, l)));
  const nav = h('nav', { class: 'tabs', 'aria-label': 'Sections', 'data-open': 'false' });
  const toggle = h('button', { class: 'tabs-toggle', type: 'button', 'aria-expanded': 'false', 'aria-controls': 'tab-list', onclick: () => {
    const open = nav.dataset.open !== 'true';
    nav.dataset.open = String(open);
    toggle.setAttribute('aria-expanded', String(open));
    if (open) list.querySelector('[aria-current]')?.focus();
  } }, icon(I.menu, { size: 20 }), h('span', { class: 'tabs-word' }, 'Sections'), h('span', { class: 'tabs-now' }, label), icon(I.chevron, { size: 18 }));
  nav.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && nav.dataset.open === 'true') {
      nav.dataset.open = 'false';
      toggle.setAttribute('aria-expanded', 'false');
      toggle.focus();
    }
  });
  nav.append(toggle, list);
  // the connection is only encrypted when the page itself is on https (at home it's often plain http)
  const lock = location.protocol === 'https:' ? 'Encrypted connection and storage' : 'Encrypted storage';
  const top = h('header', { class: 'top' },
    h('div', { class: 'top-in' },
      h('div', { class: 'brand' },
        h('span', { class: 'logo' }, logo()),
        h('span', { class: 'brand-text' }, h('strong', {}, 'Plenty Connect'), h('span', {}, `${h_?.house ?? ''} · version ${h_?.version ?? ''}`)),
        h('span', { class: 'lockline' }, icon(I.lock, { size: 15 }), lock),
        h('button', { class: 'btn btn-accent top-add', onclick: () => addPhone() }, icon(I.plus, { size: 18 }), 'Add a device')),
      nav));
  // the section's name as the page's heading (for screen readers; the tabs show it on screen)
  const main = h('main', { id: 'main', tabindex: '-1', class: 'fade' }, h('h1', { class: 'sr' }, label), content);
  $app.replaceChildren(top, main);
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
/** "Synced by Pixel 8 (Alice) and Tablet (Sam)": the devices that sync a kind of data (each data tab says). */
function usingLine(colls) {
  const using = state.overview?.using ?? {};
  const seen = new Set();
  const devs = [];
  for (const c of [].concat(colls)) for (const d of using[c] ?? []) {
    const k = `${d.name}\n${d.person}`;
    if (!seen.has(k)) {
      seen.add(k);
      devs.push(`${d.name} (${d.person})`);
    }
  }
  const words = devs.length ? `Synced by ${devs.length <= 6 ? devs.join(', ') : `${devs.slice(0, 6).join(', ')} and ${devs.length - 6} more`}` : 'No devices sync this yet.';
  return h('span', { class: 'using' }, icon(I.phone, { size: 14 }), words);
}
/** A card's line under its heading, with the devices that sync these kinds of data. */
const subWith = (sub, colls) => [sub ?? '', usingLine(colls)];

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
function welcome(title, intro, fields, button, submit, codes = {}) {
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
  $app.replaceChildren(h('main', { id: 'main', class: 'welcome fade' },
    h('div', { class: 'brand' }, h('span', { class: 'logo' }, logo(40)), h('h1', {}, title)),
    h('p', { class: 'muted' }, intro),
    h('section', { class: 'card' }, form)));
  form.querySelector('input')?.focus();
}

function setupPage() {
  welcome('Set up Plenty Connect', 'Free · No ads · No account. Everything stays on this server. Set up your household, then add phones with a QR code.',
    [field('Setup code', 'setupCode', { autocomplete: 'off', autocapitalize: 'characters', spellcheck: 'false', hint: 'From the server\'s log: in Dockge, open the container and look for "setup code". It keeps anyone else from claiming your server first.' }),
      field('Household name', 'houseName', { autocomplete: 'off', maxlength: 60, placeholder: 'Home', hint: 'Shown on every phone, like "The Plentys". Left empty, it\'s "Home".' }),
      field('Your name', 'yourName', { autocomplete: 'name', maxlength: 60 }),
      newPassField('Your passphrase', 'passphrase', 'At least 12 characters. A few random words works well. You sign in to this page with your name and this. You can make other people admins later, each with their own.')],
    'Set up', (f) => api('POST', '/api/v1/setup', { setupCode: f.setupCode.value, houseName: f.houseName.value.trim() || undefined, yourName: f.yourName.value, passphrase: f.passphrase.value }),
    { 'setup-code': 'setupCode', setupCode: 'setupCode', name: 'yourName' });
}
function loginPage() {
  welcome(`Sign in to ${state.about.house}`, 'For admins: your name and passphrase, or scan the code with the Plenty Connect app on your phone.',
    [field('Your name', 'name', { autocomplete: 'username', maxlength: 60 }),
      field('Passphrase', 'passphrase', { type: 'password', autocomplete: 'current-password', maxlength: 200 })],
    'Sign in', async (f) => {
      const r = await api('POST', '/api/v1/web/login', { name: f.name.value, passphrase: f.passphrase.value });
      if (r.twoStep) await twoStepWait(r.twoStep);
    });
  document.querySelector('main form')?.append(h('p', { class: 'muted forgot' }, h('a', { href: '#', onclick: (e) => {
    e.preventDefault();
    recoverPage();
  } }, 'Forgot your passphrase, or can\'t say yes on your phone?')));
  phoneSignIn();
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
    dlg.append(h('div', { class: 'dlg-box' }, h('div', { class: 'qr-wrap' },
      h('h2', { id: 'ts-title' }, 'Say yes on your phone'),
      h('p', {}, 'Open the Plenty Connect app on ', h('b', {}, t.phones.join(' or ')), ', and tap this number:'),
      h('p', { class: 'ts-number', 'aria-live': 'polite' }, t.number),
      h('p', { class: 'muted' }, 'It asks as soon as the app is open. ', left)),
    h('div', { class: 'dlg-foot' }, h('button', { class: 'btn', type: 'button', onclick: () => {
      api('POST', '/api/v1/web/login/cancel', { id: t.id, poll: t.poll }).catch(() => {});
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
    $app.replaceChildren(h('main', { id: 'main', class: 'welcome fade' },
      h('div', { class: 'brand' }, h('span', { class: 'logo' }, logo(40)), h('h1', {}, 'Forgot your passphrase?')),
      h('section', { class: 'card' }, how)));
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
    h('h2', {}, 'Or sign in with your phone'),
    h('p', { class: 'muted' }, 'Open Plenty Connect on an admin\'s phone, tap Sign in to the web page, and scan this.')));
  document.querySelector('main')?.append(box);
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
    h('div', { class: 'addr-row' }, h('span', { class: 'addr-k' }, 'Local (at home)'), h('span', { class: 'addr-v' }, a.home ?? 'Not set')),
    h('div', { class: 'addr-row' }, h('span', { class: 'addr-k' }, 'Public (away from home)'), h('span', { class: 'addr-v' }, a.away ?? 'Not set: syncs only at home')));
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
const dateOf = (t) => new Date(t).toLocaleDateString(undefined, { day: 'numeric', month: 'long', year: 'numeric' });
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
        h('p', {}, 'On the phone or tablet, open the Plenty Connect app (or any Plenty app: Settings › Plenty Connect) and scan this. It can connect the other Plenty apps on that device at the same time.'),
        addressLines(r.addresses),
        h('p', { class: 'muted' }, r.person ? `Joins as ${r.person.name}. Works once, for 15 minutes.` : 'Works once, for 15 minutes.'),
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
    const rows = st.requests.map((r) => h('div', { class: 'setting' },
      h('div', { class: 'grow' }, h('span', { class: 'name' }, `${r.title} · ${r.artist}`), h('span', { class: 'muted' }, `${r.kind} · ${r.who} · ${ago(Number(r.at))} · ${r.status}${r.message ? ` · ${r.message}` : ''}`),
        r.detail ? h('span', { class: 'muted' }, `Lidarr said: ${r.detail}`) : null),
      r.status === 'waiting' ? h('div', { class: 'actions' },
        h('button', { class: 'btn btn-small', onclick: () => rrun(() => api('POST', `/api/v1/web/music/requests/${r.id}/refuse`)) }, 'Refuse', h('span', { class: 'sr' }, ` ${r.title}`)),
        h('button', { class: 'btn btn-small btn-primary', onclick: () => rrun(() => api('POST', `/api/v1/web/music/requests/${r.id}/approve`)) }, 'Approve', h('span', { class: 'sr' }, ` ${r.title}`))) : null));
    cards.push(card('Requests', h('div', {}, rerr, rows.length ? rows : h('p', { class: 'empty' }, 'No requests yet.'))));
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
      field('Name', 'name', { value: x?.name ?? '', maxlength: 60, autocomplete: 'off', placeholder: 'Jellyfin', hint: 'What people see in Plenty Music.' }),
      field('Address at home', 'url', { kind: 'address', value: x?.url ?? '', placeholder: 'http://192.168.1.10:8096', hint: 'The address you open it with at home.' }),
      field('Address away from home', 'awayUrl', { kind: 'address', value: x?.awayUrl ?? '', placeholder: 'https://jellyfin.example.com', hint: 'Optional. An https:// address phones use when they\'re out.' }),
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

/** One device (a phone or tablet), with the Plenty apps on it. */
function deviceItem(d, { actions = false } = {}) {
  const apps = d.apps.map((a) => h('span', { class: 'chip', title: `Synced ${ago(a.synced)}` },
    h('span', { class: `dot ${fresh(a.synced) ? '' : 'warn'}`, 'aria-hidden': 'true' }), `${appName(a.app)}${a.version ? ' ' + a.version : ''}`,
    h('span', { class: 'muted' }, ` · ${ago(a.synced)}`)));
  const row = h('div', { class: 'item device' },
    h('span', { class: 'ico', 'aria-hidden': 'true' }, icon(I.phone, { size: 20 })),
    h('div', { class: 'grow' }, h('span', { class: 'name' }, d.name),
      h('span', { class: 'muted' }, `${plural(d.apps.length, 'app')} · ${fresh(d.synced) ? 'up to date' : 'waiting'} · last sync ${ago(d.synced)}`)),
    h('div', { class: 'chips' }, apps));
  if (actions) {
    row.append(h('div', { class: 'actions' },
      h('button', { class: 'btn btn-small', onclick: () => askDialog('Rename this device', 'New name', {
        value: d.name, hint: 'Every Plenty app on it shows this name.', save: async (name) => { await api('PATCH', `/api/v1/web/devices/${d.id}`, { name }); await refresh(); },
      }) }, 'Rename', h('span', { class: 'sr' }, ` ${d.name}`)),
      h('button', { class: 'btn btn-small btn-danger', onclick: async () => {
        if (!await confirmDialog(`Remove ${d.name}?`, 'Every Plenty app on it stops syncing. What it already shared stays on the server.', { ok: 'Remove', danger: true })) return;
        await act(() => api('DELETE', `/api/v1/web/devices/${d.id}`));
      } }, 'Remove', h('span', { class: 'sr' }, ` ${d.name}`))));
  }
  return row;
}

async function overviewTab() {
  const o = state.overview;
  const devices = o.users.flatMap((u) => u.devices.map((d) => ({ ...d, who: u.name })));
  const waiting = devices.filter((d) => !fresh(d.synced)).length;
  const last = devices.reduce((a, d) => (d.synced && (!a || d.synced > a.synced) ? d : a), null);
  const total = Object.values(o.counts).reduce((a, b) => a + b, 0);
  // storage: what's synced, plus the phones' backup files, files waiting to be picked up and the map files kept here
  const synced = o.storage.files + o.storage.records;
  const backupsSize = o.storage.phoneBackups ?? 0;
  const mapsSize = o.storage.maps ?? 0;
  const parcelsSize = o.storage.parcels ?? 0;
  const people = o.users.map((u) => h('div', { class: 'person' },
    h('div', { class: 'person-head' },
      h('span', { class: 'ico', 'aria-hidden': 'true' }, icon(I.user, { size: 20 })),
      h('span', { class: 'who' },
        h('span', { class: 'name' }, u.name, u.id === o.me?.id ? ' (you)' : '', u.admin ? h('span', { class: 'badge' }, 'ADMIN') : null),
        h('span', { class: 'muted' }, u.devices.length ? plural(u.devices.length, 'device') : 'No devices yet'))),
    u.devices.map((d) => deviceItem(d))));
  const admins = o.users.filter((u) => u.admin).length;
  return [
    !o.addresses.home && !o.addresses.away ? message('note', 'Add the server\'s address at home and away from home in Settings, so phones can find it.') : null,
    h('div', { class: 'grid stats' },
      stat('People', String(o.users.length), plural(admins, 'admin')),
      stat('Devices', String(devices.length), devices.length ? `${devices.length - waiting} up to date, ${waiting} waiting` : 'None yet: use Add a device'),
      stat('Last sync', ago(o.lastSync), last ? `From ${last.name} (${last.who})` : 'Nothing yet'),
      stat('Items', total.toLocaleString(), 'Contacts, calls, texts, notes and more'),
      stat('Storage', size(synced + backupsSize + mapsSize + parcelsSize), [`Synced ${size(synced)}`, backupsSize ? `phone backups ${size(backupsSize)}` : null, mapsSize ? `maps ${size(mapsSize)}` : null, parcelsSize ? `files and photos waiting ${size(parcelsSize)}` : null].filter(Boolean).join(' · '))),
    card('People and devices', devices.length || o.users.length ? h('div', {}, people) : h('p', { class: 'empty' }, 'No devices yet. Use Add a device and scan the code with a Plenty app.'), { right: h('a', { href: '#users' }, 'Manage') }),
  ];
}

async function usersTab() {
  const o = state.overview;
  const { users, removed } = await api('GET', '/api/v1/web/users');
  const blocks = users.map((p) => {
    const you = p.id === o.me?.id;
    const acts = h('div', { class: 'actions' },
      h('button', { class: 'btn btn-small', onclick: () => addPhone(p.id) }, icon(I.plus, { size: 16 }), 'Add a device', h('span', { class: 'sr' }, ` for ${p.name}`)),
      h('button', { class: 'btn btn-small', onclick: () => askDialog(`Rename ${p.name}`, 'Name', {
        value: p.name, hint: 'Shown on every phone in the household. Nobody else here can have the same name.', codes: ['name', 'name-taken'], save: async (name) => { await api('PATCH', `/api/v1/web/people/${p.id}`, { name }); await refresh(); },
      }) }, 'Rename', h('span', { class: 'sr' }, ` ${p.name}`)),
      moreMenu(p.name, [
        !you ? { label: p.admin ? 'Stop being admin' : 'Make admin', onclick: async () => {
          if (!p.admin && !await confirmDialog(`Make ${p.name} an admin?`, 'Admins can open this page and change everything on the server, from here or from their phone, and look after the household\'s calendars, notes, lists and contacts.', { ok: 'Make admin' })) return;
          if (p.admin && !await confirmDialog(`${p.name} stops being an admin?`, 'They can no longer open this page. Their devices keep syncing.', { ok: 'Stop being admin' })) return;
          await act(() => api('PATCH', `/api/v1/web/people/${p.id}`, { admin: !p.admin }));
        } } : null,
        p.admin && !you ? { label: 'Set passphrase', onclick: () => passphraseDialog(p) } : null,
        { label: 'Download their data', href: `#download?person=${encodeURIComponent(p.id)}`, icon: I.down },
        !you ? { label: 'Remove from the server', danger: true, onclick: () => removePerson(p) } : null,
      ]));
    // the joining date and a short id tell two people with similar names apart
    const facts = [p.admin ? 'Admin' : 'Member', p.admin && !p.hasPassphrase ? 'signs in with their phone' : null,
      p.homeAssistant == null ? null : p.homeAssistant ? 'Home Assistant: yes' : 'Home Assistant: no', `joined ${dateOf(p.added)}`, `ID ${p.id.slice(4)}`].filter(Boolean).join(' · ');
    return h('section', { class: 'card user-card' },
      h('div', { class: 'card-head' },
        h('div', { class: 'head-title' }, h('span', { class: 'ico', 'aria-hidden': 'true' }, icon(I.user, { size: 22 })),
          h('div', {}, h('h2', {}, p.name, you ? ' (you)' : ''), h('p', {}, facts))),
        acts),
      p.devices.length ? p.devices.map((d) => deviceItem(d, { actions: true })) : h('p', { class: 'empty' }, `No devices yet. Use Add a device and scan the code on ${p.name}'s phone or tablet.`),
      personExtras(p));
  });
  return [
    h('div', { class: 'bar' },
      h('p', { class: 'muted grow' }, 'Each person, with each of their phones and tablets once, and the Plenty apps on it. Everyone\'s devices share their things. Admins can open this page and look after the household\'s things.'),
      h('button', { class: 'btn', onclick: () => askDialog('Add a person', 'Their name', {
        ok: 'Add', hint: 'As the household knows them. You can add their devices next.', codes: ['name', 'name-taken'], save: async (name) => { await api('POST', '/api/v1/web/people', { name }); await refresh(); },
      }) }, icon(I.user, { size: 18 }), 'Add a person'),
      h('button', { class: 'btn btn-primary', onclick: () => addPhone() }, icon(I.plus, { size: 18 }), 'Add a device')),
    ...blocks,
    recycleBin(removed),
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
  if (m?.links?.length || m?.requests?.length) {
    const reqs = m.requests ?? [];
    rows.push(h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'Music'),
      m.links?.length ? h('span', { class: 'muted' }, m.links.map((l) => `${l.user} on ${l.server}`).join(' · ')) : null,
      reqs.length ? h('span', { class: 'muted' }, `${plural(reqs.length, 'request')}: ${reqs.slice(0, 3).map((r) => `${r.title} (${r.status})`).join(', ')}${reqs.length > 3 ? '…' : ''}`) : null)));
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
 * A share picker: only admins, everyone (view only or can edit), or picked people, each with their own
 * rights (Sarah can edit, Dad can only view). value() gives the share.
 */
function sharePicker(cur = 'household:view', id = uid('share')) {
  const people = state.overview?.people ?? [];
  const parts = shareParts(cur);
  const isPeople = parts.kind === 'people';
  const sel = h('select', { id, name: 'share', 'aria-describedby': `${id}-hint` }, SHARES.map(([v, t]) => h('option', { value: v, selected: (isPeople ? v === 'people' : v === cur.split(';')[0]) ? true : null }, t)));
  const rows = people.map((p) => {
    const r = parts.rights[p.id] ?? (parts.kind === 'household' ? (parts.view ? 'view' : 'edit') : 'none');
    const pid = uid('pick');
    const pick = h('select', { id: pid, 'data-person': p.id },
      [['none', 'Not shared'], ['view', 'View only'], ['edit', 'Can edit']].map(([v, t]) => h('option', { value: v, selected: v === r ? true : null }, t)));
    return h('div', { class: 'pick-row' }, h('label', { class: 'pick-name', for: pid }, p.name), pick);
  });
  const more = h('div', { class: 'pick', hidden: !isPeople, role: 'group', 'aria-label': 'What each person can do' }, rows);
  sel.addEventListener('change', () => { more.hidden = sel.value !== 'people'; });
  const wrap = h('div', { class: 'field wide' }, h('label', { for: id }, 'Who can see it'), sel,
    h('span', { class: 'hint', id: `${id}-hint` }, 'Can edit means adding, changing and deleting. View only means just seeing it. Only the owner can change who it\'s shared with, or delete it.'), more);
  wrap.value = () => {
    if (sel.value !== 'people') return sel.value;
    const picked = [...more.querySelectorAll('select[data-person]')].filter((x) => x.value !== 'none').map((x) => `${x.dataset.person}=${x.value}`);
    if (!picked.length) throw Object.assign(new Error('Pick at least one person, or another choice.'), { code: 'share' });
    return `people:${picked.join(',')}`;
  };
  return wrap;
}

// ------------------------------------------------------------------ the household's own things
// the server takes names and titles up to 60 characters, a contact's notes up to 5000
const KINDS = {
  calendars: { one: 'calendar', title: 'New household calendar', fields: (d) => [field('Name', 'name', { value: d.name ?? '', maxlength: 60, autocomplete: 'off', hint: 'Like "Family" or "Bins".' }), colourField(d.color ?? '#3A8F5C', 'Everyone sees this colour to start with, and can change it on their own phone.')] },
  todo: { one: 'list', title: 'New household to-do list', fields: (d) => [field('Name', 'name', { value: d.name ?? '', maxlength: 60, autocomplete: 'off', hint: 'Like "Groceries" or "Weekend jobs".' }), colourField(d.color ?? '#2FBF71', 'Shown next to the list in Plenty To Do.'), checkField('It\'s a shopping list', 'shopping', !!d.shopping, 'Shown with the other shopping lists on this page.')] },
  notes: { one: 'note', title: 'New household note', codes: { name: 'title' }, fields: (d) => [field('Title', 'title', { value: d.title ?? '', maxlength: 60, autocomplete: 'off', hint: 'Up to 60 characters. In Plenty Notes, it\'s in the Household folder.' }), textArea('Note', 'text', d.text ?? '', 500000)] },
  contacts: { one: 'contact', title: 'New family contact', fields: (d) => [field('Name', 'name', { value: d.name ?? '', maxlength: 60, autocomplete: 'off' }), field('Phone numbers', 'phones', { value: (d.phones ?? []).join(', '), type: 'tel', autocomplete: 'off', hint: 'Separate more than one with commas.' }), field('Email addresses', 'emails', { value: (d.emails ?? []).join(', '), autocomplete: 'off', autocapitalize: 'off', spellcheck: 'false', hint: 'Separate more than one with commas.' }), textArea('Notes', 'notes', d.notes ?? '', 5000)] },
};
function checkField(label, name, on, hint) {
  const id = uid(`f-${name}`);
  return h('div', { class: 'field wide' }, h('label', { class: 'check', for: id }, h('input', { id, name, type: 'checkbox', checked: on ? true : null, 'aria-describedby': hint ? `${id}-hint` : null }), ` ${label}`), hint ? h('span', { class: 'hint', id: `${id}-hint` }, hint) : null);
}
function colourField(v, hint) {
  const id = uid('f-color');
  return h('label', { class: 'field', for: id }, 'Colour', h('input', { id, name: 'color', type: 'color', value: v, 'aria-describedby': `${id}-hint` }), h('span', { class: 'hint', id: `${id}-hint` }, hint));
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
    h('p', { class: 'muted' }, 'It belongs to the household: every admin can change, rename, delete or re-share it, and it stays if an admin leaves.'),
    err);
  foot.append(cancelButton(dlg), h('button', { class: 'btn btn-primary', type: 'submit' }, id ? 'Save' : `Make the ${k.one}`));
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
      await api(id ? 'PATCH' : 'POST', `/api/v1/web/items/${coll}${id ? `/${id}` : ''}`, body2);
      dlg.close();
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
      if (res.templates) sub = `${sub} ${plural(res.templates, 'template')} (private to whoever made ${res.templates === 1 ? 'it' : 'them'}) ${res.templates === 1 ? 'isn\'t' : 'aren\'t'} listed.`;
    } catch (e) {
      parts.push(message('error', e.message));
      continue;
    }
    if (make && coll === make) items = items.filter((it) => !(coll === 'calendars' && it.kind === 'link'));
    if (keep) items = items.filter(keep);
    const withActs = make === coll && items.some((it) => it.household);
    const rows = items.map((it) => {
      const dot = it.color ? h('span', { class: 'dot', 'aria-hidden': 'true' }) : null;
      if (dot) dot.style.background = it.color;
      const mine = make === coll && it.household;
      const full = coll === 'notes' ? noteName(it.label || '') : it.label || '';
      const label = shorten(full) || '(no name)';
      return h('div', { class: `item cols${withActs ? ' with-acts' : ''}` },
        h('div', { class: 'grow' },
          h('span', { class: 'name', title: label !== full ? full : null }, dot, label, it.locked ? h('span', { class: 'badge' }, 'LOCKED') : null, it.household ? h('span', { class: 'badge' }, 'HOUSEHOLD') : null, it.feed ? h('span', { class: 'badge' }, 'LINK') : null),
          it.group && groupWord && !it.household ? h('span', { class: 'muted' }, `${groupWord}: ${it.group}`) : null,
          it.sub ? h('span', { class: 'muted' }, it.sub) : null,
          it.nutrition && Object.keys(it.nutrition).length ? h('span', { class: 'muted' }, `Per serve: ${Object.entries(it.nutrition).map(([k, v]) => `${k} ${v}`).join(' · ')}`) : null,
          it.files?.length ? noteFiles(it) : null),
        h('div', { class: 'grow' }, h('span', {}, it.share), h('span', { class: 'muted' }, `${it.owner}${phoneWords(it)} · changed ${ago(it.updated)}`)),
        withActs ? h('div', { class: 'actions' }, mine ? [
          // a locked note is changed only in Plenty Notes (saving over it here would lose it)
          it.locked ? h('span', { class: 'muted' }, 'Change it in Plenty Notes') : h('button', { class: 'btn btn-small', onclick: () => itemDialog(coll, it.id) }, icon(I.edit, { size: 16 }), 'Change', h('span', { class: 'sr' }, ` ${label}`)),
          coll === 'calendars' ? h('button', { class: 'btn btn-small', onclick: () => feedDialog(it) }, icon(I.link, { size: 16 }), 'Share link', h('span', { class: 'sr' }, ` for ${label}`)) : null,
          h('button', { class: 'btn btn-small btn-danger', onclick: async () => {
            const what = coll === 'calendars' ? ' and its events' : coll === 'todo' ? ' and its to-dos' : '';
            if (!await confirmDialog(`Delete ${label}${what}?`, 'It goes from every phone. You can put it back from Recently deleted for 30 days.', { ok: 'Delete', danger: true })) return;
            await act(() => api('DELETE', `/api/v1/web/items/${coll}/${it.id}`));
          } }, 'Delete', h('span', { class: 'sr' }, ` ${label}`))] : null) : null);
    });
    const right = make === coll ? h('button', { class: 'btn btn-primary btn-small', onclick: () => itemDialog(coll) }, icon(I.plus, { size: 16 }), `New ${KINDS[coll].one}`) : null;
    parts.push(card(heading, rows.length ? rows : h('p', { class: 'empty' }, emptyText), { sub: subWith(sub, coll), right }));
  }
  return parts;
}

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
  const passProblem = () => (protect.checked && pass.value.length < 8 ? 'Choose a password of at least 8 characters, or untick Protect with a password.' : null);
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
  const buttons = [['all', 'Everything'], ...Object.entries(o.collections).filter(([coll]) => coll !== 'mailsettings'), ['music', 'Music: song finds, requests and what\'s playing']].map(([coll, name]) => h('button', { class: `dl${coll === 'all' ? ' dl-all' : ''}`, type: 'submit', name: 'coll', value: coll },
    h('span', { class: 'dl-text' }, h('span', { class: 'dl-name' }, name), h('span', { class: 'sr' }, ', '), h('span', { class: 'muted' }, coll === 'all' ? 'Every kind below in one .zip' : COLL_FILE[coll] ?? '.json file')),
    icon(I.down, { size: 20 })));
  form.append(
    h('label', { class: 'field wide', for: 'dl-who' }, 'Whose data', who),
    h('label', { class: 'check', for: 'dl-protect' }, protect, ' Protect with a password (recommended)'),
    passField,
    out,
    h('div', { class: 'downloads', role: 'group', 'aria-label': 'Download' }, buttons),
    h('p', { class: 'muted' }, 'Files go straight to this computer. Locked notes stay locked (Plenty Notes opens them with their password). Mail settings backups aren\'t here: only Plenty Mail can open them.'));
  return [card('Download your data', form)];
}

function settingsTab() {
  const o = state.overview;
  // Server address: local (at home) and public (away from home), the same words as the join code
  const err = h('div');
  const home = field('Local (at home)', 'home', { kind: 'address', value: o.addresses.home ?? '', placeholder: '192.168.1.20:8787', hint: 'Like 192.168.1.20:8787, a .local name or a Tailscale address. http:// is fine at home.' });
  const away = field('Public (away from home)', 'away', { kind: 'address', value: o.addresses.away ?? '', placeholder: 'https://connect.example.com', hint: 'An https:// address, like a domain behind Cloudflare Tunnel. Leave empty if phones only sync at home.' });
  const addrForm = h('form', { class: 'card-body', novalidate: true }, h('div', { class: 'form' }, home, away), err, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Save addresses')));
  addrForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    err.replaceChildren();
    clearErrors(addrForm);
    try {
      await api('PUT', '/api/v1/web/addresses', { home: addrForm.home.value, away: addrForm.away.value });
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
  const access = h('div', {},
    h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'Text size'), h('span', { class: 'muted' }, 'Bigger text on this page')),
      seg('Text size', [[1, 'Normal'], [1.15, 'Large'], [1.3, 'Larger'], [1.5, 'Largest']], prefs.scale ?? 1, (v) => { prefs.scale = v; })),
    h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, 'Dark mode'), h('span', { class: 'muted' }, 'True black, easy on the eyes at night')),
      seg('Dark mode', [['system', 'System'], ['light', 'Light'], ['dark', 'Dark']], prefs.theme ?? 'system', (v) => { prefs.theme = v; })),
    toggle('Bold text', 'Heavier text that\'s easier to read', 'bold'),
    toggle('High contrast', 'Darker text and stronger borders', 'contrast'),
    toggle('Animations', 'Turn off to stop things moving', 'motion', true));

  // updating the server, from here (the updater container does the work)
  const upd = h('div', { class: 'card-body' }, h('p', { class: 'muted' }, 'Checking for a newer version…'));
  api('GET', '/api/v1/web/update').then((u) => {
    const line = u.available ? `Version ${u.latest} is out. This server is on ${u.version}.` : u.latest ? `Up to date (${u.version}).` : `This server is on ${u.version}. Couldn't check for a newer one just now.`;
    const out = h('div');
    const btn = h('button', { class: 'btn btn-primary', disabled: !u.canUpdate ? true : null, onclick: async () => {
      if (!await confirmDialog('Update Plenty Connect now?', 'It restarts, and phones sync again in a minute or two. Your data stays as it is.', { ok: 'Update now' })) return;
      btn.disabled = true;
      try {
        await api('POST', '/api/v1/web/update', {});
        out.replaceChildren(h('p', {}, 'Updating… this page comes back by itself.'));
        const from = u.version;
        const wait = async (tries = 0) => {
          if (tries > 90) { out.replaceChildren(h('p', { class: 'error' }, 'It\'s taking a while. Check the updater\'s log in Dockge.')); return; }
          try {
            const r = await fetch('/api/v1/health', { cache: 'no-store' });
            const j = await r.json();
            if (j.version && j.version !== from) { location.reload(); return; }
          } catch { /* restarting */ }
          setTimeout(() => wait(tries + 1), 4000);
        };
        setTimeout(() => wait(), 8000);
      } catch (e) {
        btn.disabled = false;
        out.replaceChildren(h('p', { class: 'error' }, e.message));
      }
    } }, u.available ? `Update to ${u.latest}` : 'Update now');
    upd.replaceChildren(h('p', {}, line), u.canUpdate ? null : h('p', { class: 'muted' }, u.how), h('div', { class: 'actions' }, btn), out,
      h('p', { class: 'muted' }, `Plenty Connect ${o.version} · Made by Plenty Software · Free and open source (GPL-3.0) · `,
        h('a', { href: 'https://github.com/plentysoftware/plenty-connect', rel: 'noopener', target: '_blank' }, 'Source code'), ' · ',
        h('a', { href: 'https://github.com/plentysoftware/plenty-connect/releases', rel: 'noopener', target: '_blank' }, 'What\'s new')));
  }).catch((e) => upd.replaceChildren(h('p', { class: 'error' }, e.message)));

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

  // the same order as every Plenty app's settings: connecting first, then the look, privacy and security, then About
  return [
    card('Server address', addrForm, { sub: 'Phones try the local address first, then the public one. Same as Restock.' }),
    card('Accessibility', access, { sub: 'These are saved in this browser only.' }),
    card('Privacy and security', security, { sub: 'How admins sign in to this page.' }),
    card('Sending files', parcelLimits(), { sub: 'Plenty Files can send a file, and Plenty Gallery photos and videos, to someone in the household through this server, sealed so only their phone can open it. It waits here up to 7 days, and counts toward the sender\'s space. Phones can read these limits, so they say no before they start a big send.' }),
    card('About and updates', upd, { sub: 'Updating pulls the newest Plenty Connect and restarts it. Your data stays as it is.' }),
    card('Where this page is signed in', sessionsList(o), { sub: 'Every browser signed in to this page, newest first. Sign out any you don\'t know or don\'t use any more.' }),
  ];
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
/** Everyone's warranties (what they share with the household or keep to themselves, as admins see them), and when
 * reminders come for everyone until each person picks their own. */
async function warrantiesTab() {
  let items = [];
  let d = null;
  try {
    items = (await api('GET', '/api/v1/web/list/warranties')).items.filter((it) => (it.kind ?? 'warranty') === 'warranty');
    d = (await api('GET', '/api/v1/web/warranty-defaults')).defaults;
  } catch (e) {
    return [message('error', e.message)];
  }
  const day = (n) => new Date(Date.now() + n * 864e5).toISOString().slice(0, 10);
  const today = day(0);
  const soon = day(d.soonDays);
  const stateOf = (it) => (it.archived ? 'Archived' : it.ends === 'lifetime' ? 'For life' : !it.ends ? 'No end date' : it.ends < today ? 'Ended' : it.ends <= soon ? 'Ending soon' : 'Covered');
  // badge colours by state: amber when it's ending soon, grey once it's over, green while it covers
  const BADGE = { 'Ending soon': 'warn', Ended: 'off', Archived: 'off', 'No end date': 'off' };
  const order = { 'Ending soon': 0, Covered: 1, 'For life': 2, 'No end date': 3, Ended: 4, Archived: 5 };
  const show = (iso) => new Date(`${iso}T00:00:00`).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' });
  items.sort((a, b) => order[stateOf(a)] - order[stateOf(b)] || String(a.ends || '9').localeCompare(String(b.ends || '9')) || a.label.localeCompare(b.label));
  const rows = items.map((it) => {
    const st = stateOf(it);
    const line = [it.vendor, it.ends && it.ends !== 'lifetime' ? `${it.ends < today ? 'ended' : 'ends'} ${show(it.ends)}` : null,
      it.files ? `${it.files} file${it.files === 1 ? '' : 's'}` : null, it.openClaims ? `${it.openClaims} open claim${it.openClaims === 1 ? '' : 's'}` : null].filter(Boolean).join(' · ');
    return h('div', { class: 'item' },
      h('div', { class: 'grow' },
        h('span', { class: 'name' }, it.label || '(no name)', h('span', { class: `badge ${BADGE[st] ?? ''}` }, st.toUpperCase())),
        line ? h('span', { class: 'muted' }, line) : null),
      h('div', { class: 'grow' }, h('span', {}, it.share), h('span', { class: 'muted' }, `${it.owner}${phoneWords(it)} · changed ${ago(it.updated)}`)));
  });
  const n = (k) => items.filter((it) => stateOf(it) === k).length;
  const list = card('Warranties', rows.length ? rows : h('p', { class: 'empty' }, 'No warranties yet. They show up once Plenty Warranty syncs.'), {
    sub: subWith(rows.length ? `${n('Covered') + n('For life')} covered, ${n('Ending soon')} ending soon, ${n('Ended')} ended. Receipts, photos and claims are kept with each one; Download data has them all.` : 'From Plenty Warranty, with their receipts, photos and claims.', 'warranties'),
  });

  // when reminders come, for everyone (each person can still pick their own in the app)
  const err = h('div');
  const days = [90, 60, 30, 14, 7, 3, 1, 0];
  const checks = days.map((v) => h('label', { class: 'check' }, h('input', { type: 'checkbox', name: `d${v}`, checked: d.remind.includes(v) ? true : null }), ` ${v === 0 ? 'On the day it ends' : `${plural(v, 'day')} before`}`));
  const select = (label, name, opts, val) => {
    const id = `wd-${name}`;
    return h('div', { class: 'setting flat' }, h('label', { class: 'grow name', for: id }, label),
      h('select', { id, name, class: 'fit' }, opts.map(([v, t]) => h('option', { value: v, selected: String(v) === String(val) ? true : null }, t))));
  };
  const hours = Array.from({ length: 16 }, (_, i) => i + 6).map((x) => [x, new Date(2000, 0, 1, x).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' })]);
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
  return [list, defaults];
}

/** Plants and plant homes from Plenty Plants, and what the server does for it: identifying plants with one Pl@ntNet
 * key for everyone, and the household's own AI. Soil sensors come from Home Assistant (the Home Assistant tab). */
async function plantsTab() {
  const parts = await listTab('Plants', [['plants', 'Plants', 'Plants people keep in Plenty Plants, with their care journals and photos.'], ['planthomes', 'Homes and spots', 'The homes people keep plants in, and the spots in each (a room, a window, the back patio).']], { emptyText: 'Nothing yet. It shows up once Plenty Plants syncs.' });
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
    return [card('Home Assistant', f, { sub: 'The server talks to Home Assistant for the whole household, so phones don\'t each need a token, and lists keep syncing when you\'re away from home.' })];
  }
  const lists = st.lists.map((l) => h('div', { class: 'setting' },
    h('div', { class: 'grow' }, h('span', { class: 'name', id: `ha-${l.entity}` }, l.name), h('span', { class: 'muted' }, l.entity)),
    switchBtn(`ha-${l.entity}`, l.on, safely(async () => {
      await api('PATCH', '/api/v1/web/ha', { lists: { [l.entity]: !l.on } });
      route();
    }))));
  const out = h('div');
  return [
    card('Home Assistant', h('div', { class: 'card-body' },
      st.error ? message('error', st.error) : message('good', `Connected to ${st.url} · last synced ${ago(st.lastOk)}`),
      out,
      h('div', { class: 'actions' },
        h('button', { class: 'btn btn-primary', onclick: async () => {
          out.replaceChildren(message('note', 'Syncing…'));
          try {
            const r = await api('POST', '/api/v1/web/ha/sync');
            out.replaceChildren(r.result?.error ? message('error', r.result.error) : message('good', `Done: ${r.result?.sent ?? 0} sent to Home Assistant, ${r.result?.read ?? 0} read back.`));
          } catch (e) {
            out.replaceChildren(message('error', e.message));
          }
        } }, 'Sync now'),
        h('button', { class: 'btn btn-danger', onclick: async () => {
          if (!await confirmDialog('Disconnect Home Assistant?', 'To-dos already on phones stay there.', { ok: 'Disconnect', danger: true })) return;
          try { await api('DELETE', '/api/v1/web/ha'); route(); } catch (e) { out.replaceChildren(message('error', e.message)); }
        } }, 'Disconnect'))), { sub: 'Syncs every minute. Due dates sync; reminders and repeats stay on each phone.' }),
    haAccessCard(st),
    await haAppsCard(),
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

// ------------------------------------------------------------------ backups
/** Recently deleted (0.11.1): everything deleted in the last 30 days, with Put back. */
async function deletedTab() {
  const d = await api('GET', '/api/v1/web/deleted');
  const day = (ms) => new Date(ms).toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long' });
  const groups = new Map();
  for (const it of d.items) {
    const k = day(it.deleted);
    if (!groups.has(k)) groups.set(k, []);
    groups.get(k).push(it);
  }
  // "Pixel 8 Pro (talk)" from the server: the app by its name
  const byWho = (by) => String(by).replace(/\(([a-z]+)\)$/, (m, k) => `(${APP_NAMES[k] ?? k})`);
  const sub = `Anything deleted from a phone or this page is kept here for ${d.days} days, then it goes for good. Put back brings it back on every phone it was on (with its calendar, list or folder, if that was deleted too).`;
  if (!d.items.length) return [card('Recently deleted', h('p', { class: 'empty' }, `Nothing deleted in the last ${d.days} days.`), { sub })];
  return [card('Recently deleted', h('div', {}, [...groups].map(([k, items]) => h('div', { class: 'day-group' },
    h('h3', { class: 'day-head' }, k),
    items.map((it) => h('div', { class: 'item cols with-acts' },
      h('div', { class: 'grow' }, h('span', { class: 'name' }, shorten(it.name), it.oldInstall ? h('span', { class: 'badge warn' }, 'OLD INSTALL') : null), h('span', { class: 'muted' }, it.oldInstall ? `${it.kind} · an old install's copy, so it may be on your phone already` : it.kind)),
      h('div', { class: 'grow' }, h('span', {}, it.owner), h('span', { class: 'muted' }, `deleted ${ago(it.deleted)}${it.by ? ` by ${byWho(it.by)}` : ''}`)),
      h('div', { class: 'actions' }, h('button', { class: 'btn btn-small btn-primary', onclick: async () => {
        await act(() => api('POST', '/api/v1/web/deleted/restore', { c: it.c, id: it.id }));
      } }, 'Put back', h('span', { class: 'sr' }, ` ${it.name}`)))))))), { sub })];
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
    if (ms) return new Date(ms).toLocaleString(undefined, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric', hour: 'numeric', minute: '2-digit' });
    return new Date(`${x.date}T12:00:00Z`).toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' });
  };
  return [
    card('Server backups', h('div', {},
      h('div', { class: 'card-body' },
        message('note', 'Backups don\'t include data/keys.json, the key that unlocks them. Keep a copy of keys.json somewhere safe, away from the server.'),
        h('label', { class: 'field', for: 'keep' }, 'Keep server backups for', keep),
        out,
        h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', onclick: async () => {
          out.replaceChildren(message('note', 'Backing up…'));
          try {
            await api('POST', '/api/v1/web/backups');
            route();
          } catch (e) {
            out.replaceChildren(message('error', e.message));
          }
        } }, 'Back up now'))),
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
      { sub: `A copy of everything every night after 3 am. Last backup: ${ago(b.last)}. Put back puts the server back to that night (the server restarts itself to do it; with Docker it comes straight back).` }),
    card('Phone backups', b.phones.length ? b.phones.map((x) => h('div', { class: 'item' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, x.phone), h('span', { class: 'muted' }, `${appName(x.app)} · ${size(x.size)}`)), h('span', { class: 'muted' }, ago(x.made)))) : h('p', { class: 'empty' }, 'No phone backups yet.'),
      { sub: 'Backup files phones keep here (the last 10 for each app on each phone).' }),
  ];
}

// ------------------------------------------------------------------ maps
async function mapsTab() {
  const parts = await listTab('Maps', [['places', 'Saved places', 'Places people have saved in Plenty Maps, and the lists they\'re in.'], ['tracks', 'Tracks', 'Walks, drives and rides people have recorded in Plenty Maps.']], { emptyText: 'Nothing yet. This fills in once Plenty Maps syncs.', groupWord: 'List' });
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

/** A household calendar's view-only link for people outside the house: make one (with an end date if wanted), copy it, renew it, turn it off. */
async function feedDialog(cal) {
  const { dlg, body, foot } = modal(`Share link for ${cal.label}`);
  const out = h('div', { class: 'feed' });
  const err = h('div');
  body.append(h('p', { class: 'muted' }, 'Anyone with the link can see this calendar (only see) in any calendar app, without joining the server. Good for grandparents or a babysitter. Turn it off or make a new one any time.'), out, err);
  foot.append(h('button', { class: 'btn btn-primary', type: 'button', onclick: () => dlg.close() }, 'Done'));
  dlg.addEventListener('close', () => refresh().catch(() => {}));
  const until = h('select', { id: uid('feed-until'), class: 'fit' }, [['', 'Never'], ['1', '1 day'], ['7', '1 week'], ['30', '1 month'], ['90', '3 months'], ['365', '1 year']].map(([v, t]) => h('option', { value: v }, t)));
  const show = async () => {
    err.replaceChildren();
    const f = await api('GET', `/api/v1/web/feeds/calendars/${cal.id}`);
    const make = (renew) => async () => {
      try {
        await api('POST', `/api/v1/web/feeds/calendars/${cal.id}`, { renew, expiresDays: until.value ? Number(until.value) : null });
        await show();
      } catch (e) {
        err.replaceChildren(message('error', e.message));
      }
    };
    const choice = h('label', { class: 'field fit', for: until.id }, 'Stops working after', until);
    if (!f.token) {
      out.replaceChildren(choice, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'button', onclick: make(false) }, icon(I.link, { size: 18 }), 'Make a link')));
      return;
    }
    const copy = h('button', { class: 'btn btn-small', type: 'button', onclick: async () => {
      try {
        await navigator.clipboard.writeText(f.url);
        copy.textContent = 'Copied';
      } catch {
        copy.textContent = 'Couldn\'t copy';
      }
    } }, 'Copy link');
    out.replaceChildren(
      h('p', { class: 'link-text' }, f.url ?? 'Add the server\'s public address in Settings first, so the link works from anywhere.'),
      h('p', { class: 'muted' }, [`Made ${ago(f.made)}`, f.used ? `last used ${ago(f.used)}` : 'not used yet', f.expires ? `stops working on ${dateOf(f.expires)}` : 'works until turned off', f.outside ? null : 'only works at home until the server has a public address'].filter(Boolean).join(' · ')),
      h('div', { class: 'actions' }, copy,
        h('button', { class: 'btn btn-small', type: 'button', onclick: make(true) }, 'New link', h('span', { class: 'sr' }, ' (the old one stops working)')),
        h('button', { class: 'btn btn-small btn-danger', type: 'button', onclick: async () => {
          try {
            await api('DELETE', `/api/v1/web/feeds/calendars/${cal.id}`);
            await show();
          } catch (e) {
            err.replaceChildren(message('error', e.message));
          }
        } }, 'Turn off')),
      choice, h('p', { class: 'muted' }, 'Pick when it stops, then New link, to give it an end date.'));
  };
  try {
    await show();
  } catch (e) {
    err.replaceChildren(message('error', e.message));
  }
  dlg.showModal();
}

// ------------------------------------------------------------------ recordings (Plenty Voice Recorder)
const clockTime = (sec) => {
  const n = Math.round(Number(sec) || 0);
  return n >= 3600 ? `${Math.floor(n / 3600)}:${String(Math.floor(n / 60) % 60).padStart(2, '0')}:${String(n % 60).padStart(2, '0')}` : `${Math.floor(n / 60)}:${String(n % 60).padStart(2, '0')}`;
};
/** Recordings with their transcripts (as text or subtitles), and a search through what was said. Never where they were made. */
async function recordingsTab() {
  let items = [];
  try {
    items = (await api('GET', '/api/v1/web/list/recordings')).items;
  } catch (e) {
    return [message('error', e.message)];
  }
  const found = h('div');
  const qid = uid('rec-q');
  const q = h('input', { id: qid, name: 'q', type: 'text', autocomplete: 'off', maxlength: 100, placeholder: 'Words people said', 'aria-describedby': `${qid}-hint` });
  const form = h('form', { class: 'card-body', novalidate: true, role: 'search' },
    h('div', { class: 'form' }, h('label', { class: 'field', for: qid }, 'Search recordings', q, h('span', { class: 'hint', id: `${qid}-hint` }, 'Finds words in names, notes and transcripts.'))),
    h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, icon(I.search, { size: 18 }), 'Search')), found);
  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    clearErrors(form);
    found.replaceChildren();
    if (q.value.trim().length < 2) return fieldError(q, 'Type at least 2 letters.');
    try {
      const r = await api('GET', `/api/v1/web/recordings/search?q=${encodeURIComponent(q.value.trim())}`);
      found.replaceChildren(r.items.length ? h('div', { class: 'results', 'aria-live': 'polite' }, h('p', { class: 'muted' }, `Found in ${plural(r.items.length, 'recording')}:`), r.items.map((it) => h('div', { class: 'result' },
        h('span', { class: 'name' }, it.label || '(no name)', h('span', { class: 'muted' }, ` · ${it.owner}`)),
        it.matches.map((m) => h('span', { class: 'muted' }, h('b', {}, clockTime(m.at / 1000)), ` ${m.text}`))))) : message('note', 'Nothing found.'));
    } catch (ex) {
      showError(form, found, ex);
    }
  });
  const rows = items.map((it) => h('div', { class: 'item cols with-acts' },
    h('div', { class: 'grow' },
      h('span', { class: 'name' }, it.label || '(no name)', it.hasTranscript ? h('span', { class: 'badge' }, 'TRANSCRIPT') : null),
      it.sub ? h('span', { class: 'muted' }, it.sub) : null,
      h('span', { class: 'muted' }, [it.format ? it.format.toUpperCase() : null, it.seconds ? clockTime(it.seconds) : null, it.markers ? plural(it.markers, 'marker') : null].filter(Boolean).join(' · ') || 'Recording')),
    h('div', { class: 'grow' }, h('span', {}, it.share), h('span', { class: 'muted' }, `${it.owner}${phoneWords(it)} · changed ${ago(it.updated)}`)),
    h('div', { class: 'actions' }, it.hasTranscript ? [
      h('a', { class: 'btn btn-small', href: `/api/v1/web/recordings/${encodeURIComponent(it.id)}/transcript?as=txt`, download: '' }, icon(I.down, { size: 16 }), '.txt', h('span', { class: 'sr' }, ` transcript of ${it.label}`)),
      h('a', { class: 'btn btn-small', href: `/api/v1/web/recordings/${encodeURIComponent(it.id)}/transcript?as=srt`, download: '' }, icon(I.down, { size: 16 }), '.srt', h('span', { class: 'sr' }, ` subtitles of ${it.label}`))] : h('span', { class: 'muted' }, 'No transcript'))));
  return [
    card('Recordings', rows.length ? rows : h('p', { class: 'empty' }, 'No recordings yet. They show up once Plenty Voice Recorder syncs.'), { sub: subWith('Recordings people sync from Plenty Voice Recorder, with their transcripts. Download a transcript as text, or as subtitles (.srt). Where a recording was made is never shown here. Download data has the recordings themselves.', 'recordings') }),
    card('Search what was said', form),
  ];
}

// ------------------------------------------------------------------ Clock
function clockTab() {
  return listTab('Clock', [['alarms', 'Alarms, timers and world clocks', 'From Plenty Clock: alarms, saved timers, world clocks, alarm groups and saved stopwatch times. Clock\'s own settings aren\'t shown.']], { emptyText: 'Nothing yet. It shows up once Plenty Clock syncs.' });
}

// ------------------------------------------------------------------ calendars (with links the server subscribes to)
async function calendarsTab() {
  const parts = await listTab('Calendars', [['calendars', 'Calendars on this server', 'The household\'s calendars (every admin can change them) and the ones people share. Each person can pick their own colour for any calendar on their phone.']], { make: 'calendars', emptyText: 'No calendars yet. Use New calendar, or they show up once Plenty Calendar syncs.', groupWord: 'Group' });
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

// ------------------------------------------------------------------ to-do lists
/** The household's lists (made here), and every other list people sync, with how many to-dos are on each. */
async function todoTab() {
  const [made] = await listTab('To-do lists', [['todo', 'Household lists', 'Lists the household owns: they show in Plenty To Do for everyone they\'re shared with, and every admin can change them.']], { make: 'todo', keep: (it) => it.kind === 'list', emptyText: 'No household lists yet. Use New list.' });
  const { items } = await api('GET', '/api/v1/web/list/todo');
  const lists = new Map();
  for (const it of items) {
    if (it.kind === 'list') continue;
    const name = it.group || 'To do';
    const k = `${name}\n${it.share}`;
    if (!lists.has(k)) lists.set(k, { name, share: it.share, owner: it.owner, n: 0, updated: 0 });
    const l = lists.get(k);
    l.n++;
    l.updated = Math.max(l.updated, it.updated ?? 0);
  }
  const rows = [...lists.values()].sort((a, b) => a.name.localeCompare(b.name)).map((l) => h('div', { class: 'item cols' },
    h('div', { class: 'grow' }, h('span', { class: 'name' }, l.name), h('span', { class: 'muted' }, plural(l.n, 'to-do'))),
    h('div', { class: 'grow' }, h('span', {}, l.share), h('span', { class: 'muted' }, `${l.owner} · changed ${ago(l.updated)}`))));
  return [made, shoppingCard(items), card('All lists', rows.length ? rows : h('p', { class: 'empty' }, 'No to-dos yet. They show up once Plenty To Do syncs.'), { sub: subWith('Every list with to-dos on the server, and who they\'re shared with. Lists from Home Assistant are set on the Home Assistant tab.', 'todo') })];
}
/** Shopping lists on their own: each list with what's on it, ticked off or still to get. */
function shoppingCard(items) {
  const lists = items.filter((it) => it.kind === 'list' && it.shopping);
  const ids = new Set(lists.map((l) => l.id));
  const names = new Set(lists.map((l) => l.label));
  const byList = new Map(lists.map((l) => [l.label, { name: l.label, share: l.share, things: [] }]));
  for (const it of items) {
    if (it.kind === 'list') continue;
    if (!(it.shopping || (it.listId && ids.has(it.listId)) || names.has(it.group))) continue;
    const name = it.group || 'Shopping';
    if (!byList.has(name)) byList.set(name, { name, share: it.share, things: [] });
    byList.get(name).things.push(it);
  }
  const blocks = [...byList.values()].sort((a, b) => a.name.localeCompare(b.name)).map((l) => {
    const left = l.things.filter((t) => !t.done).length;
    return h('div', { class: 'shop' },
      h('div', { class: 'shop-head' }, h('span', { class: 'name' }, l.name), h('span', { class: 'muted' }, `${left} to get · ${l.things.length - left} ticked off · ${l.share}`)),
      l.things.length ? h('ul', { class: 'shop-list' }, l.things.sort((a, b) => Number(a.done) - Number(b.done) || a.label.localeCompare(b.label)).map((t) => h('li', { class: t.done ? 'done' : null },
        h('span', { class: 'tick', 'aria-hidden': 'true' }, t.done ? '✓' : ''), h('span', {}, t.label || '(no name)'), t.done ? h('span', { class: 'sr' }, ' (ticked off)') : null))) : h('p', { class: 'muted' }, 'Nothing on it.'));
  });
  return card('Shopping lists', blocks.length ? h('div', { class: 'card-body' }, blocks) : h('p', { class: 'empty' }, 'No shopping lists yet. Make one with New list (tick "It\'s a shopping list"), or they show up once Plenty To Do or Plenty Recipes syncs one.'),
    { sub: 'Shopping lists from Plenty To Do and Plenty Recipes, and the household\'s, with what\'s still to get.' });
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
async function route() {
  const tab = tabNow();
  let content;
  switch (tab) {
    case 'users': content = await usersTab(); break;
    case 'calls': content = await listTab('Calls', [['calls', 'Call history', 'Calls people sync from Plenty Talk or Plenty Phone. Only who has them and who they\'re shared with show here.']], { emptyText: 'No calls yet. They show up once Plenty Talk or Plenty Phone syncs calls.', groupWord: 'Number' }); break;
    case 'messages': content = await listTab('Messages', [['messages', 'Text messages', 'Texts people sync from Plenty Talk or Plenty Messages.']], { emptyText: 'No messages yet. They show up once Plenty Talk or Plenty Messages syncs texts.', groupWord: 'Conversation' }); break;
    case 'contacts': content = await listTab('Contacts', [['contacts', 'Contacts', 'Family contacts belong to the household and show in Plenty Talk and Plenty Contacts on everyone\'s phone they\'re shared with. People\'s own contacts show too, if they sync them.']], { make: 'contacts', emptyText: 'No contacts yet. Use New contact to add one for the whole family.', groupWord: 'Group' }); break;
    case 'calendars': content = await calendarsTab(); break;
    case 'notes': content = await listTab('Notes', [['notes', 'Notes on this server', 'Household notes are in a Household folder in Plenty Notes. Locked notes stay locked here: only Plenty Notes opens them. A note\'s photos and files download from here.']], { make: 'notes', emptyText: 'No notes yet. Use New note, or they show up once Plenty Notes syncs.', groupWord: 'Folder' }); break;
    case 'todo': content = await todoTab(); break;
    case 'recordings': content = await recordingsTab(); break;
    case 'clock': content = await clockTab(); break;
    case 'recipes': content = await listTab('Recipes', [['recipes', 'Recipes on this server', 'Recipes from Plenty Recipes, with nutrition per serve when the app has worked it out. Photos are kept with each recipe.'], ['mealplan', 'Meal plan', 'The meals on everyone\'s plan in Plenty Recipes.']], { emptyText: 'Nothing yet. It shows up once Plenty Recipes syncs.' }); break;
    case 'warranties': content = await warrantiesTab(); break;
    case 'plants': content = await plantsTab(); break;
    case 'maps': content = await mapsTab(); break;
    case 'home-assistant': content = await haTab(); break;
    case 'music': content = await musicTab(); break;
    case 'deleted': content = await deletedTab(); break;
    case 'backups': content = await backupsTab(); break;
    case 'download': content = downloadTab(); break;
    case 'settings': content = settingsTab(); break;
    default: content = await overviewTab();
  }
  shell(content);
}

async function start() {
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
  if (state.overview) route().then(() => document.getElementById('main')?.focus());
});
start();
