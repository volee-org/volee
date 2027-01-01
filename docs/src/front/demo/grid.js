/* A terminal screen as text: a grid of cells, drawn as one line of HTML per row.
   Colours are names, resolved with the palette of the theme (Mocha or Latte). */
export const PALETTES = {
  dark: { text: 'cdd6f4', dim: '9399b2', faint: '585b70', lavender: 'b4befe', mauve: 'cba6f7', red: 'f38b' + 'a8', green: 'a6e3a1', blue: '89B4FA', peach: 'fab387', yellow: 'f9e2af', base: '1e1e2e', teal: '94e2d5', pink: 'f5c2e7', sky: '89dceb', maroon: 'eba0ac' },
  light: { text: '4c4f69', dim: '6c6f85', faint: 'acb0be', lavender: '7287fd', mauve: '8839ef', red: 'd20f39', green: '40a02b', blue: '1e66f5', peach: 'fe640b', yellow: 'df8e1d', base: 'eff1f5', teal: '179299', pink: 'ea76cb', sky: '04a5e5', maroon: 'e64553' },
};
const rgb = h => [0, 2, 4].map(i => parseInt(h.slice(i, i + 2), 16));
const hex = c => c.map(v => Math.round(v).toString(16).padStart(2, '0')).join('');
export const blend = (a, b, t) => { const x = rgb(a), y = rgb(b); return hex(x.map((v, i) => v + (y[i] - v) * t)); };
const lum = h => { const [r, g, b] = rgb(h).map(v => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };
const contrast = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + .05) / (Math.min(x, y) + .05); };
/* The light colours of the program are too pale for small text on a web page:
   each one goes darker until it reads at 4.6 on the ground of the cursor line. */
for (const p of Object.values(PALETTES)) {
  /* The grounds of the birds and of their two letters, from the colours as they are. */
  for (const k of ['mauve', 'green', 'peach', 'sky', 'pink', 'lavender', 'yellow', 'teal']) { p['tile-' + k] = blend(p.base, p[k], .25); p['nest-' + k] = blend(p.base, p[k], .38); }
  const ground = blend(p.base, p.text, .1), ink = lum(p.base) > .5 ? '11111b' : 'ffffff';
  p.frame = p.faint;
  /* The grounds of a diff: a changed line goes 18% toward green or red, its changed words 42%. */
  for (const [k, c] of [['more', p.green], ['less', p.red]]) { p[k + '-line'] = blend(p.base, c, .18); p[k + '-word'] = blend(p.base, c, .42); }
  for (const k in p) if (!['base', 'faint', 'frame'].includes(k) && !k.includes('-')) for (let i = 0; i < 40 && contrast(p[k], ground) < 4.6; i++) p[k] = blend(p[k], ink, .05);
  p.low = blend(p.base, p.text, .06); p.high = ground; p.soft = blend(p.text, p.base, .2); for (let i = 0; i < 40 && contrast(p.soft, ground) < 4.6; i++) p.soft = blend(p.soft, ink, .05); p.added = blend(p.base, p.green, .12);
  /* A colour that would not read on those grounds goes further there, and only there. */
  p.on = {}; for (const g of Object.keys(p).filter((k) => /^(more|less|tile)-/.test(k))) for (const k of ['text', 'dim', 'mauve', 'blue', 'teal', 'yellow', 'maroon', 'pink', 'green', 'peach', 'red', 'sky', 'lavender']) { let c = p[k]; for (let i = 0; i < 40 && contrast(c, p[g]) < 4.6; i++) c = blend(c, ink, .05); p.on[`${k} ${g}`] = c; }
}

/* Signs that JetBrains Mono does not hold come from another font of the machine:
   each one is kept in a box of one cell, so the columns stay straight. */
const FOREIGN = /[^\u0020-\u024f\u2010-\u2027\u2190-\u2193\u2212\u2500-\u2580\u2588-\u25a0]/u;
const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
export const fill = (s, v) => s.replace(/\{(\w+)\}/g, (m, k) => v[k] ?? m);
export const fit = (s, w) => { const a = [...s]; return a.length <= w ? s : w < 1 ? '' : a.slice(0, w - 1).join('').trimEnd() + '…'; };
export const wrap = (s, w) => s.split('\n').flatMap(p => { const out = ['']; for (const word of p.split(' ')) { const at = out.length - 1; if (!out[at]) out[at] = word; else if ([...out[at]].length + 1 + [...word].length <= w) out[at] += ' ' + word; else out.push(word); while ([...out[out.length - 1]].length > w) { const a = [...out.pop()]; out.push(a.slice(0, w).join(''), a.slice(w).join('')); } } return out; });
export const len = s => [...s].length;

const FRAMES = { heavy: '┏┓┗┛━┃', plain: '╭╮╰╯─│', window: '╔╗╚╝═║', square: '┌┐└┘─│', dash: '╭╮╰╯╌╎' };

