// The web page's look rules (0.35.0, W3: the web form of the family's look rules), checked in a real browser against
// the Rust test server with made-up data. Run by server.yml's `web` job (Playwright's Chromium, and Firefox for the
// search's clear button and dialogs); not part of `npm test` (it needs a browser).
//
// Every page at 360, 768, 1280, 1920 and 2560 px wide, dark and light, and Largest text at 360 and 1280. It fails on:
//   - anything wider than the window (the page scrolls sideways);
//   - text over text (siblings in a row, a page head or a tile overlapping);
//   - a button under 44 px;
//   - Settings' tiles not in 3, 2 or 1 columns by the page area's width, or a row's tiles not the same height;
//   - the page area off centre once the window is wider than its cap;
//   - a dialog not centred, with no blur behind it, or not closing on a click outside;
//   - a search box without its clear button.
// It first checks itself on a page with one of each fault planted, and is only green if each one is reported.
// Usage: PLENTY_TEST_URL=http://127.0.0.1:18997 node test/web/look.mjs [pictures folder]
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { chromium, firefox } from 'playwright';
import { startServer, joinAs, sync } from '../blackbox/lib.mjs';

const OUT = process.argv[2] ?? 'web-look';
mkdirSync(OUT, { recursive: true });
const WIDTHS = [360, 768, 1280, 1920, 2560];
const PAGES = ['', 'apps', 'people', 'server', 'backups', 'download', 'deleted', 'activity', 'settings', 'notes', 'calendar', 'talk', 'refuel'];
// a long name that still fits the server's 60 characters with "'s phone" after it
const LONG = 'Wilhelmina Featherstonehaugh-Montgomery';

// ---- made-up data: a household with a long name, people, phones, shared things and a phone backup ----
const T = await startServer({ host: '127.0.0.1' });
await T.web('PUT', '/api/v1/web/addresses', { home: '192.168.1.20:8787', away: 'https://connect.example.com' });
const pia = await joinAs(T, LONG, { app: 'notes', group: '0123456789abcdef' });
const pre = `${pia.id.slice(0, 12)}.`;
await sync(pia, { c: 'notes', id: `${pre}n1`, base: 0, share: 'household', data: { kind: 'note', title: `Shopping for the ${LONG} family reunion picnic`, text: 'Bread\nDamper\n0412 345 678 901 234' } });
await joinAs(T, 'Sam', { app: 'calendar', group: 'fedcba9876543210' });
await pia.call('PUT', '/api/v1/backups?app=notes&name=notes.zip.locked', null, { raw: Buffer.from('locked') });
await T.web('POST', '/api/v1/web/backups', {});
const person = (await T.web('GET', '/api/v1/web/users')).json.users.find((u) => u.name === LONG)?.id;
const pages = [...PAGES, ...(person ? [`person=${person}`] : [])];
const cookieName = T.cookie.slice(0, T.cookie.indexOf('='));
const cookieValue = T.cookie.slice(T.cookie.indexOf('=') + 1);

