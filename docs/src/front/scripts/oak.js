/* The oak and its birds, as in the screen saver of volee: the opening of the page, and the
   screen of the demo when the person presses `b`.
   The birds do what the agents of the demo do. Nothing is drawn while it is out of sight. */
import { $, look, site, still } from './base.js';
import { Demo } from '../demo/demo.js';
import { M, egg, grain, hash, mix, nest, shell } from './birds.js';
import { PALETTES } from '../demo/grid.js';
import { Tree } from '../demo/tree.js';
/* `bubble` is where a question is written; without one, the bird that asks has its sign.
   `melts`: where words are on the left of the drawing, it ends softly there.
   In volee it is always night: `hour` says when the drawing follows the theme of the page instead. */
function oak(cv, bubble, melts, hour) {
if (!cv) return { begin() {} };
const K = 2, clamp = (v, a, b) => Math.max(a, Math.min(b, v)), lerp = (a, b, q) => a + (b - a) * q, cx = cv.getContext('2d'), num = s => parseInt(s, 16);
let S = null, T = 0;
const SKIES = {
  dark: { sky: [0x15122c, 0x2b2350, 0x7a5583], hill: [0x372b57, 0x282049, 0x17142e], leaf: [0x101c22, 0x1a2d33, 0x26443f, 0x3a6152], bark: [0x1b1420, 0x35252f, 0x553c40, 0x805f52, 0xb08a6b] },
  light: { sky: [0xb5def4, 0xd0eaf6, 0xfff1d8], hill: [0xa9d6c4, 0x7dbd9c, 0x4f9c78], leaf: [0x2b6a4c, 0x3f8b50, 0x66ad58, 0xa3cf68], bark: [0x46302c, 0x6a4738, 0x8d6146, 0xb18258, 0xdeb47f] },
};
/* Where each bird sits: a branch, and how far along it. Two birds a branch, so that no bird, nest or
   bubble touches another bird, whatever it does. search-spike is at the end of its branch, under the
   open sky: its question is written above it. */
const SEATS = [['lead', 'top'], ['refunds', 0, .3], ['search-spike', 0, .78], ['refunds-web', 1, .27], ['refunds-api', 1, .76], ['slow-cart', 2, .28], ['notes', 2, .82], ['docs-fix', 3, .28], ['web-1.4.1', 3, .76]];
function plan() {
  const hero = cv.parentElement.getBoundingClientRect(), little = hero.width < 800, side = melts && hero.left > 0, P = little ? 2 : hero.height > 620 ? 4 : 3, W = Math.ceil(hero.width / P), H = Math.ceil(hero.height / P);
  const k = W < 170 ? .72 : W < 215 ? .86 : W < 250 ? 1 : 1.12, tx = W * (side ? .55 : .5), top = Math.max(little ? 34 : 38, H * .24), low = top + (H - top) * .4, r = side || !little ? .41 : .44;
  return { P, W, H, f: little ? 1.12 : 1.3, k, hero, small: false, side, tx, top, u: [1.5 * k, 1.15 * k, 1.05 * k], br: [[-1, low, W * r, 3.4], [1, low + 4, W * r, 3.2], [-1, H - 20, W * r, 4.2], [1, H - 14, W * r, 3.8]] };
}
const topline = (b, s) => b[1] + 7 * Math.max(0, 1 - s / 15) ** 2 - (s / b[2]) * 3 + Math.sin(s * .11 + b[1]) * .6;

function paint(L, theme) {
  const { W, H, tx } = L, w = W * K, h = H * K, px = new Int32Array(w * h), C = SKIES[theme], day = theme === 'light';
  const BAY = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5], hz = H * .86, n = 15;
  const F = (X, Y, c) => { X |= 0; Y |= 0; if (X >= 0 && Y >= 0 && X < w && Y < h) px[Y * w + X] = c; };
  const D = (x, y, c) => { for (let j = 0; j < K; j++) for (let i = 0; i < K; i++) F(Math.floor(x) * K + i, Math.floor(y) * K + j, c); };
  const band = i => { const q = i / (n - 1); return q < .6 ? mix(C.sky[0], C.sky[1], q / .6) : mix(C.sky[1], C.sky[2], (q - .6) / .4); };
  for (let Y = 0; Y < h; Y++) for (let X = 0; X < w; X++) { const v = Math.min(.999, Y / K / hz) * (n - 1), f = v % 1, e = f > .7 ? (f - .7) / .3 : 0; px[Y * w + X] = band(Math.floor(v) + (e * 16 > BAY[(Y & 3) * 4 + (X & 3)] ? 1 : 0)); }
  const stars = [];
  if (!day) for (let i = 0; i < W * .55; i++) {
    const x = hash(i * 7 + 1) * W, y = hash(i * 13 + 5) ** 1.3 * hz * .74, b = hash(i + 900), c = mix(b > .8 ? 0xfff1d6 : b > .4 ? 0xa9b4e8 : 0x5e6196, band(Math.min(n - 1, y / hz * n | 0)), .15);
    if (b > .8) { D(x, y, c); stars.push([x | 0, y | 0]); } else F(x * K, y * K, c);
  } else for (const [cx0, cy, s] of L.small ? [[W * .10, L.top + 8, .7]] : [[W * .46, 27, 1], [W * .93, 40, .8], [W * .06, H * .60, .9], [W * .36, H * .72, .7]]) {
    for (let Y = (cy - 9) * K; Y < (cy + 5) * K; Y++) for (let X = (cx0 - 26) * K; X < (cx0 + 26) * K; X++) {
      const a = X / K - cx0, b = Y / K - cy; let q = 9; for (const [u, v, r, t0] of [[-13, 0, 9, 4], [-3, -3, 11, 7], [9, -1, 11, 5], [17, 1, 6, 3]]) q = Math.min(q, Math.hypot((a - u * s) / r / s, (b - v * s) / t0 / s));
      if (q < 1 && b < 3 * s) F(X, Y, b > 1.6 * s ? 0xdcebf4 : 0xffffff);
    }
  }
  // moon behind the lead, or the sun low on the left of the tree
  const mr = L.small ? 9 : 15 * L.f, mx = tx + (L.small ? 26 : 34 * L.f) * (day && !L.small ? -1.5 : 1), my = L.top - (day ? -6 : 8);
  for (let Y = (my - mr * 2.4) * K | 0; Y < (my + mr * 2.4) * K; Y++) for (let X = (mx - mr * 2.4) * K | 0; X < (mx + mr * 2.4) * K; X++) {
    if (X < 0 || Y < 0 || X >= w || Y >= h) continue; const dx = (X + .5) / K - mx, dy = (Y + .5) / K - my, d = Math.hypot(dx, dy), o = px[Y * w + X];
    if (d < mr) {
      if (day) { px[Y * w + X] = d < mr * .82 ? 0xfff6cf : 0xffe59a; continue; }
      const s = Math.hypot(dx + mr * .28, dy + mr * .22) / mr + ((X + Y) & 1 ? .035 : -.035); let c = s < .82 ? 0xfff4dc : s < 1.02 ? 0xf1dfc9 : 0xcdb9c4;
      for (const [a, b, r] of [[-.3, .15, .2], [.25, -.35, .15], [.3, .4, .24], [-.15, -.5, .1], [-.55, -.2, .08], [-.05, .62, .1]]) if (Math.hypot(dx - a * mr, dy - b * mr) < r * mr) c = s < .82 ? 0xe3cfc4 : 0xbfa9b8;
      px[Y * w + X] = c;
    } else if (d < mr * 1.45) px[Y * w + X] = mix(o, day ? 0xfff3c0 : 0xcbb8ff, day ? .45 : .15); else if (d < mr * 2.1) px[Y * w + X] = mix(o, day ? 0xfff3c0 : 0xcbb8ff, day ? .2 : .06);
  }
  [[.80, 5, .021, 1], [.87, 4, .034, 4], [.945, 3, .026, 9]].forEach(([b, a, fr, ph], i) => { for (let X = 0; X < w; X++) {
    const x = X / K, y = Math.round(K * (H * b + Math.sin(x * fr + ph) * a + Math.sin(x * fr * 2.7 + ph * 2) * a * .4 - (i < 2 && hash((x / 1.4 | 0) + i * 500) > .45 ? hash((x / 1.4 | 0) * 3 + i) * 3.4 : 0)));
    for (let Y = y; Y < h; Y++) F(X, Y, Y < y + 1 ? mix(C.hill[i], C.sky[2], .3) : C.hill[i]);
  } });
  const clump = (x, y, rx, ry, sd, dim) => { for (let Y = Math.floor(y - ry - 2) * K; Y <= (y + ry + 2) * K; Y++) for (let X = Math.floor(x - rx - 2) * K; X <= (x + rx + 2) * K; X++) {
    const e = ((X + .5) / K - x) / rx, f = ((Y + .5) / K - y) / ry, a = Math.atan2(f, e), d = Math.hypot(e, f); if (d > .86 + .13 * Math.sin(a * 5 + sd) + .1 * Math.sin(a * 11 + sd * 3) + .05 * Math.sin(a * 27 + sd)) continue;
    const g = hash(((X + (Y >> 1)) >> 1) * 91 + (Y >> 1) * 517 + sd), v = -e * .45 - f * .8 + (g - .5) * .8; F(X, Y, C.leaf[clamp((v > .72 ? 3 : v > .18 ? 2 : v > -.42 ? 1 : 0) - dim, 0, 3)]);
  } };
  const k = L.small ? .62 : L.f, kt = L.small ? .7 : L.f;
  for (const b of L.br) for (const [q, i] of [[.93, 0], [.72, 1], [.5, 2], [.28, 3]]) clump(tx + b[0] * b[2] * q, topline(b, b[2] * q) - (i % 2 ? 11 : 7) * k, (i ? 19 : 13) * k, (i % 2 ? 11 : 9) * k, b[1] + i * 9 + (L.f > 1 ? 4 : 0), 1);
  const r = L.u[0] * 11; clump(tx - r * 1.2, L.top - r * .2, r * 1.3, r * .9, 3, 0); clump(tx + r * 1.25, L.top - r * .1, r * 1.25, r * .85, 8, 0); clump(tx, L.top - r * 1.05, r * 1.4, r * .85, 5, 1); clump(tx, L.top + r * .35, r * 1.8, r * .55, 6, 1);
  for (let Y = Math.floor(L.top) * K; Y < h; Y++) { const y = Y / K, q = (y - L.top) / (H - L.top), hw = lerp(3, 8.5, q) * kt + (q > .86 ? (q - .86) * 34 * k : 0), sw = Math.sin(y * .05) * 1.4;
    for (let X = Math.floor((tx + sw - hw) * K); X < (tx + sw + hw) * K; X++) { const e = ((X + .5) / K - tx - sw) / hw + ((X + Y) & 1 ? .07 : -.07), g = hash(X * 31 + ((Y + X * 3) >> 3) * 77); F(X, Y, C.bark[e < -.78 ? 3 : e < -.1 ? (g > .72 ? 3 : 2) : e < .5 ? (g > .75 ? 2 : 1) : g > .8 ? 1 : 0]); } }
  for (const b of L.br) for (let s = 0; s <= b[2]; s += 1 / K) {
    const X = Math.round((tx + b[0] * s) * K), Y = Math.round(topline(b, s) * K), th = Math.max(2 * K, Math.round(K * (lerp(b[3], 1.6, s / b[2]) + Math.max(0, 1 - s / 11) * 4 * k)));
    for (let j = 0; j < th; j++) { const g = hash((X >> 1) * 17 + j * 5), z = j / th; F(X, Y + j, C.bark[j === 0 ? (g > .3 ? 4 : 3) : j === th - 1 ? 0 : j === 1 ? 3 : z < .45 ? (g > .5 ? 2 : 1) : g > .6 ? 1 : 0]); }
  }
  for (let I = -13 * K * kt | 0; I <= 13 * K * kt; I++) for (let j = 0; j < 3 * K; j++) F(tx * K + I, L.top * K + j, C.bark[j === 0 ? 4 : j < 3 ? 3 : 1]);
  for (const b of L.br) for (let i = 0; i < 9; i++) { const s = b[2] * (.3 + hash(b[1] + i * 3) * .68), X = Math.floor((tx + b[0] * s) * K), Y = Math.round((topline(b, s) + 3) * K); for (const [a, d, c] of [[0, 0, 3], [1, 0, 3], [1, 1, 2], [0, 1, 2], [2, 1, 2], [1, 2, 1]]) F(X + a, Y + d, C.leaf[c]); }
  /* The drawing melts into the plain ground of the words, on its left. */
  if (L.side) { const to = w * .13; for (let Y = 0; Y < h; Y++) for (let X = 0; X < to; X++) if (X / to * 17 < BAY[(Y >> 1 & 3) * 4 + (X >> 1 & 3)] + 1) px[Y * w + X] = C.sky[0]; }
  return { px, w, h, stars };
}

