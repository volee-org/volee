// The pictures of guides/read-and-merge: two screens of the film of a change, with numbered marks.
//
//   node docs/films/stills/diff.mjs --take <folder> [--out <folder>]
//
// The take is the one of `diff.mjs`: the picture and the film show the same work. Each picture is the screen as volee
// drew it, or a part of it with the whole screen beside it (see who.mjs).
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { cellsOf } from "../screen.mjs";
import { picture, placed } from "./marks.mjs";

const { values: options } = parseArgs({ options: { take: { type: "string" }, out: { type: "string" } } });
if (!options.take) throw new Error("give the take to show: --take <folder>");
const here = fileURLToPath(new URL(".", import.meta.url)), out = options.out ?? join(here, "../../public/review");
const { chromium } = createRequire(join(here, "../../package.json"))("@playwright/test");
const take = JSON.parse(readFileSync(join(options.take, "take.json"), "utf8")), WHOLE = [0, 0, take.columns, take.rows];

/** The name of a `still` of the scene, its part of the screen (left, top, width, height, in cells), and its marks. */
const PICTURES = [
  { name: "window", part: WHOLE, marks: [["the cart”   launched", 9, 0], ["1 of 4 files read", 32, 0], ["TESTS · 1", 11, 0], ["file 2 of 4", -4, 0], ["total: total(cart) };", 23, 0], ["? keys   esc close", 20, 0]] },
  { name: "remark", part: [0, 5, take.columns, 14], marks: [["return (sum * percent) / 100;", 31, 0], ["✎ +8", -4, 0]] },
];

const browser = await chromium.launch();
try {
  mkdirSync(out, { recursive: true });
  for (const { name, part, marks } of PICTURES) {
    const rows = cellsOf(take.stills[name], take.columns), rounds = placed(name, rows, marks);
    for (const [file, cut] of [[name, part], ...(part === WHOLE ? [] : [[`${name}-whole`, WHOLE]])]) {
      const { webp, size } = await picture(browser, file, rows, cut, rounds);
      writeFileSync(join(out, `${file}.webp`), webp);
      console.log(`${file}.webp ${size.width}x${size.height} ${Math.round(webp.length / 1024)} kB`);
    }
  }
} finally { await browser.close(); }
