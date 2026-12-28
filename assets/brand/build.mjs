// Draws every file of the logo from its pixels: node assets/brand/build.mjs
// One character is one square pixel. The letters are drawn too: no font is needed.
import fs from 'node:fs';
import zlib from 'node:zlib';

const HERE = new URL('.', import.meta.url), SITE = new URL('../../docs/public/', HERE);
const MARK = `
...yy...........
....yyy.........
.yy..#####......
..yy#######.....
....###ee##yyy..
yyyy###ee##yy...
...#########....
....#########...
...##########...
..##########....
.#########......
.######l........
####...l........
bbbbbbbbbbbbbbbb
##..............
#...............`;
const LETTERS = {
  v: `
##....##
##....##
##....##
.##..##.
.##..##.
.##..##.
..####..
...##...`,
  o: `
.######.
##....##
##....##
##....##
##....##
##....##
##....##
.######.`,
  l: `
##.
##.
##.
##.
##.
##.
##.
##.
##.
##.
##.
.##`,
  e: `
.######.
##....##
##....##
########
##......
##......
##....##
.######.`,
};
const BASELINE = 13, GAP = 2, SPACE = 5; // where the letters stand, between two of them, after the bird
const COLOURS = {
  dark: { '#': '#cba6f7', y: '#f9e2af', e: '#14101f', l: '#d89a57', b: '#b98a5c', word: '#f3ecff' },
  light: { '#': '#7a3fc4', y: '#b06a00', e: '#ffffff', l: '#8a5a34', b: '#7d5236', word: '#2c1f4a' },
};
const TILE = '#1d1a38';

const rows = (grid) => grid.trim().split('\n'), width = (grid) => Math.max(...rows(grid).map((r) => r.length));
/** [x, y, letter of the colour] for each pixel of the bird, and of the name when asked. */
function pixels(name) {
  const out = [], put = (grid, X, Y, c) => rows(grid).forEach((r, y) => [...r].forEach((ch, x) => { if (ch !== '.') out.push([X + x, Y + y, c ?? ch]); }));
  put(MARK, 0, 0); let x = 16 + SPACE;
  if (name) for (const ch of 'volee') { put(LETTERS[ch], x, BASELINE - rows(LETTERS[ch]).length, 'word'); x += width(LETTERS[ch]) + GAP; }
  return { px: out, w: name ? x - GAP : 16, h: 16 };
}

/* ---- in lines ---- */
function paths(px, theme) {
  const by = new Map(), row = [...px].sort((a, b) => a[1] - b[1] || a[0] - b[0]);
  for (let i = 0; i < row.length;) { const [x, y, c] = row[i]; let n = 1; while (row[i + n] && row[i + n][1] === y && row[i + n][0] === x + n && row[i + n][2] === c) n++; by.set(c, `${by.get(c) ?? ''}M${x} ${y}h${n}v1h-${n}z`); i += n; }
  return [...by].map(([c, d]) => `<path fill="${COLOURS[theme][c]}" d="${d}"/>`).join('');
}
const svg = (w, h, body) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" shape-rendering="crispEdges"><title>volee</title>${body}</svg>\n`;
const mark = pixels(false), word = pixels(true);
const icon = svg(20, 20, `<path fill="${TILE}" d="M2 0h16v1h1v1h1v16h-1v1h-1v1H2v-1H1v-1H0V2h1V1h1z"/><g transform="translate(2 2)">${paths(mark.px, 'dark')}</g>`);

