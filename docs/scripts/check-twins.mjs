// Every page a user of volee reads is in English and in French. The two are
// twins: the same titles, the same code, the same links, the same pictures. And
// when the English page changes, somebody reads the French one again.
//
//   node scripts/check-twins.mjs                      checks them all
//   node scripts/check-twins.mjs --read guides/roles  says that the French page was
//                                                     read again, beside the English one

import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { dirname, join, relative, resolve } from "node:path";
import { parseArgs } from "node:util";

import { content, docs, page, pages, report } from "./check-pages.mjs";

/** What stays in English, everywhere: how volee is built, and its older news. */
const ENGLISH_ONLY = /^project\/(contributing|roadmap)\.md$/;
/** Of the news, only the latest version is in French. */
const LATEST_ONLY = "project/whats-new.md";
const TEXTS = join(docs, "src/front/texts");
/** For each page, the English text its French twin was read beside. */
const MARKS = process.env.VOLEE_TWINS ?? fileURLToPath(new URL("check-twins.json", import.meta.url));

const { values: options, positionals: asked } = parseArgs({ options: { read: { type: "boolean" } }, allowPositionals: true });

/** The address GitHub and the site give to a title. */
function idsOf(titles) {
  const seen = new Map();
  return titles.map(({ text }) => {
    const id = text.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").toLowerCase().replace(/[^\p{L}\p{M}\p{N}\p{Pc}\- ]/gu, "").trim().replaceAll(" ", "-");
    const times = seen.get(id) ?? 0;
    seen.set(id, times + 1);
    return times === 0 ? id : `${id}-${times}`;
  });
}

/** Of the news, only what comes before the second version. */
function cut(one) {
  if (!one.name.endsWith(LATEST_ONLY)) return one;
  const end = one.titles.filter(({ level }) => level === 2)[1]?.at ?? Infinity;
  const before = (list) => list.filter(({ at }) => at < end);
  return { ...one, titles: before(one.titles), blocks: before(one.blocks), prose: before(one.prose), lines: one.lines.slice(0, end - 1) };
}

const inFolder = (name) => (/^home\.(en|fr)\.md$/.test(name) ? join(TEXTS, name) : join(content, name));
const read = (name) => cut(page(inFolder(name), name));
/** Without its comments, but the places of the pictures, and however its lines are folded. */
const textOf = (one) => one.lines.join("\n").replace(/<!--(?!\s*PICTURE)[^]*?-->/g, "").replace(/\s+/g, " ").trim();
const markOf = (text) => createHash("sha256").update(text).digest("hex").slice(0, 12);

/** What the lines of a page hold, each with the number of the title it is under. */
function gather(one, find) {
  const under = (at) => one.titles.filter((title) => title.at <= at).length;
  const text = one.prose.map((line) => line.text).join("\n");
  const lineOf = (index) => one.prose[text.slice(0, index).split("\n").length - 1].at;
  return [...text.matchAll(find)].map((found) => ({ found, at: lineOf(found.index), under: under(lineOf(found.index)), after: text.slice(found.index + found[0].length) }));
}

const known = new Map();
const titlesOf = (name) => {
  if (!known.has(name)) known.set(name, existsSync(inFolder(name)) ? page(inFolder(name), name).titles : null);
  return known.get(name);
};

