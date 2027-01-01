// The spaces of the French pages, once built: none is ordinary before ; ? ! : »
// nor after «, outside code. site/french.mjs puts them at the build.

import { readFileSync } from "node:fs";
import { join } from "node:path";

import { loose } from "../site/french.mjs";
import { report } from "./check-pages.mjs";
import { builtPages, dist } from "./check-site.mjs";

const problems = [];
const pages = builtPages().filter((file) => file.startsWith("fr/"));
let kept = 0;
for (const file of pages) {
  const html = readFileSync(join(dist, file), "utf8");
  kept += (html.match(/[\u202F\u00A0][;?!:»]|«\u00A0/g) ?? []).length;
  for (const where of loose(html)) problems.push(`${file}: an ordinary space beside a sign of French: "${where}"`);
}
if (pages.length > 0 && kept === 0) problems.push("no French page has a no-break space: the build did not put them");
report("french", problems, `${pages.length} French pages, ${kept} no-break spaces`);