/* ---- in pixels ---- */
const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
const image = (w, h, ground) => { const data = Buffer.alloc(w * h * 3); for (let i = 0; i < w * h; i++) data.set(ground, i * 3); return { w, h, data }; };
function stamp(to, { px }, X, Y, cell, theme) { for (const [x, y, c] of px) for (let j = 0; j < cell; j++) for (let i = 0; i < cell; i++) to.data.set(rgb(COLOURS[theme][c]), ((Y + y * cell + j) * to.w + X + x * cell + i) * 3); }
const crc = (b) => { let c = ~0; for (const x of b) { c ^= x; for (let k = 0; k < 8; k++) c = c & 1 ? (c >>> 1) ^ 0xedb88320 : c >>> 1; } return ~c >>> 0; };
const chunk = (type, data) => { const n = Buffer.alloc(4), e = Buffer.alloc(4), b = Buffer.concat([Buffer.from(type), data]); n.writeUInt32BE(data.length); e.writeUInt32BE(crc(b)); return Buffer.concat([n, b, e]); };
function png({ w, h, data }) {
  const raw = Buffer.alloc((w * 3 + 1) * h), head = Buffer.alloc(13); head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head.set([8, 2, 0, 0, 0], 8);
  for (let y = 0; y < h; y++) data.copy(raw, y * (w * 3 + 1) + 1, y * w * 3, (y + 1) * w * 3);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', zlib.deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))]);
}
/** Reads a PNG of 8 bits a colour, with or without transparency, not interlaced. */
function read(file) {
  const b = fs.readFileSync(file), w = b.readUInt32BE(16), h = b.readUInt32BE(20), kind = b[25], n = { 2: 3, 3: 1, 6: 4 }[kind]; if (b[24] !== 8 || !n || b[28]) throw new Error(`${file}: a kind of PNG this script does not read`);
  const parts = []; let table; for (let o = 8; o < b.length;) { const len = b.readUInt32BE(o), type = b.toString('latin1', o + 4, o + 8), body = b.subarray(o + 8, o + 8 + len); if (type === 'IDAT') parts.push(body); if (type === 'PLTE') table = body; o += 12 + len; }
  const raw = zlib.inflateSync(Buffer.concat(parts)), line = w * n, px = Buffer.alloc(line * h), data = Buffer.alloc(w * h * 3);
  for (let y = 0; y < h; y++) for (let x = 0; x < line; x++) {
    const a = x >= n ? px[y * line + x - n] : 0, u = y ? px[(y - 1) * line + x] : 0, c = x >= n && y ? px[(y - 1) * line + x - n] : 0, p = a + u - c, pa = Math.abs(p - a), pu = Math.abs(p - u), pc = Math.abs(p - c);
    px[y * line + x] = raw[y * (line + 1) + 1 + x] + [0, a, u, (a + u) >> 1, pa <= pu && pa <= pc ? a : pu <= pc ? u : c][raw[y * (line + 1)]];
  }
  for (let i = 0; i < w * h; i++) data.set(kind === 3 ? table.subarray(px[i] * 3, px[i] * 3 + 3) : px.subarray(i * n, i * n + 3), i * 3);
  return { w, h, data };
}

/* The card shown with a link: the name on the left, the oak of the home page on the right. */
function card() {
  const oak = read(new URL('oak.png', SITE)), W = 640, H = 320, out = image(W * 2, H * 2, rgb('#15122c')), from = 150, at = W - (oak.w - from), up = oak.h - H;
  const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
  for (let y = 0; y < H; y++) for (let x = at; x < W; x++) {
    if ((x - at) / 56 * 16 <= BAYER[(y % 4) * 4 + x % 4]) continue;
    const o = ((y + up) * oak.w + from + x - at) * 3; for (let j = 0; j < 2; j++) for (let i = 0; i < 2; i++) oak.data.copy(out.data, ((y * 2 + j) * W * 2 + x * 2 + i) * 3, o, o + 3);
  }
  stamp(out, word, 56, 272, 6, 'dark'); return out;
}
function square(size, cell) { const out = image(size, size, rgb(TILE)); stamp(out, mark, (size - 16 * cell) / 2, (size - 16 * cell) / 2, cell, 'dark'); return out; }

const put = (dir, name, body) => { fs.writeFileSync(new URL(name, dir), body); console.log(name); };
for (const theme of ['dark', 'light']) { put(HERE, `mark-${theme}.svg`, svg(16, 16, paths(mark.px, theme))); put(HERE, `wordmark-${theme}.svg`, svg(word.w, word.h, paths(word.px, theme))); }
put(HERE, 'icon.svg', icon); put(SITE, 'favicon.svg', icon);
put(HERE, 'avatar.svg', svg(32, 32, `<path fill="${TILE}" d="M0 0h32v32H0z"/><g transform="translate(8 8)">${paths(mark.px, 'dark')}</g>`)); put(HERE, 'avatar.png', png(square(512, 16)));
put(SITE, 'apple-touch-icon.png', png(square(180, 9)));
const share = png(card()); put(HERE, 'social-preview.png', share); put(SITE, 'share.png', share);