function layout() {
  const L = plan(); if (L.W < 40 || L.H < 40) return; const key = [L.W, L.H, hour()].join(); if (S && S.key === key) return; grain(K);
  S = { ...L, key, bg: paint(L, hour()) }; cv.width = S.bg.w; cv.height = S.bg.h; cv.style.width = S.bg.w * S.P / K + 'px'; cv.style.height = S.bg.h * S.P / K + 'px'; S.im = new ImageData(S.bg.w, S.bg.h);
  S.birds = SEATS.map(([id, at, q], i) => {
    const a = Demo.E.agent(id), role = a.role === 'lead' ? 'lead' : a.role === 'mission' ? 'coord' : 'worker', b = S.br[at], u = S.u[['lead', 'coord', 'worker'].indexOf(role)], s = b ? b[2] * q : 0;
    return { id, u, role, c: num(PALETTES.dark[a.coat]), coat: num(PALETTES.dark[a.coat]), scarf: num(PALETTES.dark[a.scarf ?? a.coat]), off: i * 7, nest: 0, x: b ? S.tx + b[0] * s : S.tx, y: b ? topline(b, s) : S.top, d: b ? b[0] : -1, nx: b ? S.tx + b[0] * (s + 13 * u) : 0, ny: b ? topline(b, s + 13 * u) : 0 };
  });
}
/* The question of search-spike, in words above its head: the one that waits on the screen below. */
const asks = () => bubble && Demo.E.agent('search-spike').ask?.kind === 'question';
function speech() {
  if (!bubble) return;  bubble.hidden = !asks(); if (bubble.hidden) return; const b = S.birds.find(x => x.id === 'search-spike'), w = bubble.offsetWidth, x = b.x * S.P, left = Math.max(8, Math.min(S.hero.width - w - 8, x - w * .55));
  bubble.style.cssText = `left:${Math.round(left)}px;top:${Math.round((b.y - 27 * S.k) * S.P)}px;--tail:${Math.round(x - left)}px`;
}
function draw() {
  if (!S) return; const { w, h } = S.bg, px = new Int32Array(S.bg.px);
  const dot = (x, y, c) => { x = Math.round(x); y = Math.round(y); for (let j = 0; j < K; j++) for (let i = 0; i < K; i++) { const X = x * K + i, Y = y * K + j; if (X >= 0 && Y >= 0 && X < w && Y < h) px[Y * w + X] = c; } };
  const blit = (g, x, y) => { x = Math.round(x * K) - g.ax; y = Math.round(y * K) - g.ay; for (let j = 0, k = 0; j < g.h; j++) for (let i = 0; i < g.w; i++, k++) { const c = g.px[k], X = x + i, Y = y + j; if (c >= 0 && X >= 0 && Y >= 0 && X < w && Y < h) px[Y * w + X] = c; } };
  if (S.bg.stars.length && !still()) for (let i = 0; i < 3; i++) { const e = S.bg.stars[(Math.floor(T / 14) * 5 + i * 7) % S.bg.stars.length]; if (T % 14 < 6) dot(e[0], e[1], 0xffffff); }
  for (const b of S.birds) if (b.nest) { if (b.state === 'done') blit(egg(b.u, b.c), b.nx, b.ny - 4); if (b.state === 'merged') blit(shell(b.u, b.c), b.nx, b.ny - 5); blit(nest(b.u, b.nest, b.off + 3), b.nx, b.ny); }
  for (const b of S.birds) {
    const { sprite: g, dy } = look(b, T); blit(g, b.x, b.y + dy); b.top = b.y + g.top;
    if (b.state === 'sleep') { const q = still() ? 14 : (T + b.off) % 30; if (q < 24) ['###', '..#', '.#.', '###'].forEach((l, j) => [...l].forEach((c, i) => c === '#' && dot(b.x + b.d * (6 + q / 8) + i, b.y + g.top - 4 - (q >> 2) + j, hour() === 'light' ? 0x4a3a86 : M.lavender))); }
    if (b.state === 'wait' && !(b.id === 'search-spike' && asks())) { const X = b.x - 2, Y = b.y + g.top - (S.small ? 8 : 11); const m = ['.rrrrrrr.', 'rrwwwwwrr', 'rrrrrrwwr', 'rrrrwwwrr', 'rrrrrrrrr', 'rrrrwwrrr', '.rrrrrrr.', '....rr...']; m.forEach((l, j) => [...l].forEach((c, i) => c !== '.' && dot(X - 3 + i, Y - 5 + j, c === 'w' ? 0xffffff : 0xc92c4f))); }
  }
  const d = S.im.data; for (let i = 0, j = 0; i < px.length; i++, j += 4) { const c = px[i]; d[j] = c >> 16; d[j + 1] = c >> 8 & 255; d[j + 2] = c & 255; d[j + 3] = 255; }
  cx.putImageData(S.im, 0, 0);
}
/* A new posture costs a few milliseconds: none is drawn while the page moves. */
let moved = -1e9;
function tick() {
  const r = cv.getBoundingClientRect(); if (!cv.offsetParent || r.bottom < 0 || r.top > innerHeight) return; layout(); if (!S) return; grain(K); if (!still()) T++;
  /* An egg is commits to read: a result with none sleeps, as in volee. */
  for (const b of S.birds) { const a = Demo.E.agent(b.id); b.state = Tree.waits(a) ? 'wait' : ({ working: 'work', finished: 'done', merged: 'merged', result: 'sleep', idle: 'sleep' })[a.status] ?? 'watch'; b.c = b.state === 'wait' ? M.red : b.coat; /* nobody wears red: it says who waits */ b.nest = b.role === 'worker' && b.state === 'work' ? 6 + Math.floor(T / 60) % 12 : ['done', 'merged'].includes(b.state) && b.role !== 'lead' ? 14 : 0; }
  draw(); speech();
}
return { SKIES, get scene() { return S; }, begin() { site.on.theme.push(tick); site.on.tick.push(f => { if (f === true || performance.now() - moved > 160) tick(); }); new ResizeObserver(tick).observe(cv.parentElement); addEventListener('scroll', () => { moved = performance.now(); if (still()) tick(); }, { passive: true }); tick(); } };
}
export const Oak = oak($('#oak'), $('#ask-bird'), true, () => site.theme), Birds = oak($('#birds'), null, false, () => 'dark');
