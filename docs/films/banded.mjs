// What the films with a band share: one scene played once in the real program, and the film made from it, with a band
// above the screen that says the step, in one language. Used by story.mjs and diff.mjs. See README.md.
//
//   film --volee <binary> --take <folder> [--words]
//   draw --take <folder> --out <folder> [--language en|fr] [--width 1708]
//   draw --take <folder> --out docs/public/films --language en --site
//
// `film` plays the scene and keeps every screen with its time (the take). `draw` makes a film from a take: the
// screens as the program drew them, and above them the band.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { refuse } from "./guard.mjs";
import { cellsOf, draw, helper, openTerminal, page, THEMES, wordsOf } from "./screen.mjs";


const { values: options, positionals: [verb] } = parseArgs({
  allowPositionals: true,
  options: {
    volee: { type: "string" }, take: { type: "string" }, out: { type: "string" }, words: { type: "boolean" },
    language: { type: "string", default: "en" }, width: { type: "string", default: "1708" }, site: { type: "boolean" },
  },
});
const here = fileURLToPath(new URL(".", import.meta.url));
const THEME = "dark", COLUMNS = 120, ROWS = 35;
/** One cell of the picture: 120 columns are 1708 pixels, twice the width the README shows. 120 is the least at
    which the review window shows its files beside the change (`review::WIDE`): a wider terminal would only make
    the letters smaller on the page. */
const CELL = { width: 14, height: 30 };
const BAND = 170, LIGHT = 0.9, REST = 4;
const sleep = (seconds) => new Promise((done) => setTimeout(done, seconds * 1000));
const now = () => performance.now() / 1000;

const SIGNS = { Enter: "↵", Escape: "esc", Space: "space", Tab: "tab", Up: "↑", Down: "↓", Left: "←", Right: "→" };

/** Plays the scene once, in a terminal and a world of their own, and keeps what was seen. */
async function film({ name, script, scene }) {
  if (!options.volee || !options.take) throw new Error("give the program and where the take goes: --volee <binary> --take <folder>");
  const volee = realpathSync(options.volee);
  const version = execFileSync(volee, ["--version"], { encoding: "utf8", env: { PATH: "/usr/bin:/bin", HOME: "/nowhere" } }).trim();
  const play = await helper(script, volee);
  const seen = [], keys = [], cuts = [], marks = [], said = [], stills = {};
  let terminal, goes = true, failed;
  const words = () => (seen.length ? wordsOf(cellsOf(seen.at(-1).read, COLUMNS)) : "");
  try {
    said.push(["repository", await play.ask("repository")]);
    terminal = await openTerminal({ columns: COLUMNS, rows: ROWS, theme: THEME, command: play.world.command, env: play.world.env });
    const watch = (async () => {
      while (goes) {
        const at = now(), read = await terminal.read();
        if (read !== seen.at(-1)?.read) {
          refuse(wordsOf(cellsOf(read, COLUMNS)), name, play.world.folder);
          seen.push({ at, read });
        }
        await sleep(0.02);
      }
    })().catch((error) => { failed = error; });
    const until = async (text) => {
      for (const end = now() + 40; ![text].flat().some((one) => words().includes(one)); await sleep(0.01)) {
        if (failed) throw failed;
        if (now() > end) throw new Error(`"${text}" never came. The screen:\n${words()}`);
      }
      return seen.at(-1).at;
    };
    await until("no agent yet");
    await sleep(1);
    let start = now();
    for (const step of scene) {
      if (step.hold) await sleep(step.hold);
      else if (step.key) { keys.push({ at: now(), key: step.key }); await terminal.press(step.key); }
      else if (step.write) {
        keys.push({ at: now(), says: step.says });
        for (const letter of step.write) { await terminal.write(letter); await sleep(0.05); }
      }
      else if (step.step) marks.push({ at: now(), step: step.step });
      // What came before is not in the film: it prepares it.
      else if (step.start) { start = now(); cuts.length = 0; }
      else if (step.still) stills[step.still] = seen.at(-1).read;
      else if ("look" in step) marks.push({ at: now(), look: step.look });
      else if (step.cut) { const from = now() + 0.25; cuts.push({ from, to: Math.max(from, await until(step.cut)) }); }
      else if (step.agent) {
        const from = now(), answer = await play.ask(...step.agent);
        said.push([step.agent[0], answer]);
        // `rest`: what volee needs to see what the agent did, taken out of the film with it.
        if (step.rest) await sleep(step.rest);
        if (step.out) cuts.push({ from, to: now() });
      }
      else throw new Error(`a step nobody knows: ${JSON.stringify(step)}`);
      if (failed) throw failed;
      if (options.words) console.log(`${JSON.stringify(step)}\n${words().replaceAll(play.world.folder, "<trial>")}\n`);
    }
    const end = now();
    said.push(["log", await play.ask("log")]);
    goes = false;
    await watch;
    if (failed) throw failed;
    mkdirSync(options.take, { recursive: true });
    const trial = (text) => text.replaceAll(play.world.folder, "<trial>");
    writeFileSync(join(options.take, "take.json"), JSON.stringify({
      version, columns: COLUMNS, rows: ROWS, start, end, keys, cuts, marks, stills,
      // The screens are kept as they were read, the folder of the trial included: nothing of a screen is rewritten.
      seen, said: JSON.parse(trial(JSON.stringify(said))),
    }));
    console.log(`${version}: ${seen.length} screens in ${(end - start).toFixed(1)} s, kept in ${join(options.take, "take.json")}`);
    for (const [what, answer] of said) console.log(`  ${what}: ${JSON.stringify(answer).slice(0, 300)}`);
  } catch (error) {
    try { console.error((await play.ask("daemon")).log.replaceAll(play.world.folder, "<trial>")); } catch { /* It is gone. */ }
    throw error;
  } finally { goes = false; await terminal?.close(); await play.close(); }
}