/** Where a link leads, whatever its language: the page, and the number of the title. */
function targetOf(href, from) {
  if (/^[a-z][a-z\d+.-]*:/i.test(href)) return { place: href, english: false };
  const [path, anchor] = href.split("#");
  let name = from;
  if (path && /^home\./.test(from)) name = everyName.find((one) => !one.startsWith("fr/") && one.endsWith(`/${path.split("/").pop()}`)) ?? path;
  else if (path) name = relative(content, resolve(dirname(join(content, from)), decodeURIComponent(path)));
  const french = from.startsWith("fr/") || from === "home.fr.md";
  const plain = name.replace(/^fr\//, "");
  const place = /^home\./.test(plain) ? "home" : plain;
  const twin = french && existsSync(inFolder(`fr/${plain}`)) ? `fr/${plain}` : /^home\./.test(plain) ? from : plain;
  const only = { english: !hasTwin(plain) && place !== "home", french: twin.startsWith("fr/") };
  if (!anchor) return { place, ...only };
  const titles = titlesOf(twin);
  const index = titles ? idsOf(titles).indexOf(decodeURIComponent(anchor)) : -1;
  return { place: `${place}#${index < 0 ? anchor : `title ${index + 1}`}`, ...only };
}
const hasTwin = (name) => /^(start|guides|reference|project)\//.test(name) && !ENGLISH_ONLY.test(name);

/** A command is the same in both; a comment, and what one says to an agent, are words. */
const codeOf = ({ language, lines }) => {
  if (language === "text" || language === "") return "";
  const comment = language === "lua" ? /(^|\s)--.*$/ : /(^|\s)#\s.*$/;
  return lines.map(({ text }) => text.replace(comment, "").replace(/"[^"{}\/=*$~]*\s[^"{}\/=*$~]*\s[^"{}\/=*$~]*"/g, '"…"').trimEnd())
    .filter(Boolean).join("\n");
};

const count = (list) => list.reduce((all, one) => all.set(one, (all.get(one) ?? 0) + 1), new Map());
/** What one list has more often than the other. */
const more = (list, other) => {
  const left = count(other);
  return list.filter((one) => {
    const times = left.get(one.key ?? one) ?? 0;
    left.set(one.key ?? one, times - 1);
    return times <= 0;
  });
};

function compare(english, french, say) {
  const [en, fr] = [english, french].map(({ titles }) => titles);
  for (let at = 0; at < Math.max(en.length, fr.length); at++) {
    if (en[at]?.level === fr[at]?.level) continue;
    const said = (one, title) => (title ? `"${"#".repeat(title.level)} ${title.text}" (line ${title.at})` : `no title (${one} ends)`);
    say(`title ${at + 1} is ${said("it", fr[at])}; in English, ${said("it", en[at])}`);
    return; // what follows is under other titles
  }

  const [enCode, frCode] = [english, french].map(({ blocks }) => blocks);
  for (let at = 0; at < Math.max(enCode.length, frCode.length); at++) {
    const [one, other] = [enCode[at], frCode[at]];
    if (!one) say(`line ${other.at}: a block of code that the English page does not have`);
    else if (!other) say(`the block of code of line ${one.at} in English is missing`);
    else if (one.language !== other.language || codeOf(one) !== codeOf(other)) say(`line ${other.at}: this block of code is not the one of line ${one.at} in English`);
    else continue;
    break;
  }

  const links = (one) => gather(one, /(?<!!)\[(?:[^\[\]]|\[[^\]]*\])*\]\(\s*([^()\s]+)\s*\)/g).map(({ found, at, under, after }) => {
    const { place, english: only, french: there } = targetOf(found[1], one.name);
    return { key: `${under} ${place}`, href: found[1], at, only, there, after };
  });
  const [enLinks, frLinks] = [links(english), links(french)];
  for (const { href, at } of more(enLinks, frLinks.map(({ key }) => key))) say(`the link "${href}" of line ${at} in English is not under the same title`);
  for (const { href, at } of more(frLinks, enLinks.map(({ key }) => key))) say(`line ${at}: the link "${href}" is not under this title in English`);
  for (const { href, at, only, there, after } of frLinks) {
    const told = /^[»)*\s,.]*\(en\s+anglais\)/.test(after);
    if (only && !told) say(`line ${at}: "${href}" leads to a page in English: write "(en anglais)" after it`);
    if (there && told) say(`line ${at}: "${href}" has a page in French: take "(en anglais)" out`);
  }

  const pictures = (one) => gather(one, /<!--\s*PICTURE:?([^]*?)-->/g)
    .map(({ found, under }) => `${under} ${found[1].match(/Recorded screen: (\w+)/)?.[1] ?? "drawing"}`);
  const [enShown, frShown] = [pictures(english), pictures(french)];
  if (enShown.join() !== frShown.join()) say(`it has ${frShown.length} places for a picture, or not the same ones; the English page has ${enShown.length}`);
}

