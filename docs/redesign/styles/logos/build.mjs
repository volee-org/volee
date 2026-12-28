// Draws the three logos from their pixel grids: node logos/build.mjs
// One character is one square pixel. The marks are drawn on 16 x 16 and only ever
// scaled by whole numbers. Letters are drawn too: no font is needed.
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';

const LOGOS = {
  'a-oak': {
    name: 'The oak: the crested bird, the lead, on its branch',
    mark: `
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
#...............`,
    letters: {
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
    },
    baseline: 13, gap: 2, space: 5,
    dark: { '#': '#cba6f7', y: '#f9e2af', e: '#14101f', l: '#d89a57', b: '#b98a5c', word: '#f3ecff' },
    light: { '#': '#7a3fc4', y: '#b06a00', e: '#ffffff', l: '#8a5a34', b: '#7d5236', word: '#2c1f4a' },
    hole: 'e', tile: { dark: '#1d1a38', light: '#e9e1fb' },
  },
  'b-guide': {
    name: 'The field guide: a swallow in flight, its wings draw the v',
    mark: `
#..............#
##............##
.##..........##.
.###........###.
..###..##..###..
..############..
...####tt####...
...####tt####...
....########....
.....######.....
......####......
.....##..##.....
.....##..##.....
....##....##....
....#......#....
................`,
    letters: {
      v: `
##..##
##..##
##..##
##..##
##..##
##..##
##..##
.####.
.####.
..##..`,
      o: `
.####.
##..##
##..##
##..##
##..##
##..##
##..##
##..##
##..##
.####.`,
      l: `
##
##
##
##
##
##
##
##
##
##
##
##
##
##`,
      e: `
.####.
##..##
##..##
##..##
######
##....
##....
##..##
##..##
.####.`,
    },
    baseline: 14, gap: 2, space: 4,
    dark: { '#': '#e8f4fa', t: '#ff7a80', word: '#e8f4fa' },
    light: { '#': '#12304a', t: '#c81e3c', word: '#12304a' },
    hole: 't', tile: { dark: '#17455c', light: '#bfe1f3' },
  },
  'c-tower': {
    name: 'The control tower: two wings and a cursor, the v of volee',
    mark: `
................
##............##
###..........###
####........####
.####......####.
..####....####..
...####..####...
....########....
.....######.....
......####......
.......##.......
................
....cccccccc....
....cccccccc....
................
................`,
    // here the mark is the first letter of the word
    letters: {
      o: `
.#########.
###########
###.....###
###.....###
###.....###
###.....###
###.....###
###.....###
###########
.#########.`,
      l: `
###
###
###
###
###
###
###
###
###
###
###
###
###
###`,
      e: `
.#########.
###########
###.....###
###.....###
###########
###########
###........
###.....###
###########
.#########.`,
    },
    first: true, baseline: 11, gap: 2, space: 1,
    dark: { '#': '#cdd6f4', c: '#f38ba8', word: '#cdd6f4' },
    light: { '#': '#2b2d4a', c: '#c4183f', word: '#2b2d4a' },
    hole: '', tile: { dark: '#1e1e2e', light: '#dfe2f0' },
  },
};

const rows = g => g.replace(/^\n/, '').split('\n');
const width = g => Math.max(...rows(g).map(r => r.length));
// Every run of equal pixels in a row becomes one rectangle of one path per colour.
function paths(list, colour) {
  const by = new Map();
  for (const { grid, x: X, y: Y, word } of list) rows(grid).forEach((r, y) => {
    for (let x = 0; x < r.length;) {
      let n = 1; const ch = r[x]; while (r[x + n] === ch) n++;
      const c = ch === '.' ? null : colour(word ? 'word' : ch);
      if (c) by.set(c, (by.get(c) || '') + `M${X + x} ${Y + y}h${n}v1h-${n}z`);
      x += n;
    }
  });
  return [...by].map(([c, d]) => `<path fill="${c}" d="${d}"/>`).join('');
}
const svg = (w, h, body, title, x = 0, y = 0) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${x} ${y} ${w} ${h}" shape-rendering="crispEdges"><title>${title}</title>${body}</svg>\n`;

function word(L) {
  const list = [{ grid: L.mark, x: 0, y: 0 }]; let x = 16 + L.space;
  for (const ch of L.first ? 'olee' : 'volee') {
    const g = L.letters[ch]; list.push({ grid: g, x, y: L.baseline - rows(g).length, word: 1 }); x += width(g) + L.gap;
  }
  return [list, x - L.gap];
}

const out = fileURLToPath(new URL('.', import.meta.url));
export const files = {};
for (const [id, L] of Object.entries(LOGOS)) {
  const [list, w] = word(L), top = Math.min(0, ...list.map(p => p.y));
  for (const theme of ['dark', 'light']) {
    const c = k => L[theme][k];
    files[`${id}/mark-${theme}`] = svg(16, 16, paths(list.slice(0, 1), c), 'volee');
    files[`${id}/wordmark-${theme}`] = svg(w, 16 - top, paths(list, c), 'volee', 0, top);
    // the icon: a tile of 20 (180 px is 9 times that), stepped corners, the mark in the middle
    const tile = `<path fill="${L.tile[theme]}" d="M2 0h16v1h1v1h1v16h-1v1h-1v1H2v-1H1v-1H0V2h1V1h1z"/>`;
    files[`${id}/icon-${theme}`] = svg(20, 20, tile + `<g transform="translate(2 2)">${paths(list.slice(0, 1), c)}</g>`, 'volee');
  }
  const mono = k => k === L.hole ? null : 'currentColor';
  files[`${id}/mark-mono`] = svg(16, 16, paths(list.slice(0, 1), mono), 'volee');
  files[`${id}/wordmark-mono`] = svg(w, 16 - top, paths(list, mono), 'volee', 0, top);
}
for (const [name, body] of Object.entries(files)) {
  fs.mkdirSync(out + name.split('/')[0], { recursive: true });
  fs.writeFileSync(`${out}${name}.svg`, body);
}
console.log(Object.keys(files).length, 'files');
