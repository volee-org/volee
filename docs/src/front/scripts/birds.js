// The birds of volee, for the browser: the same drawing as the "swallow" feathers of
// the terminal (crates/volee-tui/src/birds). Everything is computed on a grid of square
// pixels: no picture file, no blur, no transparency.
//   grain(k)   how many fine pixels stand for one pixel of the drawing (1 to 3)
//   bird(o)    o: u size, c colour, pose, eye, led colour of the state, role, scarf, d side, f frame
//              poses: sit peck sleep proud low up mid down (air: true to fly)
// no blur, no bitmap rotation, no transparency.
export const M = {
  crust: 0x11111b, mantle: 0x181825, base: 0x1e1e2e, s0: 0x313244, s1: 0x45475a, s2: 0x585b70,
  o0: 0x6c7086, o1: 0x7f849c, o2: 0x9399b2, sub0: 0xa6adc8, sub1: 0xbac2de, text: 0xcdd6f4,
  lavender: 0xb4befe, blue: 0x89b4fa, sapphire: 0x74c7ec, sky: 0x89dceb, teal: 0x94e2d5,
  green: 0xa6e3a1, yellow: 0xf9e2af, peach: 0xfab387, maroon: 0xeba0ac, red: 0xf38ba8,
  mauve: 0xcba6f7, pink: 0xf5c2e7, flamingo: 0xf2cdcd, rosewater: 0xf5e0dc,
};
export const mix = (a, b, t) => {
  const f = s => Math.round(((a >> s) & 255) * (1 - t) + ((b >> s) & 255) * t) << s;
  return f(16) | f(8) | f(0);
};
// Five tones, shadows lean to violet and lights to the moon.
const RAMPS = new Map();
export const ramp = c => {
  let r = RAMPS.get(c);
  if (!r) RAMPS.set(c, r = [mix(c, 0x150d26, .8), mix(c, 0x35235f, .58), mix(c, 0x4b357c, .3), c, mix(c, 0xfffaf0, .55)]);
  return r;
};
const CREAM = [0x4a3f58, 0x9d8ba6, 0xd3c0c8, 0xf5e6df, 0xffffff];
const GOLD = [0x4d3427, 0x9a6540, 0xd89a57, 0xf9d58c, 0xfff3cf];
const WOOD = [0x3a2a2e, 0x5f443c, 0x8a6349, 0xb98a5c, 0xdcb27a];
export const INK = 0x14101f;
export const LED = { work: M.green, watch: M.lavender, sleep: M.blue, wait: M.red, done: M.yellow, merged: M.teal, stuck: M.peach, fly: M.sky };