const everyName = pages().map(({ name }) => name);
const twins = everyName.filter((name) => hasTwin(name) && !ENGLISH_ONLY.test(name))
  .map((name) => ({ key: name.replace(/\.mdx?$/, ""), english: name, french: `fr/${name}` }));
twins.push({ key: "home", english: "home.en.md", french: "home.fr.md" });

const marks = existsSync(MARKS) ? JSON.parse(readFileSync(MARKS, "utf8")) : {};
const nowOf = ({ english }) => markOf(textOf(read(english)));

if (options.read) {
  for (const one of asked) {
    const key = one.replace(/^(.*\/)?fr\//, "").replace(/\.mdx?$/, "");
    const twin = twins.find((other) => other.key === key);
    if (!twin || !existsSync(inFolder(twin.french))) {
      console.error(`"${one}" has no French page. Write the address of a page, such as guides/roles.`);
      process.exitCode = 1;
      continue;
    }
    marks[key] = nowOf(twin);
    console.log(`${key}: read beside the English page of today`);
  }
  writeFileSync(MARKS, `${JSON.stringify(Object.fromEntries(Object.entries(marks).sort(([a], [b]) => (a < b ? -1 : 1))), null, 2)}\n`);
} else {
  const problems = [];
  for (const twin of twins) {
    const where = twin.key === "home" ? "src/front/texts/home.fr.md" : `src/content/docs/${twin.french}`;
    if (!existsSync(inFolder(twin.french))) {
      problems.push(`${where} is missing: translate ${twin.english}`);
      continue;
    }
    const before = problems.length;
    compare(read(twin.english), read(twin.french), (what) => problems.push(`${where}: ${what}`));
    if (marks[twin.key] !== nowOf(twin)) {
      const why = marks[twin.key] ? "the English page changed since" : "nobody said that it follows the English page";
      problems.push(`${where}: ${why}. Read the two side by side${problems.length > before ? ", mend what is above" : ""}, then run: node scripts/check-twins.mjs --read ${twin.key}`);
    }
  }
  const english = new Set(twins.map((twin) => twin.french));
  for (const name of everyName) if (name.startsWith("fr/") && !english.has(name)) problems.push(`src/content/docs/${name} has no English page`);
  for (const key of Object.keys(marks)) if (!twins.some((twin) => twin.key === key)) problems.push(`check-twins.json names ${key}, which is no page any more: take its line out`);

  // The few words around the texts of the home page: the same names in both.
  const [enWords, frWords] = ["en", "fr"].map((lang) => Object.keys(JSON.parse(readFileSync(join(TEXTS, `words.${lang}.json`), "utf8"))));
  for (const word of more(enWords, frWords)) problems.push(`src/front/texts/words.fr.json has no "${word}"`);
  for (const word of more(frWords, enWords)) problems.push(`src/front/texts/words.en.json has no "${word}"`);

  // The guide of the demo: the same missions and the same steps.
  const shape = (one) => (Array.isArray(one) ? one.map(shape) : one && typeof one === "object" ? Object.fromEntries(Object.keys(one).sort().map((key) => [key, shape(one[key])])) : "");
  const demo = (name) => import(pathToFileURL(join(docs, "src/front/demo", name)));
  const { GUIDE } = await demo("words.js");
  await demo("guide.fr.js");
  // The French names of the keys: in English they are written as they are.
  const { keys: _, ...french } = GUIDE.fr;
  if (JSON.stringify(shape(GUIDE.en)) !== JSON.stringify(shape(french))) problems.push("src/front/demo/guide.fr.js does not have the missions, the steps or the words of the English guide, in words.js");

  report("twins", problems, `${twins.length} pages in English and in French`);
}
