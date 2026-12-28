// The pictures of the birds in the guide: the program draws them, point by point.
//   node docs/films/birds.mjs --volee <binary> [name…] [--out <folder>]
// One point of volee is one pixel of the file; the site enlarges it. A picture that moves is `name-frames.webp`:
// its pictures side by side, ten a second, which is the pace of volee. See README.md in this folder.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { THEMES, cellsOf, openTerminal, wordsOf } from "./screen.mjs";
import takes from "./takes.mjs";

const { values: options, positionals: asked } = parseArgs({
  allowPositionals: true,
  options: { volee: { type: "string" }, out: { type: "string" } },
});
if (!options.volee || !existsSync(options.volee)) throw new Error("give the program to film: --volee <binary>");
const volee = resolve(options.volee);
const out = options.out ? resolve(options.out) : fileURLToPath(new URL("../public/birds/", import.meta.url));
const PACE = 100, LONGEST = 16383;
const sleep = (seconds) => new Promise((done) => setTimeout(done, seconds * 1000));

/** The invented agents of a real volee (flock.py): `ask("works", "refunds-api")`. */
async function flock() {
  const script = fileURLToPath(new URL("flock.py", import.meta.url));
  const program = spawn("python3", [script, volee], { stdio: ["pipe", "pipe", "inherit"], env: { ...process.env, PYTHONDONTWRITEBYTECODE: "1" } });
  const ended = new Promise((done) => program.on("close", done));
  const lines = createInterface({ input: program.stdout })[Symbol.asyncIterator]();
  const next = async () => {
    const { value, done } = await lines.next();
    if (done) throw new Error("flock.py ended");
    return value;
  };
  const world = JSON.parse(await next());
  return {
    ...world,
    ask: async (...words) => { program.stdin.write(`${JSON.stringify(words)}\n`); await next(); },
    close: async () => { program.stdin.end(); await ended; },
  };
}

/** The screens of so many seconds, one for each picture of volee. */
async function watch(terminal, columns, seconds) {
  const seen = [], began = performance.now();
  while (performance.now() - began < seconds * 1000) {
    const read = await terminal.read();
    if (read !== seen.at(-1)?.read) seen.push({ at: performance.now() - began, read });
  }
  const pictures = [];
  let shown = 0;
  for (let at = seen[0].at + PACE / 2; at < seconds * 1000; at += PACE) {
    while (seen[shown + 1]?.at <= at) shown++;
    pictures.push(seen[shown].read);
  }
  const read = new Map();
  return pictures.map((one) => {
    if (!read.has(one)) read.set(one, cellsOf(one, columns));
    return read.get(one);
  });
}

const GROUND = `rgb(${THEMES.dark.ground.match(/\w\w/g).map((one) => parseInt(one, 16))})`;

/** The points of a part of the screen, or nothing when there is a letter in it: a bubble, a name. */
function pointsOf(cells, { left, top, width, height }, name) {
  const points = Buffer.alloc(width * height * 3);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    const cell = cells[(top + y) >> 1]?.[left + x];
    if (!cell) throw new Error(`${name}: the picture goes past the screen`);
    const upper = (top + y) % 2 === 0;
    const inked = { "▀": upper, "▄": !upper, "█": true, " ": false }[cell.letter];
    if (inked === undefined) return undefined;
    const color = (inked !== Boolean(cell.swapped) ? cell.ink : cell.ground) ?? GROUND;
    points.set(color.match(/\d+/g).map(Number), (y * width + x) * 3);
  }
  return points;
}

/** Where the picture is: its place is given from the name that volee writes under the bird. */
function place(cells, { by, width, height, right = 0, up = 0 }, name) {
  const lines = wordsOf(cells).split("\n");
  // The last line names the chosen bird too, and a bubble who speaks, above its bird.
  const row = lines.slice(0, -1).findLastIndex((line) => new RegExp(`(^|[^\\w-])${by}([^\\w-]|$)`).test(line));
  if (row < 0) throw new Error(`${name}: no "${by}" on the screen`);
  const middle = lines[row].indexOf(by) + Math.floor(by.length / 2);
  return { left: middle + right - Math.floor(width / 2), top: row * 2 - up - height, width, height };
}

