// Makes the films of the guide. See README.md.
//
//   node docs/films/make.mjs --volee <binary> [name…] [--out <folder>] [--sheets <folder>] [--words]
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { hostname, tmpdir, userInfo } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { cellsOf, draw, openTerminal, page, pictureSize, THEMES, wordsOf } from "./screen.mjs";

const { values: options, positionals: asked } = parseArgs({
  allowPositionals: true,
  options: { volee: { type: "string" }, out: { type: "string" }, sheets: { type: "string" }, words: { type: "boolean" } },
});
if (!options.volee) throw new Error("give the program to film: --volee <binary>");
const volee = realpathSync(options.volee);
const here = fileURLToPath(new URL(".", import.meta.url));
const out = options.out ?? join(here, "../public/films");
const { chromium } = createRequire(join(here, "../package.json"))("@playwright/test");

const THEME = "dark";
/** The strip of the keys, under the screen and outside of it. */
const STRIP = 78;
const FRAMES = 20;
/** How long the key of the moment is lit. */
const LIGHT = 0.9;
/** A cut is seen: the screen darkens and comes back, for these moments and this much. */
const VEIL = [0.35, 0.7, 1, 1, 0.7, 0.35];
const VEIL_STAYS = 0.06;
/** How long the end stays before the film starts again, at least. */
const REST = 1;

const sleep = (seconds) => new Promise((done) => setTimeout(done, seconds * 1000));
const now = () => performance.now() / 1000;

/** What no film may show. The names of this machine are read here, and written nowhere. */
const git = (key) => { try { return execFileSync("git", ["config", "--global", key], { encoding: "utf8" }).trim(); } catch { return ""; } };
const own = [userInfo().username, hostname().replace(/\..*/, ""), git("user.name"), git("user.email")].filter((word) => word.length > 2);
const literal = (word) => word.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
const NEVER = [
  /[\w.+-]+@[\w-]+(\.[\w-]+)+/, /\/Users\/|\/private\/|\/var\/folders\//, /sk-ant-|oauth/i, /organi[sz]ation/i,
  ...own.map((word) => new RegExp(`(?<![\\p{L}\\d])${literal(word)}(?![\\p{L}\\d])`, "iu")),
];
function refuse(rows, name) {
  const lines = wordsOf(rows).split("\n");
  // A word cut at the end of a line goes on in the next one: the frames between them are left out.
  const joined = lines.map((line) => line.replace(/^[\s│┃║|]+|[\s│┃║|]+$/g, "")).join("");
  for (const word of NEVER) {
    if (word.test(lines.join("\n")) || word.test(joined)) throw new Error(`${name}: the screen shows something private (${own.some((one) => word.source.includes(literal(one))) ? "a name of this machine" : word}). No film is made.`);
  }
}

/** Plays a scene. Gives the screens that were seen, the keys and the cuts, each with its time. */
async function record(name, scene) {
  if (scene.columns > 60) throw new Error(`${name}: more than 60 columns cannot be read on a phone`);
  const terminal = await openTerminal({ ...scene, theme: THEME, command: [volee, ...scene.command] });
  const seen = [], keys = [], cuts = [];
  let goes = true, still, failed;
  const words = () => (seen.length ? wordsOf(seen.at(-1).rows) : "");
  const watch = (async () => {
    while (goes) {
      const at = now(), read = await terminal.read();
      if (read !== seen.at(-1)?.read) {
        const rows = cellsOf(read, scene.columns);
        refuse(rows, name);
        seen.push({ at, read, rows });
      }
      await sleep(0.02);
    }
  })().catch((error) => { failed = error; });
  const until = async (text) => {
    for (const end = now() + 30; !words().includes(text); await sleep(0.01)) {
      if (failed) throw failed;
      if (now() > end) throw new Error(`${name}: "${text}" never came. The screen:\n${words()}`);
    }
    return seen.at(-1).at;
  };
  const play = async (steps) => {
    for (const step of steps) {
      if (step.hold) await sleep(step.hold);
      else if (step.see) await until(step.see);
      else if (step.key) { keys.push({ at: now(), key: step.key }); await terminal.press(step.key); }
      else if (step.write) for (const letter of step.write) { await terminal.write(letter); await sleep(0.06); }
      else if (step.cut) { const from = now(); cuts.push({ from, to: await until(step.cut) }); }
      else if (step.still) still = now();
      else throw new Error(`${name}: a step nobody knows: ${JSON.stringify(step)}`);
      if (failed) throw failed;
      if (options.words) console.log(`${JSON.stringify(step)}\n${words()}\n`);
    }
  };
  try {
    await until(scene.start);
    await play(scene.before ?? []);
    // What was done to get there is not in the film, nor are its keys.
    const start = now();
    keys.length = 0; cuts.length = 0; still = undefined;
    await play(scene.steps);
    const end = now();
    goes = false;
    await watch;
    if (failed) throw failed;
    return { start, end, still: still ?? end, seen, keys, cuts };
  } finally { goes = false; await terminal.close(); }
}

