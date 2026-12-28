// The screen of volee as a picture in the page itself: colours, letters and heads of birds, in
// both themes, for a page that needs no script. Same engine and same drawing as the demo.
import zlib from 'node:zlib';
import { Engine } from './demo/engine.js';
import { PALETTES, blend } from './demo/grid.js';
import { Screen } from './demo/screen.js';
import { Tree } from './demo/tree.js';
import { LED, bird, grain } from './scripts/birds.js';

const crc = b => { let c = ~0; for (const x of b) { c ^= x; for (let k = 0; k < 8; k++) c = c & 1 ? c >>> 1 ^ 0xedb88320 : c >>> 1; } return ~c >>> 0; };
const chunk = (t, d) => { const n = Buffer.alloc(4), e = Buffer.alloc(4), b = Buffer.concat([Buffer.from(t), d]); n.writeUInt32BE(d.length); e.writeUInt32BE(crc(b)); return Buffer.concat([n, b, e]); };
function png(w, h, px) {
  const raw = Buffer.alloc((w * 4 + 1) * h), head = Buffer.alloc(13); head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head.set([8, 6, 0, 0, 0], 8);
  px.forEach((c, i) => { if (c >= 0) { const o = (i / w | 0) * (w * 4 + 1) + 1 + i % w * 4; raw[o] = c >> 16; raw[o + 1] = c >> 8 & 255; raw[o + 2] = c & 255; raw[o + 3] = 255; } });
  return 'data:image/png;base64,' + Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', zlib.deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))]).toString('base64');
}
/* A head beside a name, as `portraits` draws it: here on a clear ground, the page gives the colour. */
function head(f, line) {
  const num = s => parseInt(s, 16), raw = PALETTES.dark, w = Math.round(f.h * 8 * f.w * .6 / (f.h * line)), h = f.h * 8; grain(1);
  const b = bird({ u: 1, c: num(raw[f.a.coat]), pose: 'sit', eye: f.a.status === 'idle' ? 'closed' : Tree.waits(f.a) ? 'wide' : 'open', f: 0, twig: 0, led: LED.watch, role: f.a.role === 'lead' ? 'lead' : f.a.role === 'mission' ? 'coord' : 'worker', scarf: num(raw[f.a.scarf]), d: 1 });
  let top = b.h; b.px.forEach((p, k) => { if (p >= 0) top = Math.min(top, k / b.w | 0); }); const x0 = Math.round(w / 2 - b.ax - 5), out = new Array(w * h).fill(-1);
  b.px.forEach((p, k) => { const x = k % b.w + x0, y = (k / b.w | 0) + 1 - top; if (p >= 0 && x >= 0 && x < w && y >= 0 && y < h) out[y * w + x] = p; }); return png(w, h, out);
}

/** Some pictures of one page, which share their colours: `picture` gives the HTML of one,
    `css` the style of all those made so far. `prefix` keeps two albums of a page apart. */
export function album(prefix = 'k') {
  const seen = new Map(), looks = [], faces = new Map();
  const name = (d, l) => { const k = d + '/' + l; if (!seen.has(k)) { seen.set(k, prefix + looks.length.toString(36)); looks.push([d, l]); } return seen.get(k); };
  const face = (f, line) => { const src = head(f, line); if (!faces.has(src)) faces.set(src, `${prefix}-h${faces.size.toString(36)}`); return faces.get(src); };
  return {
    /** `prepare(engine)` brings the engine to the state to show; `cut`, if any, the piece of it. */
    picture(prepare, { w, h, line, kind, cut }) {
      const e = new Engine(), look = { beat: 0, moves: false, tour: true }, shoot = () => Screen.draw(e, w, h, look); prepare(e, shoot); shoot();
      const whole = shoot(), g = cut ? whole.cut(...cut) : whole, [W] = cut ? [cut[2]] : [w]; g.tall = kind === 'narrow';
      const parts = r => r.split(/<span style="([^"]*)">/), dark = g.rows(PALETTES.dark).map(parts), light = g.rows(PALETTES.light).map(parts);
      const rows = dark.map((r, y) => `<div>${r.map((s, i) => i % 2 ? `<b class="${name(s, light[y][i])}">` : s.replaceAll('</span>', '</b>')).join('')}</div>`).join('');
      const ground = f => name(`background-color:#${blend(PALETTES.dark[f.a.coat], PALETTES.dark.base, .72)}`, `background-color:#${blend(PALETTES.dark[f.a.coat], PALETTES.light.base, .72)}`), em = v => +v.toFixed(2) + 'em';
      const heads = (g.faces ?? []).map(f => `<u class="${ground(f)} ${face(f, line)}" style="left:${em(f.x * .6)};top:${em(f.y * line)};width:${em(f.w * .6)};height:${em(f.h * line)}"></u>`).join('');
      return `<div class="still ${kind}" lang="en" aria-hidden="true"><div class="cells" style="--c:${W};--l:${line}em">${rows}${heads}</div></div>`;
    },
    css: () => looks.map(([d, l], i) => { const c = `.${prefix}${i.toString(36)}`; return `${c}{${d}}[data-theme="light"] ${c}{${l}}`; }).join('') + [...faces].map(([src, c]) => `.${c}{background-image:url(${src})}`).join(''),
  };
}