// The pen: how many fine pixels stand for one pixel of the first drawing, on each side.
// Shapes are computed on the fine grid, small stamps are enlarged and their corners rounded.
export let GRAIN = 1;
export const grain = k => { if (k) GRAIN = k; return GRAIN; };
// Enlarge a stamp by 2 or 3 without inventing colours (Scale2x, Scale3x).
function enlarge(rows, k) {
  const at = (i, j) => (rows[j] || '')[i] || ' ', W = Math.max(...rows.map(r => r.length)), out = Array.from({ length: rows.length * k }, () => []);
  for (let j = 0; j < rows.length; j++) for (let i = 0; i < W; i++) {
    const e = at(i, j), b = at(i, j - 1), d = at(i - 1, j), f = at(i + 1, j), h = at(i, j + 1), ok = b !== h && d !== f;
    for (let y = 0; y < k; y++) for (let x = 0; x < k; x++) {
      const L = x === 0 ? d : x === k - 1 ? f : null, T = y === 0 ? b : y === k - 1 ? h : null;
      out[j * k + y][i * k + x] = ok && L && L === T ? L : e;
    }
  }
  return out;
}
export class G {
  constructor(w, h, ax, ay, d = 1) {
    const K = GRAIN; w *= K; h *= K; ax *= K; ay *= K;
    Object.assign(this, { w, h, ax, ay, d, K });
    this.px = new Int32Array(w * h).fill(-1);
    this.part = new Uint8Array(w * h);
  }
  idx(a, b) { return this.fidx(Math.round(a) * this.K, Math.round(b) * this.K); }
  fidx(a, b) {
    const i = this.d > 0 ? this.ax + a : this.ax - 1 - a, j = this.ay + b;
    return i < 0 || j < 0 || i >= this.w || j >= this.h ? -1 : j * this.w + i;
  }
  dot(a, b, c, part = 0) {
    const K = this.K; a = Math.round(a) * K; b = Math.round(b) * K;
    for (let j = 0; j < K; j++) for (let i = 0; i < K; i++) { const k = this.fidx(a + i, b + j); if (k >= 0) { this.px[k] = c; if (part) this.part[k] = part; } }
  }
  // one fine pixel, placed in fractions of a pixel of the first drawing
  fine(a, b, c, only) { const k = this.fidx(Math.floor(a * this.K), Math.floor(b * this.K)); if (k >= 0 && (!only || this.px[k] >= 0 && (only === 1 || only.includes(this.part[k])))) this.px[k] = c; }
  // a line one fine pixel wide, on what is already painted
  stroke(x0, y0, x1, y1, c, only = 1) { const n = Math.ceil(Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0)) * this.K) || 1; for (let i = 0; i <= n; i++) this.fine(x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n, typeof c === 'function' ? c(i / n) : c, only); }
  // a stamp drawn for the fine grid, centred
  punch(x, y, rows, map) { const w = Math.max(...rows.map(r => r.length)), X = Math.round(x * this.K - w / 2), Y = Math.round(y * this.K - rows.length / 2); rows.forEach((r, j) => [...r].forEach((ch, i) => { if (map[ch] === undefined) return; const k = this.fidx(X + i, Y + j); if (k >= 0) this.px[k] = map[ch]; })); }
  get(a, b) { const k = this.idx(a, b); return k < 0 ? -1 : this.px[k]; }
  fill(inside, col, o = {}) {
    for (let j = 0, k = 0; j < this.h; j++) for (let i = 0; i < this.w; i++, k++) {
      if (o.only && !o.only.includes(this.part[k])) continue;
      if (o.under && this.px[k] >= 0) continue;
      const lx = this.d * (i + .5 - this.ax) / this.K, ly = (j + .5 - this.ay) / this.K;
      const r = inside(lx, ly); if (!r) continue;
      const c = typeof col === 'function' ? col(lx, ly, r) : col;
      if (c < 0) continue;
      this.px[k] = c; if (o.part) this.part[k] = o.part;
    }
  }
  // Ellipse (or rounded box when p > 2), lit from the upper left on screen.
  ell(cx, cy, rx, ry, rmp, o = {}) {
    const ca = Math.cos(o.a || 0), sa = Math.sin(o.a || 0), p = o.p || 2, b = o.bias || 0;
    this.fill((x, y) => {
      const X = x - cx, Y = y - cy, e = (X * ca + Y * sa) / rx, f = (-X * sa + Y * ca) / ry;
      return Math.abs(e) ** p + Math.abs(f) ** p <= 1 && [X / Math.max(rx, ry), Y / Math.max(rx, ry) * (o.a ? 1.25 : Math.max(rx, ry) / ry)];
    }, (x, y, n) => {
      if (typeof rmp === 'number') return rmp;
      // on the fine grid, one row of checkerboard between two tones
      const q = this.K > 1 ? ((Math.floor(x * this.K) + Math.floor(y * this.K)) & 1 ? .05 : -.05) : 0;
      const v = -n[0] * this.d * .5 - n[1] * .8 + b + q;
      return rmp[v > .6 ? 4 : v > -.12 ? 3 : v > -.58 ? 2 : 1];
    }, o);
  }
  poly(pts, col, o) {
    this.fill((x, y) => {
      let s = false;
      for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) {
        const [a, b] = pts[i], [c, d] = pts[j];
        if ((b > y) !== (d > y) && x < (c - a) * (y - b) / (d - b) + a) s = !s;
      }
      return s;
    }, col, o);
  }
  // Tapered stroke along a polyline.
  brush(pts, w0, w1, col, o) {
    const len = [0]; for (let i = 1; i < pts.length; i++) len.push(len[i - 1] + Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]));
    const tot = len[len.length - 1] || 1;
    this.fill((x, y) => {
      for (let i = 1; i < pts.length; i++) {
        const [a, b] = pts[i - 1], [c, d] = pts[i], L = len[i] - len[i - 1] || 1;
        const t = Math.max(0, Math.min(1, ((x - a) * (c - a) + (y - b) * (d - b)) / (L * L)));
        const px = a + (c - a) * t, py = b + (d - b) * t, w = w0 + (w1 - w0) * ((len[i - 1] + t * L) / tot);
        if (Math.hypot(x - px, y - py) <= w / 2) return [(len[i - 1] + t * L) / tot, y - py];
      }
      return false;
    }, col, o);
  }
  line(x0, y0, x1, y1, c) {
    x0 = Math.round(x0); y0 = Math.round(y0); x1 = Math.round(x1); y1 = Math.round(y1);
    const K = this.K, n = (Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0)) || 1) * K;
    if (K > 1) { for (let i = 0; i <= n; i++) { const q = typeof c === 'function' ? c(i / n) : c, a = Math.round((x0 + (x1 - x0) * i / n) * K), b = Math.round((y0 + (y1 - y0) * i / n) * K); for (let j = 0; j < K; j++) { const k = this.fidx(a, b + j); if (k >= 0) this.px[k] = j ? mix(q, 0x1a1220, .3 * j) : q; } } return; }
    for (let i = 0; i <= n; i++) this.dot(x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n, typeof c === 'function' ? c(i / n) : c);
  }
  stamp(a, b, rows, map) {
    a = Math.round(a); b = Math.round(b);
    if (this.K > 1) { const K = this.K; enlarge(rows, K).forEach((r, j) => r.forEach((ch, i) => { if (map[ch] === undefined) return; const k = this.fidx(a * K + i, b * K + j); if (k >= 0) this.px[k] = map[ch]; })); return; }
    rows.forEach((r, j) => [...r].forEach((ch, i) => { if (map[ch] !== undefined) this.dot(a + i, b + j, map[ch]); }));
  }
  outline(c) {
    const src = this.px.slice(), w = this.w;
    for (let j = 0; j < this.h; j++) for (let i = 0; i < w; i++) {
      const k = j * w + i; if (src[k] >= 0) continue;
      if ((i && src[k - 1] >= 0) || (i < w - 1 && src[k + 1] >= 0) || (j && src[k - w] >= 0) || (j < this.h - 1 && src[k + w] >= 0)) this.px[k] = c;
    }
  }
  // Feathers standing on end: spikes that leave the contour, one pixel wide.
  ruffle(rmp, cx, cy, u, f) {
    const src = this.part.slice(), n = Math.round(9 + 5 * u);
    for (let q = 0; q < n; q++) {
      const a = Math.PI * (-1.12 + 1.24 * q / (n - 1)) + ((q * 7 + f * 3) % 5 - 2) * .04, dx = Math.cos(a), dy = Math.sin(a);
      let r = 14 * u; for (; r > 0; r -= .5) { const k = this.fidx(Math.floor((cx + dx * r) * this.K), Math.floor((cy + dy * r) * this.K)); if (k >= 0 && src[k] === 1) break; }
      if (r <= 0) continue;
      const L = (1.4 + ((q * 5 + f) % 3) * .9) * Math.max(.8, u);
      for (let s = 0; s <= L; s += .5 / this.K) this.fine(cx + dx * (r + s), cy + dy * (r + s), rmp[s > L - 1 ? 4 : 3]);
    }
  }
}
const BACKS = new Map();
const back = c => {
  let r = BACKS.get(c); if (r) return r;
  const v = [16, 8, 0].map(s => (c >> s) & 255), m = (v[0] + v[1] + v[2]) / 3, q = v.map(x => Math.max(0, Math.min(255, Math.round((m + (x - m) * 1.75) * .86))));
  const k = q[0] << 16 | q[1] << 8 | q[2]; BACKS.set(c, r = [mix(k, 0x150d26, .78), mix(k, 0x2a1d58, .56), mix(k, 0x2f2a75, .3), k, mix(c, 0xffffff, .35)]); return r;
};
const blank = (u, d) => new G(Math.ceil(44 * u) + 10, Math.ceil(42 * u) + 14, Math.ceil(22 * u) + 5, Math.ceil(30 * u) + 9, d);
const big = u => u >= 1.45, small = u => u < .9, tiny = u => u < .66;

