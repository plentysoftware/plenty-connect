// Plenty Refuel's prices and chargers on the household's server (the Rust server only; the Node server stays 0.22.0,
// so these are skipped under `npm test`): an admin's server-wide keys (never given to phones), fetching on the
// schedule, changes-only history, the NSW budget, the phone's endpoints with ETags, the weekly charger list, Home
// Assistant's sensors, and none of it counted towards anyone's storage. Nothing here goes online: every state answers
// from saved sample answers (test/refuel/, the same ones Plenty Refuel's engine is tested with).
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { startServer, joinAs, sync } from './blackbox/lib.mjs';

const sample = (n) => readFileSync(new URL(`./refuel/${n}`, import.meta.url), 'utf8');
const KEY = { qld: 'made-up-qld-token-7f3a', nsw: 'made-up-nsw-key-41c2', secret: 'made-up-nsw-secret-9d0e', vic: 'made-up-vic-id-55aa', ocm: 'made-up-ocm-key-c0de' };
// 16 December 2026, noon in Brisbane (10 am in Perth: WA's tomorrow isn't out yet)
const NOON = Date.UTC(2026, 11, 16, 2, 0, 0);
const EMPTY_RSS = '<?xml version="1.0" encoding="UTF-8"?><rss version="2.0"><channel><title>FuelWatch</title></channel></rss>';
let qldPrices = sample('qld-prices.json');

const answer = (url, call) => {
  const u = new URL(url);
  const p = u.pathname;
  const auth = call.headers.authorization ?? '';
  if (u.host === 'fppdirectapi-prod.fuelpricesqld.com.au') {
    if (auth !== `FPDAPI SubscriberToken=${KEY.qld}`) return new Response('{}', { status: 401 });
    if (p.endsWith('/GetCountryFuelTypes')) return sample('qld-fuel-types.json');
    if (p.endsWith('/GetCountryBrands')) return sample('qld-brands.json');
    if (p.endsWith('/GetFullSiteDetails')) return sample('qld-sites.json');
    if (p.endsWith('/GetSitesPrices')) return qldPrices;
  }
  if (u.host === 'fppdirectapi-prod.safuelpricinginformation.com.au') return new Response('{}', { status: 401 });
  if (u.host === 'api.onegov.nsw.gov.au') {
    if (p.startsWith('/oauth/')) return auth.startsWith('Basic ') ? { access_token: 'made-up-access', expires_in: '43199' } : new Response('{}', { status: 401 });
    if (auth !== 'Bearer made-up-access' || call.headers.apikey !== KEY.nsw) return new Response('{}', { status: 401 });
    if (p.endsWith('/fuel/lovs')) return sample('nsw-lovs.json');
    if (p.endsWith('/fuel/prices') || p.endsWith('/fuel/prices/new')) return sample('nsw-prices.json');
  }
  if (u.host === 'www.fuelwatch.wa.gov.au') return u.searchParams.get('Product') === '1' && u.searchParams.get('Day') === 'today' ? sample('wa-u91-today.xml') : EMPTY_RSS;
  if (u.host === 'api.fuel.service.vic.gov.au') {
    if (call.headers['x-consumer-id'] !== KEY.vic) return new Response('{}', { status: 403 });
    if (p.endsWith('/fuel/reference-data/brands')) return { brands: [{ id: '7', name: 'Shell' }] };
    if (p.endsWith('/fuel/prices')) return sample('vic-prices.json');
  }
  if (u.host === 'overpass-api.de') return sample('osm-chargers.json');
  if (u.host === 'api.openchargemap.io') return call.headers['x-api-key'] === KEY.ocm ? sample('ocm-poi.json') : new Response('{}', { status: 403 });
  if (u.host === 'www.tmr.qld.gov.au') return sample('qld-gov-chargers.csv');
  if (u.host === 'opendata.transport.nsw.gov.au') {
    if (p.endsWith('package_show')) return { result: { resources: [{ format: 'CSV', url: 'https://opendata.transport.nsw.gov.au/made-up/ev-chargers.csv' }] } };
    return sample('nsw-gov-chargers.csv');
  }
  if (u.host === 'opendata.maps.vic.gov.au') return sample('vic-gov-chargers.json');
  if (u.host === 'ha.local:8123') return p === '/api/states' && call.method === 'GET' ? [] : {};
  return new Response('not here', { status: 404 });
};

