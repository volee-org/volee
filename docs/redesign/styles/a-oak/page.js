'use strict';
Object.assign(FR, {
  h1: 'Voyez quel agent a besoin de vous', sameh: 'Le même moment, dans votre terminal',
  scene: 'Un chêne. En haut, captain, le lead. Sur les branches, son équipe : crossings mène la mission, search tresse son nid, map dort, tickets se tient à côté d’un œuf parce que son travail est fini, et timetable est devenu rouge parce qu’il a une question pour vous.',
  termalt: 'Dessin de volee dans un terminal : la liste des agents à gauche, leur arbre à droite, et la question de timetable.',
});
const K = 2; grain(K); // two fine pixels for one pixel of the drawing, on each side
const clamp = (v, a, b) => Math.max(a, Math.min(b, v)), lerp = (a, b, q) => a + (b - a) * q;
const SKIES = {
  dark: { sky: [0x15122c, 0x2b2350, 0x7a5583], hill: [0x372b57, 0x282049, 0x17142e], leaf: [0x101c22, 0x1a2d33, 0x26443f, 0x3a6152], bark: [0x1b1420, 0x35252f, 0x553c40, 0x805f52, 0xb08a6b] },
  light: { sky: [0x86c9ee, 0xc3e6f7, 0xfff1d8], hill: [0xa9d6c4, 0x7dbd9c, 0x4f9c78], leaf: [0x2b6a4c, 0x3f8b50, 0x66ad58, 0xa3cf68], bark: [0x46302c, 0x6a4738, 0x8d6146, 0xb18258, 0xdeb47f] },
};
const cv = $('#sky'), cx = cv.getContext('2d');
let S = null, T = 0, answer = 0, fly = null;