const SIGNS = { Enter: "↵", Escape: "esc", Space: "space", Tab: "tab", Up: "↑", Down: "↓", Left: "←", Right: "→" };
const signOf = (key) => SIGNS[key] ?? key.replace(/^C-/, "ctrl+");

/** The pictures of a film, each with how long it stays: the cuts are taken out here. */
function montage({ start, end, still, seen, keys, cuts }) {
  const inCut = (at) => cuts.some(({ from, to }) => at >= from && at < to);
  const film = (at) => at - start - cuts.reduce((all, { from, to }) => all + Math.max(0, Math.min(at, to) - from), 0);
  const times = [start, ...seen.map(({ at }) => at), ...keys.flatMap(({ at }) => [at, at + LIGHT]), ...cuts.map(({ to }) => to)]
    .filter((at) => at >= start && at < end && !inCut(at)).sort((a, b) => a - b);
  const at = (time) => ({
    rows: seen.findLast((one) => one.at <= time).rows,
    keys: keys.filter((one) => one.at <= time).map((one) => ({ sign: signOf(one.key), lit: time < one.at + LIGHT })).map((one, index, all) => ({ ...one, lit: one.lit && index === all.length - 1 })),
  });
  const pictures = times.map((time, index) => ({ ...at(time), time, stays: film(times[index + 1] ?? end) - film(time) }));
  for (const { from, to } of cuts) {
    const veiled = VEIL.map((veil, index) => ({ ...at(index < VEIL.length / 2 ? from : to), veil, stays: VEIL_STAYS }));
    pictures.splice(pictures.findIndex((one) => one.time >= to), 0, ...veiled);
  }
  pictures.at(-1).stays = Math.max(pictures.at(-1).stays, REST);
  return { pictures: pictures.filter(({ stays }) => stays > 0.001), still: at(still) };
}

const STYLE = `
  #film { position: relative; width: max-content; background: #0b0b12; }
  #veil { position: absolute; inset: 0 0 ${STRIP}px; background: #0b0b12; }
  #keys { height: ${STRIP}px; box-sizing: border-box; padding: 0 15px; display: flex; align-items: center; justify-content: center; gap: 14px; font: 600 27px/1 Mono, Signs, monospace; }
  kbd { font: inherit; min-width: 22px; padding: 11px 13px 13px; text-align: center; border-radius: 9px; color: #b9bdd6; border: 2px solid #6a6e8c; }
  kbd.lit { color: #0b0b12; background: #fff; border-color: #fff; transform: scale(1.12); }`;

const ffmpeg = (...args) => execFileSync("nice", ["-n", "15", "ffmpeg", "-v", "error", "-y", ...args], { stdio: ["ignore", "inherit", "inherit"], env: { ...process.env, SVT_LOG: "1" } });
/** Two files, for every browser has one it reads: AV1 is the lightest, and Safari reads H.264. */
const VIDEO = {
  av1: { file: "webm", args: ["-c:v", "libsvtav1", "-crf", "40", "-preset", "3", "-g", "400"] },
  h264: { file: "mp4", args: ["-c:v", "libx264", "-crf", "25", "-preset", "veryslow", "-tune", "animation", "-g", "400", "-movflags", "+faststart"] },
};

