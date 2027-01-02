// Every check of the site, one after the other: `npm run check`. All of them
// run, whatever the first ones say; one that fails makes the whole fail.
//
//   VOLEE_BIN     the program the commands are read from (needed)
//   VOLEE_SOURCE  the checkout or the git ref the keys and the settings are read
//                 from; this checkout when it is not set

import { spawnSync } from "node:child_process";

import { docs } from "./check-pages.mjs";

const failed = [];
for (const script of ["check-twins.mjs", "build", "check:text", "check:links", "check-languages.mjs", "check-french.mjs", "check:names", "check:browser"]) {
  console.log(`\n== ${script}`);
  const [program, ...words] = script.endsWith(".mjs") ? [process.execPath, `scripts/${script}`] : ["npm", "run", "--silent", script];
  const { status } = spawnSync(program, words, { cwd: docs, stdio: "inherit" });
  if (status !== 0) failed.push(script);
}
console.log(failed.length > 0 ? `\nFailed: ${failed.join(", ")}` : "\nEvery check passed.");
process.exitCode = failed.length > 0 ? 1 : 0;