const SIGNS = new Map(); // what each sign needs, found once
export class Grid {
  constructor(w, h) { this.w = w; this.h = h; this.hits = []; this.faces = []; this.cells = Array.from({ length: w * h }, () => ({ c: ' ', f: 'text', g: 0, b: 0 })); }
  /* `clip`: the lines a drawing may touch. */
  set(x, y, c, f = 'text', b = 0, g) { if (x < 0 || y < 0 || x >= this.w || y >= this.h || this.clip && (y < this.clip[0] || y >= this.clip[1])) return; const q = this.cells[y * this.w + x]; q.c = c; q.f = f; q.b = b; q.d = 0; if (g !== undefined) q.g = g; }
  /* Writes `s` in at most `w` cells; gives back where it ends. */
  put(x, y, s, f = 'text', o = {}) { const t = fit(s, Math.min(o.w ?? 1e9, this.w - x)); let i = x; for (const c of t) this.set(i++, y, c, f, o.b, o.g); return i; }
  ground(x, y, w, h, g) { for (let j = y; j < y + h; j++) for (let i = x; i < x + w; i++) if (i >= 0 && j >= 0 && i < this.w && j < this.h) this.cells[j * this.w + i].g = g; }
  clear(x, y, w, h) { for (let j = y; j < y + h; j++) for (let i = x; i < x + w; i++) this.set(i, j, ' ', 'text', 0, 0); this.faces = this.faces.filter(f => f.x + f.w <= x || f.x >= x + w || f.y + f.h <= y || f.y >= y + h); }
  /* A frame; what is inside is cleared. */
  box(x, y, w, h, kind, colour, title, tone) {
    this.clear(x, y, w, h); const [a, b, c, d, e, v] = FRAMES[kind];
    for (let i = x + 1; i < x + w - 1; i++) { this.set(i, y, e, colour); this.set(i, y + h - 1, e, colour); }
    for (let j = y + 1; j < y + h - 1; j++) { this.set(x, j, v, colour); this.set(x + w - 1, j, v, colour); }
    this.set(x, y, a, colour); this.set(x + w - 1, y, b, colour); this.set(x, y + h - 1, c, colour); this.set(x + w - 1, y + h - 1, d, colour);
    if (title) this.put(x + 2, y, ` ${title} `, tone?.[0] ?? colour, { b: 1, g: tone?.[1], w: w - 4 });
    return { x: x + 1, y: y + 1, w: w - 2, h: h - 2 };
  }
  hit(x, y, w, h, act) { if (this.clip) { const y1 = Math.max(y, this.clip[0]); h = Math.min(y + h, this.clip[1]) - y1; y = y1; if (h < 1) return; } this.hits.push({ x, y, w, h, act }); }
  /* "↵ open   d diff": the key in lavender, the word dim, and a click presses it. */
  keys(x, y, text, room, press, o = {}) {
    const parts = text.split(/ {2,}/).filter(Boolean), gap = o.gap ?? 3;
    while (parts.length > 1 && parts.reduce((n, p) => n + len(p) + gap, -gap) > room) parts.pop();
    for (const p of parts) { const at = p.indexOf(' '), k = at < 0 ? p : p.slice(0, at), end = this.put(x, y, k, 'lavender', { b: !o.plain, w: room }); const stop = at < 0 ? end : this.put(end, y, p.slice(at), o.tone ?? 'dim', { w: Math.max(0, room - len(k)) }); if (press && !/[↑–-]\S/.test(k)) this.hit(x, y, stop - x, 1, { key: k }); room -= stop - x + gap; x = stop + gap; }
    return x - gap;
  }
  /* What is behind a window goes toward the ground; the last line stays, and what is above `from`. */
  fade(keep, from = 0) { for (let y = from; y < this.h - 1; y++) for (let x = 0; x < this.w; x++) { if (x >= keep.x && x < keep.x + keep.w && y >= keep.y && y < keep.y + keep.h) continue; const q = this.cells[y * this.w + x]; q.d = 1; q.b = 0; } this.hits = []; this.faces = []; }
  /* A piece of the screen, as a screen of its own. */
  cut(x, y, w, h) {
    const g = new Grid(w, h);
    for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) if (x + i < this.w && y + j < this.h) g.cells[j * w + i] = this.cells[(y + j) * this.w + x + i];
    g.faces = this.faces.filter(f => f.x >= x && f.y >= y && f.x + f.w <= x + w && f.y + f.h <= y + h).map(f => ({ ...f, x: f.x - x, y: f.y - y })); return g;
  }
  sign(c, x, y) {
    let kind = SIGNS.get(c); if (kind === undefined) SIGNS.set(c, kind = /[│┃║▌┊█]/.test(c) ? 1 : FOREIGN.test(c) ? 2 : esc(c) !== c ? 3 : 0); if (!kind) return c;
    return c === '◐' && x + 1 < this.w && this.cells[y * this.w + x + 1].c.trim() ? `<i class="by">${c}</i>` : kind === 1 ? this.tall ? `<s>${c}</s>` : FOREIGN.test(c) ? `<i>${c}</i>` : c : kind === 2 ? `<i>${c}</i>` : esc(c);
  }
  rows(p) {
    const out = [];
    for (let y = 0; y < this.h; y++) {
      let s = '', run = '', f = null, g = 0, b = 0, d = 0, style = ''; // a blank cell takes the look of the one before it
      const flush = () => { if (run) s += style ? `<span${d ? ' class="off"' : ''} style="${style}">${run}</span>` : run; run = ''; }; // "off": dimmed under a window, as volee dims it
      for (let x = 0; x < this.w; x++) {
        const q = this.cells[y * this.w + x], blank = q.c === ' ', bare = blank && !q.g, first = f === null, f1 = bare ? first ? 'text' : f : q.f, g1 = q.g || 0, b1 = blank && !first ? b : q.b ? 1 : 0, d1 = bare && !first ? d : q.d ? 1 : 0;
        if (first || f1 !== f || g1 !== g || b1 !== b || d1 !== d) { flush(); f = f1; g = g1; b = b1; d = d1; let c = p.on[`${f} ${g}`] ?? p[f] ?? f, u = g ? p[g] ?? g : 0; if (d) { c = blend(c, p.base, .6); if (u) u = blend(u, p.base, .6); } style = f === 'text' && !g && !b && !d ? '' : `color:#${c}${u ? `;background:#${u}` : ''}${b ? ';font-weight:700' : ''}`; }
        run += this.sign(q.c, x, y);
      }
      flush(); out.push(s);
    }
    return out;
  }
}