const apart = (one, other) => {
  let count = 0;
  for (let at = 0; at < one.length; at += 3) if (one[at] !== other[at] || one[at + 1] !== other[at + 1] || one[at + 2] !== other[at + 2]) count++;
  return count;
};

/** The part that ends as it began, so that it can go round, with no letter in it. */
function round(pictures, [least, most], name) {
  let best;
  for (let first = 0; first + least < pictures.length; first++) for (let long = 0; long <= most && pictures[first + long]; long++) {
    if (long < least) continue;
    const jump = apart(pictures[first], pictures[first + long]);
    if (!best || jump < best.jump) best = { first, long, jump };
  }
  if (!best) throw new Error(`${name}: there is always a letter in the picture`);
  return { ...best, pictures: pictures.slice(best.first, best.first + best.long) };
}

/** Writes a picture without losing a point of it, and reads it back to be sure. */
function write(name, pictures, { width, height }) {
  const across = pictures.length * width;
  if (across > LONGEST) throw new Error(`${name}: ${across} pixels wide, and ${LONGEST} at most`);
  const row = Buffer.alloc(across * height * 3);
  pictures.forEach((one, index) => {
    for (let y = 0; y < height; y++) one.copy(row, (y * across + index * width) * 3, y * width * 3, (y + 1) * width * 3);
  });
  const folder = mkdtempSync(join(tmpdir(), "volee-birds-")), raw = join(folder, "points.ppm"), file = join(out, `${name}.webp`);
  try {
    writeFileSync(raw, Buffer.concat([Buffer.from(`P6\n${across} ${height}\n255\n`), row]));
    execFileSync("cwebp", ["-quiet", "-lossless", "-exact", "-z", "9", raw, "-o", file]);
    const back = execFileSync("ffmpeg", ["-v", "error", "-i", file, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], { maxBuffer: 1 << 28 });
    if (!back.equals(row)) throw new Error(`${name}: the file does not have the points of the screen`);
  } finally { rmSync(folder, { recursive: true, force: true }); }
  return `${name}.webp ${across} x ${height}, ${(statSync(file).size / 1024).toFixed(1)} KB`;
}

mkdirSync(out, { recursive: true });
for (const { columns, rows, demo, steps } of takes) {
  const named = steps.filter((step) => step.take).map((step) => step.take);
  if (asked.length && !named.some((name) => asked.includes(name))) continue;
  const agents = demo ? undefined : await flock();
  let terminal;
  try {
    const { command, env } = agents ?? { command: [volee, "demo"] };
    terminal = await openTerminal({ columns, rows, theme: "dark", command, env });
    for (const step of steps) {
      if (step.ask) await agents.ask(...step.ask);
      else if (step.key) await terminal.press(step.key);
      else if (step.hold) await sleep(step.hold);
      else if (step.see || step.clock) {
        const until = Date.now() + 40_000;
        // The clock of the demo's film jumps over seconds: any time from this one to the next minute will
        // do. The other times on the screen are the hours of the day.
        const seen = (words) => step.see ? words.includes(step.see)
          : (words.match(/\b\d\d:\d\d\b/g) ?? []).some((time) => time >= step.clock && time.slice(0, 3) === step.clock.slice(0, 3));
        while (!seen(wordsOf(cellsOf(await terminal.read(), columns)))) {
          if (Date.now() > until) throw new Error(`"${step.see ?? step.clock}" did not come`);
          await sleep(0.02);
        }
      } else if (step.take && (!asked.length || asked.includes(step.take))) {
        const { take: name, frames, seconds = frames ? 16 : 0.3, still = 0 } = step;
        const screens = await watch(terminal, columns, seconds);
        const where = place(screens[0], step, name);
        const pictures = screens.map((cells) => pointsOf(cells, where, name));
        if ((!frames || step.once) && !pictures.every(Boolean)) throw new Error(`${name}: there is a letter in the picture`);
        if (!frames) { console.log(write(name, [pictures[0]], where)); continue; }
        const loop = step.once ? { pictures, jump: "it does not go round" } : round(pictures, frames, name);
        console.log(write(name, [loop.pictures[still]], where));
        console.log(`  ${write(`${name}-frames`, loop.pictures, where)}, ${loop.pictures.length} pictures, points that jump: ${loop.jump}`);
      }
    }
  } finally {
    await terminal?.close();
    await agents?.close();
  }
}
