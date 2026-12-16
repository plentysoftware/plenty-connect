// Which Plenty apps this household syncs (0.21.0). Each app is on, off, or not decided yet (0.30.0): anyone's phone
// switches an undecided app on the first time it syncs it, and an admin can turn it off (it then stays off until an
// admin turns it on). Apps left unticked at setup are undecided. Plenty Connect itself is always on. An app that's off
// can't send or fetch anything; what it sent before stays here.

/** key, its name, the app keys phones use for it, and the kinds of data it keeps. In the order the menu shows them. */
export const APPS = [
  { key: 'calendar', name: 'Calendar', apps: ['calendar'], colls: ['calendars', 'events'], syncs: 'calendars and events' },
  { key: 'notes', name: 'Notes', apps: ['notes'], colls: ['notes'], syncs: 'notes and their files' },
  { key: 'todo', name: 'To Do', apps: ['todo'], colls: ['todo'], syncs: 'to-do and shopping lists' },
  { key: 'talk', name: 'Talk', apps: ['talk', 'phone', 'messages', 'contacts'], colls: ['contacts', 'calls', 'messages'], syncs: 'contacts, calls and messages' },
  { key: 'restock', name: 'Restock', apps: ['restock'], colls: [], syncs: 'the shopping list, pantry and prices your household finds' },
  { key: 'recipes', name: 'Recipes', apps: ['recipes'], colls: ['recipes', 'mealplan'], syncs: 'recipes and the meal plan' },
  { key: 'wallet', name: 'Wallet', apps: ['wallet'], colls: ['wallet'], syncs: 'cards, passes and tickets' },
  { key: 'budget', name: 'Budget', apps: ['budget'], colls: ['budget'], syncs: 'accounts, entries, plans, bills and goals' },
  { key: 'pricetracker', name: 'Price Tracker', apps: ['pricetracker'], colls: ['pricetracker'], syncs: 'what you watch, its price history and settings' },
  { key: 'music', name: 'Music', apps: ['music'], colls: [], syncs: 'song finds, requests and speakers' },
  { key: 'maps', name: 'Maps', apps: ['maps'], colls: ['places', 'tracks'], syncs: 'saved places, tracks and map files' },
  { key: 'plants', name: 'Plants', apps: ['plants'], colls: ['planthomes', 'plants'], syncs: 'plants, homes and care journals' },
  { key: 'clock', name: 'Clock', apps: ['clock'], colls: ['alarms'], syncs: 'alarms, timers and world clocks' },
  { key: 'recorder', name: 'Voice Recorder', apps: ['recorder'], colls: ['recordings'], syncs: 'recordings and transcripts' },
  { key: 'warranty', name: 'Warranty', apps: ['warranty'], colls: ['warranties'], syncs: 'warranties, receipts and claims' },
  { key: 'weather', name: 'Weather', apps: ['weather'], colls: ['weather'], syncs: 'your places and settings' },
  { key: 'mail', name: 'Mail', apps: ['mail'], colls: ['mailsettings'], syncs: 'a locked backup of mail settings, never mail' },
  { key: 'files', name: 'Files', apps: ['files'], colls: [], syncs: 'settings, and files people send each other' },
  { key: 'gallery', name: 'Gallery', apps: ['gallery'], colls: ['photoshares'], syncs: 'settings, and photos people send each other' },
  // 0.32.0: Little Joey (a baby tracker, two parents sharing live; daycare as log only)
  { key: 'littlejoey', name: 'Little Joey', apps: ['littlejoey'], colls: ['littlejoey'], syncs: 'children, entries, timers and family notes' },
];
const BY_APP = new Map(APPS.flatMap((a) => a.apps.map((k) => [k, a])));
export const appOf = (key) => APPS.find((a) => a.key === key) ?? null;
/** The entry for a phone's app key or whole id (org.plentysoftware.notes.debug), or null for one the list doesn't have. */
/** What a phone is told when an admin has turned its app off (0.30.0). */
export const offWords = (name) => `Can't sync ${name}. Your admin has turned it off on this server. Ask them to turn it on. Nothing on this phone is lost.`;
export const entryFor = (app) => BY_APP.get(String(app ?? '').replace(/^org\.plentysoftware\./, '').replace(/\.debug$/, '')) ?? null;

export function makeApps(S) {
  const map = () => S.house()?.apps ?? null;
  const isOn = (key) => map()?.[key] === true;
  /** A server from before 0.21.0: what phones already sync (or have sent) stays on, so an update stops nothing. */
  const migrate = () => {
    const h = S.house();
    if (!h || h.apps) return;
    const used = new Set(S.devices().map((d) => entryFor(d.app)?.key).filter(Boolean));
    const kept = new Set(S.counts().filter((r) => r.n > 0).map((r) => r.coll));
    h.apps = {};
    for (const a of APPS) if (used.has(a.key) || a.colls.some((c) => kept.has(c))) h.apps[a.key] = true;
    S.setHouse(h);
  };
  const set = (key, on) => {
    const h = S.house();
    h.apps = { ...(h.apps ?? {}), [key]: !!on };
    S.setHouse(h);
  };
  /** On (true), off (false: an admin turned it off) or not decided yet (undefined). */
  const state = (key) => map()?.[key];
  /**
   * Whether a phone's app may sync. Plenty Connect and apps this list doesn't have always may. An app nobody has
   * decided on is switched on by this, its first sync (0.30.0), and the audit log says which device did it.
   */
  const allowed = (app, device) => {
    const e = entryFor(app);
    if (!e || map() == null) return true;
    const st = state(e.key);
    if (st === true) return true;
    if (st === false) return false;
    set(e.key, true);
    S.note('app-on', { app: e.key, device: device ?? null, first: true });
    return true;
  };
  const wanted = new Map(); // app key -> { name, at }: the last phone told that its app is off (until the next start)
  const ask = (app, name, at) => {
    const e = entryFor(app);
    if (e) wanted.set(e.key, { name, at });
  };
  return { isOn, state, set, migrate, allowed, ask, wanted: (key) => wanted.get(key) ?? null, forget: (key) => wanted.delete(key) };
}