function twig(g, x, y, u) {
  const n = small(u) ? 2 : 3;
  g.line(x - n + 1, y + 1, x + n + 1, y - 1, WOOD[4]); g.dot(x + n, y - 2, WOOD[3]); g.dot(x - n, y + 1, WOOD[2]);
}

/* The swallow, the default bird of volee. */
function swallow(o) {
  const { u, c, pose, eye, led, role, scarf, f = 0 } = o, g = blank(u, o.d), R = ramp(c), hi = R[4];
  const D = back(c); // the back: same hue, deeper and more saturated
  const flap = pose === 'up' || pose === 'down' || pose === 'mid', air = flap && o.air, peck = pose === 'peck', sleep = pose === 'sleep';
  const w = Math.max(1.15, 1.5 * u), rim = (x, y, r) => r[1] < -.1 * u ? hi : D[3];
  if (air) {
    const y0 = -7 * u;
    // forked tail
    g.brush([[-5 * u, y0 + .4 * u], [-10 * u, y0 - .6 * u], [-17 * u, y0 - 3.2 * u]], 2.6 * u, 1, D[3]);
    g.brush([[-5 * u, y0 + .8 * u], [-10 * u, y0 + 1.6 * u], [-16 * u, y0 + 2.6 * u]], 2.6 * u, 1, D[2]);
    const wing = (k, C, H) => {
      const P = { up: [[3, -1], [1.5, -7], [-3, -11.5], [-9.5, -14]], mid: [[3, -1], [1, -4.6], [-5, -6.6], [-13, -6.2]], down: [[3, 0], [2, 5], [-2, 8.6], [-8.5, 10.6]] }[pose].map(([x, y]) => [(x + k * 3.4) * u, y0 + (y + (k ? (pose === 'down' ? -1 : 1.4) : 0)) * u]);
      g.brush(P, 5.4 * u, 1, (x, y, r) => r[0] > .72 ? C[2] : (pose === 'down' ? r[1] < 0 : r[1] < -.6 * u) && !k ? H : C[3]);
      if (g.K > 1) for (let i = 0; i < 6; i++) { const t = (.22 + i * .13) * 3, q = Math.min(2, t | 0), e = t - q, x = P[q][0] + (P[q + 1][0] - P[q][0]) * e, y = P[q][1] + (P[q + 1][1] - P[q][1]) * e; g.stroke(x - .6 * u, y + (pose === 'down' ? -.2 : .5) * u, x - (3.4 - i * .35) * u, y + (pose === 'down' ? -1.4 : 2.2) * u, C[1], 1); }
    };
    if (g.K > 1) { g.stroke(-6 * u, y0 + .5 * u, -15 * u, y0 - 2.4 * u, D[1]); g.stroke(-6 * u, y0 + 1.1 * u, -14 * u, y0 + 2.2 * u, D[1]); for (const [a, b] of [[-10, -.7], [-11, -1], [-10, 1.5], [-11, 1.8]]) g.fine(a * u, y0 + b * u, CREAM[3], 1); }
    wing(1, [D[0], D[0], D[1], D[1], D[1]], D[1]);
    g.ell(0, y0, 7 * u, 2.9 * u, CREAM, { part: 2, bias: .1 });
    g.ell(-.4 * u, y0 - 1 * u, 7.2 * u, 2.5 * u, D, { part: 1, bias: .2 });
    g.ell(6.2 * u, y0 - .9 * u, 3 * u, 2.7 * u, D, { part: 1, bias: .25 });
    g.ell(6.9 * u, y0 + .9 * u, 2 * u, 1.3 * u, R, { bias: .2 });
    feathers(g, D, a => a < 5 * u);
    wing(0, D, hi);
    g.dot(9 * u, y0 - .8 * u, INK); g.dot(9 * u + 1, y0 - .5 * u, GOLD[2]); if (!small(u)) g.dot(9 * u, y0 - 0 * u, GOLD[2]);
    swEye(g, 6.8 * u, y0 - 2 * u, u, eye);
    if (scarf) { const K = ramp(scarf); g.ell(3.6 * u, y0 - .1 * u, 1.3 * u, 3 * u, K); g.brush([[3 * u, y0 - 2 * u], [-2 * u, y0 - 3.6 * u + f % 2], [-6 * u, y0 - 3.4 * u - f % 2]], 2 * u, 1.4 * u, K[3]); }
    if (role === 'lead') crest(g, 5 * u, y0 - 3.4 * u, u, R, -1);
    g.outline(R[0]); g.beak = [10 * u, y0]; g.top = Math.round(y0 - 4 * u);
    return g;
  }
  // Perched. Each state has its own outline, so that it reads before the colour does.
  // tilt of the body, head x y, shoulder x y (from the body centre), tail tip x, y (from the feet), beak lift
  const k1 = small(u), po = { peck: 'peck', sleep: 'sleep', proud: 'proud', low: 'low' }[pose] || 'sit', kk = k1 ? .74 : 1;
  const [a, hx0, hy0, sx0, sy0, tx0, ty0, lift] = {
    sit: [-.72, 3.7, -5.6, 1.8, -3.2, -10.6, -.2, 0], peck: [-.12, 6.6, .6, 3, -1.6, -14, -8.8, 0],
    sleep: [-.12, 1.9, -3.7, .4, -2.6, -8.6, .6, 0], proud: [-1.05, 2.1, -7.6, .9, -4.6, -8.6, 1.4, -1], low: [-.34, 5.2, -2.2, 2, -2.8, -11.4, -2.6, 1],
  }[po];
  const L = sleep ? 1 : k1 ? 1 : big(u) ? 3 : 2, bx = -.6 * u, by = -L - (sleep ? 4.3 : 4.4) * u + (k1 ? .5 : 0), hs = k1 ? 1.3 : 1, bs = k1 ? .9 : 1;
  const hx = (hx0 * (k1 ? .92 : 1)) * u, hy = by + hy0 * u * (k1 ? .92 : 1), sx = sx0 * u, sy = by + sy0 * u, tx = tx0 * u * kk, tyy = ty0 * u;
  const throat = led === LED.watch || led === LED.fly ? R : back(led); // the throat is a lamp: it takes the colour of the state
  if (sleep) { g.brush([[-3 * u, by + 1.5 * u], [tx * .7, -1.5 * u], [tx - .5 * u, tyy + 1.6 * u]], 3 * u, 1, D[2]); g.brush([[-3 * u, by + 2.5 * u], [tx * .6, -.4 * u], [tx + 2.4 * u, tyy + 2.6 * u]], 2.4 * u, 1, D[1]); }
  else {
    g.brush([[-4 * u * kk, by + (peck ? 0 : 2 * u)], [tx * .8, tyy * .8 + (peck ? .4 : -.4) * u], [tx - 2 * u * kk, tyy + (peck ? -1.5 : 1.8) * u]], 2.5 * u, 1, D[2]);
    g.brush([[-4 * u * kk, by + (peck ? .6 : 2.4) * u], [tx * .72, tyy + (peck ? 1.6 : .8) * u], [tx + 1.4 * u, tyy + (peck ? 1.6 : 3) * u]], 2.3 * u, 1, D[1]);
    if (g.K > 1) { g.stroke(tx * .6, tyy * .7 + (peck ? .6 : -.2) * u, tx - 1 * u, tyy + (peck ? -1 : 1.2) * u, D[3]); g.fine(tx * .86, tyy + (peck ? .2 : .4) * u, CREAM[3], 1); g.fine(tx * .86 - 1 / g.K, tyy + (peck ? .2 : .4) * u, CREAM[3], 1); g.fine(tx * .8, tyy + (peck ? 1.6 : 1.4) * u, CREAM[2], 1); }
  }
  if (!sleep && g.K > 1) for (const lx of [-1.4 * u, 1.4 * u]) { // thin legs, three toes on the wood
    const x = Math.round(lx) + .5, e = 1 / g.K; for (let k = 0; k <= (L + 1) * g.K; k++) for (let q = 0; q < Math.max(1, u * g.K / 1.6 | 0); q++) g.fine(x + q * e, -k * e - e, q ? GOLD[2] : GOLD[1]);
    for (const q of [-2, -1, 1, 2, 3, 4]) g.fine(x + q * e, -e, GOLD[q > 0 ? 2 : 1]);
  } else if (!sleep) for (const lx of [-1.4 * u, 1.4 * u]) { const x = Math.round(lx); for (let k = 1; k <= L; k++) g.dot(x, -k, GOLD[1]); g.dot(x + 1, -1, GOLD[1]); }
  if (flap) raised(g, sx + 2.4 * u, sy, u, pose, [D[0], D[1], D[1], D[1], D[2]], D[2], 1);
  if (po === 'proud') g.brush([[2.4 * u, sy + 1.4 * u], [6.6 * u, sy + 3.4 * u], [8.6 * u, sy + 7.6 * u]], 3.6 * u, 1, (x, y, r) => D[r[0] > .6 ? 1 : 2]); // far wing, half open
  // body: asleep it is a ball
  if (sleep) { g.ell(-.2 * u, by, 6 * u, 5 * u, D, { part: 1, bias: .05 }); g.ell(2.6 * u, by + 1.8 * u, 3.8 * u, 3.4 * u, CREAM, { only: [1], part: 2, bias: .05 }); }
  else {
    g.ell(bx, by, 6.6 * u * bs, (k1 ? 4.2 : 3.7) * u, D, { a, part: 1, bias: .1 });
    g.ell(bx + 1.5 * u, by + .7 * u, 6 * u * bs, (k1 ? 3.5 : 2.9) * u, CREAM, { a: a - .08, only: [1], part: 2, bias: .22 });
    g.ell((hx + sx) / 2 + .4 * u, (hy + sy) / 2 + .4 * u, 2.9 * u, 3 * u, D, { part: 1, bias: .1 });
  }
  feathers(g, D);
  g.ell(hx, hy, 3.5 * u * hs, 3.1 * u * hs, D, { part: 1, bias: .3 });
  // throat lamp, wide enough to be seen across the tree
  if (!sleep) g.ell(hx + (po === 'proud' ? 1.8 : 1.4) * u, hy + 2.6 * u * (k1 ? 1.15 : 1), 2.8 * u * (k1 ? 1.1 : 1), 2.2 * u, throat, { only: [1, 2], bias: .3 });
  if (!small(u) && !sleep) g.dot(hx + 2.8 * u, hy - 1.6 * u, R[3]);
  if (scarf) { const K = ramp(scarf), nx = hx - .6 * u, ny = hy + 3.4 * u * (k1 ? 1.1 : 1); g.brush([[nx - 2 * u, ny - 1 * u], [nx - 5.6 * u, ny + .6 * u + f % 2], [nx - 7.4 * u, ny + 3.2 * u]], 2.2 * u, 1.6 * u, (x, y, r) => K[r[0] > .7 ? 2 : 3]); g.brush([[nx + 1 * u, ny], [nx + 2.6 * u, ny + 4.6 * u + f % 2]], 2.4 * u, 2 * u, (x, y, r) => K[r[0] > .7 ? 2 : 3]); g.brush([[nx - 2.6 * u, ny - 1.6 * u], [nx + .4 * u, ny + .7 * u], [nx + 3.4 * u, ny + .3 * u]], 3 * u, 2.6 * u, (x, y, r) => K[r[1] < 0 ? 4 : 3]); }
  // beak: up when proud, down when stuck, tucked under the wing when asleep
  const kx = Math.round(hx + 3.2 * u * hs), ky = Math.round(hy + .3 * u) + lift;
  if (!sleep && g.K > 1) { // a short wedge, light above, dark along the mouth
    const b0 = hx + 2.6 * u * hs, L = 2 + 1.1 * u, bh = .75 + .45 * u, ty = ky + .6 + lift * .8;
    g.poly([[b0, ky - bh * .5], [b0 + L * .7, ky - bh * .1 + lift * .4], [b0 + L + .4, ty], [b0 + L * .6, ky + bh * .8 + lift * .3], [b0, ky + bh]], (x, y) => y < ky + .3 + lift * .4 * (x - b0) / L ? GOLD[3] : GOLD[2]);
    g.stroke(b0 + .4, ky + .45, b0 + L * .8, ky + .5 + lift * .5, GOLD[1]);
    g.stroke(hx - 1.6 * u * hs, hy - 2.5 * u * hs, hx + 1.4 * u * hs, hy - 2.7 * u * hs, mix(c, 0xffffff, .72), 1); // moonlight on the crown
  } else if (!sleep) { g.dot(kx, ky, k1 ? GOLD[3] : INK); g.dot(kx + 1, ky + (lift < 0 ? -1 : 0), GOLD[2]); if (!k1) { g.dot(kx, ky + 1, GOLD[1]); if (big(u)) { g.dot(kx + 2, ky + 1, GOLD[2]); g.dot(kx + 1, ky + 1, GOLD[1]); } } }
  if (sleep && g.K > 1) fineEye(g, hx + 1.4 * u, hy + .6 * u, u, 'closed'); else if (sleep) big(u) ? g.stamp(hx + .4 * u, hy, ['k..k', '.kk.'], { k: INK }) : k1 ? g.stamp(hx + .6 * u, hy, ['kk'], { k: INK }) : g.stamp(hx + .4 * u, hy, ['k.k', '.k.'], { k: INK });
  else swEye(g, hx + (k1 ? .4 : .7) * u, hy - (k1 ? 1.4 : 1.1) * u, u, eye);
  if (g.K > 1 && !sleep) g.stroke(hx - 1.6 * u * hs, hy + 2.3 * u * hs, hx + .4 * u * hs, hy + 4.7 * u, D[1], [1, 2]); // the dark band under the throat
  if (!flap) {
    // folded scythe wing with a moonlit edge
    const P = { peck: [[sx, sy + .8 * u], [-3 * u, sy + .2 * u], [-13 * u * kk, sy - 1.6 * u]], sit: [[sx - .3 * u, sy + .6 * u], [-3.8 * u, sy + 3.8 * u], [-10.6 * u * kk, by + 3.6 * u]],
      sleep: [[1 * u, by - .6 * u], [-3 * u, by + 1 * u], [-8.4 * u * kk, by + 3.4 * u]], proud: [[sx - 1 * u, sy + .8 * u], [-5.4 * u, sy + 3 * u], [-9.6 * u * kk, by + 4 * u]],
      low: [[sx - .4 * u, sy + 1.2 * u], [-2.6 * u, by + 1.6 * u], [-5.4 * u, by + 7.4 * u]] }[po]; // stuck: the wing hangs below the branch
    g.brush(P, 5 * u, 1, (x, y, r) => D[r[0] > .75 ? 1 : 2]);
    g.brush(P.map(([x, y]) => [x - .4 * u, y - 1.1 * u]), 2 * u, .9, (x, y, r) => r[0] > .8 ? D[2] : D[3]);
    g.brush(P.map(([x, y]) => [x - .6 * u, y - 1.9 * u]), Math.max(1, .9 * u), .8, (x, y, r) => r[0] > .7 ? D[3] : hi);
    quills(g, P, u, D, 5);
  } else raised(g, sx - .6 * u, sy + .8 * u, u, pose, D, hi, 0);
  // ring on the leg, same colour as the throat
  if (!sleep && g.K > 1) { const x = Math.round(1.4 * u) + .5, e = 1 / g.K, lg = Math.max(1, u * g.K / 1.6 | 0); for (let q = -1; q <= lg; q++) for (let k = 1; k <= Math.max(2, L * g.K - g.K); k++) g.fine(x + q * e, -L + .5 - k * e + e, q < 0 ? mix(led, 0xffffff, .5) : led); }
  else if (!sleep) { const rx = Math.round(1.4 * u); g.dot(rx, -L, led); if (!k1) { g.dot(rx + 1, -L, mix(led, 0xffffff, .4)); g.dot(rx - 1, -L, led); if (big(u)) { g.dot(rx, -L - 1, led); g.dot(rx + 1, -L - 1, led); } } }
  if (role === 'lead') crest(g, hx - .6 * u, hy - 2.4 * u, u, R, sleep ? 1 : 0);
  if (o.twig) twig(g, kx + 1, ky + 1, u);
  if (o.ruffled) g.ruffle(D, bx + 1 * u, by - 1 * u, u, f);
  g.outline(R[0]); g.beak = [kx + 1, ky]; g.top = Math.round(hy - 3 * u * hs);
  return g;
}
function raised(g, x, y, u, pose, C, H, far) {
  const s = far ? 1 : -1, P = pose === 'up' ? [[0, 0], [s * 2.4, -5.5], [s * 4, -9.5], [s * 9, -13]] : [[0, 0], [s * 4.6, -2], [s * 8.6, .6], [s * 12, 5]];
  g.brush(P.map(([a, b]) => [x + a * u, y + b * u]), 4.6 * u, 1, (px, py, r) => r[0] > .75 ? C[2] : r[1] < -.6 * u ? H : C[3]);
}
function crest(g, x, y, u, R, dr) {
  [[-6.4, -2.2], [-5, -4.8], [-1.8, -6.4]].forEach(([a, b], i) => g.brush([[x + (i - 1) * .9 * u, y + 1 * u], [x + a * .45 * u, y + b * .7 * u], [x + a * u, y + (b + dr * 1.6) * u]], 2.2, 1.2, (px, py, r) => r[0] > .68 ? M.yellow : R[3]));
}
// Fine grid only: quills along a wing, from the shoulder to the tip.
function quills(g, P, u, C, w0) {
  if (g.K < 2) return; const U = u * g.K, n = U < 1.4 ? 2 : U < 2.4 ? 3 : 5, L = P.length - 1;
  const at = t => { const q = Math.min(L - 1e-6, Math.max(0, t * L)), i = q | 0, f = q - i, [a, b] = P[i], [c, d] = P[i + 1], l = Math.hypot(c - a, d - b) || 1; return [a + (c - a) * f, b + (d - b) * f, -(d - b) / l, (c - a) / l]; };
  const below = at(.6)[3] < 0 ? -1 : 1; // the side away from the light
  for (let i = 0; i < n; i++) {
    const t0 = .2 + .14 * i, t1 = Math.min(.96, t0 + .4), l = t => (w0 * u * (1 - t) + t) / 2, [x0, y0, a0, b0] = at(t0), [x1, y1, a1, b1] = at(t1), o0 = l(t0) * .05 * below, o1 = l(t1) * .8 * below;
    g.stroke(x0 + a0 * o0, y0 + b0 * o0, x1 + a1 * o1, y1 + b1 * o1, C[1]);
  }
}
// Fine grid only: rows of small feathers on the back, flecks on the belly.
function feathers(g, D, cut) {
  if (g.K < 2) return;
  for (let j = 0, k = 0; j < g.h; j++) for (let i = 0; i < g.w; i++, k++) {
    if (g.px[k] < 0) continue; const a = g.d > 0 ? i - g.ax : g.ax - 1 - i, b = j - g.ay; if (cut && !cut(a / g.K, b / g.K)) continue;
    const r = j >> 1, m = (a + 400 + (r & 1) * 3) % 6;
    if (g.part[k] === 1) { const t = D.indexOf(g.px[k]); if (t < 1) continue; if (!(j & 1) && (m === 0 || m === 4)) g.px[k] = D[t - 1]; else if ((j & 1) && m === 2 && t < 4) g.px[k] = D[t + 1]; }
    else if (g.part[k] === 2 && (j % 5 === 2) && (a + 400 + j) % 6 === 0 && CREAM.includes(g.px[k])) g.px[k] = CREAM[Math.max(1, CREAM.indexOf(g.px[k]) - 1)];
  }
}
const EYES = {
  open: [['.kk.', 'kwkk', 'kkkk', '.kk.'], ['.kkk.', 'kwwkk', 'kwkkk', 'kkkik', '.kkk.'], ['..kkk..', '.kkkkk.', 'kwwwkkk', 'kwwkkkk', 'kkkkkik', '.kkiik.', '..kkk..'], ['...kkkk..', '.kkkkkkk.', '.kwwwkkkk', 'kkwwwkkkk', 'kkwwkkkkk', 'kkkkkkikk', 'kkkkkiikk', '.kkkiikk.', '...kkk...']],
  closed: [['k..k', '.kk.'], ['k...k', '.kkk.'], ['k.....k', '.k...k.', '..kkk..'], ['k.......k', 'kk.....kk', '.kkkkkkk.', '...kkk...']],
  happy: [['.kk.', 'k..k'], ['.kkk.', 'k...k'], ['..kkk..', '.kk.kk.', 'k.....k'], ['...kkk...', '.kkkkkkk.', 'kk.....kk', 'k.......k']],
  x: [['k..k', '.kk.', '.kk.', 'k..k'], ['k...k', '.k.k.', '..k..', '.k.k.', 'k...k'], ['kk...kk', '.kk.kk.', '..kkk..', '.kk.kk.', 'kk...kk'], ['kk...kk', '.kk.kk.', '..kkk..', '.kk.kk.', 'kk...kk']],
};
function fineEye(g, x, y, u, eye) {
  const U = (small(u) ? 1.25 : 1) * u * g.K, n = U < 1.55 ? 0 : U < 2.3 ? 1 : U < 3.4 ? 2 : 3, m = { k: INK, w: 0xffffff, i: 0x6f63b4 };
  if (eye === 'wide') { const rows = EYES.open[n], L = rows[0].length + 2; g.punch(x, y, Array.from({ length: L }, (_, j) => (j === 0 || j === L - 1 ? '.' + 'w'.repeat(L - 2) + '.' : 'w'.repeat(L))), m); return g.punch(x, y, rows, m); }
  g.punch(x, y, EYES[eye][n], m);
}
function swEye(g, x, y, u, eye) {
  if (g.K > 1) return fineEye(g, x + (small(u) ? .8 : .7), y + .9, u, eye);
  const k = INK, w = 0xffffff;
  if (eye === 'closed') return big(u) ? g.stamp(x - 1, y + 1, ['k..k', '.kk.'], { k }) : small(u) ? g.stamp(x, y + 1, ['kk'], { k }) : g.stamp(x - 1, y + 1, ['k.k', '.k.'], { k });
  if (eye === 'happy') return big(u) ? g.stamp(x - 1, y, ['.kk.', 'k..k'], { k }) : small(u) ? g.stamp(x, y, ['kk'], { k }) : g.stamp(x - 1, y, ['.k.', 'k.k'], { k });
  if (eye === 'x') return small(u) ? g.stamp(x, y, ['kk'], { k }) : g.stamp(x - .5, y, ['k.k', '.k.', 'k.k'], { k });
  if (big(u)) return g.stamp(x - 1, y - 1, eye === 'wide' ? ['wkkw', 'kwwk', 'kwkk', 'kkkk', '.kk.'] : ['.kk.', 'kwwk', 'kwkk', '.kk.'], { k, w });
  if (small(u)) return g.stamp(x, y, eye === 'wide' ? ['wk', 'kk', 'kk'] : ['wk', 'kk'], { k, w });
  return g.stamp(x, y, eye === 'wide' ? ['wk', 'kk', 'kk'] : ['wk', 'kk'], { k, w });
}