/** The pictures of the film, each with how long it stays: the cuts are taken out here. */
function montage({ columns, start, end, seen, keys, marks, ...take }, leftOut) {
  // The time a screen with the words of `leftOut` is there is cut out, and the key that leaves it stays in the band.
  const empty = seen.map(({ read }) => Boolean(leftOut) && wordsOf(cellsOf(read, columns)).includes(leftOut));
  const cuts = [...take.cuts, ...seen.flatMap((one, index) => (empty[index] ? [{ from: one.at, to: seen[index + 1]?.at ?? end }] : []))];
  const inCut = (at) => cuts.some(({ from, to }) => at >= from && at < to);
  const film = (at) => at - start - cuts.reduce((all, { from, to }) => all + Math.max(0, Math.min(at, to) - from), 0);
  const times = [start, ...seen.map(({ at }) => at), ...keys.flatMap(({ at }) => [at, at + LIGHT]), ...marks.map(({ at }) => at), ...cuts.map(({ to }) => to)]
    .filter((at) => at >= start && at < end && !inCut(at)).sort((a, b) => a - b);
  const at = (time) => {
    const step = marks.findLast((one) => one.step && one.at <= time) ?? { step: 1, at: start };
    return {
      read: seen.findLast((one) => one.at <= time).read,
      step: step.step,
      look: marks.findLast((one) => "look" in one && one.at <= time)?.look ?? null,
      // The same key pressed again and again is one cap, with how many times.
      keys: keys.filter((one) => one.at >= step.at && one.at <= time).reduce((caps, one) => {
        const last = caps.at(-1);
        if (last && one.key && last.key === one.key) caps[caps.length - 1] = { ...one, times: last.times + 1 };
        else caps.push({ ...one, times: 1 });
        return caps;
      }, []).map((one, index, all) => ({ ...one, lit: index === all.length - 1 && time < one.at + LIGHT })),
    };
  };
  const pictures = times.map((time, index) => ({ ...at(time), time: film(time), stays: film(times[index + 1] ?? end) - film(time) }));
  pictures.at(-1).stays = Math.max(pictures.at(-1).stays, REST);
  return pictures.filter(({ stays }) => stays > 0.001);
}

const STYLE = `
  @font-face { font-family: Text; src: url(data:font/woff2;base64,${readFileSync(join(here, "../public/fonts/figtree.woff2")).toString("base64")}); font-weight: 300 900; }
  #film { position: relative; width: max-content; }
  #band { box-sizing: border-box; width: ${(COLUMNS + 2) * CELL.width}px; height: ${BAND}px; padding: 0 34px; display: flex; align-items: center; gap: 30px; background: #f6f1e7; color: #1d1b26; font-family: Text, sans-serif; border-bottom: 6px solid #e0682f; }
  #count { flex: none; font: 800 44px/1 Text; color: #e0682f; letter-spacing: -1px; white-space: nowrap; }
  #count small { font: 600 26px/1 Text; color: #8a8374; }
  #said { flex: 1; min-width: 0; }
  #title { font: 800 42px/1.1 Text; letter-spacing: -0.5px; white-space: nowrap; }
  #sentence { margin-top: 8px; font: 500 26px/1.22 Text; color: #4b4757; text-wrap: balance; }
  #keys { flex: none; display: flex; align-items: center; gap: 10px; font: 700 30px/1 Mono, Signs, monospace; }
  kbd { font: inherit; min-width: 26px; white-space: nowrap; padding: 12px 14px 14px; text-align: center; border-radius: 10px; color: #4b4757; background: #fffdf8; border: 2px solid #b9b2a2; border-bottom-width: 5px; }
  kbd.says { font: 600 24px/1 Text; font-style: italic; }
  kbd.lit { color: #fff; background: #e0682f; border-color: #b44c1c; }
  #played { position: absolute; right: 34px; top: 10px; font: 600 19px/1 Text; color: #8a8374; }
  #stage { position: relative; overflow: hidden; }
  #light { position: absolute; display: none; border-radius: 14px; box-shadow: 0 0 0 4000px rgba(5, 5, 12, .42); }`;

