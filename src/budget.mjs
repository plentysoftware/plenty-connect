// Plenty Budget (0.20.3): the `budget` collection. Budget keeps accounts, entries, categories, plans, bills, goals and
// the items read off receipts here, always private to the person. Records say what they are in `data._kind`, and
// their ids are "<kind>.<local id>" (txn.t_9f2c..., account.a_spending). Budget's starter accounts and categories
// have the same local id for everyone, so the server keeps each record under "<person id>.<id>" (the way Weather's
// are) and takes the person's id off again on the way out: ids are unique per person, not across the server.
//
// All money is a whole number of cents. Never a receipt picture: `image`, `hash` and `text` are refused on a receipt.

/** What a record can be (`data._kind`). */
export const BUDGET_KINDS = ['account', 'category', 'txn', 'plan', 'bill', 'goal', 'receipt'];
/** The most cents anything can hold (9,999,999,999,999 = about 100 billion dollars). */
export const BUDGET_CENTS_MAX = 9_999_999_999_999;
/** One record, as JSON, and one text field in it. */
export const BUDGET_RECORD_MAX = 16 * 1024;
export const BUDGET_TEXT_MAX = 200;
export const BUDGET_ITEMS_MAX = 200;
/** The id a phone sends: 115 at most, so the person's id in front (13) still fits the server's 128. */
export const BUDGET_ID = /^[A-Za-z0-9_.:-]{1,115}$/;
const PERSON_PREFIX = /^per_[A-Za-z0-9_-]{8}\./;
/** Fields that hold money, by kind (items on a receipt are checked too). */
const CENTS = { account: ['startCents'], txn: ['cents'], plan: ['cents', 'typedSpent'], bill: ['cents'], goal: ['targetCents', 'savedCents'], receipt: ['totalCents'] };
/** What a receipt never carries: Budget doesn't keep the photo. */
const PICTURE_KEYS = ['image', 'hash', 'text'];

/** The id a record is kept under on the server. */
export const budgetKey = (person, id) => `${person}.${id}`;
/** The id the phone knows it by (the person's id taken off). */
export const budgetAppId = (id) => String(id).replace(PERSON_PREFIX, '');

const cents = (v) => Number.isSafeInteger(v) && v >= 0 && v <= BUDGET_CENTS_MAX;
const tooLong = (v, depth = 0) => {
  if (typeof v === 'string') return v.length > BUDGET_TEXT_MAX;
  if (depth > 4 || v == null || typeof v !== 'object') return false;
  return Object.values(v).some((x) => tooLong(x, depth + 1));
};

/**
 * What's wrong with a Budget record, as the answer the server gives ({ error, message }), or null when it's fine.
 * [id] is the id the phone sent (without the person's id in front).
 */
export function budgetProblem(id, data) {
  if (!data || typeof data !== 'object' || Array.isArray(data)) return { error: 'no-data', message: 'Send the record as an object.' };
  const kind = data._kind;
  if (!BUDGET_KINDS.includes(kind)) return { error: 'bad', message: 'That Budget record doesn\'t say what it is (_kind).' };
  if (!id.startsWith(`${kind}.`)) return { error: 'bad', message: `A Budget ${kind}'s id starts with "${kind}.".` };
  if (kind === 'receipt') {
    if (PICTURE_KEYS.some((k) => Object.hasOwn(data, k))) return { error: 'bad', message: 'Budget doesn\'t keep receipt pictures, or what was read off them: only the shop, date, total and items.' };
    if (Array.isArray(data.items) && data.items.length > BUDGET_ITEMS_MAX) return { error: 'too-big', message: `A receipt can have up to ${BUDGET_ITEMS_MAX} items.` };
    for (const it of Array.isArray(data.items) ? data.items : []) {
      if (!it || typeof it !== 'object' || PICTURE_KEYS.some((k) => Object.hasOwn(it, k))) return { error: 'bad', message: 'Each receipt item is just a name, an amount, a category and an account.' };
      if (it.cents != null && !cents(it.cents)) return { error: 'bad', message: 'Money is a whole number of cents, from 0 up to 9,999,999,999,999.' };
    }
  }
  for (const k of CENTS[kind] ?? []) {
    if (data[k] == null && k === 'typedSpent') continue;
    if (Object.hasOwn(data, k) && !cents(data[k])) return { error: 'bad', message: 'Money is a whole number of cents, from 0 up to 9,999,999,999,999.' };
  }
  if (tooLong(data)) return { error: 'too-big', message: `Text in Budget can be up to ${BUDGET_TEXT_MAX} letters.` };
  if (Buffer.byteLength(JSON.stringify(data)) > BUDGET_RECORD_MAX) return { error: 'too-big', message: 'That Budget record is too big to keep (the most is 16 KB for one).' };
  return null;
}

/** A Budget record in words for the web page, never its amounts or notes: names of accounts, goals and bills only. */
export function budgetLabel(d) {
  const name = (v) => String(v ?? '').slice(0, 120);
  switch (d?._kind) {
    case 'account': return `Account: ${name(d.name)}`;
    case 'goal': return `Goal: ${name(d.name)}`;
    case 'bill': return `Bill: ${name(d.title)}`;
    case 'category': return `Category: ${name(d.name)}`;
    case 'receipt': return 'Receipt';
    case 'plan': return 'Budget plan';
    case 'txn': return 'Entry';
    default: return 'Budget';
  }
}
