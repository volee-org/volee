// The two languages of the built site: each page says which one it is in, and
// where the same page is in the other; a search finds pages of its language only.

import { BASE, ORIGIN, addressOf, builtPages, readPage } from "./check-site.mjs";
import { report } from "./check-pages.mjs";

const problems = [];
const pages = new Map(builtPages().map((file) => [file, readPage(file)]));
const attribute = (tag, name) => tag.match(new RegExp(`\\s${name}=(?:"([^"]*)"|'([^']*)'|([^\\s>]+))`, "i"))?.slice(1).find((one) => one !== undefined) ?? null;
const first = (html, tag) => html.match(new RegExp(`<${tag}\\b[^>]*>`, "i"))?.[0] ?? "";

let count = 0;
let left = 0;
for (const [file, { html, onward, text }] of pages) {
  if (onward || file === "404.html") continue;
  count += 1;
  const say = (what) => problems.push(`${file}: ${what}`);
  const plain = file.replace(/^fr\//, "");
  const lang = file.startsWith("fr/") ? "fr" : "en";
  const other = lang === "fr" ? plain : `fr/${plain}`;
  const twin = pages.get(other);
  if (!twin) {
    say(`has no page in ${lang === "fr" ? "English" : "French"}: ${other}`);
    continue;
  }
  if (attribute(first(html, "html"), "lang") !== lang) say(`<html lang> is not "${lang}"`);

  // A page kept in English is shown under /fr/ too, with a French frame.
  const kept = lang === "fr" && twin.text.length > 600 && text.includes(twin.text.slice(200, 600));
  const main = first(html, "main");
  if (kept) {
    left += 1;
    if (attribute(main, "lang") !== "en") say('shows the English text, and its <main> does not say lang="en"');
    const searched = /\sdata-pagefind-body\b/.test(html) && !/<main\b[^>]*\sdata-pagefind-ignore\b/.test(html);
    if (searched) say("shows the English text, and a French search finds it");
  } else if ((attribute(main, "lang") ?? lang) !== lang) say(`its <main> does not say lang="${lang}"`);

  const links = new Map();
  for (const [tag] of html.matchAll(/<link\b[^>]*>/gi)) {
    if (attribute(tag, "rel") === "canonical") links.set("canonical", attribute(tag, "href"));
    if (attribute(tag, "rel") === "alternate" && attribute(tag, "hreflang")) links.set(attribute(tag, "hreflang"), attribute(tag, "href"));
  }
  const wanted = { canonical: file, en: plain, fr: `fr/${plain}`, "x-default": plain };
  for (const [name, to] of Object.entries(wanted)) {
    const address = ORIGIN + addressOf(to);
    // The English text under /fr/ may name the English page as the one that counts.
    if (name === "canonical" && kept && links.get(name) === ORIGIN + addressOf(plain)) continue;
    if (links.get(name) !== address) say(`its ${name === "canonical" ? "canonical address" : `hreflang "${name}"`} is ${links.get(name) ?? "missing"}, not ${address}`);
  }

  // The button of the language: always the same page.
  const button = html.match(/<div\b[^>]*data-testid="?language\b[^]*?<\/div>/i)?.[0];
  if (!button) say("has no button for the language");
  for (const [tag] of (button ?? "").matchAll(/<a\b[^>]*>/gi)) {
    const to = attribute(tag, "hreflang");
    const address = addressOf(to === "fr" ? `fr/${plain}` : plain);
    if (attribute(tag, "href") !== address) say(`its button "${to}" leads to ${attribute(tag, "href")}, not to ${address}`);
    if ((attribute(tag, "aria-current") !== null) !== (to === lang)) say(`its button does not say that the page is in "${lang}"`);
  }
}
report("languages", problems, `${count} pages under ${BASE}, ${left} of them kept in English under fr/`);
