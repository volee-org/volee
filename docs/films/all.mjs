// Makes everything again with one program: every film, every picture of the birds, the tree of the README.
//   node docs/films/all.mjs --volee <binary> [name…] [--dry] [--out <folder>] [--sheets <folder>]
// Each film is made alone, so that one that fails stops no other, and a film with real agents is tried
// twice: what a model writes is not the same each time. At the end it says what failed, and exits with 1
// when anything did. `--dry` only says what it would do. `--out` puts everything in a folder of its own, to try
// without touching the site, and `--sheets` puts the sheets where you say. See README.md in this folder.
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values: options, positionals: asked } = parseArgs({
  allowPositionals: true,
  options: { volee: { type: "string" }, dry: { type: "boolean" }, out: { type: "string" }, sheets: { type: "string" } },
});
if (!options.volee || !existsSync(options.volee)) throw new Error("give the program to film: --volee <binary>");
const volee = resolve(options.volee);
const here = fileURLToPath(new URL(".", import.meta.url)), root = resolve(here, "../..");
const out = options.out && resolve(options.out);
const logs = join(out ?? join(root, "target/films"), "logs"), sheets = options.sheets ? resolve(options.sheets) : join(out ?? join(root, "target/films"), "sheets");
/** Where each kind goes when a folder was asked for; else where the site and the README take them. */
const to = (kind) => (out ? ["--out", join(out, kind)] : []);

const scenes = readdirSync(join(here, "scenes")).map((file) => file.replace(/\.mjs$/, "")).sort();
/** A scene with real agents calls a model: it comes after the others, and has two tries. */
const real = (name) => /^\s*agents\s*:/m.test(readFileSync(join(here, "scenes", `${name}.mjs`), "utf8"));
const work = [
  ...scenes.filter((name) => !real(name)).map((name) => ({ name, tries: 1, run: ["docs/films/make.mjs", "--volee", volee, "--sheets", sheets, ...to("films"), name] })),
  ...scenes.filter(real).map((name) => ({ name, tries: 2, run: ["docs/films/make.mjs", "--volee", volee, "--sheets", sheets, ...to("films"), name] })),
  { name: "the birds", tries: 1, run: ["docs/films/birds.mjs", "--volee", volee, ...to("birds")] },
  { name: "the tree of the README", tries: 1, run: ["assets/readme/tree.mjs", "--volee", volee, ...to("readme")] },
];
const known = work.map(({ name }) => name);
for (const name of asked) if (!known.includes(name)) throw new Error(`nothing is named "${name}". There are: ${known.join(", ")}`);
const chosen = work.filter(({ name }) => !asked.length || asked.includes(name));

if (options.dry) {
  for (const { name, tries, run } of chosen) console.log(`${name}${tries > 1 ? " (two tries)" : ""}: node ${run.join(" ").replaceAll(volee, "<binary>").replaceAll(`${root}/`, "")}`);
  process.exit();
}
mkdirSync(logs, { recursive: true });
const failed = [];
for (const { name, tries, run } of chosen) {
  const began = Date.now();
  let done;
  for (let turn = 1; turn <= tries && done?.status !== 0; turn++) {
    done = spawnSync(process.execPath, run, { cwd: root, encoding: "utf8", maxBuffer: 64 << 20 });
    writeFileSync(join(logs, `${name.replaceAll(" ", "-")}.log`), `${done.stdout}${done.stderr}`);
  }
  const lasted = `${Math.round((Date.now() - began) / 1000)} s`;
  if (done.status === 0) console.log(`made    ${name} (${lasted})`);
  else {
    // The reason is the first line that says an error, not the stack under it.
    const why = `${done.stderr}`.split("\n").find((line) => /^\w*Error(:| \[)/.test(line))?.trim().slice(0, 160) ?? `ended with ${done.status ?? done.signal}`;
    failed.push({ name, why });
    console.log(`FAILED  ${name} (${lasted}): ${why}`);
  }
}
console.log(`\n${chosen.length - failed.length} of ${chosen.length} made. Sheets: ${sheets.replace(`${root}/`, "")}. What each one said: ${logs.replace(`${root}/`, "")}`);
if (failed.length) {
  console.log(`\nFailed:\n${failed.map(({ name, why }) => `- ${name}: ${why}`).join("\n")}`);
  console.log("\nA scene that fails waits for words the screen no longer has: node docs/films/make.mjs --volee <binary> --words <name>");
  process.exit(1);
}
console.log("Then: look at each sheet, build the site, and node assets/readme/build.mjs for the oak of the README.");
