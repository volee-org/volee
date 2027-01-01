// Takes the pictures of the README: the first screen of `volee demo`, light and dark.
//
//   (cd docs && npm ci && npx playwright install chromium)
//   node assets/readme/tree.mjs --volee <binary>
//
// It is the program that draws, in a terminal of tmux with a home of its own: each cell is
// copied with its character and its colors (docs/films/screen.mjs). The two themes are those
// volee takes by itself in a dark and in a light terminal.
import { realpathSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { cellsOf, draw, openTerminal, page, pictureSize, wordsOf } from "../../docs/films/screen.mjs";

const { values } = parseArgs({ options: { volee: { type: "string" }, out: { type: "string" } } });
if (!values.volee) throw new Error("give the program to show: --volee <binary>");
const { chromium } = createRequire(new URL("../../docs/package.json", import.meta.url))("@playwright/test");
const sleep = (seconds) => new Promise((done) => setTimeout(done, seconds * 1000));

/** Wide enough for the cards of the tree. */
const columns = 130, rows = 40;

async function capture(theme) {
  const terminal = await openTerminal({ columns, rows, theme, command: [realpathSync(values.volee), "demo"] });
  try {
    // The work of the last seconds draws itself on the card of who works.
    await sleep(14);
    // What waits glows and dims, not all at once: the picture is the moment with the most red.
    let best = { red: 0 };
    for (let times = 0; times < 60; times++) {
      const cells = cellsOf(await terminal.read(), columns);
      const said = (row) => row.map(({ letter }) => letter).join("");
      const asks = cells.find((row) => said(row).includes("permission · "));
      const whole = asks?.[said(asks).indexOf("permission · ")].ink;
      const red = cells.flat().filter(({ letter, ink }) => letter !== " " && ink === whole).length;
      if (whole && red > best.red) best = { red, cells };
      await sleep(0.05);
    }
    if (!best.cells) throw new Error("nobody asks for a permission on this screen");
    return best.cells;
  } finally { await terminal.close(); }
}

const browser = await chromium.launch();
try {
  for (const theme of ["dark", "light"]) {
    const cells = await capture(theme), words = wordsOf(cells), size = pictureSize(columns, rows);
    if (!/DEMO · invented agents/.test(words) || !/╭─ lead ·/.test(words)) throw new Error(`this is not the tree of the demo:\n${words}`);
    const tab = await browser.newPage({ viewport: size });
    await tab.setContent(`${page(theme, size)}<div id="screen"><div id="cells">${draw(cells, theme)}</div></div>`);
    await tab.evaluate(async () => { await document.fonts.ready; });
    await tab.locator("#screen").screenshot({ path: join(values.out ?? fileURLToPath(new URL(".", import.meta.url)), `tree-${theme}.png`) });
    await tab.close();
  }
} finally {
  await browser.close();
}
