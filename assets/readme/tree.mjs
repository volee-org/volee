// Takes the pictures of the README: the first screen of `volee demo`, light and dark.
//
//   (cd docs && npm ci && npx playwright install chromium)
//   node assets/readme/tree.mjs --volee <binary>
//
// It is the program that draws. It runs in a terminal of tmux, with a home of its own, and
// each cell is copied with its character and its colors: no word and no color is changed.
// The two themes are those volee takes by itself in a dark and in a light terminal.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({ options: { volee: { type: "string" }, out: { type: "string" } } });
if (!values.volee) throw new Error("give the program to show: --volee <binary>");
const volee = realpathSync(values.volee);
const here = fileURLToPath(new URL(".", import.meta.url));
const docs = fileURLToPath(new URL("../../docs/", import.meta.url));
const { chromium } = createRequire(docs)("@playwright/test");

/** Wide enough for the cards of the tree. */
const COLUMNS = 130, ROWS = 40;
/** One cell, in the pixels of the picture, which has two for each of the page: whole numbers,
    so that the lines of the frames meet. */
const CELL = { width: 15, height: 33 };
const WIDTH = (COLUMNS + 2) * CELL.width / 2;
const THEMES = [
  { name: "dark", theme: "classic", ground: "#1e1e2e", ink: "#cdd6f4" },
  { name: "light", theme: "catppuccin-latte", ground: "#eff1f5", ink: "#4c4f69" },
];

/** The screen of the program, cell by cell. */
function capture(theme) {
  const home = mkdtempSync(join(realpathSync(tmpdir()), "volee-tree-"));
  const env = {
    HOME: home, PATH: process.env.PATH, LANG: "en_US.UTF-8", TERM: "xterm-256color", COLORTERM: "truecolor",
    VOLEE_CONFIG_DIR: join(home, "config"), VOLEE_STATE_DIR: join(home, "state"),
  };
  mkdirSync(env.VOLEE_CONFIG_DIR);
  writeFileSync(join(env.VOLEE_CONFIG_DIR, "tui.json"), JSON.stringify({ theme, background: "theme" }));
  const tmux = (...args) => execFileSync("tmux", ["-S", join(home, "tmux"), "-f", "/dev/null", ...args], { env, encoding: "utf8" });
  try {
    tmux("new-session", "-d", "-x", `${COLUMNS}`, "-y", `${ROWS}`, "sleep 60", ";", "set", "-g", "status", "off");
    tmux("resize-window", "-x", `${COLUMNS}`, "-y", `${ROWS}`);
    tmux("respawn-pane", "-k", "--", volee, "demo");
    // The work of the last seconds draws itself on the card of who works.
    execFileSync("sleep", ["14"]);
    // What waits glows and dims, not all at once: the picture is the moment with the most red.
    let best = { red: 0 };
    for (let times = 0; times < 60; times++) {
      const rows = cells(tmux("capture-pane", "-epN").replace(/\n$/, "").split("\n"));
      const said = (row) => row.map(({ letter }) => letter).join("");
      const asks = rows.find((row) => said(row).includes("permission · "));
      const whole = asks?.[said(asks).indexOf("permission · ")].ink;
      const red = rows.flat().filter(({ letter, ink }) => letter !== " " && ink === whole).length;
      if (whole && red > best.red) best = { red, rows };
      execFileSync("sleep", ["0.05"]);
    }
    if (!best.rows) throw new Error("nobody asks for a permission on this screen");
    return best.rows;
  } finally {
    try { tmux("kill-server"); } catch { /* It is gone already. */ }
    rmSync(home, { recursive: true, force: true });
  }
}

/** The cells of the lines: what is written, and how. */
function cells(lines) {
  let style = {};
  return lines.map((line) => {
    const row = [];
    for (const [, codes, letter] of line.matchAll(/\x1b\[([\d;]*)m|(\P{M}\p{M}*)/gu)) {
      if (letter !== undefined) { row.push({ letter, ...style }); continue; }
      const all = codes.split(";").map(Number);
      for (let at = 0; at < all.length; at++) {
        const code = all[at];
        if (code === 0) style = {};
        else if (code === 1) style = { ...style, bold: true };
        else if (code === 3) style = { ...style, italic: true };
        else if (code === 4) style = { ...style, under: true };
        else if (code === 7) style = { ...style, swapped: true };
        else if (code === 39) style = { ...style, ink: undefined };
        else if (code === 49) style = { ...style, ground: undefined };
        else if ((code === 38 || code === 48) && all[at + 1] === 2) {
          style = { ...style, [code === 38 ? "ink" : "ground"]: `rgb(${all.slice(at + 2, at + 5)})` };
          at += 4;
        } else throw new Error(`a code this script does not know: ${codes}`);
      }
    }
    if (row.length > COLUMNS) throw new Error(`a line of ${row.length} cells`);
    return row;
  });
}

const font = (name) => readFileSync(join(docs, "public/fonts", name)).toString("base64");
const html = (rows, { ground, ink }) => {
  const width = CELL.width / 2, height = CELL.height / 2, size = width / 0.6;
  const escape = (letter) => letter.replace(/[&<]/g, (one) => `&#${one.charCodeAt(0)};`);
  // The lines of a frame touch from one cell to the next, as in a terminal.
  const drawn = rows.flatMap((row, y) => row.map((cell, x) => {
    const [front, back] = cell.swapped ? [cell.ground ?? ground, cell.ink ?? ink] : [cell.ink ?? ink, cell.ground];
    if (cell.letter === " " && !back) return "";
    return `<i style="left:${(x + 1) * width}px;top:${(y + 0.5) * height}px;color:${front};${back ? `background:${back};` : ""}${cell.bold ? "font-weight:700;" : ""}${cell.italic ? "font-style:italic;" : ""}${cell.under ? "text-decoration:underline;" : ""}${/[│┃]/.test(cell.letter) ? "text-shadow:0 .5px,0 -.5px;" : ""}">${escape(cell.letter)}</i>`;
  }));
  return `<!doctype html><meta charset="utf-8"><style>
    @font-face { font-family: Mono; src: url(data:font/woff2;base64,${font("jetbrains-mono.woff2")}); font-weight: 100 800; }
    @font-face { font-family: Signs; src: url(data:font/woff2;base64,${font("jetbrains-mono-signs.woff2")}); font-weight: 100 800; }
    body { margin: 0; } #screen { position: relative; width: ${WIDTH}px; height: ${(ROWS + 1) * height}px; background: ${ground}; font: ${size}px/${height}px Mono, Signs, Menlo, monospace; font-variant-ligatures: none; }
    i { position: absolute; width: ${width}px; height: ${height}px; font-style: normal; white-space: pre; }
  </style><div id="screen">${drawn.join("")}</div>`;
};

const browser = await chromium.launch();
try {
  for (const theme of THEMES) {
    const rows = capture(theme.theme);
    const words = rows.map((row) => row.map(({ letter }) => letter).join("")).join("\n");
    if (!/DEMO · invented agents/.test(words) || !/╭─ lead ·/.test(words)) throw new Error(`this is not the tree of the demo:\n${words}`);
    const page = await browser.newPage({ viewport: { width: WIDTH, height: 900 }, deviceScaleFactor: 2 });
    await page.setContent(html(rows, theme));
    await page.evaluate(async () => { await document.fonts.ready; });
    await page.locator("#screen").screenshot({ path: join(values.out ?? here, `tree-${theme.name}.png`) });
    await page.close();
    if (values.out) writeFileSync(join(values.out, `tree-${theme.name}.txt`), `${words}\n`);
  }
} finally {
  await browser.close();
}
