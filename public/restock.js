// Plenty Connect's Restock page (0.21.0): everything the Restock server's own web page does. Phones, shop data and settings,
// never a shopping list, a pantry or a price. The heavy parts (spreadsheets, importing, phone backups' locks) are Restock's
// own code, loaded only when needed (restock-tools.js).

const TABS = [['phones', 'Phones'], ['data', 'Shop data'], ['settings', 'Settings'], ['ha', 'Home Assistant'], ['move', 'Moving']];
const tools = () => import('./restock-tools.js');
const num = (n) => Number(n || 0).toLocaleString('en-AU');
const listOf = (v, k) => (Array.isArray(v) ? v : v?.[k] ?? []);

export async function restockPage(ui) {
  const { h, I, icon, api, card, message, field, modal, cancelButton, confirmDialog, noticeDialog, askDialog, fieldError, clearErrors, switchBtn, qrSvg, pageHead, appIcon, ago: agoMs, size, plural, uid, state, app, rerender, setApp, headMenu, headActions } = ui;
  const ago = (iso) => agoMs(iso ? Date.parse(iso) : 0);
  const ra = (method, path, body) => api(method, `/api/v1/web/restock/api/${path}`, body);
  const btn = (label, onclick, kind = '', more = {}) => h('button', { class: `btn ${kind}`, type: 'button', onclick, ...more }, label);
  const row = (name, sub, right) => h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, name), sub ? h('span', { class: 'muted' }, sub) : null), right);
  const body = (...kids) => h('div', { class: 'card-body' }, kids.flat());
  const p = (text) => h('p', { class: 'muted' }, text);
  const passField = (label, name, more = {}) => field(label, name, { type: 'password', autocomplete: 'off', maxlength: 1024, ...more });
  const save = (name, data, type = 'application/octet-stream') => {
    const url = URL.createObjectURL(data instanceof Blob ? data : new Blob([data], { type }));
    const a = h('a', { href: url, download: name });
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 60_000);
  };
  const today = () => new Date().toISOString().slice(0, 10);
  /** Does it, then shows the page again; or says why not. */
  const act = async (fn) => {
    try {
      await fn();
      await rerender();
    } catch (e) {
      await noticeDialog("That didn't work", e.message);
    }
  };
  /** A raw request (a file), with the server's reason if it fails. */
  const raw = async (method, path, data, json = true) => {
    const r = await fetch(`/api/v1/web/restock/${path}`, { method, credentials: 'same-origin', headers: { 'Content-Type': json ? 'application/json' : 'application/octet-stream' }, body: json ? JSON.stringify(data) : data });
    if (!r.ok) {
      const e = await r.json().catch(() => null);
      throw Object.assign(new Error(e?.message ?? "The server didn't answer properly. Check it is running."), { code: e?.error, status: r.status });
    }
    return r;
  };
  /**
   * A dialog that does one thing. fields: built with field(). go(form, connectPass) does it; if the server wants the admin's
   * own Plenty Connect passphrase again, the dialog asks for it and tries again. word: what has to be typed first.
   * Resolves true when done.
   */
  const doDialog = (title, text, { fields = [], ok = 'OK', danger = false, word, go, map = {} }) => new Promise((resolve) => {
    const { dlg, body: b, foot, box } = modal(title, { form: true });
    const err = h('div');
    const typed = word ? field(`Type ${word}`, 'typed', { autocomplete: 'off' }) : null;
    const mine = passField('Your Plenty Connect passphrase', 'connectPass', { autocomplete: 'current-password' });
    mine.hidden = true;
    if (text) b.append(h('p', {}, text));
    b.append(...fields.filter(Boolean), ...(typed ? [typed] : []), mine, err);
    const yes = h('button', { class: `btn ${danger ? 'btn-danger-solid' : 'btn-primary'}`, type: 'submit' }, ok);
    foot.append(cancelButton(dlg), yes);
    let done = false;
    dlg.addEventListener('close', () => resolve(done));
    box.addEventListener('submit', async (e) => {
      e.preventDefault();
      clearErrors(box);
      err.replaceChildren();
      if (word && box.elements.typed.value.trim() !== word) return fieldError(box.elements.typed, `Type ${word} to go ahead.`);
      yes.disabled = true;
      yes.textContent = 'Working…';
      try {
        await go(box.elements, box.elements.connectPass.value || undefined);
        done = true;
        dlg.close();
      } catch (ex) {
        if (ex.code === 'connectPass') {
          mine.hidden = false;
          if (box.elements.connectPass.value) fieldError(box.elements.connectPass, ex.message);
          else box.elements.connectPass.focus();
        } else {
          const name = map[ex.code] ?? ex.code;
          const input = typeof name === 'string' && box.querySelector(`[name="${CSS.escape(name)}"]`);
          if (input) fieldError(input, ex.message);
          else err.replaceChildren(message('error', ex.message));
        }
      } finally {
        yes.disabled = false;
        yes.textContent = ok;
      }
    });
    dlg.showModal();
    (box.querySelector('input:not([type=hidden]), select') && !danger ? box.querySelector('input, select') : yes).focus();
  });
  const check = async (title, text, opts) => {
    if (await doDialog(title, text, opts)) await rerender();
  };

  const st = await api('GET', '/api/v1/web/restock');
  const tab = TABS.find(([k]) => k === new URLSearchParams(location.hash.split('?')[1] ?? '').get('tab'))?.[0] ?? 'phones';
  // 0.30: the same head as every app's page (one main button, Turn off under ⋮), and its tabs as chips
  const nav = h('nav', { class: 'tabs', 'aria-label': 'Restock\'s parts' }, TABS.map(([k, l]) => h('a', { href: `#restock?tab=${k}`, 'aria-current': k === tab ? 'page' : null }, l)));
  const menu = () => headMenu('Restock', [{ label: 'Turn off Restock', danger: true, onclick: () => setApp(app, false) }]);
  const head = (right) => pageHead('Restock', st.running ? `On · Restock server ${st.version}` : 'On', headActions(right, menu()), appIcon('restock', 48));
  if (!st.running) {
    return [head(), message(st.problem ? 'error' : 'note', st.problem ? `Restock could not start: ${st.problem}` : 'Restock is starting. Reload this page in a moment.'),
      h('div', { class: 'actions' }, btn('Reload', () => rerender(), 'btn-primary'))];
  }
  switch (tab) {
    case 'data': return [head(), nav, ...await dataTab()];
    case 'settings': return [head(), nav, ...await settingsTab()];
    case 'ha': return [head(), nav, ...await haTab()];
    case 'move': return [head(), nav, ...moveTab()];
    default: return phonesTab();
  }

  // ---------------------------------------------------------------- phones
  async function phonesTab() {
    const T = await tools();
    const [list, key, acts] = await Promise.all([ra('GET', 'phones').then((v) => listOf(v, 'phones')), ra('GET', 'backupkey'), ra('GET', 'activity?limit=200').then((v) => listOf(v, 'activity'))]);
    const nameOf = (x) => x.label || x.name || 'Phone';
    const active = (x) => !x.status || x.status === 'active';
    const on = list.filter(active).sort((a, b) => nameOf(a).localeCompare(nameOf(b)));
    const gone = list.filter((x) => !active(x)).sort((a, b) => (b.statusAt ?? '').localeCompare(a.statusAt ?? ''));
    const admins = on.filter((x) => x.role === 'admin');
    const last = [...on].sort((a, b) => (b.lastSeen ?? '').localeCompare(a.lastSeen ?? ''))[0];
    const oldest = (await ra('GET', 'settings')).minApp;
    const older = (v) => !!oldest && !!v && v.localeCompare(oldest, undefined, { numeric: true }) < 0;
    const stat = (label, big, sub) => h('div', { class: 'card stat' }, h('span', { class: 'label' }, label), h('span', { class: 'big' }, big), sub ? h('span', { class: 'sub' }, sub) : null);
    const phone = (x) => {
      const only = x.role === 'admin' && admins.length === 1;
      const name = nameOf(x);
      const stale = x.lastSeen && Date.now() - Date.parse(x.lastSeen) > 7 * 86_400_000;
      const small = (label, fn, kind = '', off = false) => h('button', { class: `btn btn-small ${kind}`, type: 'button', disabled: off ? true : null, title: off ? "It's the only admin phone" : null, onclick: fn }, label, h('span', { class: 'sr' }, ` ${name}`));
      return h('div', { class: 'item' }, h('span', { class: 'ico', 'aria-hidden': 'true' }, icon(I.phone)),
        h('div', { class: 'grow' }, h('span', { class: 'name' }, name, h('span', { class: `badge ${x.role === 'admin' ? '' : 'off'}` }, x.role === 'admin' ? 'ADMIN' : 'MEMBER'), x.tooOld || older(x.version) ? h('span', { class: 'badge warn' }, 'NEEDS UPDATING') : stale ? h('span', { class: 'badge warn' }, 'NOT SYNCING') : null),
          h('span', { class: 'muted' }, [x.version ? `Restock ${x.version}` : null, `synced ${ago(x.lastSeen)}`, x.backup?.at ? `backup ${ago(x.backup.at)}, ${size(x.backup.size)}` : null].filter(Boolean).join(' · ')),
          h('span', { class: 'muted' }, T.sharesText(x))),
        h('div', { class: 'actions' },
          x.role === 'admin' ? small('Stop being admin', () => act(() => ra('PATCH', `phones/${x.device}`, { role: 'user' })), '', only)
            : small('Make admin', async () => {
              if (await confirmDialog(`Make ${name} an admin?`, 'In Restock, an admin phone adds and removes phones and changes the server settings.', { ok: 'Make admin' })) await act(() => ra('PATCH', `phones/${x.device}`, { role: 'admin' }));
            }),
          small('Rename', () => askDialog(`Rename ${name}`, 'Name', { value: name, save: async (label) => { await ra('PATCH', `phones/${x.device}`, { label }); await rerender(); } })),
          x.backup ? small('Backup…', () => phoneBackup(x, name)) : null,
          small('Remove', () => check(`Remove ${name}?`, 'It stops syncing, and the household gets a new key (the other phones take it by themselves). It keeps its own lists and prices.', { ok: 'Remove', danger: true, go: (f, connectPass) => ra('DELETE', `phones/${x.device}`, { connectPass }) }), 'btn-danger', only)));
    };
    let showAll = false;
    let many = 20;
    const log = h('div');
    const draw = () => {
      const rows = acts.filter((a) => showAll || T.isAdminAction(a));
      const who = (a) => state.overview.people.find((x) => x.id === (a.device ?? a.by))?.name ?? T.whoOf(a, list);
      const seg = h('div', { class: 'seg', role: 'group', 'aria-label': 'Which activity' }, [[false, 'Admin actions'], [true, 'Everything']].map(([v, t]) => h('button', { type: 'button', 'aria-pressed': String(showAll === v), onclick: () => { showAll = v; many = 20; draw(); } }, t)));
      log.replaceChildren(h('div', { class: 'card-body' }, seg),
        ...(rows.length ? rows.slice(0, many).map((a) => h('div', { class: 'item' }, h('div', { class: 'grow' }, h('span', { class: T.isTrouble(a) ? 'field-error' : null }, h('b', {}, who(a)), ` ${T.whatOf(a, list)}`)), h('span', { class: 'muted' }, ago(a.at)))) : [h('p', { class: 'empty' }, 'Nothing yet.')]),
        ...(rows.length > many ? [h('div', { class: 'card-body' }, h('div', { class: 'actions' }, btn('Show older', () => { many += 50; draw(); }, 'btn-small')))] : []));
    };
    draw();
    return [head(btn([icon(I.plus, { size: 18 }), 'Add a phone or tablet'], () => addPhone(on, nameOf), 'btn-primary')), nav,
      h('div', { class: 'grid stats' }, stat('Phones and tablets', on.length, 'syncing'), stat('Admin phones', admins.length, admins.length ? 'always at least one' : 'make one below'), stat('Last sync', last ? ago(last.lastSeen) : 'never', last ? nameOf(last) : null)),
      card('Phones and tablets', on.length ? on.map(phone) : h('p', { class: 'empty' }, 'None yet. Use Add a phone or tablet. Moving from a Restock server? Use Moving above: phones carry on without joining again.')),
      gone.length ? card('Left or removed', gone.map((x) => h('div', { class: 'item' }, h('div', { class: 'grow' }, h('span', { class: 'name' }, nameOf(x))), h('span', { class: 'muted' }, `${x.status === 'left' ? 'Left' : 'Removed'} ${ago(x.statusAt)}`)))) : null,
      card('Phone backups', body(key.pub ? p(`On. Each phone keeps its whole backup here once a day, locked with Restock's passphrase (the server can't read them). Backup… on a phone downloads it. To put a lost phone back, add its replacement and pick the phone it replaces.`)
        : [p("Off. Turned on, each phone keeps its whole backup here (settings, shops, tabs, cards and receipts), so a lost or broken one can be put back on a new one. They're locked with Restock's passphrase: the server can't read them."), h('div', { class: 'actions' }, btn('Turn on phone backups', turnOnBackups, 'btn-primary'))])),
      card('Activity', log)];
  }
  function addPhone(phones, nameOf) {
    const { dlg, body: b, foot, box } = modal('Add a phone or tablet', { form: true });
    const rid = uid('rep');
    const replaces = h('select', { id: rid, name: 'replaces' }, h('option', { value: '' }, "No, it's a new one"), phones.map((x) => h('option', { value: x.device }, `${nameOf(x)}${x.backup ? '' : ' (no backup)'}`)));
    const hint = h('span', { class: 'hint' });
    const aid = uid('adm');
    const admin = h('label', { class: 'check', for: aid }, h('input', { type: 'checkbox', id: aid, name: 'admin' }), ' Make it an admin phone');
    replaces.addEventListener('change', () => {
      const x = phones.find((y) => y.device === replaces.value);
      admin.hidden = !!x;
      hint.textContent = x ? `It joins as ${x.role === 'admin' ? 'an admin' : 'a member'}. ${x.backup ? `It can put back ${nameOf(x)}'s backup with Restock's passphrase` : `${nameOf(x)} has no backup here, so only what it shared comes back`}, and ${nameOf(x)} then comes off the server.` : '';
    });
    const err = h('div');
    b.append(field('Its name', 'label', { maxlength: 60, autocomplete: 'off', placeholder: "Emily's iPhone" }), ...(phones.length ? [h('label', { class: 'field', for: rid }, 'Replaces a lost or broken phone', replaces, hint)] : []), admin, err);
    const ok = h('button', { class: 'btn btn-primary', type: 'submit' }, 'Make the code');
    foot.append(cancelButton(dlg), ok);
    let timer;
    dlg.addEventListener('close', () => { clearInterval(timer); void rerender(); });
    box.addEventListener('submit', async (e) => {
      e.preventDefault();
      clearErrors(box);
      const label = box.elements.label.value.trim();
      if (!label) return fieldError(box.elements.label, 'Type a name for it.');
      ok.disabled = true;
      try {
        const rep = replaces.value;
        const r = await ra('POST', 'phones', { label, ...(rep ? { replaces: rep } : box.elements.admin.checked ? { admin: true } : {}) });
        const until = Date.now() + (r.expiresIn ?? 600) * 1000;
        const left = h('p', { class: 'muted', role: 'timer' });
        const tick = () => {
          const s = Math.max(0, Math.round((until - Date.now()) / 1000));
          left.textContent = s ? `Works once, for ${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')} more` : 'This code has run out. Make a new one.';
        };
        tick();
        timer = setInterval(tick, 1000);
        const qr = qrSvg(r.code);
        qr.setAttribute('aria-label', `Code for ${label} to scan`);
        b.replaceChildren(h('h2', {}, `Scan this on ${label}`), h('div', { class: 'qr-wrap inner' }, h('div', { class: 'qr-box' }, qr), left),
          h('ol', { class: 'steps' }, h('li', {}, 'Open Restock.'), h('li', {}, 'A new phone: Join a home server, on the first screen. One already set up: Settings → Your data → Household sync → Join your server.'), h('li', {}, 'Scan this code.')),
          h('details', { class: 'add-more' }, h('summary', {}, "Can't scan it?"), h('p', { class: 'link-text' }, r.code)));
        foot.replaceChildren(btn('Done', () => dlg.close(), 'btn-primary'));
      } catch (ex) {
        err.replaceChildren(message('error', ex.message));
        ok.disabled = false;
      }
    });
    dlg.showModal();
    box.elements.label.focus();
  }
  /** Restock's passphrase, checked, and what it opens (the phone backups' key). */
  async function openWith(pass) {
    const T = await tools();
    const a = await api('POST', '/api/v1/web/restock/passphrase', { check: true, pass });
    const { vault } = await T.derivePassphrase(pass, T.unb64(a.salt));
    return { T, vault, sealed: a.sealed };
  }
  async function turnOnBackups() {
    if (!st.passphrase) return setPassphrase('Phone backups are locked with a passphrase of their own. Choose one first, then turn on phone backups.');
    await check('Turn on phone backups', "Restock's passphrase locks them. Putting one back asks for it.", {
      fields: [passField("Restock's passphrase", 'current')], ok: 'Turn on',
      go: async (f, connectPass) => {
        const { T, vault } = await openWith(f.current.value);
        await ra('PUT', 'backupkey', { ...T.newBackupKey(vault), connectPass });
      },
    });
  }
  async function phoneBackup(x, name) {
    await doDialog(`${name}'s backup`, 'Saved as a Restock backup file: open it in Restock with Import data.', {
      fields: [passField("Restock's passphrase", 'current'), ...(globalThis.crypto?.subtle ? [passField('A password for the file (optional)', 'lock', { autocomplete: 'new-password', hint: 'Restock asks for it when importing. Left empty, anyone with the file can open it.' })] : [])],
      ok: 'Download',
      go: async (f, connectPass) => {
        const { T, vault, sealed } = await openWith(f.current.value);
        if (!sealed) throw new Error("Phone backups aren't on.");
        const bytes = new Uint8Array(await (await raw('POST', `phone-backup/${x.device}`, { connectPass })).arrayBuffer());
        const priv = T.openBackupKey(vault, sealed);
        const b = T.openPhoneBackup(priv, bytes);
        priv.fill(0);
        const lock = f.lock?.value;
        save(`restock-backup-${name.replace(/[^A-Za-z0-9]+/g, '-').replace(/^-|-$/g, '')}-${(b.at ?? today()).slice(0, 10)}.json`, lock ? await T.lockBackup(b.json, lock) : b.json, 'application/json');
      },
    });
  }
  /** Sets or changes Restock's passphrase; the phone backups' key is locked again with the new one. */
  async function setPassphrase(text = '', reset = false) {
    const next = ui.newPassField('New passphrase', 'passphrase');
    await check(reset ? "Reset Restock's passphrase" : st.passphrase ? "Change Restock's passphrase" : "Choose Restock's passphrase", text || 'It locks the phone backups. Write it down: nobody can look it up.', {
      fields: [st.passphrase && !reset ? passField('Current passphrase', 'current') : null, next, passField('Type it again', 'again', { autocomplete: 'new-password' })],
      ok: reset ? 'Reset it' : st.passphrase ? 'Change it' : 'Save',
      go: async (f, connectPass) => {
        const pass = f.passphrase.value;
        const bad = next.check();
        if (bad) throw Object.assign(new Error(bad), { code: 'passphrase' });
        if (pass !== f.again.value) throw Object.assign(new Error("These don't match."), { code: 'again' });
        const T = await tools();
        let priv = null;
        if (st.backupsOn && st.passphrase && !reset) {
          const old = await openWith(f.current.value);
          if (old.sealed) priv = T.openBackupKey(old.vault, old.sealed);
        }
        const salt = crypto.getRandomValues(new Uint8Array(16));
        const k = await T.derivePassphrase(pass, salt);
        await api('POST', '/api/v1/web/restock/passphrase', { pass, salt: T.b64u(salt), auth: T.b64u(k.auth), current: f.current?.value, ...(reset ? { reset: true, connectPass } : {}), ...(priv ? { backupSealed: T.sealBackupKey(k.vault, priv) } : {}) });
      },
    });
  }

  // ---------------------------------------------------------------- shop data
  async function fullExport() {
    const first = await ra('GET', 'data/export');
    const tables = { ...first.tables };
    for (const t of ['prices', 'ticked']) {
      const rows = [];
      let after = null;
      for (let i = 0; i < 1000; i++) {
        const pg = await ra('GET', `data/export/${t}?limit=10000${after == null ? '' : `&after=${encodeURIComponent(String(after))}`}`);
        rows.push(...(pg.rows ?? []));
        if (pg.next == null || pg.next === after || !pg.rows?.length) break;
        after = pg.next;
      }
      tables[t] = rows;
    }
    const out = { ...first, tables };
    delete out.paged;
    return out;
  }
  async function dataTab() {
    const T = await tools();
    const s = await ra('GET', 'data/summary');
    const NAMES = { ...T.KIND_NAME, other: 'Pantry, lists and the rest' };
    const SHEETS = { prices: ['products', 'prices'], receipts: ['receipts'], stats: ['spending', 'ticked'], other: ['items', 'list', 'categories', 'inventory', 'aliases', 'shops', 'settings'] };
    const x = s.kinds;
    const c = (n, one) => `${num(n)} ${one}${n === 1 ? '' : 's'}`;
    const many = { prices: `${c(x.prices.count, 'price')}, for ${c(x.prices.products, 'product')}`, receipts: `${c(x.receipts.count, 'receipt')}${x.receipts.photos ? `, ${c(x.receipts.photos, 'photo')}` : ''}`, stats: c(x.stats.count, 'purchase'), other: 'Pantry, lists, categories and settings', logs: c(x.logs.count, 'line'), backups: c(x.backups.count, 'file') };
    const sizeOf = (k) => (k === 'other' ? s.other : x[k]?.bytes ?? 0);
    const busy = (fn) => async (e) => {
      const b = e.currentTarget;
      const was = b.textContent;
      b.disabled = true;
      b.textContent = 'Exporting…';
      try {
        await fn();
      } catch (ex) {
        await noticeDialog("That didn't work", ex.message);
      } finally {
        b.disabled = false;
        b.textContent = was;
      }
    };
    const exportKind = (k) => busy(async () => {
      const full = T.withoutCostco(await fullExport());
      const t = T.exportTables({ tables: Object.fromEntries(Object.entries(full.tables).filter(([n]) => SHEETS[k].includes(n))) });
      save(`${T.fileBase(k === 'other' ? 'pantry-and-lists' : k)}.xlsx`, T.xlsxOf(t), T.XLSX_TYPE);
    });
    const months = s.autoDelete.months ?? null;
    const KEEP = [[3, '3 months'], [6, '6 months'], [12, '12 months'], [24, '2 years'], [null, 'Until deleted']];
    const keep = h('div', { class: 'seg', role: 'group', 'aria-label': 'How long data is kept' }, KEEP.map(([v, t]) => h('button', { type: 'button', 'aria-pressed': String(months === v), onclick: () => {
      if (v === months) return;
      if (v !== null && (months === null || v < months)) check(`Only keep ${t}?`, "Anything older is deleted now, and each night after. It can't be undone.", { word: T.WORD, ok: 'Delete what is older', danger: true, go: (f, connectPass) => ra('PUT', 'data/autodelete', { months: v, typed: T.WORD, connectPass }) });
      else doDialogKeep(v);
    } }, t)));
    const doDialogKeep = (v) => check('Keep data longer?', 'Nothing is deleted.', { ok: 'Keep longer', go: (f, connectPass) => ra('PUT', 'data/autodelete', { months: v, connectPass }) });
    return [
      card('Space used', h('div', {}, ['prices', 'receipts', 'stats', 'other', 'logs', 'backups'].map((k) => row(NAMES[k], many[k], h('div', { class: 'actions mid' }, h('span', {}, size(sizeOf(k))), SHEETS[k] ? h('button', { class: 'btn btn-small', type: 'button', onclick: exportKind(k) }, 'Export', h('span', { class: 'sr' }, ` ${NAMES[k]}`)) : null))),
        h('div', { class: 'card-body' }, h('div', { class: 'actions' }, h('button', { class: 'btn', type: 'button', onclick: busy(async () => save(`${T.fileBase()}.json`, JSON.stringify(T.withoutCostco(await fullExport()), null, 1), 'application/json')) }, 'Export everything (.json)'), importButton(T), btn('Download a backup', backupDialog, 'btn-primary')))),
      { sub: `${size(s.total)} in all${s.disk ? `, ${size(s.disk.free)} free on this server` : ''}. Exports are Excel files.` }),
      card('How long data is kept', body(keep, p("Older prices, receipts and logs are deleted each night. Phones keep their own 8 weeks either way."))),
      card('Fix problems', h('div', {}, row('Ask phones to send everything again', s.resend?.at ? `Last asked ${ago(s.resend.at)}` : "If something a phone has isn't here", btn('Ask', () => act(() => ra('POST', 'data/resend', {})), 'btn-small')), row('Recount', 'If the sizes or spending look wrong', btn('Recount', () => act(() => ra('POST', 'data/recount', {})), 'btn-small')))),
      card('Delete data', body(p("You'll see exactly what goes first."), h('div', { class: 'actions' }, btn('Delete some…', () => deleteSome(T, s), 'btn-danger'), btn('Delete everything…', () => deleteAll(T), 'btn-danger')))),
    ];
  }
  function deleteSome(T, s) {
    const { dlg, body: b, foot, box } = modal('Delete some data', { form: true });
    const picks = ['prices', 'receipts', 'stats', 'logs', 'backups'].map((k) => {
      const id = uid('del');
      return h('label', { class: 'check', for: id }, h('input', { type: 'checkbox', id, name: 'kind', value: k }), ` ${T.KIND_NAME[k]} (${size(s.kinds[k]?.bytes ?? 0)})`);
    });
    const when = field("Only what's older than (leave empty for all of it)", 'before', { type: 'date', max: today() });
    const err = h('div');
    b.append(h('div', { class: 'checks stack' }, picks), when, err);
    foot.append(cancelButton(dlg), h('button', { class: 'btn btn-primary', type: 'submit' }, 'See what goes'));
    box.addEventListener('submit', async (e) => {
      e.preventDefault();
      const kinds = [...box.querySelectorAll('[name=kind]:checked')].map((i) => i.value);
      if (!kinds.length) return err.replaceChildren(message('error', 'Tick what to delete.'));
      const day = box.elements.before.value;
      const before = day ? new Date(`${day}T00:00:00`).toISOString() : undefined;
      try {
        const r = await ra('POST', 'data/delete', { kinds, before, dryRun: true });
        dlg.close();
        await check('Delete it?', `That deletes ${kinds.map((k) => `${num(r.counts[k])} ${T.KIND_NAME[k].toLowerCase()}`).join(', ')}${before ? ` from before ${new Date(before).toLocaleDateString('en-AU', { day: 'numeric', month: 'long', year: 'numeric' })}` : ''}. It can't be undone.`, { word: T.WORD, ok: 'Delete', danger: true, go: (f, connectPass) => ra('POST', 'data/delete', { kinds, before, typed: T.WORD, connectPass }) });
      } catch (ex) {
        err.replaceChildren(message('error', ex.message));
      }
    });
    dlg.showModal();
  }
  const deleteAll = (T) => check('Delete everything in Restock?', "Restock's household, every phone's place in it and all its data go. Phones keep what they have. The rest of Plenty Connect isn't touched. Download a backup first if you might want it back.", { word: T.WORD_ALL, ok: 'Delete everything', danger: true, go: (f, connectPass) => ra('POST', 'data/delete-everything', { typed: T.WORD_ALL, connectPass }) });
  function backupDialog() {
    const a = ui.newPassField('A passphrase for the file', 'passphrase');
    return doDialog('Download a backup', "Everything in Restock in one locked file. Keep its passphrase: the file can't be opened without it. A Restock server can open it too.", {
      fields: [a, passField('Type it again', 'again', { autocomplete: 'new-password' })], ok: 'Download',
      go: async (f, connectPass) => {
        const bad = a.check();
        if (bad) throw Object.assign(new Error(bad), { code: 'passphrase' });
        if (f.again.value !== f.passphrase.value) throw Object.assign(new Error("These don't match."), { code: 'again' });
        save(`restock-server-${today()}.rsb`, await (await raw('POST', 'backup', { passphrase: f.passphrase.value, connectPass })).blob());
      },
    });
  }
  function importButton(T) {
    const input = h('input', { type: 'file', class: 'sr', tabindex: '-1', 'aria-hidden': 'true', accept: '.json,.zip,application/json,application/zip' });
    const b = btn('Import a file', () => input.click());
    b.title = `A Restock export (.json), or its CSV files (.zip), up to ${T.IMPORT_LIMITS.fileMb} MB`;
    input.addEventListener('change', () => {
      const file = input.files?.[0];
      input.value = '';
      if (file) void importFile(T, file);
    });
    return h('span', {}, b, input);
  }
  /** Reads a file, counts what it would add, then (once said yes) adds it, a piece at a time. */
  async function importFile(T, file) {
    const { dlg, body: b, foot } = modal('Import a file');
    let stop = false;
    dlg.addEventListener('close', () => { stop = true; });
    const bar = h('progress', { max: 1, value: 0, 'aria-label': 'How far it is' });
    const line = h('p', { role: 'status' }, 'Reading the file…');
    b.append(p(file.name), line, bar);
    foot.append(btn('Cancel', () => { stop = true; dlg.close(); }));
    dlg.showModal();
    const send = async (path, d) => {
      for (let i = 0; ; i++) {
        try {
          return await ra('POST', path, d);
        } catch (e) {
          if (e.status !== 429 || i >= 5) throw e;
          await new Promise((r) => setTimeout(r, 15_000));
        }
      }
    };
    let s = T.firstImport();
    const step = (a) => { s = T.importReducer(s, a); };
    const end = (kind, text) => {
      line.replaceChildren();
      bar.remove();
      b.append(message(kind, text), h('ul', {}, T.problemLines(kind === 'error' && !s.done.prices ? s.check : s.done).map((t) => h('li', {}, t))));
      foot.replaceChildren(btn('Done', () => dlg.close(), 'btn-primary'));
    };
    try {
      if (file.size > T.IMPORT_LIMITS.fileMb * 1024 * 1024) throw new Error(`That file is too big (the most is ${T.IMPORT_LIMITS.fileMb} MB).`);
      step({ t: 'reading', file: file.name });
      const read = T.readImport(new Uint8Array(await file.arrayBuffer()), file.name);
      const chunks = T.chunksOf(read.products);
      step({ t: 'read', read, chunks: chunks.length });
      bar.max = Math.max(1, chunks.length);
      line.textContent = 'Checking what it would add. Nothing is added yet.';
      for (let i = 0; i < chunks.length; i++) {
        if (stop) return;
        step({ t: 'checked', at: i + 1, answer: await send('data/import/check', { products: chunks[i] }) });
        bar.value = i + 1;
      }
      step({ t: 'review' });
      if (s.check.products + s.check.prices === 0) return end('note', "There's nothing new in this file.");
      let id;
      const yes = await doDialog('Import this file?', `${T.dryRunLine(s.check)} Nothing here is replaced or deleted, and nothing goes on the shopping list or in the pantry.`, { ok: 'Import', go: async (f, connectPass) => { id = (await ra('POST', 'data/import/start', { connectPass })).import; } });
      if (!yes || stop) {
        if (id) await ra('POST', 'data/import/finish', { import: id, cancelled: true }).catch(() => {});
        return dlg.close();
      }
      for (const a of [{ t: 'continue' }, { t: 'pass', v: 'x' }, { t: 'start' }]) step(a);
      line.textContent = 'Importing. Keep this page open.';
      bar.value = 0;
      const stay = (e) => e.preventDefault();
      addEventListener('beforeunload', stay);
      let failed = null;
      for (let i = 0; i < chunks.length && !stop; i++) {
        try {
          step({ t: 'sent', at: i + 1, answer: await send('data/import/chunk', { import: id, n: i, products: chunks[i] }) });
          bar.value = i + 1;
        } catch (e) {
          failed = e.message;
          break;
        }
      }
      removeEventListener('beforeunload', stay);
      await ra('POST', 'data/import/finish', { import: id, cancelled: stop || !!failed }).catch(() => {});
      if (failed) end('error', `${failed} ${T.stoppedLine(s.done)}`);
      else end('good', stop ? T.stoppedLine(s.done) : T.doneLine(s.done));
      dlg.addEventListener('close', () => void rerender());
      if (stop) void rerender();
    } catch (e) {
      end('error', e.message);
    }
  }

  // ---------------------------------------------------------------- settings
  async function settingsTab() {
    const d = await ra('GET', 'settings');
    const put = (x) => act(() => ra('PUT', 'settings', x));
    const versions = [...new Set([d.lowestApp, d.minApp, d.version].filter(Boolean))].sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));
    const vid = uid('min');
    const min = h('select', { id: vid, 'aria-label': 'Oldest Restock that can join', onchange: (e) => put({ minApp: e.target.value }) }, versions.map((v) => h('option', { value: v, selected: v === d.minApp ? true : null }, v)));
    let zones = [];
    try { zones = Intl.supportedValuesOf('timeZone'); } catch { /* an older browser */ }
    const zone = h('select', { 'aria-label': 'Time zone', onchange: (e) => put({ timeZone: e.target.value || null }) }, h('option', { value: '' }, d.timeZoneSet ? "The server's own" : `The server's own (${d.timeZone})`), [...new Set([...zones, ...(d.timeZoneSet ? [d.timeZone] : [])])].map((z) => h('option', { value: z, selected: d.timeZoneSet && z === d.timeZone ? true : null }, z.replace(/_/g, ' '))));
    const bid = uid('beta');
    const tested = h('div');
    return [
      card('Household', h('div', {},
        row('Name', d.name, btn('Change', () => askDialog('Household name', 'Name', { value: d.name, save: async (name) => { await ra('PUT', 'settings', { name }); await rerender(); } }), 'btn-small')),
        row('Time zone', 'For activity times and the nightly tidy-up', zone),
        row('Oldest Restock that can join', 'Older phones are told to update before they sync again', min),
        d.beta === undefined ? null : h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: bid }, 'Extra shops and tabs'), h('span', { class: 'muted' }, d.betaInUse ? 'On, because the household uses them. To turn it off, remove them on a phone first.' : 'Custom tabs, and every shop besides Coles, Woolworths and Aldi, on every phone')), switchBtn(bid, d.beta, () => put({ beta: !d.beta }), { disabled: !!d.betaInUse })))),
      card('Addresses', h('div', {}, row('At home', d.home ?? 'Not set'), row('Away from home', d.away ?? 'Not set'),
        body(tested, h('div', { class: 'actions' }, btn('Test both', async () => {
          tested.replaceChildren(message('note', 'Testing…'));
          try {
            const r = await ra('POST', 'addresses/test', { ...(d.home ? { home: d.home } : {}), ...(d.away ? { away: d.away } : {}) });
            const good = (k) => r[k] === true;
            tested.replaceChildren(...[['home', 'Home'], ['away', 'Away']].filter(([k]) => d[k]).map(([k, t]) => message(good(k) ? 'good' : 'note', good(k) ? `${t} address answers` : `${t} address didn't answer the server`)));
          } catch (e) { tested.replaceChildren(message('error', e.message)); }
        }, '', { disabled: !d.home && !d.away ? true : null }), h('a', { class: 'btn', href: '#settings' }, 'Change in Settings')))), { sub: "Plenty Connect's own, shared with Restock." }),
      card('Security', h('div', {},
        row("Restock's passphrase", st.passphrase ? 'Locks the phone backups' : 'Not chosen yet. It locks the phone backups', h('div', { class: 'actions' }, st.passphrase ? btn('Forgot it?', () => setPassphrase("Phone backups already here were locked with the old one, so they can't be opened any more. Turn phone backups on again afterwards, and phones make new ones.", true), 'btn-small') : null, btn(st.passphrase ? 'Change' : 'Choose', () => setPassphrase(), 'btn-small'))),
        row('Recovery key', `Brings the household back if this server is lost.${d.recoverySaved ? '' : ' Not saved yet.'}`, btn('Show', showRecovery, 'btn-small'))), { sub: 'Signing in to this page, and who can, are in Plenty Connect\'s own People and Settings.' }),
      card('About', h('div', {}, row('Restock server', `Version ${st.version}, part of Plenty Connect. It updates with Plenty Connect.`), row('Server log', 'For a bug report. No household data in it.', btn('Download', () => act(async () => save(`restock-server-log-${today()}.txt`, (await ra('GET', 'server/log')).text, 'text/plain')), 'btn-small')))),
    ];
  }
  async function showRecovery() {
    let key = null;
    if (!await doDialog('Show the recovery key?', "Anyone with it can take over Restock's household. Make sure nobody is looking.", { ok: 'Show it', go: async (f, connectPass) => { const r = await ra('POST', 'recovery', { confirm: {}, connectPass }); key = r.recovery ?? r.key; } }) || !key) return;
    const { dlg, body: b, foot } = modal('Your recovery key');
    b.append(h('p', {}, 'Write it down or keep it in a password manager, away from this server.'), h('p', { class: 'link-text big-code' }, key));
    foot.append(btn('Save as a file', () => save('restock-recovery-key.txt', `Restock server recovery key\n${key}\n`, 'text/plain')), btn("I've saved it", async () => {
      await ra('POST', 'recovery', { saved: true }).catch(() => {});
      dlg.close();
      await rerender();
    }, 'btn-primary'));
    dlg.showModal();
  }

  // ---------------------------------------------------------------- Home Assistant
  async function haTab() {
    let d = await ra('GET', 'homeassistant');
    let lists = null;
    if (d.address && d.hasToken) lists = await ra('POST', 'homeassistant/test', {}).then((r) => (r.ok ? r.lists ?? [] : null)).catch(() => null);
    const out = h('div');
    const form = h('form', { class: 'card-body', novalidate: true }, h('div', { class: 'form' },
      field('Home Assistant address', 'address', { kind: 'address', value: d.address ?? '', placeholder: 'http://homeassistant.local:8123', hint: 'The address you open Home Assistant with.' }),
      field('Long-lived access token', 'token', { kind: 'secret', hint: d.hasToken ? 'One is saved. Leave empty to keep it.' : 'In Home Assistant: your profile → Security → Long-lived access tokens → Create token.' })), out,
    h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Test and save')));
    form.addEventListener('submit', async (e) => {
      e.preventDefault();
      clearErrors(form);
      const address = form.elements.address.value.trim();
      const token = form.elements.token.value.trim();
      if (!address) return fieldError(form.elements.address, 'Type the address you open Home Assistant with.');
      if (!token && !d.hasToken) return fieldError(form.elements.token, 'Paste a long-lived access token.');
      out.replaceChildren(message('note', 'Testing…'));
      try {
        const r = await ra('POST', 'homeassistant/test', { address, ...(token ? { token } : {}) });
        if (!r.ok) return out.replaceChildren(message('error', r.message ?? "It didn't answer."));
        const got = r.lists ?? [];
        const entity = got.some((l) => l.entity === d.entity) ? null : (got.find((l) => l.entity === 'todo.shopping_list') ?? got[0])?.entity;
        await ra('PUT', 'homeassistant', { address, ...(token ? { token } : {}), ...(entity ? { entity } : {}) });
        if (!got.length) return out.replaceChildren(message('note', 'Connected, but Home Assistant has no to-do lists. Add its Shopping list integration, then test again.'));
        await rerender();
      } catch (ex) {
        out.replaceChildren(message('error', ex.message));
      }
    });
    const tabs = d.tabs?.length ? d.tabs : [{ id: 'pantry', name: 'Pantry' }];
    const pairs = [{ entity: d.entity || 'todo.shopping_list', tab: d.tab ?? '' }, ...(d.more ?? [])].map((x) => ({ ...x }));
    const listBox = h('div', { class: 'card-body' });
    const draw = () => {
      const opt = (entity) => [...lists.map((l) => [l.entity, l.name ?? l.entity]), ...(lists.some((l) => l.entity === entity) ? [] : [[entity, entity]])];
      const sel = (label, value, options, set) => {
        const id = uid('hal');
        return h('label', { class: 'field', for: id }, label, h('select', { id, onchange: (e) => { set(e.target.value); draw(); } }, options.map(([v, t]) => h('option', { value: v, selected: v === value ? true : null }, t))));
      };
      const ents = pairs.map((x) => x.entity);
      const used = pairs.map((x) => x.tab).filter(Boolean);
      const problem = new Set(ents).size !== ents.length ? 'Pick each Home Assistant list once.' : new Set(used).size !== used.length ? 'Pick each tab once.' : pairs.slice(1).some((x) => !x.tab) ? 'Pick a tab for each list.' : null;
      const freeList = lists.find((l) => !ents.includes(l.entity));
      const freeTab = tabs.find((t) => !used.includes(t.id) && t.id !== 'pantry') ?? tabs.find((t) => !used.includes(t.id));
      listBox.replaceChildren(...pairs.map((x, i) => h('div', { class: 'form' }, sel(i ? `List ${i + 1}` : 'Home Assistant list', x.entity, opt(x.entity), (v) => { x.entity = v; }),
        sel('Goes with', x.tab, [...(i ? (x.tab ? [] : [['', 'Pick a tab']]) : [['', 'Sorted for you']]), ...tabs.map((t) => [t.id, i ? t.name : `${t.name} only`])], (v) => { x.tab = v; }),
        i ? btn('Remove', () => { pairs.splice(i, 1); draw(); }, 'btn-small btn-danger') : null)),
      p('Sorted for you: one list for everything, and something new goes to the tab it matches. Most people want this.'),
      ...(problem ? [message('note', problem)] : []),
      h('div', { class: 'actions' }, pairs.length < 7 && freeList ? (freeTab ? btn('Add another list', () => { pairs.push({ entity: freeList.entity, tab: freeTab.id }); draw(); }) : p('To pair another list, make a tab for it in Restock on a phone first.')) : null,
        btn(d.enabled ? 'Save' : 'Save and turn on', () => act(async () => {
          await ra('PUT', 'homeassistant', { entity: pairs[0].entity, tab: pairs[0].tab || null, more: pairs.slice(1), enabled: true });
          await ra('POST', 'homeassistant/sync', {});
        }), 'btn-primary', { disabled: problem ? true : null })));
    };
    if (lists) draw();
    else listBox.append(p("Connect first. Then Home Assistant's lists show here."));
    const sid = uid('has');
    return [card('1. Connect', form, { sub: "Puts Restock's shopping list in Home Assistant. Only items' names and ticks go across." }), card('2. Your lists', listBox),
      card('3. Syncing', h('div', {}, h('div', { class: 'setting' }, h('div', { class: 'grow' }, h('span', { class: 'name', id: sid }, 'Shopping list in Home Assistant'), h('span', { class: 'muted' }, d.lastError ? 'Not working' : d.lastAt ? `Synced ${ago(d.lastAt)}` : d.hasToken ? 'Not synced yet' : 'Not connected')),
        switchBtn(sid, d.enabled, () => act(() => ra('PUT', 'homeassistant', { enabled: !d.enabled })), { disabled: !d.enabled && (!d.hasToken || !lists) })),
      d.lastError || d.blocked ? body(message('note', d.lastError ?? d.blocked)) : null,
      body(d.phone && d.phoneName ? p(`Home Assistant was set up on ${d.phoneName}. The server runs it from here on.`) : null, h('div', { class: 'actions' }, btn('Sync now', () => act(() => ra('POST', 'homeassistant/sync', {})), '', { disabled: d.enabled ? null : true })))))];
  }

  // ---------------------------------------------------------------- moving
  function moveTab() {
    const fid = uid('rsb');
    const file = h('input', { type: 'file', id: fid, name: 'file', accept: '.rsb' });
    const out = h('div');
    const form = h('form', { class: 'card-body', novalidate: true },
      h('ol', { class: 'steps' }, h('li', {}, "On your Restock server's own page: Shop data → Download a backup."), h('li', {}, 'Choose that file here.'), h('li', {}, "Point the Restock server's web address at this server, so phones find it. They carry on without joining again. Then stop the old server.")),
      h('label', { class: 'field', for: fid }, 'Backup file (.rsb)', file), passField("The backup file's passphrase", 'passphrase'), out, h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', type: 'submit' }, 'Move in')));
    form.addEventListener('submit', async (e) => {
      e.preventDefault();
      clearErrors(form);
      if (!file.files[0]) return fieldError(file, 'Choose the backup file.');
      const pass = form.elements.passphrase.value;
      if (!pass) return fieldError(form.elements.passphrase, "Type the file's passphrase.");
      let r;
      const ok = await doDialog('Move in?', 'What Restock has on this server now is set aside, and the backup takes its place.', { ok: 'Move in', go: async (f, connectPass) => {
        out.replaceChildren(message('note', 'Sending the file…'));
        try {
          await raw('PUT', 'move', file.files[0], false);
          r = await api('POST', '/api/v1/web/restock/move', { passphrase: pass, connectPass });
        } finally { out.replaceChildren(); }
      } });
      if (!ok) return;
      await noticeDialog('Moved in', `${r.house ?? 'Your household'} is here, with ${plural(r.phones, 'phone')}.`);
      location.hash = 'restock';
    });
    return [card('Move from a Restock server', form),
      card('Nightly copies', st.copies.length ? st.copies.map((date) => row(new Date(`${date}T12:00:00Z`).toLocaleDateString('en-AU', { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' }).replace(',', ''), null, btn('Put back', () => check('Put Restock back to that day?', 'Anything newer on the server is set aside. Phones send what they have again.', { ok: 'Put back', danger: true, go: (f, connectPass) => api('POST', '/api/v1/web/restock/put-back', { date, connectPass }) }), 'btn-small'))) : h('p', { class: 'empty' }, 'None yet. One is made each night with the server backup.')),
      card('Move to a Restock server', body(p('Download a backup, then restore it on the Restock server (its Updates and moving page says how). Phones carry on if the address stays the same.'), h('div', { class: 'actions' }, btn('Download a backup', backupDialog))))];
  }
}