let T;
let seen;
let has = false;
before(async () => {
  T = await startServer({ now: NOON });
  const p = await joinAs(T, 'Probe', { app: 'refuel' });
  has = ((await p.call('GET', '/api/v1/hello?app=refuel')).json.features ?? []).includes('refuel-prices');
  seen = await T.fakeWeb(answer);
});
after(async () => {
  if (T) await T.close();
});
const only = (name, fn) => test(name, async (t) => {
  if (!has) return t.skip('this server has no refuel-prices (the Node server stays 0.22.0)');
  return fn(t);
});
const fuelCalls = () => seen.filter((c) => !c.url.startsWith('http://ha.local'));
const row = (st, id) => st.states.find((s) => s.id === id);
const noKeys = (text, where) => {
  for (const k of Object.values(KEY)) assert.ok(!text.includes(k), `${where} has a key in it`);
};

only('hello lists both features; nothing is fetched until an admin turns a state on', async () => {
  const p = await joinAs(T, 'Rae', { app: 'refuel' });
  const hi = (await p.call('GET', '/api/v1/hello?app=refuel')).json;
  assert.ok(hi.features.includes('refuel-prices') && hi.features.includes('refuel-chargers'));
  await T.work();
  assert.equal(fuelCalls().length, 0, 'no state, no charger list, asked on its own');
  const src = (await p.call('GET', '/api/v1/refuel/sources')).json;
  assert.deepEqual(src.sources.map((s) => [s.id, s.status]), [['qld', 'not-set'], ['nsw', 'not-set'], ['wa', 'off'], ['sa', 'not-set'], ['vic', 'not-set'], ['nt', 'not-offered']]);
  assert.deepEqual(src.sources.find((s) => s.id === 'nsw').states, ['NSW', 'ACT', 'TAS']);
  assert.deepEqual((await p.call('GET', '/api/v1/refuel/stations?state=QLD')).json.stations, []);
  assert.equal((await p.call('GET', '/api/v1/refuel/stations?state=Narnia')).status, 400);
});

