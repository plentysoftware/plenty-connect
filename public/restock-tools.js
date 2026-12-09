// node_modules/fflate/esm/browser.js
var e = Uint8Array, t = Uint16Array, n = Int32Array, r = new e([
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
]), i = new e([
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
]), a = new e([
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
]), o = function(e, r) {
	for (var i = new t(31), a = 0; a < 31; ++a) i[a] = r += 1 << e[a - 1];
	for (var o = new n(i[30]), a = 1; a < 30; ++a) for (var s = i[a]; s < i[a + 1]; ++s) o[s] = s - i[a] << 5 | a;
	return {
		b: i,
		r: o
	};
}, s = o(r, 2), c = s.b, l = s.r;
c[28] = 258, l[258] = 28;
for (var u = o(i, 0), d = u.b, f = u.r, p = new t(32768), m = 0; m < 32768; ++m) {
	var h = (m & 43690) >> 1 | (m & 21845) << 1;
	h = (h & 52428) >> 2 | (h & 13107) << 2, h = (h & 61680) >> 4 | (h & 3855) << 4, p[m] = ((h & 65280) >> 8 | (h & 255) << 8) >> 1;
}
for (var g = (function(e, n, r) {
	for (var i = e.length, a = 0, o = new t(n); a < i; ++a) e[a] && ++o[e[a] - 1];
	var s = new t(n);
	for (a = 1; a < n; ++a) s[a] = s[a - 1] + o[a - 1] << 1;
	var c;
	if (r) {
		c = new t(1 << n);
		var l = 15 - n;
		for (a = 0; a < i; ++a) if (e[a]) for (var u = a << 4 | e[a], d = n - e[a], f = s[e[a] - 1]++ << d, m = f | (1 << d) - 1; f <= m; ++f) c[p[f] >> l] = u;
	} else for (c = new t(i), a = 0; a < i; ++a) e[a] && (c[a] = p[s[e[a] - 1]++] >> 15 - e[a]);
	return c;
}), _ = new e(288), m = 0; m < 144; ++m) _[m] = 8;
for (var m = 144; m < 256; ++m) _[m] = 9;
for (var m = 256; m < 280; ++m) _[m] = 7;
for (var m = 280; m < 288; ++m) _[m] = 8;
for (var v = new e(32), m = 0; m < 32; ++m) v[m] = 5;
var y = /*#__PURE__*/ g(_, 9, 0), b = /*#__PURE__*/ g(_, 9, 1), x = /*#__PURE__*/ g(v, 5, 0), S = /*#__PURE__*/ g(v, 5, 1), C = function(e) {
	for (var t = e[0], n = 1; n < e.length; ++n) e[n] > t && (t = e[n]);
	return t;
}, w = function(e, t, n) {
	var r = t / 8 | 0;
	return (e[r] | e[r + 1] << 8) >> (t & 7) & n;
}, T = function(e, t) {
	var n = t / 8 | 0;
	return (e[n] | e[n + 1] << 8 | e[n + 2] << 16) >> (t & 7);
}, ee = function(e) {
	return (e + 7) / 8 | 0;
}, E = function(t, n, r) {
	return (n == null || n < 0) && (n = 0), (r == null || r > t.length) && (r = t.length), new e(t.subarray(n, r));
}, te = [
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
], D = function(e, t, n) {
	var r = Error(t || te[e]);
	if (r.code = e, Error.captureStackTrace && Error.captureStackTrace(r, D), !n) throw r;
	return r;
}, O = function(t, n, o, s) {
	var l = t.length, u = s ? s.length : 0;
	if (!l || n.f && !n.l) return o || new e(0);
	var f = !o, p = f || n.i != 2, m = n.i;
	f && (o = new e(l * 3));
	var h = function(t) {
		var n = o.length;
		if (t > n) {
			var r = new e(Math.max(n * 2, t));
			r.set(o), o = r;
		}
	}, _ = n.f || 0, v = n.p || 0, y = n.b || 0, x = n.l, te = n.d, O = n.m, k = n.n, ne = l * 8;
	do {
		if (!x) {
			_ = w(t, v, 1);
			var re = w(t, v + 1, 3);
			if (v += 3, !re) {
				var A = ee(v) + 4, ie = t[A - 4] | t[A - 3] << 8, ae = A + ie;
				if (ae > l) {
					m && D(0);
					break;
				}
				p && h(y + ie), o.set(t.subarray(A, ae), y), n.b = y += ie, n.p = v = ae * 8, n.f = _;
				continue;
			}
			if (re == 1) x = b, te = S, O = 9, k = 5;
			else if (re == 2) {
				var oe = w(t, v, 31) + 257, se = w(t, v + 10, 15) + 4, j = oe + w(t, v + 5, 31) + 1;
				v += 14;
				for (var M = new e(j), ce = new e(19), N = 0; N < se; ++N) ce[a[N]] = w(t, v + N * 3, 7);
				v += se * 3;
				for (var P = C(ce), le = (1 << P) - 1, F = g(ce, P, 1), N = 0; N < j;) {
					var I = F[w(t, v, le)];
					v += I & 15;
					var A = I >> 4;
					if (A < 16) M[N++] = A;
					else {
						var L = 0, R = 0;
						for (A == 16 ? (R = 3 + w(t, v, 3), v += 2, L = M[N - 1]) : A == 17 ? (R = 3 + w(t, v, 7), v += 3) : A == 18 && (R = 11 + w(t, v, 127), v += 7); R--;) M[N++] = L;
					}
				}
				var z = M.subarray(0, oe), ue = M.subarray(oe);
				O = C(z), k = C(ue), x = g(z, O, 1), te = g(ue, k, 1);
			} else D(1);
			if (v > ne) {
				m && D(0);
				break;
			}
		}
		p && h(y + 131072);
		for (var de = (1 << O) - 1, fe = (1 << k) - 1, B = v;; B = v) {
			var L = x[T(t, v) & de], pe = L >> 4;
			if (v += L & 15, v > ne) {
				m && D(0);
				break;
			}
			if (L || D(2), pe < 256) o[y++] = pe;
			else if (pe == 256) {
				B = v, x = null;
				break;
			} else {
				var V = pe - 254;
				if (pe > 264) {
					var N = pe - 257, H = r[N];
					V = w(t, v, (1 << H) - 1) + c[N], v += H;
				}
				var me = te[T(t, v) & fe], he = me >> 4;
				me || D(3), v += me & 15;
				var ue = d[he];
				if (he > 3) {
					var H = i[he];
					ue += T(t, v) & (1 << H) - 1, v += H;
				}
				if (v > ne) {
					m && D(0);
					break;
				}
				p && h(y + 131072);
				var U = y + V;
				if (y < ue) {
					var ge = u - ue, _e = Math.min(ue, U);
					for (ge + y < 0 && D(3); y < _e; ++y) o[y] = s[ge + y];
				}
				for (; y < U; ++y) o[y] = o[y - ue];
			}
		}
		n.l = x, n.p = B, n.b = y, n.f = _, x && (_ = 1, n.m = O, n.d = te, n.n = k);
	} while (!_);
	return y != o.length && f ? E(o, 0, y) : o.subarray(0, y);
}, k = function(e, t, n) {
	n <<= t & 7;
	var r = t / 8 | 0;
	e[r] |= n, e[r + 1] |= n >> 8;
}, ne = function(e, t, n) {
	n <<= t & 7;
	var r = t / 8 | 0;
	e[r] |= n, e[r + 1] |= n >> 8, e[r + 2] |= n >> 16;
}, re = function(n, r) {
	for (var i = [], a = 0; a < n.length; ++a) n[a] && i.push({
		s: a,
		f: n[a]
	});
	var o = i.length, s = i.slice();
	if (!o) return {
		t: M,
		l: 0
	};
	if (o == 1) {
		var c = new e(i[0].s + 1);
		return c[i[0].s] = 1, {
			t: c,
			l: 1
		};
	}
	i.sort(function(e, t) {
		return e.f - t.f;
	}), i.push({
		s: -1,
		f: 25001
	});
	var l = i[0], u = i[1], d = 0, f = 1, p = 2;
	for (i[0] = {
		s: -1,
		f: l.f + u.f,
		l,
		r: u
	}; f != o - 1;) l = i[i[d].f < i[p].f ? d++ : p++], u = i[d != f && i[d].f < i[p].f ? d++ : p++], i[f++] = {
		s: -1,
		f: l.f + u.f,
		l,
		r: u
	};
	for (var m = s[0].s, a = 1; a < o; ++a) s[a].s > m && (m = s[a].s);
	var h = new t(m + 1), g = A(i[f - 1], h, 0);
	if (g > r) {
		var a = 0, _ = 0, v = g - r, y = 1 << v;
		for (s.sort(function(e, t) {
			return h[t.s] - h[e.s] || e.f - t.f;
		}); a < o; ++a) {
			var b = s[a].s;
			if (h[b] > r) _ += y - (1 << g - h[b]), h[b] = r;
			else break;
		}
		for (_ >>= v; _ > 0;) {
			var x = s[a].s;
			h[x] < r ? _ -= 1 << r - h[x]++ - 1 : ++a;
		}
		for (; a >= 0 && _; --a) {
			var S = s[a].s;
			h[S] == r && (--h[S], ++_);
		}
		g = r;
	}
	return {
		t: new e(h),
		l: g
	};
}, A = function(e, t, n) {
	return e.s == -1 ? Math.max(A(e.l, t, n + 1), A(e.r, t, n + 1)) : t[e.s] = n;
}, ie = function(e) {
	for (var n = e.length; n && !e[--n];);
	for (var r = new t(++n), i = 0, a = e[0], o = 1, s = function(e) {
		r[i++] = e;
	}, c = 1; c <= n; ++c) if (e[c] == a && c != n) ++o;
	else {
		if (!a && o > 2) {
			for (; o > 138; o -= 138) s(32754);
			o > 2 && (s(o > 10 ? o - 11 << 5 | 28690 : o - 3 << 5 | 12305), o = 0);
		} else if (o > 3) {
			for (s(a), --o; o > 6; o -= 6) s(8304);
			o > 2 && (s(o - 3 << 5 | 8208), o = 0);
		}
		for (; o--;) s(a);
		o = 1, a = e[c];
	}
	return {
		c: r.subarray(0, i),
		n
	};
}, ae = function(e, t) {
	for (var n = 0, r = 0; r < t.length; ++r) n += e[r] * t[r];
	return n;
}, oe = function(e, t, n) {
	var r = n.length, i = ee(t + 2);
	e[i] = r & 255, e[i + 1] = r >> 8, e[i + 2] = e[i] ^ 255, e[i + 3] = e[i + 1] ^ 255;
	for (var a = 0; a < r; ++a) e[i + a + 4] = n[a];
	return (i + 4 + r) * 8;
}, se = function(e, n, o, s, c, l, u, d, f, p, m) {
	k(n, m++, o), ++c[256];
	for (var h = re(c, 15), b = h.t, S = h.l, C = re(l, 15), w = C.t, T = C.l, ee = ie(b), E = ee.c, te = ee.n, D = ie(w), O = D.c, A = D.n, se = new t(19), j = 0; j < E.length; ++j) ++se[E[j] & 31];
	for (var j = 0; j < O.length; ++j) ++se[O[j] & 31];
	for (var M = re(se, 7), ce = M.t, N = M.l, P = 19; P > 4 && !ce[a[P - 1]]; --P);
	var le = p + 5 << 3, F = ae(c, _) + ae(l, v) + u, I = ae(c, b) + ae(l, w) + u + 14 + 3 * P + ae(se, ce) + 2 * se[16] + 3 * se[17] + 7 * se[18];
	if (f >= 0 && le <= F && le <= I) return oe(n, m, e.subarray(f, f + p));
	var L, R, z, ue;
	if (k(n, m, 1 + (I < F)), m += 2, I < F) {
		L = g(b, S, 0), R = b, z = g(w, T, 0), ue = w;
		var de = g(ce, N, 0);
		k(n, m, te - 257), k(n, m + 5, A - 1), k(n, m + 10, P - 4), m += 14;
		for (var j = 0; j < P; ++j) k(n, m + 3 * j, ce[a[j]]);
		m += 3 * P;
		for (var fe = [E, O], B = 0; B < 2; ++B) for (var pe = fe[B], j = 0; j < pe.length; ++j) {
			var V = pe[j] & 31;
			k(n, m, de[V]), m += ce[V], V > 15 && (k(n, m, pe[j] >> 5 & 127), m += pe[j] >> 12);
		}
	} else L = y, R = _, z = x, ue = v;
	for (var j = 0; j < d; ++j) {
		var H = s[j];
		if (H > 255) {
			var V = H >> 18 & 31;
			ne(n, m, L[V + 257]), m += R[V + 257], V > 7 && (k(n, m, H >> 23 & 31), m += r[V]);
			var me = H & 31;
			ne(n, m, z[me]), m += ue[me], me > 3 && (ne(n, m, H >> 5 & 8191), m += i[me]);
		} else ne(n, m, L[H]), m += R[H];
	}
	return ne(n, m, L[256]), m + R[256];
}, j = /*#__PURE__*/ new n([
	65540,
	131080,
	131088,
	131104,
	262176,
	1048704,
	1048832,
	2114560,
	2117632
]), M = /*#__PURE__*/ new e(0), ce = function(a, o, s, c, u, d) {
	var p = d.z || a.length, m = new e(c + p + 5 * (1 + Math.ceil(p / 7e3)) + u), h = m.subarray(c, m.length - u), g = d.l, _ = (d.r || 0) & 7;
	if (o) {
		_ && (h[0] = d.r >> 3);
		for (var v = j[o - 1], y = v >> 13, b = v & 8191, x = (1 << s) - 1, S = d.p || new t(32768), C = d.h || new t(x + 1), w = Math.ceil(s / 3), T = 2 * w, te = function(e) {
			return (a[e] ^ a[e + 1] << w ^ a[e + 2] << T) & x;
		}, D = new n(25e3), O = new t(288), k = new t(32), ne = 0, re = 0, A = d.i || 0, ie = 0, ae = d.w || 0, M = 0; A + 2 < p; ++A) {
			var ce = te(A), N = A & 32767, P = C[ce];
			if (S[N] = P, C[ce] = N, ae <= A) {
				var le = p - A;
				if ((ne > 7e3 || ie > 24576) && (le > 423 || !g)) {
					_ = se(a, h, 0, D, O, k, re, ie, M, A - M, _), ie = ne = re = 0, M = A;
					for (var F = 0; F < 286; ++F) O[F] = 0;
					for (var F = 0; F < 30; ++F) k[F] = 0;
				}
				var I = 2, L = 0, R = b, z = N - P & 32767;
				if (le > 2 && ce == te(A - z)) for (var ue = Math.min(y, le) - 1, de = Math.min(32767, A), fe = Math.min(258, le); z <= de && --R && N != P;) {
					if (a[A + I] == a[A + I - z]) {
						for (var B = 0; B < fe && a[A + B] == a[A + B - z]; ++B);
						if (B > I) {
							if (I = B, L = z, B > ue) break;
							for (var pe = Math.min(z, B - 2), V = 0, F = 0; F < pe; ++F) {
								var H = A - z + F & 32767, me = H - S[H] & 32767;
								me > V && (V = me, P = H);
							}
						}
					}
					N = P, P = S[N], z += N - P & 32767;
				}
				if (L) {
					D[ie++] = 268435456 | l[I] << 18 | f[L];
					var he = l[I] & 31, U = f[L] & 31;
					re += r[he] + i[U], ++O[257 + he], ++k[U], ae = A + I, ++ne;
				} else D[ie++] = a[A], ++O[a[A]];
			}
		}
		for (A = Math.max(A, ae); A < p; ++A) D[ie++] = a[A], ++O[a[A]];
		_ = se(a, h, g, D, O, k, re, ie, M, A - M, _), g || (d.r = _ & 7 | h[_ / 8 | 0] << 3, _ -= 7, d.h = C, d.p = S, d.i = A, d.w = ae);
	} else {
		for (var A = d.w || 0; A < p + g; A += 65535) {
			var ge = A + 65535;
			ge >= p && (h[_ / 8 | 0] = g, ge = p), _ = oe(h, _ + 1, a.subarray(A, ge));
		}
		d.i = p;
	}
	return E(m, 0, c + ee(_) + u);
}, N = /*#__PURE__*/ (function() {
	for (var e = /* @__PURE__ */ new Int32Array(256), t = 0; t < 256; ++t) {
		for (var n = t, r = 9; --r;) n = (n & 1 && -306674912) ^ n >>> 1;
		e[t] = n;
	}
	return e;
})(), P = function() {
	var e = -1;
	return {
		p: function(t) {
			for (var n = e, r = 0; r < t.length; ++r) n = N[n & 255 ^ t[r]] ^ n >>> 8;
			e = n;
		},
		d: function() {
			return ~e;
		}
	};
}, le = function(t, n, r, i, a) {
	if (!a && (a = { l: 1 }, n.dictionary)) {
		var o = n.dictionary.subarray(-32768), s = new e(o.length + t.length);
		s.set(o), s.set(t, o.length), t = s, a.w = o.length;
	}
	return ce(t, n.level == null ? 6 : n.level, n.mem == null ? a.l ? Math.ceil(Math.max(8, Math.min(13, Math.log(t.length))) * 1.5) : 20 : 12 + n.mem, r, i, a);
}, F = function(e, t) {
	var n = {};
	for (var r in e) n[r] = e[r];
	for (var r in t) n[r] = t[r];
	return n;
}, I = function(e, t) {
	return e[t] | e[t + 1] << 8;
}, L = function(e, t) {
	return (e[t] | e[t + 1] << 8 | e[t + 2] << 16 | e[t + 3] << 24) >>> 0;
}, R = function(e, t) {
	return L(e, t) + L(e, t + 4) * 4294967296;
}, z = function(e, t, n) {
	for (; n; ++t) e[t] = n, n >>>= 8;
}, ue = function(e) {
	(e[0] != 31 || e[1] != 139 || e[2] != 8) && D(6, "invalid gzip data");
	var t = e[3], n = 10;
	t & 4 && (n += (e[10] | e[11] << 8) + 2);
	for (var r = (t >> 3 & 1) + (t >> 4 & 1); r > 0; r -= !e[n++]);
	return n + (t & 2);
}, de = function(e) {
	var t = e.length;
	return (e[t - 4] | e[t - 3] << 8 | e[t - 2] << 16 | e[t - 1] << 24) >>> 0;
};
function fe(e, t) {
	return le(e, t || {}, 0, 0);
}
function B(e, t) {
	return O(e, { i: 2 }, t && t.out, t && t.dictionary);
}
function pe(t, n) {
	var r = ue(t);
	return r + 8 > t.length && D(6, "invalid gzip data"), O(t.subarray(r, -8), { i: 2 }, n && n.out || new e(de(t)), n && n.dictionary);
}
var V = function(t, n, r, i) {
	for (var a in t) {
		var o = t[a], s = n + a, c = i;
		Array.isArray(o) && (c = F(i, o[1]), o = o[0]), ArrayBuffer.isView(o) ? r[s] = [o, c] : (r[s += "/"] = [new e(0), c], V(o, s, r, i));
	}
}, H = typeof TextEncoder < "u" && /*#__PURE__*/ new TextEncoder(), me = typeof TextDecoder < "u" && /*#__PURE__*/ new TextDecoder();
try {
	me.decode(M, { stream: !0 });
} catch {}
var he = function(e) {
	for (var t = "", n = 0;;) {
		var r = e[n++], i = (r > 127) + (r > 223) + (r > 239);
		if (n + i > e.length) return {
			s: t,
			r: E(e, n - 1)
		};
		i ? i == 3 ? (r = ((r & 15) << 18 | (e[n++] & 63) << 12 | (e[n++] & 63) << 6 | e[n++] & 63) - 65536, t += String.fromCharCode(55296 | r >> 10, 56320 | r & 1023)) : i & 1 ? t += String.fromCharCode((r & 31) << 6 | e[n++] & 63) : t += String.fromCharCode((r & 15) << 12 | (e[n++] & 63) << 6 | e[n++] & 63) : t += String.fromCharCode(r);
	}
};
function U(t, n) {
	if (n) {
		for (var r = new e(t.length), i = 0; i < t.length; ++i) r[i] = t.charCodeAt(i);
		return r;
	}
	if (H) return H.encode(t);
	for (var a = t.length, o = new e(t.length + (t.length >> 1)), s = 0, c = function(e) {
		o[s++] = e;
	}, i = 0; i < a; ++i) {
		if (s + 5 > o.length) {
			var l = new e(s + 8 + (a - i << 1));
			l.set(o), o = l;
		}
		var u = t.charCodeAt(i);
		u < 128 || n ? c(u) : u < 2048 ? (c(192 | u >> 6), c(128 | u & 63)) : u > 55295 && u < 57344 ? (u = 65536 + (u & 0xffc00) | t.charCodeAt(++i) & 1023, c(240 | u >> 18), c(128 | u >> 12 & 63), c(128 | u >> 6 & 63), c(128 | u & 63)) : (c(224 | u >> 12), c(128 | u >> 6 & 63), c(128 | u & 63));
	}
	return E(o, 0, s);
}
function ge(e, t) {
	if (t) {
		for (var n = "", r = 0; r < e.length; r += 16384) n += String.fromCharCode.apply(null, e.subarray(r, r + 16384));
		return n;
	}
	if (me) return me.decode(e);
	var i = he(e), a = i.s, n = i.r;
	return n.length && D(8), a;
}
var _e = function(e, t) {
	return t + 30 + I(e, t + 26) + I(e, t + 28);
}, ve = function(e, t, n) {
	var r = I(e, t + 28), i = I(e, t + 30), a = ge(e.subarray(t + 46, t + 46 + r), !(I(e, t + 8) & 2048)), o = t + 46 + r, s = ye(e, o, i, n, L(e, t + 20), L(e, t + 24), L(e, t + 42)), c = s[0], l = s[1], u = s[2];
	return [
		I(e, t + 10),
		c,
		l,
		a,
		o + i + I(e, t + 32),
		u
	];
}, ye = function(e, t, n, r, i, a, o) {
	var s = i == 0xffffffff, c = a == 0xffffffff, l = o == 0xffffffff, u = t + n, d = s + c + l;
	if (r && d) {
		for (; t + 4 < u; t += 4 + I(e, t + 2)) if (I(e, t) == 1) return [
			s ? R(e, t + 4 + 8 * c) : i,
			c ? R(e, t + 4) : a,
			l ? R(e, t + 4 + 8 * (c + s)) : o,
			1
		];
		r < 2 && D(13);
	}
	return [
		i,
		a,
		o,
		0
	];
}, be = function(e) {
	var t = 0;
	if (e) for (var n in e) {
		var r = e[n].length;
		r > 65535 && D(9), t += r + 4;
	}
	return t;
}, xe = function(e, t, n, r, i, a, o, s) {
	var c = r.length, l = n.extra, u = s && s.length, d = be(l);
	z(e, t, o == null ? 67324752 : 33639248), t += 4, o != null && (e[t++] = 20, e[t++] = n.os), e[t] = 20, t += 2, e[t++] = n.flag << 1 | (a < 0 && 8), e[t++] = i && 8, e[t++] = n.compression & 255, e[t++] = n.compression >> 8;
	var f = new Date(n.mtime == null ? Date.now() : n.mtime), p = f.getFullYear() - 1980;
	if ((p < 0 || p > 119) && D(10), z(e, t, p << 25 | f.getMonth() + 1 << 21 | f.getDate() << 16 | f.getHours() << 11 | f.getMinutes() << 5 | f.getSeconds() >> 1), t += 4, a != -1 && (z(e, t, n.crc), z(e, t + 4, a < 0 ? -a - 2 : a), z(e, t + 8, n.size)), z(e, t + 12, c), z(e, t + 14, d), t += 16, o != null && (z(e, t, u), z(e, t + 6, n.attrs), z(e, t + 10, o), t += 14), e.set(r, t), t += c, d) for (var m in l) {
		var h = l[m], g = h.length;
		z(e, t, +m), z(e, t + 2, g), e.set(h, t + 4), t += 4 + g;
	}
	return u && (e.set(s, t), t += u), t;
}, Se = function(e, t, n, r, i) {
	z(e, t, 0x6054b50), z(e, t + 8, n), z(e, t + 10, n), z(e, t + 12, r), z(e, t + 16, i);
};
function Ce(t, n) {
	n ||= {};
	var r = {}, i = [];
	V(t, "", r, n);
	var a = 0, o = 0;
	for (var s in r) {
		var c = r[s], l = c[0], u = c[1], d = u.level == 0 ? 0 : 8, f = U(s), p = f.length, m = u.comment, h = m && U(m), g = h && h.length, _ = be(u.extra);
		p > 65535 && D(11);
		var v = d ? fe(l, u) : l, y = v.length, b = P();
		b.p(l), i.push(F(u, {
			size: l.length,
			crc: b.d(),
			c: v,
			f,
			m: h,
			u: p != s.length || h && m.length != g,
			o: a,
			compression: d
		})), a += 30 + p + _ + y, o += 76 + 2 * (p + _) + (g || 0) + y;
	}
	for (var x = new e(o + 22), S = a, C = o - a, w = 0; w < i.length; ++w) {
		var f = i[w];
		xe(x, f.o, f, f.f, f.u, f.c.length);
		var T = 30 + f.f.length + be(f.extra);
		x.set(f.c, f.o + T), xe(x, a, f, f.f, f.u, f.c.length, f.o, f.m), a += 16 + T + (f.m ? f.m.length : 0);
	}
	return Se(x, a, i.length, C, S), x;
}
function we(t, n) {
	for (var r = {}, i = t.length - 22; L(t, i) != 0x6054b50; --i) (!i || t.length - i > 65558) && D(13);
	var a = I(t, i + 8);
	if (!a) return {};
	var o = L(t, i + 16), s = L(t, i - 20) == 0x7064b50;
	if (s) {
		var c = L(t, i - 12);
		s = L(t, c) == 0x6064b50, s && (a = L(t, c + 32), o = L(t, c + 48));
	}
	for (var l = n && n.filter, u = 0; u < a; ++u) {
		var d = ve(t, o, s), f = d[0], p = d[1], m = d[2], h = d[3], g = d[4], _ = _e(t, d[5]);
		o = g, (!l || l({
			name: h,
			size: p,
			originalSize: m,
			compression: f
		})) && (f ? f == 8 ? r[h] = B(t.subarray(_, _ + p), { out: new e(m) }) : D(14, "unknown compression type " + f) : r[h] = E(t, _, _ + p));
	}
	return r;
}
// src/server-mode/ui/exportFiles.ts
function Te(e, t = 200) {
	let n = /* @__PURE__ */ new Set();
	for (let r of e) for (let e of Object.keys(r)) {
		if (n.size >= t) break;
		n.add(e);
	}
	return [...n];
}
function Ee(e) {
	if (e == null) return null;
	if (typeof e == "number") return Number.isFinite(e) ? e : null;
	if (typeof e == "boolean" || typeof e == "string") return e;
	if (typeof e == "bigint") return e.toString();
	try {
		return JSON.stringify(e);
	} catch {
		return String(e);
	}
}
var De = /^(\d{4})-(\d{2})-(\d{2})$/, Oe = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(:\d{2}(\.\d{1,9})?)?(Z|[+-]\d{2}:?\d{2})?$/;
function ke(e) {
	if (!(typeof e != "string" || e.length > 40)) {
		if (De.test(e)) return "date";
		if (Oe.test(e) && Number.isFinite(Date.parse(e))) return "time";
	}
}
var Ae = Date.UTC(1899, 11, 30);
function je(e) {
	let t = De.exec(e);
	if (t) return (Date.UTC(Number(t[1]), Number(t[2]) - 1, Number(t[3])) - Ae) / 864e5;
	let n = Date.parse(e);
	if (!Number.isFinite(n)) return;
	let r = new Date(n), i = Date.UTC(r.getFullYear(), r.getMonth(), r.getDate(), r.getHours(), r.getMinutes(), r.getSeconds());
	return Math.round((i - Ae) / 864e5 * 86400) / 86400;
}
new Uint8Array([
	239,
	187,
	191
]);
function Me(e) {
	return e.replace(/[^\x09\x0A\x0D\x20-퟿-�\u{10000}-\u{10FFFF}]/gu, "").replace(/[&<>"]/g, (e) => e === "&" ? "&amp;" : e === "<" ? "&lt;" : e === ">" ? "&gt;" : "&quot;");
}
function Ne(e) {
	let t = e + 1, n = "";
	for (; t > 0;) {
		let e = (t - 1) % 26;
		n = String.fromCharCode(65 + e) + n, t = Math.floor((t - 1) / 26);
	}
	return n;
}
function Pe(e, t) {
	let n = (e.replace(/[:\\/?*[\]]/g, " ").replace(/^'+|'+$/g, "").trim() || "Sheet").slice(0, 31), r = n;
	for (let e = 2; t.has(r.toLowerCase()); e++) r = `${n.slice(0, 31 - String(e).length - 1)} ${e}`;
	return t.add(r.toLowerCase()), r;
}
var Fe = 0xfffff, Ie = 32767, Le = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\n<numFmts count=\"2\"><numFmt numFmtId=\"164\" formatCode=\"d mmm yyyy\"/><numFmt numFmtId=\"165\" formatCode=\"d mmm yyyy h:mm\"/></numFmts>\n<fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts>\n<fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>\n<borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>\n<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>\n<cellXfs count=\"4\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/><xf numFmtId=\"164\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/><xf numFmtId=\"165\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/></cellXfs>\n<cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles>\n</styleSheet>";
function Re(e, t, n = !1) {
	let r = Ee(t);
	if (r == null || r === "") return "";
	if (typeof r == "number") return `<c r="${e}"><v>${r}</v></c>`;
	if (typeof r == "boolean") return `<c r="${e}" t="b"><v>${+!!r}</v></c>`;
	if (!n) {
		let t = ke(r), n = t ? je(r) : void 0;
		if (t && n !== void 0 && n > 0) return `<c r="${e}" s="${t === "date" ? 2 : 3}"><v>${n}</v></c>`;
	}
	let i = Me(r.length > Ie ? r.slice(0, Ie) : r);
	return `<c r="${e}" t="inlineStr"${n ? " s=\"1\"" : ""}><is><t xml:space="preserve">${i}</t></is></c>`;
}
function ze(e) {
	let t = e.columns ?? Te(e.rows), n = e.rows.length > Fe ? e.rows.slice(0, Fe) : e.rows, r = [];
	r.push(`<row r="1">${t.map((e, t) => Re(`${Ne(t)}1`, e, !0)).join("")}</row>`), n.forEach((e, n) => {
		let i = n + 2;
		r.push(`<row r="${i}">${t.map((t, n) => Re(`${Ne(n)}${i}`, e[t])).join("")}</row>`);
	});
	let i = t.map((e, t) => {
		let r = e.length;
		for (let t of n.slice(0, 200)) {
			let n = Ee(t[e]), i = n == null ? 0 : ke(n) ? 16 : String(n).length;
			i > r && (r = i);
		}
		return `<col min="${t + 1}" max="${t + 1}" width="${Math.min(60, Math.max(8, r + 2))}" customWidth="1"/>`;
	});
	return "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">" + (t.length ? `<dimension ref="A1:${Ne(Math.max(0, t.length - 1))}${n.length + 1}"/>` : "") + "<sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>" + (i.length ? `<cols>${i.join("")}</cols>` : "") + `<sheetData>${r.join("")}</sheetData></worksheet>`;
}
function Be(e) {
	let t = e.length ? e : [{
		name: "Empty",
		rows: []
	}], n = /* @__PURE__ */ new Set(), r = t.map((e) => Pe(e.name, n)), i = {}, a = (e, t) => i[e] = U(t);
	return a("[Content_Types].xml", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/><Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/>" + r.map((e, t) => `<Override PartName="/xl/worksheets/sheet${t + 1}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>`).join("") + "</Types>"), a("_rels/.rels", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/><Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties\" Target=\"docProps/app.xml\"/></Relationships>"), a("docProps/core.xml", `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>Restock data</dc:title><dc:creator>Restock</dc:creator><dcterms:created xsi:type="dcterms:W3CDTF">${(/* @__PURE__ */ new Date()).toISOString().replace(/\.\d+Z$/, "Z")}</dcterms:created></cp:coreProperties>`), a("docProps/app.xml", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\"><Application>Restock</Application></Properties>"), a("xl/workbook.xml", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>" + r.map((e, t) => `<sheet name="${Me(e)}" sheetId="${t + 1}" r:id="rId${t + 1}"/>`).join("") + "</sheets></workbook>"), a("xl/_rels/workbook.xml.rels", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">" + r.map((e, t) => `<Relationship Id="rId${t + 1}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet${t + 1}.xml"/>`).join("") + `<Relationship Id="rId${r.length + 1}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>`), a("xl/styles.xml", Le), t.forEach((e, t) => a(`xl/worksheets/sheet${t + 1}.xml`, ze(e))), Ce(i, {
		level: 6,
		mtime: /* @__PURE__ */ new Date()
	});
}
var Ve = [
	["spending", "Spending by month"],
	["ticked", "Ticked off"],
	["items", "Items"],
	["products", "Products"],
	["prices", "Prices"],
	["list", "Shopping list"],
	["categories", "Categories"],
	["receipts", "Receipts"],
	["shops", "Shops"],
	["aliases", "Words for items"],
	["inventory", "Inventory"],
	["settings", "Settings"]
];
function He(e) {
	let t = [], n = new Set(Ve.map(([e]) => e)), r = [...Ve.map(([e]) => e).filter((t) => t in e.tables), ...Object.keys(e.tables).filter((e) => !n.has(e))];
	for (let n of r) {
		let r = e.tables[n], i = Ve.find(([e]) => e === n)?.[1] ?? n;
		Array.isArray(r) ? t.push({
			name: i,
			rows: r.filter((e) => !!e && typeof e == "object" && !Array.isArray(e))
		}) : r && typeof r == "object" && t.push({
			name: i,
			columns: ["setting", "value"],
			rows: Object.entries(r).map(([e, t]) => ({
				setting: e,
				value: t
			}))
		});
	}
	return t;
}
var Ue = "\0";
function We(e) {
	let t = e.tables, n = (e) => Array.isArray(t[e]) ? t[e] : null, r = n("products"), i = new Set((r ?? []).filter((e) => e?.chain === Ue).map((e) => String(e.id))), a = e.withheld?.costco, o = 0, s = { ...t };
	r && (s.products = r.filter((e) => e?.chain !== Ue));
	let c = n("prices");
	c && (s.prices = c.filter((e) => !i.has(String(e?.product_id))), o = c.length - s.prices.length);
	let l = (e) => e?.chain === Ue || e?.product?.chain === Ue, u = n("list");
	u && (s.list = u.map((e) => {
		if (!l(e)) return e;
		let t = e.product && typeof e.product == "object" ? Object.fromEntries(Object.entries(e.product).filter(([e]) => !/price|unit/i.test(e))) : e.product;
		return {
			...e,
			price: null,
			product: t
		};
	}));
	let d = n("ticked");
	d && (s.ticked = d.map((e) => e?.chain === Ue ? {
		...e,
		price: null,
		total: null,
		usual: null,
		special: 0
	} : e));
	let f = {
		products: Math.max(a?.products ?? 0, i.size),
		prices: Math.max(a?.prices ?? 0, o)
	};
	return {
		...e,
		tables: s,
		...f.products || f.prices ? { withheld: {
			...e.withheld,
			costco: f
		} } : {}
	};
}
function Ge(e = "data", t = /* @__PURE__ */ new Date()) {
	let n = (e) => String(e).padStart(2, "0");
	return `restock-${e}-${t.getFullYear()}-${n(t.getMonth() + 1)}-${n(t.getDate())}`;
}
var Ke = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", W = {
	fileMb: 100,
	unzippedMb: 300,
	products: 25e3,
	prices: 5e5,
	pricesPerProduct: 5e3,
	chunkProducts: 500,
	chunkPrices: 2500,
	chunkBytes: 204800,
	serverProducts: 5e4
}, qe = "\0", G = class extends Error {}, Je = /^(number|card_?number|card_?no|pin|pin_?code|cvv|cvc|password|passphrase|pass|secret|token|access_?token|api_?key|key|private_?key|priv|recovery|recovery_?key|login_?key|session|text|receipt_?text|photo|pages|image_?data)$/i, Ye = /^(cards?|loyalty(_?cards?)?|gift_?cards?|keys?|vault|sessions?|secrets?|passwords?|accounts?|recovery)$/i, Xe = /^data:/i, Ze = /* @__PURE__ */ new Set(["products", "prices"]), Qe = {
	items: "pantry items",
	list: "the shopping list",
	receipts: "receipts",
	categories: "categories",
	shops: "shops",
	settings: "settings",
	aliases: "words for items",
	inventory: "inventory",
	spending: "spending",
	ticked: "what was ticked off"
};
function $e(e, t = {}) {
	for (let e of Object.keys(t)) if (Ye.test(e)) throw new G(et(e));
	for (let [t, n] of Object.entries(e)) {
		if (Ye.test(t)) throw new G(et(t));
		if (Array.isArray(n)) {
			for (let e of n) if (e && typeof e == "object" && !Array.isArray(e)) for (let [n, r] of Object.entries(e)) {
				if (Je.test(n) && (t !== "receipts" || n !== "photos" || typeof r != "number")) {
					if (r == null || r === "" || t === "list" && n === "text" || t === "ticked" && n === "text") continue;
					throw new G(et(n));
				}
				if (typeof r == "string" && Xe.test(r)) throw new G("This file has a picture or photo inside it. Restock imports products and prices only: take the photos out and try again.");
				n === "prices" && Array.isArray(r) && $e({ [`${t}.prices`]: r });
			}
		}
	}
}
var et = (e) => `This file has "${e.slice(0, 40)}" in it. Restock never imports card numbers, PINs, passwords, keys, or receipt words and photos: take them out of the file and try again.`, tt = (e) => {
	if (typeof e == "number") return Number.isFinite(e) ? e : void 0;
	if (typeof e == "string" && e.trim() !== "" && /^-?\d+(\.\d+)?$/.test(e.trim().replace(/^\$/, ""))) return Number(e.trim().replace(/^\$/, ""));
}, nt = (e) => {
	if (typeof e == "number" && Number.isFinite(e)) return String(e);
	if (typeof e != "string") return;
	let t = /^'[=+\-@\t\r]/.test(e) ? e.slice(1) : e;
	return t.trim() === "" ? void 0 : t;
}, rt = (e) => {
	if (e === !0 || e === 1 || e === "1" || typeof e == "string" && /^(true|yes)$/i.test(e.trim())) return !0;
	if (e === !1 || e === 0 || e === "0" || e == null || e === "" || typeof e == "string" && /^(false|no)$/i.test(e.trim())) return !1;
}, it = (e, t, n = 1) => e[t] = (e[t] ?? 0) + n;
function at(e, t) {
	let n = nt(e.date), r = tt(e.price);
	if (!n) {
		it(t, "date");
		return;
	}
	if (r === void 0) {
		it(t, "price");
		return;
	}
	let i = {
		date: n.trim(),
		price: r
	}, a = tt(e.was_price);
	a !== void 0 && (i.was_price = a);
	let o = rt(e.is_special), s = rt(e.member_only);
	if (o === void 0 || s === void 0) {
		it(t, "flag");
		return;
	}
	o && (i.is_special = !0), s && (i.member_only = !0);
	let c = nt(e.promo);
	return c && (i.promo = c), i;
}
function ot(e, t) {
	$e(e);
	let n = {}, r = {
		products: 0,
		prices: 0
	}, i = Array.isArray(e.products) ? e.products : [], a = Array.isArray(e.prices) ? e.prices : [];
	if (!Array.isArray(e.products)) throw new G("This file has no products in it (a table called products). See How to make a file for one.");
	if (i.length > W.products * 2) throw new G(ct(i.length, "products"));
	if (a.length > W.prices) throw new G(ct(a.length, "prices"));
	let o = /* @__PURE__ */ new Map(), s = /* @__PURE__ */ new Map(), c = [], l = /* @__PURE__ */ new Set();
	for (let e of i) {
		if (!e || typeof e != "object" || Array.isArray(e)) {
			it(n, "row");
			continue;
		}
		let t = e, i = (nt(t.chain) ?? "").trim().toLowerCase(), a = nt(t.id ?? t.ref)?.trim(), u = Array.isArray(t.prices) ? t.prices : [];
		if (i === qe) {
			r.products++, r.prices += u.length, a && l.add(a);
			continue;
		}
		let d = {
			chain: i,
			name: nt(t.name) ?? "",
			prices: []
		};
		a && (d.ref = a.slice(0, 80));
		let f = nt(t.store_product_id ?? t.shop_product_id);
		f && (d.store_product_id = f.trim());
		let p = nt(t.barcode);
		p && (d.barcode = p.trim());
		for (let e of [
			"brand",
			"size",
			"image_url"
		]) {
			let n = nt(t[e]);
			n && (d[e] = n);
		}
		let m = tt(t.qty), h = nt(t.qty_unit);
		m !== void 0 && h && (d.qty = m, d.qty_unit = h);
		let g = d.store_product_id ? `${i}|s|${d.store_product_id}` : d.barcode ? `${i}|b|${d.barcode}` : void 0, _ = g ? s.get(g) : void 0, v = _ ?? d;
		_ || (c.push(d), g && s.set(g, d)), a && !o.has(a) && o.set(a, v);
		for (let e of u) {
			if (!e || typeof e != "object" || Array.isArray(e)) {
				it(n, "row");
				continue;
			}
			let t = at(e, n);
			t && v.prices.push(t);
		}
	}
	if (c.length > W.products) throw new G(ct(c.length, "products"));
	for (let e of a) {
		if (!e || typeof e != "object" || Array.isArray(e)) {
			it(n, "row");
			continue;
		}
		let t = e, i = nt(t.product_id)?.trim();
		if (i && l.has(i)) {
			r.prices++;
			continue;
		}
		let a = i ? o.get(i) : void 0;
		if (!a) {
			it(n, "no-product");
			continue;
		}
		let s = at(t, n);
		s && a.prices.push(s);
	}
	let u = 0, d = [];
	for (let e of c) e.prices.length > W.pricesPerProduct ? (it(n, "too-many-prices"), it(n, "product-ignored-prices", e.prices.length)) : (e.prices.sort((e, t) => e.date < t.date ? -1 : +(e.date > t.date)), u += e.prices.length, d.push(e));
	if (u > W.prices) throw new G(ct(u, "prices"));
	let f = Object.entries(e).filter(([e, t]) => !Ze.has(e) && (Array.isArray(t) && t.length > 0 || !!t && typeof t == "object" && !Array.isArray(t) && Object.keys(t).length > 0)).map(([e]) => Qe[e] ?? e);
	return {
		kind: t,
		products: d,
		priceCount: u,
		problems: n,
		costco: r,
		notTaken: f
	};
}
var st = (e) => e.toLocaleString("en-AU"), ct = (e, t) => `This file has ${st(e)} ${t}. One import takes up to ${st(t === "products" ? W.products : W.prices)}: split it into smaller files and import them one after another.`;
function lt(e) {
	let t = [], n = [], r = "", i = !1, a = +(e.charCodeAt(0) === 65279);
	for (; a < e.length; a++) {
		let o = e[a];
		i ? o === "\"" ? e[a + 1] === "\"" ? (r += "\"", a++) : i = !1 : r += o : o === "\"" && r === "" ? i = !0 : o === "," ? (n.push(r), r = "") : o === "\n" || o === "\r" ? (o === "\r" && e[a + 1] === "\n" && a++, n.push(r), t.push(n), n = [], r = "") : r += o;
	}
	return (r !== "" || n.length) && (n.push(r), t.push(n)), t.filter((e) => e.length !== 1 || e[0] !== "");
}
function ut(e) {
	let [t, ...n] = lt(e);
	if (!t) return [];
	let r = t.map((e) => e.trim());
	return n.map((e) => Object.fromEntries(r.map((t, n) => [t, e[n] ?? ""])));
}
var dt = [
	80,
	75,
	3,
	4
], ft = (e) => dt.every((t, n) => e[n] === t), pt = (e) => e.split("/").pop().toLowerCase();
function mt(e, t = "") {
	if (e.length > W.fileMb * 1024 * 1024) throw new G(`That file is ${Math.round(e.length / 1024 / 1024)} MB. Import takes files up to ${W.fileMb} MB: split it into smaller files.`);
	if (!e.length) throw new G("That file is empty.");
	if (ft(e)) {
		let t = 0, n = [], r = (() => {
			try {
				return we(e, { filter: (e) => {
					n.push(e.name);
					let r = /\.csv$/i.test(e.name) && !e.name.includes("..");
					if (r && (t += e.originalSize), t > W.unzippedMb * 1024 * 1024) throw new G(`Unzipped, that file is over ${W.unzippedMb} MB. Split it into smaller files.`);
					return r && ["products.csv", "prices.csv"].includes(pt(e.name));
				} });
			} catch (e) {
				throw e instanceof G ? e : new G("That zip file couldn't be opened.");
			}
		})();
		n = n.map(pt);
		for (let e of n) if (Ye.test(e.replace(/\.csv$/, ""))) throw new G(et(e));
		if (n.includes("[content_types].xml") || n.some((e) => e === "workbook.xml")) throw new G("Spreadsheets (.xlsx) can't be imported. Use the Full export file (.json) or the CSV files (.zip) instead.");
		let i = {};
		for (let [e, t] of Object.entries(r)) i[pt(e).replace(/\.csv$/, "")] = ut(ge(t));
		if (!i.products) throw new G("That zip has no Products.csv in it. Use the CSV files (.zip) the Shop data page downloads, or a full export file (.json).");
		i.prices ||= [];
		let a = ot(i, "csv");
		return a.notTaken = n.filter((e) => e.endsWith(".csv") && !["products.csv", "prices.csv"].includes(e)).map((e) => e.replace(/\.csv$/, "").replace(/[-_]+/g, " ")), a;
	}
	if (/\.xlsx$/i.test(t)) throw new G("Spreadsheets (.xlsx) can't be imported. Use the Full export file (.json) or the CSV files (.zip) instead.");
	let n;
	try {
		n = JSON.parse(ge(e).replace(/^\ufeff/, ""));
	} catch {
		throw new G("That isn't a Restock export file. Pick the Full export file (.json) or the CSV files (.zip).");
	}
	if (!n || typeof n != "object" || Array.isArray(n)) throw new G("That isn't a Restock export file.");
	let r = n;
	if (r.format !== "restock-export") throw new G("That file doesn't say \"format\": \"restock-export\". See How to make a file.");
	if (typeof r.v != "number" || !Number.isInteger(r.v) || r.v < 1) throw new G("That file doesn't say which version of the format it is (\"v\": 1).");
	if (r.v > 1) throw new G("That file was made by a newer Restock. Update this server, then import it.");
	if (!r.tables || typeof r.tables != "object" || Array.isArray(r.tables)) throw new G("That file has no tables in it.");
	return $e(r.tables, r), ot(r.tables, "json");
}
var ht = new TextEncoder(), gt = (e) => ht.encode(JSON.stringify(e)).length;
function _t(e, t) {
	if (e.length <= t) return [e];
	let n = [], r = 0;
	for (; r < e.length;) {
		let i = Math.min(e.length, r + t);
		if (i < e.length) {
			let t = e[i].date.slice(0, 10), n = i;
			for (; n > r + 1 && e[n - 1].date.slice(0, 10) === t;) n--;
			n > r + 1 && (i = n);
		}
		n.push(e.slice(r, i)), r = i;
	}
	return n;
}
function vt(e, t = W) {
	let n = [], r = [], i = 0, a = 40, o = () => {
		r.length && n.push(r), r = [], i = 0, a = 40;
	};
	for (let n of e) {
		let { prices: e, ...s } = n, c = gt(s) + 16, l = e.length ? Math.ceil(gt(e.slice(0, 50)) / Math.min(50, e.length)) + 2 : 0;
		_t(e, Math.max(1, Math.min(t.chunkPrices, Math.floor((t.chunkBytes - 40 - c) / Math.max(1, l))))).forEach((e, n) => {
			let u = {
				...s,
				prices: e,
				...n > 0 ? { more: !0 } : {}
			}, d = c + e.length * l;
			r.length && (r.length >= t.chunkProducts || i + e.length > t.chunkPrices || a + d > t.chunkBytes) && o(), r.push(u), i += e.length, a += d;
		});
	}
	return o(), n;
}
var yt = (e) => ({
	products: 0,
	matched: 0,
	prices: 0,
	skipped: 0,
	costco: {
		products: e?.costco.products ?? 0,
		prices: e?.costco.prices ?? 0
	},
	problems: { ...e?.problems }
});
function bt(e, t) {
	let n = {
		...e,
		costco: { ...e.costco },
		problems: { ...e.problems }
	};
	n.products += Number(t.products?.add) || 0, n.matched += Number(t.products?.matched) || 0, n.prices += Number(t.prices?.add) || 0, n.skipped += Number(t.prices?.skipped) || 0, n.costco.products += Number(t.costco?.products) || 0, n.costco.prices += Number(t.costco?.prices) || 0;
	for (let [e, r] of Object.entries(t.problems ?? {})) it(n.problems, e, Number(r) || 0);
	return n;
}
var xt = (e, t) => bt(e, {
	products: {
		add: t.products?.added,
		matched: t.products?.matched
	},
	prices: {
		add: t.prices?.added,
		skipped: t.prices?.skipped
	},
	costco: t.costco,
	problems: t.problems
}), St = /* @__PURE__ */ new Set(["barcode-left-out", "picture-left-out"]), Ct = (e) => Object.entries(e.problems).reduce((e, [t, n]) => St.has(t) ? e : e + n, 0), K = (e, t, n = `${t}s`) => `${st(e)} ${e === 1 ? t : n}`;
function wt(e) {
	let t = [`Will add ${K(e.products, "product")} and ${K(e.prices, "price")}`];
	e.skipped && t.push(`skip ${st(e.skipped)} already there`);
	let n = Ct(e);
	return n && t.push(`ignore ${st(n)} it couldn't read`), t.join(", ") + ".";
}
function Tt(e) {
	let t = [`Added ${K(e.products, "product")} and ${K(e.prices, "price")}`];
	e.skipped && t.push(`skipped ${st(e.skipped)} already there`);
	let n = Ct(e);
	return n && t.push(`ignored ${st(n)} it couldn't read`), t.join(", ") + ".";
}
var Et = {
	shop: (e) => `${K(e, "product")} at a shop Restock doesn't know (or "other").`,
	name: (e) => `${K(e, "product")} without a name, or with one over 200 characters.`,
	date: (e) => `${K(e, "price")} with a date it couldn't read, from before 2000, or in the future.`,
	price: (e) => `${K(e, "price")} that aren't a number from $0.01 to $10,000.`,
	flag: (e) => `${K(e, "price")} where on special or member only isn't true or false.`,
	"shop-number": (e) => `${K(e, "product")} whose shop product number isn't text or a number.`,
	"too-many-prices": (e) => `${K(e, "product")} with over ${st(W.pricesPerProduct)} prices.`,
	full: (e) => `${K(e, "new product")} past the ${st(W.serverProducts)} the server holds.`,
	"product-ignored-prices": (e) => `${K(e, "price")} of those products.`,
	"no-product": (e) => `${K(e, "price")} for a product that isn't in the file.`,
	row: (e) => `${K(e, "row")} that aren't a product or a price.`,
	"barcode-left-out": (e) => `${K(e, "barcode")} left out (not 8, 12, 13 or 14 digits). Their products go in without one.`,
	"picture-left-out": (e) => `${K(e, "picture")} left out (only pictures from where your shops' products already show them).`
};
function Dt(e) {
	return Object.entries(e.problems).filter(([, e]) => e > 0).sort(([e], [t]) => Number(St.has(e)) - Number(St.has(t))).map(([e, t]) => Et[e] ? Et[e](t) : `${K(t, "row")} left out (${e}).`);
}
var Ot = () => ({
	phase: "idle",
	chunks: 0,
	at: 0,
	check: yt(),
	done: yt(),
	pass: "",
	busy: !1,
	cancel: !1
});
function kt(e, t) {
	switch (t.t) {
		case "reading": return {
			...Ot(),
			phase: "reading",
			file: t.file,
			busy: !0
		};
		case "read": return {
			...e,
			phase: "checking",
			read: t.read,
			chunks: t.chunks,
			at: 0,
			check: yt(t.read),
			done: yt(t.read),
			busy: !0,
			cancel: !1,
			error: void 0
		};
		case "checked": return e.phase === "checking" ? {
			...e,
			at: t.at,
			check: bt(e.check, t.answer)
		} : e;
		case "review": return e.phase === "checking" ? {
			...e,
			phase: e.cancel ? "idle" : "review",
			busy: !1
		} : e;
		case "continue": return e.phase === "review" && e.check.products + e.check.prices > 0 ? {
			...e,
			phase: "pass",
			error: void 0
		} : e;
		case "back": return e.phase === "pass" && !e.busy ? {
			...e,
			phase: "review",
			error: void 0
		} : e;
		case "pass": return e.busy ? e : {
			...e,
			pass: t.v.slice(0, 1024),
			error: void 0
		};
		case "start": return e.phase === "pass" && !e.busy && e.pass.length > 0 ? {
			...e,
			phase: "importing",
			busy: !0,
			at: 0,
			cancel: !1,
			error: void 0
		} : e;
		case "sent": return e.phase === "importing" ? {
			...e,
			at: t.at,
			done: xt(e.done, t.answer)
		} : e;
		case "cancel": return e.phase === "checking" || e.phase === "importing" ? {
			...e,
			cancel: !0
		} : e;
		case "finished": return {
			...e,
			phase: t.how === "finished" ? "done" : "stopped",
			busy: !1,
			pass: "",
			message: t.message
		};
		case "fail": return e.phase === "pass" ? {
			...e,
			busy: !1,
			phase: "pass",
			error: t.error
		} : {
			...e,
			busy: !1,
			phase: e.phase === "importing" ? "stopped" : "idle",
			error: t.error,
			pass: ""
		};
		case "refused": return e.phase === "importing" && e.at === 0 ? {
			...e,
			phase: "pass",
			busy: !1,
			error: t.error
		} : e;
		case "close": return e.busy ? e : Ot();
		default: return e;
	}
}
function At(e) {
	return `Stopped. ${K(e.products, "product")} and ${K(e.prices, "price")} went in before it stopped; the rest didn't. Importing the same file again skips what's already there.`;
}
// node_modules/@noble/ciphers/esm/utils.js
function jt(e) {
	return e instanceof Uint8Array || ArrayBuffer.isView(e) && e.constructor.name === "Uint8Array";
}
function Mt(e) {
	if (typeof e != "boolean") throw Error(`boolean expected, not ${e}`);
}
function q(e, ...t) {
	if (!jt(e)) throw Error("Uint8Array expected");
	if (t.length > 0 && !t.includes(e.length)) throw Error("Uint8Array expected of length " + t + ", got length=" + e.length);
}
function Nt(e, t = !0) {
	if (e.destroyed) throw Error("Hash instance has been destroyed");
	if (t && e.finished) throw Error("Hash#digest() has already been called");
}
function Pt(e, t) {
	q(e);
	let n = t.outputLen;
	if (e.length < n) throw Error("digestInto() expects output buffer of length at least " + n);
}
function Ft(e) {
	return new Uint8Array(e.buffer, e.byteOffset, e.byteLength);
}
function It(e) {
	return new Uint32Array(e.buffer, e.byteOffset, Math.floor(e.byteLength / 4));
}
function Lt(...e) {
	for (let t = 0; t < e.length; t++) e[t].fill(0);
}
function Rt(e) {
	return new DataView(e.buffer, e.byteOffset, e.byteLength);
}
var zt = new Uint8Array(new Uint32Array([287454020]).buffer)[0] === 68;
function Bt(e) {
	if (typeof e != "string") throw Error("string expected");
	return new Uint8Array(new TextEncoder().encode(e));
}
function Vt(e) {
	if (typeof e == "string") e = Bt(e);
	else if (jt(e)) e = Jt(e);
	else throw Error("Uint8Array expected, got " + typeof e);
	return e;
}
function Ht(e, t) {
	if (e.length !== t.length) return !1;
	let n = 0;
	for (let r = 0; r < e.length; r++) n |= e[r] ^ t[r];
	return n === 0;
}
var Ut = (e, t) => {
	function n(n, ...r) {
		if (q(n), !zt) throw Error("Non little-endian hardware is not yet supported");
		if (e.nonceLength !== void 0) {
			let t = r[0];
			if (!t) throw Error("nonce / iv required");
			e.varSizeNonce ? q(t) : q(t, e.nonceLength);
		}
		let i = e.tagLength;
		i && r[1] !== void 0 && q(r[1]);
		let a = t(n, ...r), o = (e, t) => {
			if (t !== void 0) {
				if (e !== 2) throw Error("cipher output not supported");
				q(t);
			}
		}, s = !1;
		return {
			encrypt(e, t) {
				if (s) throw Error("cannot encrypt() twice with same key + nonce");
				return s = !0, q(e), o(a.encrypt.length, t), a.encrypt(e, t);
			},
			decrypt(e, t) {
				if (q(e), i && e.length < i) throw Error("invalid ciphertext length: smaller than tagLength=" + i);
				return o(a.decrypt.length, t), a.decrypt(e, t);
			}
		};
	}
	return Object.assign(n, e), n;
};
function Wt(e, t, n = !0) {
	if (t === void 0) return new Uint8Array(e);
	if (t.length !== e) throw Error("invalid output length, expected " + e + ", got: " + t.length);
	if (n && !qt(t)) throw Error("invalid output, must be aligned");
	return t;
}
function Gt(e, t, n, r) {
	if (typeof e.setBigUint64 == "function") return e.setBigUint64(t, n, r);
	let i = BigInt(32), a = BigInt(0xffffffff), o = Number(n >> i & a), s = Number(n & a), c = r ? 4 : 0, l = r ? 0 : 4;
	e.setUint32(t + c, o, r), e.setUint32(t + l, s, r);
}
function Kt(e, t, n) {
	Mt(n);
	let r = /* @__PURE__ */ new Uint8Array(16), i = Rt(r);
	return Gt(i, 0, BigInt(t), n), Gt(i, 8, BigInt(e), n), r;
}
function qt(e) {
	return e.byteOffset % 4 == 0;
}
function Jt(e) {
	return Uint8Array.from(e);
}
// node_modules/@noble/ciphers/esm/_polyval.js
var Yt = 16, Xt = /* @__PURE__ */ new Uint8Array(16), Zt = It(Xt), Qt = 225, $t = (e, t, n, r) => {
	let i = r & 1;
	return {
		s3: n << 31 | r >>> 1,
		s2: t << 31 | n >>> 1,
		s1: e << 31 | t >>> 1,
		s0: e >>> 1 ^ Qt << 24 & -(i & 1)
	};
}, en = (e) => (e >>> 0 & 255) << 24 | (e >>> 8 & 255) << 16 | (e >>> 16 & 255) << 8 | e >>> 24 & 255;
function tn(e) {
	e.reverse();
	let t = e[15] & 1, n = 0;
	for (let t = 0; t < e.length; t++) {
		let r = e[t];
		e[t] = r >>> 1 | n, n = (r & 1) << 7;
	}
	return e[0] ^= -t & 225, e;
}
var nn = (e) => e > 65536 ? 8 : e > 1024 ? 4 : 2, rn = class {
	constructor(e, t) {
		this.blockLen = Yt, this.outputLen = Yt, this.s0 = 0, this.s1 = 0, this.s2 = 0, this.s3 = 0, this.finished = !1, e = Vt(e), q(e, 16);
		let n = Rt(e), r = n.getUint32(0, !1), i = n.getUint32(4, !1), a = n.getUint32(8, !1), o = n.getUint32(12, !1), s = [];
		for (let e = 0; e < 128; e++) s.push({
			s0: en(r),
			s1: en(i),
			s2: en(a),
			s3: en(o)
		}), {s0: r, s1: i, s2: a, s3: o} = $t(r, i, a, o);
		let c = nn(t || 1024);
		if (![
			1,
			2,
			4,
			8
		].includes(c)) throw Error("ghash: invalid window size, expected 2, 4 or 8");
		this.W = c;
		let l = 128 / c, u = this.windowSize = 2 ** c, d = [];
		for (let e = 0; e < l; e++) for (let t = 0; t < u; t++) {
			let n = 0, r = 0, i = 0, a = 0;
			for (let o = 0; o < c; o++) {
				if (!(t >>> c - o - 1 & 1)) continue;
				let { s0: l, s1: u, s2: d, s3: f } = s[c * e + o];
				n ^= l, r ^= u, i ^= d, a ^= f;
			}
			d.push({
				s0: n,
				s1: r,
				s2: i,
				s3: a
			});
		}
		this.t = d;
	}
	_updateBlock(e, t, n, r) {
		e ^= this.s0, t ^= this.s1, n ^= this.s2, r ^= this.s3;
		let { W: i, t: a, windowSize: o } = this, s = 0, c = 0, l = 0, u = 0, d = (1 << i) - 1, f = 0;
		for (let p of [
			e,
			t,
			n,
			r
		]) for (let e = 0; e < 4; e++) {
			let t = p >>> 8 * e & 255;
			for (let e = 8 / i - 1; e >= 0; e--) {
				let n = t >>> i * e & d, { s0: r, s1: p, s2: m, s3: h } = a[f * o + n];
				s ^= r, c ^= p, l ^= m, u ^= h, f += 1;
			}
		}
		this.s0 = s, this.s1 = c, this.s2 = l, this.s3 = u;
	}
	update(e) {
		Nt(this), e = Vt(e), q(e);
		let t = It(e), n = Math.floor(e.length / Yt), r = e.length % Yt;
		for (let e = 0; e < n; e++) this._updateBlock(t[e * 4 + 0], t[e * 4 + 1], t[e * 4 + 2], t[e * 4 + 3]);
		return r && (Xt.set(e.subarray(n * Yt)), this._updateBlock(Zt[0], Zt[1], Zt[2], Zt[3]), Lt(Zt)), this;
	}
	destroy() {
		let { t: e } = this;
		for (let t of e) t.s0 = 0, t.s1 = 0, t.s2 = 0, t.s3 = 0;
	}
	digestInto(e) {
		Nt(this), Pt(e, this), this.finished = !0;
		let { s0: t, s1: n, s2: r, s3: i } = this, a = It(e);
		return a[0] = t, a[1] = n, a[2] = r, a[3] = i, e;
	}
	digest() {
		let e = new Uint8Array(Yt);
		return this.digestInto(e), this.destroy(), e;
	}
}, an = class extends rn {
	constructor(e, t) {
		e = Vt(e), q(e);
		let n = tn(Jt(e));
		super(n, t), Lt(n);
	}
	update(e) {
		e = Vt(e), Nt(this);
		let t = It(e), n = e.length % Yt, r = Math.floor(e.length / Yt);
		for (let e = 0; e < r; e++) this._updateBlock(en(t[e * 4 + 3]), en(t[e * 4 + 2]), en(t[e * 4 + 1]), en(t[e * 4 + 0]));
		return n && (Xt.set(e.subarray(r * Yt)), this._updateBlock(en(Zt[3]), en(Zt[2]), en(Zt[1]), en(Zt[0])), Lt(Zt)), this;
	}
	digestInto(e) {
		Nt(this), Pt(e, this), this.finished = !0;
		let { s0: t, s1: n, s2: r, s3: i } = this, a = It(e);
		return a[0] = t, a[1] = n, a[2] = r, a[3] = i, e.reverse();
	}
};
function on(e) {
	let t = (t, n) => e(n, t.length).update(Vt(t)).digest(), n = e(/* @__PURE__ */ new Uint8Array(16), 0);
	return t.outputLen = n.outputLen, t.blockLen = n.blockLen, t.create = (t, n) => e(t, n), t;
}
var sn = on((e, t) => new rn(e, t));
on((e, t) => new an(e, t));
// node_modules/@noble/ciphers/esm/aes.js
var cn = 16, ln = 4, un = /* @__PURE__ */ new Uint8Array(cn), dn = 283;
function fn(e) {
	return e << 1 ^ dn & -(e >> 7);
}
function pn(e, t) {
	let n = 0;
	for (; t > 0; t >>= 1) n ^= e & -(t & 1), e = fn(e);
	return n;
}
var mn = /* @__PURE__ */ (() => {
	let e = /* @__PURE__ */ new Uint8Array(256);
	for (let t = 0, n = 1; t < 256; t++, n ^= fn(n)) e[t] = n;
	let t = /* @__PURE__ */ new Uint8Array(256);
	t[0] = 99;
	for (let n = 0; n < 255; n++) {
		let r = e[255 - n];
		r |= r << 8, t[e[n]] = (r ^ r >> 4 ^ r >> 5 ^ r >> 6 ^ r >> 7 ^ 99) & 255;
	}
	return Lt(e), t;
})(), hn = (e) => e << 24 | e >>> 8, gn = (e) => e << 8 | e >>> 24;
function _n(e, t) {
	if (e.length !== 256) throw Error("Wrong sbox length");
	let n = (/* @__PURE__ */ new Uint32Array(256)).map((n, r) => t(e[r])), r = n.map(gn), i = r.map(gn), a = i.map(gn), o = /* @__PURE__ */ new Uint32Array(65536), s = /* @__PURE__ */ new Uint32Array(65536), c = /* @__PURE__ */ new Uint16Array(65536);
	for (let t = 0; t < 256; t++) for (let l = 0; l < 256; l++) {
		let u = t * 256 + l;
		o[u] = n[t] ^ r[l], s[u] = i[t] ^ a[l], c[u] = e[t] << 8 | e[l];
	}
	return {
		sbox: e,
		sbox2: c,
		T0: n,
		T1: r,
		T2: i,
		T3: a,
		T01: o,
		T23: s
	};
}
var vn = /* @__PURE__ */ _n(mn, (e) => pn(e, 3) << 24 | e << 16 | e << 8 | pn(e, 2)), yn = /* @__PURE__ */ (() => {
	let e = /* @__PURE__ */ new Uint8Array(16);
	for (let t = 0, n = 1; t < 16; t++, n = fn(n)) e[t] = n;
	return e;
})();
function bn(e) {
	q(e);
	let t = e.length;
	if (![
		16,
		24,
		32
	].includes(t)) throw Error("aes: invalid key size, should be 16, 24 or 32, got " + t);
	let { sbox2: n } = vn, r = [];
	qt(e) || r.push(e = Jt(e));
	let i = It(e), a = i.length, o = (e) => Sn(n, e, e, e, e), s = new Uint32Array(t + 28);
	s.set(i);
	for (let e = a; e < s.length; e++) {
		let t = s[e - 1];
		e % a === 0 ? t = o(hn(t)) ^ yn[e / a - 1] : a > 6 && e % a === 4 && (t = o(t)), s[e] = s[e - a] ^ t;
	}
	return Lt(...r), s;
}
function xn(e, t, n, r, i, a) {
	return e[n << 8 & 65280 | r >>> 8 & 255] ^ t[i >>> 8 & 65280 | a >>> 24 & 255];
}
function Sn(e, t, n, r, i) {
	return e[t & 255 | n & 65280] | e[r >>> 16 & 255 | i >>> 16 & 65280] << 16;
}
function Cn(e, t, n, r, i) {
	let { sbox2: a, T01: o, T23: s } = vn, c = 0;
	t ^= e[c++], n ^= e[c++], r ^= e[c++], i ^= e[c++];
	let l = e.length / 4 - 2;
	for (let a = 0; a < l; a++) {
		let a = e[c++] ^ xn(o, s, t, n, r, i), l = e[c++] ^ xn(o, s, n, r, i, t), u = e[c++] ^ xn(o, s, r, i, t, n), d = e[c++] ^ xn(o, s, i, t, n, r);
		t = a, n = l, r = u, i = d;
	}
	return {
		s0: e[c++] ^ Sn(a, t, n, r, i),
		s1: e[c++] ^ Sn(a, n, r, i, t),
		s2: e[c++] ^ Sn(a, r, i, t, n),
		s3: e[c++] ^ Sn(a, i, t, n, r)
	};
}
function wn(e, t, n, r, i) {
	q(n, cn), q(r), i = Wt(r.length, i);
	let a = n, o = It(a), s = Rt(a), c = It(r), l = It(i), u = t ? 0 : 12, d = r.length, f = s.getUint32(u, t), { s0: p, s1: m, s2: h, s3: g } = Cn(e, o[0], o[1], o[2], o[3]);
	for (let n = 0; n + 4 <= c.length; n += 4) l[n + 0] = c[n + 0] ^ p, l[n + 1] = c[n + 1] ^ m, l[n + 2] = c[n + 2] ^ h, l[n + 3] = c[n + 3] ^ g, f = f + 1 >>> 0, s.setUint32(u, f, t), {s0: p, s1: m, s2: h, s3: g} = Cn(e, o[0], o[1], o[2], o[3]);
	let _ = cn * Math.floor(c.length / ln);
	if (_ < d) {
		let e = new Uint32Array([
			p,
			m,
			h,
			g
		]), t = Ft(e);
		for (let e = _, n = 0; e < d; e++, n++) i[e] = r[e] ^ t[n];
		Lt(e);
	}
	return i;
}
function Tn(e, t, n, r, i) {
	let a = i ? i.length : 0, o = e.create(n, r.length + a);
	i && o.update(i);
	let s = Kt(8 * r.length, 8 * a, t);
	o.update(r), o.update(s);
	let c = o.digest();
	return Lt(s), c;
}
var En = /* @__PURE__ */ Ut({
	blockSize: 16,
	nonceLength: 12,
	tagLength: 16,
	varSizeNonce: !0
}, function(e, t, n) {
	if (t.length < 8) throw Error("aes/gcm: invalid nonce length");
	function r(e, t, r) {
		let i = Tn(sn, !1, e, r, n);
		for (let e = 0; e < t.length; e++) i[e] ^= t[e];
		return i;
	}
	function i() {
		let n = bn(e), r = un.slice(), i = un.slice();
		if (wn(n, !1, i, i, r), t.length === 12) i.set(t);
		else {
			let e = un.slice();
			Gt(Rt(e), 8, BigInt(t.length * 8), !1);
			let n = sn.create(r).update(t).update(e);
			n.digestInto(i), n.destroy();
		}
		return {
			xk: n,
			authKey: r,
			counter: i,
			tagMask: wn(n, !1, i, un)
		};
	}
	return {
		encrypt(e) {
			let { xk: t, authKey: n, counter: a, tagMask: o } = i(), s = new Uint8Array(e.length + 16), c = [
				t,
				n,
				a,
				o
			];
			qt(e) || c.push(e = Jt(e)), wn(t, !1, a, e, s.subarray(0, e.length));
			let l = r(n, o, s.subarray(0, s.length - 16));
			return c.push(l), s.set(l, e.length), Lt(...c), s;
		},
		decrypt(e) {
			let { xk: t, authKey: n, counter: a, tagMask: o } = i(), s = [
				t,
				n,
				o,
				a
			];
			qt(e) || s.push(e = Jt(e));
			let c = e.subarray(0, -16), l = e.subarray(-16), u = r(n, o, c);
			if (s.push(u), !Ht(u, l)) throw Error("aes/gcm: invalid ghash tag");
			let d = wn(t, !1, a, c);
			return Lt(...s), d;
		}
	};
}), Dn = typeof globalThis == "object" && "crypto" in globalThis ? globalThis.crypto : void 0;
// node_modules/@noble/hashes/esm/utils.js
function On(e) {
	return e instanceof Uint8Array || ArrayBuffer.isView(e) && e.constructor.name === "Uint8Array";
}
function kn(e) {
	if (!Number.isSafeInteger(e) || e < 0) throw Error("positive integer expected, got " + e);
}
function An(e, ...t) {
	if (!On(e)) throw Error("Uint8Array expected");
	if (t.length > 0 && !t.includes(e.length)) throw Error("Uint8Array expected of length " + t + ", got length=" + e.length);
}
function jn(e) {
	if (typeof e != "function" || typeof e.create != "function") throw Error("Hash should be wrapped by utils.createHasher");
	kn(e.outputLen), kn(e.blockLen);
}
function Mn(e, t = !0) {
	if (e.destroyed) throw Error("Hash instance has been destroyed");
	if (t && e.finished) throw Error("Hash#digest() has already been called");
}
function Nn(e, t) {
	An(e);
	let n = t.outputLen;
	if (e.length < n) throw Error("digestInto() expects output buffer of length at least " + n);
}
function Pn(...e) {
	for (let t = 0; t < e.length; t++) e[t].fill(0);
}
function Fn(e) {
	return new DataView(e.buffer, e.byteOffset, e.byteLength);
}
function In(e, t) {
	return e << 32 - t | e >>> t;
}
var Ln = typeof Uint8Array.from([]).toHex == "function" && typeof Uint8Array.fromHex == "function", Rn = /* @__PURE__ */ Array.from({ length: 256 }, (e, t) => t.toString(16).padStart(2, "0"));
function zn(e) {
	if (An(e), Ln) return e.toHex();
	let t = "";
	for (let n = 0; n < e.length; n++) t += Rn[e[n]];
	return t;
}
var Bn = {
	_0: 48,
	_9: 57,
	A: 65,
	F: 70,
	a: 97,
	f: 102
};
function Vn(e) {
	if (e >= Bn._0 && e <= Bn._9) return e - Bn._0;
	if (e >= Bn.A && e <= Bn.F) return e - (Bn.A - 10);
	if (e >= Bn.a && e <= Bn.f) return e - (Bn.a - 10);
}
function Hn(e) {
	if (typeof e != "string") throw Error("hex string expected, got " + typeof e);
	if (Ln) return Uint8Array.fromHex(e);
	let t = e.length, n = t / 2;
	if (t % 2) throw Error("hex string expected, got unpadded hex of length " + t);
	let r = new Uint8Array(n);
	for (let t = 0, i = 0; t < n; t++, i += 2) {
		let n = Vn(e.charCodeAt(i)), a = Vn(e.charCodeAt(i + 1));
		if (n === void 0 || a === void 0) {
			let t = e[i] + e[i + 1];
			throw Error("hex string expected, got non-hex character \"" + t + "\" at index " + i);
		}
		r[t] = n * 16 + a;
	}
	return r;
}
var Un = async () => {};
async function Wn(e, t, n) {
	let r = Date.now();
	for (let i = 0; i < e; i++) {
		n(i);
		let e = Date.now() - r;
		e >= 0 && e < t || (await /* @__PURE__ */ Un(), r += e);
	}
}
function Gn(e) {
	if (typeof e != "string") throw Error("string expected");
	return new Uint8Array(new TextEncoder().encode(e));
}
function Kn(e) {
	return typeof e == "string" && (e = Gn(e)), An(e), e;
}
function qn(e) {
	return typeof e == "string" && (e = Gn(e)), An(e), e;
}
function Jn(...e) {
	let t = 0;
	for (let n = 0; n < e.length; n++) {
		let r = e[n];
		An(r), t += r.length;
	}
	let n = new Uint8Array(t);
	for (let t = 0, r = 0; t < e.length; t++) {
		let i = e[t];
		n.set(i, r), r += i.length;
	}
	return n;
}
function Yn(e, t) {
	if (t !== void 0 && {}.toString.call(t) !== "[object Object]") throw Error("options should be object or undefined");
	return Object.assign(e, t);
}
var Xn = class {};
function Zn(e) {
	let t = (t) => e().update(Kn(t)).digest(), n = e();
	return t.outputLen = n.outputLen, t.blockLen = n.blockLen, t.create = () => e(), t;
}
function Qn(e = 32) {
	if (Dn && typeof Dn.getRandomValues == "function") return Dn.getRandomValues(new Uint8Array(e));
	if (Dn && typeof Dn.randomBytes == "function") return Uint8Array.from(Dn.randomBytes(e));
	throw Error("crypto.getRandomValues must be defined");
}
// node_modules/@noble/hashes/esm/_md.js
function $n(e, t, n, r) {
	if (typeof e.setBigUint64 == "function") return e.setBigUint64(t, n, r);
	let i = BigInt(32), a = BigInt(0xffffffff), o = Number(n >> i & a), s = Number(n & a), c = r ? 4 : 0, l = r ? 0 : 4;
	e.setUint32(t + c, o, r), e.setUint32(t + l, s, r);
}
function er(e, t, n) {
	return e & t ^ ~e & n;
}
function tr(e, t, n) {
	return e & t ^ e & n ^ t & n;
}
var nr = class extends Xn {
	constructor(e, t, n, r) {
		super(), this.finished = !1, this.length = 0, this.pos = 0, this.destroyed = !1, this.blockLen = e, this.outputLen = t, this.padOffset = n, this.isLE = r, this.buffer = new Uint8Array(e), this.view = Fn(this.buffer);
	}
	update(e) {
		Mn(this), e = Kn(e), An(e);
		let { view: t, buffer: n, blockLen: r } = this, i = e.length;
		for (let a = 0; a < i;) {
			let o = Math.min(r - this.pos, i - a);
			if (o === r) {
				let t = Fn(e);
				for (; r <= i - a; a += r) this.process(t, a);
			} else n.set(e.subarray(a, a + o), this.pos), this.pos += o, a += o, this.pos === r && (this.process(t, 0), this.pos = 0);
		}
		return this.length += e.length, this.roundClean(), this;
	}
	digestInto(e) {
		Mn(this), Nn(e, this), this.finished = !0;
		let { buffer: t, view: n, blockLen: r, isLE: i } = this, { pos: a } = this;
		t[a++] = 128, Pn(this.buffer.subarray(a)), this.padOffset > r - a && (this.process(n, 0), a = 0);
		for (let e = a; e < r; e++) t[e] = 0;
		$n(n, r - 8, BigInt(this.length * 8), i), this.process(n, 0);
		let o = Fn(e), s = this.outputLen;
		if (s % 4) throw Error("_sha2: outputLen should be aligned to 32bit");
		let c = s / 4, l = this.get();
		if (c > l.length) throw Error("_sha2: outputLen bigger than state");
		for (let e = 0; e < c; e++) o.setUint32(4 * e, l[e], i);
	}
	digest() {
		let { buffer: e, outputLen: t } = this;
		this.digestInto(e);
		let n = e.slice(0, t);
		return this.destroy(), n;
	}
	_cloneInto(e) {
		e ||= new this.constructor(), e.set(...this.get());
		let { blockLen: t, buffer: n, length: r, finished: i, destroyed: a, pos: o } = this;
		return e.destroyed = a, e.finished = i, e.length = r, e.pos = o, r % t && e.buffer.set(n), e;
	}
	clone() {
		return this._cloneInto();
	}
}, rr = /* @__PURE__ */ Uint32Array.from([
	0x6a09e667,
	0xbb67ae85,
	0x3c6ef372,
	0xa54ff53a,
	0x510e527f,
	0x9b05688c,
	528734635,
	0x5be0cd19
]), J = /* @__PURE__ */ Uint32Array.from([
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
]), Y = /* @__PURE__ */ Uint32Array.from([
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
]), ir = /* @__PURE__ */ BigInt(2 ** 32 - 1), ar = /* @__PURE__ */ BigInt(32);
function or(e, t = !1) {
	return t ? {
		h: Number(e & ir),
		l: Number(e >> ar & ir)
	} : {
		h: Number(e >> ar & ir) | 0,
		l: Number(e & ir) | 0
	};
}
function sr(e, t = !1) {
	let n = e.length, r = new Uint32Array(n), i = new Uint32Array(n);
	for (let a = 0; a < n; a++) {
		let { h: n, l: o } = or(e[a], t);
		[r[a], i[a]] = [n, o];
	}
	return [r, i];
}
var cr = (e, t, n) => e >>> n, lr = (e, t, n) => e << 32 - n | t >>> n, ur = (e, t, n) => e >>> n | t << 32 - n, dr = (e, t, n) => e << 32 - n | t >>> n, fr = (e, t, n) => e << 64 - n | t >>> n - 32, pr = (e, t, n) => e >>> n - 32 | t << 64 - n;
function mr(e, t, n, r) {
	let i = (t >>> 0) + (r >>> 0);
	return {
		h: e + n + (i / 2 ** 32 | 0) | 0,
		l: i | 0
	};
}
var hr = (e, t, n) => (e >>> 0) + (t >>> 0) + (n >>> 0), gr = (e, t, n, r) => t + n + r + (e / 2 ** 32 | 0) | 0, _r = (e, t, n, r) => (e >>> 0) + (t >>> 0) + (n >>> 0) + (r >>> 0), vr = (e, t, n, r, i) => t + n + r + i + (e / 2 ** 32 | 0) | 0, yr = (e, t, n, r, i) => (e >>> 0) + (t >>> 0) + (n >>> 0) + (r >>> 0) + (i >>> 0), br = (e, t, n, r, i, a) => t + n + r + i + a + (e / 2 ** 32 | 0) | 0, xr = /* @__PURE__ */ Uint32Array.from([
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
]), Sr = /* @__PURE__ */ new Uint32Array(64), Cr = class extends nr {
	constructor(e = 32) {
		super(64, e, 8, !1), this.A = rr[0] | 0, this.B = rr[1] | 0, this.C = rr[2] | 0, this.D = rr[3] | 0, this.E = rr[4] | 0, this.F = rr[5] | 0, this.G = rr[6] | 0, this.H = rr[7] | 0;
	}
	get() {
		let { A: e, B: t, C: n, D: r, E: i, F: a, G: o, H: s } = this;
		return [
			e,
			t,
			n,
			r,
			i,
			a,
			o,
			s
		];
	}
	set(e, t, n, r, i, a, o, s) {
		this.A = e | 0, this.B = t | 0, this.C = n | 0, this.D = r | 0, this.E = i | 0, this.F = a | 0, this.G = o | 0, this.H = s | 0;
	}
	process(e, t) {
		for (let n = 0; n < 16; n++, t += 4) Sr[n] = e.getUint32(t, !1);
		for (let e = 16; e < 64; e++) {
			let t = Sr[e - 15], n = Sr[e - 2], r = In(t, 7) ^ In(t, 18) ^ t >>> 3, i = In(n, 17) ^ In(n, 19) ^ n >>> 10;
			Sr[e] = i + Sr[e - 7] + r + Sr[e - 16] | 0;
		}
		let { A: n, B: r, C: i, D: a, E: o, F: s, G: c, H: l } = this;
		for (let e = 0; e < 64; e++) {
			let t = In(o, 6) ^ In(o, 11) ^ In(o, 25), u = l + t + er(o, s, c) + xr[e] + Sr[e] | 0, d = (In(n, 2) ^ In(n, 13) ^ In(n, 22)) + tr(n, r, i) | 0;
			l = c, c = s, s = o, o = a + u | 0, a = i, i = r, r = n, n = u + d | 0;
		}
		n = n + this.A | 0, r = r + this.B | 0, i = i + this.C | 0, a = a + this.D | 0, o = o + this.E | 0, s = s + this.F | 0, c = c + this.G | 0, l = l + this.H | 0, this.set(n, r, i, a, o, s, c, l);
	}
	roundClean() {
		Pn(Sr);
	}
	destroy() {
		this.set(0, 0, 0, 0, 0, 0, 0, 0), Pn(this.buffer);
	}
}, wr = /* @__PURE__ */ sr((/* @__PURE__ */ "0x428a2f98d728ae22.0x7137449123ef65cd.0xb5c0fbcfec4d3b2f.0xe9b5dba58189dbbc.0x3956c25bf348b538.0x59f111f1b605d019.0x923f82a4af194f9b.0xab1c5ed5da6d8118.0xd807aa98a3030242.0x12835b0145706fbe.0x243185be4ee4b28c.0x550c7dc3d5ffb4e2.0x72be5d74f27b896f.0x80deb1fe3b1696b1.0x9bdc06a725c71235.0xc19bf174cf692694.0xe49b69c19ef14ad2.0xefbe4786384f25e3.0x0fc19dc68b8cd5b5.0x240ca1cc77ac9c65.0x2de92c6f592b0275.0x4a7484aa6ea6e483.0x5cb0a9dcbd41fbd4.0x76f988da831153b5.0x983e5152ee66dfab.0xa831c66d2db43210.0xb00327c898fb213f.0xbf597fc7beef0ee4.0xc6e00bf33da88fc2.0xd5a79147930aa725.0x06ca6351e003826f.0x142929670a0e6e70.0x27b70a8546d22ffc.0x2e1b21385c26c926.0x4d2c6dfc5ac42aed.0x53380d139d95b3df.0x650a73548baf63de.0x766a0abb3c77b2a8.0x81c2c92e47edaee6.0x92722c851482353b.0xa2bfe8a14cf10364.0xa81a664bbc423001.0xc24b8b70d0f89791.0xc76c51a30654be30.0xd192e819d6ef5218.0xd69906245565a910.0xf40e35855771202a.0x106aa07032bbd1b8.0x19a4c116b8d2d0c8.0x1e376c085141ab53.0x2748774cdf8eeb99.0x34b0bcb5e19b48a8.0x391c0cb3c5c95a63.0x4ed8aa4ae3418acb.0x5b9cca4f7763e373.0x682e6ff3d6b2b8a3.0x748f82ee5defb2fc.0x78a5636f43172f60.0x84c87814a1f0ab72.0x8cc702081a6439ec.0x90befffa23631e28.0xa4506cebde82bde9.0xbef9a3f7b2c67915.0xc67178f2e372532b.0xca273eceea26619c.0xd186b8c721c0c207.0xeada7dd6cde0eb1e.0xf57d4f7fee6ed178.0x06f067aa72176fba.0x0a637dc5a2c898a6.0x113f9804bef90dae.0x1b710b35131c471b.0x28db77f523047d84.0x32caab7b40c72493.0x3c9ebe0a15c9bebc.0x431d67c49c100d4c.0x4cc5d4becb3e42b6.0x597f299cfc657e2a.0x5fcb6fab3ad6faec.0x6c44198c4a475817".split(".")).map((e) => BigInt(e))), Tr = wr[0], Er = wr[1], Dr = /* @__PURE__ */ new Uint32Array(80), Or = /* @__PURE__ */ new Uint32Array(80), kr = class extends nr {
	constructor(e = 64) {
		super(128, e, 16, !1), this.Ah = Y[0] | 0, this.Al = Y[1] | 0, this.Bh = Y[2] | 0, this.Bl = Y[3] | 0, this.Ch = Y[4] | 0, this.Cl = Y[5] | 0, this.Dh = Y[6] | 0, this.Dl = Y[7] | 0, this.Eh = Y[8] | 0, this.El = Y[9] | 0, this.Fh = Y[10] | 0, this.Fl = Y[11] | 0, this.Gh = Y[12] | 0, this.Gl = Y[13] | 0, this.Hh = Y[14] | 0, this.Hl = Y[15] | 0;
	}
	get() {
		let { Ah: e, Al: t, Bh: n, Bl: r, Ch: i, Cl: a, Dh: o, Dl: s, Eh: c, El: l, Fh: u, Fl: d, Gh: f, Gl: p, Hh: m, Hl: h } = this;
		return [
			e,
			t,
			n,
			r,
			i,
			a,
			o,
			s,
			c,
			l,
			u,
			d,
			f,
			p,
			m,
			h
		];
	}
	set(e, t, n, r, i, a, o, s, c, l, u, d, f, p, m, h) {
		this.Ah = e | 0, this.Al = t | 0, this.Bh = n | 0, this.Bl = r | 0, this.Ch = i | 0, this.Cl = a | 0, this.Dh = o | 0, this.Dl = s | 0, this.Eh = c | 0, this.El = l | 0, this.Fh = u | 0, this.Fl = d | 0, this.Gh = f | 0, this.Gl = p | 0, this.Hh = m | 0, this.Hl = h | 0;
	}
	process(e, t) {
		for (let n = 0; n < 16; n++, t += 4) Dr[n] = e.getUint32(t), Or[n] = e.getUint32(t += 4);
		for (let e = 16; e < 80; e++) {
			let t = Dr[e - 15] | 0, n = Or[e - 15] | 0, r = ur(t, n, 1) ^ ur(t, n, 8) ^ cr(t, n, 7), i = dr(t, n, 1) ^ dr(t, n, 8) ^ lr(t, n, 7), a = Dr[e - 2] | 0, o = Or[e - 2] | 0, s = ur(a, o, 19) ^ fr(a, o, 61) ^ cr(a, o, 6), c = _r(i, dr(a, o, 19) ^ pr(a, o, 61) ^ lr(a, o, 6), Or[e - 7], Or[e - 16]), l = vr(c, r, s, Dr[e - 7], Dr[e - 16]);
			Dr[e] = l | 0, Or[e] = c | 0;
		}
		let { Ah: n, Al: r, Bh: i, Bl: a, Ch: o, Cl: s, Dh: c, Dl: l, Eh: u, El: d, Fh: f, Fl: p, Gh: m, Gl: h, Hh: g, Hl: _ } = this;
		for (let e = 0; e < 80; e++) {
			let t = ur(u, d, 14) ^ ur(u, d, 18) ^ fr(u, d, 41), v = dr(u, d, 14) ^ dr(u, d, 18) ^ pr(u, d, 41), y = u & f ^ ~u & m, b = d & p ^ ~d & h, x = yr(_, v, b, Er[e], Or[e]), S = br(x, g, t, y, Tr[e], Dr[e]), C = x | 0, w = ur(n, r, 28) ^ fr(n, r, 34) ^ fr(n, r, 39), T = dr(n, r, 28) ^ pr(n, r, 34) ^ pr(n, r, 39), ee = n & i ^ n & o ^ i & o, E = r & a ^ r & s ^ a & s;
			g = m | 0, _ = h | 0, m = f | 0, h = p | 0, f = u | 0, p = d | 0, {h: u, l: d} = mr(c | 0, l | 0, S | 0, C | 0), c = o | 0, l = s | 0, o = i | 0, s = a | 0, i = n | 0, a = r | 0;
			let te = hr(C, T, E);
			n = gr(te, S, w, ee), r = te | 0;
		}
		({h: n, l: r} = mr(this.Ah | 0, this.Al | 0, n | 0, r | 0)), {h: i, l: a} = mr(this.Bh | 0, this.Bl | 0, i | 0, a | 0), {h: o, l: s} = mr(this.Ch | 0, this.Cl | 0, o | 0, s | 0), {h: c, l: l} = mr(this.Dh | 0, this.Dl | 0, c | 0, l | 0), {h: u, l: d} = mr(this.Eh | 0, this.El | 0, u | 0, d | 0), {h: f, l: p} = mr(this.Fh | 0, this.Fl | 0, f | 0, p | 0), {h: m, l: h} = mr(this.Gh | 0, this.Gl | 0, m | 0, h | 0), {h: g, l: _} = mr(this.Hh | 0, this.Hl | 0, g | 0, _ | 0), this.set(n, r, i, a, o, s, c, l, u, d, f, p, m, h, g, _);
	}
	roundClean() {
		Pn(Dr, Or);
	}
	destroy() {
		Pn(this.buffer), this.set(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
	}
}, Ar = class extends kr {
	constructor() {
		super(48), this.Ah = J[0] | 0, this.Al = J[1] | 0, this.Bh = J[2] | 0, this.Bl = J[3] | 0, this.Ch = J[4] | 0, this.Cl = J[5] | 0, this.Dh = J[6] | 0, this.Dl = J[7] | 0, this.Eh = J[8] | 0, this.El = J[9] | 0, this.Fh = J[10] | 0, this.Fl = J[11] | 0, this.Gh = J[12] | 0, this.Gl = J[13] | 0, this.Hh = J[14] | 0, this.Hl = J[15] | 0;
	}
}, jr = /* @__PURE__ */ Zn(() => new Cr()), Mr = /* @__PURE__ */ Zn(() => new kr()), Nr = /* @__PURE__ */ Zn(() => new Ar()), Pr = class extends Xn {
	constructor(e, t) {
		super(), this.finished = !1, this.destroyed = !1, jn(e);
		let n = Kn(t);
		if (this.iHash = e.create(), typeof this.iHash.update != "function") throw Error("Expected instance of class which extends utils.Hash");
		this.blockLen = this.iHash.blockLen, this.outputLen = this.iHash.outputLen;
		let r = this.blockLen, i = new Uint8Array(r);
		i.set(n.length > r ? e.create().update(n).digest() : n);
		for (let e = 0; e < i.length; e++) i[e] ^= 54;
		this.iHash.update(i), this.oHash = e.create();
		for (let e = 0; e < i.length; e++) i[e] ^= 106;
		this.oHash.update(i), Pn(i);
	}
	update(e) {
		return Mn(this), this.iHash.update(e), this;
	}
	digestInto(e) {
		Mn(this), An(e, this.outputLen), this.finished = !0, this.iHash.digestInto(e), this.oHash.update(e), this.oHash.digestInto(e), this.destroy();
	}
	digest() {
		let e = new Uint8Array(this.oHash.outputLen);
		return this.digestInto(e), e;
	}
	_cloneInto(e) {
		e ||= Object.create(Object.getPrototypeOf(this), {});
		let { oHash: t, iHash: n, finished: r, destroyed: i, blockLen: a, outputLen: o } = this;
		return e = e, e.finished = r, e.destroyed = i, e.blockLen = a, e.outputLen = o, e.oHash = t._cloneInto(e.oHash), e.iHash = n._cloneInto(e.iHash), e;
	}
	clone() {
		return this._cloneInto();
	}
	destroy() {
		this.destroyed = !0, this.oHash.destroy(), this.iHash.destroy();
	}
}, Fr = (e, t, n) => new Pr(e, t).update(n).digest();
Fr.create = (e, t) => new Pr(e, t);
// node_modules/@noble/curves/esm/utils.js
var Ir = /* @__PURE__ */ BigInt(0), Lr = /* @__PURE__ */ BigInt(1);
function Rr(e, t = "") {
	if (typeof e != "boolean") {
		let n = t && `"${t}"`;
		throw Error(n + "expected boolean, got type=" + typeof e);
	}
	return e;
}
function zr(e, t, n = "") {
	let r = On(e), i = e?.length, a = t !== void 0;
	if (!r || a && i !== t) {
		let o = n && `"${n}" `, s = a ? ` of length ${t}` : "", c = r ? `length=${i}` : `type=${typeof e}`;
		throw Error(o + "expected Uint8Array" + s + ", got " + c);
	}
	return e;
}
function Br(e) {
	let t = e.toString(16);
	return t.length & 1 ? "0" + t : t;
}
function Vr(e) {
	if (typeof e != "string") throw Error("hex string expected, got " + typeof e);
	return e === "" ? Ir : BigInt("0x" + e);
}
function Hr(e) {
	return Vr(zn(e));
}
function Ur(e) {
	return An(e), Vr(zn(Uint8Array.from(e).reverse()));
}
function Wr(e, t) {
	return Hn(e.toString(16).padStart(t * 2, "0"));
}
function Gr(e, t) {
	return Wr(e, t).reverse();
}
function X(e, t, n) {
	let r;
	if (typeof t == "string") try {
		r = Hn(t);
	} catch (t) {
		throw Error(e + " must be hex string or Uint8Array, cause: " + t);
	}
	else if (On(t)) r = Uint8Array.from(t);
	else throw Error(e + " must be hex string or Uint8Array");
	let i = r.length;
	if (typeof n == "number" && i !== n) throw Error(e + " of length " + n + " expected, got " + i);
	return r;
}
var Kr = (e) => typeof e == "bigint" && Ir <= e;
function qr(e, t, n) {
	return Kr(e) && Kr(t) && Kr(n) && t <= e && e < n;
}
function Jr(e, t, n, r) {
	if (!qr(t, n, r)) throw Error("expected valid " + e + ": " + n + " <= n < " + r + ", got " + t);
}
function Yr(e) {
	let t = 0;
	for (; e > Ir; e >>= Lr, t += 1);
	return t;
}
var Xr = (e) => (Lr << BigInt(e)) - Lr;
function Zr(e, t, n) {
	if (typeof e != "number" || e < 2) throw Error("hashLen must be a number");
	if (typeof t != "number" || t < 2) throw Error("qByteLen must be a number");
	if (typeof n != "function") throw Error("hmacFn must be a function");
	let r = (e) => new Uint8Array(e), i = (e) => Uint8Array.of(e), a = r(e), o = r(e), s = 0, c = () => {
		a.fill(1), o.fill(0), s = 0;
	}, l = (...e) => n(o, a, ...e), u = (e = r(0)) => {
		o = l(i(0), e), a = l(), e.length !== 0 && (o = l(i(1), e), a = l());
	}, d = () => {
		if (s++ >= 1e3) throw Error("drbg: tried 1000 values");
		let e = 0, n = [];
		for (; e < t;) {
			a = l();
			let t = a.slice();
			n.push(t), e += a.length;
		}
		return Jn(...n);
	};
	return (e, t) => {
		c(), u(e);
		let n;
		for (; !(n = t(d()));) u();
		return c(), n;
	};
}
function Qr(e, t, n = {}) {
	if (!e || typeof e != "object") throw Error("expected valid options object");
	function r(t, n, r) {
		let i = e[t];
		if (r && i === void 0) return;
		let a = typeof i;
		if (a !== n || i === null) throw Error(`param "${t}" is invalid: expected ${n}, got ${a}`);
	}
	Object.entries(t).forEach(([e, t]) => r(e, t, !1)), Object.entries(n).forEach(([e, t]) => r(e, t, !0));
}
function $r(e) {
	let t = /* @__PURE__ */ new WeakMap();
	return (n, ...r) => {
		let i = t.get(n);
		if (i !== void 0) return i;
		let a = e(n, ...r);
		return t.set(n, a), a;
	};
}
// node_modules/@noble/curves/esm/abstract/modular.js
var Z = BigInt(0), Q = BigInt(1), ei = /* @__PURE__ */ BigInt(2), ti = /* @__PURE__ */ BigInt(3), ni = /* @__PURE__ */ BigInt(4), ri = /* @__PURE__ */ BigInt(5), ii = /* @__PURE__ */ BigInt(7), ai = /* @__PURE__ */ BigInt(8), oi = /* @__PURE__ */ BigInt(9), si = /* @__PURE__ */ BigInt(16);
function ci(e, t) {
	let n = e % t;
	return n >= Z ? n : t + n;
}
function li(e, t) {
	if (e === Z) throw Error("invert: expected non-zero number");
	if (t <= Z) throw Error("invert: expected positive modulus, got " + t);
	let n = ci(e, t), r = t, i = Z, a = Q, o = Q, s = Z;
	for (; n !== Z;) {
		let e = r / n, t = r % n, c = i - o * e, l = a - s * e;
		r = n, n = t, i = o, a = s, o = c, s = l;
	}
	if (r !== Q) throw Error("invert: does not exist");
	return ci(i, t);
}
function ui(e, t, n) {
	if (!e.eql(e.sqr(t), n)) throw Error("Cannot find square root");
}
function di(e, t) {
	let n = (e.ORDER + Q) / ni, r = e.pow(t, n);
	return ui(e, r, t), r;
}
function fi(e, t) {
	let n = (e.ORDER - ri) / ai, r = e.mul(t, ei), i = e.pow(r, n), a = e.mul(t, i), o = e.mul(e.mul(a, ei), i), s = e.mul(a, e.sub(o, e.ONE));
	return ui(e, s, t), s;
}
function pi(e) {
	let t = Si(e), n = mi(e), r = n(t, t.neg(t.ONE)), i = n(t, r), a = n(t, t.neg(r)), o = (e + ii) / si;
	return (e, t) => {
		let n = e.pow(t, o), s = e.mul(n, r), c = e.mul(n, i), l = e.mul(n, a), u = e.eql(e.sqr(s), t), d = e.eql(e.sqr(c), t);
		n = e.cmov(n, s, u), s = e.cmov(l, c, d);
		let f = e.eql(e.sqr(s), t), p = e.cmov(n, s, f);
		return ui(e, p, t), p;
	};
}
function mi(e) {
	if (e < ti) throw Error("sqrt is not defined for small field");
	let t = e - Q, n = 0;
	for (; t % ei === Z;) t /= ei, n++;
	let r = ei, i = Si(e);
	for (; bi(i, r) === 1;) if (r++ > 1e3) throw Error("Cannot find square root: probably non-prime P");
	if (n === 1) return di;
	let a = i.pow(r, t), o = (t + Q) / ei;
	return function(e, r) {
		if (e.is0(r)) return r;
		if (bi(e, r) !== 1) throw Error("Cannot find square root");
		let i = n, s = e.mul(e.ONE, a), c = e.pow(r, t), l = e.pow(r, o);
		for (; !e.eql(c, e.ONE);) {
			if (e.is0(c)) return e.ZERO;
			let t = 1, n = e.sqr(c);
			for (; !e.eql(n, e.ONE);) if (t++, n = e.sqr(n), t === i) throw Error("Cannot find square root");
			let r = Q << BigInt(i - t - 1), a = e.pow(s, r);
			i = t, s = e.sqr(a), c = e.mul(c, s), l = e.mul(l, a);
		}
		return l;
	};
}
function hi(e) {
	return e % ni === ti ? di : e % ai === ri ? fi : e % si === oi ? pi(e) : mi(e);
}
var gi = [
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
function _i(e) {
	return Qr(e, gi.reduce((e, t) => (e[t] = "function", e), {
		ORDER: "bigint",
		MASK: "bigint",
		BYTES: "number",
		BITS: "number"
	})), e;
}
function vi(e, t, n) {
	if (n < Z) throw Error("invalid exponent, negatives unsupported");
	if (n === Z) return e.ONE;
	if (n === Q) return t;
	let r = e.ONE, i = t;
	for (; n > Z;) n & Q && (r = e.mul(r, i)), i = e.sqr(i), n >>= Q;
	return r;
}
function yi(e, t, n = !1) {
	let r = Array(t.length).fill(n ? e.ZERO : void 0), i = t.reduce((t, n, i) => e.is0(n) ? t : (r[i] = t, e.mul(t, n)), e.ONE), a = e.inv(i);
	return t.reduceRight((t, n, i) => e.is0(n) ? t : (r[i] = e.mul(t, r[i]), e.mul(t, n)), a), r;
}
function bi(e, t) {
	let n = (e.ORDER - Q) / ei, r = e.pow(t, n), i = e.eql(r, e.ONE), a = e.eql(r, e.ZERO), o = e.eql(r, e.neg(e.ONE));
	if (!i && !a && !o) throw Error("invalid Legendre symbol result");
	return i ? 1 : a ? 0 : -1;
}
function xi(e, t) {
	t !== void 0 && kn(t);
	let n = t === void 0 ? e.toString(2).length : t;
	return {
		nBitLength: n,
		nByteLength: Math.ceil(n / 8)
	};
}
function Si(e, t, n = !1, r = {}) {
	if (e <= Z) throw Error("invalid field: expected ORDER > 0, got " + e);
	let i, a, o = !1, s;
	if (typeof t == "object" && t) {
		if (r.sqrt || n) throw Error("cannot specify opts in two arguments");
		let e = t;
		e.BITS && (i = e.BITS), e.sqrt && (a = e.sqrt), typeof e.isLE == "boolean" && (n = e.isLE), typeof e.modFromBytes == "boolean" && (o = e.modFromBytes), s = e.allowedLengths;
	} else typeof t == "number" && (i = t), r.sqrt && (a = r.sqrt);
	let { nBitLength: c, nByteLength: l } = xi(e, i);
	if (l > 2048) throw Error("invalid field: expected ORDER of <= 2048 bytes");
	let u, d = Object.freeze({
		ORDER: e,
		isLE: n,
		BITS: c,
		BYTES: l,
		MASK: Xr(c),
		ZERO: Z,
		ONE: Q,
		allowedLengths: s,
		create: (t) => ci(t, e),
		isValid: (t) => {
			if (typeof t != "bigint") throw Error("invalid field element: expected bigint, got " + typeof t);
			return Z <= t && t < e;
		},
		is0: (e) => e === Z,
		isValidNot0: (e) => !d.is0(e) && d.isValid(e),
		isOdd: (e) => (e & Q) === Q,
		neg: (t) => ci(-t, e),
		eql: (e, t) => e === t,
		sqr: (t) => ci(t * t, e),
		add: (t, n) => ci(t + n, e),
		sub: (t, n) => ci(t - n, e),
		mul: (t, n) => ci(t * n, e),
		pow: (e, t) => vi(d, e, t),
		div: (t, n) => ci(t * li(n, e), e),
		sqrN: (e) => e * e,
		addN: (e, t) => e + t,
		subN: (e, t) => e - t,
		mulN: (e, t) => e * t,
		inv: (t) => li(t, e),
		sqrt: a || ((t) => (u ||= hi(e), u(d, t))),
		toBytes: (e) => n ? Gr(e, l) : Wr(e, l),
		fromBytes: (t, r = !0) => {
			if (s) {
				if (!s.includes(t.length) || t.length > l) throw Error("Field.fromBytes: expected " + s + " bytes, got " + t.length);
				let e = new Uint8Array(l);
				e.set(t, n ? 0 : e.length - t.length), t = e;
			}
			if (t.length !== l) throw Error("Field.fromBytes: expected " + l + " bytes, got " + t.length);
			let i = n ? Ur(t) : Hr(t);
			if (o && (i = ci(i, e)), !r && !d.isValid(i)) throw Error("invalid field element: outside of range 0..ORDER");
			return i;
		},
		invertBatch: (e) => yi(d, e),
		cmov: (e, t, n) => n ? t : e
	});
	return Object.freeze(d);
}
function Ci(e) {
	if (typeof e != "bigint") throw Error("field order must be bigint");
	let t = e.toString(2).length;
	return Math.ceil(t / 8);
}
function wi(e) {
	let t = Ci(e);
	return t + Math.ceil(t / 2);
}
function Ti(e, t, n = !1) {
	let r = e.length, i = Ci(t), a = wi(t);
	if (r < 16 || r < a || r > 1024) throw Error("expected " + a + "-1024 bytes of input, got " + r);
	let o = ci(n ? Ur(e) : Hr(e), t - Q) + Q;
	return n ? Gr(o, i) : Wr(o, i);
}
// node_modules/@noble/curves/esm/abstract/curve.js
var Ei = BigInt(0), Di = BigInt(1);
function Oi(e, t) {
	let n = t.negate();
	return e ? n : t;
}
function ki(e, t) {
	let n = yi(e.Fp, t.map((e) => e.Z));
	return t.map((t, r) => e.fromAffine(t.toAffine(n[r])));
}
function Ai(e, t) {
	if (!Number.isSafeInteger(e) || e <= 0 || e > t) throw Error("invalid window size, expected [1.." + t + "], got W=" + e);
}
function ji(e, t) {
	Ai(e, t);
	let n = Math.ceil(t / e) + 1, r = 2 ** (e - 1), i = 2 ** e;
	return {
		windows: n,
		windowSize: r,
		mask: Xr(e),
		maxNumber: i,
		shiftBy: BigInt(e)
	};
}
function Mi(e, t, n) {
	let { windowSize: r, mask: i, maxNumber: a, shiftBy: o } = n, s = Number(e & i), c = e >> o;
	s > r && (s -= a, c += Di);
	let l = t * r, u = l + Math.abs(s) - 1, d = s === 0, f = s < 0, p = t % 2 != 0;
	return {
		nextN: c,
		offset: u,
		isZero: d,
		isNeg: f,
		isNegF: p,
		offsetF: l
	};
}
function Ni(e, t) {
	if (!Array.isArray(e)) throw Error("array expected");
	e.forEach((e, n) => {
		if (!(e instanceof t)) throw Error("invalid point at index " + n);
	});
}
function Pi(e, t) {
	if (!Array.isArray(e)) throw Error("array of scalars expected");
	e.forEach((e, n) => {
		if (!t.isValid(e)) throw Error("invalid scalar at index " + n);
	});
}
var Fi = /* @__PURE__ */ new WeakMap(), Ii = /* @__PURE__ */ new WeakMap();
function Li(e) {
	return Ii.get(e) || 1;
}
function Ri(e) {
	if (e !== Ei) throw Error("invalid wNAF");
}
var zi = class {
	constructor(e, t) {
		this.BASE = e.BASE, this.ZERO = e.ZERO, this.Fn = e.Fn, this.bits = t;
	}
	_unsafeLadder(e, t, n = this.ZERO) {
		let r = e;
		for (; t > Ei;) t & Di && (n = n.add(r)), r = r.double(), t >>= Di;
		return n;
	}
	precomputeWindow(e, t) {
		let { windows: n, windowSize: r } = ji(t, this.bits), i = [], a = e, o = a;
		for (let e = 0; e < n; e++) {
			o = a, i.push(o);
			for (let e = 1; e < r; e++) o = o.add(a), i.push(o);
			a = o.double();
		}
		return i;
	}
	wNAF(e, t, n) {
		if (!this.Fn.isValid(n)) throw Error("invalid scalar");
		let r = this.ZERO, i = this.BASE, a = ji(e, this.bits);
		for (let e = 0; e < a.windows; e++) {
			let { nextN: o, offset: s, isZero: c, isNeg: l, isNegF: u, offsetF: d } = Mi(n, e, a);
			n = o, c ? i = i.add(Oi(u, t[d])) : r = r.add(Oi(l, t[s]));
		}
		return Ri(n), {
			p: r,
			f: i
		};
	}
	wNAFUnsafe(e, t, n, r = this.ZERO) {
		let i = ji(e, this.bits);
		for (let e = 0; e < i.windows && n !== Ei; e++) {
			let { nextN: a, offset: o, isZero: s, isNeg: c } = Mi(n, e, i);
			if (n = a, !s) {
				let e = t[o];
				r = r.add(c ? e.negate() : e);
			}
		}
		return Ri(n), r;
	}
	getPrecomputes(e, t, n) {
		let r = Fi.get(t);
		return r || (r = this.precomputeWindow(t, e), e !== 1 && (typeof n == "function" && (r = n(r)), Fi.set(t, r))), r;
	}
	cached(e, t, n) {
		let r = Li(e);
		return this.wNAF(r, this.getPrecomputes(r, e, n), t);
	}
	unsafe(e, t, n, r) {
		let i = Li(e);
		return i === 1 ? this._unsafeLadder(e, t, r) : this.wNAFUnsafe(i, this.getPrecomputes(i, e, n), t, r);
	}
	createCache(e, t) {
		Ai(t, this.bits), Ii.set(e, t), Fi.delete(e);
	}
	hasCache(e) {
		return Li(e) !== 1;
	}
};
function Bi(e, t, n, r) {
	let i = t, a = e.ZERO, o = e.ZERO;
	for (; n > Ei || r > Ei;) n & Di && (a = a.add(i)), r & Di && (o = o.add(i)), i = i.double(), n >>= Di, r >>= Di;
	return {
		p1: a,
		p2: o
	};
}
function Vi(e, t, n, r) {
	Ni(n, e), Pi(r, t);
	let i = n.length, a = r.length;
	if (i !== a) throw Error("arrays of points and scalars must have equal length");
	let o = e.ZERO, s = Yr(BigInt(i)), c = 1;
	s > 12 ? c = s - 3 : s > 4 ? c = s - 2 : s > 0 && (c = 2);
	let l = Xr(c), u = Array(Number(l) + 1).fill(o), d = Math.floor((t.BITS - 1) / c) * c, f = o;
	for (let e = d; e >= 0; e -= c) {
		u.fill(o);
		for (let t = 0; t < a; t++) {
			let i = r[t], a = Number(i >> BigInt(e) & l);
			u[a] = u[a].add(n[t]);
		}
		let t = o;
		for (let e = u.length - 1, n = o; e > 0; e--) n = n.add(u[e]), t = t.add(n);
		if (f = f.add(t), e !== 0) for (let e = 0; e < c; e++) f = f.double();
	}
	return f;
}
function Hi(e, t, n) {
	if (t) {
		if (t.ORDER !== e) throw Error("Field.ORDER must match order: Fp == p, Fn == n");
		return _i(t), t;
	}
	return Si(e, { isLE: n });
}
function Ui(e, t, n = {}, r) {
	if (r === void 0 && (r = e === "edwards"), !t || typeof t != "object") throw Error(`expected valid ${e} CURVE object`);
	for (let e of [
		"p",
		"n",
		"h"
	]) {
		let n = t[e];
		if (!(typeof n == "bigint" && n > Ei)) throw Error(`CURVE.${e} must be positive bigint`);
	}
	let i = Hi(t.p, n.Fp, r), a = Hi(t.n, n.Fn, r), o = [
		"Gx",
		"Gy",
		"a",
		e === "weierstrass" ? "b" : "d"
	];
	for (let e of o) if (!i.isValid(t[e])) throw Error(`CURVE.${e} must be valid field element of CURVE.Fp`);
	return t = Object.freeze(Object.assign({}, t)), {
		CURVE: t,
		Fp: i,
		Fn: a
	};
}
// node_modules/@noble/curves/esm/abstract/weierstrass.js
var Wi = (e, t) => (e + (e >= 0 ? t : -t) / Zi) / t;
function Gi(e, t, n) {
	let [[r, i], [a, o]] = t, s = Wi(o * e, n), c = Wi(-i * e, n), l = e - s * r - c * a, u = -s * i - c * o, d = l < Yi, f = u < Yi;
	d && (l = -l), f && (u = -u);
	let p = Xr(Math.ceil(Yr(n) / 2)) + Xi;
	if (l < Yi || l >= p || u < Yi || u >= p) throw Error("splitScalar (endomorphism): failed, k=" + e);
	return {
		k1neg: d,
		k1: l,
		k2neg: f,
		k2: u
	};
}
function Ki(e) {
	if (![
		"compact",
		"recovered",
		"der"
	].includes(e)) throw Error("Signature format must be \"compact\", \"recovered\", or \"der\"");
	return e;
}
function qi(e, t) {
	let n = {};
	for (let r of Object.keys(t)) n[r] = e[r] === void 0 ? t[r] : e[r];
	return Rr(n.lowS, "lowS"), Rr(n.prehash, "prehash"), n.format !== void 0 && Ki(n.format), n;
}
var Ji = {
	Err: class extends Error {
		constructor(e = "") {
			super(e);
		}
	},
	_tlv: {
		encode: (e, t) => {
			let { Err: n } = Ji;
			if (e < 0 || e > 256) throw new n("tlv.encode: wrong tag");
			if (t.length & 1) throw new n("tlv.encode: unpadded data");
			let r = t.length / 2, i = Br(r);
			if (i.length / 2 & 128) throw new n("tlv.encode: long form length too big");
			let a = r > 127 ? Br(i.length / 2 | 128) : "";
			return Br(e) + a + i + t;
		},
		decode(e, t) {
			let { Err: n } = Ji, r = 0;
			if (e < 0 || e > 256) throw new n("tlv.encode: wrong tag");
			if (t.length < 2 || t[r++] !== e) throw new n("tlv.decode: wrong tlv");
			let i = t[r++], a = !!(i & 128), o = 0;
			if (!a) o = i;
			else {
				let e = i & 127;
				if (!e) throw new n("tlv.decode(long): indefinite length not supported");
				if (e > 4) throw new n("tlv.decode(long): byte length is too big");
				let a = t.subarray(r, r + e);
				if (a.length !== e) throw new n("tlv.decode: length bytes not complete");
				if (a[0] === 0) throw new n("tlv.decode(long): zero leftmost byte");
				for (let e of a) o = o << 8 | e;
				if (r += e, o < 128) throw new n("tlv.decode(long): not minimal encoding");
			}
			let s = t.subarray(r, r + o);
			if (s.length !== o) throw new n("tlv.decode: wrong value length");
			return {
				v: s,
				l: t.subarray(r + o)
			};
		}
	},
	_int: {
		encode(e) {
			let { Err: t } = Ji;
			if (e < Yi) throw new t("integer: negative integers are not allowed");
			let n = Br(e);
			if (Number.parseInt(n[0], 16) & 8 && (n = "00" + n), n.length & 1) throw new t("unexpected DER parsing assertion: unpadded hex");
			return n;
		},
		decode(e) {
			let { Err: t } = Ji;
			if (e[0] & 128) throw new t("invalid signature integer: negative");
			if (e[0] === 0 && !(e[1] & 128)) throw new t("invalid signature integer: unnecessary leading zero");
			return Hr(e);
		}
	},
	toSig(e) {
		let { Err: t, _int: n, _tlv: r } = Ji, i = X("signature", e), { v: a, l: o } = r.decode(48, i);
		if (o.length) throw new t("invalid signature: left bytes after parsing");
		let { v: s, l: c } = r.decode(2, a), { v: l, l: u } = r.decode(2, c);
		if (u.length) throw new t("invalid signature: left bytes after parsing");
		return {
			r: n.decode(s),
			s: n.decode(l)
		};
	},
	hexFromSig(e) {
		let { _tlv: t, _int: n } = Ji, r = t.encode(2, n.encode(e.r)) + t.encode(2, n.encode(e.s));
		return t.encode(48, r);
	}
}, Yi = BigInt(0), Xi = BigInt(1), Zi = BigInt(2), Qi = BigInt(3), $i = BigInt(4);
function ea(e, t) {
	let { BYTES: n } = e, r;
	if (typeof t == "bigint") r = t;
	else {
		let i = X("private key", t);
		try {
			r = e.fromBytes(i);
		} catch {
			throw Error(`invalid private key: expected ui8a of size ${n}, got ${typeof t}`);
		}
	}
	if (!e.isValidNot0(r)) throw Error("invalid private key: out of range [1..N-1]");
	return r;
}
function ta(e, t = {}) {
	let n = Ui("weierstrass", e, t), { Fp: r, Fn: i } = n, a = n.CURVE, { h: o, n: s } = a;
	Qr(t, {}, {
		allowInfinityPoint: "boolean",
		clearCofactor: "function",
		isTorsionFree: "function",
		fromBytes: "function",
		toBytes: "function",
		endo: "object",
		wrapPrivateKey: "boolean"
	});
	let { endo: c } = t;
	if (c && (!r.is0(a.a) || typeof c.beta != "bigint" || !Array.isArray(c.basises))) throw Error("invalid endo: expected \"beta\": bigint and \"basises\": array");
	let l = ra(r, i);
	function u() {
		if (!r.isOdd) throw Error("compression is not supported: Field does not have .isOdd()");
	}
	function d(e, t, n) {
		let { x: i, y: a } = t.toAffine(), o = r.toBytes(i);
		return Rr(n, "isCompressed"), n ? (u(), Jn(na(!r.isOdd(a)), o)) : Jn(Uint8Array.of(4), o, r.toBytes(a));
	}
	function f(e) {
		zr(e, void 0, "Point");
		let { publicKey: t, publicKeyUncompressed: n } = l, i = e.length, a = e[0], o = e.subarray(1);
		if (i === t && (a === 2 || a === 3)) {
			let e = r.fromBytes(o);
			if (!r.isValid(e)) throw Error("bad point: is not on curve, wrong x");
			let t = h(e), n;
			try {
				n = r.sqrt(t);
			} catch (e) {
				let t = e instanceof Error ? ": " + e.message : "";
				throw Error("bad point: is not on curve, sqrt error" + t);
			}
			u();
			let i = r.isOdd(n);
			return (a & 1) == 1 !== i && (n = r.neg(n)), {
				x: e,
				y: n
			};
		}
		if (i === n && a === 4) {
			let e = r.BYTES, t = r.fromBytes(o.subarray(0, e)), n = r.fromBytes(o.subarray(e, e * 2));
			if (!g(t, n)) throw Error("bad point: is not on curve");
			return {
				x: t,
				y: n
			};
		}
		throw Error(`bad point: got length ${i}, expected compressed=${t} or uncompressed=${n}`);
	}
	let p = t.toBytes || d, m = t.fromBytes || f;
	function h(e) {
		let t = r.sqr(e), n = r.mul(t, e);
		return r.add(r.add(n, r.mul(e, a.a)), a.b);
	}
	function g(e, t) {
		let n = r.sqr(t), i = h(e);
		return r.eql(n, i);
	}
	if (!g(a.Gx, a.Gy)) throw Error("bad curve params: generator point");
	let _ = r.mul(r.pow(a.a, Qi), $i), v = r.mul(r.sqr(a.b), BigInt(27));
	if (r.is0(r.add(_, v))) throw Error("bad curve params: a or b");
	function y(e, t, n = !1) {
		if (!r.isValid(t) || n && r.is0(t)) throw Error(`bad point coordinate ${e}`);
		return t;
	}
	function b(e) {
		if (!(e instanceof T)) throw Error("ProjectivePoint expected");
	}
	function x(e) {
		if (!c || !c.basises) throw Error("no endo");
		return Gi(e, c.basises, i.ORDER);
	}
	let S = $r((e, t) => {
		let { X: n, Y: i, Z: a } = e;
		if (r.eql(a, r.ONE)) return {
			x: n,
			y: i
		};
		let o = e.is0();
		t ??= o ? r.ONE : r.inv(a);
		let s = r.mul(n, t), c = r.mul(i, t), l = r.mul(a, t);
		if (o) return {
			x: r.ZERO,
			y: r.ZERO
		};
		if (!r.eql(l, r.ONE)) throw Error("invZ was invalid");
		return {
			x: s,
			y: c
		};
	}), C = $r((e) => {
		if (e.is0()) {
			if (t.allowInfinityPoint && !r.is0(e.Y)) return;
			throw Error("bad point: ZERO");
		}
		let { x: n, y: i } = e.toAffine();
		if (!r.isValid(n) || !r.isValid(i)) throw Error("bad point: x or y not field elements");
		if (!g(n, i)) throw Error("bad point: equation left != right");
		if (!e.isTorsionFree()) throw Error("bad point: not in prime-order subgroup");
		return !0;
	});
	function w(e, t, n, i, a) {
		return n = new T(r.mul(n.X, e), n.Y, n.Z), t = Oi(i, t), n = Oi(a, n), t.add(n);
	}
	class T {
		constructor(e, t, n) {
			this.X = y("x", e), this.Y = y("y", t, !0), this.Z = y("z", n), Object.freeze(this);
		}
		static CURVE() {
			return a;
		}
		static fromAffine(e) {
			let { x: t, y: n } = e || {};
			if (!e || !r.isValid(t) || !r.isValid(n)) throw Error("invalid affine point");
			if (e instanceof T) throw Error("projective point not allowed");
			return r.is0(t) && r.is0(n) ? T.ZERO : new T(t, n, r.ONE);
		}
		static fromBytes(e) {
			let t = T.fromAffine(m(zr(e, void 0, "point")));
			return t.assertValidity(), t;
		}
		static fromHex(e) {
			return T.fromBytes(X("pointHex", e));
		}
		get x() {
			return this.toAffine().x;
		}
		get y() {
			return this.toAffine().y;
		}
		precompute(e = 8, t = !0) {
			return E.createCache(this, e), t || this.multiply(Qi), this;
		}
		assertValidity() {
			C(this);
		}
		hasEvenY() {
			let { y: e } = this.toAffine();
			if (!r.isOdd) throw Error("Field doesn't support isOdd");
			return !r.isOdd(e);
		}
		equals(e) {
			b(e);
			let { X: t, Y: n, Z: i } = this, { X: a, Y: o, Z: s } = e, c = r.eql(r.mul(t, s), r.mul(a, i)), l = r.eql(r.mul(n, s), r.mul(o, i));
			return c && l;
		}
		negate() {
			return new T(this.X, r.neg(this.Y), this.Z);
		}
		double() {
			let { a: e, b: t } = a, n = r.mul(t, Qi), { X: i, Y: o, Z: s } = this, c = r.ZERO, l = r.ZERO, u = r.ZERO, d = r.mul(i, i), f = r.mul(o, o), p = r.mul(s, s), m = r.mul(i, o);
			return m = r.add(m, m), u = r.mul(i, s), u = r.add(u, u), c = r.mul(e, u), l = r.mul(n, p), l = r.add(c, l), c = r.sub(f, l), l = r.add(f, l), l = r.mul(c, l), c = r.mul(m, c), u = r.mul(n, u), p = r.mul(e, p), m = r.sub(d, p), m = r.mul(e, m), m = r.add(m, u), u = r.add(d, d), d = r.add(u, d), d = r.add(d, p), d = r.mul(d, m), l = r.add(l, d), p = r.mul(o, s), p = r.add(p, p), d = r.mul(p, m), c = r.sub(c, d), u = r.mul(p, f), u = r.add(u, u), u = r.add(u, u), new T(c, l, u);
		}
		add(e) {
			b(e);
			let { X: t, Y: n, Z: i } = this, { X: o, Y: s, Z: c } = e, l = r.ZERO, u = r.ZERO, d = r.ZERO, f = a.a, p = r.mul(a.b, Qi), m = r.mul(t, o), h = r.mul(n, s), g = r.mul(i, c), _ = r.add(t, n), v = r.add(o, s);
			_ = r.mul(_, v), v = r.add(m, h), _ = r.sub(_, v), v = r.add(t, i);
			let y = r.add(o, c);
			return v = r.mul(v, y), y = r.add(m, g), v = r.sub(v, y), y = r.add(n, i), l = r.add(s, c), y = r.mul(y, l), l = r.add(h, g), y = r.sub(y, l), d = r.mul(f, v), l = r.mul(p, g), d = r.add(l, d), l = r.sub(h, d), d = r.add(h, d), u = r.mul(l, d), h = r.add(m, m), h = r.add(h, m), g = r.mul(f, g), v = r.mul(p, v), h = r.add(h, g), g = r.sub(m, g), g = r.mul(f, g), v = r.add(v, g), m = r.mul(h, v), u = r.add(u, m), m = r.mul(y, v), l = r.mul(_, l), l = r.sub(l, m), m = r.mul(_, h), d = r.mul(y, d), d = r.add(d, m), new T(l, u, d);
		}
		subtract(e) {
			return this.add(e.negate());
		}
		is0() {
			return this.equals(T.ZERO);
		}
		multiply(e) {
			let { endo: n } = t;
			if (!i.isValidNot0(e)) throw Error("invalid scalar: out of range");
			let r, a, o = (e) => E.cached(this, e, (e) => ki(T, e));
			if (n) {
				let { k1neg: t, k1: i, k2neg: s, k2: c } = x(e), { p: l, f: u } = o(i), { p: d, f } = o(c);
				a = u.add(f), r = w(n.beta, l, d, t, s);
			} else {
				let { p: t, f: n } = o(e);
				r = t, a = n;
			}
			return ki(T, [r, a])[0];
		}
		multiplyUnsafe(e) {
			let { endo: n } = t, r = this;
			if (!i.isValid(e)) throw Error("invalid scalar: out of range");
			if (e === Yi || r.is0()) return T.ZERO;
			if (e === Xi) return r;
			if (E.hasCache(this)) return this.multiply(e);
			if (n) {
				let { k1neg: t, k1: i, k2neg: a, k2: o } = x(e), { p1: s, p2: c } = Bi(T, r, i, o);
				return w(n.beta, s, c, t, a);
			}
			return E.unsafe(r, e);
		}
		multiplyAndAddUnsafe(e, t, n) {
			let r = this.multiplyUnsafe(t).add(e.multiplyUnsafe(n));
			return r.is0() ? void 0 : r;
		}
		toAffine(e) {
			return S(this, e);
		}
		isTorsionFree() {
			let { isTorsionFree: e } = t;
			return o === Xi ? !0 : e ? e(T, this) : E.unsafe(this, s).is0();
		}
		clearCofactor() {
			let { clearCofactor: e } = t;
			return o === Xi ? this : e ? e(T, this) : this.multiplyUnsafe(o);
		}
		isSmallOrder() {
			return this.multiplyUnsafe(o).is0();
		}
		toBytes(e = !0) {
			return Rr(e, "isCompressed"), this.assertValidity(), p(T, this, e);
		}
		toHex(e = !0) {
			return zn(this.toBytes(e));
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
		toRawBytes(e = !0) {
			return this.toBytes(e);
		}
		_setWindowSize(e) {
			this.precompute(e);
		}
		static normalizeZ(e) {
			return ki(T, e);
		}
		static msm(e, t) {
			return Vi(T, i, e, t);
		}
		static fromPrivateKey(e) {
			return T.BASE.multiply(ea(i, e));
		}
	}
	T.BASE = new T(a.Gx, a.Gy, r.ONE), T.ZERO = new T(r.ZERO, r.ONE, r.ZERO), T.Fp = r, T.Fn = i;
	let ee = i.BITS, E = new zi(T, t.endo ? Math.ceil(ee / 2) : ee);
	return T.BASE.precompute(8), T;
}
function na(e) {
	return Uint8Array.of(e ? 2 : 3);
}
function ra(e, t) {
	return {
		secretKey: t.BYTES,
		publicKey: 1 + e.BYTES,
		publicKeyUncompressed: 1 + 2 * e.BYTES,
		publicKeyHasPrefix: !0,
		signature: 2 * t.BYTES
	};
}
function ia(e, t = {}) {
	let { Fn: n } = e, r = t.randomBytes || Qn, i = Object.assign(ra(e.Fp, n), { seed: wi(n.ORDER) });
	function a(e) {
		try {
			return !!ea(n, e);
		} catch {
			return !1;
		}
	}
	function o(t, n) {
		let { publicKey: r, publicKeyUncompressed: a } = i;
		try {
			let i = t.length;
			return n === !0 && i !== r || n === !1 && i !== a ? !1 : !!e.fromBytes(t);
		} catch {
			return !1;
		}
	}
	function s(e = r(i.seed)) {
		return Ti(zr(e, i.seed, "seed"), n.ORDER);
	}
	function c(t, r = !0) {
		return e.BASE.multiply(ea(n, t)).toBytes(r);
	}
	function l(e) {
		let t = s(e);
		return {
			secretKey: t,
			publicKey: c(t)
		};
	}
	function u(t) {
		if (typeof t == "bigint") return !1;
		if (t instanceof e) return !0;
		let { secretKey: r, publicKey: a, publicKeyUncompressed: o } = i;
		if (n.allowedLengths || r === a) return;
		let s = X("key", t).length;
		return s === a || s === o;
	}
	function d(t, r, i = !0) {
		if (u(t) === !0) throw Error("first arg must be private key");
		if (u(r) === !1) throw Error("second arg must be public key");
		let a = ea(n, t);
		return e.fromHex(r).multiply(a).toBytes(i);
	}
	return Object.freeze({
		getPublicKey: c,
		getSharedSecret: d,
		keygen: l,
		Point: e,
		utils: {
			isValidSecretKey: a,
			isValidPublicKey: o,
			randomSecretKey: s,
			isValidPrivateKey: a,
			randomPrivateKey: s,
			normPrivateKeyToScalar: (e) => ea(n, e),
			precompute(t = 8, n = e.BASE) {
				return n.precompute(t, !1);
			}
		},
		lengths: i
	});
}
function aa(e, t, n = {}) {
	jn(t), Qr(n, {}, {
		hmac: "function",
		lowS: "boolean",
		randomBytes: "function",
		bits2int: "function",
		bits2int_modN: "function"
	});
	let r = n.randomBytes || Qn, i = n.hmac || ((e, ...n) => Fr(t, e, Jn(...n))), { Fp: a, Fn: o } = e, { ORDER: s, BITS: c } = o, { keygen: l, getPublicKey: u, getSharedSecret: d, utils: f, lengths: p } = ia(e, n), m = {
		prehash: !1,
		lowS: typeof n.lowS == "boolean" && n.lowS,
		format: void 0,
		extraEntropy: !1
	}, h = "compact";
	function g(e) {
		return e > s >> Xi;
	}
	function _(e, t) {
		if (!o.isValidNot0(t)) throw Error(`invalid signature ${e}: out of range 1..Point.Fn.ORDER`);
		return t;
	}
	function v(e, t) {
		Ki(t);
		let n = p.signature;
		return zr(e, t === "compact" ? n : t === "recovered" ? n + 1 : void 0, `${t} signature`);
	}
	class y {
		constructor(e, t, n) {
			this.r = _("r", e), this.s = _("s", t), n != null && (this.recovery = n), Object.freeze(this);
		}
		static fromBytes(e, t = h) {
			v(e, t);
			let n;
			if (t === "der") {
				let { r: t, s: n } = Ji.toSig(zr(e));
				return new y(t, n);
			}
			t === "recovered" && (n = e[0], t = "compact", e = e.subarray(1));
			let r = o.BYTES, i = e.subarray(0, r), a = e.subarray(r, r * 2);
			return new y(o.fromBytes(i), o.fromBytes(a), n);
		}
		static fromHex(e, t) {
			return this.fromBytes(Hn(e), t);
		}
		addRecoveryBit(e) {
			return new y(this.r, this.s, e);
		}
		recoverPublicKey(t) {
			let n = a.ORDER, { r, s: i, recovery: c } = this;
			if (c == null || ![
				0,
				1,
				2,
				3
			].includes(c)) throw Error("recovery id invalid");
			if (s * Zi < n && c > 1) throw Error("recovery id is ambiguous for h>1 curve");
			let l = c === 2 || c === 3 ? r + s : r;
			if (!a.isValid(l)) throw Error("recovery id 2 or 3 invalid");
			let u = a.toBytes(l), d = e.fromBytes(Jn(na(!(c & 1)), u)), f = o.inv(l), p = x(X("msgHash", t)), m = o.create(-p * f), h = o.create(i * f), g = e.BASE.multiplyUnsafe(m).add(d.multiplyUnsafe(h));
			if (g.is0()) throw Error("point at infinify");
			return g.assertValidity(), g;
		}
		hasHighS() {
			return g(this.s);
		}
		toBytes(e = h) {
			if (Ki(e), e === "der") return Hn(Ji.hexFromSig(this));
			let t = o.toBytes(this.r), n = o.toBytes(this.s);
			if (e === "recovered") {
				if (this.recovery == null) throw Error("recovery bit must be present");
				return Jn(Uint8Array.of(this.recovery), t, n);
			}
			return Jn(t, n);
		}
		toHex(e) {
			return zn(this.toBytes(e));
		}
		assertValidity() {}
		static fromCompact(e) {
			return y.fromBytes(X("sig", e), "compact");
		}
		static fromDER(e) {
			return y.fromBytes(X("sig", e), "der");
		}
		normalizeS() {
			return this.hasHighS() ? new y(this.r, o.neg(this.s), this.recovery) : this;
		}
		toDERRawBytes() {
			return this.toBytes("der");
		}
		toDERHex() {
			return zn(this.toBytes("der"));
		}
		toCompactRawBytes() {
			return this.toBytes("compact");
		}
		toCompactHex() {
			return zn(this.toBytes("compact"));
		}
	}
	let b = n.bits2int || function(e) {
		if (e.length > 8192) throw Error("input is too large");
		let t = Hr(e), n = e.length * 8 - c;
		return n > 0 ? t >> BigInt(n) : t;
	}, x = n.bits2int_modN || function(e) {
		return o.create(b(e));
	}, S = Xr(c);
	function C(e) {
		return Jr("num < 2^" + c, e, Yi, S), o.toBytes(e);
	}
	function w(e, n) {
		return zr(e, void 0, "message"), n ? zr(t(e), void 0, "prehashed message") : e;
	}
	function T(t, n, i) {
		if (["recovered", "canonical"].some((e) => e in i)) throw Error("sign() legacy options not supported");
		let { lowS: a, prehash: s, extraEntropy: c } = qi(i, m);
		t = w(t, s);
		let l = x(t), u = ea(o, n), d = [C(u), C(l)];
		if (c != null && c !== !1) {
			let e = c === !0 ? r(p.secretKey) : c;
			d.push(X("extraEntropy", e));
		}
		let f = Jn(...d), h = l;
		function _(t) {
			let n = b(t);
			if (!o.isValidNot0(n)) return;
			let r = o.inv(n), i = e.BASE.multiply(n).toAffine(), s = o.create(i.x);
			if (s === Yi) return;
			let c = o.create(r * o.create(h + s * u));
			if (c === Yi) return;
			let l = (i.x === s ? 0 : 2) | Number(i.y & Xi), d = c;
			return a && g(c) && (d = o.neg(c), l ^= 1), new y(s, d, l);
		}
		return {
			seed: f,
			k2sig: _
		};
	}
	function ee(e, n, r = {}) {
		e = X("message", e);
		let { seed: a, k2sig: s } = T(e, n, r);
		return Zr(t.outputLen, o.BYTES, i)(a, s);
	}
	function E(e) {
		let t, n = typeof e == "string" || On(e), r = !n && typeof e == "object" && !!e && typeof e.r == "bigint" && typeof e.s == "bigint";
		if (!n && !r) throw Error("invalid signature, expected Uint8Array, hex string or Signature instance");
		if (r) t = new y(e.r, e.s);
		else if (n) {
			try {
				t = y.fromBytes(X("sig", e), "der");
			} catch (e) {
				if (!(e instanceof Ji.Err)) throw e;
			}
			if (!t) try {
				t = y.fromBytes(X("sig", e), "compact");
			} catch {
				return !1;
			}
		}
		return t || !1;
	}
	function te(t, n, r, i = {}) {
		let { lowS: a, prehash: s, format: c } = qi(i, m);
		if (r = X("publicKey", r), n = w(X("message", n), s), "strict" in i) throw Error("options.strict was renamed to lowS");
		let l = c === void 0 ? E(t) : y.fromBytes(X("sig", t), c);
		if (l === !1) return !1;
		try {
			let t = e.fromBytes(r);
			if (a && l.hasHighS()) return !1;
			let { r: i, s } = l, c = x(n), u = o.inv(s), d = o.create(c * u), f = o.create(i * u), p = e.BASE.multiplyUnsafe(d).add(t.multiplyUnsafe(f));
			return !p.is0() && o.create(p.x) === i;
		} catch {
			return !1;
		}
	}
	function D(e, t, n = {}) {
		let { prehash: r } = qi(n, m);
		return t = w(t, r), y.fromBytes(e, "recovered").recoverPublicKey(t).toBytes();
	}
	return Object.freeze({
		keygen: l,
		getPublicKey: u,
		getSharedSecret: d,
		utils: f,
		lengths: p,
		Point: e,
		sign: ee,
		verify: te,
		recoverPublicKey: D,
		Signature: y,
		hash: t
	});
}
function oa(e) {
	let t = {
		a: e.a,
		b: e.b,
		p: e.Fp.ORDER,
		n: e.n,
		h: e.h,
		Gx: e.Gx,
		Gy: e.Gy
	}, n = e.Fp, r = e.allowedPrivateKeyLengths ? Array.from(new Set(e.allowedPrivateKeyLengths.map((e) => Math.ceil(e / 2)))) : void 0;
	return {
		CURVE: t,
		curveOpts: {
			Fp: n,
			Fn: Si(t.n, {
				BITS: e.nBitLength,
				allowedLengths: r,
				modFromBytes: e.wrapPrivateKey
			}),
			allowInfinityPoint: e.allowInfinityPoint,
			endo: e.endo,
			isTorsionFree: e.isTorsionFree,
			clearCofactor: e.clearCofactor,
			fromBytes: e.fromBytes,
			toBytes: e.toBytes
		}
	};
}
function sa(e) {
	let { CURVE: t, curveOpts: n } = oa(e), r = {
		hmac: e.hmac,
		randomBytes: e.randomBytes,
		lowS: e.lowS,
		bits2int: e.bits2int,
		bits2int_modN: e.bits2int_modN
	};
	return {
		CURVE: t,
		curveOpts: n,
		hash: e.hash,
		ecdsaOpts: r
	};
}
function ca(e, t) {
	let n = t.Point;
	return Object.assign({}, t, {
		ProjectivePoint: n,
		CURVE: Object.assign({}, e, xi(n.Fn.ORDER, n.Fn.BITS))
	});
}
function la(e) {
	let { CURVE: t, curveOpts: n, hash: r, ecdsaOpts: i } = sa(e);
	return ca(e, aa(ta(t, n), r, i));
}
// node_modules/@noble/curves/esm/_shortw_utils.js
function ua(e, t) {
	let n = (t) => la({
		...e,
		hash: t
	});
	return {
		...n(t),
		create: n
	};
}
// node_modules/@noble/curves/esm/nist.js
var da = {
	p: BigInt("0xffffffff00000001000000000000000000000000ffffffffffffffffffffffff"),
	n: BigInt("0xffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551"),
	h: BigInt(1),
	a: BigInt("0xffffffff00000001000000000000000000000000fffffffffffffffffffffffc"),
	b: BigInt("0x5ac635d8aa3a93e7b3ebbd55769886bc651d06b0cc53b0f63bce3c3e27d2604b"),
	Gx: BigInt("0x6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296"),
	Gy: BigInt("0x4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5")
}, fa = {
	p: BigInt("0xfffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffeffffffff0000000000000000ffffffff"),
	n: BigInt("0xffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f4372ddf581a0db248b0a77aecec196accc52973"),
	h: BigInt(1),
	a: BigInt("0xfffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffeffffffff0000000000000000fffffffc"),
	b: BigInt("0xb3312fa7e23ee7e4988e056be3f82d19181d9c6efe8141120314088f5013875ac656398d8a2ed19d2a85c8edd3ec2aef"),
	Gx: BigInt("0xaa87ca22be8b05378eb1c71ef320ad746e1d3b628ba79b9859f741e082542a385502f25dbf55296c3a545e3872760ab7"),
	Gy: BigInt("0x3617de4a96262c6f5d9e98bf9292dc29f8f41dbd289a147ce9da3113b5f0b8c00a60b1ce1d7e819d7a431d7c90ea0e5f")
}, pa = {
	p: BigInt("0x1ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"),
	n: BigInt("0x01fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffa51868783bf2f966b7fcc0148f709a5d03bb5c9b8899c47aebb6fb71e91386409"),
	h: BigInt(1),
	a: BigInt("0x1fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffc"),
	b: BigInt("0x0051953eb9618e1c9a1f929a21a0b68540eea2da725b99b315f3b8b489918ef109e156193951ec7e937b1652c0bd3bb1bf073573df883d2c34f1ef451fd46b503f00"),
	Gx: BigInt("0x00c6858e06b70404e9cd9e3ecb662395b4429c648139053fb521f828af606b4d3dbaa14b5e77efe75928fe1dc127a2ffa8de3348b3c1856a429bf97e7e31c2e5bd66"),
	Gy: BigInt("0x011839296a789a3bc0045c8a5fb42c7d1bd998f54449579b446817afbd17273e662c97ee72995ef42640c550b9013fad0761353c7086a272c24088be94769fd16650")
}, ma = Si(da.p), ha = Si(fa.p), ga = Si(pa.p), _a = ua({
	...da,
	Fp: ma,
	lowS: !1
}, jr);
ua({
	...fa,
	Fp: ha,
	lowS: !1
}, Nr), ua({
	...pa,
	Fp: ga,
	lowS: !1,
	allowedPrivateKeyLengths: [
		130,
		131,
		132
	]
}, Mr);
// node_modules/@noble/hashes/esm/hkdf.js
function va(e, t, n) {
	return jn(e), n === void 0 && (n = new Uint8Array(e.outputLen)), Fr(e, Kn(n), Kn(t));
}
var ya = /* @__PURE__ */ Uint8Array.from([0]), ba = /* @__PURE__ */ Uint8Array.of();
function xa(e, t, n, r = 32) {
	jn(e), kn(r);
	let i = e.outputLen;
	if (r > 255 * i) throw Error("Length should be <= 255*HashLen");
	let a = Math.ceil(r / i);
	n === void 0 && (n = ba);
	let o = new Uint8Array(a * i), s = Fr.create(e, t), c = s._cloneInto(), l = new Uint8Array(s.outputLen);
	for (let e = 0; e < a; e++) ya[0] = e + 1, c.update(e === 0 ? ba : l).update(n).update(ya).digestInto(l), o.set(l, i * e), s._cloneInto(c);
	return s.destroy(), c.destroy(), Pn(l, ya), o.slice(0, r);
}
var Sa = (e, t, n, r, i) => xa(e, va(e, t, n), r, i);
// node_modules/@noble/hashes/esm/pbkdf2.js
function Ca(e, t, n, r) {
	jn(e);
	let { c: i, dkLen: a, asyncTick: o } = Yn({
		dkLen: 32,
		asyncTick: 10
	}, r);
	if (kn(i), kn(a), kn(o), i < 1) throw Error("iterations (c) should be >= 1");
	let s = qn(t), c = qn(n), l = new Uint8Array(a), u = Fr.create(e, s);
	return {
		c: i,
		dkLen: a,
		asyncTick: o,
		DK: l,
		PRF: u,
		PRFSalt: u._cloneInto().update(c)
	};
}
function wa(e, t, n, r, i) {
	return e.destroy(), t.destroy(), r && r.destroy(), Pn(i), n;
}
async function Ta(e, t, n, r) {
	let { c: i, dkLen: a, asyncTick: o, DK: s, PRF: c, PRFSalt: l } = Ca(e, t, n, r), u, d = /* @__PURE__ */ new Uint8Array(4), f = Fn(d), p = new Uint8Array(c.outputLen);
	for (let e = 1, t = 0; t < a; e++, t += c.outputLen) {
		let n = s.subarray(t, t + c.outputLen);
		f.setInt32(0, e, !1), (u = l._cloneInto(u)).update(d).digestInto(p), n.set(p.subarray(0, n.length)), await Wn(i - 1, o, () => {
			c._cloneInto(u).update(p).digestInto(p);
			for (let e = 0; e < n.length; e++) n[e] ^= p[e];
		});
	}
	return wa(c, l, s, u, p);
}
U("RSF1"), U("RSV2"), U("RSE2");
var Ea = "restock-link-v2", Da = 6e5;
function Oa(e) {
	let t = "";
	for (let n = 0; n < e.length; n += 32768) t += String.fromCharCode(...e.subarray(n, n + 32768));
	return btoa(t).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}
function ka(e) {
	let t = e.trim().replace(/-/g, "+").replace(/_/g, "/").replace(/=+$/, "");
	if (!/^[A-Za-z0-9+/]*$/.test(t)) throw Error("not base64");
	let n = atob(t + "=".repeat((4 - t.length % 4) % 4)), r = new Uint8Array(n.length);
	for (let e = 0; e < n.length; e++) r[e] = n.charCodeAt(e);
	return r;
}
function Aa(e) {
	let t = new Uint8Array(e);
	return crypto.getRandomValues(t), t;
}
function ja(...e) {
	let t = new Uint8Array(e.reduce((e, t) => e + t.length, 0)), n = 0;
	for (let r of e) t.set(r, n), n += r.length;
	return t;
}
function Ma(e, t) {
	if (e.length < t.length) return !1;
	for (let n = 0; n < t.length; n++) if (e[n] !== t[n]) return !1;
	return !0;
}
async function Na(e, t, n = Da) {
	let r = await Pa(U(e.normalize("NFKC")), t, n);
	return {
		auth: r.slice(0, 32),
		vault: r.slice(32, 64)
	};
}
async function Pa(e, t, n) {
	let r = globalThis.crypto?.subtle;
	if (r && globalThis.isSecureContext !== !1) try {
		let i = await r.importKey("raw", e, "PBKDF2", !1, ["deriveBits"]);
		return new Uint8Array(await r.deriveBits({
			name: "PBKDF2",
			hash: "SHA-256",
			salt: t,
			iterations: n
		}, i, 512));
	} catch {}
	if (typeof Worker < "u" && typeof window < "u") try {
		return await Fa(e, t, n);
	} catch {}
	return Ta(jr, e, t, {
		c: n,
		dkLen: 64,
		asyncTick: 20
	});
}
function Fa(e, t, n) {
	return new Promise((r, i) => {
		let a = new Worker(new URL(
			/* @vite-ignore */
			"/assets/pbkdf2.worker-iwhFHPvI.js",
			"" + import.meta.url
		), { type: "module" });
		a.onmessage = (e) => {
			a.terminate(), e.data.out ? r(e.data.out) : i(Error(e.data.error ?? "pbkdf2 failed"));
		}, a.onerror = (e) => {
			a.terminate(), i(Error(e.message || "worker failed"));
		}, a.postMessage({
			pw: e,
			salt: t,
			rounds: n
		});
	});
}
var Ia = Uint8Array.from([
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
function La(e) {
	return ja(Ia, e.length === 65 ? e : _a.ProjectivePoint.fromHex(e).toRawBytes(!1));
}
function Ra(e) {
	if (e.length === Ia.length + 65 && Ma(e, Ia)) return e.slice(Ia.length);
	if (e.length === 65 || e.length === 33) return e;
	throw Error("not a P-256 public key");
}
function za() {
	let e = _a.utils.randomPrivateKey();
	return {
		priv: e,
		pub: La(_a.getPublicKey(e, !1))
	};
}
function Ba(e, t) {
	return Sa(jr, _a.getSharedSecret(e, Ra(t), !0).slice(1), void 0, U(Ea), 32);
}
var Va = U("RSK1"), Ha = U("RSB1"), Ua = "restock-backup-key-v1", Wa = (e) => Sa(jr, e, void 0, U(Ua), 32);
function Ga(e) {
	let t = za();
	return {
		pub: Oa(t.pub),
		sealed: Ka(e, t.priv)
	};
}
function Ka(e, t) {
	let n = Aa(12);
	return Oa(ja(Va, n, En(Wa(e), n, Va).encrypt(t)));
}
function qa(e, t) {
	let n = ka(t);
	if (!Ma(n, Va) || n.length < 64) throw Error("not a backup key");
	try {
		return En(Wa(e), n.subarray(4, 16), Va).decrypt(n.subarray(16));
	} catch {
		throw Error("That isn't the server's passphrase.");
	}
}
function Ja(e, t) {
	let n = Ia.length + 65;
	if (!Ma(t, Ha) || t.length < 4 + n + 12 + 16) throw Error("That isn't a phone's backup.");
	let r = t.subarray(4, 4 + n), i;
	try {
		i = En(Ba(e, r), t.subarray(4 + n, 4 + n + 12), Ha).decrypt(t.subarray(4 + n + 12));
	} catch {
		throw Error("That backup couldn't be opened with this household's backup key.");
	}
	let a = JSON.parse(ge(pe(i)));
	if (!a || a.format !== "restock-phone-backup" || typeof a.json != "string") throw Error("That isn't a phone's backup.");
	return a;
}
Uint8Array.from([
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
// src/lib/base64.ts
function Ya(e) {
	let t = "";
	for (let n = 0; n < e.length; n += 32768) t += String.fromCharCode(...e.subarray(n, n + 32768));
	return btoa(t);
}
// src/lib/backupLock.ts
var Xa = 6e5;
async function Za(e, t, n) {
	let r = await crypto.subtle.importKey("raw", new TextEncoder().encode(e.normalize("NFC")), "PBKDF2", !1, ["deriveKey"]);
	return crypto.subtle.deriveKey({
		name: "PBKDF2",
		hash: "SHA-256",
		salt: t,
		iterations: n
	}, r, {
		name: "AES-GCM",
		length: 256
	}, !1, ["encrypt", "decrypt"]);
}
async function Qa(e, t) {
	let n = crypto.getRandomValues(/* @__PURE__ */ new Uint8Array(16)), r = crypto.getRandomValues(/* @__PURE__ */ new Uint8Array(12)), i = await Za(t, n, Xa), a = new Uint8Array(await crypto.subtle.encrypt({
		name: "AES-GCM",
		iv: r
	}, i, new TextEncoder().encode(e))), o = {
		app: "restock",
		version: 2,
		locked: {
			v: 1,
			kdf: "PBKDF2-SHA256",
			iterations: Xa,
			salt: Ya(n),
			iv: Ya(r),
			data: Ya(a)
		}
	};
	return JSON.stringify(o);
}
new TextEncoder();
// src/server-mode/session.ts
var $a, eo = () => $a, to = {
	pantry: "Pantry, Baby, Pets, Shopping list",
	keg: "Bottle shop",
	pharmacy: "Chemist"
};
function no(e) {
	let t = e.shares;
	if (!t) return "Shares nothing yet";
	let n = (t.tabs ?? []).map((e) => to[e] ?? e);
	return t.receipts && n.push("receipts"), t.cards && n.push("loyalty cards"), n.length ? `Shares ${n.join(", ")}` : "Shares nothing";
}
var ro = (e) => e.label || e.name || "Phone";
function io(e) {
	if (!e) return "";
	let t = new Date(e);
	return Number.isNaN(t.getTime()) ? "" : t.toLocaleDateString("en-AU", {
		day: "numeric",
		month: "short"
	});
}
var $ = (e) => typeof e == "string" && e.length < 120 ? e : void 0, ao = (e) => {
	let t = $(e) ?? "";
	return t.startsWith("restock-sync-srv-") ? "the server's file" : t.startsWith("restock-sync-web-") ? "the web page's changes" : t.startsWith("restock-sync-") ? "its changes" : t.startsWith("archive/") ? "older prices" : t.startsWith("photos/") ? "a photo" : t.startsWith("keys/") ? "new keys" : "a file";
}, oo = {
	upload: (e) => `sent ${ao(e.file)}`,
	write: (e) => `sent ${ao(e.file)}`,
	fetch: (e) => `fetched ${ao(e.file)}`,
	delete: (e) => `deleted ${ao(e.file)}`,
	"changes-in": (e) => typeof e.changes == "number" ? `brought ${e.changes} change${e.changes === 1 ? "" : "s"}` : "brought changes",
	"phone-joined": (e) => e.how === "member" ? "joined through the household" : e.how === "bring" ? "brought its household onto the server" : "joined",
	"phone-upgraded": () => "moved to the server household",
	"phone-left": () => "left",
	"phone-removed": (e, t) => `removed ${$(e.name) ?? t(e.device) ?? "a phone"}`,
	"phone-renamed": (e) => `renamed a phone ${$(e.label) ?? ""}`.trim(),
	"phone-role": (e, t) => `made ${$(e.name) ?? t(e.device) ?? "a phone"} ${e.role === "admin" ? "an admin" : "a user"}`,
	"invite-made": (e) => $(e.label) ? `made a code to add ${$(e.label)}` : "made a code to add a phone",
	"signed-in": (e) => e.kind === "phone" ? "signed a browser in with a phone" : "signed in",
	login: () => "signed in",
	"login-failed": () => "a wrong passphrase was tried",
	"locked-out": () => "locked out after wrong tries",
	"browser-signed-out": () => "signed a browser out",
	"signed-out-everywhere": () => "signed out everywhere",
	"passphrase-changed": () => "changed the passphrase",
	"passphrase-change-refused": () => "was refused a new passphrase (not the current one)",
	"passphrase-reset": () => "the passphrase was reset",
	"set-up": (e) => `set up the server${$(e.name) ? ` as ${$(e.name)}` : ""}`,
	"house-made": (e) => `made the house${$(e.name) ? ` ${$(e.name)}` : ""}`,
	"handover-code": () => "made a handover code",
	"handover-done": () => "took the household over from the owner phone",
	"handover-refused": () => "couldn't take the household over (nothing changed)",
	"handover-rolled-back": () => "undid an unfinished handover (nothing changed)",
	"household-brought": () => "brought its household onto the server",
	"household-taken-back": () => "took the household back with the recovery key",
	"settings-changed": (e) => e.keepMonths === null ? "turned Auto delete off" : typeof e.keepMonths == "number" ? `set Auto delete to after ${e.keepMonths} months` : "changed the settings",
	pruned: () => "deleted data older than Auto delete keeps",
	"auto-delete-changed": (e) => e.months === null ? "turned Auto delete off" : typeof e.months == "number" ? `set Auto delete to after ${e.months} month${e.months === 1 ? "" : "s"}` : "changed Auto delete",
	"spending-added": (e) => `sent its earlier spending (${Number(e.added) || 0} purchase${Number(e.added) === 1 ? "" : "s"})`,
	"data-deleted": (e) => `deleted ${Array.isArray(e.kinds) ? co(e.kinds) : "data"}${typeof e.before == "string" ? ` from before ${io(e.before)}` : ""}`,
	"deleted-everything": () => "deleted everything on this server",
	"phones-asked-to-resend": () => "asked every phone to send all it has again",
	recounted: () => "recounted the charts and sizes",
	"data-exported": () => "downloaded an export of the data",
	"data-imported": () => "imported products and prices from a file",
	"data-import-stopped": () => "stopped an import (what went in stays)",
	"recovery-key-shown": () => "looked at the recovery key",
	"backup-downloaded": () => "downloaded an encrypted backup",
	"home-assistant-changed": (e) => e.enabled === !0 ? "turned Home Assistant on" : e.enabled === !1 ? "turned Home Assistant off" : "changed Home Assistant",
	"home-assistant-refused": () => "was refused running Home Assistant (the server runs it)",
	"web-sign-in-approved": () => "let a browser sign in",
	trashed: (e) => `moved ${ao(e.file)} to the trash (kept 30 days)`,
	"trash-emptied": () => "emptied files over 30 days old from the trash",
	"photo-kept": () => "let go of a photo another phone put on the server",
	"beta-on": () => "turned Extra shops and tabs on for the household",
	"beta-off": () => "turned Extra shops and tabs off for the household",
	merged: (e) => typeof e.changes == "number" ? `had ${e.changes} change${e.changes === 1 ? "" : "s"} merged` : typeof e.added == "number" ? `had ${e.added} older price${e.added === 1 ? "" : "s"} kept` : "had a file merged",
	"merge-failed": (e) => `couldn't merge a file${$(e.error) ? `: ${$(e.error)}` : ""}`,
	"merge-unreadable": () => "couldn't open a file (another key?)",
	compacted: () => "tidied old deletes",
	"home-assistant": (e) => `synced the shopping list with Home Assistant${typeof e.came == "number" ? ` (${e.came} in, ${e.went ?? 0} out)` : ""}`,
	"home-assistant-failed": (e) => `couldn't reach Home Assistant${$(e.message) ? `: ${$(e.message)}` : ""}`,
	"server-row-updated": () => "told the phones where it is"
}, so = {
	prices: "Price history",
	receipts: "Receipts and photos",
	stats: "Spending records",
	logs: "Activity and logs",
	backups: "Deleted files kept for 30 days"
}, co = (e) => e.filter((e) => typeof e == "string" && e in so).map((e) => so[e].toLowerCase()).join(", ") || "data";
function lo(e, t) {
	let n = e.device ?? e.by;
	if (!n) return e.who && e.who !== "Web page" ? e.who : e.who === "Web page" ? "A browser" : "The server";
	if (n.startsWith("srv-")) return "The server";
	if (n.startsWith("web")) return n === `web-${eo()?.webId}` ? "This browser" : "A browser";
	let r = t?.find((e) => e.device === n);
	return r ? ro(r) : e.who ?? "A removed phone";
}
function uo(e, t) {
	let n = e.detail && typeof e.detail == "object" ? e.detail : {}, r = (e) => {
		let n = t?.find((t) => t.device === e);
		return n ? ro(n) : void 0;
	}, i = oo[e.what];
	return i ? i(n, r) : e.what.replace(/[-_]/g, " ") + (typeof e.detail == "string" && e.detail.length < 160 ? ` · ${e.detail}` : "");
}
var fo = (e) => e.kind === "error" || /failed|refused|unreadable|locked/.test(e.what), po = "DELETE", mo = "DELETE EVERYTHING", ho = /* @__PURE__ */ new Set(/* @__PURE__ */ "phone-joined.phone-left.phone-removed.phone-renamed.phone-role.invite-made.browser-signed-out.signed-out-everywhere.web-sign-in-approved.passphrase-changed.passphrase-reset.handover-code.handover-done.settings-changed.auto-delete-changed.data-deleted.deleted-everything.data-exported.data-imported.recovery-key-shown.backup-downloaded.home-assistant-changed.trash-emptied.web-search-on.web-search-off.beta-on.beta-off".split(".")), go = (e) => ho.has(e.what);
export { W as IMPORT_LIMITS, G as ImportRefused, so as KIND_NAME, po as WORD, mo as WORD_ALL, Ke as XLSX_TYPE, Oa as b64u, vt as chunksOf, Na as derivePassphrase, Tt as doneLine, wt as dryRunLine, He as exportTables, Ge as fileBase, Ot as firstImport, kt as importReducer, go as isAdminAction, fo as isTrouble, Qa as lockBackup, Ga as newBackupKey, qa as openBackupKey, Ja as openPhoneBackup, Dt as problemLines, mt as readImport, Ka as sealBackupKey, no as sharesText, At as stoppedLine, ka as unb64, uo as whatOf, lo as whoOf, We as withoutCostco, Be as xlsxOf };