async function make(browser, name) {
  const scene = (await import(new URL(`scenes/${name}.mjs`, import.meta.url))).default;
  const { pictures, still } = montage(await record(name, scene));
  const screen = pictureSize(scene.columns, scene.rows), size = { width: screen.width, height: screen.height + STRIP };
  size.height += size.height % 2;
  const work = mkdtempSync(join(realpathSync(tmpdir()), "volee-film-"));
  try {
    const tab = await browser.newPage({ viewport: size });
    await tab.setContent(`${page(THEME, screen, STYLE)}<div id="film"><div id="screen"><div id="cells"></div></div><div id="veil"></div><div id="keys"></div></div>`);
    const show = async ({ rows, keys, veil = 0 }) => tab.evaluate(async ([cells, caps, dark]) => {
      document.querySelector("#veil").style.opacity = dark;
      document.querySelector("#cells").innerHTML = cells;
      document.querySelector("#keys").replaceChildren(...caps.map(({ sign, lit }) => Object.assign(document.createElement("kbd"), { textContent: sign, className: lit ? "lit" : "" })));
      await document.fonts.ready;
    }, [draw(rows, THEME), keys.slice(-7), veil]);
    const list = ["ffconcat version 1.0"], drawn = new Map();
    for (const picture of pictures) {
      const key = JSON.stringify([picture.rows, picture.keys, picture.veil]);
      if (!drawn.has(key)) {
        drawn.set(key, `${drawn.size}.png`);
        await show(picture);
        await tab.screenshot({ path: join(work, drawn.get(key)) });
      }
      list.push(`file ${drawn.get(key)}`, `duration ${picture.stays.toFixed(4)}`);
    }
    list.push(list.at(-2));
    writeFileSync(join(work, "list"), `${list.join("\n")}\n`);

    mkdirSync(out, { recursive: true });
    await show(still);
    const png = (await tab.screenshot()).toString("base64");
    const webp = await tab.evaluate(async (data) => {
      const image = new Image(); image.src = `data:image/png;base64,${data}`; await image.decode();
      const canvas = Object.assign(document.createElement("canvas"), { width: image.width, height: image.height });
      canvas.getContext("2d").drawImage(image, 0, 0);
      return canvas.toDataURL("image/webp", 0.5).split(",")[1];
    }, png);
    writeFileSync(join(out, `${name}.webp`), Buffer.from(webp, "base64"));
    await tab.close();

    const seconds = pictures.reduce((all, { stays }) => all + stays, 0);
    const input = ["-f", "concat", "-i", join(work, "list")], length = ["-t", seconds.toFixed(2), "-an", "-map_metadata", "-1"];
    const made = [`${name}.webp`];
    for (const { file, args } of Object.values(VIDEO)) {
      ffmpeg(...input, "-vf", `fps=${FRAMES},format=yuv420p`, ...args, ...length, join(out, `${name}.${file}`));
      made.push(`${name}.${file}`);
    }
    if (scene.gif) {
      ffmpeg(...input, "-vf", "fps=10,scale=620:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=64:stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle", ...length, join(out, `${name}.gif`));
      made.push(`${name}.gif`);
    }
    if (options.sheets) {
      mkdirSync(options.sheets, { recursive: true });
      const across = Math.min(5, Math.ceil(seconds));
      ffmpeg("-i", join(out, `${name}.webm`), "-vf", `fps=1,scale=${Math.round(size.width / 2)}:-1,tile=${across}x${Math.ceil(Math.ceil(seconds) / across)}`, "-frames:v", "1", join(options.sheets, `${name}.png`));
    }
    console.log(`${name}: ${seconds.toFixed(1)} s, ${size.width} x ${size.height}, ${drawn.size} pictures`);
    for (const file of made) console.log(`  ${file.padEnd(name.length + 10)} ${Math.ceil(statSync(join(out, file)).size / 1024)} KB`);
    return { ...size, seconds: Number(seconds.toFixed(1)) };
  } finally { rmSync(work, { recursive: true, force: true }); }
}

const every = readdirSync(join(here, "scenes")).map((file) => file.replace(/\.mjs$/, ""));
for (const name of asked) if (!every.includes(name)) throw new Error(`no scene is named ${name}. There are: ${every.join(", ")}`);
const version = execFileSync(volee, ["--version"], { encoding: "utf8", env: { PATH: "/usr/bin:/bin", HOME: "/nowhere" } }).trim();
if (options.words) {
  for (const name of asked.length ? asked : every) await record(name, (await import(new URL(`scenes/${name}.mjs`, import.meta.url))).default);
  process.exit();
}
const browser = await chromium.launch();
try {
  const about = join(out, "films.json");
  let films = {};
  try { films = JSON.parse(readFileSync(about, "utf8")); } catch { /* The first ones. */ }
  for (const name of asked.length ? asked : every) films[name] = { ...await make(browser, name), volee: version };
  writeFileSync(about, `${JSON.stringify(Object.fromEntries(Object.entries(films).filter(([name]) => every.includes(name)).sort()), null, 2)}\n`);
} finally { await browser.close(); }
