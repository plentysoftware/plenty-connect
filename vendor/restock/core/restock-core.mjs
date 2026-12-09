// src/lib/units.ts
var NUM = "(\\d+(?:\\.\\d+)?|\\.\\d+)";
var MASS_VOL = "(kg|g|ml|l)";
function toBase$1(amount, unit) {
	switch (unit) {
		case "kg": return {
			qty: amount * 1e3,
			unit: "g"
		};
		case "g": return {
			qty: amount,
			unit: "g"
		};
		case "l": return {
			qty: amount * 1e3,
			unit: "ml"
		};
		default: return {
			qty: amount,
			unit: "ml"
		};
	}
}
function parseParts(input) {
	if (!input) return void 0;
	const s = input.toLowerCase().replace(/(\d),(?=\d{3}(?!\d))/g, "$1").replace(/litres?|liters?/g, "l").replace(/millilitres?|milliliters?/g, "ml").replace(/kilograms?|kilos?/g, "kg").replace(/grams?/g, "g").replace(/×/g, "x");
	let m = s.match(new RegExp(`(\\d+)\\s*x\\s*${NUM}\\s*${MASS_VOL}\\b`));
	if (m) {
		const base = toBase$1(parseFloat(m[2]), m[3]);
		return {
			qty: base.qty * parseInt(m[1], 10),
			unit: base.unit,
			kind: "multi",
			count: parseInt(m[1], 10)
		};
	}
	m = s.match(new RegExp(`${NUM}\\s*${MASS_VOL}\\s*x\\s*(\\d+)\\b`));
	if (m) {
		const base = toBase$1(parseFloat(m[1]), m[2]);
		return {
			qty: base.qty * parseInt(m[3], 10),
			unit: base.unit,
			kind: "multi",
			count: parseInt(m[3], 10)
		};
	}
	m = s.match(new RegExp(`${NUM}\\s*${MASS_VOL}\\b`));
	if (m) return {
		...toBase$1(parseFloat(m[1]), m[2]),
		kind: "single"
	};
	m = s.match(/(\d+)\s*(packs?|pk|cans?|bottles?|sheets?|rolls?|ea|each|count|ct|tablets?|tabs|capsules?|pods?|bags?|pieces?|pce|wipes?)\b/);
	if (m) return {
		qty: parseInt(m[1], 10),
		unit: "ea",
		kind: "count",
		word: m[2]
	};
	if (/\b(each|ea)\b/.test(s)) return {
		qty: 1,
		unit: "ea",
		kind: "each"
	};
}
/** Counts that are packs of something, not sheets, rolls or tablets. */
var PACK_WORD = /^(packs?|pk|cans?|bottles?)$/;
/** "24 Pack", "30 cans" or "6pk" anywhere in a name: how many in the pack (more than one). */
function packCountIn(name) {
	const m = name?.toLowerCase().match(/(\d+)\s*(packs?|pk|cans?|bottles?)\b/);
	const n = m ? parseInt(m[1], 10) : 0;
	return n > 1 ? n : void 0;
}
/**
* Is a measure in the name the size of each one in the pack, rather than the whole pack?
* Drinks are almost always labelled per can or bottle ("30 Pack" … "375ml"), so millilitres
* count as each up to 600 ml, or when the whole pack would be under 100 ml a piece. Weights
* are usually the whole pack ("18 Pack" … "342g"), so only when that would be under 15 g a piece.
*/
function measureIsEach(measure, count) {
	if (measure.unit === "ml") return measure.qty <= 600 || measure.qty / count < 100;
	if (measure.unit === "g") return measure.qty / count < 15;
	return false;
}
/**
* The size of a product from both its size and its name, so packs compare by the litre or
* kilo at every store. Coles sells cans as size "30 Pack" named "… Cans Multipack 375ml", and
* Woolworths as "375mL x 30 pack": both are 11.25 litres. Mirrored in Deals.java.
*/
function packSize(size, name) {
	const s = parseParts(size);
	const n = parseParts(name);
	if (s?.kind === "count" && s.qty > 1 && PACK_WORD.test(s.word ?? "") && n && n.unit !== "ea") {
		if (n.kind === "multi") return {
			qty: n.qty,
			unit: n.unit,
			count: n.count
		};
		if (n.kind === "single") return measureIsEach(n, s.qty) ? {
			qty: n.qty * s.qty,
			unit: n.unit,
			count: s.qty
		} : {
			qty: n.qty,
			unit: n.unit,
			count: s.qty
		};
	}
	if (s?.kind === "single" && n?.kind === "multi" && n.unit === s.unit && n.qty >= s.qty * .99) return {
		qty: n.qty,
		unit: n.unit,
		count: n.count
	};
	const named = packCountIn(name);
	if (s?.kind === "single" && s.unit === "ml" && s.qty <= 600 && named && n?.kind !== "multi") return {
		qty: s.qty * named,
		unit: "ml",
		count: named
	};
	if (s && s.unit === "ea" && s.qty <= 1 && n?.kind === "count" && n.qty > 1) return {
		qty: n.qty,
		unit: "ea"
	};
	const p = s ?? n;
	return p && {
		qty: p.qty,
		unit: p.unit,
		count: p.kind === "multi" && p.count && p.count > 1 ? p.count : void 0
	};
}
/** A size given in sheets ("4,320 sheets"): toilet paper, tissues, paper towel. */
var inSheets = (size) => /\bsheets?\b/i.test(size ?? "");
/** "24 Pack", "12 rolls" or "6pk" in a name: how many rolls (more than one). */
function rollsIn(name) {
	const m = name?.toLowerCase().match(/(\d+)\s*(packs?|pk|rolls?)\b/);
	const n = m ? parseInt(m[1], 10) : 0;
	return n > 1 ? n : void 0;
}
// src/shops.ts
/**
* 0.10.7: custom sections. Baby and Pets stopped being built-in tabs: they're two of up to eight
* sections people make themselves (a name, a colour, an icon and the shops to compare), and their
* ids stay 'baby' and 'pets' so nothing anyone already has moves. The other six are c1–c6. Like
* Baby and Pets, they're shared with Groceries for household sync (shareTab).
*/
var CUSTOM_SLOTS = [
	"c1",
	"c2",
	"c3",
	"c4",
	"c5",
	"c6"
];
var CUSTOM_SECTIONS = [
	"baby",
	"pets",
	...CUSTOM_SLOTS
];
CUSTOM_SECTIONS.length;
var isCustomSection = (s) => typeof s === "string" && CUSTOM_SECTIONS.includes(s);
/** The same value for each of c1–c6 (for the tables below, filled in from each one's own name). */
var slots = (v) => Object.fromEntries(CUSTOM_SLOTS.map((c) => [c, v]));
var SECTIONS = [
	"pantry",
	"keg",
	"pharmacy",
	"baby",
	"pets",
	...CUSTOM_SLOTS
];
var MADE_SECTIONS = [
	"keg",
	"pharmacy",
	...CUSTOM_SECTIONS
];
var isMadeSection = (s) => s === "keg" || s === "pharmacy" || isCustomSection(s);
[...CUSTOM_SLOTS];
({ ...slots("Custom") });
/** "Added to your pantry / keg / Health list". */
var SECTION_PLACE = {
	pantry: "your pantry",
	keg: "your Bottle shop tab",
	pharmacy: "your Chemist list",
	baby: "your Baby list",
	pets: "your Pets list",
	...slots("your list")
};
({ ...slots("shops") });
/** 0.10.7: the colours a custom section can be (tokens.css --tile-<colour>-bg / -ink, checked for contrast). */
var CUSTOM_COLOURS = [
	"pink",
	"blue",
	"teal",
	"purple",
	"orange",
	"amber",
	"green",
	"slate"
];
/**
* An emoji (or a short run of them, like a flag) can stand in for a pack icon, the same in
* SharedSettings.java: up to 16 characters, all from the emoji blocks (and the joiners, skin tones
* and variation marks that build one), with at least one picture. 0.10.8: only emoji, not any
* non-English letters (a word in the icon's box) or invisible marks that flip text around.
*/
var EMOJI_PART = (c) => c >= 126976 && c <= 129791 || c >= 9728 && c <= 10175 || c >= 8960 && c <= 9215 || c >= 11008 && c <= 11263 || c >= 8592 && c <= 8703 || c >= 9632 && c <= 9727 || c >= 917536 && c <= 917631 || [
	169,
	174,
	8252,
	8265,
	8482,
	8505,
	9410,
	10548,
	10549,
	12336,
	12349,
	12951,
	12953
].includes(c);
var EMOJI_GLUE = (c) => c === 8205 || c === 65039 || c === 65038 || c === 8419;
function isEmojiIcon(s) {
	if (!s || s.length > 16) return false;
	let picture = false;
	for (const ch of s) {
		const c = ch.codePointAt(0);
		if (EMOJI_PART(c)) picture = true;
		else if (!EMOJI_GLUE(c)) return false;
	}
	return picture;
}
/** Letters that are invisible or turn text around (bidi controls, zero-width spaces), never in a name. */
var HIDDEN = /[\u0080-\u009f\u200b-\u200f\u2028-\u202e\u2060-\u206f\ufeff]/;
/** The pack's icons (components.tsx PACK_ICONS has the drawings). */
var PACK_ICON_IDS = [
	"bottle",
	"paw",
	"car",
	"tools",
	"papers",
	"office",
	"plant",
	"roller",
	"bulb",
	"gift",
	"shirt",
	"book",
	"gamepad",
	"dumbbell",
	"tent",
	"fishing",
	"couch",
	"phone",
	"spray",
	"scissors",
	"ball",
	"coffee",
	"wine",
	"star",
	"keg",
	"cross"
];
/**
* A custom section's name, colour and icon as it may be kept, or undefined (0.10.7). Used for
* settings and for the household's shared rows (sharedSettings.ts custom:<id>; SharedSettings.java).
*/
function checkCustomDef(v) {
	if (!v || typeof v !== "object" || Array.isArray(v)) return void 0;
	const o = v;
	const name = typeof o.name === "string" ? o.name.replace(/[ \t\n\r\f\v]+/g, " ").trim() : "";
	if (!name || name.length > 30 || /[\u0000-\u001f\u007f<>]/.test(name) || HIDDEN.test(name)) return void 0;
	if (!CUSTOM_COLOURS.includes(o.colour)) return void 0;
	const icon = typeof o.icon === "string" ? o.icon.trim() : "";
	if (!(icon.startsWith("pack:") && PACK_ICON_IDS.includes(icon.slice(5)) || isEmojiIcon(icon))) return void 0;
	return {
		name,
		colour: o.colour,
		icon
	};
}
var shareTab = (s) => s === "keg" || s === "pharmacy" ? s : "pantry";
[...CUSTOM_SLOTS];
({ ...slots("Custom") });
({ ...SECTION_PLACE });
({ ...slots("other") });
var G = (d) => ({
	...d,
	section: "pantry"
});
var L = (d) => ({
	kind: "web",
	...d,
	section: "keg"
});
var P = (d) => ({
	kind: "web",
	...d,
	section: "pharmacy"
});
/** 0.10.3: a shop read from its website, whose own tab is `section`. */
var W = (section, d) => ({
	kind: "web",
	...d,
	section
});
var SHOPS = [
	G({
		id: "woolworths",
		name: "Woolworths",
		kind: "woolworths",
		color: "#178841",
		website: "https://www.woolworths.com.au",
		map: /\bwoolworths\b/i,
		catalogue: {
			url: "https://www.woolworths.com.au/shop/catalogue",
			note: "New specials every Wednesday."
		}
	}),
	G({
		id: "coles",
		name: "Coles",
		kind: "coles",
		color: "#e01a22",
		website: "https://www.coles.com.au",
		map: /\bcoles\b(?!.*express)/i,
		catalogue: {
			url: "https://www.coles.com.au/catalogues",
			note: "New specials every Wednesday."
		}
	}),
	G({
		id: "aldi",
		name: "Aldi",
		kind: "aldi",
		color: "#00005f",
		website: "https://www.aldi.com.au",
		map: /\baldi\b/i,
		catalogue: {
			url: "https://www.aldi.com.au/special-buys",
			note: "New Special Buys every Wednesday and Saturday."
		}
	}),
	G({
		id: "costco",
		name: "Costco",
		kind: "costco",
		color: "#5b6b7a",
		website: "https://www.costco.com.au",
		map: /\bcostco\b/i,
		note: "Online prices, delivery included",
		catalogue: {
			url: "https://www.costco.com.au/warehouse-savings",
			note: "Costco's warehouse savings for members."
		},
		group: "other"
	}),
	W("pantry", {
		id: "iga",
		name: "IGA",
		color: "#e3001b",
		website: "https://www.igashop.com.au",
		map: /\biga\b/i,
		note: "Your branch's own prices, from IGA's shopping website",
		pickOnSite: "Enter your postcode and choose your IGA branch at the top of the page (sign in if you like). Then tap Done.",
		catalogue: {
			url: "https://www.igashop.com.au/specials/1",
			note: "Specials at the branch you picked."
		}
	}),
	L({
		id: "danmurphys",
		name: "Dan Murphy's",
		kind: "endeavour",
		color: "#0d5c3b",
		website: "https://www.danmurphys.com.au",
		search: "https://www.danmurphys.com.au/search?searchTerm={q}",
		catalogue: {
			url: "https://www.danmurphys.com.au/discover/catalogues",
			note: "For your nearest branch."
		},
		map: /dan murphy/i
	}),
	L({
		id: "bws",
		name: "BWS",
		kind: "endeavour",
		color: "#f26b21",
		website: "https://bws.com.au",
		search: "https://bws.com.au/search?searchTerm={q}",
		catalogue: {
			url: "https://bws.com.au/discover/catalogue",
			note: "For your nearest branch."
		},
		map: /\bbws\b|beer wine spirits/i
	}),
	L({
		id: "liquorland",
		name: "Liquorland",
		color: "#c8102e",
		website: "https://www.liquorland.com.au",
		search: "https://www.liquorland.com.au/search?q={q}",
		map: /liquorland(?!\s*(warehouse|cellars))/i
	}),
	L({
		id: "liquorlandwarehouse",
		name: "Liquorland Warehouse",
		color: "#9e0b23",
		website: "https://www.liquorland.com.au",
		pricesFrom: "liquorland",
		map: /liquorland\s*warehouse|first choice/i,
		note: "Prices from liquorland.com.au"
	}),
	L({
		id: "liquorlandcellars",
		name: "Liquorland Cellars",
		color: "#6d1022",
		website: "https://www.liquorland.com.au",
		pricesFrom: "liquorland",
		map: /liquorland\s*cellars|vintage cellars/i,
		note: "Prices from liquorland.com.au"
	}),
	L({
		id: "bottleo",
		name: "The Bottle-O",
		color: "#e4002b",
		website: "https://www.thebottle-o.com.au",
		map: /bottle-?o\b/i
	}),
	L({
		id: "cellarbrations",
		name: "Cellarbrations",
		color: "#8a1538",
		website: "https://www.cellarbrations.com.au",
		map: /cellarbrations/i
	}),
	L({
		id: "thirstycamel",
		name: "Thirsty Camel",
		color: "#f3a712",
		website: "https://www.thirstycamel.com.au",
		search: "https://www.thirstycamel.com.au/search?q={q}",
		map: /thirsty camel/i
	}),
	L({
		id: "porters",
		name: "Porters Liquor",
		color: "#2b2a29",
		website: "https://www.portersliquor.com.au",
		map: /porters/i
	}),
	P({
		id: "chemistwarehouse",
		name: "Chemist Warehouse",
		color: "#e3001b",
		website: "https://www.chemistwarehouse.com.au",
		search: "https://www.chemistwarehouse.com.au/search?query={q}",
		map: /chemist warehouse/i
	}),
	P({
		id: "mychemist",
		name: "My Chemist",
		color: "#00a3e0",
		website: "https://www.chemistwarehouse.com.au",
		pricesFrom: "chemistwarehouse",
		map: /\bmy chemist\b/i,
		note: "Prices from chemistwarehouse.com.au"
	}),
	P({
		id: "amcal",
		name: "Amcal",
		color: "#d6006e",
		website: "https://www.amcal.com.au",
		search: "https://www.amcal.com.au/?s={q}",
		map: /amcal/i
	}),
	P({
		id: "discountdrug",
		name: "Discount Drug Stores",
		color: "#ffcc00",
		website: "https://www.discountdrugstores.com.au",
		search: "https://www.discountdrugstores.com.au/?s={q}",
		map: /discount drug/i
	}),
	P({
		id: "guardian",
		name: "Guardian / PharmaSave",
		color: "#005eb8",
		website: "https://www.guardianpharmacies.com.au",
		map: /guardian|pharmasave/i
	}),
	P({
		id: "priceline",
		name: "Priceline Pharmacy",
		color: "#e5006d",
		website: "https://www.priceline.com.au",
		search: "https://www.priceline.com.au/search/{q}",
		map: /priceline/i
	}),
	P({
		id: "soulpattinson",
		name: "Soul Pattinson",
		color: "#0067b1",
		website: "https://www.soulpattinson.com.au",
		map: /soul pattinson/i
	}),
	P({
		id: "terrywhite",
		name: "TerryWhite Chemmart",
		color: "#ed1c24",
		website: "https://terrywhitechemmart.com.au",
		search: "https://terrywhitechemmart.com.au/search?q={q}",
		map: /terry\s*white|chemmart/i
	}),
	P({
		id: "blooms",
		name: "Blooms The Chemist",
		color: "#7ab800",
		website: "https://www.bloomsthechemist.com.au",
		search: "https://www.bloomsthechemist.com.au/shop/?search_query={q}",
		map: /blooms/i
	}),
	P({
		id: "goodprice",
		name: "Good Price Pharmacy",
		color: "#e2231a",
		website: "https://www.goodpricepharmacy.com.au",
		search: "https://www.goodpricepharmacy.com.au/catalogsearch/result/?q={q}",
		map: /good price pharmacy/i
	}),
	P({
		id: "pharmacy4less",
		name: "Pharmacy 4 Less",
		color: "#0091d0",
		website: "https://www.pharmacy4less.com.au",
		gone: true,
		map: /pharmacy\s*4\s*less/i
	}),
	P({
		id: "directchemist",
		name: "Direct Chemist Outlet",
		color: "#ea5b0c",
		website: "https://www.directchemistoutlet.com.au",
		search: "https://www.directchemistoutlet.com.au/search?q={q}",
		map: /direct chemist/i
	}),
	P({
		id: "stardiscount",
		name: "Star Discount Chemist",
		color: "#ffd200",
		website: "https://www.stardiscountchemist.com.au",
		map: /star discount/i
	}),
	P({
		id: "capitalchemist",
		name: "Capital Chemist",
		color: "#1d4f91",
		website: "https://www.capitalchemist.com.au",
		search: "https://www.capitalchemist.com.au/products?search={q}",
		map: /capital chemist/i
	}),
	P({
		id: "nationalpharmacies",
		name: "National Pharmacies",
		color: "#00843d",
		website: "https://www.nationalpharmacies.com.au",
		map: /national pharmacies/i
	}),
	P({
		id: "chempro",
		name: "Chempro",
		color: "#00a99d",
		website: "https://www.chempro.com.au",
		search: "https://www.chempro.com.au/index.php?route=product/search&search={q}",
		map: /chempro/i
	}),
	W("baby", {
		id: "babybunting",
		name: "Baby Bunting",
		color: "#00a6a6",
		website: "https://www.babybunting.com.au",
		map: /baby bunting/i
	}),
	W("pets", {
		id: "petbarn",
		name: "Petbarn",
		color: "#00843d",
		website: "https://www.petbarn.com.au",
		map: /petbarn/i
	}),
	W("pets", {
		id: "petstock",
		name: "Petstock",
		color: "#e4002b",
		website: "https://www.petstock.com.au",
		map: /petstock/i
	}),
	W("pets", {
		id: "petcircle",
		name: "Pet Circle",
		color: "#ff6b00",
		website: "https://www.petcircle.com.au",
		search: "https://www.petcircle.com.au/search?q={q}",
		map: /pet circle/i,
		note: "Online only, delivered"
	}),
	W("baby", {
		id: "bigw",
		name: "Big W",
		color: "#0055a5",
		website: "https://www.bigw.com.au",
		search: "https://www.bigw.com.au/search?text={q}",
		map: /big ?w\b/i,
		group: "bigbox"
	}),
	W("baby", {
		id: "kmart",
		name: "Kmart",
		color: "#e2231a",
		website: "https://www.kmart.com.au",
		search: "https://www.kmart.com.au/search/?searchTerm={q}",
		map: /\bkmart\b/i,
		group: "bigbox"
	}),
	W("baby", {
		id: "target",
		name: "Target",
		color: "#cc0000",
		website: "https://www.target.com.au",
		map: /\btarget\b/i,
		group: "bigbox"
	}),
	W("pets", {
		id: "bunnings",
		name: "Bunnings",
		color: "#0d5257",
		website: "https://www.bunnings.com.au",
		search: "https://www.bunnings.com.au/search/products?q={q}",
		map: /bunnings/i,
		group: "hardware"
	}),
	W("pantry", {
		id: "foodworks",
		name: "Foodworks",
		color: "#e31837",
		website: "https://www.foodworks.com.au",
		map: /food\s?works/i
	}),
	W("pantry", {
		id: "drakes",
		name: "Drakes",
		color: "#d71920",
		website: "https://www.drakes.com.au",
		map: /\bdrakes\b/i,
		note: "SA and Queensland"
	}),
	W("pantry", {
		id: "harrisfarm",
		name: "Harris Farm Markets",
		color: "#00704a",
		website: "https://www.harrisfarm.com.au",
		map: /harris farm/i
	}),
	W("pantry", {
		id: "spudshed",
		name: "Spudshed",
		color: "#f58220",
		website: "https://www.spudshed.com.au",
		map: /spud\s?shed/i,
		note: "Western Australia"
	}),
	W("pantry", {
		id: "foodland",
		name: "Foodland",
		color: "#e2001a",
		website: "https://www.foodlandsa.com.au",
		map: /\bfoodland\b/i,
		note: "South Australia"
	}),
	W("pantry", {
		id: "nqr",
		name: "NQR",
		color: "#ed1c24",
		website: "https://www.nqr.com.au",
		map: /\bnqr\b/i,
		note: "Victoria"
	}),
	W("pantry", {
		id: "supabarn",
		name: "Supabarn",
		color: "#007a33",
		website: "https://www.supabarn.com.au",
		map: /supabarn/i
	}),
	L({
		id: "liquorlegends",
		name: "Liquor Legends",
		color: "#f7941d",
		website: "https://liquorlegends.com.au",
		map: /liquor legends/i
	}),
	L({
		id: "bottlemart",
		name: "Bottlemart",
		color: "#c8102e",
		website: "https://www.bottlemart.com.au",
		map: /bottlemart/i
	}),
	W("baby", {
		id: "babykingdom",
		name: "Baby Kingdom",
		color: "#5b2d8e",
		website: "https://www.babykingdom.com.au",
		map: /baby kingdom/i
	}),
	W("baby", {
		id: "babyland",
		name: "Babyland",
		color: "#00a0df",
		website: "https://www.babyland.com.au",
		map: /\bbabyland\b/i
	}),
	W("baby", {
		id: "babyvillage",
		name: "Baby Village",
		color: "#6fbe44",
		website: "https://www.babyvillage.com.au",
		map: /baby village/i
	}),
	W("pets", {
		id: "bestfriendspets",
		name: "Best Friends Pets",
		color: "#f15a29",
		website: "https://www.bestfriendspets.com.au",
		map: /best friends/i
	}),
	W("pets", {
		id: "peto",
		name: "PETO (My Pet Warehouse)",
		color: "#00a3ad",
		website: "https://peto.com.au",
		map: /\bpeto\b|my pet warehouse/i
	}),
	W("pets", {
		id: "budgetpet",
		name: "Budget Pet Products",
		color: "#e31b23",
		website: "https://www.budgetpetproducts.com.au",
		map: /budget pet/i,
		note: "Online only, delivered"
	}),
	W("pets", {
		id: "petquarters",
		name: "PETQuarters",
		color: "#0072ce",
		website: "https://www.petquarters.com.au",
		map: /pet\s?quarters/i
	}),
	W("pets", {
		id: "supercheap",
		name: "Supercheap Auto",
		color: "#e2231a",
		website: "https://www.supercheapauto.com.au",
		map: /super\s?cheap/i,
		group: "auto"
	}),
	W("pets", {
		id: "repco",
		name: "Repco",
		color: "#d0021b",
		website: "https://www.repco.com.au",
		map: /\brepco\b/i,
		group: "auto"
	}),
	W("pets", {
		id: "autobarn",
		name: "Autobarn",
		color: "#ffcb05",
		website: "https://www.autobarn.com.au",
		map: /autobarn/i,
		group: "auto"
	}),
	W("pets", {
		id: "autopro",
		name: "Autopro",
		color: "#0054a6",
		website: "https://autopro.com.au",
		map: /\bautopro\b/i,
		group: "auto"
	}),
	W("pets", {
		id: "burson",
		name: "Burson Auto Parts",
		color: "#00529b",
		website: "https://www.burson.com.au",
		map: /\bburson/i,
		group: "auto"
	}),
	W("pets", {
		id: "mitre10",
		name: "Mitre 10",
		color: "#0055a4",
		website: "https://www.mitre10.com.au",
		map: /mitre\s?10/i,
		group: "hardware"
	}),
	W("pets", {
		id: "totaltools",
		name: "Total Tools",
		color: "#e4002b",
		website: "https://www.totaltools.com.au",
		map: /total tools/i,
		group: "hardware"
	}),
	W("pets", {
		id: "sydneytools",
		name: "Sydney Tools",
		color: "#ffd100",
		website: "https://sydneytools.com.au",
		map: /sydney tools/i,
		group: "hardware"
	}),
	W("pets", {
		id: "homehardware",
		name: "Home Timber & Hardware",
		color: "#00843d",
		website: "https://www.homehardware.com.au",
		map: /home (timber|hardware)/i,
		group: "hardware"
	}),
	W("pets", {
		id: "bcf",
		name: "BCF",
		color: "#f47b20",
		website: "https://www.bcf.com.au",
		map: /\bbcf\b|boating camping fishing/i,
		group: "outdoors"
	}),
	W("pets", {
		id: "anaconda",
		name: "Anaconda",
		color: "#00693c",
		website: "https://www.anacondastores.com",
		map: /\banaconda\b/i,
		group: "outdoors"
	}),
	W("pets", {
		id: "kings",
		name: "Kings (4WD Supacentre)",
		color: "#f26522",
		website: "https://www.4wdsupacentre.com.au",
		map: /4wd supa\s?centre|adventure kings/i,
		group: "outdoors"
	}),
	W("pets", {
		id: "tentworld",
		name: "Tentworld",
		color: "#00a651",
		website: "https://www.tentworld.com.au",
		map: /tentworld/i,
		group: "outdoors"
	}),
	W("pets", {
		id: "kathmandu",
		name: "Kathmandu",
		color: "#231f20",
		website: "https://www.kathmandu.com.au",
		map: /kathmandu/i,
		group: "outdoors"
	}),
	W("pets", {
		id: "rebel",
		name: "Rebel",
		color: "#e4002b",
		website: "https://www.rebelsport.com.au",
		map: /\brebel\b/i,
		group: "sport"
	}),
	W("pets", {
		id: "decathlon",
		name: "Decathlon",
		color: "#0082c3",
		website: "https://www.decathlon.com.au",
		map: /decathlon/i,
		group: "sport"
	}),
	W("pets", {
		id: "jbhifi",
		name: "JB Hi-Fi",
		color: "#ffe600",
		website: "https://www.jbhifi.com.au",
		map: /jb hi-?fi/i,
		group: "electronics"
	}),
	W("pets", {
		id: "officeworks",
		name: "Officeworks",
		color: "#0061a8",
		website: "https://www.officeworks.com.au",
		map: /officeworks/i,
		group: "electronics"
	}),
	W("pets", {
		id: "goodguys",
		name: "The Good Guys",
		color: "#0072bc",
		website: "https://www.thegoodguys.com.au",
		map: /good guys/i,
		group: "electronics"
	}),
	W("pets", {
		id: "harveynorman",
		name: "Harvey Norman",
		color: "#0054a6",
		website: "https://www.harveynorman.com.au",
		map: /harvey norman/i,
		group: "electronics"
	}),
	W("pets", {
		id: "binglee",
		name: "Bing Lee",
		color: "#e30613",
		website: "https://www.binglee.com.au",
		map: /bing lee/i,
		group: "electronics"
	}),
	W("pets", {
		id: "spotlight",
		name: "Spotlight",
		color: "#e4002b",
		website: "https://www.spotlightstores.com",
		map: /\bspotlight\b/i,
		group: "home"
	}),
	W("pets", {
		id: "lincraft",
		name: "Lincraft",
		color: "#d6006e",
		website: "https://www.lincraft.com.au",
		map: /lincraft/i,
		group: "home"
	}),
	W("pets", {
		id: "ikea",
		name: "IKEA",
		color: "#0058a3",
		website: "https://www.ikea.com/au/en/",
		map: /\bikea\b/i,
		group: "home"
	}),
	W("pets", {
		id: "adairs",
		name: "Adairs",
		color: "#1d1d1b",
		website: "https://www.adairs.com.au",
		map: /\badairs\b/i,
		group: "home"
	}),
	W("pets", {
		id: "pillowtalk",
		name: "Pillow Talk",
		color: "#6d6e71",
		website: "https://www.pillowtalk.com.au",
		map: /pillow talk/i,
		group: "home"
	}),
	W("pets", {
		id: "mecca",
		name: "Mecca",
		color: "#c8102e",
		website: "https://www.mecca.com/en-au/",
		map: /\bmecca\b/i,
		group: "beauty"
	}),
	W("pets", {
		id: "adorebeauty",
		name: "Adore Beauty",
		color: "#f4a6b7",
		website: "https://www.adorebeauty.com.au",
		map: /adore beauty/i,
		group: "beauty",
		note: "Online only, delivered"
	}),
	W("pets", {
		id: "rejectshop",
		name: "The Reject Shop",
		color: "#e2231a",
		website: "https://www.rejectshop.com.au",
		map: /reject shop/i,
		group: "variety"
	}),
	W("pets", {
		id: "cheapaschips",
		name: "Cheap as Chips",
		color: "#ed1c24",
		website: "https://www.cheapaschips.com.au",
		map: /cheap as chips/i,
		group: "variety"
	}),
	W("pets", {
		id: "reddot",
		name: "Red Dot",
		color: "#e30613",
		website: "https://www.reddot.com.au",
		map: /\bred dot\b/i,
		group: "variety",
		note: "Western Australia"
	})
];
var BY_ID = new Map(SHOPS.map((s) => [s.id, s]));
/**
* 0.9.6: shops that live on one phone only. Costco is switched on in that phone's own Settings
* (settings.costco), so it is never in enabledChains and never picked for the household: not shared
* with other phones or the server, and left out of backups, exports and the shared price pack.
*/
var LOCAL_ONLY_SHOPS = [];
var isLocalOnlyShop = (c) => !!c && LOCAL_ONLY_SHOPS.includes(c);
var shopDef = (c) => c ? BY_ID.get(c) : void 0;
({ ...slots(["Things"]) });
// src/lib/picks.ts
/** A product's amount, as verdict.ts productQty works it out (kept here so the migration needn't load verdict.ts). */
var amount = (p) => !p ? void 0 : p.qty && p.qtyUnit ? {
	qty: p.qty,
	unit: p.qtyUnit
} : packSize(p.size, p.name);
/**
* An item's products moved over to Products I buy / Also happy with. `chainOf` gives a product's shop;
* `productOf` (optional) its size, to leave bulk packs alone when the item doesn't want them.
*/
function toPicks(g, chainOf, productOf) {
	const mains = [g.usualProductId, ...g.sameProductIds ?? []].filter((x) => !!x);
	const picked = new Set(mains.map(chainOf).filter((c) => !!c));
	const alts = g.altProductIds ?? [];
	const ref = productOf && mains.map((id) => amount(productOf(id))).find((q) => q?.qty);
	const bulk = (id) => {
		if (g.allowBulk !== false || !ref?.qty || !productOf) return false;
		const q = amount(productOf(id));
		return !!q?.qty && q.unit === ref.unit && q.qty > ref.qty * 1.5;
	};
	const move = alts.filter((id) => {
		const c = chainOf(id);
		return !!c && !picked.has(c) && !bulk(id);
	});
	if (!move.length) return g;
	const stay = alts.filter((id) => !move.includes(id));
	const usual = g.usualProductId ?? move[0];
	const same = [...g.sameProductIds ?? [], ...move].filter((id) => id !== usual);
	return {
		...g,
		usualProductId: usual,
		sameProductIds: [...new Set(same)],
		altProductIds: stay
	};
}
// src/lib/sql/schema.ts
/** Synced tables and how each record is named in sync_log. Mirrored in SyncEngine.java. */
var SYNCED = [
	{
		table: "categories",
		key: "id",
		deletes: true
	},
	{
		table: "products",
		key: "id",
		deletes: true
	},
	{
		table: "items",
		key: "id",
		deletes: true
	},
	{
		table: "list_entries",
		key: "id",
		deletes: true
	},
	{
		table: "cards",
		key: "id",
		deletes: true
	},
	{
		table: "prices",
		key: "product_id || '|' || date",
		deletes: false
	},
	{
		table: "household",
		key: "k",
		deletes: true
	}
];
var STAMP = `MAX(CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER), COALESCE((SELECT CAST(value AS INTEGER) FROM sync_meta WHERE key = 'clock'), 0))`;
var DEVICE = `COALESCE((SELECT value FROM sync_meta WHERE key = 'device'), '')`;
var NEXT_SEQ = `COALESCE((SELECT MAX(seq) FROM sync_log), 0) + 1`;
var NOT_APPLYING = `NOT EXISTS (SELECT 1 FROM sync_meta WHERE key = 'applying')`;
function syncTriggers(t) {
	const key = (row) => t.key.replace(/\b(id|product_id|date|k)\b/g, `${row}.$1`);
	const log = (row, deleted) => `INSERT OR REPLACE INTO sync_log (tbl, pk, stamp, device, deleted, seq) VALUES ('${t.table}', ${key(row)}, ${STAMP}, ${DEVICE}, ${deleted}, ${NEXT_SEQ});`;
	const out = [`CREATE TRIGGER sync_${t.table}_ins AFTER INSERT ON ${t.table} WHEN ${NOT_APPLYING} BEGIN ${log("NEW", 0)} END`];
	if (t.deletes) {
		out.push(`CREATE TRIGGER sync_${t.table}_upd AFTER UPDATE ON ${t.table} WHEN ${NOT_APPLYING} BEGIN ${log("NEW", 0)} END`);
		out.push(`CREATE TRIGGER sync_${t.table}_del AFTER DELETE ON ${t.table} WHEN ${NOT_APPLYING} BEGIN ${log("OLD", 1)} END`);
	}
	return out;
}
var SYNC_MIGRATION = [
	`CREATE TABLE sync_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)`,
	`INSERT OR IGNORE INTO sync_meta (key, value) VALUES ('device', lower(hex(randomblob(8))))`,
	`CREATE TABLE sync_log (
    tbl TEXT NOT NULL,
    pk TEXT NOT NULL,
    stamp INTEGER NOT NULL,
    device TEXT NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0,
    seq INTEGER NOT NULL,
    PRIMARY KEY (tbl, pk)
  )`,
	`CREATE INDEX sync_log_seq ON sync_log(seq)`,
	`CREATE TABLE sync_peers (
    device TEXT PRIMARY KEY,
    name TEXT,
    got INTEGER NOT NULL DEFAULT 0,
    synced_at TEXT,
    host TEXT,
    port INTEGER
  )`,
	...SYNCED.filter((t) => t.table !== "household").map((t) => `INSERT OR IGNORE INTO sync_log (tbl, pk, stamp, device, deleted, seq)
       SELECT '${t.table}', ${t.key}, ${STAMP}, ${DEVICE}, 0, (SELECT COALESCE(MAX(seq), 0) FROM sync_log) + rowid FROM ${t.table}`),
	...SYNCED.filter((t) => t.table !== "household").flatMap(syncTriggers)
];
/**
* 0.8.5: a change is always stamped at least a millisecond after the newest one this phone has
* taken in, so two phones can never disagree over a tie.
*/
var STAMP_AFTER = `MAX(CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER), COALESCE((SELECT CAST(value AS INTEGER) FROM sync_meta WHERE key = 'clock'), 0) + 1)`;
/**
* Products' stock (in stock at your branch, and when it was checked) belongs to each phone: it
* depends on the phone's own store, so changing only those doesn't count as a change to sync.
* New product columns that should sync go in this list too.
*/
var PRODUCT_SYNCED_COLUMNS = [
	"chain",
	"name",
	"brand",
	"size",
	"barcode",
	"store_product_id",
	"image_url",
	"qty",
	"qty_unit",
	"created_at"
];
/** 0.8.5: every sync trigger again, with STAMP_AFTER, and products' update trigger leaving stock out. */
var SYNC_TRIGGERS_085 = SYNCED.flatMap((t) => {
	const names = [`sync_${t.table}_ins`, ...t.deletes ? [`sync_${t.table}_upd`, `sync_${t.table}_del`] : []];
	const fresh = syncTriggers(t).map((sql) => sql.split(STAMP).join(STAMP_AFTER).replace(/AFTER UPDATE ON products /, `AFTER UPDATE OF ${PRODUCT_SYNCED_COLUMNS.join(", ")} ON products `));
	return [...names.map((n) => `DROP TRIGGER IF EXISTS ${n}`), ...fresh];
});
/** 0.8.2: the synced household record (owner, members), with its own change notes. */
var HOUSEHOLD_MIGRATION = [`CREATE TABLE household (k TEXT PRIMARY KEY, v TEXT NOT NULL)`, ...syncTriggers(SYNCED.find((t) => t.table === "household"))];
/**
* 0.9.0: sync, made sturdier.
* - Each change is stamped after the record's own last change too, so a second edit to the same
*   line always counts as newer (before, a phone that had seen a clock ahead of its own stamped
*   both edits the same, and the second one never went anywhere).
* - `created`: when the record was last made (or made again, like a restore). A delete beats an
*   edit made without knowing about it; only something made again after the delete brings it back.
* - `sig`: the household's signed changes (owner changes are signed by the owner's key).
* - Prices: an index for the sync's look-ups by "product|date", and a deleted (tidied) price takes
*   its change note with it, so the log doesn't keep growing.
* - List lines: when the tick and the quantity last changed, so a tick in the shop and a quantity
*   change at home both survive.
*/
var STAMP_090 = (t, row) => {
	const key = t.key.replace(/\b(id|product_id|date|k)\b/g, `${row}.$1`);
	return `MAX(CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER), COALESCE((SELECT CAST(value AS INTEGER) FROM sync_meta WHERE key = 'clock'), 0) + 1, COALESCE((SELECT stamp FROM sync_log WHERE tbl = '${t.table}' AND pk = ${key}), 0) + 1)`;
};
/** One table's 0.9.0 sync triggers (0.9.1: also used for receipts). */
function syncTriggers090(t) {
	const key = (row) => t.key.replace(/\b(id|product_id|date|k)\b/g, `${row}.$1`);
	const names = [
		`sync_${t.table}_ins`,
		`sync_${t.table}_upd`,
		`sync_${t.table}_del`
	];
	const keep = (row) => `COALESCE((SELECT created FROM sync_log WHERE tbl = '${t.table}' AND pk = ${key(row)}), 0)`;
	const log = (row, deleted, created) => `INSERT OR REPLACE INTO sync_log (tbl, pk, stamp, device, deleted, seq, sig, created) VALUES ('${t.table}', ${key(row)}, ${STAMP_090(t, row)}, ${DEVICE}, ${deleted}, ${NEXT_SEQ}, NULL, ${created});`;
	const out = [...names.map((n) => `DROP TRIGGER IF EXISTS ${n}`), `CREATE TRIGGER sync_${t.table}_ins AFTER INSERT ON ${t.table} WHEN ${NOT_APPLYING} BEGIN ${log("NEW", 0, STAMP_090(t, "NEW"))} END`];
	if (t.deletes) {
		const cols = t.table === "products" ? `OF ${PRODUCT_SYNCED_COLUMNS.join(", ")} ` : "";
		out.push(`CREATE TRIGGER sync_${t.table}_upd AFTER UPDATE ${cols}ON ${t.table} WHEN ${NOT_APPLYING} BEGIN ${log("NEW", 0, keep("NEW"))} END`);
		out.push(`CREATE TRIGGER sync_${t.table}_del AFTER DELETE ON ${t.table} WHEN ${NOT_APPLYING} BEGIN ${log("OLD", 1, keep("OLD"))} END`);
	} else out.push(`CREATE TRIGGER sync_${t.table}_del AFTER DELETE ON ${t.table} BEGIN DELETE FROM sync_log WHERE tbl = '${t.table}' AND pk = ${key("OLD")}; END`);
	return out;
}
var SYNC_090 = [
	"ALTER TABLE sync_log ADD COLUMN sig TEXT",
	"ALTER TABLE sync_log ADD COLUMN created INTEGER NOT NULL DEFAULT 0",
	"ALTER TABLE list_entries ADD COLUMN checked_at INTEGER",
	"ALTER TABLE list_entries ADD COLUMN qty_at INTEGER",
	`CREATE INDEX IF NOT EXISTS prices_sync_key ON prices(product_id || '|' || date)`,
	`DELETE FROM sync_log WHERE tbl = 'prices' AND NOT EXISTS (SELECT 1 FROM prices WHERE product_id || '|' || date = sync_log.pk)`,
	...SYNCED.flatMap(syncTriggers090)
];
/**
* 0.9.1:
* - Receipts are noted for sync like everything else (they only go to the other phones when the
*   household shares them: SyncEngine checks the household's "receipts" setting). The ones already
*   here count as made now, by this phone. Photos travel separately, over the Wi-Fi only.
* - sync_peers.seen: how far each other phone has got through this phone's own changes, so old
*   deletes everyone has seen can be tidied away (SyncEngine.compact).
*/
var RECEIPTS_SYNCED = {
	table: "receipts",
	key: "id",
	deletes: true
};
/** Every synced table from 0.9.1 on (SYNCED, then receipts). Mirrored in SyncEngine.java's TABLES. */
var SYNCED_091 = [...SYNCED, RECEIPTS_SYNCED];
var STAMP_NOW = `MAX(CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER), COALESCE((SELECT CAST(value AS INTEGER) FROM sync_meta WHERE key = 'clock'), 0) + 1)`;
var SYNC_091 = [
	"ALTER TABLE sync_peers ADD COLUMN seen INTEGER NOT NULL DEFAULT 0",
	`INSERT OR IGNORE INTO sync_log (tbl, pk, stamp, device, deleted, seq, sig, created)
   SELECT 'receipts', id, ${STAMP_NOW}, ${DEVICE}, 0, (SELECT COALESCE(MAX(seq), 0) FROM sync_log) + rowid, NULL, ${STAMP_NOW} FROM receipts`,
	...syncTriggers090(RECEIPTS_SYNCED).map((sql) => sql.startsWith("CREATE TRIGGER sync_receipts_ins") ? sql.replace(`NULL, ${STAMP_090(RECEIPTS_SYNCED, "NEW")});`, `NULL, CASE WHEN (SELECT deleted FROM sync_log WHERE tbl = 'receipts' AND pk = NEW.id) = 0 THEN (SELECT created FROM sync_log WHERE tbl = 'receipts' AND pk = NEW.id) ELSE ${STAMP_090(RECEIPTS_SYNCED, "NEW")} END);`) : sql)
];
/**
* 0.9.3: household-wide settings (src/lib/sharedSettings.ts): one row per setting, key/value like
* the household table, but any phone in the household (or the web app) may change one, and the
* later change wins per row. SyncEngine (and the web's engine) apply them to the settings.
* A phone that was on 0.9.2 or older passed over other phones' household settings (an unknown
* table): it reads everything again once, so they come across.
*/
var HOUSEHOLD_SETTINGS_SYNCED = {
	table: "household_settings",
	key: "k",
	deletes: true
};
/** Every synced table from 0.9.3 on. Mirrored in SyncEngine.java's TABLES. */
var SYNCED_093 = [...SYNCED_091, HOUSEHOLD_SETTINGS_SYNCED];
var SYNC_093 = [
	`CREATE TABLE household_settings (k TEXT PRIMARY KEY, v TEXT NOT NULL)`,
	...syncTriggers090(HOUSEHOLD_SETTINGS_SYNCED),
	"UPDATE sync_peers SET got = 0",
	"DELETE FROM sync_meta WHERE key LIKE 'folder_seen:%' OR key LIKE 'folder_ver:%' OR key LIKE 'server_seen:%' OR key LIKE 'server_ver:%'"
];
/**
* 0.9.4: who made each record (`origin`, a device id; null: not known), so "Also take what this
* phone shared off the server" takes back only what that phone added, never what other people
* added (docs/server-protocol.md "v3"). It's set when a record is made (or made again, like a
* restore: the same moments `created` is set) and kept through edits and deletes; a change taken
* in from another device carries it (SyncEngine.apply, engine.ts apply). Records from before:
* only those whose last change was the one that made them (stamp = created) are known (their
* device made them); the rest stay unknown, so they're never taken back.
*/
function syncTriggers094(t) {
	const key = (row) => t.key.replace(/\b(id|product_id|date|k)\b/g, `${row}.$1`);
	const names = [
		`sync_${t.table}_ins`,
		`sync_${t.table}_upd`,
		`sync_${t.table}_del`
	];
	const had = (col, row) => `(SELECT ${col} FROM sync_log WHERE tbl = '${t.table}' AND pk = ${key(row)})`;
	const keepCreated = (row) => `COALESCE(${had("created", row)}, 0)`;
	const log = (row, deleted, created, origin) => `INSERT OR REPLACE INTO sync_log (tbl, pk, stamp, device, deleted, seq, sig, created, origin) VALUES ('${t.table}', ${key(row)}, ${STAMP_090(t, row)}, ${DEVICE}, ${deleted}, ${NEXT_SEQ}, NULL, ${created}, ${origin});`;
	const live = `${had("deleted", "NEW")} = 0`;
	const insCreated = t.table === "receipts" ? `CASE WHEN ${live} THEN ${had("created", "NEW")} ELSE ${STAMP_090(t, "NEW")} END` : STAMP_090(t, "NEW");
	const insOrigin = t.table === "receipts" ? `CASE WHEN ${live} THEN ${had("origin", "NEW")} ELSE ${DEVICE} END` : DEVICE;
	const out = [...names.map((n) => `DROP TRIGGER IF EXISTS ${n}`), `CREATE TRIGGER sync_${t.table}_ins AFTER INSERT ON ${t.table} WHEN ${NOT_APPLYING} BEGIN ${log("NEW", 0, insCreated, insOrigin)} END`];
	if (t.deletes) {
		const cols = t.table === "products" ? `OF ${PRODUCT_SYNCED_COLUMNS.join(", ")} ` : "";
		out.push(`CREATE TRIGGER sync_${t.table}_upd AFTER UPDATE ${cols}ON ${t.table} WHEN ${NOT_APPLYING} BEGIN ${log("NEW", 0, keepCreated("NEW"), had("origin", "NEW"))} END`);
		out.push(`CREATE TRIGGER sync_${t.table}_del AFTER DELETE ON ${t.table} WHEN ${NOT_APPLYING} BEGIN ${log("OLD", 1, keepCreated("OLD"), had("origin", "OLD"))} END`);
	} else out.push(`CREATE TRIGGER sync_${t.table}_del AFTER DELETE ON ${t.table} BEGIN DELETE FROM sync_log WHERE tbl = '${t.table}' AND pk = ${key("OLD")}; END`);
	return out;
}
var SYNC_094 = [
	"ALTER TABLE sync_log ADD COLUMN origin TEXT",
	`UPDATE sync_log SET origin = device WHERE deleted = 0 AND created > 0 AND stamp = created AND device <> '' AND tbl <> '_seq'`,
	"CREATE TABLE IF NOT EXISTS sync_held (tbl TEXT NOT NULL, pk TEXT NOT NULL, entry TEXT NOT NULL, PRIMARY KEY (tbl, pk))",
	...SYNCED_093.flatMap(syncTriggers094)
];
/** 0.8.9: "Any size" and "Not at this shop" (picks.ts); the move to Products I buy is in DATA_STEPS. */
var PICKS_089 = ["ALTER TABLE items ADD COLUMN any_size INTEGER NOT NULL DEFAULT 0", "ALTER TABLE items ADD COLUMN not_at TEXT"];
var MIGRATIONS = [
	[
		`CREATE TABLE products (
      id TEXT PRIMARY KEY,
      chain TEXT NOT NULL,
      name TEXT NOT NULL,
      brand TEXT,
      size TEXT,
      barcode TEXT,
      store_product_id TEXT,
      image_url TEXT,
      qty REAL,
      qty_unit TEXT,
      created_at TEXT NOT NULL
    )`,
		`CREATE INDEX products_barcode ON products(barcode)`,
		`CREATE INDEX products_store ON products(chain, store_product_id)`,
		`CREATE TABLE items (
      id TEXT PRIMARY KEY,
      name TEXT NOT NULL,
      category_id TEXT,
      usual_product_id TEXT,
      same_product_ids TEXT NOT NULL DEFAULT '[]',
      alt_product_ids TEXT NOT NULL DEFAULT '[]',
      threshold_pct REAL,
      alert_level TEXT NOT NULL DEFAULT 'good',
      created_at TEXT NOT NULL
    )`,
		`CREATE TABLE prices (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      product_id TEXT NOT NULL,
      date TEXT NOT NULL,
      price REAL NOT NULL,
      was_price REAL,
      is_special INTEGER NOT NULL DEFAULT 0,
      member_only INTEGER NOT NULL DEFAULT 0,
      promo TEXT,
      source TEXT NOT NULL
    )`,
		`CREATE INDEX prices_product_date ON prices(product_id, date)`,
		`CREATE TABLE list_entries (
      id TEXT PRIMARY KEY,
      text TEXT NOT NULL,
      item_id TEXT,
      chain TEXT,
      category_id TEXT,
      checked INTEGER NOT NULL DEFAULT 0,
      created_at TEXT NOT NULL
    )`,
		`CREATE TABLE cards (
      id TEXT PRIMARY KEY,
      program TEXT NOT NULL,
      label TEXT NOT NULL,
      number TEXT NOT NULL,
      created_at TEXT NOT NULL
    )`,
		`CREATE TABLE categories (
      id TEXT PRIMARY KEY,
      name TEXT NOT NULL,
      ord INTEGER NOT NULL
    )`,
		`CREATE TABLE kv (
      key TEXT PRIMARY KEY,
      value TEXT NOT NULL
    )`
	],
	["ALTER TABLE products ADD COLUMN in_stock INTEGER", "ALTER TABLE products ADD COLUMN stock_at TEXT"],
	["UPDATE products SET in_stock = NULL, stock_at = NULL WHERE chain = 'aldi'"],
	["ALTER TABLE list_entries ADD COLUMN qty INTEGER NOT NULL DEFAULT 1"],
	[`CREATE TABLE market (
      chain TEXT NOT NULL,
      store_product_id TEXT NOT NULL,
      normal REAL NOT NULL,
      sale REAL,
      sale_share REAL NOT NULL,
      low REAL NOT NULL,
      cycle_weeks INTEGER,
      days INTEGER NOT NULL,
      source TEXT NOT NULL,
      updated_at TEXT NOT NULL,
      PRIMARY KEY (chain, store_product_id)
    )`],
	["ALTER TABLE market ADD COLUMN latest REAL", "ALTER TABLE items ADD COLUMN allow_bulk INTEGER NOT NULL DEFAULT 1"],
	[
		"ALTER TABLE items ADD COLUMN section TEXT NOT NULL DEFAULT 'pantry'",
		"ALTER TABLE list_entries ADD COLUMN section TEXT",
		"ALTER TABLE categories ADD COLUMN section TEXT NOT NULL DEFAULT 'pantry'"
	],
	["ALTER TABLE list_entries ADD COLUMN price REAL"],
	["ALTER TABLE items ADD COLUMN target_price REAL", `CREATE TABLE receipts (
      id TEXT PRIMARY KEY,
      scanned_at TEXT NOT NULL,
      shop TEXT,
      chain TEXT,
      receipt_date TEXT,
      total REAL,
      section TEXT NOT NULL DEFAULT 'pantry',
      note TEXT,
      text TEXT,
      photo TEXT,
      pinned INTEGER NOT NULL DEFAULT 0
    )`],
	["ALTER TABLE receipts ADD COLUMN pages TEXT"],
	["ALTER TABLE items ADD COLUMN allow_multi INTEGER NOT NULL DEFAULT 1"],
	[`UPDATE prices SET is_special = 0
      WHERE is_special = 1
        AND (was_price IS NULL OR was_price <= price)
        AND (promo IS NULL OR promo NOT LIKE '%for%$%')
        AND product_id IN (SELECT id FROM products WHERE chain = 'coles')`, "ALTER TABLE products ADD COLUMN in_stock_2 INTEGER"],
	["ALTER TABLE list_entries ADD COLUMN product TEXT"],
	SYNC_MIGRATION,
	HOUSEHOLD_MIGRATION,
	SYNC_TRIGGERS_085,
	PICKS_089,
	SYNC_090,
	SYNC_091,
	SYNC_093,
	SYNC_094,
	["ALTER TABLE cards ADD COLUMN expiry TEXT"],
	["ALTER TABLE prices ADD COLUMN online_price REAL"]
];
/**
* Data changes that go with a migration, worked out in code and written in the same transaction,
* by its place in MIGRATIONS.
*/
var DATA_STEPS = { [MIGRATIONS.indexOf(PICKS_089)]: async (d) => {
	const products = new Map((await d.query("SELECT id, chain, name, size, qty, qty_unit FROM products")).map((p) => [p.id, p]));
	const rows = await d.query("SELECT id, usual_product_id, same_product_ids, alt_product_ids, allow_bulk FROM items");
	const ops = [];
	for (const r of rows) {
		const before = {
			usualProductId: r.usual_product_id ?? void 0,
			sameProductIds: JSON.parse(r.same_product_ids || "[]"),
			altProductIds: JSON.parse(r.alt_product_ids || "[]"),
			allowBulk: r.allow_bulk === null ? void 0 : Number(r.allow_bulk) === 1
		};
		const after = toPicks(before, (id) => products.get(id)?.chain, (id) => {
			const p = products.get(id);
			return p && {
				name: p.name,
				size: p.size ?? void 0,
				qty: p.qty ?? void 0,
				qtyUnit: p.qty_unit ?? void 0
			};
		});
		if (after === before) continue;
		ops.push({
			sql: "UPDATE items SET usual_product_id = ?, same_product_ids = ?, alt_product_ids = ? WHERE id = ?",
			params: [
				after.usualProductId ?? null,
				JSON.stringify(after.sameProductIds),
				JSON.stringify(after.altProductIds),
				r.id
			]
		});
	}
	return ops.length ? [
		{ sql: "INSERT OR REPLACE INTO sync_meta (key, value) VALUES ('applying', '1')" },
		...ops,
		{ sql: "DELETE FROM sync_meta WHERE key = 'applying'" }
	] : [];
} };
MIGRATIONS.indexOf(SYNC_MIGRATION);
async function migrate$1(driver) {
	const [{ user_version }] = await driver.query("PRAGMA user_version");
	for (let v = Number(user_version); v < MIGRATIONS.length; v++) {
		const data = DATA_STEPS[v] ? await DATA_STEPS[v](driver) : [];
		await driver.batch([
			...MIGRATIONS[v].map((sql) => ({ sql })),
			...data,
			{ sql: `PRAGMA user_version = ${v + 1}` }
		]);
	}
}
// src/lib/site.ts
/** Endings where the site's name is the part before them ("example" in example.com.au). */
var TWO_PART_ENDINGS = /* @__PURE__ */ new Set([
	"com.au",
	"net.au",
	"org.au",
	"asn.au",
	"id.au",
	"edu.au",
	"gov.au",
	"co.nz",
	"net.nz",
	"org.nz",
	"co.uk",
	"org.uk",
	"ac.uk",
	"com.sg",
	"com.hk",
	"co.jp"
]);
/** The registrable domain of a host: "shop.example.com.au" → "example.com.au". */
function siteOf(host) {
	const h = host.toLowerCase().replace(/\.$/, "");
	if (/^[\d.]+$/.test(h) || h.includes(":") || !h.includes(".")) return h;
	const parts = h.split(".");
	if (parts.length <= 2) return h;
	return TWO_PART_ENDINGS.has(parts.slice(-2).join(".")) ? parts.slice(-3).join(".") : parts.slice(-2).join(".");
}
// src/lib/sharedSettings.ts
var ALL_TABS$1 = [
	"pantry",
	"keg",
	"pharmacy"
];
/** Settings that are the household's (a row each), besides the shops and tabs. */
var SCALAR_KEYS = [
	"shopAroundMin",
	"defaultThresholdPct",
	"listCompare",
	"productOrder",
	"recalls.enabled"
];
/** What a missing setting means (types.ts DEFAULT_SETTINGS). */
var DEFAULTS = {
	shopAroundMin: 1,
	defaultThresholdPct: 10,
	listCompare: "unit",
	productOrder: "size",
	"recalls.enabled": true,
	enabledChains: [
		"woolworths",
		"coles",
		"aldi"
	]
};
var CUSTOM_ID = /^custom-[A-Za-z0-9_-]{1,40}$/;
var ORIGIN$1 = /^https?:\/\/[^\s/?#]+/i;
var isObj$1 = (v) => !!v && typeof v === "object" && !Array.isArray(v);
/** A built-in shop's id (not one people added). */
var builtIn = (id) => !id.startsWith("custom-") && !!shopDef(id) && !isLocalOnlyShop(id);
/** The built-in shops shared with a tab, in shops.ts order (0.10.3: Baby and Pets shops go with Groceries). */
var builtInsOn = (tab) => SHOPS.filter((s) => shareTab(s.section) === tab && !isLocalOnlyShop(s.id)).map((s) => s.id);
/** 0.10.3: the tab a section's rows are shared with: Baby and Pets with Groceries; anything else as it is. */
var rowTab = (t) => isCustomSection(t) ? "pantry" : t;
/** 0.10.3: a shop row's `tabs`, checked: known tabs, in their order, at least one (SharedSettings.java checkTabs). */
function checkTabs(v) {
	if (!Array.isArray(v)) return void 0;
	const t = SECTIONS.filter((s) => v.includes(s));
	return t.length ? t : void 0;
}
/** A row's value, decoded, or undefined when it isn't JSON. */
function decode(v) {
	if (typeof v !== "string") return void 0;
	try {
		return JSON.parse(v);
	} catch {
		return;
	}
}
/**
* The host of an address a shop row may carry (lower case, without its port), or undefined: not
* http(s), a sign-in part (user@), or no dot in it (as site.ts asHttps turns those down).
*/
function hostOf(url) {
	const m = ORIGIN$1.exec(url);
	if (!m) return void 0;
	const auth = m[0].replace(/^https?:\/\//i, "");
	if (auth.includes("@")) return void 0;
	const host = auth.replace(/:\d*$/, "").toLowerCase();
	return host.includes(".") ? host : void 0;
}
/** A shop someone added, as a row carries it, checked (SharedSettings.java checkShop). */
function checkShop(v, id) {
	if (!isObj$1(v) || v.id !== id || !CUSTOM_ID.test(id)) return void 0;
	const name = typeof v.name === "string" ? v.name.trim() : "";
	let website = typeof v.website === "string" ? v.website.trim() : "";
	const section = typeof v.section === "string" && SECTIONS.includes(v.section) ? v.section : void 0;
	const host = hostOf(website);
	if (!name || name.length > 80 || !website || website.length > 500 || !host || !section) return void 0;
	if (/^http:\/\//i.test(website)) website = "https://" + website.slice(7);
	const out = {
		id,
		name,
		website,
		section,
		createdAt: ""
	};
	let search;
	if (typeof v.search === "string") {
		const s = v.search.trim();
		const sh = s.length <= 500 && s.includes("{q}") ? hostOf(s) : void 0;
		if (sh && siteOf(sh) === siteOf(host)) search = s.replace(/^http:\/\//i, "https://");
	}
	const createdAt = typeof v.createdAt === "string" && v.createdAt.length <= 40 ? v.createdAt : "";
	return search !== void 0 ? {
		id: out.id,
		name,
		website,
		section,
		search,
		createdAt
	} : {
		id: out.id,
		name,
		website,
		section,
		createdAt
	};
}
var SHOP_FIELDS = [
	"id",
	"name",
	"website",
	"section",
	"search",
	"createdAt"
];
/** The same shop, field by field (a missing search is the same as none). */
function sameShop(a, b) {
	return SHOP_FIELDS.every((f) => (a[f] ?? null) === (b[f] ?? null));
}
var BRANCH_PREFIX = "branch:";
/** 0.10.7: a custom section's name, colour and icon (custom:baby, custom:c1 …). */
var CUSTOM_PREFIX = "custom:";
/** 0.9.4: a branch:<chain> row's value, checked (SharedSettings.java checkBranch), or undefined. */
function checkBranch(k, v) {
	if (!k.startsWith(BRANCH_PREFIX)) return void 0;
	const id = k.slice(7);
	if (!builtIn(id) && !CUSTOM_ID.test(id)) return void 0;
	if (!isObj$1(v) || typeof v.name !== "string") return void 0;
	const name = v.name.trim();
	if (!name || name.length > 80 || /[\u0000-\u001f\u007f]/.test(name)) return void 0;
	if (v.storeNo === void 0 || v.storeNo === null) return { name };
	return typeof v.storeNo === "string" && /^[A-Za-z0-9 _-]{1,16}$/.test(v.storeNo) ? {
		name,
		storeNo: v.storeNo
	} : void 0;
}
/** A setting's value as it may be applied, or undefined when it can't be (wrong kind, out of range, unknown key). */
function checkValue(k, v) {
	switch (k) {
		case "shopAroundMin": return typeof v === "number" && Number.isFinite(v) && v >= 0 && v <= 1e3 ? v : void 0;
		case "defaultThresholdPct": return typeof v === "number" && Number.isFinite(v) && v >= 1 && v <= 90 ? v : void 0;
		case "listCompare": return v === "unit" || v === "price" ? v : void 0;
		case "productOrder": return v === "size" || v === "cheapest" || v === "name" ? v : void 0;
		case "recalls.enabled":
		case "tab:keg":
		case "tab:pharmacy": return typeof v === "boolean" ? v : void 0;
	}
	if (k.startsWith("tab:") && isCustomSection(k.slice(4))) return typeof v === "boolean" ? v : void 0;
	if (k.startsWith(CUSTOM_PREFIX)) return isMadeSection(k.slice(7)) ? checkCustomDef(v) : void 0;
	if (k.startsWith(BRANCH_PREFIX)) return checkBranch(k, v);
	if (!k.startsWith("shop:") || !isObj$1(v) || typeof v.on !== "boolean") return void 0;
	const id = k.slice(5);
	const tabs = checkTabs(v.tabs);
	if (builtIn(id)) return tabs ? {
		on: v.on,
		tabs
	} : { on: v.on };
	const shop = checkShop(v.shop, id);
	if (!shop) return void 0;
	if (v.removed === true) return {
		on: false,
		removed: true,
		shop
	};
	return tabs ? {
		on: v.on,
		shop,
		tabs
	} : {
		on: v.on,
		shop
	};
}
var ALIAS_PREFIX = "alias:";
var KEEP_PREFIX = "keep:";
var HA_PHONE = "ha:phone";
/** Ids of items, list lines and phones: what Restock makes (uuids, "ha-" + a uuid, 16 hex), nothing odd. */
var ROW_ID = /^[A-Za-z0-9_-]{1,80}$/;
/** An alias's words as matchKey leaves them: letters and numbers of any language, single spaces. */
var WORDS = /^[\p{L}\p{N}\p{M}]+(?: [\p{L}\p{N}\p{M}]+)*$/u;
/** A row of the shopping list's (alias:, keep:, ha:phone) rather than a setting. */
var isListRow = (k) => k.startsWith("alias:") || k.startsWith("keep:") || k === "ha:phone";
/**
* A shopping-list row's value as it may be used (the item id, true, the device id), or undefined
* when the row isn't right: an odd key, a value of the wrong kind or shape, a sample item or line
* (they never leave the phone that has them), a browser named as the Home Assistant phone.
*/
function checkListRow(k, v) {
	if (k.startsWith("alias:")) {
		const words = k.slice(6);
		if (!words || words.length > 80 || !WORDS.test(words) || words !== words.toLowerCase()) return void 0;
		return typeof v === "string" && ROW_ID.test(v) && !v.startsWith("demo-") ? v : void 0;
	}
	if (k.startsWith("keep:")) {
		const id = k.slice(5);
		return ROW_ID.test(id) && !id.startsWith("demo-") && v === true ? true : void 0;
	}
	if (k === "ha:phone") return typeof v === "string" && ROW_ID.test(v) && !v.startsWith("web-") ? v : void 0;
}
/** The longest key, and value (its JSON text), a row may have (a shop someone added is well under). */
var ROW_KEY_MAX = 200;
var ROW_VALUE_MAX = 4e3;
/** A shopping-list row's key as Restock makes it (alias: words, keep: a line id, ha:phone). */
function listKeyOk(k) {
	if (k === "ha:phone") return true;
	return checkListRow(k, k.startsWith("keep:") ? true : "x") !== void 0;
}
/**
* 0.9.3: whether a change to household_settings that came from another device (or a browser) is
* taken in (WebSyncEngine.apply; SharedSettings.java acceptable is the same, line by line). Rows of
* settings this version doesn't know still come across (a newer phone's), within the sizes above;
* the shopping list's rows only exactly as Restock writes them; and a flood of new rows stops at
* the limits (a row already there can always change, and a delete always goes).
*/
function settingChangeOk(pk, row, deleted, room) {
	if (!pk || pk.length > ROW_KEY_MAX) return false;
	const list = isListRow(pk);
	if (list && !listKeyOk(pk)) return false;
	if (deleted) return true;
	if (!row || typeof row !== "object") return false;
	const { k, v } = row;
	if (k !== pk || typeof v !== "string" || v.length > ROW_VALUE_MAX) return false;
	if (list) {
		const ok = checkListRow(pk, decode(v));
		if (ok === void 0 || v !== JSON.stringify(ok)) return false;
	}
	if (pk.startsWith(BRANCH_PREFIX) && checkBranch(pk, decode(v)) === void 0) return false;
	if (room.has(pk)) return true;
	const kind = pk.startsWith("alias:") ? ALIAS_PREFIX : pk.startsWith("keep:") ? KEEP_PREFIX : "";
	if (kind && room.count(kind) >= 2e3 || room.count("") >= 5e3) return false;
	room.added(pk);
	return true;
}
/** Which tab a row is about (tab: and shop: rows), or null when it's the whole household's. */
function settingTab(k, v) {
	if (k.startsWith("tab:")) return rowTab(k.slice(4));
	if (k.startsWith(CUSTOM_PREFIX)) return rowTab(k.slice(7));
	if (k.startsWith(BRANCH_PREFIX)) {
		const b = k.slice(7);
		return builtIn(b) ? rowTab(shopDef(b).section) : "unknown";
	}
	if (!k.startsWith("shop:")) return null;
	const id = k.slice(5);
	if (builtIn(id)) return rowTab(shopDef(id).section);
	const d = decode(v);
	const shop = isObj$1(d) ? d.shop : void 0;
	const sec = isObj$1(shop) && typeof shop.section === "string" ? shop.section : null;
	return sec === null ? "unknown" : rowTab(sec);
}
/**
* Applies the household's rows to a settings object (stored or merged), for the tabs this phone
* syncs. Changes the object; true when something changed. A missing field counts as its default,
* and is only written when a row changes it. The rows go in key order, so every phone ends up with
* the same order of shops. SharedSettings.java apply is the same, line by line.
* The Keg tab is only switched on where this device has said it's 18 or over (adultConfirmed), or
* `opts.adult` (the web app, and the household's own view of its settings).
*/
function applyRows(s, rows, tabs, opts = {}) {
	let changed = false;
	const adult = opts.adult ?? s.adultConfirmed === true;
	const sorted = [...rows].sort((a, b) => a.k < b.k ? -1 : a.k > b.k ? 1 : 0);
	for (const { k, v } of sorted) {
		const val = checkValue(k, decode(v));
		if (val === void 0) continue;
		const tab = settingTab(k, v);
		if (tab !== null && !tabs.has(tab)) continue;
		if (k === "recalls.enabled") {
			const r = isObj$1(s.recalls) ? s.recalls : {};
			if ((typeof r.enabled === "boolean" ? r.enabled : DEFAULTS["recalls.enabled"]) !== val) {
				s.recalls = {
					...r,
					enabled: val
				};
				changed = true;
			}
		} else if (SCALAR_KEYS.includes(k)) {
			if ((s[k] ?? DEFAULTS[k]) !== val) {
				s[k] = val;
				changed = true;
			}
		} else if (k.startsWith("tab:")) {
			const sec = isObj$1(s.sections) ? s.sections : {};
			if (k === "tab:keg" && val === true && !adult) continue;
			const name = k.slice(4);
			if (sec[name] === true !== val) {
				s.sections = {
					keg: sec.keg === true,
					pharmacy: sec.pharmacy === true,
					...Object.fromEntries(CUSTOM_SECTIONS.filter((c) => sec[c] === true).map((c) => [c, true])),
					[name]: val
				};
				changed = true;
			}
		} else if (k.startsWith(CUSTOM_PREFIX)) {
			const id = k.slice(7);
			const cs = isObj$1(s.customSections) ? s.customSections : {};
			if (JSON.stringify(cs[id] ?? null) !== JSON.stringify(val)) {
				s.customSections = {
					...cs,
					[id]: val
				};
				changed = true;
			}
		} else if (k.startsWith(BRANCH_PREFIX)) {
			const id = k.slice(7);
			const b = val;
			const stores = isObj$1(s.stores) ? s.stores : {};
			const cur = isObj$1(stores[id]) ? stores[id] : {};
			if (!cur.primary || cur.primary === cur.householdBranch) {
				const next = {
					...cur,
					primary: b.name,
					householdBranch: b.name
				};
				if (id === "coles" && b.storeNo && (!cur.branchStoreNo || cur.branchStoreNo === cur.householdStoreNo)) {
					next.branchStoreNo = b.storeNo;
					next.householdStoreNo = b.storeNo;
				}
				if (JSON.stringify(next) !== JSON.stringify(cur)) {
					s.stores = {
						...stores,
						[id]: next
					};
					changed = true;
				}
			}
		} else {
			const id = k.slice(5);
			const x = val;
			const st = isObj$1(s.shopTabs) ? s.shopTabs : {};
			const hadTabs = checkTabs(st[id]);
			if (JSON.stringify(hadTabs ?? null) !== JSON.stringify(x.tabs ?? null)) {
				const nextTabs = { ...st };
				if (x.tabs) nextTabs[id] = x.tabs;
				else delete nextTabs[id];
				if (Object.keys(nextTabs).length) s.shopTabs = nextTabs;
				else delete s.shopTabs;
				changed = true;
			}
			const chains = Array.isArray(s.enabledChains) ? s.enabledChains.filter((c) => typeof c === "string") : [...DEFAULTS.enabledChains];
			if (x.on && !chains.includes(id)) {
				s.enabledChains = [...chains, id];
				changed = true;
			} else if (!x.on && chains.includes(id)) {
				s.enabledChains = chains.filter((c) => c !== id);
				changed = true;
			}
			if (x.shop) {
				const list = Array.isArray(s.customShops) ? s.customShops.filter(isObj$1) : [];
				const at = list.findIndex((c) => c.id === id);
				const shop = x.shop;
				let next;
				if (x.removed) {
					if (at >= 0) next = list.filter((c) => c.id !== id);
				} else if (at < 0) next = [...list, shop];
				else if (!sameShop(list[at], shop)) next = list.map((c, i) => i === at ? shop : c);
				if (next) {
					s.customShops = next;
					changed = true;
				}
			}
		}
	}
	return changed;
}
/** The value a row would have for this setting, from a settings object (merged settings). */
/** 0.13.2: exported for the engine's seeding (SharedSettings.valueOf). */
function valueOf(s, k) {
	if (k === "recalls.enabled") return isObj$1(s.recalls) && typeof s.recalls.enabled === "boolean" ? s.recalls.enabled : DEFAULTS["recalls.enabled"];
	if (SCALAR_KEYS.includes(k)) return s[k] ?? DEFAULTS[k];
	if (k.startsWith("tab:")) return isObj$1(s.sections) ? s.sections[k.slice(4)] === true : false;
	if (k.startsWith(CUSTOM_PREFIX)) return checkCustomDef((isObj$1(s.customSections) ? s.customSections : {})[k.slice(7)]);
	const id = k.slice(5);
	const on = (Array.isArray(s.enabledChains) ? s.enabledChains : DEFAULTS.enabledChains).includes(id);
	const tabs = checkTabs(isObj$1(s.shopTabs) ? s.shopTabs[id] : void 0);
	if (builtIn(id)) return tabs ? {
		on,
		tabs
	} : { on };
	const shop = (Array.isArray(s.customShops) ? s.customShops : []).find((c) => isObj$1(c) && c.id === id);
	return shop ? tabs ? {
		on,
		shop: checkShop(shop, id),
		tabs
	} : {
		on,
		shop: checkShop(shop, id)
	} : void 0;
}
/** Every household setting key a settings object has, for these tabs. */
function keysFor(s, tabs) {
	const out = [...SCALAR_KEYS];
	for (const t of [
		"keg",
		"pharmacy",
		...CUSTOM_SECTIONS
	]) if (tabs.has(rowTab(t))) out.push("tab:" + t);
	const cs = isObj$1(s.customSections) ? s.customSections : {};
	for (const c of MADE_SECTIONS) if (tabs.has(rowTab(c)) && checkCustomDef(cs[c])) out.push(CUSTOM_PREFIX + c);
	for (const t of ALL_TABS$1) if (tabs.has(t)) for (const id of builtInsOn(t)) out.push("shop:" + id);
	for (const c of Array.isArray(s.customShops) ? s.customShops : []) if (isObj$1(c) && typeof c.id === "string" && typeof c.section === "string" && tabs.has(rowTab(c.section)) && checkShop(c, c.id)) out.push("shop:" + c.id);
	return out;
}
// src/lib/phoneSummary.ts
var isObj = (v) => !!v && typeof v === "object" && !Array.isArray(v);
var bool = (v) => typeof v === "boolean" ? v : void 0;
var int = (v, min, max) => typeof v === "number" && Number.isInteger(v) && v >= min && v <= max ? v : void 0;
var oneOf = (v, list) => list.includes(v) ? v : void 0;
var VERSION = /^\d{1,3}\.\d{1,3}\.\d{1,3}(-[a-z0-9]{1,12})?$/;
var TIME_OF_DAY = /^([01]?\d|2[0-3]):[0-5]\d$/;
var ISO = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(:\d{2}(\.\d{1,3})?)?(Z|[+-]\d{2}:\d{2})$/;
var ENTITY = /^todo\.[a-z0-9_]{1,80}$/;
/** Drops undefined fields; undefined when nothing's left. */
function compact(o) {
	for (const k of Object.keys(o)) if (o[k] === void 0) delete o[k];
	return Object.keys(o).length ? o : void 0;
}
/** A phone's summary, kept to the allow-list above; null when it isn't one. */
function cleanSummary(raw) {
	if (!isObj(raw) || raw.v !== 1) return null;
	const o = (k) => isObj(raw[k]) ? raw[k] : {};
	const c = o("checks"), n = o("notifications"), a = o("accounts"), b = o("backups"), h = o("homeAssistant"), l = o("look"), u = o("updates");
	const str = (v, re) => typeof v === "string" && v.length <= 40 && re.test(v) ? v : void 0;
	return compact({
		v: 1,
		version: str(raw.version, VERSION),
		checks: compact({
			everyHours: int(c.everyHours, 1, 744),
			weekday: int(c.weekday, 0, 6),
			days: Array.isArray(c.days) ? [...new Set(c.days.filter((d) => Number.isInteger(d) && d >= 0 && d <= 6))].slice(0, 7) : void 0,
			time: str(c.time, /^([01]\d|2[0-3]):[0-5]\d$/),
			background: bool(c.background),
			lastAt: str(c.lastAt, ISO),
			lastItems: int(c.lastItems, 0, 1e6)
		}),
		notifications: compact({
			catalogueDay: bool(n.catalogueDay),
			catalogueWeekday: int(n.catalogueWeekday, 0, 6),
			daily: bool(n.daily),
			dailyTime: str(n.dailyTime, TIME_OF_DAY),
			greatDeals: bool(n.greatDeals),
			monthly: bool(n.monthly),
			stockUp: bool(n.stockUp),
			stockUpTips: bool(n.stockUpTips)
		}),
		accounts: compact({
			woolworths: bool(a.woolworths),
			coles: bool(a.coles)
		}),
		cards: int(raw.cards, 0, 1e4),
		backups: compact({
			on: bool(b.on),
			everyDays: int(b.everyDays, 1, 366),
			keep: int(b.keep, 1, 1e3),
			lastAt: str(b.lastAt, ISO),
			photos: bool(b.photos)
		}),
		historyWeeks: int(raw.historyWeeks, 1, 520),
		searchKeepWeeks: int(raw.searchKeepWeeks, 1, 520),
		tabs: Array.isArray(raw.tabs) ? [
			"pantry",
			"keg",
			"pharmacy"
		].filter((t) => raw.tabs.includes(t)) : void 0,
		away: oneOf(raw.away, [
			"none",
			"folder",
			"webdav",
			"nextcloud",
			"server"
		]),
		homeAssistant: compact({
			on: bool(h.on),
			entity: str(h.entity, ENTITY)
		}),
		look: compact({
			theme: oneOf(l.theme, [
				"system",
				"light",
				"dark"
			]),
			text: oneOf(l.text, [
				"Normal",
				"Large",
				"Larger",
				"Largest"
			])
		}),
		receipts: bool(raw.receipts),
		sharedPrices: bool(raw.sharedPrices),
		updates: compact({
			on: bool(u.on),
			everyDays: u.everyDays === 1 || u.everyDays === 7 ? u.everyDays : void 0
		})
	});
}
// src/lib/minVersion.ts
var MIN_APP = "0.20.0";
var OLD_APP_ERROR = "old-app";
var oldAppWords = (min = MIN_APP) => `Update Restock on this phone to ${min} or newer to keep syncing. Older versions can't sync with this one.`;
/** "0.13.1" → [0, 13, 1]; anything else → undefined. */
function versionParts(v) {
	const m = /^(\d+)\.(\d+)\.(\d+)/.exec(String(v ?? "").trim());
	return m ? [
		Number(m[1]),
		Number(m[2]),
		Number(m[3])
	] : void 0;
}
/** True when `v` is a version older than `min`. Unknown versions are not called old. */
function appTooOld(v, min = MIN_APP) {
	const a = versionParts(v);
	const b = versionParts(min);
	if (!a || !b) return false;
	for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return a[i] < b[i];
	return false;
}
/** A phone's version, as another phone sees it: too old, or not said at all. */
function peerTooOld(v) {
	return typeof v !== "string" || !versionParts(v) || appTooOld(v);
}
/** What the Sync screen says the other phone is on: its version, or "0.20.2 or older". */
var peerVersionWords = (v) => typeof v === "string" && versionParts(v) ? v : "0.20.2 or older";
// src/server-mode/engine.ts
/** 0.9.6: the pseudo tab of records that never leave one phone (Costco's products and prices). Never in any shared set. SyncEngine.LOCAL_TAB. */
var LOCAL_TAB = "local";
/** 0.9.6 (review H1): a list line at Costco, or with a Costco product behind it (made by an earlier 0.9.6 build). */
function isCostcoLine(row) {
	if (!row) return false;
	if (typeof row.chain === "string" && isLocalOnlyShop(row.chain)) return true;
	if (typeof row.product === "string" && row.product) try {
		const p = JSON.parse(row.product);
		return !!p && typeof p === "object" && typeof p.chain === "string" && isLocalOnlyShop(p.chain);
	} catch {
		return false;
	}
	return false;
}
/** SyncEngine.stripCostcoLine: a Costco list line goes as "Any shop": no Costco shop, price or product leaves the phone. */
function stripCostcoLine(data) {
	if (!isCostcoLine(data)) return;
	data.chain = null;
	data.price = null;
	data.product = null;
}
/**
* SyncEngine.keepLocalCostcoLine: a change from another device to a line this phone has at Costco
* keeps this phone's own Costco shop, price and product when the other device left the shop as
* "Any shop" (all it could see) and the words are the same. A shop they picked, or new words, win.
*/
function keepLocalCostcoLine(cur, merged) {
	if (!isCostcoLine(cur)) return;
	const none = (v) => v === null || v === void 0 || v === "";
	if (!none(merged.chain) || !none(merged.product) || !none(merged.price)) return;
	if (String(merged.text ?? "") !== String(cur.text ?? "")) return;
	merged.chain = cur.chain ?? null;
	merged.price = cur.price ?? null;
	merged.product = cur.product ?? null;
}
/** 0.18.4: how many records one question asks about (under SQLite's oldest limit of 999 values). */
var BATCH = 400;
function* qry(sql, args) {
	return yield {
		k: "q",
		sql,
		args
	};
}
function* run(sql, args) {
	yield {
		k: "x",
		sql,
		args
	};
}
function* txn(body) {
	yield {
		k: "tx",
		body
	};
}
/** Runs the steps on a database that answers straight away. */
function runOn(db, g) {
	let next = g.next();
	while (!next.done) {
		const op = next.value;
		let answer;
		try {
			if (op.k === "q") answer = db.query(op.sql, op.args);
			else if (op.k === "x") db.exec(op.sql, op.args);
			else db.transaction(() => runOn(db, op.body));
		} catch (e) {
			next = g.throw(e);
			continue;
		}
		next = g.next(answer);
	}
	return next.value;
}
var isSteps = (f) => typeof f === "function" && Object.prototype.toString.call(f) === "[object GeneratorFunction]";
function facade(core, run, own) {
	return new Proxy(core, { get(target, prop, receiver) {
		if (typeof prop === "string" && prop in own) return own[prop];
		const v = Reflect.get(target, prop, receiver);
		if (isSteps(v)) return (...a) => run(v.apply(target, a));
		return typeof v === "function" ? v.bind(target) : v;
	} });
}
/** 0.9.4: "Keep data for" choices, in months (null: Until I delete). 0.9.4 phones only understand these. */
var KEEP_MONTHS = [
	3,
	6,
	9,
	12
];
/** 0.9.5: Auto delete (0.9.4's "Keep data for"): any whole number of months from 1 to 120 (null: off). As SyncHousehold.keepMonthsOk. */
var keepMonthsOk = (m) => typeof m === "number" && Number.isInteger(m) && m >= 1 && m <= 120;
/** 0.9.4: a month for "Keep data for": a year's 365.25 days over 12, in ms (the same in Java and Node). */
var MONTH_MS = 26298e5;
/**
* 0.9.4: the cut-off for "Keep data for" `keepMonths` at `now` (ms): an ISO time; data dated before it
* goes (prices by `date`, receipts by `scanned_at`, archive months wholly before it, logs by `at`).
* null (off), or a value that isn't a whole number of months from 1 to 120 (0.9.5): no cut-off.
*/
function keepCutoff(keepMonths, now = Date.now()) {
	if (!keepMonthsOk(keepMonths) || !Number.isFinite(now)) return null;
	return (/* @__PURE__ */ new Date(now - keepMonths * MONTH_MS)).toISOString();
}
/** 0.9.4: a `server` row's value, checked; null when it isn't one. */
function parseServerRow(v) {
	if (!v) return null;
	try {
		const m = JSON.parse(v);
		if (!m || m.v !== 3 || typeof m.sid !== "string" || typeof m.home !== "string" || typeof m.kex !== "string") return null;
		const keep = keepMonthsOk(m.keepMonths) ? m.keepMonths : null;
		return {
			v: 3,
			sid: m.sid,
			home: m.home,
			away: typeof m.away === "string" ? m.away : null,
			kex: m.kex,
			keepMonths: keep
		};
	} catch {
		return null;
	}
}
/** 0.9.4: a file's `shares`, checked; null when it has none (a 0.9.3 phone, the web: take what it sends). */
function parseShares(raw) {
	if (!raw || typeof raw !== "object" || Array.isArray(raw)) return null;
	const r = raw;
	return {
		tabs: Array.isArray(r.tabs) ? ALL_TABS.filter((t) => r.tabs.includes(t)) : [],
		receipts: r.receipts === true,
		cards: r.cards === true
	};
}
/** Mirrors SyncEngine.TABLES. */
var TABLES = [
	["categories", "id"],
	["products", "id"],
	["items", "id"],
	["list_entries", "id"],
	["cards", "id"],
	["prices", "product_id || '|' || date"],
	["household", "k"],
	["receipts", "id"],
	["household_settings", "k"]
];
var CLOCK_SLACK_MS = 864e5;
var OLD_DELETE_MS = 15552e6;
var DELETE_WINS = /* @__PURE__ */ new Set([
	"items",
	"list_entries",
	"products",
	"categories",
	"cards",
	"receipts"
]);
var ALL_TABS = [
	"pantry",
	"keg",
	"pharmacy"
];
/** 0.10.3: Baby and Pets records are shared with Groceries (SyncEngine.java shared). */
var sharedTab = (t) => isCustomSection(t) ? "pantry" : t;
var LOCAL_PRODUCT_COLUMNS = /* @__PURE__ */ new Set([
	"in_stock",
	"stock_at",
	"in_stock_2"
]);
/** What the web's own file never carries (SyncFolder.writeOwn leaves prices out; the rest is the web's choice). */
var WEB_LEAVES_OUT = [
	"prices",
	"household",
	"cards"
];
/** 0.9.4: what the server's own file never carries (card numbers never reach it anyway). */
var SERVER_LEAVES_OUT = ["cards"];
/** 0.9.4: prices changed this recently go in the server's own file (as a phone's on a server, SyncFolder). */
var SERVER_PRICES_MS = 5184e6;
/** 0.9.4: deletes older than this that every phone has seen are tidied away (SyncEngine.COMPACT_AFTER_MS). */
var COMPACT_AFTER_MS = 7776e6;
/** What a browser's file can't change, wherever it came from (SyncFolder.WEB_LEAVES_OUT, webEntries). */
var NOT_FROM_A_BROWSER = /* @__PURE__ */ new Set([
	"household",
	"cards",
	"prices"
]);
var PREFIX = "restock-sync-";
var SUFFIX = ".bin";
var keyOf = (tbl) => TABLES.find((t) => t[0] === tbl)?.[1];
/** 0.9.4: what a device id in an entry's `origin` can look like (SyncEngine.ORIGIN). */
var ORIGIN = /^[A-Za-z0-9._-]{1,80}$/;
var truthy = (v) => v === true || v === "true";
var num = (v) => v === null || v === void 0 || v === "" ? 0 : Number(v) || 0;
function str(row, k) {
	if (!row) return null;
	const v = row[k];
	if (v === null || v === void 0) return null;
	const s = String(v);
	return s === "" ? null : s;
}
/** SyncEngine.newer: the later stamp wins; a tie goes to the larger device id. */
var newer = (stamp, device, mineStamp, mineDevice) => stamp > mineStamp || stamp === mineStamp && device > mineDevice;
function parseTabs(s) {
	const out = /* @__PURE__ */ new Set();
	if (s === null || s === void 0) {
		ALL_TABS.forEach((t) => out.add(t));
		return out;
	}
	for (const t of s.split(",")) {
		const x = t.trim();
		if (ALL_TABS.includes(x)) out.add(x);
	}
	return out;
}
var joinTabs = (tabs) => ALL_TABS.filter((t) => tabs.has(t)).join(",");
var SyncCore = class {
	verify;
	signedText;
	now;
	opts;
	customTabs;
	role;
	constructor(verify, signedText, now = () => Date.now(), opts = {}) {
		this.verify = verify;
		this.signedText = signedText;
		this.now = now;
		this.opts = opts;
		this.role = opts.role ?? "web";
	}
	*meta(key) {
		const r = yield* qry("SELECT value FROM sync_meta WHERE key = ?", [key]);
		return r.length ? r[0].value : null;
	}
	/** 0.20.3: remembers the phone that was too old, for the Sync screen (SyncEngine.noteOldPeer); null app: it's fine now. */
	*noteOldPeer(device, name, app) {
		if (app === null) {
			const was = yield* this.meta("old_peer");
			if (was !== null && was.includes(JSON.stringify(device))) yield* this.setMeta("old_peer", null);
			return;
		}
		yield* this.setMeta("old_peer", JSON.stringify({
			device,
			name: name ?? "",
			app
		}));
	}
	*setMeta(key, value) {
		if (value === null) yield* run("DELETE FROM sync_meta WHERE key = ?", [key]);
		else yield* run("INSERT OR REPLACE INTO sync_meta (key, value) VALUES (?, ?)", [key, value]);
	}
	*device() {
		return (yield* this.meta("device")) ?? "";
	}
	*householdValue(k) {
		const r = yield* qry("SELECT v FROM household WHERE k = ?", [k]);
		return r.length ? r[0].v : null;
	}
	*shareCards() {
		return (yield* this.meta("share_cards")) === "1";
	}
	/** 0.9.4: the household shares receipts and this device hasn't turned them off (share_receipts "0"). */
	*shareReceipts() {
		return (yield* this.householdValue("receipts")) === "1" && (yield* this.meta("share_receipts")) !== "0";
	}
	*householdTabs() {
		return parseTabs(yield* this.householdValue("tabs"));
	}
	*tabs() {
		const t = parseTabs(yield* this.meta("tabs"));
		const h = yield* this.householdTabs();
		return new Set([...t].filter((x) => h.has(x)));
	}
	/** SyncEngine.releaseHeld: the plain deletes held back for a tab not synced, taken in once it is. */
	*releaseHeld() {
		const mine = yield* this.tabs();
		const go = [];
		const done = [];
		for (const r of yield* qry("SELECT tbl, pk, entry FROM sync_held")) {
			const tbl = String(r.tbl);
			const pk = String(r.pk);
			const key = keyOf(tbl);
			let e = null;
			try {
				e = JSON.parse(String(r.entry));
			} catch {
				e = null;
			}
			if (key && e && typeof e === "object") {
				const cur = yield* qry(`SELECT * FROM ${tbl} WHERE ${key} = ?`, [pk]);
				const tab = cur.length ? yield* this.tabOf(tbl, cur[0]) : null;
				if (tab !== null && !mine.has(tab)) continue;
				go.push(e);
			}
			done.push([tbl, pk]);
		}
		const n = go.length ? yield* this.apply(go) : 0;
		for (const [tbl, pk] of done) yield* run("DELETE FROM sync_held WHERE tbl = ? AND pk = ?", [tbl, pk]);
		return n;
	}
	/**
	* SyncEngine.catchUpLists (0.9.5): the first time this version syncs, every other device's file is
	* read again, once. A 0.9.4 web page or server passed over General list lines (a tab it didn't
	* know); read again, they come in now. Nothing of this device's is sent again. True when there
	* was something to read again.
	* 0.9.5 (review): a file read again unchanged (the sum it had: `catchup:folder_seen:<name>`) only
	* brings General lines that aren't here at all (catchUpEntries): an old file (a browser signed out
	* long ago, a stale cloud copy) still holds records deleted so long ago that the delete was tidied
	* away, and must not bring them back. A file that changed since is read as always.
	*/
	*catchUpLists() {
		if ((yield* this.meta("lists_v")) === "95") return false;
		const any = (yield* qry("SELECT 1 FROM sync_meta WHERE key LIKE 'folder_seen:%' LIMIT 1")).length > 0;
		if (any) yield* txn((function* () {
			yield* run("INSERT OR REPLACE INTO sync_meta (key, value) SELECT 'catchup:' || key, value FROM sync_meta WHERE key LIKE 'folder_seen:%'");
			yield* run("DELETE FROM sync_meta WHERE key LIKE 'folder_seen:%' OR key LIKE 'folder_ver:%'");
		}).call(this));
		yield* this.setMeta("lists_v", "95");
		return any;
	}
	/** 0.9.5 (review): is this file being read again by catchUpLists, unchanged (`sum` as it was)? */
	*catchingUp(name, sum) {
		const was = yield* this.meta("catchup:folder_seen:" + name);
		return was !== null && was === sum;
	}
	/**
	* 0.9.5 (review), SyncEngine.catchUpEntries: what a catch-up read takes from a file: only General
	* list lines (section 'general') this device has never had (no row, no change noted). Nothing else.
	*/
	*catchUpEntries(entries) {
		const out = [];
		for (const x of Array.isArray(entries) ? entries : []) {
			if (!x || typeof x !== "object" || x.tbl !== "list_entries" || typeof x.pk !== "string" || truthy(x.deleted)) continue;
			const row = x.row && typeof x.row === "object" ? x.row : null;
			if (!row || str(row, "section") !== "general" || String(row.id ?? "") !== x.pk) continue;
			if ((yield* qry("SELECT 1 FROM list_entries WHERE id = ?", [x.pk])).length) continue;
			if ((yield* qry("SELECT 1 FROM sync_log WHERE tbl = 'list_entries' AND pk = ?", [x.pk])).length) continue;
			out.push(x);
		}
		return out;
	}
	/** SyncEngine.noteTabs: sharing more now? Go through everything again. */
	*noteTabs() {
		yield* this.resendCostcoLines();
		const caught = yield* this.catchUpLists();
		const now = yield* this.tabs();
		const was = yield* this.meta("tabs_eff");
		const before = was === null ? null : parseTabs(was);
		const receipts = yield* this.shareReceipts();
		const rwas = yield* this.meta("receipts_eff");
		const receiptsOn = receipts && rwas !== "1";
		const asked = (yield* this.meta("resync")) === "1";
		const again = before !== null && ![...now].every((t) => before.has(t)) || receiptsOn || asked;
		if (asked) yield* run("DELETE FROM sync_meta WHERE key = 'resync'");
		if (again) {
			yield* txn((function* () {
				yield* run("UPDATE sync_peers SET got = 0");
				yield* run("UPDATE sync_log SET seq = seq + (SELECT COALESCE(MAX(seq), 0) FROM sync_log)");
				yield* run("DELETE FROM sync_meta WHERE key LIKE 'folder_seen:%' OR key LIKE 'folder_ver:%' OR key LIKE 'catchup:%'");
			}).call(this));
			yield* this.releaseHeld();
		}
		const j = joinTabs(now);
		if (j !== was) {
			yield* this.setMeta("tabs_eff", j);
			yield* this.applySharedSettings();
		}
		const r = receipts ? "1" : "0";
		if (r !== rwas) yield* this.setMeta("receipts_eff", r);
		return again || caught;
	}
	*chainTab(chain) {
		if (!chain) return null;
		if (isLocalOnlyShop(chain)) return LOCAL_TAB;
		const def = shopDef(chain);
		if (def) return sharedTab(def.section);
		if (!this.customTabs) {
			this.customTabs = /* @__PURE__ */ new Map();
			try {
				const r = yield* qry("SELECT value FROM kv WHERE key = 'settings'");
				const list = r.length ? JSON.parse(String(r[0].value)).customShops : void 0;
				if (Array.isArray(list)) {
					for (const c of list) if (c && typeof c === "object") this.customTabs.set(String(c.id ?? ""), c.section ?? "pantry");
				}
			} catch {}
		}
		const t = this.customTabs.get(chain);
		return t === void 0 ? null : sharedTab(t);
	}
	/** `chains`: 0.18.4, products' shops already asked for (chainsOf), so a price needn't ask again. */
	*tabOf(tbl, row, chains) {
		const t = yield* this.tabOfRaw(tbl, row, chains);
		return t === null ? null : sharedTab(t);
	}
	*tabOfRaw(tbl, row, chains) {
		switch (tbl) {
			case "categories":
			case "items": return str(row, "section") ?? "pantry";
			case "list_entries": {
				const s = str(row, "section");
				if (s !== null) return s === "general" ? "pantry" : s;
				const item = str(row, "item_id");
				if (item !== null) {
					const r = yield* qry("SELECT section FROM items WHERE id = ?", [item]);
					return r.length ? str(r[0], "section") : null;
				}
				const chain = str(row, "chain");
				return chain !== null && !isLocalOnlyShop(chain) ? yield* this.chainTab(chain) : "pantry";
			}
			case "products": return yield* this.chainTab(str(row, "chain"));
			case "receipts": return str(row, "section") ?? "pantry";
			case "prices": {
				const id = str(row, "product_id");
				if (id !== null && chains?.has(id)) {
					const c = chains.get(id) ?? null;
					return c === null ? null : yield* this.chainTab(c);
				}
				const r = yield* qry("SELECT chain FROM products WHERE id = ?", [id]);
				return r.length ? yield* this.chainTab(str(r[0], "chain")) : null;
			}
			case "household_settings": return settingTab(str(row, "k") ?? "", str(row, "v"));
			default: return null;
		}
	}
	*notePeer(peer, name) {
		if (!peer) return;
		yield* run("INSERT OR IGNORE INTO sync_peers (device, got) VALUES (?, 0)", [peer]);
		if (name !== null) yield* run("UPDATE sync_peers SET name = ? WHERE device = ?", [name, peer]);
	}
	*setSeen(peer, seen) {
		if (!peer || seen <= 0) return;
		const max = num((yield* qry("SELECT COALESCE(MAX(seq), 0) AS top FROM sync_log"))[0].top);
		const v = Math.min(seen, max);
		yield* run("INSERT OR IGNORE INTO sync_peers (device, got) VALUES (?, 0)", [peer]);
		yield* run("UPDATE sync_peers SET seen = ? WHERE device = ? AND seen < ?", [
			v,
			peer,
			v
		]);
	}
	*markSynced(peer, when) {
		yield* run("UPDATE sync_peers SET synced_at = ? WHERE device = ?", [when, peer]);
	}
	/** SyncEngine.collect (the full version). */
	*collect(since, exclude, limit, allowed, where, moves, oldestDelete) {
		if (!allowed) allowed = yield* this.tabs();
		let rows = yield* qry(`SELECT tbl, pk, stamp, device, deleted, seq, sig, created, origin FROM sync_log WHERE seq > ?${where} ORDER BY seq LIMIT ?`, [since, limit + 1]);
		const more = rows.length > limit;
		if (more) rows = rows.slice(0, limit);
		const cards = yield* this.shareCards();
		const receipts = yield* this.shareReceipts();
		const wanted = /* @__PURE__ */ new Map();
		for (const r of rows) {
			const tbl = String(r.tbl);
			if (!keyOf(tbl) || num(r.deleted) !== 0 || exclude !== null && exclude === r.device) continue;
			const list = wanted.get(tbl) ?? [];
			list.push(String(r.pk));
			wanted.set(tbl, list);
		}
		const got = /* @__PURE__ */ new Map();
		for (const [tbl, pks] of wanted) got.set(tbl, yield* this.rowsOf(tbl, keyOf(tbl), pks));
		const priceRows = got.get("prices");
		const chains = priceRows ? yield* this.chainsOf([...priceRows.values()].map((p) => String(p.product_id))) : void 0;
		const entries = [];
		let top = since;
		for (const r of rows) {
			top = Math.max(top, num(r.seq));
			const tbl = String(r.tbl);
			const key = keyOf(tbl);
			const pk = String(r.pk);
			if (!key || exclude !== null && exclude === r.device) continue;
			if (tbl === "cards" && !cards) continue;
			if (tbl === "receipts" && !receipts) continue;
			if (pk.startsWith("demo-")) continue;
			const e = {
				tbl,
				pk,
				stamp: num(r.stamp),
				device: String(r.device),
				created: num(r.created)
			};
			if (typeof r.origin === "string" && r.origin) e.origin = r.origin;
			const deleted = num(r.deleted) !== 0;
			if (deleted && oldestDelete > 0 && num(r.stamp) < oldestDelete) continue;
			e.deleted = deleted;
			if (!deleted) {
				const row = got.get(tbl)?.get(pk);
				if (!row) continue;
				const data = { ...row };
				const tab = yield* this.tabOf(tbl, data, chains);
				if (tab === LOCAL_TAB) continue;
				if (tab !== null && !allowed.has(tab)) {
					if (!moves || tbl === "prices" || tbl === "household_settings") continue;
					e.deleted = true;
					e.moved = true;
					entries.push(e);
					continue;
				}
				if (tbl === "prices") delete data.id;
				if (tbl === "products") for (const c of LOCAL_PRODUCT_COLUMNS) delete data[c];
				if (tbl === "items") yield* this.stripCostcoPicks(data);
				if (tbl === "list_entries") stripCostcoLine(data);
				e.row = data;
			}
			if (tbl === "household") {
				const sig = r.sig === null || r.sig === void 0 ? null : String(r.sig);
				if (sig !== null) e.sig = sig;
			}
			entries.push(e);
		}
		return {
			entries,
			top,
			more
		};
	}
	/** What's logged here for these records (a missing one: null), keyed tbl + NUL + pk. */
	*loggedFor(entries) {
		const byTbl = /* @__PURE__ */ new Map();
		for (const e of entries) {
			if (!e || typeof e !== "object" || typeof e.tbl !== "string" || typeof e.pk !== "string" || !keyOf(e.tbl)) continue;
			let set = byTbl.get(e.tbl);
			if (!set) byTbl.set(e.tbl, set = /* @__PURE__ */ new Set());
			set.add(e.pk);
		}
		const out = /* @__PURE__ */ new Map();
		for (const [tbl, set] of byTbl) {
			const pks = [...set];
			for (const pk of pks) out.set(tbl + "\0" + pk, null);
			for (let i = 0; i < pks.length; i += BATCH) {
				const part = pks.slice(i, i + BATCH);
				const rows = yield* qry(`SELECT tbl, pk, stamp, device, deleted, created, origin FROM sync_log WHERE tbl = ? AND pk IN (${part.map(() => "?").join(", ")})`, [tbl, ...part]);
				for (const r of rows) out.set(tbl + "\0" + String(r.pk), r);
			}
		}
		return out;
	}
	/** Each product's shop (a missing product: null). */
	*chainsOf(ids) {
		const list = [...new Set(ids)];
		const out = /* @__PURE__ */ new Map();
		for (const id of list) out.set(id, null);
		for (let i = 0; i < list.length; i += BATCH) {
			const part = list.slice(i, i + BATCH);
			for (const r of yield* qry(`SELECT id, chain FROM products WHERE id IN (${part.map(() => "?").join(", ")})`, part)) out.set(String(r.id), str(r, "chain"));
		}
		return out;
	}
	/** These records of one table, by their key (a price's: its product and date, product|date). */
	*rowsOf(tbl, key, pks) {
		const out = /* @__PURE__ */ new Map();
		const want = new Set(pks);
		if (tbl === "prices") {
			const ids = [...new Set([...want].map((pk) => pk.slice(0, pk.lastIndexOf("|"))))];
			for (let i = 0; i < ids.length; i += BATCH) {
				const part = ids.slice(i, i + BATCH);
				for (const r of yield* qry(`SELECT * FROM prices WHERE product_id IN (${part.map(() => "?").join(", ")})`, part)) {
					const pk = `${String(r.product_id)}|${String(r.date)}`;
					if (want.has(pk)) out.set(pk, r);
				}
			}
			return out;
		}
		const list = [...want];
		for (let i = 0; i < list.length; i += BATCH) {
			const part = list.slice(i, i + BATCH);
			for (const r of yield* qry(`SELECT * FROM ${tbl} WHERE ${key} IN (${part.map(() => "?").join(", ")})`, part)) out.set(String(r[key]), r);
		}
		return out;
	}
	*logEntry(tbl, pk, stamp, device, deleted, sig, created, origin) {
		yield* run("INSERT OR REPLACE INTO sync_log (tbl, pk, stamp, device, deleted, seq, sig, created, origin) VALUES (?, ?, ?, ?, ?, (SELECT COALESCE(MAX(seq), 0) + 1 FROM sync_log), ?, ?, ?)", [
			tbl,
			pk,
			stamp,
			device,
			deleted ? 1 : 0,
			sig,
			created,
			origin
		]);
	}
	/**
	* 0.9.4 (SyncEngine.originOf): who made a record, as noted when a change to it comes in. A record
	* that's here (and not deleted) keeps its own, unless the change made it again (a newer `created`);
	* a new one, or one made again, takes the entry's `origin`, or, from a device that doesn't send one,
	* the entry's own device when that change was the one that made it (stamp = created). Never filled
	* in later, so nobody can claim a record they didn't make. On the server, a file claiming that its
	* own phone made a record someone else changed last isn't believed (`from`: the file's phone).
	*/
	originOf(e, stamp, device, deleted, created, had, from) {
		const hadOrigin = had !== null && typeof had.origin === "string" && had.origin ? had.origin : null;
		if (had !== null && num(had.deleted) === 0 && (deleted || created <= num(had.created))) return hadOrigin;
		if (deleted) return hadOrigin;
		let claim = typeof e.origin === "string" && ORIGIN.test(e.origin) ? e.origin : created > 0 && stamp === created && ORIGIN.test(device) ? device : null;
		if (claim !== null && from !== null && claim === from && device !== from) claim = null;
		return claim;
	}
	/** 0.9.4, the server: the phone whose file is being taken in (for originOf). */
	applyingFrom = null;
	/** SyncEngine.apply. Returns how many records changed here. */
	*apply(entries) {
		let changed = 0;
		if (!entries || !entries.length) return 0;
		const columns = /* @__PURE__ */ new Map();
		const mine = yield* this.tabs();
		const now = this.now();
		const receipts = yield* this.shareReceipts();
		let settings = false;
		const room = yield* this.settingsRoom();
		yield* txn((function* () {
			yield* run("INSERT OR REPLACE INTO sync_meta (key, value) VALUES ('applying', '1')");
			const known = yield* this.loggedFor(entries);
			const priceProducts = [];
			for (const x of entries) if (x && typeof x === "object" && x.tbl === "prices" && x.row && typeof x.row === "object" && typeof x.row.product_id === "string") priceProducts.push(String(x.row.product_id));
			const chains = priceProducts.length ? yield* this.chainsOf(priceProducts) : /* @__PURE__ */ new Map();
			let clock = 0;
			for (const e of entries) {
				if (!e || typeof e !== "object") continue;
				const tbl = typeof e.tbl === "string" ? e.tbl : "";
				const key = keyOf(tbl);
				if (!key) continue;
				if (typeof e.pk !== "string") throw new Error("an entry without pk");
				const pk = e.pk;
				if (pk.startsWith("demo-")) continue;
				const stamp = Math.trunc(Number(e.stamp));
				if (!Number.isFinite(stamp)) throw new Error("an entry without stamp");
				const device = typeof e.device === "string" ? e.device : e.device === void 0 || e.device === null ? "" : String(e.device);
				const deleted = truthy(e.deleted);
				if (tbl === "household" && !(yield* this.householdChangeAllowed(pk, device, e))) continue;
				if (tbl === "receipts" && !receipts) continue;
				if (tbl === "cards" && this.role === "phone" && !(yield* this.shareCards())) continue;
				if (tbl === "household_settings" && !settingChangeOk(pk, e.row, deleted, room)) continue;
				if (stamp > now + 864e5) yield* this.setMeta("clock_warn", device);
				else clock = Math.max(clock, stamp);
				const lk = tbl + "\0" + pk;
				let had;
				if (known.has(lk)) had = known.get(lk) ?? null;
				else {
					const hadRows = yield* qry("SELECT stamp, device, deleted, created, origin FROM sync_log WHERE tbl = ? AND pk = ?", [tbl, pk]);
					had = hadRows.length ? hadRows[0] : null;
				}
				let wins = had === null || newer(stamp, device, num(had.stamp), String(had.device ?? ""));
				const created = Math.trunc(num(e.created));
				const hadDeleted = had !== null && num(had.deleted) !== 0;
				if (had !== null && DELETE_WINS.has(tbl)) {
					if (deleted && !hadDeleted) wins = (!truthy(e.moved) || wins) && stamp > num(had.created);
					else if (!deleted && hadDeleted) wins = created > num(had.stamp);
				}
				if (tbl === "list_entries" && !deleted && had !== null && !hadDeleted) {
					known.delete(lk);
					if (yield* this.mergeListLine(e, stamp, device, created, wins, had, mine, columns)) changed++;
					continue;
				}
				if (!wins) continue;
				if (deleted && truthy(e.moved)) {
					if (tbl === "household_settings") continue;
					const cur = yield* qry(`SELECT * FROM ${tbl} WHERE ${key} = ?`, [pk]);
					if (!cur.length) continue;
					const tab = yield* this.tabOf(tbl, cur[0]);
					if (tab === null || !mine.has(tab)) continue;
				} else if (deleted) {
					const cur = yield* qry(`SELECT * FROM ${tbl} WHERE ${key} = ?`, [pk]);
					const tab = cur.length ? yield* this.tabOf(tbl, cur[0]) : null;
					if (tab === LOCAL_TAB) continue;
					if (tab !== null && !mine.has(tab)) {
						yield* run("INSERT OR REPLACE INTO sync_held (tbl, pk, entry) VALUES (?, ?, ?)", [
							tbl,
							pk,
							JSON.stringify(e)
						]);
						continue;
					}
				}
				const row = e.row && typeof e.row === "object" ? e.row : null;
				if (!deleted) {
					const tab = yield* this.tabOf(tbl, row, chains);
					if (tab !== null && !mine.has(tab)) continue;
				}
				if (deleted) {
					yield* run(`DELETE FROM ${tbl} WHERE ${key} = ?`, [pk]);
					if (tbl === "products") chains.set(pk, null);
				} else {
					if (row === null) continue;
					if (tbl === "items") yield* this.keepLocalCostcoPicks(pk, row);
					yield* this.writeRow(tbl, tbl === "cards" && this.role !== "phone" ? stripCard(row) : row, yield* this.columnsOf(tbl, columns));
					if (tbl === "products") chains.set(pk, str(row, "chain"));
				}
				known.delete(lk);
				yield* this.logEntry(tbl, pk, stamp, device, deleted, e.sig === null || e.sig === void 0 ? null : String(e.sig), created, this.originOf(e, stamp, device, deleted, created, had, this.applyingFrom));
				if (tbl === "household_settings") settings = true;
				changed++;
			}
			const was = yield* this.meta("clock");
			let cur = was === null ? 0 : Number(was) || 0;
			if (cur > now + 864e5) cur = 0;
			yield* this.setMeta("clock", String(Math.min(Math.max(clock, cur), now + CLOCK_SLACK_MS)));
			if (settings) yield* this.applySharedSettings();
			yield* run("DELETE FROM sync_meta WHERE key = 'applying'");
		}).call(this));
		return changed;
	}
	*costcoIds() {
		if (!LOCAL_ONLY_SHOPS.length) return /* @__PURE__ */ new Set();
		return new Set((yield* qry("SELECT id FROM products WHERE chain = 'costco'")).map((r) => String(r.id)));
	}
	idList(v) {
		try {
			const a = JSON.parse(typeof v === "string" && v ? v : "[]");
			return Array.isArray(a) ? a.map(String) : [];
		} catch {
			return [];
		}
	}
	/** An item sent to another device goes without its Costco picks (those products never leave this phone). */
	*stripCostcoPicks(data) {
		const gone = yield* this.costcoIds();
		if (!gone.size) return;
		if (typeof data.usual_product_id === "string" && gone.has(data.usual_product_id)) delete data.usual_product_id;
		for (const col of ["same_product_ids", "alt_product_ids"]) {
			const ids = this.idList(data[col]);
			if (ids.some((id) => gone.has(id))) data[col] = JSON.stringify(ids.filter((id) => !gone.has(id)));
		}
	}
	/** An item that came in keeps this phone's own Costco picks (what the sender has never had). */
	*keepLocalCostcoPicks(pk, row) {
		const mine = yield* this.costcoIds();
		if (!mine.size) return;
		const cur = (yield* qry("SELECT usual_product_id, same_product_ids, alt_product_ids FROM items WHERE id = ?", [pk]))[0];
		if (!cur) return;
		if (typeof cur.usual_product_id === "string" && mine.has(cur.usual_product_id) && (row.usual_product_id === null || row.usual_product_id === void 0)) row.usual_product_id = cur.usual_product_id;
		for (const col of ["same_product_ids", "alt_product_ids"]) {
			if (!(col in row)) continue;
			const theirs = this.idList(row[col]);
			for (const id of this.idList(cur[col])) if (mine.has(id) && !theirs.includes(id)) theirs.push(id);
			row[col] = JSON.stringify(theirs);
		}
	}
	/** 0.9.3: the household_settings table as it is, for settingChangeOk (counted once, when first asked). */
	*settingsRoom() {
		const keys = new Set((yield* qry("SELECT k FROM household_settings")).map((r) => String(r.k)));
		const counts = /* @__PURE__ */ new Map();
		return {
			has: (k) => keys.has(k),
			count: (prefix) => {
				let n = counts.get(prefix);
				if (n === void 0) {
					n = 0;
					for (const k of keys) if (k.startsWith(prefix)) n++;
					counts.set(prefix, n);
				}
				return n;
			},
			added: (k) => {
				if (keys.has(k)) return;
				keys.add(k);
				for (const [p, n] of counts) if (k.startsWith(p)) counts.set(p, n + 1);
			}
		};
	}
	/**
	* 0.9.3: the household's settings rows, applied to the stored settings for the tabs synced here
	* (SharedSettings.apply). Nothing when there are no settings yet. True when they changed.
	*/
	*applySharedSettings() {
		const r = yield* qry("SELECT value FROM kv WHERE key = 'settings'");
		if (!r.length) return false;
		let s;
		try {
			const parsed = JSON.parse(String(r[0].value));
			if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return false;
			s = parsed;
		} catch {
			return false;
		}
		const rows = (yield* qry("SELECT k, v FROM household_settings ORDER BY k")).map((x) => ({
			k: String(x.k),
			v: String(x.v)
		}));
		if (!rows.length || !applyRows(s, rows, yield* this.tabs(), { adult: true })) return false;
		yield* run("INSERT OR REPLACE INTO kv (key, value) VALUES ('settings', ?)", [JSON.stringify(s)]);
		this.customTabs = void 0;
		return true;
	}
	*columnsOf(tbl, cache) {
		let cols = cache.get(tbl);
		if (!cols) {
			cols = new Set((yield* qry(`PRAGMA table_info(${tbl})`)).map((c) => String(c.name)));
			cache.set(tbl, cols);
		}
		return cols;
	}
	/**
	* 0.9.6 (review H1), SyncEngine.resendCostcoLines: once, list lines an earlier 0.9.6 build kept back
	* because they were at Costco go out again (as "Any shop", stripCostcoLine), with the change that
	* was kept back, so the others catch up with ticks and edits made since.
	*/
	*resendCostcoLines() {
		if ((yield* this.meta("costco_lines")) !== null) return;
		yield* txn((function* () {
			const ids = (yield* qry("SELECT id FROM list_entries WHERE chain = 'costco' OR product LIKE '%\"chain\":\"costco\"%'")).map((r) => String(r.id));
			for (const id of ids) yield* run("UPDATE sync_log SET seq = (SELECT COALESCE(MAX(seq), 0) + 1 FROM sync_log) WHERE tbl = 'list_entries' AND pk = ? AND deleted = 0", [id]);
			yield* this.setMeta("costco_lines", "1");
		}).call(this));
	}
	/** SyncEngine.mergeListLine: the tick and the quantity each keep whichever changed last. */
	*mergeListLine(e, stamp, device, created, wins, had, mine, columns) {
		const inRow = e.row && typeof e.row === "object" ? e.row : null;
		if (!inRow) return false;
		const pk = e.pk;
		const curRows = yield* qry("SELECT * FROM list_entries WHERE id = ?", [pk]);
		if (!curRows.length) return false;
		const cur = curRows[0];
		const tab = yield* this.tabOf("list_entries", inRow);
		if (tab !== null && !mine.has(tab)) return false;
		const lc = num(cur.checked_at), ic = num(inRow.checked_at), lq = num(cur.qty_at), iq = num(inRow.qty_at);
		let merged;
		let ours;
		if (wins) {
			merged = { ...inRow };
			keepLocalCostcoLine(cur, merged);
			ours = false;
			if (lc > ic) {
				merged.checked = cur.checked;
				merged.checked_at = lc;
				ours = true;
			}
			if (lq > iq) {
				merged.qty = cur.qty;
				merged.qty_at = lq;
				ours = true;
			}
		} else {
			merged = { ...cur };
			let any = false;
			if (ic > lc) {
				merged.checked = inRow.checked;
				merged.checked_at = ic;
				any = true;
			}
			if (iq > lq) {
				merged.qty = inRow.qty;
				merged.qty_at = iq;
				any = true;
			}
			if (!any) return false;
			ours = true;
		}
		yield* this.writeRow("list_entries", merged, yield* this.columnsOf("list_entries", columns));
		const origin = typeof had.origin === "string" && had.origin ? had.origin : null;
		if (!ours) yield* this.logEntry("list_entries", pk, stamp, device, false, null, created, origin);
		else yield* this.logEntry("list_entries", pk, Math.max(stamp, num(had.stamp)) + 1, yield* this.device(), false, null, Math.max(created, num(had.created)), origin);
		return true;
	}
	/** SyncEngine.householdChangeAllowed with SyncHousehold.allowed: signatures checked once the owner key is known. */
	*householdChangeAllowed(pk, byDevice, entry) {
		const pin = yield* this.meta("owner_pin");
		const deleted = truthy(entry.deleted);
		const row = entry.row && typeof entry.row === "object" ? entry.row : null;
		const v = row === null || row.v === null || row.v === void 0 ? null : String(row.v);
		if (pin === null) {
			const ok = yield* this.legacyAllowed(pk, byDevice, entry);
			if (ok && pk === "owner_pub" && !deleted && v !== null) yield* this.setMeta("owner_pin", v);
			return ok;
		}
		const sig = entry.sig === null || entry.sig === void 0 ? null : String(entry.sig);
		const byOwner = sig !== null && this.verify(pin, this.signedText(entry), sig);
		if (ownerOnly(pk)) {
			if (!byOwner) return false;
			if (pk === "owner_pub" && !deleted && v !== null) yield* this.setMeta("owner_pin", v);
			return true;
		}
		if (pk.startsWith("member:")) {
			if (byOwner) return true;
			const cur = yield* this.householdValue(pk);
			let pub = null;
			if (cur !== null) try {
				const m = JSON.parse(cur);
				pub = typeof m.pub === "string" ? m.pub : null;
			} catch {}
			if (pub) return sig !== null && this.verify(pub, this.signedText(entry), sig);
			return byDevice === pk.slice(7);
		}
		return yield* this.legacyAllowed(pk, byDevice, entry);
	}
	/**
	* Could only the household have written this file? A phone's (not a web's, not a removed phone's)
	* file that carries a household change signed by the owner key this browser pinned, or, before an
	* owner key is known, a household change exactly as this browser already has it. Nobody without
	* the household's data can make either, so a new serverKey that opens such a file is the real one
	* (webkeys/ files are sealed to the web's public key, which anyone can do).
	*/
	*vouches(m, name) {
		const device = typeof m.device === "string" ? m.device : "";
		if (!device || fileDevice(name) !== device || device.startsWith("web-") || (yield* this.householdValue("removed:" + device)) !== null) return false;
		const pin = yield* this.meta("owner_pin");
		for (const x of Array.isArray(m.entries) ? m.entries : []) {
			if (!x || typeof x !== "object" || x.tbl !== "household" || typeof x.pk !== "string") continue;
			if (pin !== null) {
				const sig = x.sig === null || x.sig === void 0 ? null : String(x.sig);
				if (sig !== null && this.verify(pin, this.signedText(x), sig)) return true;
				continue;
			}
			const had = yield* qry("SELECT stamp, device FROM sync_log WHERE tbl = 'household' AND pk = ?", [x.pk]);
			if (had.length && num(had[0].stamp) === Math.trunc(Number(x.stamp)) && String(had[0].device ?? "") === String(x.device ?? "")) return true;
		}
		return false;
	}
	*legacyAllowed(pk, byDevice, entry) {
		const owner = yield* this.householdValue("owner");
		if (owner === null || owner === byDevice || pk === "member:" + byDevice) return true;
		if ((yield* this.householdValue("handover:" + byDevice)) === null) return false;
		if (pk === "handover:" + byDevice) return true;
		if (pk !== "owner" || truthy(entry.deleted)) return false;
		const row = entry.row && typeof entry.row === "object" ? entry.row : null;
		return row !== null && byDevice === String(row.v ?? "");
	}
	*writeRow(tbl, row, cols) {
		const names = [];
		const values = [];
		for (const c of Object.keys(row)) {
			if (!cols.has(c) || tbl === "prices" && c === "id") continue;
			names.push(c);
			values.push(sqlValue(row[c]));
		}
		if (!names.length) return;
		const q = names.map(() => "?").join(", ");
		const list = names.join(", ");
		if (tbl === "prices") yield* run(`INSERT INTO prices (${list}) SELECT ${q} WHERE NOT EXISTS (SELECT 1 FROM prices WHERE product_id = ? AND date = ?)`, [
			...values,
			String(row.product_id ?? ""),
			String(row.date ?? "")
		]);
		else if (tbl === "products") {
			const sets = [];
			const vals = [];
			names.forEach((n, i) => {
				if (LOCAL_PRODUCT_COLUMNS.has(n) || n === "id") return;
				sets.push(`${n} = ?`);
				vals.push(values[i]);
			});
			const id = String(row.id ?? "");
			if ((yield* qry("SELECT 1 FROM products WHERE id = ?", [id])).length) {
				if (sets.length) yield* run(`UPDATE products SET ${sets.join(", ")} WHERE id = ?`, [...vals, id]);
			} else {
				const n2 = [];
				const v2 = [];
				names.forEach((n, i) => {
					if (LOCAL_PRODUCT_COLUMNS.has(n)) return;
					n2.push(n);
					v2.push(values[i]);
				});
				yield* run(`INSERT INTO products (${n2.join(", ")}) VALUES (${n2.map(() => "?").join(", ")})`, v2);
			}
		} else if (tbl === "items" && (yield* qry("SELECT 1 FROM items WHERE id = ?", [String(row.id ?? "")])).length) {
			const sets = [];
			const vals = [];
			names.forEach((n, i) => {
				if (n === "id") return;
				sets.push(`${n} = ?`);
				vals.push(values[i]);
			});
			if (!sets.length) return;
			yield* run(`UPDATE items SET ${sets.join(", ")} WHERE id = ?`, [...vals, String(row.id ?? "")]);
		} else yield* run(`INSERT OR REPLACE INTO ${tbl} (${list}) VALUES (${q})`, values);
	}
	/** SyncEngine.tidyCategories: one of each name per tab (the smaller id), as ordinary changes. */
	*tidyCategories() {
		let merged = 0;
		yield* txn((function* () {
			const rows = yield* qry("SELECT id, name, section FROM categories ORDER BY section, lower(trim(name)), id");
			let lastKey = null;
			let keep = null;
			for (const r of rows) {
				const k = `${String(r.section ?? "")}|${javaTrim(String(r.name ?? "")).toLowerCase()}`;
				if (k !== lastKey) {
					lastKey = k;
					keep = String(r.id);
					continue;
				}
				const gone = String(r.id);
				yield* run("UPDATE items SET category_id = ? WHERE category_id = ?", [keep, gone]);
				yield* run("UPDATE list_entries SET category_id = ? WHERE category_id = ?", [keep, gone]);
				yield* run("DELETE FROM categories WHERE id = ?", [gone]);
				merged++;
			}
		}).call(this));
		return merged;
	}
	/**
	* Takes in one device's file (SyncFolder.readOthers, for one file already opened). `sum` is
	* the file's hash, so the same file isn't taken in twice. Returns the number of changes, or -1
	* when the file was passed over (this browser's own, a removed phone, or one that names another
	* device inside than its name says).
	*/
	*takeFile(name, sum, m, at, peers = false) {
		const me = yield* this.device();
		const seenKey = "folder_seen:" + name;
		const device = fileDevice(name) ?? "";
		if (!device || m.device !== device || device === me || (yield* this.householdValue("removed:" + device)) !== null) {
			yield* this.setMeta(seenKey, sum);
			return -1;
		}
		if (peers ? peerTooOld(m.app) : typeof m.app === "string" && appTooOld(m.app)) {
			yield* this.noteOldPeer(device, typeof m.name === "string" ? m.name : null, peerVersionWords(m.app));
			yield* this.setMeta(seenKey, sum);
			return -1;
		}
		yield* this.noteOldPeer(device, null, null);
		const catchKey = "catchup:" + seenKey;
		if ((yield* this.meta(catchKey)) !== null) {
			const unchanged = (yield* this.meta(catchKey)) === sum;
			yield* this.setMeta(catchKey, null);
			if (unchanged) {
				let n = 0;
				let few = yield* this.catchUpEntries(m.entries);
				if (this.role === "server" && few.length) few = yield* this.serverFilter(few, device, device.startsWith("web-") ? null : parseShares(m.shares));
				this.applyingFrom = this.role === "server" ? device : null;
				try {
					n = few.length ? yield* this.apply(few) : 0;
				} finally {
					this.applyingFrom = null;
				}
				this.lastDropped = 0;
				yield* this.setMeta(seenKey, sum);
				return n;
			}
		}
		let entries = device.startsWith("web-") && Array.isArray(m.entries) ? m.entries.filter((x) => !x || typeof x !== "object" || !NOT_FROM_A_BROWSER.has(String(x.tbl))) : m.entries;
		if (this.role === "server" && Array.isArray(entries)) {
			const shares = device.startsWith("web-") ? null : parseShares(m.shares);
			if (shares) yield* this.setMeta("phone_shares:" + device, JSON.stringify(shares));
			const before = entries.length;
			entries = yield* this.serverFilter(entries, device, shares);
			this.lastDropped = before - entries.length;
		}
		let n;
		this.applyingFrom = this.role === "server" ? device : null;
		try {
			n = yield* this.apply(entries);
		} finally {
			this.applyingFrom = null;
		}
		if (n > 0) yield* this.tidyCategories();
		yield* this.notePeer(device, typeof m.name === "string" ? m.name : null);
		const summary = device.startsWith("web-") ? null : cleanSummary(m.summary);
		const sentAt = typeof m.at === "string" && m.at.length <= 40 && !Number.isNaN(Date.parse(m.at)) ? m.at : null;
		if (summary) yield* this.setMeta("phone_summary:" + device, JSON.stringify({
			name: typeof m.name === "string" ? m.name.slice(0, 80) : null,
			at: sentAt,
			summary
		}));
		const theirTop = Math.trunc(num(m.top));
		if (theirTop > 0) {
			const gotKey = "folder_got:" + device;
			const had = yield* this.meta(gotKey);
			if (had === null || Number(had) < theirTop) yield* this.setMeta(gotKey, String(theirTop));
		}
		if (m.seen && typeof m.seen === "object") yield* this.setSeen(device, Math.trunc(num(m.seen[me])));
		yield* this.markSynced(device, at);
		yield* this.setMeta(seenKey, sum);
		return n;
	}
	/** 0.9.4, the server: how many entries the last takeFile passed over (outside shares, or too old), for its log. */
	lastDropped = 0;
	/**
	* 0.9.4, the server: a phone's entries, less what it doesn't share (`shares`; none: everything,
	* as a 0.9.3 phone or the web sends only what it shares) and what's older than Keep data for.
	* - A record of a tab, receipts or cards it doesn't share: passed over, and so is a "moved"
	*   delete of one (it only says the phone stopped sharing it, D11).
	* - A plain delete of one is taken only when this phone made that record (its `origin` here):
	*   "Also take what this phone shared off the server" takes back what it added, never what other
	*   people added, even ones it changed last; a record whose maker isn't known stays.
	* - Prices dated before the cut-off, unless the product has no price here as new (the latest stays,
	*   as pruneHistory keeps it), and receipts scanned before it, unless pinned.
	*/
	*serverFilter(entries, device, shares) {
		const cut = this.opts.keepFrom?.() ?? null;
		const tabs = shares ? new Set(shares.tabs) : null;
		const out = [];
		const newest = /* @__PURE__ */ new Map();
		if (cut !== null) for (const x of entries) {
			if (!x || typeof x !== "object" || x.tbl !== "prices" || truthy(x.deleted) || !x.row || typeof x.row !== "object") continue;
			const pid = str(x.row, "product_id");
			const date = str(x.row, "date");
			if (pid !== null && date !== null && date > (newest.get(pid) ?? "")) newest.set(pid, date);
		}
		for (const x of entries) {
			if (!x || typeof x !== "object" || typeof x.tbl !== "string" || typeof x.pk !== "string") {
				out.push(x);
				continue;
			}
			const tbl = x.tbl;
			const key = keyOf(tbl);
			const deleted = truthy(x.deleted);
			const row = x.row && typeof x.row === "object" ? x.row : null;
			if (shares && tabs && key && tbl !== "household") {
				const flag = tbl === "receipts" ? shares.receipts : tbl === "cards" ? shares.cards : true;
				let tab;
				let cur = null;
				if (!deleted) tab = yield* this.tabOf(tbl, row);
				else {
					const r = yield* qry(`SELECT * FROM ${tbl} WHERE ${key} = ?`, [x.pk]);
					cur = r.length ? r[0] : null;
					tab = cur ? yield* this.tabOf(tbl, cur) : null;
				}
				if (!(flag && (tab === null || tabs.has(tab)))) {
					if (!deleted || truthy(x.moved)) continue;
					const log = yield* qry("SELECT origin FROM sync_log WHERE tbl = ? AND pk = ?", [tbl, x.pk]);
					if (!log.length || typeof log[0].origin !== "string" || log[0].origin !== device) continue;
				}
			}
			if (cut !== null && !deleted && row) {
				if (tbl === "prices") {
					const date = str(row, "date");
					const pid = str(row, "product_id");
					if (date !== null && date < cut) {
						if (pid !== null && (newest.get(pid) ?? "") > date) continue;
						if ((yield* qry("SELECT 1 FROM prices WHERE product_id = ? AND date >= ? LIMIT 1", [pid, date])).length) continue;
					}
				} else if (tbl === "receipts") {
					const at = str(row, "scanned_at");
					if (at !== null && at < cut && num(row.pinned) === 0) continue;
				}
			}
			out.push(x);
		}
		return out;
	}
	/**
	* The server changes the household (`v` null: deletes the row). Written through the triggers like
	* any change here (stamped, noted as this device's), then signed with the owner key: the signature
	* covers the stamp the change was noted with (SyncHousehold.signed), as a phone's collect signs.
	* Returns the entry as it goes out in the server's file.
	*/
	*writeHousehold(k, v) {
		if (this.role !== "server" && this.role !== "phone" || !this.opts.sign) throw new Error("Only the household's owner signs household changes.");
		const sign = this.opts.sign;
		let out = null;
		yield* txn((function* () {
			if ((yield* this.meta("applying")) !== null) throw new Error("writeHousehold while taking changes in");
			const had = yield* this.householdValue(k);
			if (v === null) {
				if (had === null) return;
				yield* run("DELETE FROM household WHERE k = ?", [k]);
			} else {
				if (had === v) return;
				yield* run("INSERT OR REPLACE INTO household (k, v) VALUES (?, ?)", [k, v]);
			}
			const log = yield* qry("SELECT stamp, created FROM sync_log WHERE tbl = 'household' AND pk = ?", [k]);
			if (!log.length) throw new Error("the change was not noted");
			const e = {
				tbl: "household",
				pk: k,
				stamp: num(log[0].stamp),
				device: yield* this.device(),
				deleted: v === null,
				created: num(log[0].created),
				...v === null ? {} : { row: {
					k,
					v
				} }
			};
			e.sig = sign(this.signedText(e), yield* this.meta("owner_priv"));
			yield* run("UPDATE sync_log SET sig = ? WHERE tbl = 'household' AND pk = ?", [e.sig, k]);
			out = e;
		}).call(this));
		return out;
	}
	/**
	* 0.13.2 (SharedSettings.seed): the household's settings rows made from this device's own settings,
	* where the household has none yet. Only the household's owner phone does it, or the first phone of
	* a new house (sync_meta seed_settings). Stamped 1, so any row another phone already wrote wins.
	*/
	*seedSettings() {
		const owner = yield* this.householdValue("owner");
		if (!(owner !== null && owner === (yield* this.device()) || (yield* this.meta("seed_settings")) === "1")) return 0;
		let s = null;
		try {
			const r = yield* qry("SELECT value FROM kv WHERE key = 'settings'");
			const v = r.length ? JSON.parse(String(r[0].value)) : null;
			s = v && typeof v === "object" && !Array.isArray(v) ? v : null;
		} catch {
			s = null;
		}
		if (!s) return 0;
		const have = /* @__PURE__ */ new Set();
		for (const r of yield* qry("SELECT k FROM household_settings")) have.add(String(r.k));
		for (const r of yield* qry("SELECT pk FROM sync_log WHERE tbl = 'household_settings'")) have.add(String(r.pk));
		const add = [];
		for (const k of keysFor(s, yield* this.tabs())) {
			if (have.has(k)) continue;
			const v = valueOf(s, k);
			if (v === void 0 || v === null || checkValue(k, v) === void 0) continue;
			add.push([k, JSON.stringify(v)]);
		}
		if (!add.length) return 0;
		const me = yield* this.device();
		yield* txn((function* () {
			yield* run("INSERT OR REPLACE INTO sync_meta (key, value) VALUES ('applying', '1')");
			for (const [k, v] of add) {
				yield* run("INSERT OR IGNORE INTO household_settings (k, v) VALUES (?, ?)", [k, v]);
				yield* this.logEntry("household_settings", k, 1, me, false, null, 1, null);
			}
			yield* run("DELETE FROM sync_meta WHERE key = 'applying'");
		}).call(this));
		return add.length;
	}
	/** 0.9.4: the household's `server` row, checked (null without one). */
	*serverRow() {
		return parseServerRow(yield* this.householdValue("server"));
	}
	/** 0.9.4: what a phone last said it shares (from its file on a v3 server), or null. */
	*sharesOf(device) {
		const v = yield* this.meta("phone_shares:" + device);
		if (v === null) return null;
		try {
			return parseShares(JSON.parse(v));
		} catch {
			return null;
		}
	}
	/**
	* 0.9.4, the server's "Keep data for" (D14): prices dated before `cutoff` (each product's latest
	* stays), and receipts scanned before it (not pinned), with their change notes, without telling
	* anyone (no deletes go out: each phone keeps its own window). Returns what went, so the server can
	* move the receipts' photos to the trash.
	*/
	*prune(cutoff) {
		const out = {
			prices: 0,
			receipts: []
		};
		yield* txn((function* () {
			yield* run("INSERT OR REPLACE INTO sync_meta (key, value) VALUES ('applying', '1')");
			const where = `date < ? AND source <> 'demo' AND date < (SELECT MAX(q.date) FROM prices q WHERE q.product_id = prices.product_id)`;
			out.prices = num((yield* qry(`SELECT COUNT(*) AS n FROM prices WHERE ${where}`, [cutoff]))[0].n);
			if (out.prices) yield* run(`DELETE FROM prices WHERE ${where}`, [cutoff]);
			for (const r of yield* qry("SELECT id, photo, pages FROM receipts WHERE scanned_at < ? AND pinned = 0 AND id NOT LIKE 'demo-%'", [cutoff])) out.receipts.push({
				id: String(r.id),
				photo: str(r, "photo"),
				pages: str(r, "pages")
			});
			for (const r of out.receipts) {
				yield* run("DELETE FROM receipts WHERE id = ?", [r.id]);
				yield* run("DELETE FROM sync_log WHERE tbl = 'receipts' AND pk = ?", [r.id]);
			}
			yield* run("DELETE FROM sync_meta WHERE key = 'applying'");
		}).call(this));
		return out;
	}
	/**
	* 0.9.4, the server (SyncEngine.compact): deletes older than 90 days that every member phone has
	* seen (household member: rows, which only active phones have; this device left out), never the
	* household's own. Returns how many went.
	*/
	*compact(now = this.now()) {
		const me = yield* this.device();
		const top = num((yield* qry("SELECT COALESCE(MAX(seq), 0) AS top FROM sync_log"))[0].top);
		let upTo = top;
		for (const m of yield* qry("SELECT k FROM household WHERE k LIKE 'member:%'")) {
			const d = String(m.k).slice(7);
			if (d === me) continue;
			const r = yield* qry("SELECT seen FROM sync_peers WHERE device = ?", [d]);
			upTo = Math.min(upTo, r.length ? num(r[0].seen) : 0);
		}
		if (upTo <= 0) return 0;
		const skip = ["'_seq'", "'household'"];
		if (!(yield* this.shareCards())) skip.push("'cards'");
		if (!(yield* this.shareReceipts())) skip.push("'receipts'");
		const where = `deleted = 1 AND tbl NOT IN (${skip.join(", ")}) AND stamp < ? AND seq <= ?`;
		const before = now - COMPACT_AFTER_MS;
		let gone = 0;
		yield* txn((function* () {
			gone = num((yield* qry(`SELECT COUNT(*) AS n FROM sync_log WHERE ${where}`, [before, upTo]))[0].n);
			if (!gone) return;
			yield* run("INSERT OR REPLACE INTO sync_log (tbl, pk, stamp, device, deleted, seq) VALUES ('_seq', 'floor', 0, '', 1, ?)", [top]);
			yield* run(`DELETE FROM sync_log WHERE ${where}`, [before, upTo]);
		}).call(this));
		return gone;
	}
	/** Whether a file needs reading again (SyncFolder: same version or same contents as last time: no). */
	*fresh(name, version) {
		return version === null || version !== (yield* this.meta("folder_ver:" + name));
	}
	*noteVersion(name, version) {
		if (version !== null) yield* this.setMeta("folder_ver:" + name, version);
	}
	*seenSum(name) {
		return yield* this.meta("folder_seen:" + name);
	}
	/**
	* This browser's own file, when something changed since it was last written (SyncFolder.writeOwn),
	* or null. `keyv` is the key version it will be sealed with.
	*/
	*ownFile(keyv, at, present) {
		const top = num((yield* qry("SELECT COALESCE(MAX(seq), 0) AS top FROM sync_log"))[0].top);
		const mark = `${top}/${keyv}/${[...yield* this.tabs()].join(",")}/${yield* this.shareCards()}/${yield* this.shareReceipts()}`;
		if (mark === (yield* this.meta("folder_top")) && present) return null;
		const oldest = this.now() - OLD_DELETE_MS;
		const server = this.role === "server";
		const phone = this.role === "phone";
		const leaves = server ? SERVER_LEAVES_OUT : phone ? [] : WEB_LEAVES_OUT;
		let where = leaves.length ? ` AND tbl NOT IN (${leaves.map((t) => `'${t}'`).join(", ")})` : "";
		if (server || phone && this.opts.prices !== false) where += ` AND (tbl <> 'prices' OR stamp > ${Math.trunc(this.now() - SERVER_PRICES_MS)})`;
		else if (phone) where += ` AND tbl <> 'prices'`;
		const c = yield* this.collect(0, null, 5e6, null, where, true, oldest);
		let fileTop = top;
		const left = yield* qry("SELECT MIN(seq) AS s FROM sync_log WHERE deleted = 1 AND tbl <> '_seq' AND stamp < ?", [oldest]);
		if (left.length && left[0].s !== null && left[0].s !== void 0) fileTop = Math.min(fileTop, num(left[0].s) - 1);
		const seen = {};
		for (const r of yield* qry("SELECT key, value FROM sync_meta WHERE key LIKE 'folder_got:%'")) {
			const v = Number(r.value);
			if (Number.isFinite(v) && /^-?\d+$/.test(String(r.value))) seen[String(r.key).slice(11)] = v;
		}
		return {
			msg: {
				top: fileTop,
				seen,
				format: "restock-sync",
				v: 1,
				device: yield* this.device(),
				name: (yield* this.meta("name")) ?? (server ? "Server" : phone ? "iPhone" : "Web"),
				keyv,
				at,
				entries: c.entries
			},
			mark
		};
	}
	/**
	* 0.9.5 (review): how many of this browser's own changes no file it wrote has carried yet (made
	* since ownFile's last mark): what Sign out would lose (the PWA, offline).
	*/
	*unsent() {
		return num((yield* qry("SELECT COUNT(*) AS n FROM sync_log WHERE seq > ? AND device = ? AND tbl NOT IN ('_seq', 'prices', 'household', 'cards')", [Number(String((yield* this.meta("folder_top")) ?? "0").split("/")[0]) || 0, yield* this.device()]))[0]?.n);
	}
	/** After the own file was written (the mark ownFile gave, so edits made meanwhile still go next time). */
	*wroteOwn(mark) {
		yield* this.setMeta("folder_top", mark);
	}
	/**
	* archive/<device>/<month>.bin: prices (only added, once per product and time) and receipts a
	* phone moved off itself. Not noted as changes here: they belong to the phone that kept them.
	*/
	*takeArchive(m) {
		let n = 0;
		const columns = /* @__PURE__ */ new Map();
		const cut = this.role === "server" ? this.opts.keepFrom?.() ?? null : null;
		const newest = /* @__PURE__ */ new Map();
		if (cut !== null) {
			for (const p of Array.isArray(m.prices) ? m.prices : []) if (p && typeof p === "object" && typeof p.product_id === "string" && typeof p.date === "string" && p.date > (newest.get(p.product_id) ?? "")) newest.set(p.product_id, p.date);
		}
		yield* txn((function* () {
			yield* run("INSERT OR REPLACE INTO sync_meta (key, value) VALUES ('applying', '1')");
			const prices = Array.isArray(m.prices) ? m.prices : [];
			const have = /* @__PURE__ */ new Set();
			const ids = [...new Set(prices.filter((p) => p && typeof p === "object" && typeof p.product_id === "string").map((p) => String(p.product_id)))];
			for (let i = 0; i < ids.length; i += BATCH) {
				const part = ids.slice(i, i + BATCH);
				for (const r of yield* qry(`SELECT product_id, date FROM prices WHERE product_id IN (${part.map(() => "?").join(", ")})`, part)) have.add(String(r.product_id) + "\0" + String(r.date));
			}
			for (const p of prices) {
				if (!p || typeof p !== "object" || typeof p.product_id !== "string" || typeof p.date !== "string") continue;
				if (have.has(p.product_id + "\0" + p.date)) continue;
				if (cut !== null && p.date < cut && ((newest.get(p.product_id) ?? "") > p.date || (yield* qry("SELECT 1 FROM prices WHERE product_id = ? AND date >= ? LIMIT 1", [p.product_id, p.date])).length)) continue;
				yield* this.writeRow("prices", p, yield* this.columnsOf("prices", columns));
				have.add(p.product_id + "\0" + p.date);
				n++;
			}
			for (const r of Array.isArray(m.receipts) ? m.receipts : []) {
				if (!r || typeof r !== "object" || typeof r.id !== "string" || r.id.startsWith("demo-")) continue;
				if ((yield* qry("SELECT 1 FROM receipts WHERE id = ?", [r.id])).length) continue;
				if (cut !== null && typeof r.scanned_at === "string" && r.scanned_at < cut && num(r.pinned) === 0) continue;
				const log = yield* qry("SELECT deleted FROM sync_log WHERE tbl = 'receipts' AND pk = ?", [r.id]);
				if (log.length && num(log[0].deleted) !== 0) continue;
				yield* this.writeRow("receipts", r, yield* this.columnsOf("receipts", columns));
				n++;
			}
			yield* run("DELETE FROM sync_meta WHERE key = 'applying'");
		}).call(this));
		return n;
	}
};
var WebSyncEngine = function(...[db, verify, signedText, now = () => Date.now(), opts = {}]) {
	const core = new SyncCore(verify, signedText, now, opts);
	return facade(core, (g) => runOn(db, g), {
		db,
		core
	});
};
/** SyncHousehold.ownerOnly. */
function ownerOnly(pk) {
	return pk === "name" || pk === "owner" || pk === "tabs" || pk === "owner_pub" || pk === "recovery" || pk === "hid" || pk === "receipts" || pk === "server" || pk.startsWith("removed:") || pk.startsWith("handover:");
}
/** A loyalty card as the web keeps it: its shop and name, never its number. */
function stripCard(row) {
	const out = {};
	for (const [k, v] of Object.entries(row)) {
		if (k === "number" || /barcode|code|number|pin/i.test(k)) continue;
		out[k] = v;
	}
	out.number = "";
	return out;
}
function sqlValue(v) {
	if (v === void 0 || v === null) return null;
	if (typeof v === "boolean") return v ? 1 : 0;
	if (typeof v === "object") return JSON.stringify(v);
	return v;
}
/** Java's String.trim(): strips characters up to U+0020 only. */
function javaTrim(s) {
	let a = 0;
	let b = s.length;
	while (a < b && s.charCodeAt(a) <= 32) a++;
	while (b > a && s.charCodeAt(b - 1) <= 32) b--;
	return s.slice(a, b);
}
/** Is this a phone's (or another browser's) changes file? */
function isSyncFile(name) {
	return name.startsWith(PREFIX) && name.endsWith(SUFFIX) && !name.startsWith("restock-sync-keys");
}
/**
* 0.9.3: whose changes file this is, by its name ("restock-sync-<device>.bin", a browser's
* "restock-sync-web-<webId>.bin"), or null when it isn't one (SyncFolder.fileFor, the other way).
*/
function fileDevice(name) {
	if (!isSyncFile(name)) return null;
	const d = name.slice(13, name.length - 4);
	return /^[A-Za-z0-9_-]{1,80}$/.test(d) ? d : null;
}
/**
* 0.9.4: the file names a v3 server allows (docs/server-protocol.md "v3"): v2's, less the owner
* phone's keys file and webkeys/, plus keys/<device>.bin (written by the server only).
*/
function allowedNameV3(name) {
	return /^restock-sync-[A-Za-z0-9_-]{1,80}\.bin$/.test(name) || /^archive\/[A-Za-z0-9_-]{1,80}\/\d{4}-(0[1-9]|1[0-2])\.bin$/.test(name) || /^photos\/[0-9a-f]{64}\.bin$/.test(name) || /^keys\/[A-Za-z0-9_-]{1,80}\.bin$/.test(name);
}
/** 0.9.4: the server's own file, restock-sync-srv-<sid>.bin. */
var serverFileName = (sid) => `${PREFIX}srv-${sid}${SUFFIX}`;
/** The file names the server allows (docs/server-protocol.md "Files"). */
function allowedName(name) {
	return /^restock-sync-[A-Za-z0-9_-]{1,80}\.bin$/.test(name) || /^restock-sync-keys-[A-Za-z0-9_-]{1,80}\.json$/.test(name) || /^archive\/[A-Za-z0-9_-]{1,80}\/\d{4}-(0[1-9]|1[0-2])\.bin$/.test(name) || /^photos\/[0-9a-f]{64}\.bin$/.test(name) || /^webkeys\/[A-Za-z0-9_-]{1,80}\.bin$/.test(name);
}
var webFileName = (webId) => `${PREFIX}web-${webId}${SUFFIX}`;
// node_modules/@noble/ciphers/esm/utils.js
/**
* Utilities for hex, bytes, CSPRNG.
* @module
*/
/*! noble-ciphers - MIT License (c) 2023 Paul Miller (paulmillr.com) */
/** Checks if something is Uint8Array. Be careful: nodejs Buffer will return true. */
function isBytes$1(a) {
	return a instanceof Uint8Array || ArrayBuffer.isView(a) && a.constructor.name === "Uint8Array";
}
/** Asserts something is boolean. */
function abool(b) {
	if (typeof b !== "boolean") throw new Error(`boolean expected, not ${b}`);
}
/** Asserts something is Uint8Array. */
function abytes$1(b, ...lengths) {
	if (!isBytes$1(b)) throw new Error("Uint8Array expected");
	if (lengths.length > 0 && !lengths.includes(b.length)) throw new Error("Uint8Array expected of length " + lengths + ", got length=" + b.length);
}
/** Asserts a hash instance has not been destroyed / finished */
function aexists$1(instance, checkFinished = true) {
	if (instance.destroyed) throw new Error("Hash instance has been destroyed");
	if (checkFinished && instance.finished) throw new Error("Hash#digest() has already been called");
}
/** Asserts output is properly-sized byte array */
function aoutput$1(out, instance) {
	abytes$1(out);
	const min = instance.outputLen;
	if (out.length < min) throw new Error("digestInto() expects output buffer of length at least " + min);
}
/** Cast u8 / u16 / u32 to u8. */
function u8$1(arr) {
	return new Uint8Array(arr.buffer, arr.byteOffset, arr.byteLength);
}
/** Cast u8 / u16 / u32 to u32. */
function u32(arr) {
	return new Uint32Array(arr.buffer, arr.byteOffset, Math.floor(arr.byteLength / 4));
}
/** Zeroize a byte array. Warning: JS provides no guarantees. */
function clean$1(...arrays) {
	for (let i = 0; i < arrays.length; i++) arrays[i].fill(0);
}
/** Create DataView of an array for easy byte-level manipulation. */
function createView$1(arr) {
	return new DataView(arr.buffer, arr.byteOffset, arr.byteLength);
}
/** Is current platform little-endian? Most are. Big-Endian platform: IBM */
var isLE = /* @__PURE__ */ (() => new Uint8Array(new Uint32Array([287454020]).buffer)[0] === 68)();
/**
* Converts string to bytes using UTF8 encoding.
* @example utf8ToBytes('abc') // new Uint8Array([97, 98, 99])
*/
function utf8ToBytes$1(str) {
	if (typeof str !== "string") throw new Error("string expected");
	return new Uint8Array(new TextEncoder().encode(str));
}
/**
* Normalizes (non-hex) string or Uint8Array to Uint8Array.
* Warning: when Uint8Array is passed, it would NOT get copied.
* Keep in mind for future mutable operations.
*/
function toBytes$1(data) {
	if (typeof data === "string") data = utf8ToBytes$1(data);
	else if (isBytes$1(data)) data = copyBytes(data);
	else throw new Error("Uint8Array expected, got " + typeof data);
	return data;
}
/** Compares 2 uint8array-s in kinda constant time. */
function equalBytes(a, b) {
	if (a.length !== b.length) return false;
	let diff = 0;
	for (let i = 0; i < a.length; i++) diff |= a[i] ^ b[i];
	return diff === 0;
}
/**
* Wraps a cipher: validates args, ensures encrypt() can only be called once.
* @__NO_SIDE_EFFECTS__
*/
var wrapCipher = (params, constructor) => {
	function wrappedCipher(key, ...args) {
		abytes$1(key);
		if (!isLE) throw new Error("Non little-endian hardware is not yet supported");
		if (params.nonceLength !== void 0) {
			const nonce = args[0];
			if (!nonce) throw new Error("nonce / iv required");
			if (params.varSizeNonce) abytes$1(nonce);
			else abytes$1(nonce, params.nonceLength);
		}
		const tagl = params.tagLength;
		if (tagl && args[1] !== void 0) abytes$1(args[1]);
		const cipher = constructor(key, ...args);
		const checkOutput = (fnLength, output) => {
			if (output !== void 0) {
				if (fnLength !== 2) throw new Error("cipher output not supported");
				abytes$1(output);
			}
		};
		let called = false;
		return {
			encrypt(data, output) {
				if (called) throw new Error("cannot encrypt() twice with same key + nonce");
				called = true;
				abytes$1(data);
				checkOutput(cipher.encrypt.length, output);
				return cipher.encrypt(data, output);
			},
			decrypt(data, output) {
				abytes$1(data);
				if (tagl && data.length < tagl) throw new Error("invalid ciphertext length: smaller than tagLength=" + tagl);
				checkOutput(cipher.decrypt.length, output);
				return cipher.decrypt(data, output);
			}
		};
	}
	Object.assign(wrappedCipher, params);
	return wrappedCipher;
};
/**
* By default, returns u8a of length.
* When out is available, it checks it for validity and uses it.
*/
function getOutput(expectedLength, out, onlyAligned = true) {
	if (out === void 0) return new Uint8Array(expectedLength);
	if (out.length !== expectedLength) throw new Error("invalid output length, expected " + expectedLength + ", got: " + out.length);
	if (onlyAligned && !isAligned32(out)) throw new Error("invalid output, must be aligned");
	return out;
}
/** Polyfill for Safari 14. */
function setBigUint64$1(view, byteOffset, value, isLE) {
	if (typeof view.setBigUint64 === "function") return view.setBigUint64(byteOffset, value, isLE);
	const _32n = BigInt(32);
	const _u32_max = BigInt(0xffffffff);
	const wh = Number(value >> _32n & _u32_max);
	const wl = Number(value & _u32_max);
	const h = isLE ? 4 : 0;
	const l = isLE ? 0 : 4;
	view.setUint32(byteOffset + h, wh, isLE);
	view.setUint32(byteOffset + l, wl, isLE);
}
function u64Lengths(dataLength, aadLength, isLE) {
	abool(isLE);
	const num = /* @__PURE__ */ new Uint8Array(16);
	const view = createView$1(num);
	setBigUint64$1(view, 0, BigInt(aadLength), isLE);
	setBigUint64$1(view, 8, BigInt(dataLength), isLE);
	return num;
}
function isAligned32(bytes) {
	return bytes.byteOffset % 4 === 0;
}
function copyBytes(bytes) {
	return Uint8Array.from(bytes);
}
// node_modules/@noble/ciphers/esm/_polyval.js
/**
* GHash from AES-GCM and its little-endian "mirror image" Polyval from AES-SIV.
*
* Implemented in terms of GHash with conversion function for keys
* GCM GHASH from
* [NIST SP800-38d](https://nvlpubs.nist.gov/nistpubs/Legacy/SP/nistspecialpublication800-38d.pdf),
* SIV from
* [RFC 8452](https://datatracker.ietf.org/doc/html/rfc8452).
*
* GHASH   modulo: x^128 + x^7   + x^2   + x     + 1
* POLYVAL modulo: x^128 + x^127 + x^126 + x^121 + 1
*
* @module
*/
var BLOCK_SIZE$1 = 16;
var ZEROS16 = /* @__PURE__ */ new Uint8Array(16);
var ZEROS32 = u32(ZEROS16);
var POLY$1 = 225;
var mul2$1 = (s0, s1, s2, s3) => {
	const hiBit = s3 & 1;
	return {
		s3: s2 << 31 | s3 >>> 1,
		s2: s1 << 31 | s2 >>> 1,
		s1: s0 << 31 | s1 >>> 1,
		s0: s0 >>> 1 ^ POLY$1 << 24 & -(hiBit & 1)
	};
};
var swapLE = (n) => (n >>> 0 & 255) << 24 | (n >>> 8 & 255) << 16 | (n >>> 16 & 255) << 8 | n >>> 24 & 255 | 0;
/**
* `mulX_POLYVAL(ByteReverse(H))` from spec
* @param k mutated in place
*/
function _toGHASHKey(k) {
	k.reverse();
	const hiBit = k[15] & 1;
	let carry = 0;
	for (let i = 0; i < k.length; i++) {
		const t = k[i];
		k[i] = t >>> 1 | carry;
		carry = (t & 1) << 7;
	}
	k[0] ^= -hiBit & 225;
	return k;
}
var estimateWindow = (bytes) => {
	if (bytes > 65536) return 8;
	if (bytes > 1024) return 4;
	return 2;
};
var GHASH = class {
	constructor(key, expectedLength) {
		this.blockLen = BLOCK_SIZE$1;
		this.outputLen = BLOCK_SIZE$1;
		this.s0 = 0;
		this.s1 = 0;
		this.s2 = 0;
		this.s3 = 0;
		this.finished = false;
		key = toBytes$1(key);
		abytes$1(key, 16);
		const kView = createView$1(key);
		let k0 = kView.getUint32(0, false);
		let k1 = kView.getUint32(4, false);
		let k2 = kView.getUint32(8, false);
		let k3 = kView.getUint32(12, false);
		const doubles = [];
		for (let i = 0; i < 128; i++) {
			doubles.push({
				s0: swapLE(k0),
				s1: swapLE(k1),
				s2: swapLE(k2),
				s3: swapLE(k3)
			});
			({s0: k0, s1: k1, s2: k2, s3: k3} = mul2$1(k0, k1, k2, k3));
		}
		const W = estimateWindow(expectedLength || 1024);
		if (![
			1,
			2,
			4,
			8
		].includes(W)) throw new Error("ghash: invalid window size, expected 2, 4 or 8");
		this.W = W;
		const windows = 128 / W;
		const windowSize = this.windowSize = 2 ** W;
		const items = [];
		for (let w = 0; w < windows; w++) for (let byte = 0; byte < windowSize; byte++) {
			let s0 = 0, s1 = 0, s2 = 0, s3 = 0;
			for (let j = 0; j < W; j++) {
				if (!(byte >>> W - j - 1 & 1)) continue;
				const { s0: d0, s1: d1, s2: d2, s3: d3 } = doubles[W * w + j];
				s0 ^= d0, s1 ^= d1, s2 ^= d2, s3 ^= d3;
			}
			items.push({
				s0,
				s1,
				s2,
				s3
			});
		}
		this.t = items;
	}
	_updateBlock(s0, s1, s2, s3) {
		s0 ^= this.s0, s1 ^= this.s1, s2 ^= this.s2, s3 ^= this.s3;
		const { W, t, windowSize } = this;
		let o0 = 0, o1 = 0, o2 = 0, o3 = 0;
		const mask = (1 << W) - 1;
		let w = 0;
		for (const num of [
			s0,
			s1,
			s2,
			s3
		]) for (let bytePos = 0; bytePos < 4; bytePos++) {
			const byte = num >>> 8 * bytePos & 255;
			for (let bitPos = 8 / W - 1; bitPos >= 0; bitPos--) {
				const bit = byte >>> W * bitPos & mask;
				const { s0: e0, s1: e1, s2: e2, s3: e3 } = t[w * windowSize + bit];
				o0 ^= e0, o1 ^= e1, o2 ^= e2, o3 ^= e3;
				w += 1;
			}
		}
		this.s0 = o0;
		this.s1 = o1;
		this.s2 = o2;
		this.s3 = o3;
	}
	update(data) {
		aexists$1(this);
		data = toBytes$1(data);
		abytes$1(data);
		const b32 = u32(data);
		const blocks = Math.floor(data.length / BLOCK_SIZE$1);
		const left = data.length % BLOCK_SIZE$1;
		for (let i = 0; i < blocks; i++) this._updateBlock(b32[i * 4 + 0], b32[i * 4 + 1], b32[i * 4 + 2], b32[i * 4 + 3]);
		if (left) {
			ZEROS16.set(data.subarray(blocks * BLOCK_SIZE$1));
			this._updateBlock(ZEROS32[0], ZEROS32[1], ZEROS32[2], ZEROS32[3]);
			clean$1(ZEROS32);
		}
		return this;
	}
	destroy() {
		const { t } = this;
		for (const elm of t) elm.s0 = 0, elm.s1 = 0, elm.s2 = 0, elm.s3 = 0;
	}
	digestInto(out) {
		aexists$1(this);
		aoutput$1(out, this);
		this.finished = true;
		const { s0, s1, s2, s3 } = this;
		const o32 = u32(out);
		o32[0] = s0;
		o32[1] = s1;
		o32[2] = s2;
		o32[3] = s3;
		return out;
	}
	digest() {
		const res = new Uint8Array(BLOCK_SIZE$1);
		this.digestInto(res);
		this.destroy();
		return res;
	}
};
var Polyval = class extends GHASH {
	constructor(key, expectedLength) {
		key = toBytes$1(key);
		abytes$1(key);
		const ghKey = _toGHASHKey(copyBytes(key));
		super(ghKey, expectedLength);
		clean$1(ghKey);
	}
	update(data) {
		data = toBytes$1(data);
		aexists$1(this);
		const b32 = u32(data);
		const left = data.length % BLOCK_SIZE$1;
		const blocks = Math.floor(data.length / BLOCK_SIZE$1);
		for (let i = 0; i < blocks; i++) this._updateBlock(swapLE(b32[i * 4 + 3]), swapLE(b32[i * 4 + 2]), swapLE(b32[i * 4 + 1]), swapLE(b32[i * 4 + 0]));
		if (left) {
			ZEROS16.set(data.subarray(blocks * BLOCK_SIZE$1));
			this._updateBlock(swapLE(ZEROS32[3]), swapLE(ZEROS32[2]), swapLE(ZEROS32[1]), swapLE(ZEROS32[0]));
			clean$1(ZEROS32);
		}
		return this;
	}
	digestInto(out) {
		aexists$1(this);
		aoutput$1(out, this);
		this.finished = true;
		const { s0, s1, s2, s3 } = this;
		const o32 = u32(out);
		o32[0] = s0;
		o32[1] = s1;
		o32[2] = s2;
		o32[3] = s3;
		return out.reverse();
	}
};
function wrapConstructorWithKey(hashCons) {
	const hashC = (msg, key) => hashCons(key, msg.length).update(toBytes$1(msg)).digest();
	const tmp = hashCons(/* @__PURE__ */ new Uint8Array(16), 0);
	hashC.outputLen = tmp.outputLen;
	hashC.blockLen = tmp.blockLen;
	hashC.create = (key, expectedLength) => hashCons(key, expectedLength);
	return hashC;
}
/** GHash MAC for AES-GCM. */
var ghash = wrapConstructorWithKey((key, expectedLength) => new GHASH(key, expectedLength));
wrapConstructorWithKey((key, expectedLength) => new Polyval(key, expectedLength));
// node_modules/@noble/ciphers/esm/aes.js
/**
* [AES](https://en.wikipedia.org/wiki/Advanced_Encryption_Standard)
* a.k.a. Advanced Encryption Standard
* is a variant of Rijndael block cipher, standardized by NIST in 2001.
* We provide the fastest available pure JS implementation.
*
* Data is split into 128-bit blocks. Encrypted in 10/12/14 rounds (128/192/256 bits). In every round:
* 1. **S-box**, table substitution
* 2. **Shift rows**, cyclic shift left of all rows of data array
* 3. **Mix columns**, multiplying every column by fixed polynomial
* 4. **Add round key**, round_key xor i-th column of array
*
* Check out [FIPS-197](https://csrc.nist.gov/files/pubs/fips/197/final/docs/fips-197.pdf)
* and [original proposal](https://csrc.nist.gov/csrc/media/projects/cryptographic-standards-and-guidelines/documents/aes-development/rijndael-ammended.pdf)
* @module
*/
var BLOCK_SIZE = 16;
var BLOCK_SIZE32 = 4;
var EMPTY_BLOCK = /* @__PURE__ */ new Uint8Array(BLOCK_SIZE);
var POLY = 283;
function mul2(n) {
	return n << 1 ^ POLY & -(n >> 7);
}
function mul(a, b) {
	let res = 0;
	for (; b > 0; b >>= 1) {
		res ^= a & -(b & 1);
		a = mul2(a);
	}
	return res;
}
var sbox = /* @__PURE__ */ (() => {
	const t = /* @__PURE__ */ new Uint8Array(256);
	for (let i = 0, x = 1; i < 256; i++, x ^= mul2(x)) t[i] = x;
	const box = /* @__PURE__ */ new Uint8Array(256);
	box[0] = 99;
	for (let i = 0; i < 255; i++) {
		let x = t[255 - i];
		x |= x << 8;
		box[t[i]] = (x ^ x >> 4 ^ x >> 5 ^ x >> 6 ^ x >> 7 ^ 99) & 255;
	}
	clean$1(t);
	return box;
})();
var rotr32_8 = (n) => n << 24 | n >>> 8;
var rotl32_8 = (n) => n << 8 | n >>> 24;
function genTtable(sbox, fn) {
	if (sbox.length !== 256) throw new Error("Wrong sbox length");
	const T0 = (/* @__PURE__ */ new Uint32Array(256)).map((_, j) => fn(sbox[j]));
	const T1 = T0.map(rotl32_8);
	const T2 = T1.map(rotl32_8);
	const T3 = T2.map(rotl32_8);
	const T01 = /* @__PURE__ */ new Uint32Array(65536);
	const T23 = /* @__PURE__ */ new Uint32Array(65536);
	const sbox2 = /* @__PURE__ */ new Uint16Array(65536);
	for (let i = 0; i < 256; i++) for (let j = 0; j < 256; j++) {
		const idx = i * 256 + j;
		T01[idx] = T0[i] ^ T1[j];
		T23[idx] = T2[i] ^ T3[j];
		sbox2[idx] = sbox[i] << 8 | sbox[j];
	}
	return {
		sbox,
		sbox2,
		T0,
		T1,
		T2,
		T3,
		T01,
		T23
	};
}
var tableEncoding = /* @__PURE__ */ genTtable(sbox, (s) => mul(s, 3) << 24 | s << 16 | s << 8 | mul(s, 2));
var xPowers = /* @__PURE__ */ (() => {
	const p = /* @__PURE__ */ new Uint8Array(16);
	for (let i = 0, x = 1; i < 16; i++, x = mul2(x)) p[i] = x;
	return p;
})();
/** Key expansion used in CTR. */
function expandKeyLE(key) {
	abytes$1(key);
	const len = key.length;
	if (![
		16,
		24,
		32
	].includes(len)) throw new Error("aes: invalid key size, should be 16, 24 or 32, got " + len);
	const { sbox2 } = tableEncoding;
	const toClean = [];
	if (!isAligned32(key)) toClean.push(key = copyBytes(key));
	const k32 = u32(key);
	const Nk = k32.length;
	const subByte = (n) => applySbox(sbox2, n, n, n, n);
	const xk = new Uint32Array(len + 28);
	xk.set(k32);
	for (let i = Nk; i < xk.length; i++) {
		let t = xk[i - 1];
		if (i % Nk === 0) t = subByte(rotr32_8(t)) ^ xPowers[i / Nk - 1];
		else if (Nk > 6 && i % Nk === 4) t = subByte(t);
		xk[i] = xk[i - Nk] ^ t;
	}
	clean$1(...toClean);
	return xk;
}
function apply0123(T01, T23, s0, s1, s2, s3) {
	return T01[s0 << 8 & 65280 | s1 >>> 8 & 255] ^ T23[s2 >>> 8 & 65280 | s3 >>> 24 & 255];
}
function applySbox(sbox2, s0, s1, s2, s3) {
	return sbox2[s0 & 255 | s1 & 65280] | sbox2[s2 >>> 16 & 255 | s3 >>> 16 & 65280] << 16;
}
function encrypt(xk, s0, s1, s2, s3) {
	const { sbox2, T01, T23 } = tableEncoding;
	let k = 0;
	s0 ^= xk[k++], s1 ^= xk[k++], s2 ^= xk[k++], s3 ^= xk[k++];
	const rounds = xk.length / 4 - 2;
	for (let i = 0; i < rounds; i++) {
		const t0 = xk[k++] ^ apply0123(T01, T23, s0, s1, s2, s3);
		const t1 = xk[k++] ^ apply0123(T01, T23, s1, s2, s3, s0);
		const t2 = xk[k++] ^ apply0123(T01, T23, s2, s3, s0, s1);
		const t3 = xk[k++] ^ apply0123(T01, T23, s3, s0, s1, s2);
		s0 = t0, s1 = t1, s2 = t2, s3 = t3;
	}
	return {
		s0: xk[k++] ^ applySbox(sbox2, s0, s1, s2, s3),
		s1: xk[k++] ^ applySbox(sbox2, s1, s2, s3, s0),
		s2: xk[k++] ^ applySbox(sbox2, s2, s3, s0, s1),
		s3: xk[k++] ^ applySbox(sbox2, s3, s0, s1, s2)
	};
}
function ctr32(xk, isLE, nonce, src, dst) {
	abytes$1(nonce, BLOCK_SIZE);
	abytes$1(src);
	dst = getOutput(src.length, dst);
	const ctr = nonce;
	const c32 = u32(ctr);
	const view = createView$1(ctr);
	const src32 = u32(src);
	const dst32 = u32(dst);
	const ctrPos = isLE ? 0 : 12;
	const srcLen = src.length;
	let ctrNum = view.getUint32(ctrPos, isLE);
	let { s0, s1, s2, s3 } = encrypt(xk, c32[0], c32[1], c32[2], c32[3]);
	for (let i = 0; i + 4 <= src32.length; i += 4) {
		dst32[i + 0] = src32[i + 0] ^ s0;
		dst32[i + 1] = src32[i + 1] ^ s1;
		dst32[i + 2] = src32[i + 2] ^ s2;
		dst32[i + 3] = src32[i + 3] ^ s3;
		ctrNum = ctrNum + 1 >>> 0;
		view.setUint32(ctrPos, ctrNum, isLE);
		({s0, s1, s2, s3} = encrypt(xk, c32[0], c32[1], c32[2], c32[3]));
	}
	const start = BLOCK_SIZE * Math.floor(src32.length / BLOCK_SIZE32);
	if (start < srcLen) {
		const b32 = new Uint32Array([
			s0,
			s1,
			s2,
			s3
		]);
		const buf = u8$1(b32);
		for (let i = start, pos = 0; i < srcLen; i++, pos++) dst[i] = src[i] ^ buf[pos];
		clean$1(b32);
	}
	return dst;
}
function computeTag(fn, isLE, key, data, AAD) {
	const aadLength = AAD ? AAD.length : 0;
	const h = fn.create(key, data.length + aadLength);
	if (AAD) h.update(AAD);
	const num = u64Lengths(8 * data.length, 8 * aadLength, isLE);
	h.update(data);
	h.update(num);
	const res = h.digest();
	clean$1(num);
	return res;
}
/**
* GCM: Galois/Counter Mode.
* Modern, parallel version of CTR, with MAC.
* Be careful: MACs can be forged.
* Unsafe to use random nonces under the same key, due to collision chance.
* As for nonce size, prefer 12-byte, instead of 8-byte.
*/
var gcm = /* @__PURE__ */ wrapCipher({
	blockSize: 16,
	nonceLength: 12,
	tagLength: 16,
	varSizeNonce: true
}, function aesgcm(key, nonce, AAD) {
	if (nonce.length < 8) throw new Error("aes/gcm: invalid nonce length");
	const tagLength = 16;
	function _computeTag(authKey, tagMask, data) {
		const tag = computeTag(ghash, false, authKey, data, AAD);
		for (let i = 0; i < tagMask.length; i++) tag[i] ^= tagMask[i];
		return tag;
	}
	function deriveKeys() {
		const xk = expandKeyLE(key);
		const authKey = EMPTY_BLOCK.slice();
		const counter = EMPTY_BLOCK.slice();
		ctr32(xk, false, counter, counter, authKey);
		if (nonce.length === 12) counter.set(nonce);
		else {
			const nonceLen = EMPTY_BLOCK.slice();
			setBigUint64$1(createView$1(nonceLen), 8, BigInt(nonce.length * 8), false);
			const g = ghash.create(authKey).update(nonce).update(nonceLen);
			g.digestInto(counter);
			g.destroy();
		}
		return {
			xk,
			authKey,
			counter,
			tagMask: ctr32(xk, false, counter, EMPTY_BLOCK)
		};
	}
	return {
		encrypt(plaintext) {
			const { xk, authKey, counter, tagMask } = deriveKeys();
			const out = new Uint8Array(plaintext.length + tagLength);
			const toClean = [
				xk,
				authKey,
				counter,
				tagMask
			];
			if (!isAligned32(plaintext)) toClean.push(plaintext = copyBytes(plaintext));
			ctr32(xk, false, counter, plaintext, out.subarray(0, plaintext.length));
			const tag = _computeTag(authKey, tagMask, out.subarray(0, out.length - tagLength));
			toClean.push(tag);
			out.set(tag, plaintext.length);
			clean$1(...toClean);
			return out;
		},
		decrypt(ciphertext) {
			const { xk, authKey, counter, tagMask } = deriveKeys();
			const toClean = [
				xk,
				authKey,
				tagMask,
				counter
			];
			if (!isAligned32(ciphertext)) toClean.push(ciphertext = copyBytes(ciphertext));
			const data = ciphertext.subarray(0, -16);
			const passedTag = ciphertext.subarray(-16);
			const tag = _computeTag(authKey, tagMask, data);
			toClean.push(tag);
			if (!equalBytes(tag, passedTag)) throw new Error("aes/gcm: invalid ghash tag");
			const out = ctr32(xk, false, counter, data);
			clean$1(...toClean);
			return out;
		}
	};
});
// node_modules/@noble/hashes/esm/crypto.js
var crypto$1 = typeof globalThis === "object" && "crypto" in globalThis ? globalThis.crypto : void 0;
// node_modules/@noble/hashes/esm/utils.js
/**
* Utilities for hex, bytes, CSPRNG.
* @module
*/
/*! noble-hashes - MIT License (c) 2022 Paul Miller (paulmillr.com) */
/** Checks if something is Uint8Array. Be careful: nodejs Buffer will return true. */
function isBytes(a) {
	return a instanceof Uint8Array || ArrayBuffer.isView(a) && a.constructor.name === "Uint8Array";
}
/** Asserts something is positive integer. */
function anumber(n) {
	if (!Number.isSafeInteger(n) || n < 0) throw new Error("positive integer expected, got " + n);
}
/** Asserts something is Uint8Array. */
function abytes(b, ...lengths) {
	if (!isBytes(b)) throw new Error("Uint8Array expected");
	if (lengths.length > 0 && !lengths.includes(b.length)) throw new Error("Uint8Array expected of length " + lengths + ", got length=" + b.length);
}
/** Asserts something is hash */
function ahash(h) {
	if (typeof h !== "function" || typeof h.create !== "function") throw new Error("Hash should be wrapped by utils.createHasher");
	anumber(h.outputLen);
	anumber(h.blockLen);
}
/** Asserts a hash instance has not been destroyed / finished */
function aexists(instance, checkFinished = true) {
	if (instance.destroyed) throw new Error("Hash instance has been destroyed");
	if (checkFinished && instance.finished) throw new Error("Hash#digest() has already been called");
}
/** Asserts output is properly-sized byte array */
function aoutput(out, instance) {
	abytes(out);
	const min = instance.outputLen;
	if (out.length < min) throw new Error("digestInto() expects output buffer of length at least " + min);
}
/** Zeroize a byte array. Warning: JS provides no guarantees. */
function clean(...arrays) {
	for (let i = 0; i < arrays.length; i++) arrays[i].fill(0);
}
/** Create DataView of an array for easy byte-level manipulation. */
function createView(arr) {
	return new DataView(arr.buffer, arr.byteOffset, arr.byteLength);
}
/** The rotate right (circular right shift) operation for uint32 */
function rotr(word, shift) {
	return word << 32 - shift | word >>> shift;
}
var hasHexBuiltin = /* @__PURE__ */ (() => typeof Uint8Array.from([]).toHex === "function" && typeof Uint8Array.fromHex === "function")();
var hexes = /* @__PURE__ */ Array.from({ length: 256 }, (_, i) => i.toString(16).padStart(2, "0"));
/**
* Convert byte array to hex string. Uses built-in function, when available.
* @example bytesToHex(Uint8Array.from([0xca, 0xfe, 0x01, 0x23])) // 'cafe0123'
*/
function bytesToHex(bytes) {
	abytes(bytes);
	if (hasHexBuiltin) return bytes.toHex();
	let hex = "";
	for (let i = 0; i < bytes.length; i++) hex += hexes[bytes[i]];
	return hex;
}
var asciis = {
	_0: 48,
	_9: 57,
	A: 65,
	F: 70,
	a: 97,
	f: 102
};
function asciiToBase16(ch) {
	if (ch >= asciis._0 && ch <= asciis._9) return ch - asciis._0;
	if (ch >= asciis.A && ch <= asciis.F) return ch - (asciis.A - 10);
	if (ch >= asciis.a && ch <= asciis.f) return ch - (asciis.a - 10);
}
/**
* Convert hex string to byte array. Uses built-in function, when available.
* @example hexToBytes('cafe0123') // Uint8Array.from([0xca, 0xfe, 0x01, 0x23])
*/
function hexToBytes(hex) {
	if (typeof hex !== "string") throw new Error("hex string expected, got " + typeof hex);
	if (hasHexBuiltin) return Uint8Array.fromHex(hex);
	const hl = hex.length;
	const al = hl / 2;
	if (hl % 2) throw new Error("hex string expected, got unpadded hex of length " + hl);
	const array = new Uint8Array(al);
	for (let ai = 0, hi = 0; ai < al; ai++, hi += 2) {
		const n1 = asciiToBase16(hex.charCodeAt(hi));
		const n2 = asciiToBase16(hex.charCodeAt(hi + 1));
		if (n1 === void 0 || n2 === void 0) {
			const char = hex[hi] + hex[hi + 1];
			throw new Error("hex string expected, got non-hex character \"" + char + "\" at index " + hi);
		}
		array[ai] = n1 * 16 + n2;
	}
	return array;
}
/**
* Converts string to bytes using UTF8 encoding.
* @example utf8ToBytes('abc') // Uint8Array.from([97, 98, 99])
*/
function utf8ToBytes(str) {
	if (typeof str !== "string") throw new Error("string expected");
	return new Uint8Array(new TextEncoder().encode(str));
}
/**
* Normalizes (non-hex) string or Uint8Array to Uint8Array.
* Warning: when Uint8Array is passed, it would NOT get copied.
* Keep in mind for future mutable operations.
*/
function toBytes(data) {
	if (typeof data === "string") data = utf8ToBytes(data);
	abytes(data);
	return data;
}
/** Copies several Uint8Arrays into one. */
function concatBytes(...arrays) {
	let sum = 0;
	for (let i = 0; i < arrays.length; i++) {
		const a = arrays[i];
		abytes(a);
		sum += a.length;
	}
	const res = new Uint8Array(sum);
	for (let i = 0, pad = 0; i < arrays.length; i++) {
		const a = arrays[i];
		res.set(a, pad);
		pad += a.length;
	}
	return res;
}
/** For runtime check if class implements interface */
var Hash = class {};
/** Wraps hash function, creating an interface on top of it */
function createHasher(hashCons) {
	const hashC = (msg) => hashCons().update(toBytes(msg)).digest();
	const tmp = hashCons();
	hashC.outputLen = tmp.outputLen;
	hashC.blockLen = tmp.blockLen;
	hashC.create = () => hashCons();
	return hashC;
}
/** Cryptographically secure PRNG. Uses internal OS-level `crypto.getRandomValues`. */
function randomBytes(bytesLength = 32) {
	if (crypto$1 && typeof crypto$1.getRandomValues === "function") return crypto$1.getRandomValues(new Uint8Array(bytesLength));
	if (crypto$1 && typeof crypto$1.randomBytes === "function") return Uint8Array.from(crypto$1.randomBytes(bytesLength));
	throw new Error("crypto.getRandomValues must be defined");
}
// node_modules/@noble/hashes/esm/_md.js
/**
* Internal Merkle-Damgard hash utils.
* @module
*/
/** Polyfill for Safari 14. https://caniuse.com/mdn-javascript_builtins_dataview_setbiguint64 */
function setBigUint64(view, byteOffset, value, isLE) {
	if (typeof view.setBigUint64 === "function") return view.setBigUint64(byteOffset, value, isLE);
	const _32n = BigInt(32);
	const _u32_max = BigInt(0xffffffff);
	const wh = Number(value >> _32n & _u32_max);
	const wl = Number(value & _u32_max);
	const h = isLE ? 4 : 0;
	const l = isLE ? 0 : 4;
	view.setUint32(byteOffset + h, wh, isLE);
	view.setUint32(byteOffset + l, wl, isLE);
}
/** Choice: a ? b : c */
function Chi(a, b, c) {
	return a & b ^ ~a & c;
}
/** Majority function, true if any two inputs is true. */
function Maj(a, b, c) {
	return a & b ^ a & c ^ b & c;
}
/**
* Merkle-Damgard hash construction base class.
* Could be used to create MD5, RIPEMD, SHA1, SHA2.
*/
var HashMD = class extends Hash {
	constructor(blockLen, outputLen, padOffset, isLE) {
		super();
		this.finished = false;
		this.length = 0;
		this.pos = 0;
		this.destroyed = false;
		this.blockLen = blockLen;
		this.outputLen = outputLen;
		this.padOffset = padOffset;
		this.isLE = isLE;
		this.buffer = new Uint8Array(blockLen);
		this.view = createView(this.buffer);
	}
	update(data) {
		aexists(this);
		data = toBytes(data);
		abytes(data);
		const { view, buffer, blockLen } = this;
		const len = data.length;
		for (let pos = 0; pos < len;) {
			const take = Math.min(blockLen - this.pos, len - pos);
			if (take === blockLen) {
				const dataView = createView(data);
				for (; blockLen <= len - pos; pos += blockLen) this.process(dataView, pos);
				continue;
			}
			buffer.set(data.subarray(pos, pos + take), this.pos);
			this.pos += take;
			pos += take;
			if (this.pos === blockLen) {
				this.process(view, 0);
				this.pos = 0;
			}
		}
		this.length += data.length;
		this.roundClean();
		return this;
	}
	digestInto(out) {
		aexists(this);
		aoutput(out, this);
		this.finished = true;
		const { buffer, view, blockLen, isLE } = this;
		let { pos } = this;
		buffer[pos++] = 128;
		clean(this.buffer.subarray(pos));
		if (this.padOffset > blockLen - pos) {
			this.process(view, 0);
			pos = 0;
		}
		for (let i = pos; i < blockLen; i++) buffer[i] = 0;
		setBigUint64(view, blockLen - 8, BigInt(this.length * 8), isLE);
		this.process(view, 0);
		const oview = createView(out);
		const len = this.outputLen;
		if (len % 4) throw new Error("_sha2: outputLen should be aligned to 32bit");
		const outLen = len / 4;
		const state = this.get();
		if (outLen > state.length) throw new Error("_sha2: outputLen bigger than state");
		for (let i = 0; i < outLen; i++) oview.setUint32(4 * i, state[i], isLE);
	}
	digest() {
		const { buffer, outputLen } = this;
		this.digestInto(buffer);
		const res = buffer.slice(0, outputLen);
		this.destroy();
		return res;
	}
	_cloneInto(to) {
		to || (to = new this.constructor());
		to.set(...this.get());
		const { blockLen, buffer, length, finished, destroyed, pos } = this;
		to.destroyed = destroyed;
		to.finished = finished;
		to.length = length;
		to.pos = pos;
		if (length % blockLen) to.buffer.set(buffer);
		return to;
	}
	clone() {
		return this._cloneInto();
	}
};
/**
* Initial SHA-2 state: fractional parts of square roots of first 16 primes 2..53.
* Check out `test/misc/sha2-gen-iv.js` for recomputation guide.
*/
/** Initial SHA256 state. Bits 0..32 of frac part of sqrt of primes 2..19 */
var SHA256_IV = /* @__PURE__ */ Uint32Array.from([
	0x6a09e667,
	0xbb67ae85,
	0x3c6ef372,
	0xa54ff53a,
	0x510e527f,
	0x9b05688c,
	528734635,
	0x5be0cd19
]);
/** Initial SHA384 state. Bits 0..64 of frac part of sqrt of primes 23..53 */
var SHA384_IV = /* @__PURE__ */ Uint32Array.from([
	0xcbbb9d5d,
	0xc1059ed8,
	0x629a292a,
	914150663,
	0x9159015a,
	812702999,
	355462360,
	0xf70e5939,
	0x67332667,
	0xffc00b31,
	0x8eb44a87,
	0x68581511,
	0xdb0c2e0d,
	0x64f98fa7,
	0x47b5481d,
	0xbefa4fa4
]);
/** Initial SHA512 state. Bits 0..64 of frac part of sqrt of primes 2..19 */
var SHA512_IV = /* @__PURE__ */ Uint32Array.from([
	0x6a09e667,
	0xf3bcc908,
	0xbb67ae85,
	0x84caa73b,
	0x3c6ef372,
	0xfe94f82b,
	0xa54ff53a,
	0x5f1d36f1,
	0x510e527f,
	0xade682d1,
	0x9b05688c,
	725511199,
	528734635,
	0xfb41bd6b,
	0x5be0cd19,
	327033209
]);
// node_modules/@noble/hashes/esm/_u64.js
/**
* Internal helpers for u64. BigUint64Array is too slow as per 2025, so we implement it using Uint32Array.
* @todo re-check https://issues.chromium.org/issues/42212588
* @module
*/
var U32_MASK64 = /* @__PURE__ */ BigInt(2 ** 32 - 1);
var _32n = /* @__PURE__ */ BigInt(32);
function fromBig(n, le = false) {
	if (le) return {
		h: Number(n & U32_MASK64),
		l: Number(n >> _32n & U32_MASK64)
	};
	return {
		h: Number(n >> _32n & U32_MASK64) | 0,
		l: Number(n & U32_MASK64) | 0
	};
}
function split(lst, le = false) {
	const len = lst.length;
	let Ah = new Uint32Array(len);
	let Al = new Uint32Array(len);
	for (let i = 0; i < len; i++) {
		const { h, l } = fromBig(lst[i], le);
		[Ah[i], Al[i]] = [h, l];
	}
	return [Ah, Al];
}
var shrSH = (h, _l, s) => h >>> s;
var shrSL = (h, l, s) => h << 32 - s | l >>> s;
var rotrSH = (h, l, s) => h >>> s | l << 32 - s;
var rotrSL = (h, l, s) => h << 32 - s | l >>> s;
var rotrBH = (h, l, s) => h << 64 - s | l >>> s - 32;
var rotrBL = (h, l, s) => h >>> s - 32 | l << 64 - s;
function add(Ah, Al, Bh, Bl) {
	const l = (Al >>> 0) + (Bl >>> 0);
	return {
		h: Ah + Bh + (l / 2 ** 32 | 0) | 0,
		l: l | 0
	};
}
var add3L = (Al, Bl, Cl) => (Al >>> 0) + (Bl >>> 0) + (Cl >>> 0);
var add3H = (low, Ah, Bh, Ch) => Ah + Bh + Ch + (low / 2 ** 32 | 0) | 0;
var add4L = (Al, Bl, Cl, Dl) => (Al >>> 0) + (Bl >>> 0) + (Cl >>> 0) + (Dl >>> 0);
var add4H = (low, Ah, Bh, Ch, Dh) => Ah + Bh + Ch + Dh + (low / 2 ** 32 | 0) | 0;
var add5L = (Al, Bl, Cl, Dl, El) => (Al >>> 0) + (Bl >>> 0) + (Cl >>> 0) + (Dl >>> 0) + (El >>> 0);
var add5H = (low, Ah, Bh, Ch, Dh, Eh) => Ah + Bh + Ch + Dh + Eh + (low / 2 ** 32 | 0) | 0;
// node_modules/@noble/hashes/esm/sha2.js
/**
* SHA2 hash function. A.k.a. sha256, sha384, sha512, sha512_224, sha512_256.
* SHA256 is the fastest hash implementable in JS, even faster than Blake3.
* Check out [RFC 4634](https://datatracker.ietf.org/doc/html/rfc4634) and
* [FIPS 180-4](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.180-4.pdf).
* @module
*/
/**
* Round constants:
* First 32 bits of fractional parts of the cube roots of the first 64 primes 2..311)
*/
var SHA256_K = /* @__PURE__ */ Uint32Array.from([
	0x428a2f98,
	0x71374491,
	0xb5c0fbcf,
	0xe9b5dba5,
	961987163,
	0x59f111f1,
	0x923f82a4,
	0xab1c5ed5,
	0xd807aa98,
	310598401,
	607225278,
	0x550c7dc3,
	0x72be5d74,
	0x80deb1fe,
	0x9bdc06a7,
	0xc19bf174,
	0xe49b69c1,
	0xefbe4786,
	0xfc19dc6,
	604807628,
	770255983,
	0x4a7484aa,
	0x5cb0a9dc,
	0x76f988da,
	0x983e5152,
	0xa831c66d,
	0xb00327c8,
	0xbf597fc7,
	0xc6e00bf3,
	0xd5a79147,
	0x6ca6351,
	338241895,
	666307205,
	773529912,
	0x4d2c6dfc,
	0x53380d13,
	0x650a7354,
	0x766a0abb,
	0x81c2c92e,
	0x92722c85,
	0xa2bfe8a1,
	0xa81a664b,
	0xc24b8b70,
	0xc76c51a3,
	0xd192e819,
	0xd6990624,
	0xf40e3585,
	275423344,
	430227734,
	506948616,
	659060556,
	883997877,
	958139571,
	0x4ed8aa4a,
	0x5b9cca4f,
	0x682e6ff3,
	0x748f82ee,
	0x78a5636f,
	0x84c87814,
	0x8cc70208,
	0x90befffa,
	0xa4506ceb,
	0xbef9a3f7,
	0xc67178f2
]);
/** Reusable temporary buffer. "W" comes straight from spec. */
var SHA256_W = /* @__PURE__ */ new Uint32Array(64);
var SHA256 = class extends HashMD {
	constructor(outputLen = 32) {
		super(64, outputLen, 8, false);
		this.A = SHA256_IV[0] | 0;
		this.B = SHA256_IV[1] | 0;
		this.C = SHA256_IV[2] | 0;
		this.D = SHA256_IV[3] | 0;
		this.E = SHA256_IV[4] | 0;
		this.F = SHA256_IV[5] | 0;
		this.G = SHA256_IV[6] | 0;
		this.H = SHA256_IV[7] | 0;
	}
	get() {
		const { A, B, C, D, E, F, G, H } = this;
		return [
			A,
			B,
			C,
			D,
			E,
			F,
			G,
			H
		];
	}
	set(A, B, C, D, E, F, G, H) {
		this.A = A | 0;
		this.B = B | 0;
		this.C = C | 0;
		this.D = D | 0;
		this.E = E | 0;
		this.F = F | 0;
		this.G = G | 0;
		this.H = H | 0;
	}
	process(view, offset) {
		for (let i = 0; i < 16; i++, offset += 4) SHA256_W[i] = view.getUint32(offset, false);
		for (let i = 16; i < 64; i++) {
			const W15 = SHA256_W[i - 15];
			const W2 = SHA256_W[i - 2];
			const s0 = rotr(W15, 7) ^ rotr(W15, 18) ^ W15 >>> 3;
			const s1 = rotr(W2, 17) ^ rotr(W2, 19) ^ W2 >>> 10;
			SHA256_W[i] = s1 + SHA256_W[i - 7] + s0 + SHA256_W[i - 16] | 0;
		}
		let { A, B, C, D, E, F, G, H } = this;
		for (let i = 0; i < 64; i++) {
			const sigma1 = rotr(E, 6) ^ rotr(E, 11) ^ rotr(E, 25);
			const T1 = H + sigma1 + Chi(E, F, G) + SHA256_K[i] + SHA256_W[i] | 0;
			const T2 = (rotr(A, 2) ^ rotr(A, 13) ^ rotr(A, 22)) + Maj(A, B, C) | 0;
			H = G;
			G = F;
			F = E;
			E = D + T1 | 0;
			D = C;
			C = B;
			B = A;
			A = T1 + T2 | 0;
		}
		A = A + this.A | 0;
		B = B + this.B | 0;
		C = C + this.C | 0;
		D = D + this.D | 0;
		E = E + this.E | 0;
		F = F + this.F | 0;
		G = G + this.G | 0;
		H = H + this.H | 0;
		this.set(A, B, C, D, E, F, G, H);
	}
	roundClean() {
		clean(SHA256_W);
	}
	destroy() {
		this.set(0, 0, 0, 0, 0, 0, 0, 0);
		clean(this.buffer);
	}
};
var K512 = /* @__PURE__ */ (() => split([
	"0x428a2f98d728ae22",
	"0x7137449123ef65cd",
	"0xb5c0fbcfec4d3b2f",
	"0xe9b5dba58189dbbc",
	"0x3956c25bf348b538",
	"0x59f111f1b605d019",
	"0x923f82a4af194f9b",
	"0xab1c5ed5da6d8118",
	"0xd807aa98a3030242",
	"0x12835b0145706fbe",
	"0x243185be4ee4b28c",
	"0x550c7dc3d5ffb4e2",
	"0x72be5d74f27b896f",
	"0x80deb1fe3b1696b1",
	"0x9bdc06a725c71235",
	"0xc19bf174cf692694",
	"0xe49b69c19ef14ad2",
	"0xefbe4786384f25e3",
	"0x0fc19dc68b8cd5b5",
	"0x240ca1cc77ac9c65",
	"0x2de92c6f592b0275",
	"0x4a7484aa6ea6e483",
	"0x5cb0a9dcbd41fbd4",
	"0x76f988da831153b5",
	"0x983e5152ee66dfab",
	"0xa831c66d2db43210",
	"0xb00327c898fb213f",
	"0xbf597fc7beef0ee4",
	"0xc6e00bf33da88fc2",
	"0xd5a79147930aa725",
	"0x06ca6351e003826f",
	"0x142929670a0e6e70",
	"0x27b70a8546d22ffc",
	"0x2e1b21385c26c926",
	"0x4d2c6dfc5ac42aed",
	"0x53380d139d95b3df",
	"0x650a73548baf63de",
	"0x766a0abb3c77b2a8",
	"0x81c2c92e47edaee6",
	"0x92722c851482353b",
	"0xa2bfe8a14cf10364",
	"0xa81a664bbc423001",
	"0xc24b8b70d0f89791",
	"0xc76c51a30654be30",
	"0xd192e819d6ef5218",
	"0xd69906245565a910",
	"0xf40e35855771202a",
	"0x106aa07032bbd1b8",
	"0x19a4c116b8d2d0c8",
	"0x1e376c085141ab53",
	"0x2748774cdf8eeb99",
	"0x34b0bcb5e19b48a8",
	"0x391c0cb3c5c95a63",
	"0x4ed8aa4ae3418acb",
	"0x5b9cca4f7763e373",
	"0x682e6ff3d6b2b8a3",
	"0x748f82ee5defb2fc",
	"0x78a5636f43172f60",
	"0x84c87814a1f0ab72",
	"0x8cc702081a6439ec",
	"0x90befffa23631e28",
	"0xa4506cebde82bde9",
	"0xbef9a3f7b2c67915",
	"0xc67178f2e372532b",
	"0xca273eceea26619c",
	"0xd186b8c721c0c207",
	"0xeada7dd6cde0eb1e",
	"0xf57d4f7fee6ed178",
	"0x06f067aa72176fba",
	"0x0a637dc5a2c898a6",
	"0x113f9804bef90dae",
	"0x1b710b35131c471b",
	"0x28db77f523047d84",
	"0x32caab7b40c72493",
	"0x3c9ebe0a15c9bebc",
	"0x431d67c49c100d4c",
	"0x4cc5d4becb3e42b6",
	"0x597f299cfc657e2a",
	"0x5fcb6fab3ad6faec",
	"0x6c44198c4a475817"
].map((n) => BigInt(n))))();
var SHA512_Kh = /* @__PURE__ */ (() => K512[0])();
var SHA512_Kl = /* @__PURE__ */ (() => K512[1])();
var SHA512_W_H = /* @__PURE__ */ new Uint32Array(80);
var SHA512_W_L = /* @__PURE__ */ new Uint32Array(80);
var SHA512 = class extends HashMD {
	constructor(outputLen = 64) {
		super(128, outputLen, 16, false);
		this.Ah = SHA512_IV[0] | 0;
		this.Al = SHA512_IV[1] | 0;
		this.Bh = SHA512_IV[2] | 0;
		this.Bl = SHA512_IV[3] | 0;
		this.Ch = SHA512_IV[4] | 0;
		this.Cl = SHA512_IV[5] | 0;
		this.Dh = SHA512_IV[6] | 0;
		this.Dl = SHA512_IV[7] | 0;
		this.Eh = SHA512_IV[8] | 0;
		this.El = SHA512_IV[9] | 0;
		this.Fh = SHA512_IV[10] | 0;
		this.Fl = SHA512_IV[11] | 0;
		this.Gh = SHA512_IV[12] | 0;
		this.Gl = SHA512_IV[13] | 0;
		this.Hh = SHA512_IV[14] | 0;
		this.Hl = SHA512_IV[15] | 0;
	}
	get() {
		const { Ah, Al, Bh, Bl, Ch, Cl, Dh, Dl, Eh, El, Fh, Fl, Gh, Gl, Hh, Hl } = this;
		return [
			Ah,
			Al,
			Bh,
			Bl,
			Ch,
			Cl,
			Dh,
			Dl,
			Eh,
			El,
			Fh,
			Fl,
			Gh,
			Gl,
			Hh,
			Hl
		];
	}
	set(Ah, Al, Bh, Bl, Ch, Cl, Dh, Dl, Eh, El, Fh, Fl, Gh, Gl, Hh, Hl) {
		this.Ah = Ah | 0;
		this.Al = Al | 0;
		this.Bh = Bh | 0;
		this.Bl = Bl | 0;
		this.Ch = Ch | 0;
		this.Cl = Cl | 0;
		this.Dh = Dh | 0;
		this.Dl = Dl | 0;
		this.Eh = Eh | 0;
		this.El = El | 0;
		this.Fh = Fh | 0;
		this.Fl = Fl | 0;
		this.Gh = Gh | 0;
		this.Gl = Gl | 0;
		this.Hh = Hh | 0;
		this.Hl = Hl | 0;
	}
	process(view, offset) {
		for (let i = 0; i < 16; i++, offset += 4) {
			SHA512_W_H[i] = view.getUint32(offset);
			SHA512_W_L[i] = view.getUint32(offset += 4);
		}
		for (let i = 16; i < 80; i++) {
			const W15h = SHA512_W_H[i - 15] | 0;
			const W15l = SHA512_W_L[i - 15] | 0;
			const s0h = rotrSH(W15h, W15l, 1) ^ rotrSH(W15h, W15l, 8) ^ shrSH(W15h, W15l, 7);
			const s0l = rotrSL(W15h, W15l, 1) ^ rotrSL(W15h, W15l, 8) ^ shrSL(W15h, W15l, 7);
			const W2h = SHA512_W_H[i - 2] | 0;
			const W2l = SHA512_W_L[i - 2] | 0;
			const s1h = rotrSH(W2h, W2l, 19) ^ rotrBH(W2h, W2l, 61) ^ shrSH(W2h, W2l, 6);
			const SUMl = add4L(s0l, rotrSL(W2h, W2l, 19) ^ rotrBL(W2h, W2l, 61) ^ shrSL(W2h, W2l, 6), SHA512_W_L[i - 7], SHA512_W_L[i - 16]);
			const SUMh = add4H(SUMl, s0h, s1h, SHA512_W_H[i - 7], SHA512_W_H[i - 16]);
			SHA512_W_H[i] = SUMh | 0;
			SHA512_W_L[i] = SUMl | 0;
		}
		let { Ah, Al, Bh, Bl, Ch, Cl, Dh, Dl, Eh, El, Fh, Fl, Gh, Gl, Hh, Hl } = this;
		for (let i = 0; i < 80; i++) {
			const sigma1h = rotrSH(Eh, El, 14) ^ rotrSH(Eh, El, 18) ^ rotrBH(Eh, El, 41);
			const sigma1l = rotrSL(Eh, El, 14) ^ rotrSL(Eh, El, 18) ^ rotrBL(Eh, El, 41);
			const CHIh = Eh & Fh ^ ~Eh & Gh;
			const CHIl = El & Fl ^ ~El & Gl;
			const T1ll = add5L(Hl, sigma1l, CHIl, SHA512_Kl[i], SHA512_W_L[i]);
			const T1h = add5H(T1ll, Hh, sigma1h, CHIh, SHA512_Kh[i], SHA512_W_H[i]);
			const T1l = T1ll | 0;
			const sigma0h = rotrSH(Ah, Al, 28) ^ rotrBH(Ah, Al, 34) ^ rotrBH(Ah, Al, 39);
			const sigma0l = rotrSL(Ah, Al, 28) ^ rotrBL(Ah, Al, 34) ^ rotrBL(Ah, Al, 39);
			const MAJh = Ah & Bh ^ Ah & Ch ^ Bh & Ch;
			const MAJl = Al & Bl ^ Al & Cl ^ Bl & Cl;
			Hh = Gh | 0;
			Hl = Gl | 0;
			Gh = Fh | 0;
			Gl = Fl | 0;
			Fh = Eh | 0;
			Fl = El | 0;
			({h: Eh, l: El} = add(Dh | 0, Dl | 0, T1h | 0, T1l | 0));
			Dh = Ch | 0;
			Dl = Cl | 0;
			Ch = Bh | 0;
			Cl = Bl | 0;
			Bh = Ah | 0;
			Bl = Al | 0;
			const All = add3L(T1l, sigma0l, MAJl);
			Ah = add3H(All, T1h, sigma0h, MAJh);
			Al = All | 0;
		}
		({h: Ah, l: Al} = add(this.Ah | 0, this.Al | 0, Ah | 0, Al | 0));
		({h: Bh, l: Bl} = add(this.Bh | 0, this.Bl | 0, Bh | 0, Bl | 0));
		({h: Ch, l: Cl} = add(this.Ch | 0, this.Cl | 0, Ch | 0, Cl | 0));
		({h: Dh, l: Dl} = add(this.Dh | 0, this.Dl | 0, Dh | 0, Dl | 0));
		({h: Eh, l: El} = add(this.Eh | 0, this.El | 0, Eh | 0, El | 0));
		({h: Fh, l: Fl} = add(this.Fh | 0, this.Fl | 0, Fh | 0, Fl | 0));
		({h: Gh, l: Gl} = add(this.Gh | 0, this.Gl | 0, Gh | 0, Gl | 0));
		({h: Hh, l: Hl} = add(this.Hh | 0, this.Hl | 0, Hh | 0, Hl | 0));
		this.set(Ah, Al, Bh, Bl, Ch, Cl, Dh, Dl, Eh, El, Fh, Fl, Gh, Gl, Hh, Hl);
	}
	roundClean() {
		clean(SHA512_W_H, SHA512_W_L);
	}
	destroy() {
		clean(this.buffer);
		this.set(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
	}
};
var SHA384 = class extends SHA512 {
	constructor() {
		super(48);
		this.Ah = SHA384_IV[0] | 0;
		this.Al = SHA384_IV[1] | 0;
		this.Bh = SHA384_IV[2] | 0;
		this.Bl = SHA384_IV[3] | 0;
		this.Ch = SHA384_IV[4] | 0;
		this.Cl = SHA384_IV[5] | 0;
		this.Dh = SHA384_IV[6] | 0;
		this.Dl = SHA384_IV[7] | 0;
		this.Eh = SHA384_IV[8] | 0;
		this.El = SHA384_IV[9] | 0;
		this.Fh = SHA384_IV[10] | 0;
		this.Fl = SHA384_IV[11] | 0;
		this.Gh = SHA384_IV[12] | 0;
		this.Gl = SHA384_IV[13] | 0;
		this.Hh = SHA384_IV[14] | 0;
		this.Hl = SHA384_IV[15] | 0;
	}
};
/**
* SHA2-256 hash function from RFC 4634.
*
* It is the fastest JS hash, even faster than Blake3.
* To break sha256 using birthday attack, attackers need to try 2^128 hashes.
* BTC network is doing 2^70 hashes/sec (2^95 hashes/year) as per 2025.
*/
var sha256 = /* @__PURE__ */ createHasher(() => new SHA256());
/** SHA2-512 hash function from RFC 4634. */
var sha512 = /* @__PURE__ */ createHasher(() => new SHA512());
/** SHA2-384 hash function from RFC 4634. */
var sha384 = /* @__PURE__ */ createHasher(() => new SHA384());
// node_modules/@noble/hashes/esm/hmac.js
/**
* HMAC: RFC2104 message authentication code.
* @module
*/
var HMAC = class extends Hash {
	constructor(hash, _key) {
		super();
		this.finished = false;
		this.destroyed = false;
		ahash(hash);
		const key = toBytes(_key);
		this.iHash = hash.create();
		if (typeof this.iHash.update !== "function") throw new Error("Expected instance of class which extends utils.Hash");
		this.blockLen = this.iHash.blockLen;
		this.outputLen = this.iHash.outputLen;
		const blockLen = this.blockLen;
		const pad = new Uint8Array(blockLen);
		pad.set(key.length > blockLen ? hash.create().update(key).digest() : key);
		for (let i = 0; i < pad.length; i++) pad[i] ^= 54;
		this.iHash.update(pad);
		this.oHash = hash.create();
		for (let i = 0; i < pad.length; i++) pad[i] ^= 106;
		this.oHash.update(pad);
		clean(pad);
	}
	update(buf) {
		aexists(this);
		this.iHash.update(buf);
		return this;
	}
	digestInto(out) {
		aexists(this);
		abytes(out, this.outputLen);
		this.finished = true;
		this.iHash.digestInto(out);
		this.oHash.update(out);
		this.oHash.digestInto(out);
		this.destroy();
	}
	digest() {
		const out = new Uint8Array(this.oHash.outputLen);
		this.digestInto(out);
		return out;
	}
	_cloneInto(to) {
		to || (to = Object.create(Object.getPrototypeOf(this), {}));
		const { oHash, iHash, finished, destroyed, blockLen, outputLen } = this;
		to = to;
		to.finished = finished;
		to.destroyed = destroyed;
		to.blockLen = blockLen;
		to.outputLen = outputLen;
		to.oHash = oHash._cloneInto(to.oHash);
		to.iHash = iHash._cloneInto(to.iHash);
		return to;
	}
	clone() {
		return this._cloneInto();
	}
	destroy() {
		this.destroyed = true;
		this.oHash.destroy();
		this.iHash.destroy();
	}
};
/**
* HMAC: RFC2104 message authentication code.
* @param hash - function that would be used e.g. sha256
* @param key - message key
* @param message - message data
* @example
* import { hmac } from '@noble/hashes/hmac';
* import { sha256 } from '@noble/hashes/sha2';
* const mac1 = hmac(sha256, 'key', 'message');
*/
var hmac = (hash, key, message) => new HMAC(hash, key).update(message).digest();
hmac.create = (hash, key) => new HMAC(hash, key);
// node_modules/@noble/curves/esm/utils.js
/**
* Hex, bytes and number utilities.
* @module
*/
/*! noble-curves - MIT License (c) 2022 Paul Miller (paulmillr.com) */
var _0n$3 = /* @__PURE__ */ BigInt(0);
var _1n$3 = /* @__PURE__ */ BigInt(1);
function _abool2(value, title = "") {
	if (typeof value !== "boolean") {
		const prefix = title && `"${title}"`;
		throw new Error(prefix + "expected boolean, got type=" + typeof value);
	}
	return value;
}
/** Asserts something is Uint8Array. */
function _abytes2(value, length, title = "") {
	const bytes = isBytes(value);
	const len = value?.length;
	const needsLen = length !== void 0;
	if (!bytes || needsLen && len !== length) {
		const prefix = title && `"${title}" `;
		const ofLen = needsLen ? ` of length ${length}` : "";
		const got = bytes ? `length=${len}` : `type=${typeof value}`;
		throw new Error(prefix + "expected Uint8Array" + ofLen + ", got " + got);
	}
	return value;
}
function numberToHexUnpadded(num) {
	const hex = num.toString(16);
	return hex.length & 1 ? "0" + hex : hex;
}
function hexToNumber(hex) {
	if (typeof hex !== "string") throw new Error("hex string expected, got " + typeof hex);
	return hex === "" ? _0n$3 : BigInt("0x" + hex);
}
function bytesToNumberBE(bytes) {
	return hexToNumber(bytesToHex(bytes));
}
function bytesToNumberLE(bytes) {
	abytes(bytes);
	return hexToNumber(bytesToHex(Uint8Array.from(bytes).reverse()));
}
function numberToBytesBE(n, len) {
	return hexToBytes(n.toString(16).padStart(len * 2, "0"));
}
function numberToBytesLE(n, len) {
	return numberToBytesBE(n, len).reverse();
}
/**
* Takes hex string or Uint8Array, converts to Uint8Array.
* Validates output length.
* Will throw error for other types.
* @param title descriptive title for an error e.g. 'secret key'
* @param hex hex string or Uint8Array
* @param expectedLength optional, will compare to result array's length
* @returns
*/
function ensureBytes(title, hex, expectedLength) {
	let res;
	if (typeof hex === "string") try {
		res = hexToBytes(hex);
	} catch (e) {
		throw new Error(title + " must be hex string or Uint8Array, cause: " + e);
	}
	else if (isBytes(hex)) res = Uint8Array.from(hex);
	else throw new Error(title + " must be hex string or Uint8Array");
	const len = res.length;
	if (typeof expectedLength === "number" && len !== expectedLength) throw new Error(title + " of length " + expectedLength + " expected, got " + len);
	return res;
}
/**
* @example utf8ToBytes('abc') // new Uint8Array([97, 98, 99])
*/
/**
* Converts bytes to string using UTF8 encoding.
* @example bytesToUtf8(Uint8Array.from([97, 98, 99])) // 'abc'
*/
var isPosBig = (n) => typeof n === "bigint" && _0n$3 <= n;
function inRange(n, min, max) {
	return isPosBig(n) && isPosBig(min) && isPosBig(max) && min <= n && n < max;
}
/**
* Asserts min <= n < max. NOTE: It's < max and not <= max.
* @example
* aInRange('x', x, 1n, 256n); // would assume x is in (1n..255n)
*/
function aInRange(title, n, min, max) {
	if (!inRange(n, min, max)) throw new Error("expected valid " + title + ": " + min + " <= n < " + max + ", got " + n);
}
/**
* Calculates amount of bits in a bigint.
* Same as `n.toString(2).length`
* TODO: merge with nLength in modular
*/
function bitLen(n) {
	let len = 0;
	for (; n > _0n$3; n >>= _1n$3, len += 1);
	return len;
}
/**
* Calculate mask for N bits. Not using ** operator with bigints because of old engines.
* Same as BigInt(`0b${Array(i).fill('1').join('')}`)
*/
var bitMask = (n) => (_1n$3 << BigInt(n)) - _1n$3;
/**
* Minimal HMAC-DRBG from NIST 800-90 for RFC6979 sigs.
* @returns function that will call DRBG until 2nd arg returns something meaningful
* @example
*   const drbg = createHmacDRBG<Key>(32, 32, hmac);
*   drbg(seed, bytesToKey); // bytesToKey must return Key or undefined
*/
function createHmacDrbg(hashLen, qByteLen, hmacFn) {
	if (typeof hashLen !== "number" || hashLen < 2) throw new Error("hashLen must be a number");
	if (typeof qByteLen !== "number" || qByteLen < 2) throw new Error("qByteLen must be a number");
	if (typeof hmacFn !== "function") throw new Error("hmacFn must be a function");
	const u8n = (len) => new Uint8Array(len);
	const u8of = (byte) => Uint8Array.of(byte);
	let v = u8n(hashLen);
	let k = u8n(hashLen);
	let i = 0;
	const reset = () => {
		v.fill(1);
		k.fill(0);
		i = 0;
	};
	const h = (...b) => hmacFn(k, v, ...b);
	const reseed = (seed = u8n(0)) => {
		k = h(u8of(0), seed);
		v = h();
		if (seed.length === 0) return;
		k = h(u8of(1), seed);
		v = h();
	};
	const gen = () => {
		if (i++ >= 1e3) throw new Error("drbg: tried 1000 values");
		let len = 0;
		const out = [];
		while (len < qByteLen) {
			v = h();
			const sl = v.slice();
			out.push(sl);
			len += v.length;
		}
		return concatBytes(...out);
	};
	const genUntil = (seed, pred) => {
		reset();
		reseed(seed);
		let res = void 0;
		while (!(res = pred(gen()))) reseed();
		reset();
		return res;
	};
	return genUntil;
}
function _validateObject(object, fields, optFields = {}) {
	if (!object || typeof object !== "object") throw new Error("expected valid options object");
	function checkField(fieldName, expectedType, isOpt) {
		const val = object[fieldName];
		if (isOpt && val === void 0) return;
		const current = typeof val;
		if (current !== expectedType || val === null) throw new Error(`param "${fieldName}" is invalid: expected ${expectedType}, got ${current}`);
	}
	Object.entries(fields).forEach(([k, v]) => checkField(k, v, false));
	Object.entries(optFields).forEach(([k, v]) => checkField(k, v, true));
}
/**
* Memoizes (caches) computation result.
* Uses WeakMap: the value is going auto-cleaned by GC after last reference is removed.
*/
function memoized(fn) {
	const map = /* @__PURE__ */ new WeakMap();
	return (arg, ...args) => {
		const val = map.get(arg);
		if (val !== void 0) return val;
		const computed = fn(arg, ...args);
		map.set(arg, computed);
		return computed;
	};
}
// node_modules/@noble/curves/esm/abstract/modular.js
/**
* Utils for modular division and fields.
* Field over 11 is a finite (Galois) field is integer number operations `mod 11`.
* There is no division: it is replaced by modular multiplicative inverse.
* @module
*/
/*! noble-curves - MIT License (c) 2022 Paul Miller (paulmillr.com) */
var _0n$2 = BigInt(0);
var _1n$2 = BigInt(1);
var _2n$1 = /* @__PURE__ */ BigInt(2);
var _3n$1 = /* @__PURE__ */ BigInt(3);
var _4n$1 = /* @__PURE__ */ BigInt(4);
var _5n = /* @__PURE__ */ BigInt(5);
var _7n = /* @__PURE__ */ BigInt(7);
var _8n = /* @__PURE__ */ BigInt(8);
var _9n = /* @__PURE__ */ BigInt(9);
var _16n = /* @__PURE__ */ BigInt(16);
function mod(a, b) {
	const result = a % b;
	return result >= _0n$2 ? result : b + result;
}
/**
* Inverses number over modulo.
* Implemented using [Euclidean GCD](https://brilliant.org/wiki/extended-euclidean-algorithm/).
*/
function invert(number, modulo) {
	if (number === _0n$2) throw new Error("invert: expected non-zero number");
	if (modulo <= _0n$2) throw new Error("invert: expected positive modulus, got " + modulo);
	let a = mod(number, modulo);
	let b = modulo;
	let x = _0n$2, y = _1n$2, u = _1n$2, v = _0n$2;
	while (a !== _0n$2) {
		const q = b / a;
		const r = b % a;
		const m = x - u * q;
		const n = y - v * q;
		b = a, a = r, x = u, y = v, u = m, v = n;
	}
	if (b !== _1n$2) throw new Error("invert: does not exist");
	return mod(x, modulo);
}
function assertIsSquare(Fp, root, n) {
	if (!Fp.eql(Fp.sqr(root), n)) throw new Error("Cannot find square root");
}
function sqrt3mod4(Fp, n) {
	const p1div4 = (Fp.ORDER + _1n$2) / _4n$1;
	const root = Fp.pow(n, p1div4);
	assertIsSquare(Fp, root, n);
	return root;
}
function sqrt5mod8(Fp, n) {
	const p5div8 = (Fp.ORDER - _5n) / _8n;
	const n2 = Fp.mul(n, _2n$1);
	const v = Fp.pow(n2, p5div8);
	const nv = Fp.mul(n, v);
	const i = Fp.mul(Fp.mul(nv, _2n$1), v);
	const root = Fp.mul(nv, Fp.sub(i, Fp.ONE));
	assertIsSquare(Fp, root, n);
	return root;
}
function sqrt9mod16(P) {
	const Fp_ = Field(P);
	const tn = tonelliShanks(P);
	const c1 = tn(Fp_, Fp_.neg(Fp_.ONE));
	const c2 = tn(Fp_, c1);
	const c3 = tn(Fp_, Fp_.neg(c1));
	const c4 = (P + _7n) / _16n;
	return (Fp, n) => {
		let tv1 = Fp.pow(n, c4);
		let tv2 = Fp.mul(tv1, c1);
		const tv3 = Fp.mul(tv1, c2);
		const tv4 = Fp.mul(tv1, c3);
		const e1 = Fp.eql(Fp.sqr(tv2), n);
		const e2 = Fp.eql(Fp.sqr(tv3), n);
		tv1 = Fp.cmov(tv1, tv2, e1);
		tv2 = Fp.cmov(tv4, tv3, e2);
		const e3 = Fp.eql(Fp.sqr(tv2), n);
		const root = Fp.cmov(tv1, tv2, e3);
		assertIsSquare(Fp, root, n);
		return root;
	};
}
/**
* Tonelli-Shanks square root search algorithm.
* 1. https://eprint.iacr.org/2012/685.pdf (page 12)
* 2. Square Roots from 1; 24, 51, 10 to Dan Shanks
* @param P field order
* @returns function that takes field Fp (created from P) and number n
*/
function tonelliShanks(P) {
	if (P < _3n$1) throw new Error("sqrt is not defined for small field");
	let Q = P - _1n$2;
	let S = 0;
	while (Q % _2n$1 === _0n$2) {
		Q /= _2n$1;
		S++;
	}
	let Z = _2n$1;
	const _Fp = Field(P);
	while (FpLegendre(_Fp, Z) === 1) if (Z++ > 1e3) throw new Error("Cannot find square root: probably non-prime P");
	if (S === 1) return sqrt3mod4;
	let cc = _Fp.pow(Z, Q);
	const Q1div2 = (Q + _1n$2) / _2n$1;
	return function tonelliSlow(Fp, n) {
		if (Fp.is0(n)) return n;
		if (FpLegendre(Fp, n) !== 1) throw new Error("Cannot find square root");
		let M = S;
		let c = Fp.mul(Fp.ONE, cc);
		let t = Fp.pow(n, Q);
		let R = Fp.pow(n, Q1div2);
		while (!Fp.eql(t, Fp.ONE)) {
			if (Fp.is0(t)) return Fp.ZERO;
			let i = 1;
			let t_tmp = Fp.sqr(t);
			while (!Fp.eql(t_tmp, Fp.ONE)) {
				i++;
				t_tmp = Fp.sqr(t_tmp);
				if (i === M) throw new Error("Cannot find square root");
			}
			const exponent = _1n$2 << BigInt(M - i - 1);
			const b = Fp.pow(c, exponent);
			M = i;
			c = Fp.sqr(b);
			t = Fp.mul(t, c);
			R = Fp.mul(R, b);
		}
		return R;
	};
}
/**
* Square root for a finite field. Will try optimized versions first:
*
* 1. P ≡ 3 (mod 4)
* 2. P ≡ 5 (mod 8)
* 3. P ≡ 9 (mod 16)
* 4. Tonelli-Shanks algorithm
*
* Different algorithms can give different roots, it is up to user to decide which one they want.
* For example there is FpSqrtOdd/FpSqrtEven to choice root based on oddness (used for hash-to-curve).
*/
function FpSqrt(P) {
	if (P % _4n$1 === _3n$1) return sqrt3mod4;
	if (P % _8n === _5n) return sqrt5mod8;
	if (P % _16n === _9n) return sqrt9mod16(P);
	return tonelliShanks(P);
}
var FIELD_FIELDS = [
	"create",
	"isValid",
	"is0",
	"neg",
	"inv",
	"sqrt",
	"sqr",
	"eql",
	"add",
	"sub",
	"mul",
	"pow",
	"div",
	"addN",
	"subN",
	"mulN",
	"sqrN"
];
function validateField(field) {
	_validateObject(field, FIELD_FIELDS.reduce((map, val) => {
		map[val] = "function";
		return map;
	}, {
		ORDER: "bigint",
		MASK: "bigint",
		BYTES: "number",
		BITS: "number"
	}));
	return field;
}
/**
* Same as `pow` but for Fp: non-constant-time.
* Unsafe in some contexts: uses ladder, so can expose bigint bits.
*/
function FpPow(Fp, num, power) {
	if (power < _0n$2) throw new Error("invalid exponent, negatives unsupported");
	if (power === _0n$2) return Fp.ONE;
	if (power === _1n$2) return num;
	let p = Fp.ONE;
	let d = num;
	while (power > _0n$2) {
		if (power & _1n$2) p = Fp.mul(p, d);
		d = Fp.sqr(d);
		power >>= _1n$2;
	}
	return p;
}
/**
* Efficiently invert an array of Field elements.
* Exception-free. Will return `undefined` for 0 elements.
* @param passZero map 0 to 0 (instead of undefined)
*/
function FpInvertBatch(Fp, nums, passZero = false) {
	const inverted = new Array(nums.length).fill(passZero ? Fp.ZERO : void 0);
	const multipliedAcc = nums.reduce((acc, num, i) => {
		if (Fp.is0(num)) return acc;
		inverted[i] = acc;
		return Fp.mul(acc, num);
	}, Fp.ONE);
	const invertedAcc = Fp.inv(multipliedAcc);
	nums.reduceRight((acc, num, i) => {
		if (Fp.is0(num)) return acc;
		inverted[i] = Fp.mul(acc, inverted[i]);
		return Fp.mul(acc, num);
	}, invertedAcc);
	return inverted;
}
/**
* Legendre symbol.
* Legendre constant is used to calculate Legendre symbol (a | p)
* which denotes the value of a^((p-1)/2) (mod p).
*
* * (a | p) ≡ 1    if a is a square (mod p), quadratic residue
* * (a | p) ≡ -1   if a is not a square (mod p), quadratic non residue
* * (a | p) ≡ 0    if a ≡ 0 (mod p)
*/
function FpLegendre(Fp, n) {
	const p1mod2 = (Fp.ORDER - _1n$2) / _2n$1;
	const powered = Fp.pow(n, p1mod2);
	const yes = Fp.eql(powered, Fp.ONE);
	const zero = Fp.eql(powered, Fp.ZERO);
	const no = Fp.eql(powered, Fp.neg(Fp.ONE));
	if (!yes && !zero && !no) throw new Error("invalid Legendre symbol result");
	return yes ? 1 : zero ? 0 : -1;
}
function nLength(n, nBitLength) {
	if (nBitLength !== void 0) anumber(nBitLength);
	const _nBitLength = nBitLength !== void 0 ? nBitLength : n.toString(2).length;
	return {
		nBitLength: _nBitLength,
		nByteLength: Math.ceil(_nBitLength / 8)
	};
}
/**
* Creates a finite field. Major performance optimizations:
* * 1. Denormalized operations like mulN instead of mul.
* * 2. Identical object shape: never add or remove keys.
* * 3. `Object.freeze`.
* Fragile: always run a benchmark on a change.
* Security note: operations don't check 'isValid' for all elements for performance reasons,
* it is caller responsibility to check this.
* This is low-level code, please make sure you know what you're doing.
*
* Note about field properties:
* * CHARACTERISTIC p = prime number, number of elements in main subgroup.
* * ORDER q = similar to cofactor in curves, may be composite `q = p^m`.
*
* @param ORDER field order, probably prime, or could be composite
* @param bitLen how many bits the field consumes
* @param isLE (default: false) if encoding / decoding should be in little-endian
* @param redef optional faster redefinitions of sqrt and other methods
*/
function Field(ORDER, bitLenOrOpts, isLE = false, opts = {}) {
	if (ORDER <= _0n$2) throw new Error("invalid field: expected ORDER > 0, got " + ORDER);
	let _nbitLength = void 0;
	let _sqrt = void 0;
	let modFromBytes = false;
	let allowedLengths = void 0;
	if (typeof bitLenOrOpts === "object" && bitLenOrOpts != null) {
		if (opts.sqrt || isLE) throw new Error("cannot specify opts in two arguments");
		const _opts = bitLenOrOpts;
		if (_opts.BITS) _nbitLength = _opts.BITS;
		if (_opts.sqrt) _sqrt = _opts.sqrt;
		if (typeof _opts.isLE === "boolean") isLE = _opts.isLE;
		if (typeof _opts.modFromBytes === "boolean") modFromBytes = _opts.modFromBytes;
		allowedLengths = _opts.allowedLengths;
	} else {
		if (typeof bitLenOrOpts === "number") _nbitLength = bitLenOrOpts;
		if (opts.sqrt) _sqrt = opts.sqrt;
	}
	const { nBitLength: BITS, nByteLength: BYTES } = nLength(ORDER, _nbitLength);
	if (BYTES > 2048) throw new Error("invalid field: expected ORDER of <= 2048 bytes");
	let sqrtP;
	const f = Object.freeze({
		ORDER,
		isLE,
		BITS,
		BYTES,
		MASK: bitMask(BITS),
		ZERO: _0n$2,
		ONE: _1n$2,
		allowedLengths,
		create: (num) => mod(num, ORDER),
		isValid: (num) => {
			if (typeof num !== "bigint") throw new Error("invalid field element: expected bigint, got " + typeof num);
			return _0n$2 <= num && num < ORDER;
		},
		is0: (num) => num === _0n$2,
		isValidNot0: (num) => !f.is0(num) && f.isValid(num),
		isOdd: (num) => (num & _1n$2) === _1n$2,
		neg: (num) => mod(-num, ORDER),
		eql: (lhs, rhs) => lhs === rhs,
		sqr: (num) => mod(num * num, ORDER),
		add: (lhs, rhs) => mod(lhs + rhs, ORDER),
		sub: (lhs, rhs) => mod(lhs - rhs, ORDER),
		mul: (lhs, rhs) => mod(lhs * rhs, ORDER),
		pow: (num, power) => FpPow(f, num, power),
		div: (lhs, rhs) => mod(lhs * invert(rhs, ORDER), ORDER),
		sqrN: (num) => num * num,
		addN: (lhs, rhs) => lhs + rhs,
		subN: (lhs, rhs) => lhs - rhs,
		mulN: (lhs, rhs) => lhs * rhs,
		inv: (num) => invert(num, ORDER),
		sqrt: _sqrt || ((n) => {
			if (!sqrtP) sqrtP = FpSqrt(ORDER);
			return sqrtP(f, n);
		}),
		toBytes: (num) => isLE ? numberToBytesLE(num, BYTES) : numberToBytesBE(num, BYTES),
		fromBytes: (bytes, skipValidation = true) => {
			if (allowedLengths) {
				if (!allowedLengths.includes(bytes.length) || bytes.length > BYTES) throw new Error("Field.fromBytes: expected " + allowedLengths + " bytes, got " + bytes.length);
				const padded = new Uint8Array(BYTES);
				padded.set(bytes, isLE ? 0 : padded.length - bytes.length);
				bytes = padded;
			}
			if (bytes.length !== BYTES) throw new Error("Field.fromBytes: expected " + BYTES + " bytes, got " + bytes.length);
			let scalar = isLE ? bytesToNumberLE(bytes) : bytesToNumberBE(bytes);
			if (modFromBytes) scalar = mod(scalar, ORDER);
			if (!skipValidation) {
				if (!f.isValid(scalar)) throw new Error("invalid field element: outside of range 0..ORDER");
			}
			return scalar;
		},
		invertBatch: (lst) => FpInvertBatch(f, lst),
		cmov: (a, b, c) => c ? b : a
	});
	return Object.freeze(f);
}
/**
* Returns total number of bytes consumed by the field element.
* For example, 32 bytes for usual 256-bit weierstrass curve.
* @param fieldOrder number of field elements, usually CURVE.n
* @returns byte length of field
*/
function getFieldBytesLength(fieldOrder) {
	if (typeof fieldOrder !== "bigint") throw new Error("field order must be bigint");
	const bitLength = fieldOrder.toString(2).length;
	return Math.ceil(bitLength / 8);
}
/**
* Returns minimal amount of bytes that can be safely reduced
* by field order.
* Should be 2^-128 for 128-bit curve such as P256.
* @param fieldOrder number of field elements, usually CURVE.n
* @returns byte length of target hash
*/
function getMinHashLength(fieldOrder) {
	const length = getFieldBytesLength(fieldOrder);
	return length + Math.ceil(length / 2);
}
/**
* "Constant-time" private key generation utility.
* Can take (n + n/2) or more bytes of uniform input e.g. from CSPRNG or KDF
* and convert them into private scalar, with the modulo bias being negligible.
* Needs at least 48 bytes of input for 32-byte private key.
* https://research.kudelskisecurity.com/2020/07/28/the-definitive-guide-to-modulo-bias-and-how-to-avoid-it/
* FIPS 186-5, A.2 https://csrc.nist.gov/publications/detail/fips/186/5/final
* RFC 9380, https://www.rfc-editor.org/rfc/rfc9380#section-5
* @param hash hash output from SHA3 or a similar function
* @param groupOrder size of subgroup - (e.g. secp256k1.CURVE.n)
* @param isLE interpret hash bytes as LE num
* @returns valid private scalar
*/
function mapHashToField(key, fieldOrder, isLE = false) {
	const len = key.length;
	const fieldLen = getFieldBytesLength(fieldOrder);
	const minLen = getMinHashLength(fieldOrder);
	if (len < 16 || len < minLen || len > 1024) throw new Error("expected " + minLen + "-1024 bytes of input, got " + len);
	const reduced = mod(isLE ? bytesToNumberLE(key) : bytesToNumberBE(key), fieldOrder - _1n$2) + _1n$2;
	return isLE ? numberToBytesLE(reduced, fieldLen) : numberToBytesBE(reduced, fieldLen);
}
// node_modules/@noble/curves/esm/abstract/curve.js
/**
* Methods for elliptic curve multiplication by scalars.
* Contains wNAF, pippenger.
* @module
*/
/*! noble-curves - MIT License (c) 2022 Paul Miller (paulmillr.com) */
var _0n$1 = BigInt(0);
var _1n$1 = BigInt(1);
function negateCt(condition, item) {
	const neg = item.negate();
	return condition ? neg : item;
}
/**
* Takes a bunch of Projective Points but executes only one
* inversion on all of them. Inversion is very slow operation,
* so this improves performance massively.
* Optimization: converts a list of projective points to a list of identical points with Z=1.
*/
function normalizeZ(c, points) {
	const invertedZs = FpInvertBatch(c.Fp, points.map((p) => p.Z));
	return points.map((p, i) => c.fromAffine(p.toAffine(invertedZs[i])));
}
function validateW(W, bits) {
	if (!Number.isSafeInteger(W) || W <= 0 || W > bits) throw new Error("invalid window size, expected [1.." + bits + "], got W=" + W);
}
function calcWOpts(W, scalarBits) {
	validateW(W, scalarBits);
	const windows = Math.ceil(scalarBits / W) + 1;
	const windowSize = 2 ** (W - 1);
	const maxNumber = 2 ** W;
	return {
		windows,
		windowSize,
		mask: bitMask(W),
		maxNumber,
		shiftBy: BigInt(W)
	};
}
function calcOffsets(n, window, wOpts) {
	const { windowSize, mask, maxNumber, shiftBy } = wOpts;
	let wbits = Number(n & mask);
	let nextN = n >> shiftBy;
	if (wbits > windowSize) {
		wbits -= maxNumber;
		nextN += _1n$1;
	}
	const offsetStart = window * windowSize;
	const offset = offsetStart + Math.abs(wbits) - 1;
	const isZero = wbits === 0;
	const isNeg = wbits < 0;
	const isNegF = window % 2 !== 0;
	return {
		nextN,
		offset,
		isZero,
		isNeg,
		isNegF,
		offsetF: offsetStart
	};
}
function validateMSMPoints(points, c) {
	if (!Array.isArray(points)) throw new Error("array expected");
	points.forEach((p, i) => {
		if (!(p instanceof c)) throw new Error("invalid point at index " + i);
	});
}
function validateMSMScalars(scalars, field) {
	if (!Array.isArray(scalars)) throw new Error("array of scalars expected");
	scalars.forEach((s, i) => {
		if (!field.isValid(s)) throw new Error("invalid scalar at index " + i);
	});
}
var pointPrecomputes = /* @__PURE__ */ new WeakMap();
var pointWindowSizes = /* @__PURE__ */ new WeakMap();
function getW(P) {
	return pointWindowSizes.get(P) || 1;
}
function assert0(n) {
	if (n !== _0n$1) throw new Error("invalid wNAF");
}
/**
* Elliptic curve multiplication of Point by scalar. Fragile.
* Table generation takes **30MB of ram and 10ms on high-end CPU**,
* but may take much longer on slow devices. Actual generation will happen on
* first call of `multiply()`. By default, `BASE` point is precomputed.
*
* Scalars should always be less than curve order: this should be checked inside of a curve itself.
* Creates precomputation tables for fast multiplication:
* - private scalar is split by fixed size windows of W bits
* - every window point is collected from window's table & added to accumulator
* - since windows are different, same point inside tables won't be accessed more than once per calc
* - each multiplication is 'Math.ceil(CURVE_ORDER / 𝑊) + 1' point additions (fixed for any scalar)
* - +1 window is neccessary for wNAF
* - wNAF reduces table size: 2x less memory + 2x faster generation, but 10% slower multiplication
*
* @todo Research returning 2d JS array of windows, instead of a single window.
* This would allow windows to be in different memory locations
*/
var wNAF = class {
	constructor(Point, bits) {
		this.BASE = Point.BASE;
		this.ZERO = Point.ZERO;
		this.Fn = Point.Fn;
		this.bits = bits;
	}
	_unsafeLadder(elm, n, p = this.ZERO) {
		let d = elm;
		while (n > _0n$1) {
			if (n & _1n$1) p = p.add(d);
			d = d.double();
			n >>= _1n$1;
		}
		return p;
	}
	/**
	* Creates a wNAF precomputation window. Used for caching.
	* Default window size is set by `utils.precompute()` and is equal to 8.
	* Number of precomputed points depends on the curve size:
	* 2^(𝑊−1) * (Math.ceil(𝑛 / 𝑊) + 1), where:
	* - 𝑊 is the window size
	* - 𝑛 is the bitlength of the curve order.
	* For a 256-bit curve and window size 8, the number of precomputed points is 128 * 33 = 4224.
	* @param point Point instance
	* @param W window size
	* @returns precomputed point tables flattened to a single array
	*/
	precomputeWindow(point, W) {
		const { windows, windowSize } = calcWOpts(W, this.bits);
		const points = [];
		let p = point;
		let base = p;
		for (let window = 0; window < windows; window++) {
			base = p;
			points.push(base);
			for (let i = 1; i < windowSize; i++) {
				base = base.add(p);
				points.push(base);
			}
			p = base.double();
		}
		return points;
	}
	/**
	* Implements ec multiplication using precomputed tables and w-ary non-adjacent form.
	* More compact implementation:
	* https://github.com/paulmillr/noble-secp256k1/blob/47cb1669b6e506ad66b35fe7d76132ae97465da2/index.ts#L502-L541
	* @returns real and fake (for const-time) points
	*/
	wNAF(W, precomputes, n) {
		if (!this.Fn.isValid(n)) throw new Error("invalid scalar");
		let p = this.ZERO;
		let f = this.BASE;
		const wo = calcWOpts(W, this.bits);
		for (let window = 0; window < wo.windows; window++) {
			const { nextN, offset, isZero, isNeg, isNegF, offsetF } = calcOffsets(n, window, wo);
			n = nextN;
			if (isZero) f = f.add(negateCt(isNegF, precomputes[offsetF]));
			else p = p.add(negateCt(isNeg, precomputes[offset]));
		}
		assert0(n);
		return {
			p,
			f
		};
	}
	/**
	* Implements ec unsafe (non const-time) multiplication using precomputed tables and w-ary non-adjacent form.
	* @param acc accumulator point to add result of multiplication
	* @returns point
	*/
	wNAFUnsafe(W, precomputes, n, acc = this.ZERO) {
		const wo = calcWOpts(W, this.bits);
		for (let window = 0; window < wo.windows; window++) {
			if (n === _0n$1) break;
			const { nextN, offset, isZero, isNeg } = calcOffsets(n, window, wo);
			n = nextN;
			if (isZero) continue;
			else {
				const item = precomputes[offset];
				acc = acc.add(isNeg ? item.negate() : item);
			}
		}
		assert0(n);
		return acc;
	}
	getPrecomputes(W, point, transform) {
		let comp = pointPrecomputes.get(point);
		if (!comp) {
			comp = this.precomputeWindow(point, W);
			if (W !== 1) {
				if (typeof transform === "function") comp = transform(comp);
				pointPrecomputes.set(point, comp);
			}
		}
		return comp;
	}
	cached(point, scalar, transform) {
		const W = getW(point);
		return this.wNAF(W, this.getPrecomputes(W, point, transform), scalar);
	}
	unsafe(point, scalar, transform, prev) {
		const W = getW(point);
		if (W === 1) return this._unsafeLadder(point, scalar, prev);
		return this.wNAFUnsafe(W, this.getPrecomputes(W, point, transform), scalar, prev);
	}
	createCache(P, W) {
		validateW(W, this.bits);
		pointWindowSizes.set(P, W);
		pointPrecomputes.delete(P);
	}
	hasCache(elm) {
		return getW(elm) !== 1;
	}
};
/**
* Endomorphism-specific multiplication for Koblitz curves.
* Cost: 128 dbl, 0-256 adds.
*/
function mulEndoUnsafe(Point, point, k1, k2) {
	let acc = point;
	let p1 = Point.ZERO;
	let p2 = Point.ZERO;
	while (k1 > _0n$1 || k2 > _0n$1) {
		if (k1 & _1n$1) p1 = p1.add(acc);
		if (k2 & _1n$1) p2 = p2.add(acc);
		acc = acc.double();
		k1 >>= _1n$1;
		k2 >>= _1n$1;
	}
	return {
		p1,
		p2
	};
}
/**
* Pippenger algorithm for multi-scalar multiplication (MSM, Pa + Qb + Rc + ...).
* 30x faster vs naive addition on L=4096, 10x faster than precomputes.
* For N=254bit, L=1, it does: 1024 ADD + 254 DBL. For L=5: 1536 ADD + 254 DBL.
* Algorithmically constant-time (for same L), even when 1 point + scalar, or when scalar = 0.
* @param c Curve Point constructor
* @param fieldN field over CURVE.N - important that it's not over CURVE.P
* @param points array of L curve points
* @param scalars array of L scalars (aka secret keys / bigints)
*/
function pippenger(c, fieldN, points, scalars) {
	validateMSMPoints(points, c);
	validateMSMScalars(scalars, fieldN);
	const plength = points.length;
	const slength = scalars.length;
	if (plength !== slength) throw new Error("arrays of points and scalars must have equal length");
	const zero = c.ZERO;
	const wbits = bitLen(BigInt(plength));
	let windowSize = 1;
	if (wbits > 12) windowSize = wbits - 3;
	else if (wbits > 4) windowSize = wbits - 2;
	else if (wbits > 0) windowSize = 2;
	const MASK = bitMask(windowSize);
	const buckets = new Array(Number(MASK) + 1).fill(zero);
	const lastBits = Math.floor((fieldN.BITS - 1) / windowSize) * windowSize;
	let sum = zero;
	for (let i = lastBits; i >= 0; i -= windowSize) {
		buckets.fill(zero);
		for (let j = 0; j < slength; j++) {
			const scalar = scalars[j];
			const wbits = Number(scalar >> BigInt(i) & MASK);
			buckets[wbits] = buckets[wbits].add(points[j]);
		}
		let resI = zero;
		for (let j = buckets.length - 1, sumI = zero; j > 0; j--) {
			sumI = sumI.add(buckets[j]);
			resI = resI.add(sumI);
		}
		sum = sum.add(resI);
		if (i !== 0) for (let j = 0; j < windowSize; j++) sum = sum.double();
	}
	return sum;
}
function createField(order, field, isLE) {
	if (field) {
		if (field.ORDER !== order) throw new Error("Field.ORDER must match order: Fp == p, Fn == n");
		validateField(field);
		return field;
	} else return Field(order, { isLE });
}
/** Validates CURVE opts and creates fields */
function _createCurveFields(type, CURVE, curveOpts = {}, FpFnLE) {
	if (FpFnLE === void 0) FpFnLE = type === "edwards";
	if (!CURVE || typeof CURVE !== "object") throw new Error(`expected valid ${type} CURVE object`);
	for (const p of [
		"p",
		"n",
		"h"
	]) {
		const val = CURVE[p];
		if (!(typeof val === "bigint" && val > _0n$1)) throw new Error(`CURVE.${p} must be positive bigint`);
	}
	const Fp = createField(CURVE.p, curveOpts.Fp, FpFnLE);
	const Fn = createField(CURVE.n, curveOpts.Fn, FpFnLE);
	const params = [
		"Gx",
		"Gy",
		"a",
		type === "weierstrass" ? "b" : "d"
	];
	for (const p of params) if (!Fp.isValid(CURVE[p])) throw new Error(`CURVE.${p} must be valid field element of CURVE.Fp`);
	CURVE = Object.freeze(Object.assign({}, CURVE));
	return {
		CURVE,
		Fp,
		Fn
	};
}
// node_modules/@noble/curves/esm/abstract/weierstrass.js
/**
* Short Weierstrass curve methods. The formula is: y² = x³ + ax + b.
*
* ### Design rationale for types
*
* * Interaction between classes from different curves should fail:
*   `k256.Point.BASE.add(p256.Point.BASE)`
* * For this purpose we want to use `instanceof` operator, which is fast and works during runtime
* * Different calls of `curve()` would return different classes -
*   `curve(params) !== curve(params)`: if somebody decided to monkey-patch their curve,
*   it won't affect others
*
* TypeScript can't infer types for classes created inside a function. Classes is one instance
* of nominative types in TypeScript and interfaces only check for shape, so it's hard to create
* unique type for every function call.
*
* We can use generic types via some param, like curve opts, but that would:
*     1. Enable interaction between `curve(params)` and `curve(params)` (curves of same params)
*     which is hard to debug.
*     2. Params can be generic and we can't enforce them to be constant value:
*     if somebody creates curve from non-constant params,
*     it would be allowed to interact with other curves with non-constant params
*
* @todo https://www.typescriptlang.org/docs/handbook/release-notes/typescript-2-7.html#unique-symbol
* @module
*/
/*! noble-curves - MIT License (c) 2022 Paul Miller (paulmillr.com) */
var divNearest = (num, den) => (num + (num >= 0 ? den : -den) / _2n) / den;
/**
* Splits scalar for GLV endomorphism.
*/
function _splitEndoScalar(k, basis, n) {
	const [[a1, b1], [a2, b2]] = basis;
	const c1 = divNearest(b2 * k, n);
	const c2 = divNearest(-b1 * k, n);
	let k1 = k - c1 * a1 - c2 * a2;
	let k2 = -c1 * b1 - c2 * b2;
	const k1neg = k1 < _0n;
	const k2neg = k2 < _0n;
	if (k1neg) k1 = -k1;
	if (k2neg) k2 = -k2;
	const MAX_NUM = bitMask(Math.ceil(bitLen(n) / 2)) + _1n;
	if (k1 < _0n || k1 >= MAX_NUM || k2 < _0n || k2 >= MAX_NUM) throw new Error("splitScalar (endomorphism): failed, k=" + k);
	return {
		k1neg,
		k1,
		k2neg,
		k2
	};
}
function validateSigFormat(format) {
	if (![
		"compact",
		"recovered",
		"der"
	].includes(format)) throw new Error("Signature format must be \"compact\", \"recovered\", or \"der\"");
	return format;
}
function validateSigOpts(opts, def) {
	const optsn = {};
	for (let optName of Object.keys(def)) optsn[optName] = opts[optName] === void 0 ? def[optName] : opts[optName];
	_abool2(optsn.lowS, "lowS");
	_abool2(optsn.prehash, "prehash");
	if (optsn.format !== void 0) validateSigFormat(optsn.format);
	return optsn;
}
var DERErr = class extends Error {
	constructor(m = "") {
		super(m);
	}
};
/**
* ASN.1 DER encoding utilities. ASN is very complex & fragile. Format:
*
*     [0x30 (SEQUENCE), bytelength, 0x02 (INTEGER), intLength, R, 0x02 (INTEGER), intLength, S]
*
* Docs: https://letsencrypt.org/docs/a-warm-welcome-to-asn1-and-der/, https://luca.ntop.org/Teaching/Appunti/asn1.html
*/
var DER = {
	Err: DERErr,
	_tlv: {
		encode: (tag, data) => {
			const { Err: E } = DER;
			if (tag < 0 || tag > 256) throw new E("tlv.encode: wrong tag");
			if (data.length & 1) throw new E("tlv.encode: unpadded data");
			const dataLen = data.length / 2;
			const len = numberToHexUnpadded(dataLen);
			if (len.length / 2 & 128) throw new E("tlv.encode: long form length too big");
			const lenLen = dataLen > 127 ? numberToHexUnpadded(len.length / 2 | 128) : "";
			return numberToHexUnpadded(tag) + lenLen + len + data;
		},
		decode(tag, data) {
			const { Err: E } = DER;
			let pos = 0;
			if (tag < 0 || tag > 256) throw new E("tlv.encode: wrong tag");
			if (data.length < 2 || data[pos++] !== tag) throw new E("tlv.decode: wrong tlv");
			const first = data[pos++];
			const isLong = !!(first & 128);
			let length = 0;
			if (!isLong) length = first;
			else {
				const lenLen = first & 127;
				if (!lenLen) throw new E("tlv.decode(long): indefinite length not supported");
				if (lenLen > 4) throw new E("tlv.decode(long): byte length is too big");
				const lengthBytes = data.subarray(pos, pos + lenLen);
				if (lengthBytes.length !== lenLen) throw new E("tlv.decode: length bytes not complete");
				if (lengthBytes[0] === 0) throw new E("tlv.decode(long): zero leftmost byte");
				for (const b of lengthBytes) length = length << 8 | b;
				pos += lenLen;
				if (length < 128) throw new E("tlv.decode(long): not minimal encoding");
			}
			const v = data.subarray(pos, pos + length);
			if (v.length !== length) throw new E("tlv.decode: wrong value length");
			return {
				v,
				l: data.subarray(pos + length)
			};
		}
	},
	_int: {
		encode(num) {
			const { Err: E } = DER;
			if (num < _0n) throw new E("integer: negative integers are not allowed");
			let hex = numberToHexUnpadded(num);
			if (Number.parseInt(hex[0], 16) & 8) hex = "00" + hex;
			if (hex.length & 1) throw new E("unexpected DER parsing assertion: unpadded hex");
			return hex;
		},
		decode(data) {
			const { Err: E } = DER;
			if (data[0] & 128) throw new E("invalid signature integer: negative");
			if (data[0] === 0 && !(data[1] & 128)) throw new E("invalid signature integer: unnecessary leading zero");
			return bytesToNumberBE(data);
		}
	},
	toSig(hex) {
		const { Err: E, _int: int, _tlv: tlv } = DER;
		const data = ensureBytes("signature", hex);
		const { v: seqBytes, l: seqLeftBytes } = tlv.decode(48, data);
		if (seqLeftBytes.length) throw new E("invalid signature: left bytes after parsing");
		const { v: rBytes, l: rLeftBytes } = tlv.decode(2, seqBytes);
		const { v: sBytes, l: sLeftBytes } = tlv.decode(2, rLeftBytes);
		if (sLeftBytes.length) throw new E("invalid signature: left bytes after parsing");
		return {
			r: int.decode(rBytes),
			s: int.decode(sBytes)
		};
	},
	hexFromSig(sig) {
		const { _tlv: tlv, _int: int } = DER;
		const seq = tlv.encode(2, int.encode(sig.r)) + tlv.encode(2, int.encode(sig.s));
		return tlv.encode(48, seq);
	}
};
var _0n = BigInt(0);
var _1n = BigInt(1);
var _2n = BigInt(2);
var _3n = BigInt(3);
var _4n = BigInt(4);
function _normFnElement(Fn, key) {
	const { BYTES: expected } = Fn;
	let num;
	if (typeof key === "bigint") num = key;
	else {
		let bytes = ensureBytes("private key", key);
		try {
			num = Fn.fromBytes(bytes);
		} catch (error) {
			throw new Error(`invalid private key: expected ui8a of size ${expected}, got ${typeof key}`);
		}
	}
	if (!Fn.isValidNot0(num)) throw new Error("invalid private key: out of range [1..N-1]");
	return num;
}
/**
* Creates weierstrass Point constructor, based on specified curve options.
*
* @example
```js
const opts = {
p: BigInt('0xffffffff00000001000000000000000000000000ffffffffffffffffffffffff'),
n: BigInt('0xffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551'),
h: BigInt(1),
a: BigInt('0xffffffff00000001000000000000000000000000fffffffffffffffffffffffc'),
b: BigInt('0x5ac635d8aa3a93e7b3ebbd55769886bc651d06b0cc53b0f63bce3c3e27d2604b'),
Gx: BigInt('0x6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296'),
Gy: BigInt('0x4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5'),
};
const p256_Point = weierstrass(opts);
```
*/
function weierstrassN(params, extraOpts = {}) {
	const validated = _createCurveFields("weierstrass", params, extraOpts);
	const { Fp, Fn } = validated;
	let CURVE = validated.CURVE;
	const { h: cofactor, n: CURVE_ORDER } = CURVE;
	_validateObject(extraOpts, {}, {
		allowInfinityPoint: "boolean",
		clearCofactor: "function",
		isTorsionFree: "function",
		fromBytes: "function",
		toBytes: "function",
		endo: "object",
		wrapPrivateKey: "boolean"
	});
	const { endo } = extraOpts;
	if (endo) {
		if (!Fp.is0(CURVE.a) || typeof endo.beta !== "bigint" || !Array.isArray(endo.basises)) throw new Error("invalid endo: expected \"beta\": bigint and \"basises\": array");
	}
	const lengths = getWLengths(Fp, Fn);
	function assertCompressionIsSupported() {
		if (!Fp.isOdd) throw new Error("compression is not supported: Field does not have .isOdd()");
	}
	function pointToBytes(_c, point, isCompressed) {
		const { x, y } = point.toAffine();
		const bx = Fp.toBytes(x);
		_abool2(isCompressed, "isCompressed");
		if (isCompressed) {
			assertCompressionIsSupported();
			return concatBytes(pprefix(!Fp.isOdd(y)), bx);
		} else return concatBytes(Uint8Array.of(4), bx, Fp.toBytes(y));
	}
	function pointFromBytes(bytes) {
		_abytes2(bytes, void 0, "Point");
		const { publicKey: comp, publicKeyUncompressed: uncomp } = lengths;
		const length = bytes.length;
		const head = bytes[0];
		const tail = bytes.subarray(1);
		if (length === comp && (head === 2 || head === 3)) {
			const x = Fp.fromBytes(tail);
			if (!Fp.isValid(x)) throw new Error("bad point: is not on curve, wrong x");
			const y2 = weierstrassEquation(x);
			let y;
			try {
				y = Fp.sqrt(y2);
			} catch (sqrtError) {
				const err = sqrtError instanceof Error ? ": " + sqrtError.message : "";
				throw new Error("bad point: is not on curve, sqrt error" + err);
			}
			assertCompressionIsSupported();
			const isYOdd = Fp.isOdd(y);
			if ((head & 1) === 1 !== isYOdd) y = Fp.neg(y);
			return {
				x,
				y
			};
		} else if (length === uncomp && head === 4) {
			const L = Fp.BYTES;
			const x = Fp.fromBytes(tail.subarray(0, L));
			const y = Fp.fromBytes(tail.subarray(L, L * 2));
			if (!isValidXY(x, y)) throw new Error("bad point: is not on curve");
			return {
				x,
				y
			};
		} else throw new Error(`bad point: got length ${length}, expected compressed=${comp} or uncompressed=${uncomp}`);
	}
	const encodePoint = extraOpts.toBytes || pointToBytes;
	const decodePoint = extraOpts.fromBytes || pointFromBytes;
	function weierstrassEquation(x) {
		const x2 = Fp.sqr(x);
		const x3 = Fp.mul(x2, x);
		return Fp.add(Fp.add(x3, Fp.mul(x, CURVE.a)), CURVE.b);
	}
	/** Checks whether equation holds for given x, y: y² == x³ + ax + b */
	function isValidXY(x, y) {
		const left = Fp.sqr(y);
		const right = weierstrassEquation(x);
		return Fp.eql(left, right);
	}
	if (!isValidXY(CURVE.Gx, CURVE.Gy)) throw new Error("bad curve params: generator point");
	const _4a3 = Fp.mul(Fp.pow(CURVE.a, _3n), _4n);
	const _27b2 = Fp.mul(Fp.sqr(CURVE.b), BigInt(27));
	if (Fp.is0(Fp.add(_4a3, _27b2))) throw new Error("bad curve params: a or b");
	/** Asserts coordinate is valid: 0 <= n < Fp.ORDER. */
	function acoord(title, n, banZero = false) {
		if (!Fp.isValid(n) || banZero && Fp.is0(n)) throw new Error(`bad point coordinate ${title}`);
		return n;
	}
	function aprjpoint(other) {
		if (!(other instanceof Point)) throw new Error("ProjectivePoint expected");
	}
	function splitEndoScalarN(k) {
		if (!endo || !endo.basises) throw new Error("no endo");
		return _splitEndoScalar(k, endo.basises, Fn.ORDER);
	}
	const toAffineMemo = memoized((p, iz) => {
		const { X, Y, Z } = p;
		if (Fp.eql(Z, Fp.ONE)) return {
			x: X,
			y: Y
		};
		const is0 = p.is0();
		if (iz == null) iz = is0 ? Fp.ONE : Fp.inv(Z);
		const x = Fp.mul(X, iz);
		const y = Fp.mul(Y, iz);
		const zz = Fp.mul(Z, iz);
		if (is0) return {
			x: Fp.ZERO,
			y: Fp.ZERO
		};
		if (!Fp.eql(zz, Fp.ONE)) throw new Error("invZ was invalid");
		return {
			x,
			y
		};
	});
	const assertValidMemo = memoized((p) => {
		if (p.is0()) {
			if (extraOpts.allowInfinityPoint && !Fp.is0(p.Y)) return;
			throw new Error("bad point: ZERO");
		}
		const { x, y } = p.toAffine();
		if (!Fp.isValid(x) || !Fp.isValid(y)) throw new Error("bad point: x or y not field elements");
		if (!isValidXY(x, y)) throw new Error("bad point: equation left != right");
		if (!p.isTorsionFree()) throw new Error("bad point: not in prime-order subgroup");
		return true;
	});
	function finishEndo(endoBeta, k1p, k2p, k1neg, k2neg) {
		k2p = new Point(Fp.mul(k2p.X, endoBeta), k2p.Y, k2p.Z);
		k1p = negateCt(k1neg, k1p);
		k2p = negateCt(k2neg, k2p);
		return k1p.add(k2p);
	}
	/**
	* Projective Point works in 3d / projective (homogeneous) coordinates:(X, Y, Z) ∋ (x=X/Z, y=Y/Z).
	* Default Point works in 2d / affine coordinates: (x, y).
	* We're doing calculations in projective, because its operations don't require costly inversion.
	*/
	class Point {
		/** Does NOT validate if the point is valid. Use `.assertValidity()`. */
		constructor(X, Y, Z) {
			this.X = acoord("x", X);
			this.Y = acoord("y", Y, true);
			this.Z = acoord("z", Z);
			Object.freeze(this);
		}
		static CURVE() {
			return CURVE;
		}
		/** Does NOT validate if the point is valid. Use `.assertValidity()`. */
		static fromAffine(p) {
			const { x, y } = p || {};
			if (!p || !Fp.isValid(x) || !Fp.isValid(y)) throw new Error("invalid affine point");
			if (p instanceof Point) throw new Error("projective point not allowed");
			if (Fp.is0(x) && Fp.is0(y)) return Point.ZERO;
			return new Point(x, y, Fp.ONE);
		}
		static fromBytes(bytes) {
			const P = Point.fromAffine(decodePoint(_abytes2(bytes, void 0, "point")));
			P.assertValidity();
			return P;
		}
		static fromHex(hex) {
			return Point.fromBytes(ensureBytes("pointHex", hex));
		}
		get x() {
			return this.toAffine().x;
		}
		get y() {
			return this.toAffine().y;
		}
		/**
		*
		* @param windowSize
		* @param isLazy true will defer table computation until the first multiplication
		* @returns
		*/
		precompute(windowSize = 8, isLazy = true) {
			wnaf.createCache(this, windowSize);
			if (!isLazy) this.multiply(_3n);
			return this;
		}
		/** A point on curve is valid if it conforms to equation. */
		assertValidity() {
			assertValidMemo(this);
		}
		hasEvenY() {
			const { y } = this.toAffine();
			if (!Fp.isOdd) throw new Error("Field doesn't support isOdd");
			return !Fp.isOdd(y);
		}
		/** Compare one point to another. */
		equals(other) {
			aprjpoint(other);
			const { X: X1, Y: Y1, Z: Z1 } = this;
			const { X: X2, Y: Y2, Z: Z2 } = other;
			const U1 = Fp.eql(Fp.mul(X1, Z2), Fp.mul(X2, Z1));
			const U2 = Fp.eql(Fp.mul(Y1, Z2), Fp.mul(Y2, Z1));
			return U1 && U2;
		}
		/** Flips point to one corresponding to (x, -y) in Affine coordinates. */
		negate() {
			return new Point(this.X, Fp.neg(this.Y), this.Z);
		}
		double() {
			const { a, b } = CURVE;
			const b3 = Fp.mul(b, _3n);
			const { X: X1, Y: Y1, Z: Z1 } = this;
			let X3 = Fp.ZERO, Y3 = Fp.ZERO, Z3 = Fp.ZERO;
			let t0 = Fp.mul(X1, X1);
			let t1 = Fp.mul(Y1, Y1);
			let t2 = Fp.mul(Z1, Z1);
			let t3 = Fp.mul(X1, Y1);
			t3 = Fp.add(t3, t3);
			Z3 = Fp.mul(X1, Z1);
			Z3 = Fp.add(Z3, Z3);
			X3 = Fp.mul(a, Z3);
			Y3 = Fp.mul(b3, t2);
			Y3 = Fp.add(X3, Y3);
			X3 = Fp.sub(t1, Y3);
			Y3 = Fp.add(t1, Y3);
			Y3 = Fp.mul(X3, Y3);
			X3 = Fp.mul(t3, X3);
			Z3 = Fp.mul(b3, Z3);
			t2 = Fp.mul(a, t2);
			t3 = Fp.sub(t0, t2);
			t3 = Fp.mul(a, t3);
			t3 = Fp.add(t3, Z3);
			Z3 = Fp.add(t0, t0);
			t0 = Fp.add(Z3, t0);
			t0 = Fp.add(t0, t2);
			t0 = Fp.mul(t0, t3);
			Y3 = Fp.add(Y3, t0);
			t2 = Fp.mul(Y1, Z1);
			t2 = Fp.add(t2, t2);
			t0 = Fp.mul(t2, t3);
			X3 = Fp.sub(X3, t0);
			Z3 = Fp.mul(t2, t1);
			Z3 = Fp.add(Z3, Z3);
			Z3 = Fp.add(Z3, Z3);
			return new Point(X3, Y3, Z3);
		}
		add(other) {
			aprjpoint(other);
			const { X: X1, Y: Y1, Z: Z1 } = this;
			const { X: X2, Y: Y2, Z: Z2 } = other;
			let X3 = Fp.ZERO, Y3 = Fp.ZERO, Z3 = Fp.ZERO;
			const a = CURVE.a;
			const b3 = Fp.mul(CURVE.b, _3n);
			let t0 = Fp.mul(X1, X2);
			let t1 = Fp.mul(Y1, Y2);
			let t2 = Fp.mul(Z1, Z2);
			let t3 = Fp.add(X1, Y1);
			let t4 = Fp.add(X2, Y2);
			t3 = Fp.mul(t3, t4);
			t4 = Fp.add(t0, t1);
			t3 = Fp.sub(t3, t4);
			t4 = Fp.add(X1, Z1);
			let t5 = Fp.add(X2, Z2);
			t4 = Fp.mul(t4, t5);
			t5 = Fp.add(t0, t2);
			t4 = Fp.sub(t4, t5);
			t5 = Fp.add(Y1, Z1);
			X3 = Fp.add(Y2, Z2);
			t5 = Fp.mul(t5, X3);
			X3 = Fp.add(t1, t2);
			t5 = Fp.sub(t5, X3);
			Z3 = Fp.mul(a, t4);
			X3 = Fp.mul(b3, t2);
			Z3 = Fp.add(X3, Z3);
			X3 = Fp.sub(t1, Z3);
			Z3 = Fp.add(t1, Z3);
			Y3 = Fp.mul(X3, Z3);
			t1 = Fp.add(t0, t0);
			t1 = Fp.add(t1, t0);
			t2 = Fp.mul(a, t2);
			t4 = Fp.mul(b3, t4);
			t1 = Fp.add(t1, t2);
			t2 = Fp.sub(t0, t2);
			t2 = Fp.mul(a, t2);
			t4 = Fp.add(t4, t2);
			t0 = Fp.mul(t1, t4);
			Y3 = Fp.add(Y3, t0);
			t0 = Fp.mul(t5, t4);
			X3 = Fp.mul(t3, X3);
			X3 = Fp.sub(X3, t0);
			t0 = Fp.mul(t3, t1);
			Z3 = Fp.mul(t5, Z3);
			Z3 = Fp.add(Z3, t0);
			return new Point(X3, Y3, Z3);
		}
		subtract(other) {
			return this.add(other.negate());
		}
		is0() {
			return this.equals(Point.ZERO);
		}
		/**
		* Constant time multiplication.
		* Uses wNAF method. Windowed method may be 10% faster,
		* but takes 2x longer to generate and consumes 2x memory.
		* Uses precomputes when available.
		* Uses endomorphism for Koblitz curves.
		* @param scalar by which the point would be multiplied
		* @returns New point
		*/
		multiply(scalar) {
			const { endo } = extraOpts;
			if (!Fn.isValidNot0(scalar)) throw new Error("invalid scalar: out of range");
			let point, fake;
			const mul = (n) => wnaf.cached(this, n, (p) => normalizeZ(Point, p));
			/** See docs for {@link EndomorphismOpts} */
			if (endo) {
				const { k1neg, k1, k2neg, k2 } = splitEndoScalarN(scalar);
				const { p: k1p, f: k1f } = mul(k1);
				const { p: k2p, f: k2f } = mul(k2);
				fake = k1f.add(k2f);
				point = finishEndo(endo.beta, k1p, k2p, k1neg, k2neg);
			} else {
				const { p, f } = mul(scalar);
				point = p;
				fake = f;
			}
			return normalizeZ(Point, [point, fake])[0];
		}
		/**
		* Non-constant-time multiplication. Uses double-and-add algorithm.
		* It's faster, but should only be used when you don't care about
		* an exposed secret key e.g. sig verification, which works over *public* keys.
		*/
		multiplyUnsafe(sc) {
			const { endo } = extraOpts;
			const p = this;
			if (!Fn.isValid(sc)) throw new Error("invalid scalar: out of range");
			if (sc === _0n || p.is0()) return Point.ZERO;
			if (sc === _1n) return p;
			if (wnaf.hasCache(this)) return this.multiply(sc);
			if (endo) {
				const { k1neg, k1, k2neg, k2 } = splitEndoScalarN(sc);
				const { p1, p2 } = mulEndoUnsafe(Point, p, k1, k2);
				return finishEndo(endo.beta, p1, p2, k1neg, k2neg);
			} else return wnaf.unsafe(p, sc);
		}
		multiplyAndAddUnsafe(Q, a, b) {
			const sum = this.multiplyUnsafe(a).add(Q.multiplyUnsafe(b));
			return sum.is0() ? void 0 : sum;
		}
		/**
		* Converts Projective point to affine (x, y) coordinates.
		* @param invertedZ Z^-1 (inverted zero) - optional, precomputation is useful for invertBatch
		*/
		toAffine(invertedZ) {
			return toAffineMemo(this, invertedZ);
		}
		/**
		* Checks whether Point is free of torsion elements (is in prime subgroup).
		* Always torsion-free for cofactor=1 curves.
		*/
		isTorsionFree() {
			const { isTorsionFree } = extraOpts;
			if (cofactor === _1n) return true;
			if (isTorsionFree) return isTorsionFree(Point, this);
			return wnaf.unsafe(this, CURVE_ORDER).is0();
		}
		clearCofactor() {
			const { clearCofactor } = extraOpts;
			if (cofactor === _1n) return this;
			if (clearCofactor) return clearCofactor(Point, this);
			return this.multiplyUnsafe(cofactor);
		}
		isSmallOrder() {
			return this.multiplyUnsafe(cofactor).is0();
		}
		toBytes(isCompressed = true) {
			_abool2(isCompressed, "isCompressed");
			this.assertValidity();
			return encodePoint(Point, this, isCompressed);
		}
		toHex(isCompressed = true) {
			return bytesToHex(this.toBytes(isCompressed));
		}
		toString() {
			return `<Point ${this.is0() ? "ZERO" : this.toHex()}>`;
		}
		get px() {
			return this.X;
		}
		get py() {
			return this.X;
		}
		get pz() {
			return this.Z;
		}
		toRawBytes(isCompressed = true) {
			return this.toBytes(isCompressed);
		}
		_setWindowSize(windowSize) {
			this.precompute(windowSize);
		}
		static normalizeZ(points) {
			return normalizeZ(Point, points);
		}
		static msm(points, scalars) {
			return pippenger(Point, Fn, points, scalars);
		}
		static fromPrivateKey(privateKey) {
			return Point.BASE.multiply(_normFnElement(Fn, privateKey));
		}
	}
	Point.BASE = new Point(CURVE.Gx, CURVE.Gy, Fp.ONE);
	Point.ZERO = new Point(Fp.ZERO, Fp.ONE, Fp.ZERO);
	Point.Fp = Fp;
	Point.Fn = Fn;
	const bits = Fn.BITS;
	const wnaf = new wNAF(Point, extraOpts.endo ? Math.ceil(bits / 2) : bits);
	Point.BASE.precompute(8);
	return Point;
}
function pprefix(hasEvenY) {
	return Uint8Array.of(hasEvenY ? 2 : 3);
}
function getWLengths(Fp, Fn) {
	return {
		secretKey: Fn.BYTES,
		publicKey: 1 + Fp.BYTES,
		publicKeyUncompressed: 1 + 2 * Fp.BYTES,
		publicKeyHasPrefix: true,
		signature: 2 * Fn.BYTES
	};
}
/**
* Sometimes users only need getPublicKey, getSharedSecret, and secret key handling.
* This helper ensures no signature functionality is present. Less code, smaller bundle size.
*/
function ecdh$1(Point, ecdhOpts = {}) {
	const { Fn } = Point;
	const randomBytes_ = ecdhOpts.randomBytes || randomBytes;
	const lengths = Object.assign(getWLengths(Point.Fp, Fn), { seed: getMinHashLength(Fn.ORDER) });
	function isValidSecretKey(secretKey) {
		try {
			return !!_normFnElement(Fn, secretKey);
		} catch (error) {
			return false;
		}
	}
	function isValidPublicKey(publicKey, isCompressed) {
		const { publicKey: comp, publicKeyUncompressed } = lengths;
		try {
			const l = publicKey.length;
			if (isCompressed === true && l !== comp) return false;
			if (isCompressed === false && l !== publicKeyUncompressed) return false;
			return !!Point.fromBytes(publicKey);
		} catch (error) {
			return false;
		}
	}
	/**
	* Produces cryptographically secure secret key from random of size
	* (groupLen + ceil(groupLen / 2)) with modulo bias being negligible.
	*/
	function randomSecretKey(seed = randomBytes_(lengths.seed)) {
		return mapHashToField(_abytes2(seed, lengths.seed, "seed"), Fn.ORDER);
	}
	/**
	* Computes public key for a secret key. Checks for validity of the secret key.
	* @param isCompressed whether to return compact (default), or full key
	* @returns Public key, full when isCompressed=false; short when isCompressed=true
	*/
	function getPublicKey(secretKey, isCompressed = true) {
		return Point.BASE.multiply(_normFnElement(Fn, secretKey)).toBytes(isCompressed);
	}
	function keygen(seed) {
		const secretKey = randomSecretKey(seed);
		return {
			secretKey,
			publicKey: getPublicKey(secretKey)
		};
	}
	/**
	* Quick and dirty check for item being public key. Does not validate hex, or being on-curve.
	*/
	function isProbPub(item) {
		if (typeof item === "bigint") return false;
		if (item instanceof Point) return true;
		const { secretKey, publicKey, publicKeyUncompressed } = lengths;
		if (Fn.allowedLengths || secretKey === publicKey) return void 0;
		const l = ensureBytes("key", item).length;
		return l === publicKey || l === publicKeyUncompressed;
	}
	/**
	* ECDH (Elliptic Curve Diffie Hellman).
	* Computes shared public key from secret key A and public key B.
	* Checks: 1) secret key validity 2) shared key is on-curve.
	* Does NOT hash the result.
	* @param isCompressed whether to return compact (default), or full key
	* @returns shared public key
	*/
	function getSharedSecret(secretKeyA, publicKeyB, isCompressed = true) {
		if (isProbPub(secretKeyA) === true) throw new Error("first arg must be private key");
		if (isProbPub(publicKeyB) === false) throw new Error("second arg must be public key");
		const s = _normFnElement(Fn, secretKeyA);
		return Point.fromHex(publicKeyB).multiply(s).toBytes(isCompressed);
	}
	return Object.freeze({
		getPublicKey,
		getSharedSecret,
		keygen,
		Point,
		utils: {
			isValidSecretKey,
			isValidPublicKey,
			randomSecretKey,
			isValidPrivateKey: isValidSecretKey,
			randomPrivateKey: randomSecretKey,
			normPrivateKeyToScalar: (key) => _normFnElement(Fn, key),
			precompute(windowSize = 8, point = Point.BASE) {
				return point.precompute(windowSize, false);
			}
		},
		lengths
	});
}
/**
* Creates ECDSA signing interface for given elliptic curve `Point` and `hash` function.
* We need `hash` for 2 features:
* 1. Message prehash-ing. NOT used if `sign` / `verify` are called with `prehash: false`
* 2. k generation in `sign`, using HMAC-drbg(hash)
*
* ECDSAOpts are only rarely needed.
*
* @example
* ```js
* const p256_Point = weierstrass(...);
* const p256_sha256 = ecdsa(p256_Point, sha256);
* const p256_sha224 = ecdsa(p256_Point, sha224);
* const p256_sha224_r = ecdsa(p256_Point, sha224, { randomBytes: (length) => { ... } });
* ```
*/
function ecdsa(Point, hash, ecdsaOpts = {}) {
	ahash(hash);
	_validateObject(ecdsaOpts, {}, {
		hmac: "function",
		lowS: "boolean",
		randomBytes: "function",
		bits2int: "function",
		bits2int_modN: "function"
	});
	const randomBytes$1 = ecdsaOpts.randomBytes || randomBytes;
	const hmac$1 = ecdsaOpts.hmac || ((key, ...msgs) => hmac(hash, key, concatBytes(...msgs)));
	const { Fp, Fn } = Point;
	const { ORDER: CURVE_ORDER, BITS: fnBits } = Fn;
	const { keygen, getPublicKey, getSharedSecret, utils, lengths } = ecdh$1(Point, ecdsaOpts);
	const defaultSigOpts = {
		prehash: false,
		lowS: typeof ecdsaOpts.lowS === "boolean" ? ecdsaOpts.lowS : false,
		format: void 0,
		extraEntropy: false
	};
	const defaultSigOpts_format = "compact";
	function isBiggerThanHalfOrder(number) {
		return number > CURVE_ORDER >> _1n;
	}
	function validateRS(title, num) {
		if (!Fn.isValidNot0(num)) throw new Error(`invalid signature ${title}: out of range 1..Point.Fn.ORDER`);
		return num;
	}
	function validateSigLength(bytes, format) {
		validateSigFormat(format);
		const size = lengths.signature;
		return _abytes2(bytes, format === "compact" ? size : format === "recovered" ? size + 1 : void 0, `${format} signature`);
	}
	/**
	* ECDSA signature with its (r, s) properties. Supports compact, recovered & DER representations.
	*/
	class Signature {
		constructor(r, s, recovery) {
			this.r = validateRS("r", r);
			this.s = validateRS("s", s);
			if (recovery != null) this.recovery = recovery;
			Object.freeze(this);
		}
		static fromBytes(bytes, format = defaultSigOpts_format) {
			validateSigLength(bytes, format);
			let recid;
			if (format === "der") {
				const { r, s } = DER.toSig(_abytes2(bytes));
				return new Signature(r, s);
			}
			if (format === "recovered") {
				recid = bytes[0];
				format = "compact";
				bytes = bytes.subarray(1);
			}
			const L = Fn.BYTES;
			const r = bytes.subarray(0, L);
			const s = bytes.subarray(L, L * 2);
			return new Signature(Fn.fromBytes(r), Fn.fromBytes(s), recid);
		}
		static fromHex(hex, format) {
			return this.fromBytes(hexToBytes(hex), format);
		}
		addRecoveryBit(recovery) {
			return new Signature(this.r, this.s, recovery);
		}
		recoverPublicKey(messageHash) {
			const FIELD_ORDER = Fp.ORDER;
			const { r, s, recovery: rec } = this;
			if (rec == null || ![
				0,
				1,
				2,
				3
			].includes(rec)) throw new Error("recovery id invalid");
			if (CURVE_ORDER * _2n < FIELD_ORDER && rec > 1) throw new Error("recovery id is ambiguous for h>1 curve");
			const radj = rec === 2 || rec === 3 ? r + CURVE_ORDER : r;
			if (!Fp.isValid(radj)) throw new Error("recovery id 2 or 3 invalid");
			const x = Fp.toBytes(radj);
			const R = Point.fromBytes(concatBytes(pprefix((rec & 1) === 0), x));
			const ir = Fn.inv(radj);
			const h = bits2int_modN(ensureBytes("msgHash", messageHash));
			const u1 = Fn.create(-h * ir);
			const u2 = Fn.create(s * ir);
			const Q = Point.BASE.multiplyUnsafe(u1).add(R.multiplyUnsafe(u2));
			if (Q.is0()) throw new Error("point at infinify");
			Q.assertValidity();
			return Q;
		}
		hasHighS() {
			return isBiggerThanHalfOrder(this.s);
		}
		toBytes(format = defaultSigOpts_format) {
			validateSigFormat(format);
			if (format === "der") return hexToBytes(DER.hexFromSig(this));
			const r = Fn.toBytes(this.r);
			const s = Fn.toBytes(this.s);
			if (format === "recovered") {
				if (this.recovery == null) throw new Error("recovery bit must be present");
				return concatBytes(Uint8Array.of(this.recovery), r, s);
			}
			return concatBytes(r, s);
		}
		toHex(format) {
			return bytesToHex(this.toBytes(format));
		}
		assertValidity() {}
		static fromCompact(hex) {
			return Signature.fromBytes(ensureBytes("sig", hex), "compact");
		}
		static fromDER(hex) {
			return Signature.fromBytes(ensureBytes("sig", hex), "der");
		}
		normalizeS() {
			return this.hasHighS() ? new Signature(this.r, Fn.neg(this.s), this.recovery) : this;
		}
		toDERRawBytes() {
			return this.toBytes("der");
		}
		toDERHex() {
			return bytesToHex(this.toBytes("der"));
		}
		toCompactRawBytes() {
			return this.toBytes("compact");
		}
		toCompactHex() {
			return bytesToHex(this.toBytes("compact"));
		}
	}
	const bits2int = ecdsaOpts.bits2int || function bits2int_def(bytes) {
		if (bytes.length > 8192) throw new Error("input is too large");
		const num = bytesToNumberBE(bytes);
		const delta = bytes.length * 8 - fnBits;
		return delta > 0 ? num >> BigInt(delta) : num;
	};
	const bits2int_modN = ecdsaOpts.bits2int_modN || function bits2int_modN_def(bytes) {
		return Fn.create(bits2int(bytes));
	};
	const ORDER_MASK = bitMask(fnBits);
	/** Converts to bytes. Checks if num in `[0..ORDER_MASK-1]` e.g.: `[0..2^256-1]`. */
	function int2octets(num) {
		aInRange("num < 2^" + fnBits, num, _0n, ORDER_MASK);
		return Fn.toBytes(num);
	}
	function validateMsgAndHash(message, prehash) {
		_abytes2(message, void 0, "message");
		return prehash ? _abytes2(hash(message), void 0, "prehashed message") : message;
	}
	/**
	* Steps A, D of RFC6979 3.2.
	* Creates RFC6979 seed; converts msg/privKey to numbers.
	* Used only in sign, not in verify.
	*
	* Warning: we cannot assume here that message has same amount of bytes as curve order,
	* this will be invalid at least for P521. Also it can be bigger for P224 + SHA256.
	*/
	function prepSig(message, privateKey, opts) {
		if (["recovered", "canonical"].some((k) => k in opts)) throw new Error("sign() legacy options not supported");
		const { lowS, prehash, extraEntropy } = validateSigOpts(opts, defaultSigOpts);
		message = validateMsgAndHash(message, prehash);
		const h1int = bits2int_modN(message);
		const d = _normFnElement(Fn, privateKey);
		const seedArgs = [int2octets(d), int2octets(h1int)];
		if (extraEntropy != null && extraEntropy !== false) {
			const e = extraEntropy === true ? randomBytes$1(lengths.secretKey) : extraEntropy;
			seedArgs.push(ensureBytes("extraEntropy", e));
		}
		const seed = concatBytes(...seedArgs);
		const m = h1int;
		function k2sig(kBytes) {
			const k = bits2int(kBytes);
			if (!Fn.isValidNot0(k)) return;
			const ik = Fn.inv(k);
			const q = Point.BASE.multiply(k).toAffine();
			const r = Fn.create(q.x);
			if (r === _0n) return;
			const s = Fn.create(ik * Fn.create(m + r * d));
			if (s === _0n) return;
			let recovery = (q.x === r ? 0 : 2) | Number(q.y & _1n);
			let normS = s;
			if (lowS && isBiggerThanHalfOrder(s)) {
				normS = Fn.neg(s);
				recovery ^= 1;
			}
			return new Signature(r, normS, recovery);
		}
		return {
			seed,
			k2sig
		};
	}
	/**
	* Signs message hash with a secret key.
	*
	* ```
	* sign(m, d) where
	*   k = rfc6979_hmac_drbg(m, d)
	*   (x, y) = G × k
	*   r = x mod n
	*   s = (m + dr) / k mod n
	* ```
	*/
	function sign(message, secretKey, opts = {}) {
		message = ensureBytes("message", message);
		const { seed, k2sig } = prepSig(message, secretKey, opts);
		return createHmacDrbg(hash.outputLen, Fn.BYTES, hmac$1)(seed, k2sig);
	}
	function tryParsingSig(sg) {
		let sig = void 0;
		const isHex = typeof sg === "string" || isBytes(sg);
		const isObj = !isHex && sg !== null && typeof sg === "object" && typeof sg.r === "bigint" && typeof sg.s === "bigint";
		if (!isHex && !isObj) throw new Error("invalid signature, expected Uint8Array, hex string or Signature instance");
		if (isObj) sig = new Signature(sg.r, sg.s);
		else if (isHex) {
			try {
				sig = Signature.fromBytes(ensureBytes("sig", sg), "der");
			} catch (derError) {
				if (!(derError instanceof DER.Err)) throw derError;
			}
			if (!sig) try {
				sig = Signature.fromBytes(ensureBytes("sig", sg), "compact");
			} catch (error) {
				return false;
			}
		}
		if (!sig) return false;
		return sig;
	}
	/**
	* Verifies a signature against message and public key.
	* Rejects lowS signatures by default: see {@link ECDSAVerifyOpts}.
	* Implements section 4.1.4 from https://www.secg.org/sec1-v2.pdf:
	*
	* ```
	* verify(r, s, h, P) where
	*   u1 = hs^-1 mod n
	*   u2 = rs^-1 mod n
	*   R = u1⋅G + u2⋅P
	*   mod(R.x, n) == r
	* ```
	*/
	function verify(signature, message, publicKey, opts = {}) {
		const { lowS, prehash, format } = validateSigOpts(opts, defaultSigOpts);
		publicKey = ensureBytes("publicKey", publicKey);
		message = validateMsgAndHash(ensureBytes("message", message), prehash);
		if ("strict" in opts) throw new Error("options.strict was renamed to lowS");
		const sig = format === void 0 ? tryParsingSig(signature) : Signature.fromBytes(ensureBytes("sig", signature), format);
		if (sig === false) return false;
		try {
			const P = Point.fromBytes(publicKey);
			if (lowS && sig.hasHighS()) return false;
			const { r, s } = sig;
			const h = bits2int_modN(message);
			const is = Fn.inv(s);
			const u1 = Fn.create(h * is);
			const u2 = Fn.create(r * is);
			const R = Point.BASE.multiplyUnsafe(u1).add(P.multiplyUnsafe(u2));
			if (R.is0()) return false;
			return Fn.create(R.x) === r;
		} catch (e) {
			return false;
		}
	}
	function recoverPublicKey(signature, message, opts = {}) {
		const { prehash } = validateSigOpts(opts, defaultSigOpts);
		message = validateMsgAndHash(message, prehash);
		return Signature.fromBytes(signature, "recovered").recoverPublicKey(message).toBytes();
	}
	return Object.freeze({
		keygen,
		getPublicKey,
		getSharedSecret,
		utils,
		lengths,
		Point,
		sign,
		verify,
		recoverPublicKey,
		Signature,
		hash
	});
}
function _weierstrass_legacy_opts_to_new(c) {
	const CURVE = {
		a: c.a,
		b: c.b,
		p: c.Fp.ORDER,
		n: c.n,
		h: c.h,
		Gx: c.Gx,
		Gy: c.Gy
	};
	const Fp = c.Fp;
	let allowedLengths = c.allowedPrivateKeyLengths ? Array.from(new Set(c.allowedPrivateKeyLengths.map((l) => Math.ceil(l / 2)))) : void 0;
	return {
		CURVE,
		curveOpts: {
			Fp,
			Fn: Field(CURVE.n, {
				BITS: c.nBitLength,
				allowedLengths,
				modFromBytes: c.wrapPrivateKey
			}),
			allowInfinityPoint: c.allowInfinityPoint,
			endo: c.endo,
			isTorsionFree: c.isTorsionFree,
			clearCofactor: c.clearCofactor,
			fromBytes: c.fromBytes,
			toBytes: c.toBytes
		}
	};
}
function _ecdsa_legacy_opts_to_new(c) {
	const { CURVE, curveOpts } = _weierstrass_legacy_opts_to_new(c);
	const ecdsaOpts = {
		hmac: c.hmac,
		randomBytes: c.randomBytes,
		lowS: c.lowS,
		bits2int: c.bits2int,
		bits2int_modN: c.bits2int_modN
	};
	return {
		CURVE,
		curveOpts,
		hash: c.hash,
		ecdsaOpts
	};
}
function _ecdsa_new_output_to_legacy(c, _ecdsa) {
	const Point = _ecdsa.Point;
	return Object.assign({}, _ecdsa, {
		ProjectivePoint: Point,
		CURVE: Object.assign({}, c, nLength(Point.Fn.ORDER, Point.Fn.BITS))
	});
}
function weierstrass(c) {
	const { CURVE, curveOpts, hash, ecdsaOpts } = _ecdsa_legacy_opts_to_new(c);
	return _ecdsa_new_output_to_legacy(c, ecdsa(weierstrassN(CURVE, curveOpts), hash, ecdsaOpts));
}
// node_modules/@noble/curves/esm/_shortw_utils.js
/**
* Utilities for short weierstrass curves, combined with noble-hashes.
* @module
*/
/*! noble-curves - MIT License (c) 2022 Paul Miller (paulmillr.com) */
/** @deprecated use new `weierstrass()` and `ecdsa()` methods */
function createCurve(curveDef, defHash) {
	const create = (hash) => weierstrass({
		...curveDef,
		hash
	});
	return {
		...create(defHash),
		create
	};
}
// node_modules/@noble/curves/esm/nist.js
/**
* Internal module for NIST P256, P384, P521 curves.
* Do not use for now.
* @module
*/
/*! noble-curves - MIT License (c) 2022 Paul Miller (paulmillr.com) */
var p256_CURVE = {
	p: BigInt("0xffffffff00000001000000000000000000000000ffffffffffffffffffffffff"),
	n: BigInt("0xffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551"),
	h: BigInt(1),
	a: BigInt("0xffffffff00000001000000000000000000000000fffffffffffffffffffffffc"),
	b: BigInt("0x5ac635d8aa3a93e7b3ebbd55769886bc651d06b0cc53b0f63bce3c3e27d2604b"),
	Gx: BigInt("0x6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296"),
	Gy: BigInt("0x4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5")
};
var p384_CURVE = {
	p: BigInt("0xfffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffeffffffff0000000000000000ffffffff"),
	n: BigInt("0xffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f4372ddf581a0db248b0a77aecec196accc52973"),
	h: BigInt(1),
	a: BigInt("0xfffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffeffffffff0000000000000000fffffffc"),
	b: BigInt("0xb3312fa7e23ee7e4988e056be3f82d19181d9c6efe8141120314088f5013875ac656398d8a2ed19d2a85c8edd3ec2aef"),
	Gx: BigInt("0xaa87ca22be8b05378eb1c71ef320ad746e1d3b628ba79b9859f741e082542a385502f25dbf55296c3a545e3872760ab7"),
	Gy: BigInt("0x3617de4a96262c6f5d9e98bf9292dc29f8f41dbd289a147ce9da3113b5f0b8c00a60b1ce1d7e819d7a431d7c90ea0e5f")
};
var p521_CURVE = {
	p: BigInt("0x1ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"),
	n: BigInt("0x01fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffa51868783bf2f966b7fcc0148f709a5d03bb5c9b8899c47aebb6fb71e91386409"),
	h: BigInt(1),
	a: BigInt("0x1fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffc"),
	b: BigInt("0x0051953eb9618e1c9a1f929a21a0b68540eea2da725b99b315f3b8b489918ef109e156193951ec7e937b1652c0bd3bb1bf073573df883d2c34f1ef451fd46b503f00"),
	Gx: BigInt("0x00c6858e06b70404e9cd9e3ecb662395b4429c648139053fb521f828af606b4d3dbaa14b5e77efe75928fe1dc127a2ffa8de3348b3c1856a429bf97e7e31c2e5bd66"),
	Gy: BigInt("0x011839296a789a3bc0045c8a5fb42c7d1bd998f54449579b446817afbd17273e662c97ee72995ef42640c550b9013fad0761353c7086a272c24088be94769fd16650")
};
var Fp256 = Field(p256_CURVE.p);
var Fp384 = Field(p384_CURVE.p);
var Fp521 = Field(p521_CURVE.p);
/** NIST P256 (aka secp256r1, prime256v1) curve, ECDSA and ECDH methods. */
var p256 = createCurve({
	...p256_CURVE,
	Fp: Fp256,
	lowS: false
}, sha256);
createCurve({
	...p384_CURVE,
	Fp: Fp384,
	lowS: false
}, sha384);
createCurve({
	...p521_CURVE,
	Fp: Fp521,
	lowS: false,
	allowedPrivateKeyLengths: [
		130,
		131,
		132
	]
}, sha512);
// node_modules/@noble/hashes/esm/hkdf.js
/**
* HKDF (RFC 5869): extract + expand in one step.
* See https://soatok.blog/2021/11/17/understanding-hkdf/.
* @module
*/
/**
* HKDF-extract from spec. Less important part. `HKDF-Extract(IKM, salt) -> PRK`
* Arguments position differs from spec (IKM is first one, since it is not optional)
* @param hash - hash function that would be used (e.g. sha256)
* @param ikm - input keying material, the initial key
* @param salt - optional salt value (a non-secret random value)
*/
function extract(hash, ikm, salt) {
	ahash(hash);
	if (salt === void 0) salt = new Uint8Array(hash.outputLen);
	return hmac(hash, toBytes(salt), toBytes(ikm));
}
var HKDF_COUNTER = /* @__PURE__ */ Uint8Array.from([0]);
var EMPTY_BUFFER = /* @__PURE__ */ Uint8Array.of();
/**
* HKDF-expand from the spec. The most important part. `HKDF-Expand(PRK, info, L) -> OKM`
* @param hash - hash function that would be used (e.g. sha256)
* @param prk - a pseudorandom key of at least HashLen octets (usually, the output from the extract step)
* @param info - optional context and application specific information (can be a zero-length string)
* @param length - length of output keying material in bytes
*/
function expand(hash, prk, info, length = 32) {
	ahash(hash);
	anumber(length);
	const olen = hash.outputLen;
	if (length > 255 * olen) throw new Error("Length should be <= 255*HashLen");
	const blocks = Math.ceil(length / olen);
	if (info === void 0) info = EMPTY_BUFFER;
	const okm = new Uint8Array(blocks * olen);
	const HMAC = hmac.create(hash, prk);
	const HMACTmp = HMAC._cloneInto();
	const T = new Uint8Array(HMAC.outputLen);
	for (let counter = 0; counter < blocks; counter++) {
		HKDF_COUNTER[0] = counter + 1;
		HMACTmp.update(counter === 0 ? EMPTY_BUFFER : T).update(info).update(HKDF_COUNTER).digestInto(T);
		okm.set(T, olen * counter);
		HMAC._cloneInto(HMACTmp);
	}
	HMAC.destroy();
	HMACTmp.destroy();
	clean(T, HKDF_COUNTER);
	return okm.slice(0, length);
}
/**
* HKDF (RFC 5869): derive keys from an initial input.
* Combines hkdf_extract + hkdf_expand in one step
* @param hash - hash function that would be used (e.g. sha256)
* @param ikm - input keying material, the initial key
* @param salt - optional salt value (a non-secret random value)
* @param info - optional context and application specific information (can be a zero-length string)
* @param length - length of output keying material in bytes
* @example
* import { hkdf } from '@noble/hashes/hkdf';
* import { sha256 } from '@noble/hashes/sha2';
* import { randomBytes } from '@noble/hashes/utils';
* const inputKey = randomBytes(32);
* const salt = randomBytes(32);
* const info = 'application-key';
* const hk1 = hkdf(sha256, inputKey, salt, info, 32);
*/
var hkdf = (hash, ikm, salt, info, length) => expand(hash, extract(hash, ikm, salt), info, length);
// node_modules/fflate/esm/browser.js
var u8 = Uint8Array;
var u16 = Uint16Array;
var i32 = Int32Array;
var fleb = new u8([
	0,
	0,
	0,
	0,
	0,
	0,
	0,
	0,
	1,
	1,
	1,
	1,
	2,
	2,
	2,
	2,
	3,
	3,
	3,
	3,
	4,
	4,
	4,
	4,
	5,
	5,
	5,
	5,
	0,
	0,
	0,
	0
]);
var fdeb = new u8([
	0,
	0,
	0,
	0,
	1,
	1,
	2,
	2,
	3,
	3,
	4,
	4,
	5,
	5,
	6,
	6,
	7,
	7,
	8,
	8,
	9,
	9,
	10,
	10,
	11,
	11,
	12,
	12,
	13,
	13,
	0,
	0
]);
var clim = new u8([
	16,
	17,
	18,
	0,
	8,
	7,
	9,
	6,
	10,
	5,
	11,
	4,
	12,
	3,
	13,
	2,
	14,
	1,
	15
]);
var freb = function(eb, start) {
	var b = new u16(31);
	for (var i = 0; i < 31; ++i) b[i] = start += 1 << eb[i - 1];
	var r = new i32(b[30]);
	for (var i = 1; i < 30; ++i) for (var j = b[i]; j < b[i + 1]; ++j) r[j] = j - b[i] << 5 | i;
	return {
		b,
		r
	};
};
var _a = freb(fleb, 2);
var fl = _a.b;
var revfl = _a.r;
fl[28] = 258, revfl[258] = 28;
var _b = freb(fdeb, 0);
var fd = _b.b;
var revfd = _b.r;
var rev = new u16(32768);
for (var i = 0; i < 32768; ++i) {
	var x = (i & 43690) >> 1 | (i & 21845) << 1;
	x = (x & 52428) >> 2 | (x & 13107) << 2;
	x = (x & 61680) >> 4 | (x & 3855) << 4;
	rev[i] = ((x & 65280) >> 8 | (x & 255) << 8) >> 1;
}
var hMap = (function(cd, mb, r) {
	var s = cd.length;
	var i = 0;
	var l = new u16(mb);
	for (; i < s; ++i) if (cd[i]) ++l[cd[i] - 1];
	var le = new u16(mb);
	for (i = 1; i < mb; ++i) le[i] = le[i - 1] + l[i - 1] << 1;
	var co;
	if (r) {
		co = new u16(1 << mb);
		var rvb = 15 - mb;
		for (i = 0; i < s; ++i) if (cd[i]) {
			var sv = i << 4 | cd[i];
			var r_1 = mb - cd[i];
			var v = le[cd[i] - 1]++ << r_1;
			for (var m = v | (1 << r_1) - 1; v <= m; ++v) co[rev[v] >> rvb] = sv;
		}
	} else {
		co = new u16(s);
		for (i = 0; i < s; ++i) if (cd[i]) co[i] = rev[le[cd[i] - 1]++] >> 15 - cd[i];
	}
	return co;
});
var flt = new u8(288);
for (var i = 0; i < 144; ++i) flt[i] = 8;
for (var i = 144; i < 256; ++i) flt[i] = 9;
for (var i = 256; i < 280; ++i) flt[i] = 7;
for (var i = 280; i < 288; ++i) flt[i] = 8;
var fdt = new u8(32);
for (var i = 0; i < 32; ++i) fdt[i] = 5;
var flm = /*#__PURE__*/ hMap(flt, 9, 0);
var flrm = /*#__PURE__*/ hMap(flt, 9, 1);
var fdm = /*#__PURE__*/ hMap(fdt, 5, 0);
var fdrm = /*#__PURE__*/ hMap(fdt, 5, 1);
var max = function(a) {
	var m = a[0];
	for (var i = 1; i < a.length; ++i) if (a[i] > m) m = a[i];
	return m;
};
var bits = function(d, p, m) {
	var o = p / 8 | 0;
	return (d[o] | d[o + 1] << 8) >> (p & 7) & m;
};
var bits16 = function(d, p) {
	var o = p / 8 | 0;
	return (d[o] | d[o + 1] << 8 | d[o + 2] << 16) >> (p & 7);
};
var shft = function(p) {
	return (p + 7) / 8 | 0;
};
var slc = function(v, s, e) {
	if (s == null || s < 0) s = 0;
	if (e == null || e > v.length) e = v.length;
	return new u8(v.subarray(s, e));
};
var ec = [
	"unexpected EOF",
	"invalid block type",
	"invalid length/literal",
	"invalid distance",
	"stream finished",
	"no stream handler",
	,
	"no callback",
	"invalid UTF-8 data",
	"extra field too long",
	"date not in range 1980-2099",
	"filename too long",
	"stream finishing",
	"invalid zip data"
];
var err = function(ind, msg, nt) {
	var e = new Error(msg || ec[ind]);
	e.code = ind;
	if (Error.captureStackTrace) Error.captureStackTrace(e, err);
	if (!nt) throw e;
	return e;
};
var inflt = function(dat, st, buf, dict) {
	var sl = dat.length, dl = dict ? dict.length : 0;
	if (!sl || st.f && !st.l) return buf || new u8(0);
	var noBuf = !buf;
	var resize = noBuf || st.i != 2;
	var noSt = st.i;
	if (noBuf) buf = new u8(sl * 3);
	var cbuf = function(l) {
		var bl = buf.length;
		if (l > bl) {
			var nbuf = new u8(Math.max(bl * 2, l));
			nbuf.set(buf);
			buf = nbuf;
		}
	};
	var final = st.f || 0, pos = st.p || 0, bt = st.b || 0, lm = st.l, dm = st.d, lbt = st.m, dbt = st.n;
	var tbts = sl * 8;
	do {
		if (!lm) {
			final = bits(dat, pos, 1);
			var type = bits(dat, pos + 1, 3);
			pos += 3;
			if (!type) {
				var s = shft(pos) + 4, l = dat[s - 4] | dat[s - 3] << 8, t = s + l;
				if (t > sl) {
					if (noSt) err(0);
					break;
				}
				if (resize) cbuf(bt + l);
				buf.set(dat.subarray(s, t), bt);
				st.b = bt += l, st.p = pos = t * 8, st.f = final;
				continue;
			} else if (type == 1) lm = flrm, dm = fdrm, lbt = 9, dbt = 5;
			else if (type == 2) {
				var hLit = bits(dat, pos, 31) + 257, hcLen = bits(dat, pos + 10, 15) + 4;
				var tl = hLit + bits(dat, pos + 5, 31) + 1;
				pos += 14;
				var ldt = new u8(tl);
				var clt = new u8(19);
				for (var i = 0; i < hcLen; ++i) clt[clim[i]] = bits(dat, pos + i * 3, 7);
				pos += hcLen * 3;
				var clb = max(clt), clbmsk = (1 << clb) - 1;
				var clm = hMap(clt, clb, 1);
				for (var i = 0; i < tl;) {
					var r = clm[bits(dat, pos, clbmsk)];
					pos += r & 15;
					var s = r >> 4;
					if (s < 16) ldt[i++] = s;
					else {
						var c = 0, n = 0;
						if (s == 16) n = 3 + bits(dat, pos, 3), pos += 2, c = ldt[i - 1];
						else if (s == 17) n = 3 + bits(dat, pos, 7), pos += 3;
						else if (s == 18) n = 11 + bits(dat, pos, 127), pos += 7;
						while (n--) ldt[i++] = c;
					}
				}
				var lt = ldt.subarray(0, hLit), dt = ldt.subarray(hLit);
				lbt = max(lt);
				dbt = max(dt);
				lm = hMap(lt, lbt, 1);
				dm = hMap(dt, dbt, 1);
			} else err(1);
			if (pos > tbts) {
				if (noSt) err(0);
				break;
			}
		}
		if (resize) cbuf(bt + 131072);
		var lms = (1 << lbt) - 1, dms = (1 << dbt) - 1;
		var lpos = pos;
		for (;; lpos = pos) {
			var c = lm[bits16(dat, pos) & lms], sym = c >> 4;
			pos += c & 15;
			if (pos > tbts) {
				if (noSt) err(0);
				break;
			}
			if (!c) err(2);
			if (sym < 256) buf[bt++] = sym;
			else if (sym == 256) {
				lpos = pos, lm = null;
				break;
			} else {
				var add = sym - 254;
				if (sym > 264) {
					var i = sym - 257, b = fleb[i];
					add = bits(dat, pos, (1 << b) - 1) + fl[i];
					pos += b;
				}
				var d = dm[bits16(dat, pos) & dms], dsym = d >> 4;
				if (!d) err(3);
				pos += d & 15;
				var dt = fd[dsym];
				if (dsym > 3) {
					var b = fdeb[dsym];
					dt += bits16(dat, pos) & (1 << b) - 1, pos += b;
				}
				if (pos > tbts) {
					if (noSt) err(0);
					break;
				}
				if (resize) cbuf(bt + 131072);
				var end = bt + add;
				if (bt < dt) {
					var shift = dl - dt, dend = Math.min(dt, end);
					if (shift + bt < 0) err(3);
					for (; bt < dend; ++bt) buf[bt] = dict[shift + bt];
				}
				for (; bt < end; ++bt) buf[bt] = buf[bt - dt];
			}
		}
		st.l = lm, st.p = lpos, st.b = bt, st.f = final;
		if (lm) final = 1, st.m = lbt, st.d = dm, st.n = dbt;
	} while (!final);
	return bt != buf.length && noBuf ? slc(buf, 0, bt) : buf.subarray(0, bt);
};
var wbits = function(d, p, v) {
	v <<= p & 7;
	var o = p / 8 | 0;
	d[o] |= v;
	d[o + 1] |= v >> 8;
};
var wbits16 = function(d, p, v) {
	v <<= p & 7;
	var o = p / 8 | 0;
	d[o] |= v;
	d[o + 1] |= v >> 8;
	d[o + 2] |= v >> 16;
};
var hTree = function(d, mb) {
	var t = [];
	for (var i = 0; i < d.length; ++i) if (d[i]) t.push({
		s: i,
		f: d[i]
	});
	var s = t.length;
	var t2 = t.slice();
	if (!s) return {
		t: et,
		l: 0
	};
	if (s == 1) {
		var v = new u8(t[0].s + 1);
		v[t[0].s] = 1;
		return {
			t: v,
			l: 1
		};
	}
	t.sort(function(a, b) {
		return a.f - b.f;
	});
	t.push({
		s: -1,
		f: 25001
	});
	var l = t[0], r = t[1], i0 = 0, i1 = 1, i2 = 2;
	t[0] = {
		s: -1,
		f: l.f + r.f,
		l,
		r
	};
	while (i1 != s - 1) {
		l = t[t[i0].f < t[i2].f ? i0++ : i2++];
		r = t[i0 != i1 && t[i0].f < t[i2].f ? i0++ : i2++];
		t[i1++] = {
			s: -1,
			f: l.f + r.f,
			l,
			r
		};
	}
	var maxSym = t2[0].s;
	for (var i = 1; i < s; ++i) if (t2[i].s > maxSym) maxSym = t2[i].s;
	var tr = new u16(maxSym + 1);
	var mbt = ln(t[i1 - 1], tr, 0);
	if (mbt > mb) {
		var i = 0, dt = 0;
		var lft = mbt - mb, cst = 1 << lft;
		t2.sort(function(a, b) {
			return tr[b.s] - tr[a.s] || a.f - b.f;
		});
		for (; i < s; ++i) {
			var i2_1 = t2[i].s;
			if (tr[i2_1] > mb) {
				dt += cst - (1 << mbt - tr[i2_1]);
				tr[i2_1] = mb;
			} else break;
		}
		dt >>= lft;
		while (dt > 0) {
			var i2_2 = t2[i].s;
			if (tr[i2_2] < mb) dt -= 1 << mb - tr[i2_2]++ - 1;
			else ++i;
		}
		for (; i >= 0 && dt; --i) {
			var i2_3 = t2[i].s;
			if (tr[i2_3] == mb) {
				--tr[i2_3];
				++dt;
			}
		}
		mbt = mb;
	}
	return {
		t: new u8(tr),
		l: mbt
	};
};
var ln = function(n, l, d) {
	return n.s == -1 ? Math.max(ln(n.l, l, d + 1), ln(n.r, l, d + 1)) : l[n.s] = d;
};
var lc = function(c) {
	var s = c.length;
	while (s && !c[--s]);
	var cl = new u16(++s);
	var cli = 0, cln = c[0], cls = 1;
	var w = function(v) {
		cl[cli++] = v;
	};
	for (var i = 1; i <= s; ++i) if (c[i] == cln && i != s) ++cls;
	else {
		if (!cln && cls > 2) {
			for (; cls > 138; cls -= 138) w(32754);
			if (cls > 2) {
				w(cls > 10 ? cls - 11 << 5 | 28690 : cls - 3 << 5 | 12305);
				cls = 0;
			}
		} else if (cls > 3) {
			w(cln), --cls;
			for (; cls > 6; cls -= 6) w(8304);
			if (cls > 2) w(cls - 3 << 5 | 8208), cls = 0;
		}
		while (cls--) w(cln);
		cls = 1;
		cln = c[i];
	}
	return {
		c: cl.subarray(0, cli),
		n: s
	};
};
var clen = function(cf, cl) {
	var l = 0;
	for (var i = 0; i < cl.length; ++i) l += cf[i] * cl[i];
	return l;
};
var wfblk = function(out, pos, dat) {
	var s = dat.length;
	var o = shft(pos + 2);
	out[o] = s & 255;
	out[o + 1] = s >> 8;
	out[o + 2] = out[o] ^ 255;
	out[o + 3] = out[o + 1] ^ 255;
	for (var i = 0; i < s; ++i) out[o + i + 4] = dat[i];
	return (o + 4 + s) * 8;
};
var wblk = function(dat, out, final, syms, lf, df, eb, li, bs, bl, p) {
	wbits(out, p++, final);
	++lf[256];
	var _a = hTree(lf, 15), dlt = _a.t, mlb = _a.l;
	var _b = hTree(df, 15), ddt = _b.t, mdb = _b.l;
	var _c = lc(dlt), lclt = _c.c, nlc = _c.n;
	var _d = lc(ddt), lcdt = _d.c, ndc = _d.n;
	var lcfreq = new u16(19);
	for (var i = 0; i < lclt.length; ++i) ++lcfreq[lclt[i] & 31];
	for (var i = 0; i < lcdt.length; ++i) ++lcfreq[lcdt[i] & 31];
	var _e = hTree(lcfreq, 7), lct = _e.t, mlcb = _e.l;
	var nlcc = 19;
	for (; nlcc > 4 && !lct[clim[nlcc - 1]]; --nlcc);
	var flen = bl + 5 << 3;
	var ftlen = clen(lf, flt) + clen(df, fdt) + eb;
	var dtlen = clen(lf, dlt) + clen(df, ddt) + eb + 14 + 3 * nlcc + clen(lcfreq, lct) + 2 * lcfreq[16] + 3 * lcfreq[17] + 7 * lcfreq[18];
	if (bs >= 0 && flen <= ftlen && flen <= dtlen) return wfblk(out, p, dat.subarray(bs, bs + bl));
	var lm, ll, dm, dl;
	wbits(out, p, 1 + (dtlen < ftlen)), p += 2;
	if (dtlen < ftlen) {
		lm = hMap(dlt, mlb, 0), ll = dlt, dm = hMap(ddt, mdb, 0), dl = ddt;
		var llm = hMap(lct, mlcb, 0);
		wbits(out, p, nlc - 257);
		wbits(out, p + 5, ndc - 1);
		wbits(out, p + 10, nlcc - 4);
		p += 14;
		for (var i = 0; i < nlcc; ++i) wbits(out, p + 3 * i, lct[clim[i]]);
		p += 3 * nlcc;
		var lcts = [lclt, lcdt];
		for (var it = 0; it < 2; ++it) {
			var clct = lcts[it];
			for (var i = 0; i < clct.length; ++i) {
				var len = clct[i] & 31;
				wbits(out, p, llm[len]), p += lct[len];
				if (len > 15) wbits(out, p, clct[i] >> 5 & 127), p += clct[i] >> 12;
			}
		}
	} else lm = flm, ll = flt, dm = fdm, dl = fdt;
	for (var i = 0; i < li; ++i) {
		var sym = syms[i];
		if (sym > 255) {
			var len = sym >> 18 & 31;
			wbits16(out, p, lm[len + 257]), p += ll[len + 257];
			if (len > 7) wbits(out, p, sym >> 23 & 31), p += fleb[len];
			var dst = sym & 31;
			wbits16(out, p, dm[dst]), p += dl[dst];
			if (dst > 3) wbits16(out, p, sym >> 5 & 8191), p += fdeb[dst];
		} else wbits16(out, p, lm[sym]), p += ll[sym];
	}
	wbits16(out, p, lm[256]);
	return p + ll[256];
};
var deo = /*#__PURE__*/ new i32([
	65540,
	131080,
	131088,
	131104,
	262176,
	1048704,
	1048832,
	2114560,
	2117632
]);
var et = /*#__PURE__*/ new u8(0);
var dflt = function(dat, lvl, plvl, pre, post, st) {
	var s = st.z || dat.length;
	var o = new u8(pre + s + 5 * (1 + Math.ceil(s / 7e3)) + post);
	var w = o.subarray(pre, o.length - post);
	var lst = st.l;
	var pos = (st.r || 0) & 7;
	if (lvl) {
		if (pos) w[0] = st.r >> 3;
		var opt = deo[lvl - 1];
		var n = opt >> 13, c = opt & 8191;
		var msk_1 = (1 << plvl) - 1;
		var prev = st.p || new u16(32768), head = st.h || new u16(msk_1 + 1);
		var bs1_1 = Math.ceil(plvl / 3), bs2_1 = 2 * bs1_1;
		var hsh = function(i) {
			return (dat[i] ^ dat[i + 1] << bs1_1 ^ dat[i + 2] << bs2_1) & msk_1;
		};
		var syms = new i32(25e3);
		var lf = new u16(288), df = new u16(32);
		var lc_1 = 0, eb = 0, i = st.i || 0, li = 0, wi = st.w || 0, bs = 0;
		for (; i + 2 < s; ++i) {
			var hv = hsh(i);
			var imod = i & 32767, pimod = head[hv];
			prev[imod] = pimod;
			head[hv] = imod;
			if (wi <= i) {
				var rem = s - i;
				if ((lc_1 > 7e3 || li > 24576) && (rem > 423 || !lst)) {
					pos = wblk(dat, w, 0, syms, lf, df, eb, li, bs, i - bs, pos);
					li = lc_1 = eb = 0, bs = i;
					for (var j = 0; j < 286; ++j) lf[j] = 0;
					for (var j = 0; j < 30; ++j) df[j] = 0;
				}
				var l = 2, d = 0, ch_1 = c, dif = imod - pimod & 32767;
				if (rem > 2 && hv == hsh(i - dif)) {
					var maxn = Math.min(n, rem) - 1;
					var maxd = Math.min(32767, i);
					var ml = Math.min(258, rem);
					while (dif <= maxd && --ch_1 && imod != pimod) {
						if (dat[i + l] == dat[i + l - dif]) {
							var nl = 0;
							for (; nl < ml && dat[i + nl] == dat[i + nl - dif]; ++nl);
							if (nl > l) {
								l = nl, d = dif;
								if (nl > maxn) break;
								var mmd = Math.min(dif, nl - 2);
								var md = 0;
								for (var j = 0; j < mmd; ++j) {
									var ti = i - dif + j & 32767;
									var cd = ti - prev[ti] & 32767;
									if (cd > md) md = cd, pimod = ti;
								}
							}
						}
						imod = pimod, pimod = prev[imod];
						dif += imod - pimod & 32767;
					}
				}
				if (d) {
					syms[li++] = 268435456 | revfl[l] << 18 | revfd[d];
					var lin = revfl[l] & 31, din = revfd[d] & 31;
					eb += fleb[lin] + fdeb[din];
					++lf[257 + lin];
					++df[din];
					wi = i + l;
					++lc_1;
				} else {
					syms[li++] = dat[i];
					++lf[dat[i]];
				}
			}
		}
		for (i = Math.max(i, wi); i < s; ++i) {
			syms[li++] = dat[i];
			++lf[dat[i]];
		}
		pos = wblk(dat, w, lst, syms, lf, df, eb, li, bs, i - bs, pos);
		if (!lst) {
			st.r = pos & 7 | w[pos / 8 | 0] << 3;
			pos -= 7;
			st.h = head, st.p = prev, st.i = i, st.w = wi;
		}
	} else {
		for (var i = st.w || 0; i < s + lst; i += 65535) {
			var e = i + 65535;
			if (e >= s) {
				w[pos / 8 | 0] = lst;
				e = s;
			}
			pos = wfblk(w, pos + 1, dat.subarray(i, e));
		}
		st.i = s;
	}
	return slc(o, 0, pre + shft(pos) + post);
};
var crct = /*#__PURE__*/ (function() {
	var t = /* @__PURE__ */ new Int32Array(256);
	for (var i = 0; i < 256; ++i) {
		var c = i, k = 9;
		while (--k) c = (c & 1 && -306674912) ^ c >>> 1;
		t[i] = c;
	}
	return t;
})();
var crc = function() {
	var c = -1;
	return {
		p: function(d) {
			var cr = c;
			for (var i = 0; i < d.length; ++i) cr = crct[cr & 255 ^ d[i]] ^ cr >>> 8;
			c = cr;
		},
		d: function() {
			return ~c;
		}
	};
};
var dopt = function(dat, opt, pre, post, st) {
	if (!st) {
		st = { l: 1 };
		if (opt.dictionary) {
			var dict = opt.dictionary.subarray(-32768);
			var newDat = new u8(dict.length + dat.length);
			newDat.set(dict);
			newDat.set(dat, dict.length);
			dat = newDat;
			st.w = dict.length;
		}
	}
	return dflt(dat, opt.level == null ? 6 : opt.level, opt.mem == null ? st.l ? Math.ceil(Math.max(8, Math.min(13, Math.log(dat.length))) * 1.5) : 20 : 12 + opt.mem, pre, post, st);
};
var wbytes = function(d, b, v) {
	for (; v; ++b) d[b] = v, v >>>= 8;
};
var gzh = function(c, o) {
	var fn = o.filename;
	c[0] = 31, c[1] = 139, c[2] = 8, c[8] = o.level < 2 ? 4 : o.level == 9 ? 2 : 0, c[9] = 3;
	if (o.mtime != 0) wbytes(c, 4, Math.floor(new Date(o.mtime || Date.now()) / 1e3));
	if (fn) {
		c[3] = 8;
		for (var i = 0; i <= fn.length; ++i) c[i + 10] = fn.charCodeAt(i);
	}
};
var gzs = function(d) {
	if (d[0] != 31 || d[1] != 139 || d[2] != 8) err(6, "invalid gzip data");
	var flg = d[3];
	var st = 10;
	if (flg & 4) st += (d[10] | d[11] << 8) + 2;
	for (var zs = (flg >> 3 & 1) + (flg >> 4 & 1); zs > 0; zs -= !d[st++]);
	return st + (flg & 2);
};
var gzl = function(d) {
	var l = d.length;
	return (d[l - 4] | d[l - 3] << 8 | d[l - 2] << 16 | d[l - 1] << 24) >>> 0;
};
var gzhl = function(o) {
	return 10 + (o.filename ? o.filename.length + 1 : 0);
};
/**
* Compresses data with GZIP
* @param data The data to compress
* @param opts The compression options
* @returns The gzipped version of the data
*/
function gzipSync(data, opts) {
	if (!opts) opts = {};
	var c = crc(), l = data.length;
	c.p(data);
	var d = dopt(data, opts, gzhl(opts), 8), s = d.length;
	return gzh(d, opts), wbytes(d, s - 8, c.d()), wbytes(d, s - 4, l), d;
}
function gunzipSync(data, opts) {
	var st = gzs(data);
	if (st + 8 > data.length) err(6, "invalid gzip data");
	return inflt(data.subarray(st, -8), { i: 2 }, opts && opts.out || new u8(gzl(data)), opts && opts.dictionary);
}
var te = typeof TextEncoder != "undefined" && /*#__PURE__*/ new TextEncoder();
var td = typeof TextDecoder != "undefined" && /*#__PURE__*/ new TextDecoder();
try {
	td.decode(et, { stream: true });
} catch (e) {}
var dutf8 = function(d) {
	for (var r = "", i = 0;;) {
		var c = d[i++];
		var eb = (c > 127) + (c > 223) + (c > 239);
		if (i + eb > d.length) return {
			s: r,
			r: slc(d, i - 1)
		};
		if (!eb) r += String.fromCharCode(c);
		else if (eb == 3) c = ((c & 15) << 18 | (d[i++] & 63) << 12 | (d[i++] & 63) << 6 | d[i++] & 63) - 65536, r += String.fromCharCode(55296 | c >> 10, 56320 | c & 1023);
		else if (eb & 1) r += String.fromCharCode((c & 31) << 6 | d[i++] & 63);
		else r += String.fromCharCode((c & 15) << 12 | (d[i++] & 63) << 6 | d[i++] & 63);
	}
};
/**
* Converts a string into a Uint8Array for use with compression/decompression methods
* @param str The string to encode
* @param latin1 Whether or not to interpret the data as Latin-1. This should
*               not need to be true unless decoding a binary string.
* @returns The string encoded in UTF-8/Latin-1 binary
*/
function strToU8(str, latin1) {
	if (latin1) {
		var ar_1 = new u8(str.length);
		for (var i = 0; i < str.length; ++i) ar_1[i] = str.charCodeAt(i);
		return ar_1;
	}
	if (te) return te.encode(str);
	var l = str.length;
	var ar = new u8(str.length + (str.length >> 1));
	var ai = 0;
	var w = function(v) {
		ar[ai++] = v;
	};
	for (var i = 0; i < l; ++i) {
		if (ai + 5 > ar.length) {
			var n = new u8(ai + 8 + (l - i << 1));
			n.set(ar);
			ar = n;
		}
		var c = str.charCodeAt(i);
		if (c < 128 || latin1) w(c);
		else if (c < 2048) w(192 | c >> 6), w(128 | c & 63);
		else if (c > 55295 && c < 57344) c = 65536 + (c & 0xffc00) | str.charCodeAt(++i) & 1023, w(240 | c >> 18), w(128 | c >> 12 & 63), w(128 | c >> 6 & 63), w(128 | c & 63);
		else w(224 | c >> 12), w(128 | c >> 6 & 63), w(128 | c & 63);
	}
	return slc(ar, 0, ai);
}
/**
* Converts a Uint8Array to a string
* @param dat The data to decode to string
* @param latin1 Whether or not to interpret the data as Latin-1. This should
*               not need to be true unless encoding to binary string.
* @returns The original UTF-8/Latin-1 string
*/
function strFromU8(dat, latin1) {
	if (latin1) {
		var r = "";
		for (var i = 0; i < dat.length; i += 16384) r += String.fromCharCode.apply(null, dat.subarray(i, i + 16384));
		return r;
	} else if (td) return td.decode(dat);
	else {
		var _a = dutf8(dat), s = _a.s, r = _a.r;
		if (r.length) err(8);
		return s;
	}
}
// src/server-mode/crypto.ts
var RSF1 = strToU8("RSF1");
strToU8("RSV2");
var RSE2 = strToU8("RSE2");
var LINK_INFO = "restock-link-v2";
var SERVER_KEY_INFO = "restock-server-files-v1";
/** base64url without padding (what Restock writes); reading also takes plain base64. */
function b64u(bytes) {
	let s = "";
	for (let i = 0; i < bytes.length; i += 32768) s += String.fromCharCode(...bytes.subarray(i, i + 32768));
	return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}
function unb64(s) {
	const t = s.trim().replace(/-/g, "+").replace(/_/g, "/").replace(/=+$/, "");
	if (!/^[A-Za-z0-9+/]*$/.test(t)) throw new Error("not base64");
	const bin = atob(t + "=".repeat((4 - t.length % 4) % 4));
	const out = new Uint8Array(bin.length);
	for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
	return out;
}
var hex = (b) => Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
function random(n) {
	const b = new Uint8Array(n);
	crypto.getRandomValues(b);
	return b;
}
function concat(...parts) {
	const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
	let o = 0;
	for (const p of parts) {
		out.set(p, o);
		o += p.length;
	}
	return out;
}
function startsWith(b, magic) {
	if (b.length < magic.length) return false;
	for (let i = 0; i < magic.length; i++) if (b[i] !== magic[i]) return false;
	return true;
}
/** Opens a sealed sync file; throws if it isn't one or wasn't sealed with this key. */
function openRsf1(key, bytes) {
	if (bytes.length < 32 || !startsWith(bytes, RSF1)) throw new Error("not a sync file");
	const plain = gcm(key, bytes.subarray(4, 16), RSF1).decrypt(bytes.subarray(16));
	return JSON.parse(strFromU8(gunzipSync(plain)));
}
/** Seals a message the way SyncFolder.seal does. */
function sealRsf1(key, message) {
	const nonce = random(12);
	return concat(RSF1, nonce, gcm(key, nonce, RSF1).encrypt(gzipSync(strToU8(JSON.stringify(message)))));
}
/** Opens a file with whichever of the vault's server keys fits, newest first. */
function openWithAny(keys, bytes) {
	const versions = Object.keys(keys).map(Number).filter((v) => Number.isFinite(v)).sort((a, b) => b - a);
	for (const v of versions) try {
		return {
			keyv: v,
			msg: openRsf1(unb64(keys[String(v)]), bytes)
		};
	} catch {}
	throw new Error("none of this browser’s keys open it");
}
/** serverKey = HMAC-SHA256(householdKey, "restock-server-files-v1"). (The web never has the household key; tests do.) */
function serverKeyOf(householdKey) {
	return hmac(sha256, householdKey, strToU8(SERVER_KEY_INFO));
}
/** The DER start of a P-256 SubjectPublicKeyInfo (what Java's getEncoded() gives), before the 65-byte point. */
var SPKI_P256 = Uint8Array.from([
	48,
	89,
	48,
	19,
	6,
	7,
	42,
	134,
	72,
	206,
	61,
	2,
	1,
	6,
	8,
	42,
	134,
	72,
	206,
	61,
	3,
	1,
	7,
	3,
	66,
	0
]);
function spkiOf(point) {
	return concat(SPKI_P256, point.length === 65 ? point : p256.ProjectivePoint.fromHex(point).toRawBytes(false));
}
/** A public key as SPKI (Java), or a raw point (33 or 65 bytes): the raw uncompressed point. */
function pointOf(pub) {
	if (pub.length === SPKI_P256.length + 65 && startsWith(pub, SPKI_P256)) return pub.slice(SPKI_P256.length);
	if (pub.length === 65 || pub.length === 33) return pub;
	throw new Error("not a P-256 public key");
}
function newEcdhKey() {
	const priv = p256.utils.randomPrivateKey();
	return {
		priv,
		pub: spkiOf(p256.getPublicKey(priv, false))
	};
}
function publicOf(priv) {
	return spkiOf(p256.getPublicKey(priv, false));
}
/** The link's AES key: HKDF-SHA256(ECDH x-coordinate, no salt, "restock-link-v2", 32 bytes). */
function linkKey(priv, theirPub) {
	return hkdf(sha256, p256.getSharedSecret(priv, pointOf(theirPub), true).slice(1), void 0, strToU8(LINK_INFO), 32);
}
/** nonce (12) + AES-256-GCM(key, JSON). What the phone posts as `sealed` for a link or a QR sign-in. */
function sealLink(key, message) {
	const nonce = random(12);
	return concat(nonce, gcm(key, nonce).encrypt(strToU8(JSON.stringify(message))));
}
function openLink(key, sealed) {
	if (sealed.length < 28) throw new Error("too short");
	return JSON.parse(strFromU8(gcm(key, sealed.subarray(0, 12)).decrypt(sealed.subarray(12))));
}
/** Opens a phone's `{ pub, sealed }` answer with the browser's link private key. */
function openGift(priv, answer) {
	const gift = openLink(linkKey(priv, unb64(answer.pub)), unb64(answer.sealed));
	if (!gift || typeof gift.keys !== "object") throw new Error("no keys in it");
	for (const [v, k] of Object.entries(gift.keys)) if (!/^\d+$/.test(v) || unb64(k).length !== 32) throw new Error("odd key");
	return gift;
}
/** For tests (and the stand-in phone): seals a gift for a browser's public key. */
function sealGift(browserPub, gift) {
	const eph = newEcdhKey();
	return {
		pub: b64u(eph.pub),
		sealed: b64u(sealLink(linkKey(eph.priv, browserPub), gift))
	};
}
/**
* webkeys/<webId>.bin: "RSE2" + the phone's one-off public key (SPKI, 91 bytes) + nonce (12) +
* AES-256-GCM(link key, JSON { keys: {keyv: serverKey} } or { keyv, key }).
*/
function openWebKeys(webPriv, bytes) {
	const n = SPKI_P256.length + 65;
	if (!startsWith(bytes, RSE2) || bytes.length < 4 + n + 12 + 16) throw new Error("not a webkeys file");
	const m = openLink(linkKey(webPriv, bytes.subarray(4, 4 + n)), bytes.subarray(4 + n));
	const out = { ...m.keys };
	if (m.key && m.keyv !== void 0) out[String(m.keyv)] = m.key;
	for (const [v, k] of Object.entries(out)) if (!/^\d+$/.test(v) || unb64(k).length !== 32) throw new Error("odd key");
	return out;
}
function sealWebKeys(webPub, keys) {
	const eph = newEcdhKey();
	return concat(RSE2, eph.pub, sealLink(linkKey(eph.priv, webPub), { keys }));
}
var RSK1 = strToU8("RSK1");
var RSB1 = strToU8("RSB1");
var BACKUP_KEY_INFO = "restock-backup-key-v1";
var backupWrap = (vaultKey) => hkdf(sha256, vaultKey, void 0, strToU8(BACKUP_KEY_INFO), 32);
/** A new backup key, its private half sealed with the passphrase's vault key. */
function newBackupKey(vaultKey) {
	const k = newEcdhKey();
	return {
		pub: b64u(k.pub),
		sealed: sealBackupKey(vaultKey, k.priv)
	};
}
function sealBackupKey(vaultKey, priv) {
	const nonce = random(12);
	return b64u(concat(RSK1, nonce, gcm(backupWrap(vaultKey), nonce, RSK1).encrypt(priv)));
}
/** The private half, with the passphrase's vault key (throws "wrong passphrase" if it doesn't open). */
function openBackupKey(vaultKey, sealed) {
	const b = unb64(sealed);
	if (!startsWith(b, RSK1) || b.length < 64) throw new Error("not a backup key");
	try {
		return gcm(backupWrap(vaultKey), b.subarray(4, 16), RSK1).decrypt(b.subarray(16));
	} catch {
		throw new Error("That isn't the server's passphrase.");
	}
}
/** A phone's backup sealed to the household's backup key (its public half, SPKI base64url). */
function sealPhoneBackup(pub, b) {
	const eph = newEcdhKey();
	const nonce = random(12);
	const body = gcm(linkKey(eph.priv, unb64(pub)), nonce, RSB1).encrypt(gzipSync(strToU8(JSON.stringify(b)), { level: 6 }));
	return concat(RSB1, eph.pub, nonce, body);
}
/** Opens one with the backup key's private half. */
function openPhoneBackup(priv, bytes) {
	const n = SPKI_P256.length + 65;
	if (!startsWith(bytes, RSB1) || bytes.length < 4 + n + 12 + 16) throw new Error("That isn't a phone's backup.");
	const pub = bytes.subarray(4, 4 + n);
	let raw;
	try {
		raw = gcm(linkKey(priv, pub), bytes.subarray(4 + n, 4 + n + 12), RSB1).decrypt(bytes.subarray(4 + n + 12));
	} catch {
		throw new Error("That backup couldn't be opened with this household's backup key.");
	}
	const b = JSON.parse(strFromU8(gunzipSync(raw)));
	if (!b || b.format !== "restock-phone-backup" || typeof b.json !== "string") throw new Error("That isn't a phone's backup.");
	return b;
}
/** What a household change's signature covers (SyncHousehold.signed). */
function signedText(entry) {
	const v = entry.deleted === true || entry.deleted === "true" || !entry.row ? "-" : "v=" + (entry.row.v === null || entry.row.v === void 0 ? "" : String(entry.row.v));
	return `restock-hh1|${entry.pk}|${v}|${Math.trunc(Number(entry.stamp))}`;
}
/** SHA256withECDSA (DER) over the text, with a P-256 SPKI public key (both base64url, as Java writes them). */
function verifySig(pub, text, sig) {
	try {
		return p256.verify(unb64(sig), sha256(strToU8(text)), pointOf(unb64(pub)), {
			prehash: false,
			lowS: false,
			format: "der"
		});
	} catch {
		return false;
	}
}
/** For tests: signs like Java's SHA256withECDSA. */
function signText(priv, text) {
	return b64u(p256.sign(sha256(strToU8(text)), priv, {
		prehash: false,
		lowS: false
	}).toDERRawBytes());
}
var sha256hex = (b) => hex(sha256(b));
var RSJ3 = "RSJ3";
var RSE3 = "RSE3";
var RSH3 = "RSH3";
var RSA3 = "RSA3";
var JOIN_INFO = "restock-join-v3";
var KEYS_INFO = "restock-keys-v3";
var HANDOVER_INFO = "restock-handover-v3";
var HA_INFO = "restock-ha-v3";
var LOGIN_INFO = "restock-login-v3";
var SESSION_INFO = "restock-session-v3";
var MEMBER_JOIN = "restock-member-v3";
/** The ECDH secret with a P-256 public key (SPKI or raw point): the shared x-coordinate, 32 bytes. */
function ecdh(priv, theirPub) {
	return p256.getSharedSecret(priv, pointOf(theirPub), true).slice(1);
}
/** HKDF-SHA256, 32 bytes. `salt` undefined: no salt. */
function hkdf32(ikm, salt, info) {
	return hkdf(sha256, ikm, salt, strToU8(info), 32);
}
/** nonce (12) + AES-256-GCM(key, aad, JSON). `nonce`: for test vectors only. */
function sealJson(key, aad, message, nonce = random(12)) {
	return concat(nonce, gcm(key, nonce, strToU8(aad)).encrypt(strToU8(typeof message === "string" ? message : JSON.stringify(message))));
}
/** Opens sealJson's bytes; throws if the key or the associated data is wrong. */
function openJson(key, aad, sealed) {
	if (sealed.length < 28) throw new Error("too short");
	return JSON.parse(strFromU8(gcm(key, sealed.subarray(0, 12), strToU8(aad)).decrypt(sealed.subarray(12))));
}
/** key = HKDF(ECDH(server kex, phone kex), salt n, "restock-join-v3"). Either side's private key with the other's public. */
function joinKey(priv, theirPub, n) {
	return hkdf32(ecdh(priv, theirPub), n, JOIN_INFO);
}
/** The join answer: nonce + AES-GCM(key, aad "RSJ3" + device, JSON). */
var sealJoin = (key, device, gift, nonce) => sealJson(key, RSJ3 + device, gift, nonce);
var openJoin = (key, device, sealed) => openJson(key, RSJ3 + device, sealed);
/** What a phone signs (its household key, my_priv) to join through the household: `member: true` joins. */
function memberJoinText(b) {
	return `${MEMBER_JOIN}\n${b.device}\n${b.pub}\n${b.kex}\n${b.n}`;
}
/** key = HKDF(ECDH(server kex, phone kex), no salt, "restock-keys-v3"). */
function keysFileKey(priv, theirPub) {
	return hkdf32(ecdh(priv, theirPub), void 0, KEYS_INFO);
}
/** keys/<device>.bin = "RSE3" + nonce + AES-GCM(key, aad "RSE3" + device, JSON { keyv, keys }). */
function sealKeysFile(key, device, body, nonce) {
	return concat(strToU8(RSE3), sealJson(key, RSE3 + device, body, nonce));
}
function openKeysFile(key, device, bytes) {
	if (!startsWith(bytes, strToU8("RSE3"))) throw new Error("not a keys file");
	const m = openJson(key, RSE3 + device, bytes.subarray(4));
	if (!Number.isInteger(m.keyv) || m.keyv < 1 || !m.keys || typeof m.keys !== "object") throw new Error("odd keys file");
	for (const [v, k] of Object.entries(m.keys)) if (!/^\d+$/.test(v) || unb64(k).length !== 32) throw new Error("odd key");
	return m;
}
/** key = HKDF(ECDH(phone's one-off key, server kex), salt token, "restock-handover-v3"). */
function handoverKey(priv, theirPub, token) {
	return hkdf32(ecdh(priv, theirPub), token, HANDOVER_INFO);
}
/** POST /api/v3/handover/<token> `sealed`: nonce + AES-GCM(key, aad "RSH3", JSON). */
var sealHandover = (key, payload, nonce) => sealJson(key, RSH3, payload, nonce);
var openHandover = (key, sealed) => openJson(key, RSH3, sealed);
/** key = HKDF(ECDH(server kex, phone kex), salt n, "restock-ha-v3") (the upgrade's `n`). */
function haKey(priv, theirPub, n) {
	return hkdf32(ecdh(priv, theirPub), n, HA_INFO);
}
/** POST /api/v3/upgrade `ha`: nonce + AES-GCM(key, aad "RSA3" + device, JSON { address, entity, enabled, token, state }). */
var sealHa = (key, device, payload, nonce) => sealJson(key, RSA3 + device, payload, nonce);
var openHa = (key, device, sealed) => openJson(key, RSA3 + device, sealed);
/** loginKey = HKDF(authKey, no salt, "restock-login-v3"). What the server keeps; the passphrase never crosses. */
var loginKeyOf = (authKey) => hkdf32(authKey, void 0, LOGIN_INFO);
/** proof = HMAC-SHA256(loginKey, "restock-login-v3\n" + c + "\n" + epub), c and epub as sent (base64url). */
var loginProof = (loginKey, c, epub) => b64u(hmac(sha256, loginKey, strToU8(`${LOGIN_INFO}\n${c}\n${epub}`)));
/**
* sessionKey = HKDF(ECDH(server kex, epub) ‖ loginKey, salt c, "restock-session-v3") for a passphrase
* sign-in; for Sign in with a phone, HKDF(ECDH(server kex, epub), salt id, "restock-session-v3").
*/
function sessionKeyOf(priv, theirPub, salt, loginKey) {
	const shared = ecdh(priv, theirPub);
	return hkdf32(loginKey ? concat(shared, loginKey) : shared, salt, SESSION_INFO);
}
var bodyBytes = (body) => body === null || body === void 0 ? /* @__PURE__ */ new Uint8Array(0) : typeof body === "string" ? strToU8(body) : body;
/** What a phone signs and a browser MACs: METHOD\nPATH_AND_QUERY\nt\nn\nhex(sha256(body)) (v2's text). */
function requestText(method, path, t, n, body) {
	return `${method.toUpperCase()}\n${path}\n${t}\n${n}\n${hex(sha256(bodyBytes(body)))}`;
}
/** m = HMAC-SHA256(sessionKey, requestText), base64url. */
var requestMac = (sessionKey, text) => b64u(hmac(sha256, sessionKey, strToU8(text)));
/** The header a browser sends: `RestockWeb3 s=<session>, t=<ms>, n=<nonce>, m=<mac>`. `t`, `n`: tests only. */
function webAuthorization(session, sessionKey, method, path, body, t = Date.now(), n = b64u(random(16))) {
	return `RestockWeb3 s=${session}, t=${t}, n=${n}, m=${requestMac(sessionKey, requestText(method, path, t, n, body))}`;
}
/** Reads `Restock2 d=…, t=…` or `RestockWeb3 s=…, m=…`: its scheme and fields, or null. */
function parseAuthorization(header) {
	const m = /^\s*(Restock2|RestockWeb3)\s+(.+)$/.exec(header ?? "");
	if (!m) return null;
	const fields = {};
	for (const part of m[2].split(",")) {
		const i = part.indexOf("=");
		if (i <= 0) return null;
		fields[part.slice(0, i).trim()] = part.slice(i + 1).trim();
	}
	return {
		scheme: m[1],
		fields
	};
}
/** A MAC (base64url) checked in constant time. */
function macOk(sessionKey, text, mac) {
	let want, got;
	try {
		want = unb64(requestMac(sessionKey, text));
		got = unb64(mac);
	} catch {
		return false;
	}
	if (want.length !== got.length) return false;
	let d = 0;
	for (let i = 0; i < want.length; i++) d |= want[i] ^ got[i];
	return d === 0;
}
var PKCS8_P256 = Uint8Array.from([
	48,
	65,
	2,
	1,
	0,
	48,
	19,
	6,
	7,
	42,
	134,
	72,
	206,
	61,
	2,
	1,
	6,
	8,
	42,
	134,
	72,
	206,
	61,
	3,
	1,
	7,
	4,
	39,
	48,
	37,
	2,
	1,
	1,
	4,
	32
]);
/** A P-256 private key as PKCS#8 DER (what Java's PKCS8EncodedKeySpec and Node's createPrivateKey read). */
var pkcs8Of = (priv) => concat(PKCS8_P256, priv);
/** The 32-byte private key from a P-256 PKCS#8 DER (Java's getEncoded(), Node's export, with or without the public key). */
function privOfPkcs8(der) {
	for (let i = 0; i + 37 <= der.length; i++) if (der[i] === 2 && der[i + 1] === 1 && der[i + 2] === 1 && der[i + 3] === 4 && der[i + 4] === 32) {
		if (der[i - 2] !== 48) continue;
		return der.slice(i + 5, i + 37);
	}
	throw new Error("not a P-256 private key");
}
/** A new ECDSA/ECDH P-256 key pair as Java keeps them: PKCS#8 private and SPKI public, both base64url. */
function newJavaKeyPair() {
	const k = newEcdhKey();
	return {
		priv: b64u(pkcs8Of(k.priv)),
		pub: b64u(k.pub)
	};
}
/** Signs like Java's SHA256withECDSA with a PKCS#8 private key (base64url): the owner key from a handover. */
var signWithPkcs8 = (privPkcs8, text) => signText(privOfPkcs8(unb64(privPkcs8)), text);
var B32 = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
/** RFC 4648 base32, capitals, no padding (SyncWire.base32). */
function base32(b) {
	let out = "";
	let buffer = 0;
	let bits = 0;
	for (const x of b) {
		buffer = (buffer << 8 | x) & 65535;
		bits += 8;
		while (bits >= 5) {
			out += B32[buffer >> bits - 5 & 31];
			bits -= 5;
		}
	}
	if (bits > 0) out += B32[buffer << 5 - bits & 31];
	return out;
}
function unbase32(s) {
	const out = [];
	let buffer = 0;
	let bits = 0;
	for (const ch of s.trim().toUpperCase()) {
		const v = B32.indexOf(ch);
		if (v < 0) throw new Error("not base32");
		buffer = (buffer << 5 | v) & 65535;
		bits += 5;
		if (bits >= 8) {
			out.push(buffer >> bits - 8 & 255);
			bits -= 8;
		}
	}
	return Uint8Array.from(out);
}
/** 20 random bytes; shown as "ABCD-EFGH-…" (formatRecovery), kept as base32 (sync_meta recovery). */
var RECOVERY_BYTES = 20;
/** "ABCD-EFGH-…": 32 letters and numbers in eights of four (SyncHousehold.formatRecovery). */
var formatRecovery = (r) => (base32(r).match(/.{1,4}/g) ?? []).join("-");
/** The recovery copy's key: SHA-256("restock-recovery" ‖ r) (SyncHousehold.recoveryKey). */
var recoveryKeyOf = (r) => sha256(concat(strToU8("restock-recovery"), r));
/** The `recovery` row's value: base64url(nonce + AES-GCM(recoveryKey, no aad, JSON)) (SyncWire.seal). */
var sealRecovery = (r, copy, nonce) => b64u(sealJson(recoveryKeyOf(r), "", copy, nonce));
var openRecovery = (r, row) => openJson(recoveryKeyOf(r), "", unb64(row));
// src/lib/haMatch.ts
var NUMBER_WORDS = {
	one: 1,
	two: 2,
	three: 3,
	four: 4,
	five: 5,
	six: 6,
	seven: 7,
	eight: 8,
	nine: 9,
	ten: 10,
	eleven: 11,
	twelve: 12
};
/** Words at the start a voice add can have that aren't the thing ("some milk", "a loaf of bread" stays as it is). */
var LEADING = /^(?:a|an|some|more|the)\s+/i;
/** One form for a word's singular and plural, so "eggs" and "egg", "berries" and "berry" match. Not a real singular. */
function wordKey(w) {
	let s = w;
	if (s.length > 3 && !/(ss|us|is)$/.test(s)) {
		if (s.endsWith("ies") && s.length > 4) s = s.slice(0, -3) + "i";
		else if (s.endsWith("oes") && s.length > 4) s = s.slice(0, -2);
		else if (/(ch|sh|x|z|ss)es$/.test(s)) s = s.slice(0, -2);
		else if (s.endsWith("s")) s = s.slice(0, -1);
	}
	if (s.length > 2 && s.endsWith("ie")) s = s.slice(0, -1);
	else if (s.length > 2 && s.endsWith("y")) s = s.slice(0, -1) + "i";
	return s;
}
/** The key a name matches on: case, accents, punctuation and extra spaces don't count, nor do plurals. */
function matchKey(text) {
	return text.normalize("NFKD").replace(/[̀-ͯ]/g, "").toLowerCase().replace(/&/g, " and ").replace(/[^\p{L}\p{N}\p{M}]+/gu, " ").trim().replace(LEADING, "").split(" ").filter(Boolean).map(wordKey).join(" ");
}
/** "2 milk", "2 x milk", "2× milk", "milk x2", "two milks", "some milk": how many, and what. */
function parseLine(text) {
	let t = String(text ?? "").replace(/\s+/g, " ").trim().replace(/[.!?,;:]+$/, "").trim();
	let qty = 1;
	const lead = t.match(/^(\d{1,2})\s*[x×*]\s+(\S.*)$/i) ?? t.match(/^(\d{1,2})\s+(\S.*)$/);
	const tail = t.match(/^(\S.*?)\s+[x×*]\s*(\d{1,2})$/i);
	const word = t.match(/^([a-z]+)\s+(\S.*)$/i);
	if (lead && Number(lead[1]) > 0) {
		qty = Number(lead[1]);
		t = lead[2];
	} else if (tail && Number(tail[2]) > 0) {
		qty = Number(tail[2]);
		t = tail[1];
	} else if (word && Object.hasOwn(NUMBER_WORDS, word[1].toLowerCase())) {
		qty = NUMBER_WORDS[word[1].toLowerCase()];
		t = word[2];
	}
	t = t.replace(LEADING, "").trim() || t;
	return {
		qty,
		name: t,
		key: matchKey(t)
	};
}
/** What Home Assistant's list shows for a line: "Milk", or "2 × Milk". */
function lineSummary(name, qty) {
	const n = Math.max(1, Math.floor(qty ?? 1) || 1);
	const t = name.replace(/\s+/g, " ").trim();
	return n > 1 ? `${n} × ${t}` : t;
}
/**
* The pantry items a line's words could be. A saved alias wins ("Always use this for milk");
* then items whose name matches exactly (case, spaces and plurals aside). The whole text is tried
* before the text without its number, so "2 minute noodles" still finds "2 Minute Noodles".
*/
function candidates(text, items, aliases = {}) {
	const p = parseLine(text);
	const keys = [...new Set([matchKey(text), p.key].filter(Boolean))];
	const byId = new Map(items.map((i) => [i.id, i]));
	for (const k of keys) {
		const a = Object.prototype.hasOwnProperty.call(aliases, k) ? byId.get(aliases[k]) : void 0;
		if (a) return [a];
	}
	for (const k of keys) {
		const hits = items.filter((i) => matchKey(i.name) === k);
		if (hits.length) return hits;
	}
	return [];
}
/** The one pantry item a line is, or undefined when there's none or more than one. */
function matchOne(text, items, aliases = {}) {
	const c = candidates(text, items, aliases);
	return c.length === 1 ? c[0] : void 0;
}
// src/lib/haSync.ts
/**
* 0.9.4: the id of a line made from Home Assistant's item `uid` on the list `entity`:
* "ha-" + the first 24 hex characters of sha256("restock-ha-v1\n" + entity + "\n" + uid) (UTF-8).
* HaSync.java makes the same (tools/sync-test/vectors-v3.json).
*/
function haLineId(entity, uid) {
	const h = sha256(new TextEncoder().encode(`restock-ha-v1\n${entity}\n${uid}`));
	return "ha-" + Array.from(h.subarray(0, 12), (x) => x.toString(16).padStart(2, "0")).join("");
}
/** Home Assistant has to be at least this new: the REST API answers todo.get_items (?return_response) from then. */
var MIN_HA_VERSION = "2024.8";
/** A problem talking to Home Assistant, in words for the person. `auth`: the token was turned down. */
var HaError = class extends Error {
	auth;
	constructor(message, auth = false) {
		super(message);
		this.auth = auth;
		this.name = "HaError";
	}
};
var TOKEN_REFUSED = "Home Assistant didn't accept the token. Make a new long-lived access token in Home Assistant (your profile → Security), then paste it in here with Change.";
/** Words for an answer that wasn't a yes. */
function haProblem(status, text, doing, entity) {
	const said = text.length > 300 ? text.slice(0, 300) : text;
	if (status === 401) return new HaError(TOKEN_REFUSED, true);
	if (status === 403) return new HaError("Home Assistant turned Restock away. If a wrong token was tried a few times, Home Assistant may have blocked this phone: check its notifications, then try again.", true);
	if (status === 404) return new HaError("That address doesn't look like Home Assistant. Check it's the one you open Home Assistant with, like http://homeassistant.local:8123.");
	if (status === 400 && /return_response|responses/i.test(said)) return new HaError(`Restock needs Home Assistant ${MIN_HA_VERSION} or newer for the shopping list. Update Home Assistant, then try again.`);
	if (status === 400 && /unable to find|item_not_found/i.test(said)) return new HaError("Something on the list changed in Home Assistant while Restock was syncing. Restock will try again in a minute.");
	if (status === 400 && entity) return new HaError(`Home Assistant couldn't find the list ${entity}. Pick the list again below.`);
	if (status >= 300 && status < 400) return new HaError("Home Assistant sent Restock somewhere else. Check the address (maybe it needs https://).");
	if (status >= 500) return new HaError(`Home Assistant had a problem (${status}). Restock will try again in a minute.`);
	return new HaError(`Home Assistant answered ${status} when Restock tried to ${doing}.`);
}
function json(r, doing, entity) {
	if (r.status < 200 || r.status >= 300) throw haProblem(r.status, r.text, doing, entity);
	try {
		return JSON.parse(r.text);
	} catch {
		throw new HaError("That address answered, but not like Home Assistant does. Check it's the address you open Home Assistant with.");
	}
}
/** The to-do list `entity` through Home Assistant's REST API (todo.get_items, add_item, update_item, remove_item). */
function restApi(t, entity) {
	const call = async (service, body, doing) => {
		const r = await t("POST", `/api/services/todo/${service}`, {
			entity_id: entity,
			...body
		});
		if (r.status < 200 || r.status >= 300) throw haProblem(r.status, r.text, doing, entity);
	};
	return {
		async items() {
			const raw = json(await t("POST", "/api/services/todo/get_items?return_response", { entity_id: entity }), "read the list", entity)?.service_response?.[entity]?.items;
			if (!Array.isArray(raw)) throw new HaError(`Home Assistant didn't send the list ${entity}. Pick the list again below.`);
			return raw.filter((i) => !!i && typeof i === "object").filter((i) => typeof i.uid === "string" && typeof i.summary === "string").map((i) => ({
				uid: i.uid,
				summary: i.summary,
				status: i.status === "completed" ? "completed" : "needs_action"
			}));
		},
		add: (summary) => call("add_item", { item: summary }, "add to the list"),
		update: (uid, patch) => call("update_item", {
			item: uid,
			...patch
		}, "change the list"),
		remove: (uids) => call("remove_item", { item: uids }, "take something off the list")
	};
}
/** Home Assistant's version ("2024.8.1") and its to-do lists, for Test connection and the list picker. */
async function haLists(t) {
	const config = json(await t("GET", "/api/config"), "connect");
	const states = json(await t("GET", "/api/states"), "see the lists");
	const lists = (Array.isArray(states) ? states : []).filter((s) => !!s && typeof s.entity_id === "string").filter((s) => s.entity_id.startsWith("todo.")).map((s) => ({
		id: s.entity_id,
		name: typeof s.attributes?.friendly_name === "string" ? s.attributes.friendly_name : s.entity_id
	})).sort((a, b) => a.name.localeCompare(b.name));
	return {
		version: typeof config.version === "string" ? config.version : void 0,
		lists
	};
}
/** True for a version older than MIN_HA_VERSION ("2024.7.4"); false when it can't tell. */
function tooOld(version) {
	const m = version?.match(/^(\d{4})\.(\d{1,2})/);
	if (!m) return false;
	const [y, mo] = MIN_HA_VERSION.split(".").map(Number);
	return Number(m[1]) < y || Number(m[1]) === y && Number(m[2]) < mo;
}
/** How long the safety catch waits before an empty Home Assistant list clears the paired lines. */
var EMPTY_HOLD_MS = 12e4;
/**
* Looks further apart than this don't confirm each other: an empty list seen before Restock was
* closed and again hours later (Home Assistant restarting both times) starts the wait afresh.
*/
var EMPTY_GAP_MS = 18e5;
var emptyState = () => ({
	pairs: [],
	pick: []
});
/** The tabs a Home Assistant list can be paired with (shops.ts Section). */
var HA_TABS = /^(pantry|keg|pharmacy|baby|pets|c[1-6])$/;
var HA_ENTITY = /^todo\.[a-z0-9_]{1,100}$/;
/** At most this many lists besides the first. */
var HA_MORE_MAX = 6;
/**
* 1.0.2: the other lists as saved, checked: a to-do list and a tab each, none twice, not the first
* list or its tab. Anything else is left out.
*/
function cleanMore(raw, first) {
	if (!Array.isArray(raw)) return [];
	const out = [];
	for (const m of raw) {
		if (!m || typeof m !== "object") continue;
		const { entity, tab } = m;
		if (typeof entity !== "string" || !HA_ENTITY.test(entity) || typeof tab !== "string" || !HA_TABS.test(tab)) continue;
		if (entity === first.entity || tab === first.tab) continue;
		if (out.some((o) => o.entity === entity || o.tab === tab)) continue;
		out.push({
			entity,
			tab
		});
		if (out.length >= 6) break;
	}
	return out;
}
/** 1.0.2: the first list's tab as saved: a tab, or undefined (sorted by Restock, as before). */
var cleanTab = (raw) => typeof raw === "string" && HA_TABS.test(raw) ? raw : void 0;
/** 1.0.2: every list to sync, the first one first. */
function haScopes(c) {
	const more = c.more ?? [];
	return [c.tab ? {
		entity: c.entity,
		tab: c.tab
	} : {
		entity: c.entity,
		...more.length ? { skip: more.map((m) => m.tab) } : {}
	}, ...more.map((m) => ({
		entity: m.entity,
		tab: m.tab,
		more: true
	}))];
}
/**
* 1.0.2: whether a line (`list`: where it shows, its item's tab, else its own section) goes with
* this list. No scope: onHaList, as before.
*/
function inScope(id, list, scope) {
	if (scope?.tab) return (list || "pantry") === scope.tab;
	if (scope?.skip?.length && list && scope.skip.includes(list)) return false;
	return onHaList(id, list);
}
/** Tabs whose items a voice add is matched to, first to last. */
var MATCH_ORDER = [
	"pantry",
	"keg",
	"pharmacy"
];
var tabOfItem = (i) => i.section === "keg" || i.section === "pharmacy" ? i.section : "pantry";
/**
* 0.9.5: whether a line is on Home Assistant's list: one on the grocery list or General (`list`, where
* it shows: its item's tab, else its own section), or one made from Home Assistant's list (its id
* starts "ha-"), wherever it went. The stores (homeAssistant.ts, HaSync.java, the server's ha.mjs)
* each pick their lines with it.
*/
function onHaList(id, list) {
	return !list || list === "pantry" || list === "general" || id.startsWith("ha-");
}
/**
* 0.9.5: what a new item in Home Assistant matches (the candidates), and the list it goes on. The
* matches are kept to the first tab with any (pantry, then Keg, then Health), so "milk" in the
* pantry and in Keg is the pantry's. None: General.
*/
function haListFor(found, scope) {
	if (scope?.tab) return {
		found: found.filter((i) => (i.section ?? "pantry") === scope.tab),
		section: scope.tab
	};
	for (const t of MATCH_ORDER) {
		if (scope?.skip?.includes(t)) continue;
		const here = found.filter((i) => tabOfItem(i) === t);
		if (here.length) return {
			found: here,
			section: t
		};
	}
	return {
		found: [],
		section: "general"
	};
}
var done = (h) => h.status === "completed";
var sameSide = (a, b) => a.s === b.s && a.c === b.c;
/** What Home Assistant shows for a Restock line: its pantry item's name (or its words), with how many. */
function summaryOf(l, names) {
	return lineSummary((l.groupId ? names.get(l.groupId) : void 0) ?? l.text, l.qty);
}
/**
* The key a line or item pairs on by its words: number left out, plurals aside. Words with no
* letters or numbers at all ("🍌") pair on themselves, so they're never sent again every round.
*/
var pairKey = (text) => {
	const p = parseLine(text);
	return p.key || p.name.toLowerCase().replace(/\s+/g, " ").trim();
};
/**
* One round: reads Home Assistant's list, brings both lists together, and saves where things are.
* Throws HaError (or the transport's error) when Home Assistant can't be reached or says no; what
* was done until then is kept, and the next round carries on from there without doubling anything.
* `now`: the clock, for the safety catch (ms).
*/
async function syncRound(api, store, now = Date.now(), scope) {
	const items = await api.items();
	const [lines, pantry, aliases, before] = await Promise.all([
		store.lines(),
		store.items(),
		store.aliases(),
		store.loadState()
	]);
	const onList = new Set(lines.map((l) => l.id));
	if (!items.length && before.pairs.some((p) => onList.has(p.id))) {
		const since = before.emptySince;
		const last = before.emptyLast ?? since;
		if (since === void 0 || last === void 0 || since > now || last > now || now - last > 18e5) {
			await store.saveState({
				...before,
				emptySince: now,
				emptyLast: now
			});
			return {
				came: 0,
				went: 0,
				held: true
			};
		}
		if (now - since < 12e4) {
			await store.saveState({
				...before,
				emptyLast: now
			});
			return {
				came: 0,
				went: 0,
				held: true
			};
		}
	}
	const names = new Map(pantry.map((g) => [g.id, g.name]));
	const byId = new Map(lines.map((l) => [l.id, l]));
	const byUid = new Map(items.map((h) => [h.uid, h]));
	const state = {
		pairs: [],
		pick: [...before.pick]
	};
	const out = {
		came: 0,
		went: 0
	};
	const pairedIds = /* @__PURE__ */ new Set();
	const pairedUids = /* @__PURE__ */ new Set();
	const keep = (p) => {
		state.pairs.push(p);
		pairedIds.add(p.id);
		pairedUids.add(p.uid);
	};
	let rest = [...before.pairs];
	const save = async () => {
		const seen = new Set(state.pairs.map((p) => p.id));
		const pairs = [...state.pairs, ...rest.filter((p) => !seen.has(p.id) && !pairedUids.has(p.uid))];
		const live = new Set((await store.lines()).filter((l) => !l.groupId).map((l) => l.id));
		await store.saveState({
			pairs,
			pick: [...new Set(state.pick)].filter((id) => live.has(id))
		});
	};
	try {
		while (rest.length) {
			const p = rest[0];
			const r = byId.get(p.id);
			const h = byUid.get(p.uid);
			if (!r && !h) {
				rest = rest.slice(1);
				continue;
			}
			if (!r) {
				if (sameSide({
					s: h.summary,
					c: done(h)
				}, p.h)) {
					await api.remove([h.uid]);
					byUid.delete(h.uid);
					out.went++;
				}
				rest = rest.slice(1);
				continue;
			}
			if (!h) {
				if (sameSide({
					s: summaryOf(r, names),
					c: r.checked
				}, p.r)) {
					await store.removeLines([r.id]);
					byId.delete(r.id);
					out.came++;
				}
				rest = rest.slice(1);
				continue;
			}
			const rs = {
				s: summaryOf(r, names),
				c: r.checked
			};
			const hs = {
				s: h.summary,
				c: done(h)
			};
			const rTick = rs.c !== p.r.c;
			if (hs.c !== p.h.c && !rTick && hs.c !== rs.c) {
				await store.updateLine(r.id, { checked: hs.c });
				r.checked = rs.c = hs.c;
				out.came++;
			} else if (rs.c !== hs.c) {
				await api.update(h.uid, { status: rs.c ? "completed" : "needs_action" });
				hs.c = rs.c;
				out.went++;
			}
			const rText = rs.s !== p.r.s;
			if (hs.s !== p.h.s && !rText) {
				const said = parseLine(hs.s);
				const item = r.groupId ? names.get(r.groupId) : void 0;
				if (!r.groupId || item === void 0) {
					if (said.name !== r.text || said.qty !== r.qty) {
						await store.updateLine(r.id, {
							text: said.name,
							qty: said.qty
						});
						r.text = said.name;
						r.qty = said.qty;
						out.came++;
					}
					rs.s = summaryOf(r, names);
				} else if (said.key === matchKey(item)) {
					if (said.qty !== r.qty) {
						await store.updateLine(r.id, { qty: said.qty });
						r.qty = said.qty;
						out.came++;
					}
					rs.s = summaryOf(r, names);
				} else {
					await api.update(h.uid, { rename: rs.s });
					hs.s = rs.s;
					out.went++;
				}
			} else if (rText && rs.s !== hs.s) {
				await api.update(h.uid, { rename: rs.s });
				hs.s = rs.s;
				out.went++;
			}
			keep({
				id: r.id,
				uid: h.uid,
				r: rs,
				h: hs
			});
			rest = rest.slice(1);
		}
		const looseItems = () => items.filter((h) => !pairedUids.has(h.uid) && byUid.has(h.uid));
		const looseLines = () => [...byId.values()].filter((l) => !pairedIds.has(l.id));
		const pairUp = async (h, r) => {
			const rs = {
				s: summaryOf(r, names),
				c: r.checked
			};
			const hs = {
				s: h.summary,
				c: done(h)
			};
			if (rs.c !== hs.c) {
				if (rs.c) {
					await store.updateLine(r.id, { checked: false });
					r.checked = rs.c = false;
					out.came++;
				} else {
					await api.update(h.uid, { status: "needs_action" });
					hs.c = false;
					out.went++;
				}
			}
			keep({
				id: r.id,
				uid: h.uid,
				r: rs,
				h: hs
			});
		};
		const byWords = async () => {
			for (const sameTick of [true, false]) for (const h of looseItems()) {
				const k = pairKey(h.summary);
				if (!k) continue;
				const r = looseLines().find((l) => pairKey(summaryOf(l, names)) === k && (!sameTick || l.checked === done(h)));
				if (r) await pairUp(h, r);
			}
		};
		await byWords();
		for (const h of looseItems()) {
			if (done(h) || !h.summary.trim()) continue;
			const said = parseLine(h.summary);
			const pool = scope?.tab ? pantry.filter((i) => (i.section ?? "pantry") === scope.tab) : pantry;
			const { found, section } = haListFor(candidates(h.summary, pool, aliases), scope);
			const one = found.length === 1 ? found[0] : void 0;
			const whole = one && matchKey(one.name) === matchKey(h.summary);
			const line = one ? {
				text: one.name,
				qty: whole ? 1 : said.qty,
				checked: false,
				groupId: one.id,
				section
			} : {
				text: said.name,
				qty: said.qty,
				checked: false,
				section
			};
			let id = await store.addLine(line, h.uid);
			const there = byId.get(id);
			if (there && !pairedIds.has(id)) {
				await pairUp(h, there);
				continue;
			}
			if (there) id = await store.addLine(line);
			const added = {
				id,
				...line
			};
			byId.set(id, added);
			keep({
				id,
				uid: h.uid,
				r: {
					s: summaryOf(added, names),
					c: false
				},
				h: {
					s: h.summary,
					c: false
				}
			});
			out.came++;
		}
		const sent = [];
		for (const l of looseLines()) {
			if (l.checked || !summaryOf(l, names).trim()) continue;
			await api.add(summaryOf(l, names));
			sent.push(l);
			out.went++;
		}
		if (sent.length) {
			for (const h of await api.items()) if (!byUid.has(h.uid)) {
				byUid.set(h.uid, h);
				items.push(h);
			}
			await byWords();
		}
	} finally {
		await save();
	}
	return out;
}
/** Words that name a kind of product (the last word of each kind, plus a few more), for search. */
var PRODUCT_NOUNS = /* @__PURE__ */ new Set([...[
	"peanut butter",
	"almond butter",
	"honey",
	"maple syrup",
	"golden syrup",
	"jam",
	"marmalade",
	"hazelnut spread",
	"spread",
	"diced tomatoes",
	"crushed tomatoes",
	"chopped tomatoes",
	"whole tomatoes",
	"cherry tomatoes",
	"tomato paste",
	"tomato sauce",
	"passata",
	"pasta sauce",
	"pizza sauce",
	"bbq sauce",
	"barbecue sauce",
	"soy sauce",
	"sweet chilli sauce",
	"hot sauce",
	"worcestershire sauce",
	"mayonnaise",
	"mustard",
	"tomato ketchup",
	"ketchup",
	"relish",
	"chutney",
	"pesto",
	"gravy",
	"stock powder",
	"stock cubes",
	"liquid stock",
	"stock",
	"baked beans",
	"pineapple slices",
	"pineapple pieces",
	"crushed pineapple",
	"pineapple",
	"peach slices",
	"sliced peaches",
	"peaches",
	"apricot halves",
	"apricots",
	"pear halves",
	"pears",
	"fruit salad",
	"fruit cocktail",
	"mango slices",
	"mandarin segments",
	"spaghetti",
	"kidney beans",
	"chickpeas",
	"lentils",
	"tuna",
	"salmon",
	"sardines",
	"coconut milk",
	"coconut cream",
	"pasta",
	"penne",
	"fettuccine",
	"lasagne",
	"macaroni",
	"noodles",
	"rice",
	"quinoa",
	"couscous",
	"oats",
	"porridge",
	"muesli",
	"granola",
	"cereal",
	"cornflakes",
	"plain flour",
	"self raising flour",
	"flour",
	"caster sugar",
	"brown sugar",
	"icing sugar",
	"sugar",
	"baking powder",
	"baking soda",
	"bicarb soda",
	"cocoa",
	"vanilla essence",
	"vanilla extract",
	"olive oil",
	"vegetable oil",
	"canola oil",
	"oil",
	"vinegar",
	"salt",
	"pepper",
	"herbs",
	"spices",
	"curry paste",
	"curry powder",
	"taco seasoning",
	"seasoning",
	"crackers",
	"rice cakes",
	"corn chips",
	"white chocolate chips",
	"dark chocolate chips",
	"milk chocolate chips",
	"chocolate chips",
	"choc chips",
	"baking bits",
	"chips",
	"pretzels",
	"popcorn",
	"muesli bars",
	"protein bars",
	"biscuits",
	"cookies",
	"wafer rolls",
	"wafers",
	"chocolate",
	"lollies",
	"nuts",
	"almonds",
	"cashews",
	"dried fruit",
	"sultanas",
	"ice cream topping",
	"drinking chocolate",
	"hot chocolate",
	"instant coffee",
	"coffee beans",
	"coffee pods",
	"coffee capsules",
	"coffee sachets",
	"coffee mate",
	"iced coffee",
	"coffee",
	"tea bags",
	"tea",
	"soft drink",
	"mineral water",
	"sparkling water",
	"water",
	"cordial",
	"orange juice",
	"apple juice",
	"juice",
	"sports drink",
	"energy drink",
	"kombucha",
	"full cream milk",
	"skim milk",
	"lite milk",
	"almond milk",
	"oat milk",
	"soy milk",
	"long life milk",
	"milk",
	"greek yoghurt",
	"yoghurt",
	"yogurt",
	"cream cheese",
	"sour cream",
	"thickened cream",
	"cream",
	"butter",
	"margarine",
	"tasty cheese",
	"grated cheese",
	"cheese slices",
	"feta",
	"parmesan",
	"mozzarella",
	"cheese",
	"eggs",
	"bacon",
	"ham",
	"sausages",
	"chicken breast",
	"chicken thighs",
	"chicken",
	"mince",
	"beef",
	"pork",
	"lamb",
	"fish",
	"prawns",
	"tofu",
	"hummus",
	"dip",
	"ice cream",
	"frozen peas",
	"frozen vegetables",
	"frozen berries",
	"chips",
	"pizza",
	"pies",
	"garlic bread",
	"roti bread",
	"naan bread",
	"turkish bread",
	"banana bread",
	"bread mix",
	"bread",
	"wraps",
	"tortillas",
	"english muffins",
	"crumpets",
	"bagels",
	"rolls",
	"toilet paper",
	"paper towel",
	"tissues",
	"dishwasher tablets",
	"dishwashing liquid",
	"laundry liquid",
	"laundry powder",
	"fabric softener",
	"bleach",
	"spray cleaner",
	"surface spray",
	"cleaner",
	"sponges",
	"bin bags",
	"garbage bags",
	"cling wrap",
	"foil",
	"baking paper",
	"zip bags",
	"batteries",
	"light globes",
	"toothpaste",
	"toothbrush",
	"mouthwash",
	"dental floss",
	"shampoo",
	"conditioner",
	"body wash",
	"soap",
	"hand wash",
	"deodorant",
	"razors",
	"shaving cream",
	"sunscreen",
	"moisturiser",
	"cotton buds",
	"nappies",
	"baby wipes",
	"wipes",
	"dog food",
	"cat food",
	"cat litter",
	"dog treats",
	"ginger beer",
	"pale ale",
	"mid strength lager",
	"lager",
	"stout",
	"beer",
	"cider",
	"seltzer",
	"premix",
	"shiraz",
	"cabernet sauvignon",
	"merlot",
	"pinot noir",
	"sauvignon blanc",
	"chardonnay",
	"pinot grigio",
	"pinot gris",
	"moscato",
	"prosecco",
	"rose",
	"sparkling wine",
	"red wine",
	"white wine",
	"wine",
	"vodka",
	"gin",
	"bourbon",
	"whisky",
	"whiskey",
	"rum",
	"tequila",
	"liqueur",
	"paracetamol",
	"ibuprofen",
	"aspirin",
	"antihistamine",
	"cold and flu",
	"cough syrup",
	"cough",
	"throat lozenges",
	"lozenges",
	"nasal spray",
	"eye drops",
	"antacid",
	"multivitamin",
	"vitamin d",
	"vitamin c",
	"vitamin b",
	"fish oil",
	"magnesium",
	"probiotic",
	"electrolytes",
	"pregnancy test",
	"face wash",
	"hand sanitiser",
	"first aid kit",
	"strips",
	"nappy rash cream"
].map((k) => k.split(" ").pop()), ...[
	"crumbs",
	"crumb",
	"frother",
	"frothers",
	"wheats",
	"mandarins",
	"mandarin",
	"kransky",
	"kranskys",
	"formula",
	"maker",
	"grater",
	"knife",
	"dish",
	"twisties",
	"pie",
	"pies",
	"bubbles",
	"crackers",
	"cracker",
	"scroll",
	"scrolls",
	"rolls",
	"roll",
	"bars",
	"bar",
	"cake",
	"cakes",
	"pickles",
	"creamer",
	"stock",
	"noodles",
	"noodle",
	"shapes",
	"chips",
	"sauce",
	"paste",
	"powder",
	"spread",
	"biscuits",
	"cookies",
	"muffins",
	"slice",
	"mix",
	"cubes",
	"gravy",
	"soup",
	"dip",
	"dressing",
	"marinade",
	"seasoning",
	"drink",
	"juice",
	"cordial",
	"snack",
	"snacks",
	"pods",
	"capsules",
	"tablets",
	"wipes",
	"spray",
	"puffs",
	"rings",
	"bites",
	"balls",
	"nuggets",
	"pieces",
	"strips",
	"kiev",
	"schnitzel",
	"pizza",
	"pasta",
	"lasagne",
	"wraps",
	"buns",
	"loaf",
	"cereal",
	"flakes",
	"oats",
	"popcorn",
	"crisps",
	"chocolate",
	"block",
	"icecream",
	"cream",
	"custard",
	"jelly",
	"yoghurt",
	"milk",
	"cheese"
]]);
// src/lib/brandKinds.ts
/** [brand, the kind of thing it usually is]. */
var BRAND_KINDS = [
	["abbott's bakery", "bread"],
	["aqium", "hand sanitiser"],
	["beerenberg", "jam"],
	["cadbury", "chocolate"],
	["campos", "coffee beans"],
	["capilano", "honey"],
	["cenovis", "multivitamin"],
	["chobani", "yoghurt"],
	["clearblue", "pregnancy test"],
	["cobram estate", "olive oil"],
	["coca-cola", "soft drink"],
	["cottee's", "jam"],
	["dine", "cat food"],
	["diplomat", "tea bags"],
	["dolmio", "pasta sauce"],
	["fancy feast", "cat food"],
	["farmers union", "yoghurt"],
	["grinders", "coffee beans"],
	["handee", "paper towel"],
	["jalna", "yoghurt"],
	["john west", "tuna"],
	["kellogg's", "cereal"],
	["kettle", "chips"],
	["kleenex", "tissues"],
	["l'or", "coffee pods"],
	["la molisana", "pasta"],
	["la roche posay", "sunscreen"],
	["lake macquarie", "eggs"],
	["listerine", "mouthwash"],
	["lurpak", "butter"],
	["magnum", "ice cream"],
	["manning valley", "eggs"],
	["mayver's", "peanut butter"],
	["milklab", "milk"],
	["mission", "wraps"],
	["mitchum", "deodorant"],
	["morning fresh", "dishwashing liquid"],
	["moro", "olive oil"],
	["mount franklin", "sparkling water"],
	["nerada", "tea bags"],
	["nuttelex", "spread"],
	["old el paso", "wraps"],
	["pace farm", "eggs"],
	["pic's", "peanut butter"],
	["rexona", "deodorant"],
	["riviana", "rice"],
	["sacla", "pasta sauce"],
	["san pellegrino", "mineral water"],
	["san remo", "pasta"],
	["saxa", "salt"],
	["sensodyne", "toothpaste"],
	["so good", "soy milk"],
	["starbucks by nespresso", "coffee pods"],
	["sunny queen", "eggs"],
	["sunrice", "rice"],
	["surgipack", "first aid kit"],
	["t2", "tea bags"],
	["tamar valley", "yoghurt"],
	["tassal", "salmon"],
	["tetley", "tea bags"],
	["tilda", "rice"],
	["twinings", "tea bags"],
	["vaalia", "yoghurt"],
	["viva", "paper towel"],
	["weet-bix", "cereal"],
	["western star", "butter"],
	["westgold", "butter"],
	["whiskas", "cat food"],
	["white glo", "toothpaste"],
	["yoplait", "yoghurt"],
	["yopro", "yoghurt"],
	["coke", "soft drink"],
	["pepsi", "soft drink"],
	["milo", "drinking chocolate"],
	["nutella", "hazelnut spread"],
	["vegemite", "spread"],
	["bega", "cheese"],
	["mainland", "cheese"],
	["philadelphia", "cream cheese"],
	["arnott's", "biscuits"],
	["smith's", "chips"],
	["doritos", "corn chips"],
	["uncle tobys", "oats"],
	["maggi", "noodles"],
	["steggles", "chicken"],
	["tip top", "bread"],
	["helga's", "bread"],
	["wonder", "bread"],
	["dairy farmers", "milk"],
	["pauls", "milk"],
	["a2", "milk"],
	["bulla", "cream"],
	["peters", "ice cream"],
	["streets", "ice cream"],
	["golden gaytime", "ice cream"],
	["finish", "dishwasher tablets"],
	["omo", "laundry liquid"],
	["cold power", "laundry liquid"],
	["quilton", "toilet paper"],
	["sorbent", "toilet paper"],
	["huggies", "nappies"],
	["babylove", "nappies"],
	["colgate", "toothpaste"],
	["oral-b", "toothbrush"],
	["schmackos", "dog treats"],
	["felix", "cat food"],
	["devondale", "milk"],
	["panadol", "paracetamol"],
	["panamax", "paracetamol"],
	["herron", "paracetamol"],
	["nurofen", "ibuprofen"],
	["advil", "ibuprofen"],
	["claratyne", "antihistamine"],
	["zyrtec", "antihistamine"],
	["telfast", "antihistamine"],
	["codral", "cold and flu"],
	["strepsils", "throat lozenges"],
	["hydralyte", "electrolytes"],
	["berocca", "multivitamin"],
	["gaviscon", "antacid"],
	["mylanta", "antacid"],
	["bepanthen", "nappy rash cream"],
	["sudocrem", "nappy rash cream"],
	["band-aid", "strips"],
	["elastoplast", "strips"],
	["vb", "lager"],
	["victoria bitter", "lager"],
	["xxxx", "lager"],
	["carlton", "lager"],
	["great northern", "lager"],
	["tooheys", "lager"],
	["hahn", "lager"],
	["corona", "lager"],
	["heineken", "lager"],
	["peroni", "lager"],
	["asahi", "lager"],
	["stella artois", "lager"],
	["coopers", "pale ale"],
	["stone & wood", "pale ale"],
	["james squire", "pale ale"],
	["little creatures", "pale ale"],
	["somersby", "cider"],
	["strongbow", "cider"],
	["white claw", "seltzer"],
	["smirnoff", "vodka"],
	["absolut", "vodka"],
	["grey goose", "vodka"],
	["jim beam", "bourbon"],
	["jack daniel's", "whiskey"],
	["canadian club", "whisky"],
	["johnnie walker", "whisky"],
	["jameson", "whiskey"],
	["bundaberg", "rum"],
	["bacardi", "rum"],
	["captain morgan", "rum"],
	["gordon's", "gin"],
	["tanqueray", "gin"],
	["bombay sapphire", "gin"],
	["four pillars", "gin"],
	["jose cuervo", "tequila"],
	["baileys", "liqueur"],
	["kahlua", "liqueur"],
	["yellow tail", "wine"],
	["jacob's creek", "wine"],
	["penfolds", "wine"]
];
var norm = (s) => s.toLowerCase().replace(/['’]/g, "").replace(/[^a-z0-9&]+/g, " ").trim();
BRAND_KINDS.map(([b, k]) => [norm(b), k]).sort((a, b) => b[0].length - a[0].length);
// src/stores/rank.ts
var STOP = /* @__PURE__ */ new Set([
	"the",
	"and",
	"with",
	"of",
	"a",
	"in",
	"for",
	"pack",
	"pk",
	"x",
	"each",
	"ea",
	"per",
	"new",
	"value"
]);
[...DRINKS_LIST()];
function DRINKS_LIST() {
	return [
		"gin",
		"vodka",
		"whisky",
		"whiskey",
		"rum",
		"bourbon",
		"tequila",
		"liqueur",
		"brandy",
		"wine",
		"beer",
		"lager",
		"cider",
		"seltzer"
	];
}
new Set(DRINKS_LIST());
function stem(w) {
	if (w === "dishwasher" || w === "dishwashing") return "dishwash";
	if (w.length > 4 && w.endsWith("oes")) return w.slice(0, -2);
	if (w.length > 4 && w.endsWith("ies")) return `${w.slice(0, -3)}y`;
	if (w.length > 3 && w.endsWith("s") && !w.endsWith("ss")) return w.slice(0, -1);
	return w;
}
function tokens(s) {
	if (!s) return [];
	return s.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/['’]/g, "").replace(/&/g, " ").split(/[^a-z0-9]+/).filter((w) => w && !STOP.has(w) && !/^\d+(\.\d+)?(g|kg|ml|l|pk|pack|x)?$/.test(w)).map((w) => SAME[w] ?? w).map(stem);
}
/** Spellings that mean the same thing (0.7.5). */
var SAME = {
	yogurt: "yoghurt",
	yogurts: "yoghurt",
	flavor: "flavour",
	flavored: "flavoured",
	color: "colour",
	colors: "colour"
};
new Set([...PRODUCT_NOUNS].map((w) => stem(w)));
// src/lib/otherSizes.ts
/** Words that only say how it's packed or what kind of drink it is, never which product it is. Stemmed, as tokens() does. */
var PACKING = new Set([
	"soft",
	"drink",
	"multipack",
	"multi",
	"value",
	"bulk",
	"family",
	"case",
	"carton",
	"can",
	"tin",
	"bottle",
	"glass",
	"mini",
	"pouch",
	"jar",
	"tub",
	"block",
	"refill",
	"squeeze",
	"squeezy",
	"share",
	"sharing",
	"size",
	"bonus",
	"packet",
	"pack",
	"pk",
	"ml",
	"l",
	"lt",
	"ltr",
	"litre",
	"liter",
	"g",
	"kg",
	"gram",
	"x"
].map((w) => tokens(w)[0] ?? w));
// src/lib/costcoSizing.ts
var ESTIMATED = /\(estimated\)\s*$/i;
/** The size of a Costco product when it was worked out from Costco's unit price (an estimate); otherwise nothing (read the words as usual). */
function costcoEstimatedSize(p) {
	if (p.chain !== "costco" || !p.size || !ESTIMATED.test(p.size)) return void 0;
	const s = packSize(p.size.replace(ESTIMATED, ""), void 0);
	if (!s || s.unit === "ea") return void 0;
	return {
		size: {
			qty: s.qty,
			unit: s.unit,
			basis: "estimated",
			from: "costco"
		},
		packCount: packSize(void 0, p.name)?.count
	};
}
// src/lib/unitPrice.ts
var DRINK = /\b(soft ?drinks?|cola|coke|lemonade|sprite|fanta|pepsi|solo|schweppes|mountain dew|ginger beer|creaming soda|tonic|soda|mineral water|spring water|sparkling|water|juice|cordial|energy drinks?|iced tea|beer|lager|ale|cider|stout|seltzer|premix|rtd|cans?|bottles?|stubbies|longnecks?)\b/i;
/** "24 Pack", "30 cans" or "6pk": how many in the pack (more than one). */
function packCountOf(name, size) {
	for (const text of [size, name]) {
		const m = text?.toLowerCase().match(/(\d+)\s*(?:packs?|pk|cans?|bottles?|stubbies)\b/);
		const n = m ? parseInt(m[1], 10) : 0;
		if (n > 1) return n;
	}
}
var toBase = (n, u) => u === "kg" ? {
	qty: n * 1e3,
	unit: "g"
} : u === "g" ? {
	qty: n,
	unit: "g"
} : u === "l" ? {
	qty: n * 1e3,
	unit: "ml"
} : {
	qty: n,
	unit: "ml"
};
/** The size a shop's own unit price says: $23.50 at "$2.61 / 1L" is 9 L. Snapped when it is within 1.5% of a round number. */
function fromUnitPrice(text, price) {
	if (!text || !price || !(price > 0)) return void 0;
	const m = text.toLowerCase().replace(/litres?|liters?/g, "l").match(/\$\s*(\d+(?:\.\d+)?)\s*(?:per|\/)\s*(\d+(?:\.\d+)?)?\s*(kg|g|ml|l)\b/);
	if (!m) return void 0;
	const u = parseFloat(m[1]);
	if (!(u > 0)) return void 0;
	const base = toBase(price / u * (m[2] ? parseFloat(m[2]) : 1), m[3]);
	const snap = Math.round(base.qty / 25) * 25;
	const qty = snap > 0 && Math.abs(snap / base.qty - 1) <= .015 ? snap : Math.round(base.qty);
	return qty > 0 ? {
		qty,
		unit: base.unit
	} : void 0;
}
/** What the words say: the person's amount, the name, the size, the shop's unit price. No look-alikes yet. */
function readSize(p) {
	const costco = !p.qty ? costcoEstimatedSize(p) : void 0;
	if (costco) return costco;
	const pc = packCountOf(p.name, p.size);
	if (p.qty && p.qtyUnit) {
		const own = packSize(p.size, p.name);
		const count = p.qtyUnit !== "ea" ? own && own.unit === p.qtyUnit && own.count && own.count > 1 ? own.count : pc : void 0;
		return {
			size: {
				qty: p.qty,
				unit: p.qtyUnit,
				count,
				basis: "confirmed"
			},
			packCount: count ?? pc
		};
	}
	const tries = [
		packSize(p.size, p.name),
		packSize(void 0, p.name),
		packSize(p.size, void 0),
		fromUnitPrice(p.unitPriceText, p.price)
	];
	let measured = tries.find((t) => t && t.unit !== "ea");
	const named = tries[1];
	if (measured && named && measured !== named && named.unit === measured.unit && !(measured.count && measured.count > 1) && !(named.count && named.count > 1)) {
		const gap = Math.abs(measured.qty - named.qty) / named.qty;
		if (gap > 0 && gap <= .03) measured = named;
	}
	if (measured) {
		const count = measured.count ?? (pc && measured.unit !== "ea" ? pc : void 0);
		return {
			size: {
				qty: measured.qty,
				unit: measured.unit,
				count: count && count > 1 ? count : void 0,
				basis: "shop"
			},
			packCount: count ?? pc
		};
	}
	const counted = tries.find((t) => t && t.unit === "ea");
	if (counted && pc && DRINK.test(`${p.name} ${p.size ?? ""}`)) return { packCount: pc };
	if (counted) return {
		size: {
			qty: counted.qty,
			unit: "ea",
			basis: "shop"
		},
		packCount: pc
	};
	return { packCount: pc };
}
var code = (b) => {
	const d = (b ?? "").replace(/\D/g, "").replace(/^0+/, "");
	return d.length >= 8 ? d : void 0;
};
var brandWords = (p) => {
	const b = tokens(p.brand);
	return b.length ? b : tokens(p.name).slice(0, 1);
};
var inName = (words, all) => words.length > 0 && words.every((w) => all.has(w));
/** Words that make no difference to which product it is. */
var FILLER = new Set([
	"cca",
	"flavour",
	"flavor",
	"flavoured",
	"flavored",
	"australia",
	"australian",
	"aust",
	"brand"
].map((w) => tokens(w)[0] ?? w));
/**
* The same product line under another shop's name: the same brand and the same words once packing
* and filler are taken out. "Sprite Soft Drink Cans Lemonade Cca Flavour" and "Sprite Lemonade Soft
* Drink Cans" are; "Sprite Zero Lemonade" isn't (zero is a different drink).
*/
function sameProductLine(a, b) {
	const ba = brandWords(a);
	const bb = brandWords(b);
	const wa = /* @__PURE__ */ new Set([...tokens(a.name), ...tokens(a.brand)]);
	const wb = /* @__PURE__ */ new Set([...tokens(b.name), ...tokens(b.brand)]);
	if (!(inName(ba, wa) && inName(ba, wb) || inName(bb, wa) && inName(bb, wb))) return false;
	const brands = /* @__PURE__ */ new Set([...ba, ...bb]);
	const core = (p) => new Set(tokens(p.name).filter((w) => !brands.has(w) && !PACKING.has(w) && !FILLER.has(w) && !/\d/.test(w) && !/^\d*(ml|l|g|kg)$/.test(w)));
	const ca = core(a);
	const cb = core(b);
	if (ca.size !== cb.size) return false;
	for (const w of ca) if (!cb.has(w)) return false;
	return true;
}
/** Sizes that are nearly always the same. Only ever a suggestion for the person to confirm. */
var COMMON = [
	{
		test: /\b(soft ?drinks?|cola|coke|lemonade|sprite|fanta|pepsi|solo|schweppes|mountain dew|ginger beer|creaming soda|tonic|soda)\b/i,
		not: /\b(bottles?|litres?|liters?|\d+\s?l)\b/i,
		each: 375,
		unit: "ml",
		min: 6,
		why: "Soft drink cans are usually 375 mL."
	},
	{
		test: /\b(beer|lager|ale|cider|stout|seltzer|premix|rtd)\b/i,
		not: /\b(bottles?|stubbies|longnecks?|litres?|liters?|\d+\s?l)\b/i,
		each: 375,
		unit: "ml",
		min: 4,
		why: "Cans of beer and cider are usually 375 mL."
	},
	{
		test: /\b(water)\b/i,
		not: /\b(cans?|litres?|liters?|\d+\s?l)\b/i,
		each: 600,
		unit: "ml",
		min: 6,
		why: "Bottles of water in a multipack are usually 600 mL."
	}
];
function commonGuess(p, count) {
	if (!count || count < 2) return void 0;
	const text = `${p.name} ${p.size ?? ""}`;
	for (const c of COMMON) if (count >= c.min && c.test.test(text) && !(c.not && c.not.test(text)) && (c.each !== 600 || /\bbottles?\b/i.test(text) || !/\bcans?\b/i.test(text))) return {
		qty: c.each * count,
		unit: c.unit,
		count,
		why: c.why
	};
}
var SAME_PRICE = .03;
/**
* The size of one product, from its own words, then a barcode match in `pool`, then a look-alike
* there (same brand, line, pack count and price each), then a common-size guess (not used to
* compare). `pool` is every other product to look at (the item's other shops, the catalogue).
*/
function sizeUp(target, pool = []) {
	const own = readSize(target);
	if (own.size) return {
		size: own.size,
		packCount: own.packCount,
		unknown: false
	};
	const read = pool.filter((o) => o !== target && !(o.id && o.id === target.id)).map((o) => ({
		o,
		r: readSize(o)
	})).filter((x) => x.r.size);
	const mine = code(target.barcode);
	if (mine) {
		const hit = read.find((x) => code(x.o.barcode) === mine);
		if (hit?.r.size) {
			const s = hit.r.size;
			return {
				size: {
					qty: s.qty,
					unit: s.unit,
					count: s.count ?? own.packCount,
					basis: "barcode",
					from: from(hit.o)
				},
				packCount: own.packCount,
				unknown: false
			};
		}
	}
	const count = own.packCount;
	if (count && count > 1 && target.price !== void 0 && target.price > 0) {
		const each = target.price / count;
		const twin = read.find(({ o, r }) => {
			const s = r.size;
			if (s.unit === "ea" || (s.count ?? r.packCount) !== count || s.basis === "estimated") return false;
			if (o.price === void 0 || !(o.price > 0)) return false;
			if (Math.abs(o.price / count / each - 1) > SAME_PRICE) return false;
			return sameProductLine(target, o);
		});
		if (twin) {
			const s = twin.r.size;
			return {
				size: {
					qty: s.qty,
					unit: s.unit,
					count,
					basis: "estimated",
					from: from(twin.o)
				},
				packCount: count,
				unknown: false
			};
		}
	}
	return {
		guess: commonGuess(target, count),
		packCount: count,
		unknown: true
	};
}
var from = (o) => o.chain ?? "";
/** A product's sizing: from the item's look-alikes when it has been worked out, else from its own words. */
function sizingOf(p) {
	return p.sizing ?? sizeUp(p);
}
// src/lib/verdict.ts
/**
* How much is in a product, from what you typed in, or its size and name. A "30 Pack" of
* "375ml" cans is 11,250 ml, so it compares by the litre with a Woolworths "375mL x 30 pack".
* count is how many are in the pack, when the size says.
*/
function productQty(p) {
	const s = sizingOf(p).size;
	return {
		qty: s?.qty,
		unit: s?.unit,
		count: s?.count
	};
}
// src/lib/shopTotals.ts
/**
* "Any size": how many of `pick` it takes to get `qty` times the amount of `usual` (three 500 g bags
* for 1.5 kg), or undefined when their amounts can't be set against each other. The list's own
* count (anySize); 0.9.5 (final review): the server's spending counts the same.
*/
function packsFor(pick, usual, qty) {
	const [q, r] = alike({ product: pick }, { product: usual });
	if (!q.qty || !r.qty || q.unit !== r.unit) return void 0;
	return Math.max(1, Math.ceil(r.qty * qty / q.qty - 1e-9));
}
/**
* Two products' amounts, measured the same way. Toilet paper is the catch (0.8.9): one shop says
* "4,320 sheets", another "48 pack", and both read as a count, so a 48-pack came out as costing
* 90 times the 24-pack. A size in sheets set against one in packs is counted in rolls on both
* sides ("… 24 Pack"); when the rolls can't be told, they aren't compared by amount at all.
*/
function alike(a, b) {
	const qa = productQty(a.product);
	const qb = productQty(b.product);
	const sheets = (o) => !o.product.qty && inSheets(o.product.size);
	const sa = sheets(a);
	const sb = sheets(b);
	if (sa === sb) return [qa, qb];
	const rolls = (o, q, isSheets) => isSheets ? {
		qty: rollsIn(o.product.name),
		unit: rollsIn(o.product.name) ? "ea" : void 0
	} : q;
	const ra = rolls(a, qa, sa);
	const rb = rolls(b, qb, sb);
	return ra.qty && rb.qty ? [ra, rb] : [{}, {}];
}
// src/server-core/index.ts
var CORE = {
	version: "1.1.0",
	protocol: 3
};
/** A value node:sqlite can bind: null, numbers, strings, bytes (booleans as 1/0, the rest as text). */
function bindable(args) {
	return (args ?? []).map((a) => a === void 0 || a === null ? null : typeof a === "boolean" ? a ? 1 : 0 : typeof a === "number" || typeof a === "string" || typeof a === "bigint" || a instanceof Uint8Array ? a : String(a));
}
/**
* The engine's database (SyncDb) on a node:sqlite DatabaseSync, synchronously: query = prepare().all(),
* exec = prepare().run(), transaction = BEGIN/COMMIT, nested ones joining the outer one (as sqldb.ts).
*/
function syncDbOfNode(db) {
	let depth = 0;
	return {
		query(sql, args) {
			return db.prepare(sql).all(...bindable(args)).map((r) => ({ ...r }));
		},
		exec(sql, args) {
			db.prepare(sql).run(...bindable(args));
		},
		transaction(body) {
			if (depth++ === 0) db.exec("BEGIN");
			try {
				body();
				if (depth === 1) db.exec("COMMIT");
			} catch (e) {
				if (depth === 1) db.exec("ROLLBACK");
				throw e;
			} finally {
				depth--;
			}
		}
	};
}
/** The app's SqlDriver on a node:sqlite DatabaseSync (for migrate, and anything written for the app's driver). */
function sqlDriverOfNode(db) {
	const run = (sql, params) => {
		const r = db.prepare(sql).run(...bindable(params));
		return {
			changes: Number(r.changes),
			lastId: Number(r.lastInsertRowid)
		};
	};
	return {
		async query(sql, params) {
			return db.prepare(sql).all(...bindable(params)).map((r) => ({ ...r }));
		},
		async run(sql, params) {
			return run(sql, params);
		},
		async batch(ops) {
			db.exec("BEGIN");
			try {
				for (const op of ops) run(op.sql, op.params);
				db.exec("COMMIT");
			} catch (e) {
				db.exec("ROLLBACK");
				throw e;
			}
		}
	};
}
/**
* Brings a node:sqlite database up to Restock's schema: MIGRATIONS in order, each with its data
* step, exactly as the app's initDb does (PRAGMA user_version counts them). Safe to run every start.
* The caller sets `PRAGMA journal_mode=WAL` and sync_meta device/name itself.
*/
async function migrate(db) {
	await migrate$1(sqlDriverOfNode(db));
}
export { ALIAS_PREFIX, ALL_TABS, COMPACT_AFTER_MS, CORE, EMPTY_GAP_MS, EMPTY_HOLD_MS, HA_MORE_MAX, HA_PHONE, HaError, KEEP_MONTHS, KEEP_PREFIX, MIGRATIONS, MIN_APP, MIN_HA_VERSION, MONTH_MS, OLD_APP_ERROR, OLD_DELETE_MS, RECOVERY_BYTES, RSA3, RSE3, RSH3, RSJ3, SERVER_KEY_INFO, SERVER_PRICES_MS, TABLES, TOKEN_REFUSED, WebSyncEngine, allowedName, allowedNameV3, appTooOld, applyRows, b64u, base32, candidates, checkListRow, cleanMore, cleanSummary, cleanTab, decode, ecdh, emptyState, fileDevice, formatRecovery, haKey, haLineId, haLists, haProblem, haScopes, syncRound as haSyncRound, syncRound, handoverKey, hex, hkdf32, inScope, isListRow, isSyncFile, joinKey, joinTabs, keepCutoff, keepMonthsOk, keysFileKey, lineSummary, linkKey, loginKeyOf, loginProof, macOk, matchKey, matchOne, memberJoinText, migrate, newBackupKey, newEcdhKey, newJavaKeyPair, newer, oldAppWords, onHaList, openBackupKey, openGift, openHa, openHandover, openJoin, openJson, openKeysFile, openLink, openPhoneBackup, openRecovery, openRsf1, openWebKeys, openWithAny, ownerOnly, packsFor, parseAuthorization, parseLine, parseServerRow, parseShares, parseTabs, pkcs8Of, pointOf, privOfPkcs8, publicOf, random, recoveryKeyOf, requestMac, requestText, restApi, sealBackupKey, sealGift, sealHa, sealHandover, sealJoin, sealJson, sealKeysFile, sealLink, sealPhoneBackup, sealRecovery, sealRsf1, sealWebKeys, serverFileName, serverKeyOf, sessionKeyOf, settingChangeOk, settingTab, sha256hex, signText, signWithPkcs8, signedText, spkiOf, sqlDriverOfNode, stripCard, summaryOf, syncDbOfNode, tooOld, unb64, unbase32, verifySig, webAuthorization, webFileName };
