// 1.3.0: last week's specials don't count once the shop's sale week has changed (Restock's staleSpecials.ts).
// Coles and Woolworths: the week runs Wednesday to Tuesday; from the 4 am check on Wednesday a special found in an
// earlier week stops counting. Aldi: 7 days from when it was found. Everywhere else: no rule here. The full (shelf)
// price is used instead; full prices and history are never dropped. The server's clock is its TZ (zone.mjs).

import { partsIn, wallTime } from '../zone.mjs';

const HOUR = 3_600_000;
const CHANGEOVER = 4 * HOUR;
const ALDI = 7 * 24 * HOUR;

/** Midnight starting the Wednesday-to-Tuesday week `ms` is in, in `zone`. */
export function weekStart(ms, zone) {
  const p = partsIn(ms, zone);
  const back = (p.wd + 7 - 3) % 7;
  return wallTime(zone, p.y, p.m, p.d - back, 0);
}

/** The earliest a special at `chain` can have been found and still count at `now`; null: no rule. */
export function specialsCountFrom(chain, now, zone) {
  if (chain === 'aldi') return now - ALDI;
  if (chain !== 'coles' && chain !== 'woolworths') return null;
  const week = weekStart(now, zone);
  return now < week + CHANGEOVER ? weekStart(week - HOUR, zone) : week;
}

export function specialStillGood(chain, foundAt, now, zone) {
  const t = typeof foundAt === 'number' ? foundAt : Date.parse(foundAt);
  if (!Number.isFinite(t)) return false;
  const from = specialsCountFrom(chain, now, zone);
  return from === null || t >= from;
}

/** A prices row ({ price, was_price, is_special, member_only, promo? }) that is a special of any kind. */
export const anySpecial = (r) =>
  !!Number(r.is_special) || !!Number(r.member_only) || !!(r.promo && String(r.promo).trim()) || (r.was_price !== null && r.was_price !== undefined && Number(r.was_price) > Number(r.price) + 0.004);

/**
 * The row to count at `now` for a product at `chain`: the newest one, unless it's a special from an earlier sale
 * week; then its full price ({ ...row, price: full, is_special: 0, hidSpecial: true }), where `before()` gives
 * the newest full price seen before it when the row has no "was" price. Null when no full price is known.
 */
export function freshRow(row, chain, now, zone, before = () => null) {
  if (!row || !anySpecial(row) || specialStillGood(chain, row.date, now, zone)) return row;
  const was = row.was_price === null || row.was_price === undefined ? null : Number(row.was_price);
  const full = was !== null && was > Number(row.price) + 0.004 ? was : before();
  if (full === null || full === undefined) return null;
  return { ...row, price: full, was_price: null, is_special: 0, member_only: 0, hidSpecial: true };
}