/** Everything wrong on the page as it is now (run in the page). */
function faultsHere() {
  const out = [];
  const de = document.documentElement;
  const visible = (el) => {
    const r = el.getBoundingClientRect();
    const cs = getComputedStyle(el);
    return r.width > 0 && r.height > 0 && cs.visibility !== 'hidden' && cs.display !== 'none' && !el.closest('[hidden], dialog:not([open])');
  };
  // wider than the window: the page itself, or anything on it (the page area is a CSS container, so something too
  // wide inside it may not widen the page, but it is still cut off or off the screen); a box that scrolls on purpose
  // (the month view) and the screen-reader-only text are left out
  if (de.scrollWidth > innerWidth + 1) out.push(`scrolls sideways: ${de.scrollWidth}px in a ${innerWidth}px window`);
  else {
    for (const el of document.querySelectorAll('.frame *')) {
      const r = el.getBoundingClientRect();
      if (r.right > innerWidth + 1 && r.left < innerWidth && visible(el) && !el.closest('.month-scroll, .sr, .skip') && getComputedStyle(el).position !== 'fixed') {
        out.push(`scrolls sideways: <${el.tagName.toLowerCase()} class="${el.className}"> reaches ${Math.round(r.right)}px in a ${innerWidth}px window`);
        break;
      }
    }
  }
  // text over text: siblings in rows, heads and tiles
  for (const box of document.querySelectorAll('.item, .setting, .card-head, .page-head, .addr-row, .number, .actions, .head-more')) {
    if (!visible(box)) continue;
    const kids = [...box.children].filter(visible).map((k) => [k, k.getBoundingClientRect()]);
    for (let i = 0; i < kids.length; i++) {
      for (let j = i + 1; j < kids.length; j++) {
        const [, a] = kids[i];
        const [, b] = kids[j];
        const w = Math.min(a.right, b.right) - Math.max(a.left, b.left);
        const h = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
        if (w > 2 && h > 2) out.push(`text over text in .${box.className.split(' ')[0]}: "${kids[i][0].textContent.trim().slice(0, 30)}" and "${kids[j][0].textContent.trim().slice(0, 30)}"`);
      }
    }
  }
  for (const b of document.querySelectorAll('.btn, .icon-btn')) {
    if (!visible(b)) continue;
    const r = b.getBoundingClientRect();
    if (r.height < 43.5) out.push(`a button under 44px: "${b.textContent.trim().slice(0, 30) || b.getAttribute('aria-label')}" is ${Math.round(r.height)}px`);
  }
  const main = document.querySelector('.frame > main');
  if (main) {
    const cs = getComputedStyle(main);
    const free = main.parentElement.getBoundingClientRect().right - main.getBoundingClientRect().right;
    if (free > 4 && Math.abs(parseFloat(cs.marginLeft) - parseFloat(cs.marginRight)) > 2) out.push(`the page area isn't centred (${cs.marginLeft} left, ${cs.marginRight} right)`);
    const grid = main.querySelector('.settings-grid');
    if (grid) {
      const tiles = [...grid.children].filter(visible);
      const room = main.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight);
      const want = room >= 1000 ? 3 : room >= 640 ? 2 : 1;
      const cols = new Set(tiles.map((t) => Math.round(t.getBoundingClientRect().left))).size;
      if (cols !== Math.min(want, tiles.length)) out.push(`Settings has ${cols} columns in ${Math.round(room)}px (want ${want})`);
      const rows = new Map();
      for (const t of tiles) {
        const r = t.getBoundingClientRect();
        const k = Math.round(r.top);
        rows.set(k, [...(rows.get(k) ?? []), r.height]);
      }
      for (const [, hs] of rows) if (Math.max(...hs) - Math.min(...hs) > 1) out.push(`Settings tiles in a row aren't the same height (${hs.map(Math.round).join(', ')})`);
    }
  }
  for (const s of document.querySelectorAll('input[type=search]')) {
    if (!visible(s)) continue;
    if (!s.parentElement.querySelector('.search-clear')) out.push('a search box without its clear button');
  }
  return out;
}

async function look(browser, { width, theme, scale }, hash) {
  const ctx = await browser.newContext({ viewport: { width, height: 900 } });
  await ctx.addCookies([{ name: cookieName, value: cookieValue, url: T.base }]);
  await ctx.addInitScript(([t, s]) => {
    try { localStorage.setItem('plenty-connect-look', JSON.stringify({ theme: t, scale: s })); } catch { /* no storage */ }
  }, [theme, scale]);
  const page = await ctx.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(`script error: ${e.message}`));
  await page.goto(`${T.base}/#${hash}`);
  await page.waitForSelector('.frame > main', { state: 'attached', timeout: 15000 });
  await page.waitForLoadState('networkidle');
  await page.waitForTimeout(250);
  const faults = [...errors, ...await page.evaluate(faultsHere)];
  return { ctx, page, faults };
}

