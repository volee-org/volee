// The six steps of the demo as pictures of the screen, written in the page itself: for a
// phone, for who asked for no movement, and for a page without JavaScript. Same engine and
// same drawing as the demo. Each step has a narrow picture and a wide one.
import fs from 'node:fs';
import zlib from 'node:zlib';
const here = new URL('.', import.meta.url).pathname, load = f => fs.readFileSync(here + f, 'utf8').replace("'use strict';", '');
const X = new Function(['../styles/shared/birds.js', ...['words', 'shades', 'grid', 'tree', 'engine', 'screen', 'score'].map(f => `demo/${f}.js`)].map(load).join('\n').replace(/\bconst (esc|hash) = /g, 'var $1 = ') + '\nreturn { Score, Engine, Screen, Tree, PALETTES, blend, bird, grain, LED };')();
const crc = b => { let c = ~0; for (const x of b) { c ^= x; for (let k = 0; k < 8; k++) c = c & 1 ? c >>> 1 ^ 0xedb88320 : c >>> 1; } return ~c >>> 0; };
const chunk = (t, d) => { const n = Buffer.alloc(4), e = Buffer.alloc(4), b = Buffer.concat([Buffer.from(t), d]); n.writeUInt32BE(d.length); e.writeUInt32BE(crc(b)); return Buffer.concat([n, b, e]); };
function png(w, h, px) {
  const raw = Buffer.alloc((w * 4 + 1) * h), head = Buffer.alloc(13); head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head.set([8, 6, 0, 0, 0], 8);
  px.forEach((c, i) => { if (c >= 0) { const o = (i / w | 0) * (w * 4 + 1) + 1 + i % w * 4; raw[o] = c >> 16; raw[o + 1] = c >> 8 & 255; raw[o + 2] = c & 255; raw[o + 3] = 255; } });
  return 'data:image/png;base64,' + Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', zlib.deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))]).toString('base64');
}
/* A head beside a name, as `portraits` draws it: here on a clear ground, the page gives the colour. */
function head(f, line) {
  const num = s => parseInt(s, 16), raw = X.PALETTES.dark, w = Math.round(f.h * 8 * f.w * .6 / (f.h * line)), h = f.h * 8; X.grain(1);
  const b = X.bird({ u: 1, c: num(raw[f.a.coat]), pose: 'sit', eye: f.a.status === 'idle' ? 'closed' : X.Tree.waits(f.a) ? 'wide' : 'open', f: 0, twig: 0, led: X.LED.watch, role: f.a.role === 'lead' ? 'lead' : f.a.role === 'mission' ? 'coord' : 'worker', scarf: num(raw[f.a.scarf]), d: 1 });
  let top = b.h; b.px.forEach((p, k) => { if (p >= 0) top = Math.min(top, k / b.w | 0); }); const x0 = Math.round(w / 2 - b.ax - 5), out = new Array(w * h).fill(-1);
  b.px.forEach((p, k) => { const x = k % b.w + x0, y = (k / b.w | 0) + 1 - top; if (p >= 0 && x >= 0 && x < w && y >= 0 && y < h) out[y * w + x] = p; }); return png(w, h, out);
}
const seen = new Map(), looks = [], faces = new Map();
const name = (d, l) => { const k = d + '/' + l; if (!seen.has(k)) { seen.set(k, `k${looks.length.toString(36)}`); looks.push([d, l]); } return seen.get(k); };
function picture(state, w, h, line, kind) {
  const e = new X.Engine(); e.put(state); X.Screen.draw(e, w, h, { beat: 0, moves: false, tour: true }); const g = X.Screen.draw(e, w, h, { beat: 0, moves: false, tour: true }); g.tall = kind === 'narrow';
  const cut = r => r.split(/<span style="([^"]*)">/), dark = g.rows(X.PALETTES.dark).map(cut), light = g.rows(X.PALETTES.light).map(cut);
  const rows = dark.map((r, y) => `<div>${r.map((s, i) => i % 2 ? `<b class="${name(s, light[y][i])}">` : s.replaceAll('</span>', '</b>')).join('')}</div>`).join('');
  const heads = g.faces.map(f => { const src = head(f, line), ground = name(`background-color:#${X.blend(X.PALETTES.dark[f.a.coat], X.PALETTES.dark.base, .72)}`, `background-color:#${X.blend(X.PALETTES.dark[f.a.coat], X.PALETTES.light.base, .72)}`); if (!faces.has(src)) faces.set(src, `h${faces.size.toString(36)}`); return `<u class="${ground} ${faces.get(src)}" style="left:${+(f.x * .6).toFixed(2)}em;top:${+(f.y * line).toFixed(2)}em;width:${+(f.w * .6).toFixed(2)}em;height:${+(f.h * line).toFixed(2)}em"></u>`; }).join('');
  return `<div class="still ${kind}" lang="en" aria-hidden="true"><div class="cells" style="--c:${w};--l:${line}em">${rows}${heads}</div></div>`;
}
const stills = X.Score.stills().map((s, i) => picture(s, 42, [32, 38][i] ?? 25, 1.4, 'narrow') + picture(s, 92, 30, 1.2, 'broad'));
const css = looks.map(([d, l], i) => `.k${i.toString(36)}{${d}}[data-theme="light"] .k${i.toString(36)}{${l}}`).join('') + [...faces].map(([src, c]) => `.${c}{background-image:url(${src})}`).join('');
export { stills, css };