/* ----------------------------------------------------------------- chicks, 9 px */
function chick(o) {
  const g = blank(1, o.d), R = ramp(mix(o.c, 0xfff0c8, .35)), s = o.pose === 'sleep' ? 1 : 0, open = o.f % 4 === 1 && !s, air = o.air;
    const B = back(o.c);
    g.ell(0, -4.4, 4.1, 3.6, B); g.ell(1.3, -3.4, 2.9, 2.6, CREAM, { bias: .1 });
    { g.dot(-5, -3, B[2]); g.dot(-6, -2, B[1]); g.dot(-5, -2, B[1]); g.ell(1.2, -6, 2.6, 1.8, B, { bias: .3 }); }
    if (!air) { g.dot(-1, -1, GOLD[2]); g.dot(1, -1, GOLD[2]); }
    if (o.eye === 'closed' || s) g.stamp(0, -5, ['kk'], { k: INK }); else if (g.K > 1) fineEye(g, 2, -4.9, 1, 'open'); else g.stamp(1, -6, ['wk', 'kk'], { w: 0xffffff, k: INK });
    g.dot(4, -5 - (open ? 1 : 0), GOLD[3]); g.dot(4, -4, GOLD[2]);
    g.dot(-1, -8, B[3]); g.dot(-2, -9, B[4]);
    if (air || o.pose === 'up') { g.dot(-5, -6, B[3]); g.dot(-6, -7, B[4]); g.dot(-4, -5, B[2]); }
  g.outline(R[0]); g.beak = [4, -4]; g.top = -9; return g;
}

