// No dead link in the built site, anchors included; every address of the first
// site still leads to the right page; and so does every address of the site
// that volee itself writes.
//
//   node scripts/check-links.mjs [--source <checkout or git ref>]

import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";

import { OLD_ADDRESSES } from "./check-old-addresses.mjs";
import { report, repository } from "./check-pages.mjs";
import { openSource } from "./check-rust.mjs";
import { BASE, ORIGIN, addressOf, builtPages, fileOf, readPage } from "./check-site.mjs";

const { values: options } = parseArgs({ options: { source: { type: "string" } } });
const source = openSource(options.source ?? process.env.VOLEE_SOURCE ?? repository, repository);

const problems = [];
const pages = new Map(builtPages().map((file) => [file, readPage(file)]));

/** Where an address ends, once every page that sends on did; or what is wrong. */
function follow(url) {
  const seen = [];
  for (let at = url; ; ) {
    const file = fileOf(at.pathname);
    if (!file) return { error: `${at.pathname} is no page` };
    const page = pages.get(file);
    if (page?.onward) {
      if (seen.includes(file)) return { error: `${url.pathname} goes round in circles` };
      seen.push(file);
      const next = new URL(page.onward, ORIGIN + addressOf(file));
      if (!next.hash) next.hash = at.hash;
      at = next;
      continue;
    }
    const anchor = decodeURIComponent(at.hash.slice(1));
    if (anchor && page && !page.anchors.has(anchor)) {
      return { file, error: `${at.pathname} has no part called #${anchor}` };
    }
    return { file };
  }
}
const ours = (url) => url.origin === ORIGIN && (url.pathname + "/").startsWith(BASE);

let count = 0;
const outside = new Set();
for (const [file, page] of pages) {
  const said = new Set();
  for (const { to, tag } of page.links) {
    // The page of the addresses that lead nowhere has none itself.
    if (file === "404.html" && tag === "link" && /\/404\/$/.test(to)) continue;
    if (/^(data|mailto|javascript|blob):/.test(to) || said.has(to)) continue;
    said.add(to);
    count += 1;
    let url;
    try {
      url = new URL(to, ORIGIN + addressOf(file));
    } catch {
      problems.push(`${file}: "${to}" is no address`);
      continue;
    }
    if (ours(url)) {
      if (url.pathname.startsWith(`${BASE}api/`)) continue;
      const { error } = follow(url);
      if (error) problems.push(`${file}: "${to}": ${error}`);
    } else if (url.origin === ORIGIN) problems.push(`${file}: "${to}" leaves ${BASE}`);
    else {
      outside.add(url.href);
      if (url.protocol !== "https:") problems.push(`${file}: "${to}" is not https`);
    }
  }
}

for (const [old, expected] of Object.entries(OLD_ADDRESSES)) {
  const { file, error } = follow(new URL(BASE + old, ORIGIN));
  const wanted = fileOf(BASE + expected);
  if (error) problems.push(`old address ${old}: ${error}`);
  else if (file !== wanted) problems.push(`old address ${old} leads to ${file}, not to ${expected || "the home page"}`);
}

// What volee writes on a person's machine, and what the repository says of itself.
const written = new Map();
const look = (path, name) => {
  if (statSync(path).isDirectory()) {
    for (const one of readdirSync(path)) if (!/^(target|node_modules)$/.test(one)) look(join(path, one), `${name}/${one}`);
  } else if (/\.(rs|lua|md|toml|json|yml|snap|sh)$/.test(path)) {
    for (const [address] of readFileSync(path, "utf8").matchAll(/https:\/\/volee-org\.github\.io\/volee[^\s"'`)>\\]*/g)) {
      written.set(address.replace(/[.,:;]+$/, ""), name);
    }
  }
};
look(join(source, "crates"), "crates");
for (const name of ["README.md", "SECURITY.md", "CONTRIBUTING.md", "RELEASING.md", "Cargo.toml", ".github"]) {
  if (existsSync(join(repository, name))) look(join(repository, name), name);
}
for (const [address, name] of written) {
  const url = new URL(address);
  if (url.pathname.startsWith(`${BASE}api`)) continue;
  const { error } = follow(url);
  if (error) problems.push(`${name} writes ${address}: ${error}`);
}

report("links", problems,
  `${count} links in ${pages.size} pages, ${Object.keys(OLD_ADDRESSES).length} old addresses, ${written.size} written by volee, ${outside.size} to other sites (not opened)`);