const browser = await chromium.launch();
const all = [];
try {
  // ---- the check checks itself: one of each fault planted, each must be found ----
  {
    const { ctx, page } = await look(browser, { width: 1280, theme: 'dark', scale: 1 }, 'settings');
    await page.evaluate(() => {
      const wide = document.createElement('div');
      wide.style.width = '4000px';
      wide.style.height = '2px';
      wide.textContent = 'Too wide'; // not empty: the page hides an empty div in main
      document.querySelector('.frame > main').append(wide);
      const small = document.createElement('button');
      small.className = 'btn';
      small.style.minHeight = '0';
      small.style.height = '20px';
      small.textContent = 'Tiny';
      document.querySelector('.frame > main').append(small);
      const tile = document.querySelector('.settings-grid > .card');
      tile.style.height = '1px';
      document.querySelector('.search-clear').remove();
      const head = document.querySelector('.settings-grid .card-head');
      head.style.display = 'block';
      head.style.position = 'relative';
      const over = document.createElement('div');
      over.textContent = 'Overlapping';
      over.style.position = 'absolute';
      over.style.top = '0';
      over.style.left = '0';
      head.append(over);
    });
    const found = (await page.evaluate(faultsHere)).join('\n');
    for (const want of ['scrolls sideways', 'a button under 44px', 'aren\'t the same height', 'without its clear button', 'text over text']) {
      assert.ok(found.includes(want), `the look check missed a planted fault (${want}):\n${found}`);
    }
    await ctx.close();
    console.log('self-test: every planted fault was found');
  }

  // ---- every page, every width, both themes; Largest text at a phone's width and a laptop's ----
  const variants = [];
  for (const width of WIDTHS) for (const theme of ['dark', 'light']) variants.push({ width, theme, scale: 1 });
  variants.push({ width: 360, theme: 'dark', scale: 1.5 }, { width: 1280, theme: 'light', scale: 1.5 });
  for (const v of variants) {
    for (const hash of pages) {
      let got;
      try {
        got = await look(browser, v, hash);
      } catch (e) {
        all.push(`#${hash || 'home'} at ${v.width}px, ${v.theme}, text ×${v.scale}: didn't open (${e.message.split('\n')[0]})`);
        continue;
      }
      const { ctx, page, faults } = got;
      if (faults.length) {
        const name = `${hash.split('=')[0] || 'home'}-${v.width}-${v.theme}-${v.scale}`;
        await page.screenshot({ path: join(OUT, `${name}.png`), fullPage: true });
        all.push(...faults.map((f) => `#${hash || 'home'} at ${v.width}px, ${v.theme}, text ×${v.scale}: ${f}`));
      }
      await ctx.close();
    }
  }

  // ---- dialogs: centred, a blur behind, closed by a click outside ----
  {
    const { ctx, page } = await look(browser, { width: 1280, theme: 'dark', scale: 1 }, '');
    await page.getByRole('button', { name: 'Add a device' }).first().click();
    const dlg = page.locator('dialog[open]');
    await dlg.waitFor();
    const d = await page.evaluate(() => {
      const el = document.querySelector('dialog[open]');
      const r = el.getBoundingClientRect();
      return { dx: Math.abs((r.left + r.right) / 2 - innerWidth / 2), dy: Math.abs((r.top + r.bottom) / 2 - innerHeight / 2), blur: getComputedStyle(el, '::backdrop').backdropFilter };
    });
    if (d.dx > 2 || d.dy > 2) all.push(`Add a device: the dialog isn't centred (${Math.round(d.dx)}px, ${Math.round(d.dy)}px off)`);
    if (!/blur/.test(d.blur ?? '')) all.push(`Add a device: no blur behind the dialog (${d.blur})`);
    await page.mouse.click(5, 450);
    await page.waitForTimeout(200);
    if (await page.locator('dialog[open]').count()) all.push('Add a device: a click outside doesn\'t close the dialog');
    await ctx.close();
  }

  // ---- 0.35.5: Delete data: the warning says what goes, offers a download first, needs DELETE typed, and deletes
  // from Plenty Connect only (the phone is told only when it asks with kept=1) ----
  {
    const ph = await joinAs(T, 'Admin phone', { person: T.adminId, app: 'talk' });
    for (const n of [1, 2]) await sync(ph, { c: 'contacts', id: `${ph.person}.look${n}`, base: 0, data: { kind: 'contact', name: `Look ${n}` } });
    const { ctx, page } = await look(browser, { width: 1280, theme: 'dark', scale: 1 }, 'download');
    try {
      await page.getByRole('button', { name: 'Delete Contacts' }).first().click();
      const dlg = page.locator('dialog[open]');
      await dlg.waitFor();
      const text = await dlg.innerText();
      if (!/2 · Contacts/.test(text)) all.push(`Delete data: the warning doesn't say what goes (${text.slice(0, 160)})`);
      for (const want of ['Download a copy first', 'Delete from Plenty Connect only', 'Delete everywhere', 'Type DELETE to confirm', 'syncs as usual']) {
        if (!text.includes(want)) all.push(`Delete data: no "${want}" in the warning`);
      }
      const d = await page.evaluate(() => {
        const r = document.querySelector('dialog[open]').getBoundingClientRect();
        return { dx: Math.abs((r.left + r.right) / 2 - innerWidth / 2), dy: Math.abs((r.top + r.bottom) / 2 - innerHeight / 2), wide: r.right > innerWidth || r.left < 0 };
      });
      if (d.dx > 2 || d.dy > 2 || d.wide) all.push(`Delete data: the dialog isn't centred on the screen (${Math.round(d.dx)}px, ${Math.round(d.dy)}px off)`);
      await dlg.getByRole('textbox').fill('delete');
      await dlg.getByRole('button', { name: 'Delete', exact: true }).click();
      await page.waitForTimeout(200);
      if (!await dlg.locator('.field-error').count()) all.push('Delete data: a wrong word didn\'t stop the delete');
      await dlg.getByRole('textbox').fill('DELETE');
      await dlg.getByRole('button', { name: 'Delete', exact: true }).click();
      await page.getByRole('heading', { name: 'Deleted' }).waitFor({ timeout: 15000 });
      const r = await ph.call('GET', '/api/v1/sync?c=contacts&since=0&limit=500&kept=1');
      const kept = r.json.changes.filter((x) => x.gone === 'kept').length;
      if (kept !== 2) all.push(`Delete data: ${kept} contacts deleted from Plenty Connect only, want 2`);
      const old = await ph.call('GET', '/api/v1/sync?c=contacts&since=0&limit=500');
      if (old.json.changes.some((x) => x.deleted)) all.push('Delete data: a phone that didn\'t ask with kept=1 was told to delete');
    } catch (e) {
      all.push(`Delete data: ${e.message.split('\n')[0]}`);
    }
    await ctx.close();
  }
} finally {
  await browser.close();
}