/* ---------------------------------------------------------------- nest and egg */
export const hash = n => { n = Math.imul(n ^ 0x9e3779b9, 0x85ebca6b); n ^= n >>> 13; n = Math.imul(n, 0xc2b2ae35); return ((n ^ n >>> 16) >>> 0) / 4294967296; };
// One twig per commit: a woven bowl that fills from the bottom up.
const memo = f => { const C = new Map(); return (...a) => { const k = GRAIN + '|' + a.join(); let g = C.get(k); if (!g) { if (C.size > 900) C.clear(); g = f(...a); g.key = f.name + k; C.set(k, g); } return g; }; };
export const nest = memo(function nest(u, n, seed) {
  const W = Math.round(tiny(u) ? 9 : small(u) ? 11 : 15 * Math.max(1, u)), H = tiny(u) ? 3 : small(u) ? 4 : 6, g = new G(W + 10, H + 12, (W + 10) >> 1, H + 6);
  const full = small(u) ? 10 : 18; n = Math.min(n, full);
  for (let i = 0; i < n; i++) {
    const row = Math.min(H - 1, Math.floor(i / full * H)), half = Math.round(W / 2 * Math.sqrt(1 - ((H - 1 - row) / (H + 1)) ** 2 * .82) * (.72 + .28 * row / (H - 1)));
    const h = hash(seed * 31 + i), k = i % 3, x0 = -half + Math.floor(k * half * .62), len = Math.max(4, Math.round(half * .95)), sl = h < .34 ? -1 : h < .67 ? 0 : 1, y = -1 - row;
    const x1 = Math.min(half, x0 + len); g.line(x0, y, x1, y + (i > 2 ? sl * -.6 : 0), t => WOOD[1 + Math.floor((h * 7 + t * 2.2) % 3)]);
    if (h > .52) { const e = k < 1 ? -half - 1 : half + 1; g.dot(e, y - 1, WOOD[2]); g.dot(e + (k < 1 ? -1 : 1), y - 2, WOOD[4]); }
  }
  if (n > full * .55) for (let x = -(W >> 1) + 1; x < (W >> 1); x += 2) if (hash(seed + x + 99) < n / full * .8) g.dot(x, -1 - Math.min(H - 1, Math.floor(n / full * H)), WOOD[4]);
  g.outline(0x1a1220); g.lip = -Math.min(H, Math.ceil(n / full * H)); return g;
});
export const egg = memo(function egg(u, c, crack = 0) {
  const g = new G(16, 18, 8, 14), R = ramp(c), s = small(u) ? .72 : 1;
  g.ell(0, -3.9 * s, 3.1 * s, 4 * s, CREAM, { bias: .2 }); g.ell(0, -3 * s, 3.5 * s, 3.1 * s, CREAM, { bias: 0 });
  g.dot(-2 * s, -3 * s, R[3]); g.dot(1, -5 * s, R[3]); g.dot(1 * s, -2 * s, R[2]); if (s === 1) { g.dot(0, -4, R[3]); g.dot(-1, -6, 0xffffff); }
  if (crack) { g.stamp(-3 * s, -5 * s, ['k.k.k.', '.k.k.k'], { k: 0x5a4658 }); }
  g.outline(0x2a2036); return g;
});
/** What is left in the nest of a merged work: the lower half of the egg, its teeth up. */
export const shell = memo(function shell(u, c) {
  const from = egg(u, c), g = new G(16, 18, 8, 14), mid = -Math.round((small(u) ? 3 : 4.2) * g.K);
  for (let k = 0; k < g.px.length; k++) { const x = k % g.w - g.ax, y = Math.floor(k / g.w) - g.ay, line = mid + (g.K > 1 ? [0, 1, 2, 3, 2, 1][(x + 600) % 6] : (x + 600) & 1); g.px[k] = y < line || from.px[k] < 0 ? -1 : y === line ? 0xffffff : from.px[k]; }
  return g;
});
export const letter = memo(() => { const g = new G(11, 9, 5, 4); g.stamp(-3, -2, ['wwwwwww', 'wgwwwgw', 'wwgrgww', 'wwwrwww', 'vvvvvvv'], { w: 0xfff6ec, g: 0xb7a2b4, r: M.red, v: 0xd3c0c8 }); if (g.K > 1) { g.stroke(-3, -2, .5, 1.2, 0xb7a2b4); g.stroke(3.9, -2, .5, 1.2, 0xb7a2b4); } g.outline(INK); return g; });

const CACHE = new Map();
export function bird(o) {
  const k = GRAIN + '|' + [o.u, o.c, o.pose, o.eye, o.led, o.role, o.scarf, o.d, o.f, o.air, o.twig, o.ruffled].join();
  let g = CACHE.get(k);
  if (!g) { if (CACHE.size > 4000) CACHE.clear(); g = o.role === 'chick' ? chick(o) : swallow(o); g.key = k; CACHE.set(k, g); }
  return g;
}
