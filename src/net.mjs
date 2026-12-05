// Which addresses count as "at home": private ranges, link-local, loopback and Tailscale (100.64/10).
// From restock-server (src/server.mjs).

import { BlockList, isIP } from 'node:net';

const HOME = new BlockList();
for (const [net, bits] of [['127.0.0.0', 8], ['10.0.0.0', 8], ['172.16.0.0', 12], ['192.168.0.0', 16], ['169.254.0.0', 16], ['100.64.0.0', 10]]) HOME.addSubnet(net, bits, 'ipv4');
for (const [net, bits] of [['::1', 128], ['fc00::', 7], ['fe80::', 10]]) HOME.addSubnet(net, bits, 'ipv6');

/** Is this a home (or Tailscale) address? Anything that isn't a plain address counts as not. */
export function isHomeAddress(addr) {
  let a = String(addr ?? '').trim().replace(/^"|"$/g, '');
  const bracket = /^\[([^\]]+)\](?::\d+)?$/.exec(a);
  if (bracket) a = bracket[1];
  else if (/^\d+\.\d+\.\d+\.\d+:\d+$/.test(a)) a = a.replace(/:\d+$/, '');
  a = a.replace(/%.*$/, '');
  const m = /^::ffff:(\d+\.\d+\.\d+\.\d+)$/i.exec(a);
  if (m) a = m[1];
  const v = isIP(a);
  return v === 4 ? HOME.check(a, 'ipv4') : v === 6 ? HOME.check(a, 'ipv6') : false;
}

/** "Plain" form of an address as a socket gives it: no ::ffff: for IPv4, no brackets, port or zone. */
export function plainAddress(addr) {
  let a = String(addr ?? '').trim().replace(/^"|"$/g, '');
  const bracket = /^\[([^\]]+)\](?::\d+)?$/.exec(a);
  if (bracket) a = bracket[1];
  else if (/^\d+\.\d+\.\d+\.\d+:\d+$/.test(a)) a = a.replace(/:\d+$/, '');
  a = a.replace(/%.*$/, '');
  const m = /^::ffff:(\d+\.\d+\.\d+\.\d+)$/i.exec(a);
  return m ? m[1] : a;
}

/**
 * The proxies whose X-Forwarded-For / CF-Connecting-IP are believed (PLENTY_TRUSTED_PROXIES: addresses or ranges,
 * separated by commas or spaces, like "172.18.0.5, 192.168.1.2/32"). Without it: the server itself and Docker's own
 * networks (172.16.0.0/12), where a tunnel or proxy in the same stack connects from. Not every home address any more:
 * any phone or gadget on the network could then make up where it's from (0.20.0).
 */
export const DEFAULT_PROXIES = '127.0.0.0/8, ::1/128, 172.16.0.0/12';
export function parseProxies(list) {
  const bl = new BlockList();
  const bad = [];
  for (const part of String(list ?? '').split(/[\s,]+/).filter(Boolean)) {
    const [net, bitsRaw] = part.split('/');
    const a = plainAddress(net);
    const v = isIP(a);
    const bits = bitsRaw == null ? (v === 6 ? 128 : 32) : Number(bitsRaw);
    if (!v || !Number.isInteger(bits) || bits < 0 || bits > (v === 6 ? 128 : 32)) {
      bad.push(part);
      continue;
    }
    bl.addSubnet(a, bits, v === 6 ? 'ipv6' : 'ipv4');
  }
  return { check: (addr) => {
    const a = plainAddress(addr);
    const v = isIP(a);
    return v === 4 ? bl.check(a, 'ipv4') : v === 6 ? bl.check(a, 'ipv6') : false;
  }, bad };
}

// ---------------------------------------------------------------- addresses the server must not fetch for people
const BLOCKED = new BlockList();
// not on the internet: this host, private networks, Tailscale/CGNAT, link-local (cloud metadata), "this network",
// IETF and documentation ranges, benchmarking, multicast and reserved
for (const [net, bits] of [['0.0.0.0', 8], ['10.0.0.0', 8], ['100.64.0.0', 10], ['127.0.0.0', 8], ['169.254.0.0', 16], ['172.16.0.0', 12],
  ['192.0.0.0', 24], ['192.0.2.0', 24], ['192.88.99.0', 24], ['192.168.0.0', 16], ['198.18.0.0', 15], ['198.51.100.0', 24], ['203.0.113.0', 24],
  ['224.0.0.0', 4], ['240.0.0.0', 4]]) BLOCKED.addSubnet(net, bits, 'ipv4');
for (const [net, bits] of [['::', 128], ['::1', 128], ['64:ff9b:1::', 48], ['100::', 64], ['2001::', 32], ['2001:db8::', 32],
  ['2002::', 16], ['fc00::', 7], ['fe80::', 10], ['fec0::', 10], ['ff00::', 8]]) BLOCKED.addSubnet(net, bits, 'ipv6');
// never, not even for an admin: cloud metadata services
const NEVER = new Set(['169.254.169.254', '169.254.170.2', 'fd00:ec2::254', '100.100.100.200']);

/**
 * May the server fetch from this address? [home]: home and private addresses are allowed too (what an admin set up:
 * a calendar on Nextcloud at home). Cloud metadata addresses never are. Anything that isn't a plain address isn't.
 */
export function fetchableAddress(addr, { home = false } = {}) {
  const a = plainAddress(addr).toLowerCase();
  const v = isIP(a);
  if (!v || NEVER.has(a) || a === '0.0.0.0' || a === '::') return false;
  // an IPv4 address written as IPv6 (::ffff:a.b.c.d, ::a.b.c.d, or NAT64's 64:ff9b::a.b.c.d) is checked as that IPv4 address
  if (v === 6) {
    const g = groupsOf(a);
    const zero = (n) => g.slice(0, n).every((x) => x === 0);
    const v4 = () => `${g[6] >> 8}.${g[6] & 255}.${g[7] >> 8}.${g[7] & 255}`;
    if ((zero(5) && g[5] === 0xffff) || (zero(6) && (g[6] || g[7] > 1)) || (g[0] === 0x64 && g[1] === 0xff9b && g.slice(2, 6).every((x) => x === 0))) return fetchableAddress(v4(), { home });
  }
  if (home) return true;
  return v === 4 ? !BLOCKED.check(a, 'ipv4') : !BLOCKED.check(a, 'ipv6');
}

/** An IPv6 address's eight 16-bit groups. */
function groupsOf(a) {
  let s = a;
  const dotted = /(\d+\.\d+\.\d+\.\d+)$/.exec(s);
  if (dotted) {
    const p = dotted[1].split('.').map(Number);
    s = s.slice(0, -dotted[1].length) + `${((p[0] << 8) | p[1]).toString(16)}:${((p[2] << 8) | p[3]).toString(16)}`;
  }
  const [head, tail] = s.split('::');
  const h = head ? head.split(':') : [];
  const t = tail != null && tail !== '' ? tail.split(':') : [];
  const fill = tail != null ? Array(8 - h.length - t.length).fill('0') : [];
  return [...h, ...fill, ...t].map((x) => parseInt(x || '0', 16));
}