// ---- Firefox: the search's clear button, and a dialog closing on a click outside ----
const fx = await firefox.launch();
try {
  const { ctx, page, faults } = await look(fx, { width: 1280, theme: 'light', scale: 1 }, 'settings');
  all.push(...faults.map((f) => `Firefox #settings: ${f}`));
  await page.fill('input[type=search]', 'zzzz-no-such-setting');
  if (!await page.locator('.search-clear').isVisible()) all.push('Firefox: no clear button in Settings\' search');
  if (!await page.getByText('Show every setting').isVisible()) all.push('Firefox: no way back from "Nothing matches"');
  await page.locator('.search-clear').click();
  if ((await page.inputValue('input[type=search]')) !== '') all.push('Firefox: the clear button didn\'t clear the search');
  await page.goto(`${T.base}/#`);
  await page.waitForSelector('.frame > main', { state: 'attached' });
  await page.getByRole('button', { name: 'Add a device' }).first().click();
  await page.locator('dialog[open]').waitFor();
  await page.mouse.click(5, 450);
  await page.waitForTimeout(200);
  if (await page.locator('dialog[open]').count()) all.push('Firefox: a click outside doesn\'t close the dialog');
  await ctx.close();
} finally {
  await fx.close();
}

await T.close();
if (all.length) {
  console.log([...new Set(all)].join('\n'));
  console.log(`\n${new Set(all).size} look faults (pictures in ${OUT}/)`);
  process.exit(1);
}
console.log(`The web page's look: no faults on ${pages.length} pages in ${WIDTHS.length * 2 + 2} sizes and themes, Chromium and Firefox.`);
