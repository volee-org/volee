// The two languages of the built site: each page says which one it is in, and
// where the same page is in the other; a search finds pages of its language only.

import { BASE, ORIGIN, addressOf, builtPages, readPage } from "./check-site.mjs";
import { report } from "./check-pages.mjs";

/** How volee is built: only in English, with no copy under `/fr/`. */
const ENGLISH_ONLY = /^(adr|architecture)\/|^project\/(contributing|roadmap)\//;

const problems = [];
const pages = new Map(builtPages().map((file) => [file, readPage(file)]));
const attribute = (tag, name) => tag.match(new RegExp(`\\s${name}=(?:"([^"]*)"|'([^']*)'|([^\\s>]+))`, "i"))?.slice(1).find((one) => one !== undefined) ?? null;
const first = (html, tag) => html.match(new RegExp(`<${tag}\\b[^>]*>`, "i"))?.[0] ?? "";

let count = 0;
let alone = 0;
let waiting = 0;
for (const [file, { html, onward, text }] of pages) {
  if (onward || file === "404.html") continue;
  count += 1;
  const say = (what) => problems.push(`${file}: ${what}`);
  const plain = file.replace(/^fr\//, "");
  const lang = file.startsWith("fr/") ? "fr" : "en";
  const only = ENGLISH_ONLY.test(plain);
  if (only && lang === "fr") {
    say("is a copy of a page that is only in English");
    continue;
  }
  const twin = pages.get(lang === "fr" ? plain : `fr/${plain}`);
  if (!only && !twin) {
    say(`has no page in ${lang === "fr" ? "English" : "French"}`);
    continue;
  }
  if (attribute(first(html, "html"), "lang") !== lang) say(`<html lang> is not "${lang}"`);

  // Until it is translated, a page shows its English text in a French frame.
  const waits = lang === "fr" && twin.text.length > 600 && text.includes(twin.text.slice(200, 600));
  const main = first(html, "main");
  if (waits) waiting += 1;
  if ((attribute(main, "lang") ?? lang) !== (waits ? "en" : lang)) say(`its <main> does not say lang="${waits ? "en" : lang}"`);
  const searched = /\sdata-pagefind-body\b/.test(html) && attribute(main, "data-pagefind-ignore") === null;
  if (waits && searched) say("shows the English text, and a French search finds it");
  // The home page and each decision are left out of the search on purpose.
  if (!waits && !searched && !/^(fr\/)?index\.html$|^adr\/\d/.test(file)) say("no search finds it");

  const links = new Map();
  for (const [tag] of html.matchAll(/<link\b[^>]*>/gi)) {
    if (attribute(tag, "rel") === "canonical") links.set("canonical", attribute(tag, "href"));
    if (attribute(tag, "rel") === "alternate" && attribute(tag, "hreflang")) links.set(attribute(tag, "hreflang"), attribute(tag, "href"));
  }
  const address = (to) => ORIGIN + addressOf(to);
  const wanted = new Map([["canonical", address(file)]]);
  if (only) alone += 1;
  else wanted.set("en", address(plain)).set("fr", address(`fr/${plain}`)).set("x-default", address(plain));
  for (const name of new Set([...wanted.keys(), ...links.keys()])) {
    if (links.get(name) !== wanted.get(name)) say(`its ${name === "canonical" ? "canonical address" : `hreflang "${name}"`} is ${links.get(name) ?? "missing"}; it should be ${wanted.get(name) ?? "left out"}`);
  }

  // The button of the language: always the same page.
  const button = html.match(/<div\b[^>]*data-testid="?language\b[^]*?<\/div>/i)?.[0];
  if (!button) say("has no button for the language");
  if (button && only !== /class="?none\b/.test(button)) say(only ? "its button does not say that the page is only in English" : "its button says that the page is only in English");
  for (const [tag] of (button ?? "").matchAll(/<a\b[^>]*>/gi)) {
    const to = attribute(tag, "hreflang");
    const there = addressOf(to === "fr" ? `fr/${plain}` : plain);
    if (attribute(tag, "href") !== there) say(`its button "${to}" leads to ${attribute(tag, "href")}, not to ${there}`);
    if ((attribute(tag, "aria-current") !== null) !== (to === lang)) say(`its button does not say that the page is in "${lang}"`);
  }
}
report("languages", problems, `${count} pages under ${BASE}, ${alone} only in English, ${waiting} not translated yet`);