// ------------------------------------------------------------------ the picture that does not move
// Positions in pixels of the drawing. The trunk and the birds are placed from the box "stage".
function plan() {
  const hero = $('.hero').getBoundingClientRect(), st = $('#stage').getBoundingClientRect(), small = hero.width <= 860, U = zoom(), P = small ? 3 : U >= 1.5 ? 6 : 4, f = small ? 1 : 4 * U / P;
  const W = Math.ceil(hero.width / P), H = Math.ceil(hero.height / P), x0 = (st.left - hero.left) / P, y0 = (st.top - hero.top) / P, w = st.width / P, h = st.height / P;
  const L = small
    ? { tx: x0 + w * .60, top: y0 + 27, u: [1.05, .9, .92], br: [[-1, y0 + 64, w * .56, 2.6], [1, y0 + 58, w * .5, 2.4]],
      who: [['captain', 'top'], ['timetable', 0, w * .37], ['tickets', 1, w * .23]] }
    : { tx: x0 + w * .60, top: y0 + 38 * f, u: [1.5 * f, 1.2 * f, 1.12 * f], br: [[-1, y0 + 74 * f, w * .52, 3.6 * f], [1, y0 + 78 * f, w * .42, 3.4 * f], [-1, y0 + h - 13 * f, w * .58, 4.6 * f], [1, y0 + h - 5 * f, w * .42, 4.2 * f]],
      who: [['captain', 'top'], ['crossings', 0, w * .16], ['search', 0, w * .40], ['map', 1, w * .24], ['timetable', 2, w * .30], ['tickets', 3, w * .21]] };
  return { P, W, H, f, hero, small, ...L };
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
  const texts = $$('.top > *, h1, .sub, .needs, .doors').map(e => { const r = e.getBoundingClientRect(), o = L.hero; return [(r.left - o.left) / L.P - 3, (r.top - o.top) / L.P - 2, (r.right - o.left) / L.P + 3, (r.bottom - o.top) / L.P + 2]; });
  if (!day) for (let i = 0; i < W * .55; i++) {
    const x = hash(i * 7 + 1) * W, y = hash(i * 13 + 5) ** 1.3 * hz * .74, b = hash(i + 900), c = mix(b > .8 ? 0xfff1d6 : b > .4 ? 0xa9b4e8 : 0x5e6196, band(Math.min(n - 1, y / hz * n | 0)), .15);
    if (texts.some(r => x > r[0] && x < r[2] && y > r[1] && y < r[3])) continue; // no star behind a word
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
  return { px, w, h, stars };
}

// ------------------------------------------------------------------ the team
const TEAM = {
  captain: { role: 'lead', c: M.mauve, state: 'watch', off: 3, u: 0, d: -1 }, crossings: { role: 'coord', scarf: M.sky, c: M.pink, state: 'watch', off: 11, u: 1 },
  search: { role: 'worker', c: M.yellow, state: 'work', off: 0, u: 2, nest: 9 }, map: { role: 'worker', c: M.sapphire, state: 'sleep', off: 17, u: 2, nest: 14 },
  timetable: { role: 'worker', c: M.blue, state: 'wait', off: 7, u: 2, nest: 6 }, tickets: { role: 'worker', c: M.green, state: 'done', off: 22, u: 2, nest: 18 },
};
function layout() {
  const L = plan(); if (!L.W || !L.H) return;
  const key = [L.W, L.H, L.tx | 0, L.top | 0, site.theme].join(); if (S && S.key === key) return;
  S = { ...L, key, bg: paint(L, site.theme) };
  cv.width = S.bg.w; cv.height = S.bg.h; cv.style.width = S.bg.w * S.P / K + 'px'; cv.style.height = S.bg.h * S.P / K + 'px';
  S.im = new ImageData(S.bg.w, S.bg.h); S.birds = [];
  for (const [name, at, s] of S.who) { const o = TEAM[name], b = S.br[at], u = S.u[o.u]; S.birds.push({ ...o, name, u, nest: o.nest, x: b ? S.tx + b[0] * s : S.tx, y: b ? topline(b, s) : S.top, d: o.d || b[0], nx: b ? S.tx + b[0] * (s + 14 * u) : 0, ny: b ? topline(b, s + 14 * u) : 0 }); }
  const st = $('#stage').getBoundingClientRect();
  $('#tags').innerHTML = S.birds.map(b => `<span class="tag${b.name === 'timetable' && !answer ? ' call' : ''}" style="left:${Math.round((b.x + (b.nest ? b.d * 5 : 0)) * S.P + S.hero.left - st.left)}px;top:${Math.round((b.y + (b.role === 'lead' ? 5 : 6)) * S.P + S.hero.top - st.top)}px">${b.name}</span>`).join('');
  const a = S.birds.find(b => b.name === 'timetable'), q = $('#ask').getBoundingClientRect(); $('#ask').style.setProperty('--beak', Math.round(clamp(a.x * S.P + S.hero.left - q.left - 8, 16, q.width - 40)) + 'px');
  if (!fly) settle(); draw();
}
function settle() { const a = S && S.birds.find(b => b.name === 'timetable'); if (a) { a.state = answer ? 'work' : 'wait'; a.nest = answer ? 9 : 6; } for (const g of $$('.tag')) g.classList.toggle('call', g.textContent === 'timetable' && !answer); }

function draw() {
  if (!S) return; const { w, h } = S.bg, px = new Int32Array(S.bg.px);
  const dot = (x, y, c) => { x = Math.round(x); y = Math.round(y); for (let j = 0; j < K; j++) for (let i = 0; i < K; i++) { const X = x * K + i, Y = y * K + j; if (X >= 0 && Y >= 0 && X < w && Y < h) px[Y * w + X] = c; } };
  const blit = (g, x, y) => { x = Math.round(x * K) - g.ax; y = Math.round(y * K) - g.ay; for (let j = 0, k = 0; j < g.h; j++) for (let i = 0; i < g.w; i++, k++) { const c = g.px[k], X = x + i, Y = y + j; if (c >= 0 && X >= 0 && Y >= 0 && X < w && Y < h) px[Y * w + X] = c; } };
  if (S.bg.stars.length && !still()) for (let i = 0; i < 3; i++) { const e = S.bg.stars[(Math.floor(T / 14) * 5 + i * 7) % S.bg.stars.length]; if (T % 14 < 6) dot(e[0], e[1], 0xffffff); }
  for (const b of S.birds) if (b.nest) { if (b.state === 'done') blit(egg(b.u, b.c), b.nx, b.ny - 4); blit(nest(b.u, b.nest, b.off + 3), b.nx, b.ny); }
  for (const b of S.birds) {
    const { sprite: g, dy } = look(b, T); blit(g, b.x, b.y + dy); b.top = b.y + g.top;
    if (b.state === 'sleep') { const q = still() ? 14 : (T + b.off) % 30; if (q < 24) ['###', '..#', '.#.', '###'].forEach((l, j) => [...l].forEach((c, i) => c === '#' && dot(b.x + b.d * (6 + q / 8) + i, b.y + g.top - 4 - (q >> 2) + j, site.theme === 'light' ? 0x4a3a86 : M.lavender))); }
    if (b.state === 'wait') { const X = b.x - 2, Y = b.y + g.top - (S.small ? 8 : 11); const m = ['.rrrrrrr.', 'rrwwwwwrr', 'rrrrrrwwr', 'rrrrwwwrr', 'rrrrrrrrr', 'rrrrwwrrr', '.rrrrrrr.', '....rr...']; m.forEach((l, j) => [...l].forEach((c, i) => c !== '.' && dot(X - 3 + i, Y - 5 + j, c === 'w' ? 0xffffff : 0xc92c4f))); }
  }
  if (fly) { const q = Math.min(1, fly.t / fly.n), e = q < .5 ? 2 * q * q : 1 - (2 - 2 * q) ** 2 / 2; blit(letter(), lerp(fly.x0, fly.x1, e), lerp(fly.y0, fly.y1, e) - Math.sin(e * Math.PI) * 14); }
  const d = S.im.data; for (let i = 0, j = 0; i < px.length; i++, j += 4) { const c = px[i]; d[j] = c >> 16; d[j + 1] = c >> 8 & 255; d[j + 2] = c & 255; d[j + 3] = 255; }
  cx.putImageData(S.im, 0, 0);
}
function tick(forced) {
  if (forced) return layout() || draw(); T++;
  if (fly && ++fly.t > fly.n) { fly = null; land(); }
  if (S) for (const b of S.birds) if (b.state === 'work' && (T + b.off) % 90 === 24 && b.nest < 16) b.nest++;
  draw();
}

// ------------------------------------------------------------------ the question
function words() {
  $('#askl').textContent = answer ? t('has your answer', 'a votre réponse') : t('asks you a question', 'vous pose une question');
  $('#reply').textContent = answer === 2 ? t('Local time, then. I will handle the day the clock changes.', 'Heure locale, alors. Je m’occupe du jour où l’heure change.') : t('UTC it is. I carry on.', 'Va pour l’heure universelle. Je continue.');
  drawTerminal($('#term'), answer); drawTerminal($('#peek'), answer, true);
}
function land() { settle(); const a = S && S.birds.find(b => b.name === 'timetable'); if (a) a.joy = T + 34; draw(); }
function give(n) {
  if (answer) return; answer = n; $('.hero').style.minHeight = $('.hero').offsetHeight + 'px'; words(); // the page does not jump
  $('#open').hidden = true; $('#closed').hidden = false; $('#ask').classList.add('calm'); $('#again').focus({ preventScroll: true });
  say('timetable: ' + $('#reply').textContent);
  const a = S && S.birds.find(b => b.name === 'timetable');
  if (!a || still()) return land();
  const q = $('#ask').getBoundingClientRect(), r = $('.hero').getBoundingClientRect(); fly = { t: 0, n: 13, x0: (q.left - r.left + 60) / S.P, y0: (q.top - r.top) / S.P, x1: a.x + a.d * 8, y1: a.y - 12 };
}
function again() { answer = 0; $('.hero').style.minHeight = ''; fly = null; words(); $('#open').hidden = false; $('#closed').hidden = true; $('#ask').classList.remove('calm'); settle(); draw(); $('.answer').focus({ preventScroll: true }); }

for (const b of $$('[data-answer]')) b.addEventListener('click', () => give(+b.dataset.answer));
$('#again').addEventListener('click', again);
$('#ask').addEventListener('keydown', e => { if (!answer && !e.metaKey && !e.ctrlKey && !e.altKey && (e.key === '1' || e.key === '2')) { e.preventDefault(); give(+e.key); } });
$('#demo').addEventListener('click', () => { if (answer) again(); $('#ask').scrollIntoView({ block: 'nearest', behavior: still() ? 'auto' : 'smooth' }); $('.answer').focus({ preventScroll: true }); });
site.on.lang.push(() => { words(); layout(); }); site.on.theme.push(() => layout()); site.on.tick.push(tick);
start();
new ResizeObserver(() => { layout(); drawTerminal($('#term'), answer); }).observe($('.hero'));
document.fonts.ready.then(() => layout());
grain(3); sprite($('#noteb'), bird({ u: 1, c: M.blue, pose: 'sit', eye: 'open', f: 0, twig: 0, led: LED.watch, role: 'worker', d: 1 }), 3); grain(K);
