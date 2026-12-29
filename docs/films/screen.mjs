// A screen of a terminal, copied cell by cell and drawn with the font of the site.
// Used by the films (make.mjs) and by the picture of the README (assets/readme/tree.mjs).
// Nothing here writes a word or picks a color: both come from the program.
import { execFile, spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const run = promisify(execFile);
const fonts = fileURLToPath(new URL("../public/fonts/", import.meta.url));

/** One cell, in the pixels of the picture: whole numbers, so that the lines of the frames meet. */
export const CELL = { width: 15, height: 33 };
/** What volee takes by itself in a dark and in a light terminal, with their first colors. */
export const THEMES = {
  dark: { theme: "classic", ground: "#1e1e2e", ink: "#cdd6f4" },
  light: { theme: "catppuccin-latte", ground: "#eff1f5", ink: "#4c4f69" },
};

/** A terminal of its own, with a home of its own: nothing of the person is read. */
export async function openTerminal({ columns, rows, theme, command, env = {} }) {
  const home = mkdtempSync(join(realpathSync(tmpdir()), "volee-screen-"));
  const own = {
    HOME: home, PATH: process.env.PATH, LANG: "en_US.UTF-8", TERM: "xterm-256color", COLORTERM: "truecolor",
    VOLEE_CONFIG_DIR: join(home, "config"), VOLEE_STATE_DIR: join(home, "state"), ...env,
  };
  mkdirSync(own.VOLEE_CONFIG_DIR, { recursive: true });
  writeFileSync(join(own.VOLEE_CONFIG_DIR, "tui.json"), JSON.stringify({ theme: THEMES[theme].theme, background: "theme" }));
  const tmux = async (...args) => (await run("tmux", ["-S", join(home, "tmux"), "-f", "/dev/null", ...args], { env: { ...own, PATH: process.env.PATH }, encoding: "utf8" })).stdout;
  const size = ["-x", `${columns}`, "-y", `${rows}`];
  const close = async () => {
    try { await tmux("kill-server"); } catch { /* It is gone already. */ }
    rmSync(home, { recursive: true, force: true });
  };
  try {
    await tmux("new-session", "-d", ...size, "sleep 600", ";", "set", "-g", "status", "off", ";", "set", "-sg", "escape-time", "0");
    await tmux("resize-window", ...size);
    // It has the PATH of its own world, and is not told that it is in tmux.
    await tmux("respawn-pane", "-k", "--", "/usr/bin/env", "-u", "TMUX", "-u", "TMUX_PANE", `PATH=${own.PATH}`, ...command);
  } catch (error) { await close(); throw error; }
  return { home, close, ...handOn(tmux) };
}

/** A terminal that another program opened, in a tmux server of its own. */
export function joinTerminal({ socket, window }) {
  const tmux = async (...args) => (await run("tmux", ["-S", socket, ...args], { encoding: "utf8" })).stdout;
  return { close: async () => {}, ...handOn(tmux, ["-t", window]) };
}

function handOn(tmux, target = []) {
  const once = () => tmux("display-message", "-p", ...target, "#{cursor_flag} #{cursor_x} #{cursor_y}", ";", "capture-pane", ...target, "-epN");
  return {
    press: (key) => tmux("send-keys", ...target, "--", key),
    write: (text) => tmux("send-keys", ...target, "-l", "--", text),
    /** The screen as it is, never half drawn: two readings in a row say the same. */
    async read() {
      let last = await once();
      for (let times = 0; times < 20; times++) {
        const now = await once();
        if (now === last) break;
        last = now;
      }
      return last;
    },
  };
}

/** A program of python that prepares what is filmed. It is asked one thing at a time, `ask("works", "refunds-api")`,
    and answers with a line that starts with `@@`: the others are its own words. */
export async function helper(script, ...args) {
  const program = spawn("python3", [fileURLToPath(new URL(script, import.meta.url)), ...args], { stdio: ["pipe", "pipe", "inherit"], env: { ...process.env, PYTHONDONTWRITEBYTECODE: "1" } });
  const ended = new Promise((done) => program.on("close", done));
  const lines = createInterface({ input: program.stdout })[Symbol.asyncIterator](), said = [];
  const next = async () => {
    for (;;) {
      const { value, done } = await lines.next();
      if (done) throw new Error(`${script} ended. Its last words:\n${said.slice(-25).join("\n")}`);
      if (value.startsWith("@@")) return JSON.parse(value.slice(2));
      said.push(value);
    }
  };
  const world = await next();
  return {
    world,
    ask: async (...words) => { program.stdin.write(`${JSON.stringify(words)}\n`); return next(); },
    /** Everything it started is stopped when this is over. */
    close: async () => {
      program.stdin.end();
      for await (const line of { [Symbol.asyncIterator]: () => lines }) said.push(line);
      if (await ended !== 0) throw new Error(`${script} did not end well:\n${said.slice(-25).join("\n")}`);
    },
  };
}

/** The cells of a screen that was read: what is written, and how. */
export function cellsOf(read, columns) {
  const [first, ...lines] = read.replace(/\n$/, "").split("\n");
  const [shown, x, y] = first.split(" ").map(Number);
  let style = {};
  const rows = lines.map((line) => {
    const row = [];
    for (const [, codes, letter] of line.matchAll(/\x1b\[([\d;]*)m|(\P{M}\p{M}*)/gu)) {
      if (letter !== undefined) { row.push({ letter, ...style }); continue; }
      const all = codes.split(";").map(Number);
      for (let at = 0; at < all.length; at++) {
        const code = all[at];
        if (code === 0) style = {};
        else if (code === 1) style = { ...style, bold: true };
        else if (code === 2) style = { ...style, faint: true };
        else if (code === 3) style = { ...style, italic: true };
        else if (code === 4) style = { ...style, under: true };
        else if (code === 7) style = { ...style, swapped: true };
        else if (code === 9) style = { ...style, struck: true };
        else if (code === 39) style = { ...style, ink: undefined };
        else if (code === 49) style = { ...style, ground: undefined };
        else if ((code === 38 || code === 48) && all[at + 1] === 2) {
          style = { ...style, [code === 38 ? "ink" : "ground"]: `rgb(${all.slice(at + 2, at + 5)})` };
          at += 4;
        } else throw new Error(`a code of the terminal this script does not know: ${codes}`);
      }
    }
    if (row.length > columns) throw new Error(`a line of ${row.length} cells: ${row.map(({ letter }) => letter).join("")}`);
    return row;
  });
  if (shown && rows[y]?.[x]) rows[y][x] = { ...rows[y][x], swapped: !rows[y][x].swapped };
  return rows;
}

export const wordsOf = (rows) => rows.map((row) => row.map(({ letter }) => letter).join("")).join("\n");

export const pictureSize = (columns, rows) => ({ width: (columns + 2) * CELL.width, height: (rows + 1) * CELL.height });

const escape = (text) => text.replace(/[&<]/g, (one) => `&#${one.charCodeAt(0)};`);

/** The cells as HTML, one box for each, from the corner of the box they are put in. */
export function draw(rows, theme, size = CELL) {
  const { ground, ink } = THEMES[theme];
  return rows.flatMap((row, y) => row.map((cell, x) => {
    const [front, back] = cell.swapped ? [cell.ground ?? ground, cell.ink ?? ink] : [cell.ink ?? ink, cell.ground];
    if (cell.letter === " " && !back && !cell.under) return "";
    // Half a cell is a pixel of the birds: its edge is on a pixel of the picture.
    const half = { "▀": "bottom", "▄": "top" }[cell.letter], middle = Math.round(size.height / 2);
    const lines = [cell.under && "underline", cell.struck && "line-through"].filter(Boolean).join(" ");
    const style = [
      `left:${x * size.width}px;top:${y * size.height}px;color:${front}`,
      half ? `background:linear-gradient(to ${half},${front} ${half === "bottom" ? middle : size.height - middle}px,${back ?? "transparent"} 0)` : back && `background:${back}`,
      cell.bold && "font-weight:700", cell.faint && "opacity:.6", cell.italic && "font-style:italic",
      lines && `text-decoration:${lines}`,
      // The lines of a frame touch from one cell to the next, as in a terminal.
      /[│┃║]/.test(cell.letter) && "text-shadow:0 1px,0 -1px",
    ].filter(Boolean).join(";");
    return `<i style="${style}">${half ? "" : escape(cell.letter)}</i>`;
  })).join("");
}

/** The page the cells are drawn in. `margin` is around them. */
export function page(theme, { width, height, cell = CELL, margin = [Math.floor(CELL.height / 2), CELL.width] }, more = "") {
  const font = (name) => readFileSync(join(fonts, name)).toString("base64");
  return `<!doctype html><meta charset="utf-8"><style>
    @font-face { font-family: Mono; src: url(data:font/woff2;base64,${font("jetbrains-mono.woff2")}); font-weight: 100 800; }
    @font-face { font-family: Signs; src: url(data:font/woff2;base64,${font("jetbrains-mono-signs.woff2")}); font-weight: 100 800; }
    body { margin: 0; }
    #screen { box-sizing: border-box; width: ${width}px; height: ${height}px; padding: ${margin.map((one) => `${one}px`).join(" ")}; overflow: hidden; background: ${THEMES[theme].ground}; font: ${cell.width / 0.6}px/${cell.height}px Mono, Signs, Menlo, monospace; font-variant-ligatures: none; }
    #cells { position: relative; }
    i { position: absolute; width: ${cell.width}px; height: ${cell.height}px; font-style: normal; white-space: pre; }
  ${more}</style>`;
}
