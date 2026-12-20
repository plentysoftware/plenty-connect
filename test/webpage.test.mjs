// The web page (public/): rules it keeps, checked from its files.
// Not about the server (black-box tests, test/blackbox/README.md): these are the web page's own files, served the same
// by the server, so they're checked as files. It reads the app list from the server's own table (server/src/apps.rs)
// to check every app has its icon on the page.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, existsSync } from 'node:fs';

const js = readFileSync(new URL('../public/app.js', import.meta.url), 'utf8');
const css = readFileSync(new URL('../public/app.css', import.meta.url), 'utf8');
const html = readFileSync(new URL('../public/index.html', import.meta.url), 'utf8');
// the server's app table (server/src/apps.rs): each `app!("key", ...)`'s key
const APPS = [...readFileSync(new URL('../server/src/apps.rs', import.meta.url), 'utf8').matchAll(/app!\(\s*"([a-z][a-z-]*)"/g)].map((m) => ({ key: m[1] }));

test('the page uses its own dialogs, never the browser\'s prompt, confirm or alert', () => {
  const found = js.match(/(?<![\w.])(prompt|confirm|alert)\s*\(/g);
  assert.equal(found, null, `found ${found}`);
});

test('nothing is put on the page as HTML, and there are no inline scripts or styles (the CSP forbids them)', () => {
  assert.doesNotMatch(js, /innerHTML|outerHTML|insertAdjacentHTML|document\.write/);
  assert.doesNotMatch(html, /<script(?![^>]*\bsrc=)[^>]*>/);
  assert.doesNotMatch(html, /\sstyle=/);
  assert.doesNotMatch(html, /\son[a-z]+=/);
});

test('every Plenty app has its name for the device chips', () => {
  const keys = ['talk', 'phone', 'messages', 'contacts', 'calendar', 'notes', 'todo', 'connect', 'clock', 'recorder', 'wallet', 'music',
    'recipes', 'files', 'maps', 'warranty', 'gallery', 'plants', 'weather', 'mail'];
  const block = js.slice(js.indexOf('const APP_NAMES = {'), js.indexOf('};', js.indexOf('const APP_NAMES = {')));
  for (const k of keys) assert.match(block, new RegExp(`\\b${k}: 'Plenty `), k);
});

// colours: WCAG 2.2 AA for text boxes' edges (3:1), badges and text on green (4.5:1), in light and dark
const lum = (hex) => {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
};
const ratio = (a, b) => { const x = lum(a); const y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
const varsIn = (block) => Object.fromEntries([...block.matchAll(/--([a-z0-9-]+):\s*(#[0-9a-f]{6})/gi)].map((m) => [m[1], m[2].toLowerCase()]));
test('0.30.0: colour pairs meet WCAG AA in true black, dark and light', () => {
  const block = (start) => varsIn(css.slice(css.indexOf(start), css.indexOf('}', css.indexOf(start))));
  const black = block(':root {');
  const themes = [['true black', black], ['dark', { ...black, ...block(":root[data-theme='dark'] {") }], ['light', { ...black, ...block(":root[data-theme='light'] {") }]];
  for (const [name, v] of themes) {
    assert.ok(ratio(v['field-line'], v.card) >= 3, `${name}: text box edge`);
    assert.ok(ratio(v['field-line'], v.bg) >= 3, `${name}: text box edge on the page background`);
    assert.ok(ratio(v.badge, v.tint) >= 4.5, `${name}: green badge`);
    assert.ok(ratio(v['on-deep'], v.fill) >= 4.5, `${name}: text on a green button or chosen segment`);
    assert.ok(ratio(v.deep, v.card) >= 4.5 && ratio(v.deep, v.bg) >= 4.5, `${name}: green text and links`);
    assert.ok(ratio(v.muted, v.card) >= 4.5 && ratio(v.faint, v.card) >= 4.5, `${name}: hint and placeholder text`);
    assert.ok(ratio(v.text, v.card) >= 4.5 && ratio(v.danger, v.card) >= 4.5, `${name}: text and red text`);
    assert.ok(ratio(v['warn-dot'], v.card) >= 3, `${name}: the waiting dot`);
  }
  assert.ok(ratio(black['bar-text'], black.bar) >= 4.5 && ratio(black['bar-soft'], black.bar) >= 4.5, 'the rail');
  assert.equal(black.bar, '#0f1f3a', 'navy');
  assert.equal(black.fill, '#0b6e4f', 'Plenty green');
});

test('names and titles stop at the server\'s 60 characters, and keys and tokens are kept from password managers', () => {
  for (const what of ["field('Title', 'title'", "field('Name', 'name'", "field('Your name', 'yourName'"]) {
    const at = js.indexOf(what);
    assert.ok(at > 0, what);
    assert.match(js.slice(at, at + 200), /maxlength: 60/, what);
  }
  assert.match(js, /const SECRET = \{ autocomplete: 'new-password'/);
  for (const what of ["'API key', 'key'", "'Token', 'token'", "'Long-lived access token', 'token'", "'Pl@ntNet API key', 'key'", "'Odesli API key', 'key'"]) {
    const at = js.indexOf(what);
    assert.ok(at > 0, what);
    assert.match(js.slice(at, at + 60), /kind: 'secret'/, what);
  }
});

test('0.20.0: the page never offers Mail backups to download, and fetches downloads so a 413 shows', () => {
  assert.match(js, /filter\(\(\[coll\]\) => coll !== 'mailsettings'\)/);
  assert.doesNotMatch(js, /location\.href = `\/api\/v1\/web\/download/);
  // a note's files download as files, never shown on the page
  assert.match(js, /href: `\/api\/v1\/web\/files\/\$\{f\.hash\}\?name=\$\{encodeURIComponent\(f\.name\)\}`, download: f\.name/);
});

test('0.30.0: the rail, every app\'s icon, the Restock page and the public link page', () => {
  assert.match(js, /class: 'rail'/);
  for (const w of ['Regular', 'SemiBold', 'Bold']) assert.ok(existsSync(new URL(`../public/fonts/Inter-${w}.woff2`, import.meta.url)), `Inter ${w} is hosted here`);
  for (const a of APPS) assert.ok(existsSync(new URL(`../public/icons/${a.key}.svg`, import.meta.url)), `${a.key} has an icon`);
  for (const f of ['restock.js', 'link.js', 'link.css', 'link.html', 'restock-tools.js']) assert.ok(existsSync(new URL(`../public/${f}`, import.meta.url)), f);
  for (const f of ['restock.js', 'link.js']) assert.doesNotMatch(readFileSync(new URL(`../public/${f}`, import.meta.url), 'utf8'), /innerHTML|\balert\(|\bconfirm\(/);
});