only('the web page has every state with its how-to in Refuel\'s own words, Victoria and the NT saying their limits', async () => {
  const st = (await T.web('GET', '/api/v1/web/refuel')).json;
  assert.deepEqual(st.states.map((s) => s.id), ['qld', 'nsw', 'wa', 'sa', 'vic', 'nt']);
  const qld = row(st, 'qld');
  assert.equal(qld.steps.length, 5);
  assert.match(qld.steps[0], /fuelpricesqld\.com\.au/);
  assert.equal(qld.signup, 'https://www.fuelpricesqld.com.au/');
  assert.deepEqual(qld.fields.map((f) => f.name), ['key']);
  assert.deepEqual(row(st, 'nsw').fields.map((f) => f.label), ['API Key', 'API Secret']);
  assert.match(row(st, 'vic').line, /Yesterday's prices/);
  assert.match(row(st, 'vic').outline.join(' '), /at least 24 hours/);
  assert.match(row(st, 'nt').line, /doesn't share prices with apps/);
  assert.equal(row(st, 'nt').fields.length, 0);
  assert.equal(st.interval, 15);
  assert.equal(st.historyMonths, 12);
  assert.equal(st.nsw.target, 2400);
});

only('an admin sets Queensland\'s token: fetched straight away, live for phones, and the token never leaves the server', async () => {
  const r = await T.web('PUT', '/api/v1/web/refuel/states/qld', { key: ` ${KEY.qld} ` });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  const qld = row(r.json, 'qld');
  assert.equal(qld.status, 'live', JSON.stringify(qld));
  assert.equal(qld.set, true);
  assert.equal(qld.stations, 2, 'the site without a position is left out');
  noKeys(JSON.stringify(r.json), 'the web page');
  const asked = fuelCalls().filter((c) => c.url.includes('fuelpricesqld'));
  assert.equal(asked.length, 4, 'fuel ids, brands, sites, prices');
  for (const c of asked) assert.ok(!c.url.includes(KEY.qld), 'the token goes in a header, never the address');

  const p = await joinAs(T, 'Quinn', { app: 'refuel' });
  const src = await p.call('GET', '/api/v1/refuel/sources');
  noKeys(JSON.stringify(src.json), 'the phone\'s sources');
  const q = src.json.sources.find((s) => s.id === 'qld');
  assert.equal(q.status, 'live');
  assert.equal(q.has, true);
  assert.equal(q.every, 15);
  const sts = await p.call('GET', '/api/v1/refuel/stations?state=qld');
  assert.equal(sts.status, 200);
  assert.deepEqual(sts.json.stations.map((s) => s.id).sort(), ['qld:61401234', 'qld:61402222']);
  const tag = sts.headers.get('etag');
  assert.ok(tag, 'an ETag');
  assert.equal((await p.call('GET', '/api/v1/refuel/stations?state=QLD', undefined, { headers: { 'If-None-Match': tag } })).status, 304);
  const pr = (await p.call('GET', '/api/v1/refuel/prices?state=QLD')).json;
  assert.ok(pr.prices.some((x) => x.station === 'qld:61401234' && x.fuel === 'u91' && x.price === 1969 && !x.out), JSON.stringify(pr.prices));
  assert.ok(pr.prices.some((x) => x.station === 'qld:61402222' && x.fuel === 'u91' && x.out), 'out of stock (9999)');
  assert.equal((await p.call('GET', `/api/v1/refuel/prices?state=QLD&since=${pr.now}`)).json.prices.length, 0, 'nothing new since');
});

only('a key a state refuses says so plainly; taking it off goes back to "Add a key"', async () => {
  const r = (await T.web('PUT', '/api/v1/web/refuel/states/sa', { key: 'made-up-wrong' })).json;
  assert.equal(row(r, 'sa').status, 'error');
  assert.match(row(r, 'sa').error, /didn't accept the key/);
  const off = (await T.web('PUT', '/api/v1/web/refuel/states/sa', { key: '' })).json;
  assert.equal(row(off, 'sa').status, 'not-set');
  assert.equal((await T.web('PUT', '/api/v1/web/refuel/states/sa', { key: 'x'.repeat(400) })).status, 400);
  assert.equal((await T.web('PUT', '/api/v1/web/refuel/states/nt', { key: 'x' })).status, 400, 'the NT offers nothing to set');
});

only('NSW needs its key and secret; its calls are counted against the month (ACT and Tasmania come with it)', async () => {
  assert.equal((await T.web('PUT', '/api/v1/web/refuel/states/nsw', { key: KEY.nsw })).status, 400);
  const r = (await T.web('PUT', '/api/v1/web/refuel/states/nsw', { key: KEY.nsw, secret: KEY.secret })).json;
  assert.equal(row(r, 'nsw').status, 'live', JSON.stringify(row(r, 'nsw')));
  assert.equal(r.nsw.used, 3, 'a token, the station list and the prices');
  noKeys(JSON.stringify(r), 'the web page');
  const p = await joinAs(T, 'Nina', { app: 'refuel' });
  const tas = (await p.call('GET', '/api/v1/refuel/stations?state=TAS')).json.stations;
  assert.deepEqual(tas.map((s) => s.id), ['nsw:TAS-1001']);
  const nsw = (await p.call('GET', '/api/v1/refuel/prices?state=NSW')).json.prices;
  assert.ok(nsw.some((x) => x.station === 'nsw:NSW-1001' && x.fuel === 'u95'), JSON.stringify(nsw));
});

only('WA needs no key but waits for an admin; Victoria\'s prices are yesterday\'s', async () => {
  const wa = (await T.web('PUT', '/api/v1/web/refuel/states/wa', { on: true })).json;
  assert.equal(row(wa, 'wa').status, 'live');
  const vic = (await T.web('PUT', '/api/v1/web/refuel/states/vic', { key: KEY.vic })).json;
  assert.equal(row(vic, 'vic').status, 'live', JSON.stringify(row(vic, 'vic')));
  const p = await joinAs(T, 'Wes', { app: 'refuel' });
  const waPrices = (await p.call('GET', '/api/v1/refuel/prices?state=WA')).json.prices;
  assert.ok(waPrices.length > 0 && waPrices.every((x) => x.day === 'today'), 'tomorrow\'s aren\'t out at 10 am in Perth');
  assert.ok(!fuelCalls().some((c) => c.url.includes('Day=tomorrow')));
  const vp = (await p.call('GET', '/api/v1/refuel/prices?state=VIC')).json.prices;
  assert.ok(vp.length > 0 && vp.every((x) => x.day === 'yesterday'), JSON.stringify(vp));
  noKeys(JSON.stringify((await p.call('GET', '/api/v1/refuel/sources')).json), 'the phone\'s sources');
});

only('on the schedule: Queensland every 15 minutes (its sites once a day), WA and Victoria once a day; history keeps changes only', async () => {
  const p = await joinAs(T, 'Hal', { app: 'refuel' });
  const before = (await p.call('GET', '/api/v1/refuel/prices?state=QLD')).json.now;
  const count = (part) => fuelCalls().filter((c) => c.url.includes(part)).length;
  const [prices0, sites0, wa0, vic0] = [count('GetSitesPrices'), count('GetFullSiteDetails'), count('fuelWatchRSS'), count('/fuel/prices') - count('FuelPriceCheck')];
  await T.advance(5 * 60_000);
  await T.work();
  assert.equal(count('GetSitesPrices'), prices0, 'not due yet');
  qldPrices = qldPrices.replace('"TransactionDateUtc":"2026-12-16T01:55:00","Price":1969', '"TransactionDateUtc":"2026-12-16T02:10:00","Price":1949');
  await T.advance(11 * 60_000);
  await T.work();
  assert.equal(count('GetSitesPrices'), prices0 + 1);
  assert.equal(count('GetFullSiteDetails'), sites0, 'sites once a day');
  assert.equal(count('fuelWatchRSS'), wa0, 'WA once a day');
  assert.equal(count('/fuel/prices') - count('FuelPriceCheck'), vic0, 'Victoria once a day');
  const changed = (await p.call('GET', `/api/v1/refuel/prices?state=QLD&since=${before}`)).json.prices;
  assert.deepEqual(changed.map((x) => [x.station, x.fuel, x.price]), [['qld:61401234', 'u91', 1949]]);
  const h = (await p.call('GET', '/api/v1/refuel/history?station=qld:61401234&fuel=u91&days=30')).json;
  assert.deepEqual(h.changes.map((c) => c.price), [1969, 1949]);
  await T.advance(16 * 60_000);
  await T.work();
  const again = (await p.call('GET', '/api/v1/refuel/history?station=qld:61401234&fuel=u91&days=30')).json;
  assert.equal(again.changes.length, 2, 'the same price isn\'t kept again');
  const area = await p.call('GET', '/api/v1/refuel/area?lat=-19.25&lon=146.74&km=5&fuel=u91&days=2');
  assert.equal(area.status, 200, JSON.stringify(area.json));
  const today = area.json.days.at(-1);
  assert.equal(today.date, '2026-12-16');
  assert.equal(today.low, 1949);
  assert.equal(today.cheapest.id, 'qld:61401234');
  assert.equal(today.cheapest.name, 'Puma Bohle Plains');
  assert.equal((await p.call('GET', '/api/v1/refuel/area?lat=51.5&lon=0&fuel=u91')).status, 400, 'only Australia');
  assert.equal((await p.call('GET', '/api/v1/refuel/history?station=qld:61401234&fuel=petrol')).status, 400);
});

only('an admin picks the interval and how long history is kept (0: until deleted)', async () => {
  assert.equal((await T.web('PATCH', '/api/v1/web/refuel', { interval: 20 })).status, 400);
  assert.equal((await T.web('PATCH', '/api/v1/web/refuel', { historyMonths: 121 })).status, 400);
  const r = (await T.web('PATCH', '/api/v1/web/refuel', { interval: 30, historyMonths: 0 })).json;
  assert.equal(r.interval, 30);
  assert.equal(r.historyMonths, 0);
  assert.equal(row(r, 'qld').every, 30);
  assert.equal(row(r, 'wa').every, 24 * 60);
  await T.web('PATCH', '/api/v1/web/refuel', { interval: 15, historyMonths: 12 });
});

only('chargers: every open list merged once a week, by state, with an ETag; the Open Charge Map key stays on the server', async () => {
  const set = await T.web('PATCH', '/api/v1/web/refuel', { chargers: { on: true, ocmKey: KEY.ocm } });
  assert.equal(set.status, 200, JSON.stringify(set.json));
  assert.equal(set.json.chargers.ocmKeySet, true);
  noKeys(JSON.stringify(set.json), 'the web page');
  const r = (await T.web('POST', '/api/v1/web/refuel/refresh', { chargers: true })).json;
  assert.ok(r.chargers.lastOk, JSON.stringify(r.chargers));
  assert.ok(r.chargers.count > 0);
  for (const s of ['osm', 'ocm', 'gov']) assert.ok(r.chargers.sources[s]?.count > 0, `${s}: ${JSON.stringify(r.chargers.sources)}`);
  const overpass = fuelCalls().filter((c) => c.url.startsWith('https://overpass-api.de/'));
  assert.equal(overpass.length, 1, 'the whole country in one query, not square by square');
  assert.ok(decodeURIComponent(overpass[0].url).includes('ISO3166-1'));
  const p = await joinAs(T, 'Eve', { app: 'refuel' });
  const qld = await p.call('GET', '/api/v1/refuel/chargers?state=QLD');
  assert.equal(qld.status, 200);
  assert.ok(qld.json.chargers.length > 0, JSON.stringify(qld.json));
  assert.ok(qld.json.chargers.every((c) => Array.isArray(c.sources) && c.sources.length > 0), 'each says where it came from');
  const tag = qld.headers.get('etag');
  assert.equal((await p.call('GET', '/api/v1/refuel/chargers?state=QLD', undefined, { headers: { 'If-None-Match': tag } })).status, 304);
  const calls = fuelCalls().length;
  await T.advance(60 * 60_000);
  await T.work();
  assert.equal(fuelCalls().filter((c) => c.url.startsWith('https://overpass-api.de/')).length, 1, 'once a week');
  assert.ok(fuelCalls().length >= calls);
});

only('Home Assistant sensors: only when an admin ticks them, only for places their people allow', async () => {
  assert.equal((await T.web('PUT', '/api/v1/web/ha', { url: 'http://ha.local:8123', token: 'made-up-ha' })).status, 200);
  const a = await joinAs(T, 'Hana', { app: 'refuel' });
  const b = await joinAs(T, 'Nell', { app: 'refuel' });
  const place = (label, ha) => ({ kind: 'place', type: 'place', name: label === 'home' ? 'Home' : 'Work', label, lat: -19.25, lon: 146.744, ha });
  assert.equal((await sync(a, { c: 'refuel', id: `${a.person}.place.home`, base: 0, data: place('home', true) })).ok, true);
  assert.equal((await sync(b, { c: 'refuel', id: `${b.person}.place.home`, base: 0, data: place('home', false) })).ok, true);
  const sensorCalls = () => seen.filter((c) => c.url.startsWith('http://ha.local:8123/api/states/sensor.plenty_refuel_'));
  await T.web('POST', '/api/v1/web/refuel/refresh', {});
  assert.equal(sensorCalls().length, 0, 'not ticked yet');
  const r = await T.web('PATCH', '/api/v1/web/refuel', { ha: { on: true, fuels: ['u91', 'diesel'], km: 5 } });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.ha.linked, true);
  await T.web('POST', '/api/v1/web/refuel/refresh', {});
  const sent = sensorCalls();
  assert.deepEqual([...new Set(sent.map((c) => new URL(c.url).pathname))].sort(), ['/api/states/sensor.plenty_refuel_hana_home_diesel_cheapest', '/api/states/sensor.plenty_refuel_hana_home_u91_cheapest']);
  const u91 = JSON.parse(sent.find((c) => c.url.endsWith('_u91_cheapest')).body.toString());
  assert.equal(u91.state, '194.9');
  assert.equal(u91.attributes.station, 'Puma Bohle Plains');
  assert.equal(u91.attributes.unit_of_measurement, 'c/L');
  const n = sensorCalls().length;
  await T.advance(60_000);
  await T.work();
  assert.equal(sensorCalls().length, n, 'nothing changed, nothing sent');
});

only('price and charger data are the server\'s, not anyone\'s storage', async () => {
  const users = (await T.web('GET', '/api/v1/web/users')).json;
  const list = users.users ?? users.people ?? [];
  const admin = list.find((x) => x.id === T.adminId);
  assert.ok(admin, JSON.stringify(Object.keys(users)));
  assert.equal(admin.storage?.used ?? 0, 0, 'the admin who set every key keeps nothing of it');
  assert.ok((await T.dataList()).includes('refuel.db'), 'its own file in the data folder');
});
