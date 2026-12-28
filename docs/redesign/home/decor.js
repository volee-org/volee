/* What stays behind the screen: the sky, an oak in the distance, and the team as
   small birds perched on the edge of the screen. They follow the demo. */
'use strict';
const Decor = (() => {
  const sky = $('#sky'), perch = $('#perch'), E = Demo.E; let key = '', T = 0;
  const BAY = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
  const SKY = { dark: { top: 0x100e22, low: 0x2a2150, hill: [0x1b1737, 0x15122c], tree: 0x1c1838, leaf: [0x221c42, 0x2a2350], disc: 0xf3e6c4, star: 0x8f84bf }, light: { top: 0xe9defb, low: 0xfbeff2, hill: [0xe0d5f4, 0xd3c6ee], tree: 0xcdbfe8, leaf: [0xdccff2, 0xd2c3ee], disc: 0xffffff, star: 0xffffff } };
  const rnd = n => { n = Math.imul(n ^ 0x9e3779b9, 0x85ebca6b); n ^= n >>> 13; n = Math.imul(n, 0xc2b2ae35); return ((n ^ n >>> 16) >>> 0) / 4294967296; };
  function paint() {
    if (!sky) return; const hero = sky.parentElement.getBoundingClientRect(), P = hero.width < 700 ? 3 : 4, w = Math.ceil(hero.width / P), h = Math.ceil(hero.height / P), k = [w, h, site.theme, site.lang].join(); if (k === key || !w || !h) return; key = k;
    const C = SKY[site.theme], im = new ImageData(w, h), dot = (x, y, c) => { x |= 0; y |= 0; if (x < 0 || y < 0 || x >= w || y >= h) return; const i = (y * w + x) * 4; im.data[i] = c >> 16; im.data[i + 1] = c >> 8 & 255; im.data[i + 2] = c & 255; im.data[i + 3] = 255; };
    const bands = 9; for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) { const q = y / h * bands, b = Math.floor(q) + (q % 1 > (BAY[(y & 3) * 4 + (x & 3)] + .5) / 16 ? 1 : 0); dot(x, y, mix(C.top, C.low, Math.min(1, b / bands))); }
    const o = hero, words = $$('.top > *, .band h1, .band .sub, .get > *', sky.parentElement).map(e => { const r = e.getBoundingClientRect(); return [(r.left - o.left) / P - 3, (r.top - o.top) / P - 2, (r.right - o.left) / P + 3, (r.bottom - o.top) / P + 2]; });
    if (site.theme === 'dark') for (let i = 0; i < w * h / 700; i++) { const y = rnd(i * 2 + 1) * h * .8, x = rnd(i * 2) * w; if (!words.some(r => x > r[0] && x < r[2] && y > r[1] && y < r[3])) dot(x, y, mix(C.star, C.top, rnd(i + 77) * .6)); }
    const mx = w * .615, my = 9, r = 6; for (let y = -r; y <= r; y++) for (let x = -r; x <= r; x++) if (x * x + y * y <= r * r + 2 && (site.theme === 'light' || (x - 3) ** 2 + (y + 2) ** 2 > r * r - 4)) dot(mx + x, my + y, C.disc);
    C.hill.forEach((c, i) => { for (let x = 0; x < w; x++) { const y = h * (.8 + i * .09) + Math.sin(x / (46 - i * 13) + i * 2) * 5 + Math.sin(x / 17 + i) * 1.6; for (let j = Math.floor(y); j < h; j++) dot(x, j, c); } });
    /* the oak, at the right edge, behind the guide */
    const tx = w - 34, base = h; for (let y = Math.floor(h * .2); y < base; y++) { const q = (y - h * .2) / (h * .8), half = 3 + q * q * 7; for (let x = -half; x <= half; x++) dot(tx + x + Math.sin(y / 23) * 2, y, C.tree); }
    [[-30, .1, 26, 11], [6, .02, 34, 14], [-4, .2, 44, 12], [22, .3, 30, 11], [-38, .32, 24, 8]].forEach(([dx, fy, rx, ry], n) => { for (let y = -ry; y <= ry; y++) for (let x = -rx; x <= rx; x++) { const e = (x / rx) ** 2 + (y / ry) ** 2 + rnd((x >> 1) * 91 + (y >> 1) * 7 + n) * .34; if (e < 1) dot(tx + dx + x, h * fy + y, C.leaf[y < -ry * .2 + rnd(x + n) * 3 ? 1 : 0]); } });
    sky.width = w; sky.height = h; sky.style.width = w * P + 'px'; sky.style.height = h * P + 'px'; sky.getContext('2d').putImageData(im, 0, 0);
  }
  /* One bird for each agent. A click selects it in the screen. */
  const num = s => parseInt(s, 16), team = new Map();
  function birds() {
    if (!perch || !perch.offsetWidth) return; const w = perch.offsetWidth, n = E.agents.length, gap = Math.min(54, (w - 40) / n), x0 = w - gap * n - 6;
    E.agents.forEach((a, i) => {
      let b = team.get(a.id); if (!b) { const cv = document.createElement('canvas'); cv.title = Tree.name(a); cv.addEventListener('click', () => { E.stack = []; E.pick(a.id); Demo.render(); }); perch.append(cv); b = { cv, off: i * 7, role: a.role === 'lead' ? 'lead' : a.role === 'mission' ? 'coord' : 'worker', joy: 0 }; team.set(a.id, b); }
      if (E.lit?.id === a.id && b.hop !== E.lit.at) { b.hop = E.lit.at; b.joy = T + 26; }
      Object.assign(b, { u: a.role === 'lead' ? 1 : .82, d: i % 2 ? 1 : -1, c: num(PALETTES.dark[a.coat]), scarf: num(PALETTES.dark[a.scarf]), state: Tree.waits(a) ? 'wait' : ({ working: 'work', finished: 'done', result: 'done', idle: 'sleep' })[a.status] ?? 'watch' });
      grain(2); const l = look(b, T), id = l.sprite.key + site.theme; if (b.id !== id) { b.id = id; sprite(b.cv, l.sprite, 1); } grain(1);
      const lift = (a.id === E.selected ? 0 : 0) - l.dy * 2; b.cv.style.transform = `translate(${Math.round(x0 + gap * i + gap / 2 - b.cv.width / 4)}px, ${-lift}px)`;
    });
  }
  let n = 0; Demo.after.push(() => { if (++n % 1 === 0) { if (!still()) T++; birds(); } }); Guide.onjoy(() => { for (const b of team.values()) b.joy = T + 30; });
  function begin() { paint(); birds(); site.on.theme.push(() => { key = ''; paint(); }); site.on.lang.push(paint); document.fonts?.ready.then(() => { key = ''; paint(); }); if (sky) new ResizeObserver(paint).observe(sky.parentElement); }
  return { begin };
})();
