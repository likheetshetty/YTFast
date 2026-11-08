// A small converter for the part of Better Lyrics' rics language that
// Glassy Blur's theme uses (variables, maps, @if/@else, one mixin, nesting,
// #{} and a few functions). It follows the rules of rics 0.3.22 as read in
// its source; on 9 November 2026 its output for glassy-blur/style.rics was
// the real compiler's to the rule (627, in the same order, compared in a
// browser tab of their own). Paste it into a page with the browser's
// JavaScript tool and call `ricsLite(text)` on a theme fetched from
// raw.githubusercontent.com; put what it returns in a <style>
// (docs/look/better-lyrics-themes.md). Check a new theme against the real
// compiler before trusting it.
window.ricsLite = function ricsLite(src) {
  const NAMED = { black: [0, 0, 0], white: [255, 255, 255], red: [255, 0, 0], green: [0, 128, 0], blue: [0, 0, 255], yellow: [255, 255, 0], cyan: [0, 255, 255], magenta: [255, 0, 255], gray: [128, 128, 128], grey: [128, 128, 128], silver: [192, 192, 192], maroon: [128, 0, 0], olive: [128, 128, 0], lime: [0, 255, 0], aqua: [0, 255, 255], teal: [0, 128, 128], navy: [0, 0, 128], fuchsia: [255, 0, 255], purple: [128, 0, 128], orange: [255, 165, 0], pink: [255, 192, 203], brown: [165, 42, 42], transparent: [0, 0, 0] };
  const hx = (n) => { const t = Math.round(Math.max(0, Math.min(255, n))).toString(16); return t.length === 1 ? '0' + t : t; };
  const rnd = (v, d) => { const s = [1, 10, 100, 1000][d]; return Math.round(v * s) / s; };

  function color(s) {
    const t = s.trim().toLowerCase();
    if (NAMED[t]) { const c = NAMED[t]; return { t: 'color', r: c[0], g: c[1], b: c[2], a: t === 'transparent' ? 0 : 1, f: 'hex', o: t }; }
    let m = t.match(/^#([0-9a-f]{3,8})$/i);
    if (m) {
      const h = m[1]; let r, g, b, a = 1;
      if (h.length === 3 || h.length === 4) { r = parseInt(h[0] + h[0], 16); g = parseInt(h[1] + h[1], 16); b = parseInt(h[2] + h[2], 16); if (h.length === 4) a = parseInt(h[3] + h[3], 16) / 255; }
      else if (h.length === 6 || h.length === 8) { r = parseInt(h.slice(0, 2), 16); g = parseInt(h.slice(2, 4), 16); b = parseInt(h.slice(4, 6), 16); if (h.length === 8) a = parseInt(h.slice(6, 8), 16) / 255; }
      else return null;
      return { t: 'color', r, g, b, a, f: 'hex' };
    }
    m = t.match(/^rgba?\s*\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*(?:,\s*([\d.]+))?\s*\)$/);
    if (m) return { t: 'color', r: +m[1], g: +m[2], b: +m[3], a: m[4] ? parseFloat(m[4]) : 1, f: 'rgb' };
    return null;
  }

  function str(v) {
    switch (v.t) {
      case 'num': { if (Number.isInteger(v.v)) return `${v.v}${v.u}`; const r = Math.round(v.v * 1e6) / 1e6; const s = r.toString(); return s.includes('e') || s.includes('E') ? `${r.toFixed(10).replace(/\.?0+$/, '')}${v.u}` : `${r}${v.u}`; }
      case 'str': return v.q ? `"${v.v}"` : v.v;
      case 'color': {
        if (v.o) return v.o;
        if (v.f === 'rgb') return v.a === 1 ? `rgb(${Math.round(v.r)}, ${Math.round(v.g)}, ${Math.round(v.b)})` : `rgba(${Math.round(v.r)}, ${Math.round(v.g)}, ${Math.round(v.b)}, ${rnd(v.a, 2)})`;
        return v.a === 1 ? `#${hx(v.r)}${hx(v.g)}${hx(v.b)}` : `rgba(${Math.round(v.r)}, ${Math.round(v.g)}, ${Math.round(v.b)}, ${rnd(v.a, 2)})`;
      }
      case 'bool': return v.v ? 'true' : 'false';
      case 'list': return v.vals.map(str).join(v.sep === ',' ? ', ' : ' ');
      case 'map': { const p = []; v.m.forEach((x, k) => p.push(`${k}: ${str(x)}`)); return `(${p.join(', ')})`; }
      case 'null': return 'null';
    }
  }

  // Splitting at the top level (outside quotes and brackets), as rics does.
  function topIndex(e, ch) { let q = null; for (let i = 0; i < e.length; i++) { const n = e[i]; if (q) { if (n === q && e[i - 1] !== '\\') q = null; continue; } if (n === '"' || n === "'") { q = n; continue; } if (n === ch) return i; } return -1; }
  function hasTopComma(e) { let d = 0, q = null; for (let i = 0; i < e.length; i++) { const n = e[i]; if (q) { if (n === q && e[i - 1] !== '\\') q = null; continue; } if (n === '"' || n === "'") { q = n; continue; } if ('([{'.includes(n)) { d++; continue; } if (')]}'.includes(n)) { d--; continue; } if (d === 0 && n === ',') return true; } return false; }
  function splitTop(e, sep) { const out = []; let cur = '', d = 0, q = null; for (let r = 0; r < e.length; r++) { const o = e[r]; if (q) { cur += o; if (o === q && e[r - 1] !== '\\') q = null; continue; } if (o === '"' || o === "'") { q = o; cur += o; continue; } if ('([{'.includes(o)) { d++; cur += o; continue; } if (')]}'.includes(o)) { d--; cur += o; continue; } if (d === 0 && o === sep[0]) { if ((sep === ' ' && cur.trim()) || sep === ',') { out.push(cur); cur = ''; } else cur += o; continue; } cur += o; } if (cur.trim()) out.push(cur); return out; }
  function splitOp(e, op) { const out = []; let cur = '', d = 0, q = null, r = 0; while (r < e.length) { const o = e[r]; if (q) { cur += o; if (o === q && e[r - 1] !== '\\') q = null; r++; continue; } if (o === '"' || o === "'") { q = o; cur += o; r++; continue; } if ('([{'.includes(o)) { d++; cur += o; r++; continue; } if (')]}'.includes(o)) { d--; cur += o; r++; continue; } if (d === 0 && e.slice(r, r + op.length) === op) { out.push(cur); cur = ''; r += op.length; continue; } cur += o; r++; } if (cur) out.push(cur); return out; }
  function closeParen(e, from) { let d = 0, q = null; for (let n = from; n < e.length; n++) { const a = e[n]; if (q) { if (a === q && e[n - 1] !== '\\') q = null; continue; } if (a === '"' || a === "'") { q = a; continue; } if (a === '(') d++; else if (a === ')' && (d--, d === 0)) return n; } return -1; }

  function lit(s) {
    const t = s.trim();
    if (t === '' || t === 'null') return { t: 'null' };
    if (t === 'true') return { t: 'bool', v: true };
    if (t === 'false') return { t: 'bool', v: false };
    const c = color(t); if (c) return c;
    const m = t.match(/^(-?\d*\.?\d+(?:e[+-]?\d+)?)([\w%]*)$/i); if (m) return { t: 'num', v: parseFloat(m[1]), u: m[2] || '' };
    if ((t.startsWith('"') && t.endsWith('"')) || (t.startsWith("'") && t.endsWith("'"))) return { t: 'str', v: t.slice(1, -1), q: true };
    if (t.startsWith('(') && t.endsWith(')')) { const inner = t.slice(1, -1).trim(); return topIndex(inner, ':') > 0 ? map(t) : list(t); }
    return hasTopComma(t) ? list(t) : { t: 'str', v: t, q: false };
  }
  function list(e) { let t = e.trim(); if (t.startsWith('(') && t.endsWith(')')) t = t.slice(1, -1).trim(); const sep = t.includes(',') ? ',' : ' '; return { t: 'list', vals: splitTop(t, sep).map((n) => lit(n.trim())), sep }; }
  function map(e) { const t = e.trim(); const m = new Map(); for (const a of splitTop(t.slice(1, -1).trim(), ',')) { const r = topIndex(a, ':'); if (r === -1) continue; m.set(a.slice(0, r).trim(), lit(a.slice(r + 1).trim())); } return { t: 'map', m }; }
  const truthy = (e) => { switch (e.t) { case 'null': return false; case 'bool': return e.v; case 'str': return e.v !== ''; case 'num': return e.v !== 0; case 'list': return e.vals.length > 0; case 'map': return e.m.size > 0; case 'color': return true; } };
  function same(e, t) { if (e.t !== t.t) return false; switch (e.t) { case 'num': return e.v === t.v && e.u === t.u; case 'str': return e.v === t.v; case 'bool': return e.v === t.v; case 'color': return e.r === t.r && e.g === t.g && e.b === t.b && e.a === t.a; case 'null': return true; case 'list': return e.vals.length === t.vals.length && e.vals.every((a, i) => same(a, t.vals[i])); case 'map': if (e.m.size !== t.m.size) return false; for (const [k, v] of e.m) { const o = t.m.get(k); if (!o || !same(v, o)) return false; } return true; } }
  function compare(e, t, op) { if (op === '==' || op === '!=') { const i = same(e, t); return op === '==' ? i : !i; } if (e.t === 'num' && t.t === 'num') { const i = e.v, n = t.v; switch (op) { case '<': return i < n; case '>': return i > n; case '<=': return i <= n; case '>=': return i >= n; } } if (e.t === 'str' && t.t === 'str') switch (op) { case '<': return e.v < t.v; case '>': return e.v > t.v; case '<=': return e.v <= t.v; case '>=': return e.v >= t.v; } return false; }
  const num = (e, d = 0) => { if (e.t === 'num') return e.v; if (e.t === 'str') { const s = parseFloat(e.v); return isNaN(s) ? d : s; } return d; };
  const asColor = (e) => e.t === 'color' ? e : e.t === 'str' ? color(e.v) : null;
  const bare = (e) => str(e).replace(/^["']|["']$/g, '');
  function toHsl(r, g, b) { r /= 255; g /= 255; b /= 255; const i = Math.max(r, g, b), n = Math.min(r, g, b), a = (i + n) / 2; let h = 0, s = 0; if (i !== n) { const u = i - n; s = a > 0.5 ? u / (2 - i - n) : u / (i + n); switch (i) { case r: h = ((g - b) / u + (g < b ? 6 : 0)) * 60; break; case g: h = ((b - r) / u + 2) * 60; break; case b: h = ((r - g) / u + 4) * 60; break; } } return [h, s * 100, a * 100]; }
  function fromHsl(e, t, s) { e = ((e % 360) + 360) % 360; t = Math.max(0, Math.min(100, t)) / 100; s = Math.max(0, Math.min(100, s)) / 100; const i = (1 - Math.abs(2 * s - 1)) * t, n = i * (1 - Math.abs(((e / 60) % 2) - 1)), a = s - i / 2; let r = 0, o = 0, u = 0; if (e < 60) { r = i; o = n; } else if (e < 120) { r = n; o = i; } else if (e < 180) { o = i; u = n; } else if (e < 240) { o = n; u = i; } else if (e < 300) { r = n; u = i; } else { r = i; u = n; } return [Math.round((r + a) * 255), Math.round((o + a) * 255), Math.round((u + a) * 255)]; }
  const light = (e, t, down) => { const [i, n, a] = toHsl(e.r, e.g, e.b); const [o, u, l] = fromHsl(i, n, down ? Math.max(0, a - t) : Math.min(100, a + t)); return { t: 'color', r: o, g: u, b: l, a: e.a, f: e.f }; };
  const sat = (e, t, down) => { const [i, n, a] = toHsl(e.r, e.g, e.b); const [o, u, l] = fromHsl(i, down ? Math.max(0, n - t) : Math.min(100, n + t), a); return { t: 'color', r: o, g: u, b: l, a: e.a, f: e.f }; };
  const FN = {
    lighten(e) { const t = asColor(e[0]), s = num(e[1], 10); return t ? light(t, s) : e[0]; },
    darken(e) { const t = asColor(e[0]), s = num(e[1], 10); return t ? light(t, s, true) : e[0]; },
    saturate(e) { const t = asColor(e[0]), s = num(e[1], 10); return t ? sat(t, s) : e[0]; },
    desaturate(e) { const t = asColor(e[0]), s = num(e[1], 10); return t ? sat(t, s, true) : e[0]; },
    rgba(e) { if (e.length === 2) { const a = asColor(e[0]), r = num(e[1], 1); return a ? { t: 'color', r: a.r, g: a.g, b: a.b, a: r, f: a.f } : e[0]; } return { t: 'color', r: Math.round(num(e[0], 0)), g: Math.round(num(e[1], 0)), b: Math.round(num(e[2], 0)), a: e[3] ? num(e[3], 1) : 1, f: 'rgb' }; },
    rgb(e) { return { t: 'color', r: Math.round(num(e[0], 0)), g: Math.round(num(e[1], 0)), b: Math.round(num(e[2], 0)), a: 1, f: 'rgb' }; },
    mix(e) { const t = asColor(e[0]), s = asColor(e[1]), i = e[2] ? num(e[2], 50) / 100 : 0.5; if (!t || !s) return e[0]; const n = i * 2 - 1, a = t.a - s.a, r = ((n * a === -1 ? n : (n + a) / (1 + n * a)) + 1) / 2, o = 1 - r; return { t: 'color', r: Math.round(t.r * r + s.r * o), g: Math.round(t.g * r + s.g * o), b: Math.round(t.b * r + s.b * o), a: t.a * i + s.a * (1 - i), f: t.f }; },
    alpha(e) { return { t: 'num', v: asColor(e[0])?.a ?? 1, u: '' }; },
    opacity(e) { return { t: 'num', v: asColor(e[0])?.a ?? 1, u: '' }; },
    complement(e) { const t = asColor(e[0]); if (!t) return e[0]; const [s, i, n] = toHsl(t.r, t.g, t.b); const [a, r, o] = fromHsl(s + 180, i, n); return { t: 'color', r: a, g: r, b: o, a: t.a, f: t.f }; },
    invert(e) { const t = asColor(e[0]); return t ? { t: 'color', r: 255 - t.r, g: 255 - t.g, b: 255 - t.b, a: t.a, f: t.f } : e[0]; },
    grayscale(e) { const t = asColor(e[0]); return t ? sat(t, 100, true) : e[0]; },
    percentage(e) { return { t: 'num', v: num(e[0], 0) * 100, u: '%' }; },
    round(e) { return { t: 'num', v: Math.round(num(e[0], 0)), u: e[0].t === 'num' ? e[0].u : '' }; },
    ceil(e) { return { t: 'num', v: Math.ceil(num(e[0], 0)), u: e[0].t === 'num' ? e[0].u : '' }; },
    floor(e) { return { t: 'num', v: Math.floor(num(e[0], 0)), u: e[0].t === 'num' ? e[0].u : '' }; },
    abs(e) { return { t: 'num', v: Math.abs(num(e[0], 0)), u: e[0].t === 'num' ? e[0].u : '' }; },
    min(e) { const t = e.map((n) => num(n, Infinity)), s = t.indexOf(Math.min(...t)); return { t: 'num', v: Math.min(...t), u: e[s]?.t === 'num' ? e[s].u : '' }; },
    max(e) { const t = e.map((n) => num(n, -Infinity)), s = t.indexOf(Math.max(...t)); return { t: 'num', v: Math.max(...t), u: e[s]?.t === 'num' ? e[s].u : '' }; },
    length(e) { const t = e[0]; return { t: 'num', v: t.t === 'list' ? t.vals.length : t.t === 'map' ? t.m.size : 1, u: '' }; },
    nth(e) { const t = e[0]; let s = Math.floor(num(e[1], 1)); if (t.t === 'list') { if (s < 0) s = t.vals.length + s + 1; if (s >= 1 && s <= t.vals.length) return t.vals[s - 1]; } return { t: 'null' }; },
    'map-get'(e) { const t = e[0], s = bare(e[1]); return t.t === 'map' ? t.m.get(s) || { t: 'null' } : { t: 'null' }; },
    'map-has-key'(e) { const t = e[0], s = bare(e[1]); return t.t === 'map' ? { t: 'bool', v: t.m.has(s) } : { t: 'bool', v: false }; },
    quote(e) { return { t: 'str', v: bare(e[0]), q: true }; },
    unquote(e) { return { t: 'str', v: bare(e[0]), q: false }; },
    if(e) { const t = e[0], s = e[1], i = e[2] || { t: 'null' }; return (t.t === 'bool' ? t.v : t.t !== 'null') ? s : i; },
  };

  // Units and arithmetic, for values that look like sums.
  const UNITS = { px: { px: 1, em: 1 / 16, rem: 1 / 16, pt: 0.75 }, em: { px: 16, em: 1, rem: 1 }, rem: { px: 16, rem: 1, em: 1 }, '%': { '%': 1 }, s: { s: 1, ms: 1e3 }, ms: { ms: 1, s: 0.001 }, deg: { deg: 1 } };
  const conv = (v, from, to) => { if (from === to || !from || !to) return v; const i = UNITS[from]; return i && i[to] !== undefined ? v * i[to] : null; };
  function arith(e, t, op) {
    if (op === '+' && (e.t === 'str' || t.t === 'str')) return { t: 'str', v: (e.t === 'str' ? e.v : str(e)) + (t.t === 'str' ? t.v : str(t)), q: false };
    if (e.t === 'num' && t.t === 'num') { let i = t.v, n = e.u || t.u; if (e.u && t.u && e.u !== t.u) { const r = conv(t.v, t.u, e.u); if (r !== null) i = r; n = e.u; } let a; switch (op) { case '+': a = e.v + i; break; case '-': a = e.v - i; break; case '*': a = e.v * i; if (e.u && t.u) n = e.u; break; case '/': if (i === 0) throw new Error('DIVISION_BY_ZERO'); a = e.v / i; if (e.u === t.u) n = ''; break; case '%': if (i === 0) throw new Error('DIVISION_BY_ZERO'); a = e.v % i; break; } return { t: 'num', v: a, u: n }; }
    if (e.t === 'color' && t.t === 'num' && op === '*') return { t: 'color', r: Math.round(e.r * t.v), g: Math.round(e.g * t.v), b: Math.round(e.b * t.v), a: e.a };
    throw new Error(`TYPE_ERROR ${op} on ${e.t} and ${t.t}`);
  }
  function sum(r) { let d = 0, q = null; for (let h = r.length - 1; h >= 0; h--) { const f = r[h]; if (q) { if (f === q && r[h - 1] !== '\\') q = null; continue; } if (f === '"' || f === "'") { q = f; continue; } if (')]}'.includes(f)) { d++; continue; } if ('([{'.includes(f)) { d--; continue; } if (d === 0 && (f === '+' || f === '-')) { if (h === 0) continue; const m = r[h - 1]; if (m === 'e' || m === 'E') continue; if (f === '-') { if (!/\s/.test(m) && !(m === ')' || m === ']' || m === '}')) continue; const nx = r[h + 1]; if (nx && /[a-zA-Z]/.test(nx)) continue; } const p = r.slice(0, h).trim(), k = r.slice(h + 1).trim(); if (p && k) return arith(ev(p), ev(k), f); } } return product(r); }
  function product(r) { let d = 0, q = null; for (let h = r.length - 1; h >= 0; h--) { const f = r[h]; if (q) { if (f === q && r[h - 1] !== '\\') q = null; continue; } if (f === '"' || f === "'") { q = f; continue; } if (')]}'.includes(f)) { d++; continue; } if ('([{'.includes(f)) { d--; continue; } if (d === 0 && (f === '*' || f === '/' || f === '%')) { const m = r.slice(0, h).trim(), p = r.slice(h + 1).trim(); if (m && p) return arith(ev(m), ev(p), f); } } if (r.startsWith('(') && r.endsWith(')')) { const h = r.slice(1, -1).trim(); return h ? (hasTopComma(h) || topIndex(h, ':') > 0 ? lit(r) : ev(h)) : { t: 'list', vals: [], sep: ' ' }; } return null; }

  let scope = {};
  const NATIVE_EV = /^(url|var|calc|clamp|attr|env|linear-gradient|radial-gradient|conic-gradient|repeating-linear-gradient|repeating-radial-gradient|color|hwb|lab|lch|oklab|oklch)$/i;
  function ev(expr) {
    const l = expr.trim();
    if (!l) return { t: 'null' };
    if (l.startsWith('$')) { const p = l.split(/[^$\w-]/)[0]; const d = scope[p]; if (!d) return { t: 'str', v: l, q: false }; if (p === l) return d; }
    const c = l.match(/^([\w-]+)\s*\(/);
    if (c) {
      const p = c[1], d = p.length, k = closeParen(l, d);
      if (k !== -1) {
        if (NATIVE_EV.test(p) && !FN[p]) return { t: 'str', v: l, q: false };
        const args = splitTop(l.slice(d + 1, k), ',').map((h) => ev(h.trim()));
        if (FN[p]) return FN[p](args);
        return { t: 'str', v: l, q: false };
      }
    }
    const ors = splitOp(l, ' or '); if (ors.length > 1) { for (const p of ors) if (truthy(ev(p))) return { t: 'bool', v: true }; return { t: 'bool', v: false }; }
    const ands = splitOp(l, ' and '); if (ands.length > 1) { for (const p of ands) if (!truthy(ev(p))) return { t: 'bool', v: false }; return { t: 'bool', v: true }; }
    for (const op of ['==', '!=', '>=', '<=', '>', '<']) { const parts = splitOp(l, op); if (parts.length === 2) return { t: 'bool', v: compare(ev(parts[0]), ev(parts[1]), op) }; }
    if (l.startsWith('not ') || l.startsWith('not(')) return { t: 'bool', v: !truthy(ev(l.slice(4))) };
    const m = sum(l); if (m) return m;
    if (l.includes(' ') && l.includes('$')) { const p = splitTop(l, ' '); if (p.length > 1) return { t: 'list', vals: p.map((k) => ev(k.trim())), sep: ' ' }; }
    return lit(l);
  }

  function interpolate(t) { let s = '', i = 0; while (i < t.length) { if (t[i] === '#' && t[i + 1] === '{') { let n = 1, a = i + 2; while (a < t.length && n > 0) { if (t[a] === '{') n++; if (t[a] === '}') n--; a++; } const o = ev(t.slice(i + 2, a - 1)); s += o.t === 'str' ? o.v : str(o); i = a; } else { s += t[i]; i++; } } return s; }
  const SKIP = /^(url|var|calc|min|max|clamp|attr|env|linear-gradient|radial-gradient|conic-gradient|repeating-linear-gradient|repeating-radial-gradient|color|hwb|lab|lch|oklab|oklch|rgb|rgba|hsl|hsla)$/i;
  const EVAL = /^(darken|lighten|saturate|desaturate|adjust-hue|rgba|mix|complement|invert|grayscale|red|green|blue|alpha|opacity|hue|saturation|lightness|round|ceil|floor|abs|min|max|percentage|length|nth|index|map-get|map-has-key|type-of|unit|unitless|quote|unquote|str-length|str-slice|str-index|to-upper-case|to-lower-case|if)$/i;
  function calls(t) {
    let n = t, again = true, r = 0;
    while (again && r < 100) {
      again = false; r++;
      n = n.replace(/([a-zA-Z_][\w-]*)\s*\(([^()]*(?:\([^()]*\)[^()]*)*)\)/g, (l, c, h) => {
        if (SKIP.test(c) && !EVAL.test(c)) return l;
        if (EVAL.test(c)) { try { const p = ev(l); if (p.t !== 'null') { again = true; return str(p); } } catch (e) { /* rics ignores a failed call */ } }
        if (!EVAL.test(c)) { const p = calls(h); if (p !== h) { again = true; return `${c}(${p})`; } }
        return l;
      });
    }
    return n;
  }
  const vars = (t) => t.replace(/\$[\w-]+/g, (s) => { const n = scope[s]; return n ? str(n) : s; });
  function looksLikeMath(t) { if (/^(calc|var|min|max|clamp)\s*\(/i.test(t.trim())) return false; const s = /\$/.test(t); if (t.includes('/') && !s && !/\s\/\s/.test(t) && !/\s[+\-*%]\s/.test(t)) return false; const i = /\s[+\-*/%]\s/.test(t), n = s && /[+\-*/%]/.test(t); return (i || n) && (/\d/.test(t) || s); }
  const FUNC_BEFORE = /(?:calc|var|min|max|clamp|url|rgb|rgba|hsl|hsla|hwb|lab|lch|oklab|oklch|color|linear-gradient|radial-gradient|conic-gradient|attr|translateX|translateY|translateZ|translate|translate3d|rotateX|rotateY|rotateZ|rotate|rotate3d|scaleX|scaleY|scaleZ|scale|scale3d|skewX|skewY|skew|perspective|matrix|matrix3d|cubic-bezier|steps|drop-shadow|blur|brightness|contrast|grayscale|hue-rotate|invert|opacity|saturate|sepia|path|polygon|circle|ellipse|inset|rect|image-set|element|paint|cross-fade|image|symbols|counter|counters|format|local|annotation|stylistic|ornaments|styleset|character-variant|swash|leader|target-counter|target-counters|target-text)\s*$/i;
  function math(t) { if (looksLikeMath(t) && !t.includes('(')) return str(ev(t)); return t.replace(/\(([^()]+)\)/g, (s, i, n) => { if (FUNC_BEFORE.test(t.slice(0, n))) return s; if (looksLikeMath(i)) return str(ev(i)); return s; }); }
  const value = (v) => math(vars(calls(interpolate(v))));

  // Comments: /* */ always; // only after white space, as rics reads them.
  function uncomment(s) { let out = '', i = 0, q = null; while (i < s.length) { const c = s[i]; if (q) { out += c; if (c === q && s[i - 1] !== '\\') q = null; i++; continue; } if (c === '"' || c === "'") { q = c; out += c; i++; continue; } if (c === '/' && s[i + 1] === '*') { const j = s.indexOf('*/', i + 2); i = j < 0 ? s.length : j + 2; continue; } if (c === '/' && s[i + 1] === '/') { const prev = out.length ? out[out.length - 1] : ''; if (prev === '' || /\s/.test(prev)) { const j = s.indexOf('\n', i); i = j < 0 ? s.length : j; continue; } } out += c; i++; } return out; }

  // Statements and blocks of one level.
  function split(body) {
    const items = []; let i = 0, start = 0, q = null, paren = 0;
    while (i < body.length) {
      const c = body[i];
      if (q) { if (c === q && body[i - 1] !== '\\') q = null; i++; continue; }
      if (c === '"' || c === "'") { q = c; i++; continue; }
      if (c === '#' && body[i + 1] === '{') { let d = 1, j = i + 2; while (j < body.length && d > 0) { if (body[j] === '{') d++; else if (body[j] === '}') d--; j++; } i = j; continue; }
      if (c === '(' || c === '[') { paren++; i++; continue; }
      if (c === ')' || c === ']') { paren--; i++; continue; }
      if (c === ';' && paren === 0) { const t = body.slice(start, i).trim(); if (t) items.push({ kind: 'stmt', text: t }); start = i + 1; i++; continue; }
      if (c === '{' && paren === 0) {
        let d = 1, j = i + 1, qq = null;
        while (j < body.length && d > 0) { const cj = body[j]; if (qq) { if (cj === qq && body[j - 1] !== '\\') qq = null; j++; continue; } if (cj === '"' || cj === "'") { qq = cj; j++; continue; } if (cj === '{') d++; else if (cj === '}') d--; j++; }
        items.push({ kind: 'block', prelude: body.slice(start, i).trim(), body: body.slice(i + 1, j - 1) });
        start = j; i = j; continue;
      }
      i++;
    }
    const t = body.slice(start).trim(); if (t) items.push({ kind: 'stmt', text: t });
    return items;
  }
  function selectors(prelude, parents) {
    const own = splitTop(prelude, ',').map((s) => s.trim()).filter(Boolean);
    if (!parents) return own;
    const res = []; for (const p of parents) for (const c of own) res.push(c.includes('&') ? c.replace(/&/g, p) : `${p} ${c}`); return res;
  }
  const mixins = {};
  const rule = (sels, decls) => `${sels.join(', ')} {\n  ${decls.join(';\n  ')};\n}`;
  function run(items, sels) {
    const decls = [], nested = [];
    for (let idx = 0; idx < items.length; idx++) {
      const it = items[idx];
      if (it.kind === 'stmt') {
        const t = it.text;
        if (t.startsWith('$')) { const k = t.indexOf(':'); scope[t.slice(0, k).trim()] = ev(t.slice(k + 1).trim()); continue; }
        if (t.startsWith('@include')) {
          const m = t.match(/^@include\s+([\w-]+)\s*(?:\(([\s\S]*)\))?\s*$/); const mx = mixins[m[1]];
          const args = m[2] ? splitTop(m[2], ',').map((a) => a.trim()) : [];
          const saved = scope; scope = Object.create(saved);
          mx.params.forEach((p, i) => { scope[p.name] = ev(args[i] || p.def || ''); });
          const r = run(split(mx.body), sels); scope = saved; decls.push(...r.decls); nested.push(...r.nested); continue;
        }
        if (t.startsWith('@')) { nested.push(`${vars(interpolate(t))};`); continue; }
        const k = topIndex(t, ':');
        if (k > 0 && sels) decls.push(`${interpolate(t.slice(0, k).trim())}: ${value(t.slice(k + 1).trim())}`);
        continue;
      }
      const pre = it.prelude;
      if (pre.startsWith('@if')) {
        const chain = [{ cond: pre.slice(3).trim(), body: it.body }];
        while (items[idx + 1] && items[idx + 1].kind === 'block' && items[idx + 1].prelude.startsWith('@else')) {
          idx++; const p2 = items[idx].prelude.slice(5).trim();
          if (p2.startsWith('if')) chain.push({ cond: p2.slice(2).trim(), body: items[idx].body }); else { chain.push({ cond: null, body: items[idx].body }); break; }
        }
        for (const c of chain) if (c.cond === null || truthy(ev(c.cond))) { const r = run(split(c.body), sels); decls.push(...r.decls); nested.push(...r.nested); break; }
        continue;
      }
      if (pre.startsWith('@mixin')) { const m = pre.match(/^@mixin\s+([\w-]+)\s*(?:\(([\s\S]*)\))?/); const params = m[2] ? splitTop(m[2], ',').map((p) => { const [n, d] = p.split(':'); return { name: n.trim(), def: d ? d.trim() : null }; }) : []; mixins[m[1]] = { params, body: it.body }; continue; }
      if (/^@(media|supports|container)\b/.test(pre)) {
        const at = pre.split(/\s/)[0], cond = vars(interpolate(pre.slice(at.length).trim()));
        const r = run(split(it.body), sels); const inner = [];
        if (r.decls.length && sels) inner.push(rule(sels, r.decls));
        inner.push(...r.nested);
        if (inner.length) nested.push(`${at} ${cond} {\n${inner.join('\n\n')}\n}`);
        continue;
      }
      if (/^@(-webkit-)?keyframes\b/.test(pre)) { const frames = split(it.body).filter((f) => f.kind === 'block').map((f) => { const r = run(split(f.body), ['x']); return `${f.prelude} { ${r.decls.join('; ')}; }`; }); nested.push(`${vars(interpolate(pre))} {\n${frames.join('\n')}\n}`); continue; }
      if (/^@(font-face|page|property|counter-style)\b/.test(pre)) { const r = run(split(it.body), ['x']); nested.push(`${vars(interpolate(pre))} {\n  ${r.decls.join(';\n  ')};\n}`); continue; }
      const s = selectors(interpolate(pre), sels);
      const r = run(split(it.body), s);
      if (r.decls.length) nested.push(rule(s, r.decls));
      nested.push(...r.nested);
    }
    return { decls, nested };
  }
  return run(split(uncomment(src)), null).nested.join('\n\n');
};
