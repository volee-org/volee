// A picture of a screen for a page, with its marks: a number in a round, put where the screen writes nothing.
// Used by who.mjs (guides/roles, guides/work-with-a-lead) and diff.mjs (guides/read-and-merge).
import { draw, page, THEMES } from "../screen.mjs";

const THEME = "dark";
/** A whole screen of 130 columns is 1590 points wide: it is shown at half of that, or less. */
export const CELL = { width: 12, height: 26 }, MARGIN = [13, 15];
/** The most a picture may weigh. */
const MOST = 150 * 1024;

/** Where the marks of a picture go, in cells of the whole screen. */
export function placed(name, rows, marks) {
  const lines = rows.map((row) => row.map(({ letter }) => letter));
  return marks.map(([words, right, down], index) => {
    const y = lines.findIndex((line) => line.join("").includes(words));
    if (y < 0) throw new Error(`${name}: the screen does not write "${words}"`);
    // A letter is one cell here: the screens of volee hold no wide letter where a mark looks.
    const x = [...lines[y].join("").slice(0, lines[y].join("").indexOf(words))].length + right, at = y + down;
    for (const cell of [x, x + 1]) {
      const letter = lines[at]?.[cell];
      if (letter !== " ") throw new Error(`${name}: the mark ${index + 1} would hide "${letter}", ${right + cell - x} right and ${down} down of "${words}"`);
    }
    return { number: index + 1, x, y: at };
  });
}

const STYLE = `
  #screen { padding: ${MARGIN.map((one) => `${one}px`).join(" ")}; }
  b { position: absolute; box-sizing: border-box; width: 24px; height: 24px; margin: 1px 0; border-radius: 50%; background: #f9e2af; color: #11111b;
      font: 700 15px/24px Mono, Menlo, monospace; text-align: center; box-shadow: 0 0 0 2px ${THEMES[THEME].ground}; }`;

/** The picture `name` of `part` (left, top, width, height, in cells) of a screen, with its marks. */
export async function picture(browser, name, rows, [left, top, width, height], marks) {
  const part = rows.slice(top, top + height).map((row) => row.slice(left, left + width));
  const size = { width: width * CELL.width + 2 * MARGIN[1], height: height * CELL.height + 2 * MARGIN[0] };
  const tab = await browser.newPage({ viewport: size });
  const rounds = marks.map(({ number, x, y }) => `<b style="left:${(x - left) * CELL.width}px;top:${(y - top) * CELL.height}px">${number}</b>`).join("");
  await tab.setContent(`${page(THEME, { ...size, cell: CELL, margin: MARGIN }, STYLE)}<div id="screen"><div id="cells">${draw(part, THEME, CELL)}${rounds}</div></div>`);
  await tab.evaluate(() => document.fonts.ready);
  const png = (await tab.screenshot()).toString("base64");
  const webp = Buffer.from(await tab.evaluate(async (data) => {
    const image = new Image(); image.src = `data:image/png;base64,${data}`; await image.decode();
    const canvas = Object.assign(document.createElement("canvas"), { width: image.width, height: image.height });
    canvas.getContext("2d").drawImage(image, 0, 0);
    return canvas.toDataURL("image/webp", 0.8).split(",")[1];
  }, png), "base64");
  await tab.close();
  if (webp.length > MOST) throw new Error(`${name}: ${webp.length} bytes, more than ${MOST}`);
  return { webp, size };
}