/** Where the light goes in one screen: the words are looked for, and no words means no light. */
function lightOf(look, rows) {
  if (!look) return null;
  for (const [y, row] of rows.entries()) {
    const x = row.map(({ letter }) => letter).join("").indexOf(look.at);
    if (x >= 0) {
      const left = Math.max(0, x + look.dx), top = Math.max(0, y + look.dy);
      return { x: left, y: top, w: Math.min(look.w, row.length - left), h: look.h };
    }
  }
  return null;
}

async function drawFilm({ name: film, bands, leftOut, poster }) {
  if (!options.take || !options.out) throw new Error("give the take and where the film goes: --take <folder> --out <folder>");
  const band = bands[options.language];
  if (!band) throw new Error(`no band in ${options.language}: there are ${Object.keys(bands).join(", ")}`);
  const take = JSON.parse(readFileSync(join(options.take, "take.json"), "utf8"));
  const pictures = montage(take, leftOut);
  const margin = [CELL.height / 2, CELL.width];
  const screen = { width: (take.columns + 2) * CELL.width, height: (take.rows + 1) * CELL.height, cell: CELL, margin };
  const size = { width: screen.width, height: screen.height + BAND };
  const require = createRequire(join(here, "../package.json")), { chromium } = require("@playwright/test");
  const work = mkdtempSync(join(realpathSync(tmpdir()), `volee-${film}-`));
  const browser = await chromium.launch();
  const name = `${film}.${options.language}`, out = options.out;
  try {
    const tab = await browser.newPage({ viewport: size });
    await tab.setContent(`${page(THEME, screen, STYLE)}<div id="film"><div id="band"><div id="count"></div><div id="said"><div id="title"></div><div id="sentence"></div></div><div id="keys"></div><div id="played"></div></div><div id="stage"><div id="screen"><div id="cells"></div></div><div id="light"></div></div></div>`);
    const show = async (picture) => {
      const rows = cellsOf(picture.read, take.columns), [title, sentence] = band.steps[picture.step - 1];
      const light = lightOf(picture.look, rows);
      const caps = picture.keys.slice(-7).map((one) => ({ sign: one.says ? band.says[one.says] : `${band.signs?.[one.key] ?? SIGNS[one.key] ?? one.key}${one.times > 1 ? ` ×${one.times}` : ""}`, says: Boolean(one.says), lit: one.lit }));
      await tab.evaluate(async ([cells, words, caps, light, cell, margin]) => {
        document.querySelector("#cells").innerHTML = cells;
        document.querySelector("#count").innerHTML = words.count;
        document.querySelector("#title").textContent = words.title;
        document.querySelector("#sentence").textContent = words.sentence;
        document.querySelector("#played").textContent = words.played;
        document.querySelector("#keys").replaceChildren(...caps.map(({ sign, lit, says }) => Object.assign(document.createElement("kbd"), { textContent: sign, className: `${lit ? "lit" : ""} ${says ? "says" : ""}` })));
        const lamp = document.querySelector("#light");
        lamp.style.display = light ? "block" : "none";
        if (light) Object.assign(lamp.style, { left: `${margin[1] + light.x * cell.width - 6}px`, top: `${margin[0] + light.y * cell.height - 6}px`, width: `${light.w * cell.width + 12}px`, height: `${light.h * cell.height + 12}px` });
        await document.fonts.ready;
      }, [draw(rows, THEME, CELL), { count: `${picture.step} <small>/ ${band.steps.length}</small>`, title, sentence, played: band.played }, caps, light, CELL, margin]);
    };
    const list = ["ffconcat version 1.0"], drawn = new Map();
    for (const picture of pictures) {
      const key = JSON.stringify([picture.read, picture.step, picture.look, picture.keys.map(({ key, says, lit, times }) => [key, says, lit, times])]);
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
    // The sheet: the moment each step ends on, and the last picture.
    const ends = band.steps.map((_, index) => pictures.findLast((one) => one.step === index + 1)).filter(Boolean);
    for (const [index, picture] of ends.entries()) { await show(picture); await tab.screenshot({ path: join(work, `end-${index}.png`) }); }
    await tab.close();

    const ffmpeg = (...args) => execFileSync("nice", ["-n", "15", "ffmpeg", "-v", "error", "-y", ...args], { stdio: ["ignore", "inherit", "inherit"], env: { ...process.env, SVT_LOG: "1" } });
    const seconds = pictures.reduce((all, { stays }) => all + stays, 0), width = Number(options.width);
    const input = ["-f", "concat", "-i", join(work, "list")], length = ["-t", seconds.toFixed(2), "-an", "-map_metadata", "-1"];
    const made = [];
    const file = (end) => { made.push(`${name}.${end}`); return join(out, `${name}.${end}`); };
    if (options.site) {
      // For a page of the site: the three files its films are made of (site/films.mjs), under its limits of
      // weight, named <film>-en and <film>-fr. The still is the end of the step `poster`.
      const site = (end) => { made.push(`${film}-${options.language}.${end}`); return join(out, `${film}-${options.language}.${end}`); };
      ffmpeg(...input, "-vf", "fps=10,format=yuv420p", "-c:v", "libsvtav1", "-crf", "47", "-preset", "4", "-g", "480", ...length, site("webm"));
      ffmpeg(...input, "-vf", "fps=10,format=yuv420p", "-c:v", "libx264", "-crf", "34", "-preset", "veryslow", "-tune", "animation", "-g", "480", "-movflags", "+faststart", ...length, site("mp4"));
      ffmpeg("-i", join(work, `end-${poster - 1}.png`), "-frames:v", "1", join(work, "still.png"));
      await require("sharp")(join(work, "still.png")).webp({ quality: 55, effort: 6 }).toFile(site("webp"));
      for (const one of made) console.log(`  ${one.padEnd(22)} ${Math.ceil(statSync(join(out, one)).size / 1024)} KB`);
      console.log(`${film}-${options.language}: ${JSON.stringify({ width: size.width, height: size.height, seconds: Number(seconds.toFixed(1)), volee: take.version })}`);
      return;
    }
    ffmpeg(...input, "-vf", "fps=20,format=yuv420p", "-c:v", "libx264", "-crf", "24", "-preset", "slow", "-tune", "animation", "-g", "400", "-movflags", "+faststart", ...length, file("mp4"));
    ffmpeg(...input, "-vf", `fps=10,scale=${width}:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=96:stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle`, "-final_delay", `${REST * 100}`, ...length, file("gif"));
    ffmpeg(...ends.flatMap((_, index) => ["-i", join(work, `end-${index}.png`)]), "-filter_complex", `${ends.map((_, index) => `[${index}:v]scale=${size.width / 2}:-1[s${index}]`).join(";")};${ends.map((_, index) => `[s${index}]`).join("")}xstack=inputs=${ends.length}:layout=${ends.map((_, index) => `${index % 2 ? "w0" : "0"}_${Array.from({ length: Math.floor(index / 2) }, () => "h0").join("+") || "0"}`).join("|")}:fill=black`, "-frames:v", "1", file("sheet.png"));
    for (const [index] of ends.entries()) ffmpeg("-i", join(work, `end-${index}.png`), "-frames:v", "1", join(out, `${name}.step-${index + 1}.png`));
    console.log(`${name}: ${take.version}, ${seconds.toFixed(1)} s, ${size.width} x ${size.height}, ${drawn.size} pictures`);
    let from = 0;
    for (const [index, [title]] of band.steps.entries()) {
      const stays = pictures.filter((one) => one.step === index + 1).reduce((all, { stays }) => all + stays, 0);
      console.log(`  ${index + 1}. ${title.padEnd(36)} ${from.toFixed(1).padStart(5)} s, ${stays.toFixed(1)} s`);
      from += stays;
    }
    for (const one of made) console.log(`  ${one.padEnd(22)} ${Math.ceil(statSync(join(out, one)).size / 1024)} KB`);
  } finally { await browser.close(); rmSync(work, { recursive: true, force: true }); }
}

/** Does what the command line asks for the film `name`: `script` prepares its world and plays its agent, `scene` is
    what happens, `bands` the band in each language, `poster` the step whose last picture is the still of the site,
    and `leftOut` the words of a screen that is cut out. */
export async function banded(one) {
  if (verb === "film") await film(one);
  else if (verb === "draw") await drawFilm(one);
  else throw new Error("say what to do: film, or draw");
}
