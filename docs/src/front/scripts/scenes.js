/* The oak goes on down the page: three small skies, the night first and the morning last (in
   the light theme, noon first and the evening last). A letter comes, a nest is woven, the
   birds come home. The words of the page are never over a sky. */
import { $, site, still } from './base.js';
import { Demo } from '../demo/demo.js';
import { GRAIN, LED, M, bird, grain, hash, letter, mix, nest } from './birds.js';
import { Oak } from './oak.js';
import { PALETTES } from '../demo/grid.js';
import { Walk } from './walk.js';
export const Scenes = (() => {
  const K = 2, P = 4, num = s => parseInt(s, 16), lerp = (a, b, q) => a + (b - a) * q, { clamp } = Walk, ease = q => q * q * (3 - 2 * q);
  const HOURS = {
    dark: { ask: [[0x191639, 0x342a64, 0x8b6093], [0x3c2f61, 0x2b2350, 0x1a1636], 1], away: [[0x2b2e69, 0x69599b, 0xd98f9c], [0x55417b, 0x3c3063, 0x261f48], .3], home: [[0x6c7cbd, 0xd59db7, 0xffdca6], [0x8b6b99, 0x604d81, 0x3b3361], 0] },
    light: { ask: [[0x86cbf0, 0xb9e2f6, 0xe6f6fb], [0xa9d6c4, 0x7dbd9c, 0x4f9c78], 0], away: [[0x93c2e8, 0xf0dcc4, 0xffd291], [0xb7c48f, 0x8aa86f, 0x5d8257], 0], home: [[0x6b78b6, 0xd78ea6, 0xffbf79], [0x9b7ca1, 0x6f5d8d, 0x463d6c], 0] },
  };
  const BAY = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
  /* The sky, the hills and one branch, once for a size and a theme. */
  function paint(w, h, which, bough) {
    const [sky, hill, stars] = HOURS[site.theme][which], C = Oak.SKIES[site.theme], px = new Int32Array(w * h), n = 13, hz = h * .84, W = w / K, H = h / K;
    const band = i => { const q = i / (n - 1); return q < .55 ? mix(sky[0], sky[1], q / .55) : mix(sky[1], sky[2], (q - .55) / .45); }, F = (X, Y, c) => { X |= 0; Y |= 0; if (X >= 0 && Y >= 0 && X < w && Y < h) px[Y * w + X] = c; };
    for (let Y = 0; Y < h; Y++) { const v = Math.min(.999, Y / hz) * (n - 1), f = v % 1, e = f > .7 ? (f - .7) / .3 * 16 : 0, a = band(Math.floor(v)), b = band(Math.floor(v) + 1); for (let X = 0; X < w; X++) px[Y * w + X] = e > BAY[(Y & 3) * 4 + (X & 3)] ? b : a; }
    for (let i = 0; i < W * .3 * stars; i++) { const b = hash(i + 77); F(hash(i * 7 + 3) * w, hash(i * 13 + 8) ** 1.2 * h * .6, b > .7 ? 0xfff1d6 : 0x9aa2dc); }
    if (which === 'home') { const r = 11 * K, X0 = w * .83, Y0 = h * .62; for (let Y = -r * 2 | 0; Y < r * 2; Y++) for (let X = -r * 2 | 0; X < r * 2; X++) { const d = Math.hypot(X, Y), x = X0 + X | 0, y = Y0 + Y | 0; if (x < 0 || y < 0 || x >= w || y >= h) continue; if (d < r) px[y * w + x] = d < r * .8 ? 0xfff6cf : 0xffe59a; else if (d < r * 1.5) px[y * w + x] = mix(px[y * w + x], 0xfff3c0, .35); } }
    [[.76, 5, .021, 1], [.85, 4, .034, 4], [.94, 3, .026, 9]].forEach(([b, a, fr, ph], i) => { for (let X = 0; X < w; X++) { const x = X / K, y = Math.round(K * (H * b + Math.sin(x * fr + ph) * a + Math.sin(x * fr * 2.7 + ph * 2) * a * .4 - (i < 2 && hash((x / 1.4 | 0) + i * 500) > .5 ? hash((x / 1.4 | 0) * 3 + i) * 3 : 0))); for (let Y = Math.max(0, y); Y < h; Y++) px[Y * w + X] = hill[i]; } });
    const { x0, x1, d } = bough, long = x1 - x0, top = x => bough.y + Math.sin(x * .07 + 2) * .8 - (d > 0 ? x - x0 : x1 - x) / long * 2;
    const clump = (x, y, rx, ry, sd) => { for (let Y = (y - ry - 2) * K | 0; Y <= (y + ry + 2) * K; Y++) for (let X = (x - rx - 2) * K | 0; X <= (x + rx + 2) * K; X++) { const e = (X / K - x) / rx, f = (Y / K - y) / ry, a = Math.atan2(f, e), g = hash((X >> 1) * 91 + (Y >> 1) * 517 + sd); if (Math.hypot(e, f) > .86 + .13 * Math.sin(a * 5 + sd) + .1 * Math.sin(a * 11 + sd * 3)) continue; const v = -e * .45 - f * .8 + (g - .5) * .8; F(X, Y, C.leaf[v > .72 ? 3 : v > .18 ? 2 : v > -.42 ? 1 : 0]); } };
    const root = d > 0 ? x0 : x1; for (const [s, y, rx, ry] of [[4, -13, 15, 11], [16, -6, 11, 7]]) clump(root + d * s, bough.y + y, rx, ry, s + 3);
    for (let X = Math.max(0, x0 * K | 0); X < Math.min(w, x1 * K); X++) { const x = X / K, s = (d > 0 ? x - x0 : x1 - x) / long, Y = Math.round(top(x) * K), th = Math.max(4, Math.round(K * lerp(4.4, 1.6, s))); for (let j = 0; j < th; j++) { const g = hash((X >> 1) * 17 + j * 5), z = j / th; F(X, Y + j, C.bark[j === 0 ? (g > .3 ? 4 : 3) : j === th - 1 ? 0 : j === 1 ? 3 : z < .45 ? (g > .5 ? 2 : 1) : g > .6 ? 1 : 0]); } }
    for (let i = 0; i < long / 18; i++) { const x = x0 + long * (.2 + hash(i * 3 + 5) * .76), X = x * K | 0, Y = Math.round((top(x) + 3) * K); for (const [a, b, c] of [[0, 0, 3], [1, 0, 3], [1, 1, 2], [0, 1, 2], [2, 1, 2], [1, 2, 1]]) F(X + a, Y + b, C.leaf[c]); }
    return { px, top };
  }
  function scene(id, which, bough, act) {
    const cv = $(id); if (!cv) return; const box = cv.parentElement, cx = cv.getContext('2d'); let S = null;
    function ready() {
      const W = Math.ceil(box.clientWidth / P), H = Math.ceil(box.clientHeight / P), key = [W, H, site.theme].join(); if (!W || !H) return null; if (S?.key === key) return S; const old = GRAIN; grain(K); const w = W * K, h = H * K, b = bough(W, H);
      S = { key, W, H, w, h, b, ...paint(w, h, which, b), im: new ImageData(w, h) }; cv.width = w; cv.height = h; cv.style.width = W * P + 'px'; cv.style.height = H * P + 'px'; grain(old); return S;
    }
    function draw(p) {
      if (!ready()) return; const old = GRAIN; grain(K); const { w, h } = S, px = S.px.slice();
      const blit = (g, x, y) => { x = Math.round(x * K) - g.ax; y = Math.round(y * K) - g.ay; for (let j = 0, k = 0; j < g.h; j++) for (let i = 0; i < g.w; i++, k++) { const c = g.px[k], X = x + i, Y = y + j; if (c >= 0 && X >= 0 && Y >= 0 && X < w && Y < h) px[Y * w + X] = c; } };
      act(S, p, blit, box); grain(old); const d = new Int32Array(S.im.data.buffer); for (let i = 0; i < px.length; i++) { const c = px[i]; d[i] = 0xff000000 | (c & 255) << 16 | c & 0xff00 | c >> 16; } cx.putImageData(S.im, 0, 0);
    }
    Walk.add(box, draw);
    /* Every bird this scene shows, drawn before it is needed: one costs more than a frame. */
    let k = -1; return () => { if (k < 0) { k = 0; return ready() !== null; } const old = GRAIN, until = performance.now() + 5; grain(K); while (k <= 100 && performance.now() < until) act(S, k++ / 100, () => {}, null); grain(old); return k <= 100; };
  }
  const who = id => { const a = Demo.E.agent(id); return { c: num(PALETTES.dark[a.coat]), scarf: num(PALETTES.dark[a.scarf ?? a.coat]), role: a.role === 'lead' ? 'lead' : a.role === 'mission' ? 'coord' : 'worker' }; };
  const WINGS = ['up', 'mid', 'down', 'mid'], fly = (a, u, q, d) => bird({ u, ...a, pose: WINGS[Math.floor(q) % 4], eye: 'open', f: 0, twig: 0, led: LED.fly, air: true, d });

  /* The bird that carries a letter, between the demo and the question: in the margin, where no word is. */
  const post = $('#post'); let last = -1;
  function carry() {
    const from = $('#problem').getBoundingClientRect().top, to = $('#ask').getBoundingClientRect().top, H = innerHeight, side = (innerWidth - $('#missions').clientWidth) / 2, y = H * .42, on = side >= 74 && !still() && from < y && to > y; if (post.hidden === on) post.hidden = !on; if (!on) return;
    const q = Math.floor((y - from) / 34); post.style.transform = `translate(${Math.round(Math.sin((y - from) / 170) * 3)}px,${Math.round(y)}px)`; if (q === last) return; last = q;
    const old = GRAIN; grain(K); const g = fly({ ...who('search-spike'), c: M.red }, 1, q, -1), m = letter(), w = 52 * K, h = 44 * K, im = new ImageData(w, h); post.width = w; post.height = h; post.style.width = w * P / K * .5 + 'px';
    for (const [s, ox, oy] of [[g, w * .55, h * .72], [m, w * .27, h * .74]]) s.px.forEach((c, k) => { if (c < 0) return; const x = Math.round(ox) - s.ax + k % s.w, y = Math.round(oy) - s.ay + (k / s.w | 0), i = (y * w + x) * 4; if (x < 0 || y < 0 || x >= w || y >= h) return; im.data[i] = c >> 16; im.data[i + 1] = c >> 8 & 255; im.data[i + 2] = c & 255; im.data[i + 3] = 255; });
    post.getContext('2d').putImageData(im, 0, 0); grain(old);
  }

  function begin() {
    const sheet = $('#letter');
    const ready = [
      /* The letter comes down with its bird, then opens on the question. */
      scene('#sky-ask', 'ask', (W, H) => ({ x0: -4, x1: W * .56, y: H - 13, d: 1 }), (S, p, blit, seen) => {
        const x = Math.min(46, S.W * .3), y = S.top(x), q = ease(clamp(p / .62)), a = { ...who('search-spike'), c: M.red }, down = p >= .62, bx = lerp(S.W * 1.06, x, q), by = lerp(-4, y, q ** 1.6) - Math.sin(q * Math.PI) * 5;
        blit(down ? bird({ u: 1.3, ...a, pose: 'sit', eye: 'wide', f: 0, twig: 0, led: LED.wait, d: 1 }) : fly(a, 1.3, p * 26, -1), bx, by); if (!down) blit(letter(), bx - 9, by - 5);
        if (seen) sheet.style.setProperty('--open', clamp((p - .62) / .36).toFixed(3));
      }),
      /* One twig after the other. */
      scene('#sky-away', 'away', (W, H) => ({ x0: -4, x1: W * .86, y: H - 13, d: 1 }), (S, p, blit) => {
        const x = Math.min(S.W * .36, 58), n = Math.round(p * 18), a = who('refunds-web'), done = n >= 18, at = done ? 0 : Math.floor(p * 54) % 3; blit(nest(1.5, Math.max(1, n), 5), x + 27, S.top(x + 27) + 1);
        blit(bird({ u: 1.6, ...a, pose: done ? 'proud' : at === 1 ? 'peck' : 'sit', eye: done ? 'happy' : 'open', f: at, twig: at === 0 && !done ? 1 : 0, led: done ? LED.done : LED.work, d: 1 }), x, S.top(x));
      }),
      /* They all come home, one after the other. */
      scene('#sky-home', 'home', (W, H) => ({ x0: -4, x1: W * .98, y: H - 11, d: 1 }), (S, p, blit) => {
        const team = ['lead', 'refunds', 'refunds-api', 'refunds-web', 'slow-cart', 'docs-fix', 'web-1.4.1', 'notes', 'search-spike'], n = Math.min(team.length, Math.floor((S.W - 34) / 27)), gap = Math.min(31, (S.W - 34) / n);
        for (let i = 0; i < n; i++) { const a = who(team[i]), x = 30 + gap * (i + .3), y = S.top(x), q = clamp((p - .06 * i) / (1 - .06 * (n - 1))), e = ease(q), d = i % 3 === 1 ? -1 : 1, u = [1.25, 1.1, .95][['lead', 'coord', 'worker'].indexOf(a.role)]; if (q <= 0) continue; if (q < 1) blit(fly(a, u, p * 30 + i, 1), lerp(x - S.W * .32 - 12, x, e), lerp(-12, y, e ** 1.4)); else blit(bird({ u, ...a, pose: 'sit', eye: 'happy', f: 0, twig: 0, led: LED.watch, d }), x, y); }
      }),
    ];
    let asked = false; addEventListener('scroll', () => { if (!asked) { asked = true; requestAnimationFrame(() => { asked = false; carry(); }); } }, { passive: true }); carry();
    /* All this is made while the page rests and nobody scrolls, a little at a time. */
    let moved = 0; addEventListener('scroll', () => { moved = performance.now(); }, { passive: true }); let k = 0; ready.unshift(() => { const old = GRAIN; grain(K); fly({ ...who('search-spike'), c: M.red }, 1, k, -1); grain(old); return ++k < 3; });
    const rest = window.requestIdleCallback ?? (f => setTimeout(f, 60)), work = () => { if (performance.now() - moved < 400) return setTimeout(work, 300); if (!ready[0]?.()) ready.shift(); if (ready.length) rest(work); }; setTimeout(work, 600);
  }
  return { begin };
})();
