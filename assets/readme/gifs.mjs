// Makes the moving pictures of the README from the films of the site (docs/public/films), which are
// taken from the real volee: GitHub plays no film in a README, only a GIF.
// To stay light, each one keeps only the pictures where something changed, with the time each one lasts,
// and a few colours.
//
//   node assets/readme/gifs.mjs [name…] [--sheets <folder>]
//
// --sheets also writes, for each GIF, one picture with every one of its frames side by side: look at
// it before you commit, for a cut in the wrong place or anything that should not be shown.
// It needs ffmpeg, and changes no film.
import { spawnSync } from "node:child_process";
import { mkdirSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url)), films = fileURLToPath(new URL("../../docs/public/films/", import.meta.url));

// from, to: the seconds of the film that are kept. width: of the GIF, in pixels. colors: of its palette.
// The last picture stays two and a half seconds before the loop starts again.
const GIFS = {
  launch: { width: 620 },
  "look-around": { width: 620 },
  "answer-a-permission": { width: 620 },
  "to-review": { width: 620 },
  review: { width: 620 },
  merge: { width: 620 },
  "mission-start": { width: 620 },
  birds: { width: 620, colors: 64 },
};

const asked = process.argv.slice(2), at = asked.indexOf("--sheets");
const sheets = at < 0 ? null : asked.splice(at, 2)[1];
const names = asked.length ? asked : Object.keys(GIFS);

function ffmpeg(...args) {
  const ran = spawnSync("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y", ...args], { stdio: ["ignore", "inherit", "inherit"] });
  if (ran.status !== 0) throw new Error(`ffmpeg failed: ${args.join(" ")}`);
}

let all = 0;
for (const name of names) {
  const gif = GIFS[name];
  if (!gif) throw new Error(`${name}: no such picture. There are: ${Object.keys(GIFS).join(", ")}`);
  const cut = [...(gif.from ? ["-ss", String(gif.from)] : []), ...(gif.to ? ["-to", String(gif.to)] : [])];
  const made = `${here}${name}.gif`;
  // The webm has less noise than the mp4, and noise is what makes a GIF heavy.
  ffmpeg(...cut, "-i", `${films}${name}.webm`, "-vf",
    `fps=10,mpdecimate=hi=64*200:lo=64*60:frac=0.05,scale=${gif.width}:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=${gif.colors ?? 32}:stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle`,
    "-fps_mode", "vfr", "-final_delay", "250", "-an", "-map_metadata", "-1", made);
  const weight = statSync(made).size;
  all += weight;
  console.log(`${name}.gif  ${Math.round(weight / 1024)} KB`);
  if (sheets) {
    mkdirSync(sheets, { recursive: true });
    const frames = Number(spawnSync("ffprobe", ["-v", "error", "-count_frames", "-show_entries", "stream=nb_read_frames", "-of", "csv=p=0", made], { encoding: "utf8" }).stdout);
    ffmpeg("-i", made, "-vf", `tile=4x${Math.ceil(frames / 4)}:padding=6:color=white`, "-fps_mode", "passthrough", "-frames:v", "1", `${sheets}/${name}.png`);
  }
}
console.log(`${names.length} pictures, ${Math.round(all / 1024)} KB`);
