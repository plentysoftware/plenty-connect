// Fetching an address someone typed (a calendar link), so it can't be used to reach the household's own network.
//
// Every address the name resolves to is checked (net.fetchableAddress), and the connection is made only to an address
// that passed: the check sits in the socket's own lookup, so a name can't answer one address to the check and another
// to the connection. Redirects are followed by hand (at most 3), each one checked the same way. Whoever isn't an admin
// gets public internet addresses only; an admin's links may reach home addresses too (a calendar on Nextcloud).

import http from 'node:http';
import https from 'node:https';
import { lookup as dnsLookup } from 'node:dns';
import { isIP } from 'node:net';
import { fetchableAddress } from './net.mjs';

export class BlockedAddress extends Error {
  constructor(message = 'That address is on a private network.') {
    super(message);
    this.code = 'blocked';
  }
}

/** A lookup that only gives addresses that may be fetched. */
const guardedLookup = (home) => (hostname, options, cb) => {
  dnsLookup(hostname, { ...options, all: true, verbatim: true }, (err, addrs) => {
    if (err) return cb(err);
    const list = (Array.isArray(addrs) ? addrs : [{ address: addrs, family: options?.family || 4 }]);
    // every address the name has must be fine: a name with one public and one private address is refused
    if (!list.length || list.some((a) => !fetchableAddress(a.address, { home }))) return cb(new BlockedAddress());
    if (options?.all) return cb(null, list);
    return cb(null, list[0].address, list[0].family);
  });
};

/**
 * GET [url] the guarded way. Returns { status, headers, body (Buffer) }. Throws BlockedAddress, a timeout
 * (name 'AbortError'), a too-big Error (code 'too-big'), or a network error.
 */
export async function guardedGet(url, { home = false, timeout = 20_000, maxBytes = 5 * 1024 * 1024, headers = {}, maxRedirects = 3 } = {}) {
  const deadline = Date.now() + timeout;
  let u = new URL(url);
  for (let hop = 0; ; hop++) {
    if (u.protocol !== 'http:' && u.protocol !== 'https:') throw new BlockedAddress('Only http and https links work.');
    if (u.username || u.password) throw new BlockedAddress('Leave the sign-in out of the link.');
    const host = u.hostname.replace(/^\[|\]$/g, '');
    // a plain address never goes through the lookup: checked here
    if (isIP(host) && !fetchableAddress(host, { home })) throw new BlockedAddress();
    const r = await once(u, { home, deadline, maxBytes, headers });
    if ([301, 302, 303, 307, 308].includes(r.status) && r.headers.location) {
      if (hop >= maxRedirects) throw new BlockedAddress('That link sends you on too many times.');
      u = new URL(r.headers.location, u);
      continue;
    }
    return r;
  }
}

function once(u, { home, deadline, maxBytes, headers }) {
  return new Promise((resolve, reject) => {
    const left = deadline - Date.now();
    if (left <= 0) return reject(Object.assign(new Error('timed out'), { name: 'AbortError' }));
    const mod = u.protocol === 'https:' ? https : http;
    const req = mod.request(u, { method: 'GET', headers: { 'User-Agent': 'PlentyConnect', ...headers }, lookup: guardedLookup(home), agent: false, timeout: left }, (res) => {
      // a redirect's body isn't wanted
      if (res.statusCode >= 300 && res.statusCode < 400) {
        res.resume();
        return resolve({ status: res.statusCode, headers: res.headers, body: Buffer.alloc(0) });
      }
      const len = Number(res.headers['content-length'] ?? 0);
      if (len > maxBytes) {
        res.destroy();
        return reject(Object.assign(new Error('too big'), { code: 'too-big' }));
      }
      const chunks = [];
      let size = 0;
      res.on('data', (c) => {
        size += c.length;
        if (size > maxBytes) {
          res.destroy();
          reject(Object.assign(new Error('too big'), { code: 'too-big' }));
        } else chunks.push(c);
      });
      res.on('end', () => resolve({ status: res.statusCode, headers: res.headers, body: Buffer.concat(chunks) }));
      res.on('error', reject);
    });
    const timer = setTimeout(() => req.destroy(Object.assign(new Error('timed out'), { name: 'AbortError' })), left);
    req.on('timeout', () => req.destroy(Object.assign(new Error('timed out'), { name: 'AbortError' })));
    req.on('error', (e) => reject(e?.code === 'blocked' || e instanceof BlockedAddress ? new BlockedAddress(e.message) : e));
    req.on('close', () => clearTimeout(timer));
    req.end();
  });
}
