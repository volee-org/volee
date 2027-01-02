// What every test shares: the pages of the built site, and a page that is
// watched. An error in the console, a request that fails or that leaves the
// site fails the test, whatever it looks at.
import { test as base, expect } from "@playwright/test";

import { addressOf, builtPages, readPage } from "../scripts/check-site.mjs";

const read = builtPages().map(readPage).filter((page) => !page.onward && page.file !== "404.html");
const words = new Map(read.map((page) => [page.file, page.text]));

/** A page of `/fr/` that shows the English text is not a page of its own. */
const own = read.filter(({ file, text }) => {
  const english = words.get(file.replace(/^fr\//, ""));
  return !file.startsWith("fr/") || !english || !text.includes(english.slice(200, 600));
});
export const PAGES = own.map(({ file }) => addressOf(file).replace("/volee/", ""));
/** How volee is built: many pages, all drawn the same way. */
export const isDeep = (page) => /^(fr\/)?(adr|architecture)\/./.test(page);
export const isPhone = (testInfo) => testInfo.project.name.endsWith("-phone");

export const test = base.extend({
  /** The kinds of trouble a test expects, such as a page that is not there. */
  expected: [[], { option: true }],
  trouble: async ({ context, baseURL, expected }, use) => {
    const found = [];
    const { origin } = new URL(baseURL);
    const say = (what) => {
      if (!expected.some((one) => one.test(what))) found.push(what);
    };
    context.on("console", (message) => {
      if (message.type() === "error") say(`console error: ${message.text()}`);
    });
    context.on("weberror", (error) => say(`error in the page: ${error.error()?.stack || error.error()}`));
    context.on("request", (request) => {
      const url = new URL(request.url());
      if (/^(https?|wss?):$/.test(url.protocol) && url.origin !== origin) say(`asked another site: ${url.href}`);
    });
    context.on("response", (response) => {
      if (response.status() >= 400) say(`${response.status()} for ${response.url()}`);
    });
    await use(found);
    expect(found, "nothing goes wrong while the page is used").toEqual([]);
  },
  page: async ({ page, trouble }, use) => {
    void trouble;
    await use(page);
  },
});
export { expect };

/** What sticks out on the right: the page scrolls sideways because of it. */
export const sideways = (page) => page.evaluate(() => {
  const width = document.documentElement.clientWidth;
  if (document.documentElement.scrollWidth <= width + 1) return [];
  const inside = (element) => {
    for (let at = element.parentElement; at; at = at.parentElement) {
      if (/auto|scroll|hidden|clip/.test(getComputedStyle(at).overflowX) && at !== document.body) return true;
    }
    return false;
  };
  const out = [...document.body.querySelectorAll("*")]
    .filter((one) => one.getBoundingClientRect().right > width + 1 && !inside(one))
    .map((one) => `${one.tagName.toLowerCase()}.${one.getAttribute("class") ?? ""} ends at ${Math.round(one.getBoundingClientRect().right)} of ${width}`);
  return out.length > 0 ? out.slice(0, 5) : [`the page is ${document.documentElement.scrollWidth} wide for ${width}`];
});

/** Down to the bottom, so that what waits for the scroll comes. Each step waits for the browser to draw, and never
    for long: a machine too busy to draw once made this wait for ever. A scroll that was not all drawn showed less
    than a reader sees: the page is loaded again and scrolled once more, and the test fails if that one is not drawn
    either. So a test that passes has seen the whole page. */
export async function toTheBottom(page, { frame = 2000 } = {}) {
  const scroll = () => page.evaluate(async (limit) => {
    const step = Math.max(innerHeight, 320) * 0.8;
    let late = 0;
    for (let y = 0, steps = 0; y < document.documentElement.scrollHeight && steps < 500; y += step, steps += 1) {
      scrollTo({ top: y, behavior: "instant" });
      await new Promise((next) => {
        const gone = setTimeout(() => { late += 1; next(); }, limit);
        requestAnimationFrame(() => setTimeout(() => { clearTimeout(gone); next(); }, 10));
      });
    }
    return late;
  }, frame);
  const late = await scroll();
  if (late === 0) return;
  test.info().annotations.push({ type: "slow", description: `${late} steps of the scroll were not drawn in ${frame} ms: the page was loaded again` });
  await page.reload();
  const again = await scroll();
  if (again > 0) throw new Error(`the browser drew no frame: ${again} steps of the scroll waited ${frame} ms each, after ${late} the first time`);
}

/** What reads as English on this page. Words of the screen, of a command or marked as English are left out. */
export const englishOn = (page, where) => page.evaluate((root) => {
  const ENGLISH = /^(the|of|and|is|are|was|you|your|it|its|with|that|this|these|for|from|when|not|what|to|in|by|an|be|can|will|have|has|which|who|how|if|then|they|their|there|here|where|does|do)$/;
  const FRENCH = /^(le|la|les|l|de|des|du|d|un|une|et|est|sont|que|qui|qu|vous|votre|vos|dans|pour|pas|sur|avec|ce|cette|ces|il|elle|ils|en|à|au|aux|ne|n|se|s|son|sa|ses|ou|si|par|plus)$/;
  const FRAME = /^(search|copy|copied!?|copy to clipboard|next|previous|on this page|overview|skip to content|close|cancel|clear|language|select theme|back to top|terminal window|tip|warning|caution)$/i;
  const LEFT = 'code, kbd, pre, samp, em, script, style, template, svg, [lang="en"]';
  const BLOCK = "p, li, td, th, h1, h2, h3, h4, h5, h6, dt, dd, summary, figcaption, caption, button, a, label, blockquote, div, span, title";
  const SCREENS = /\b(For you|Between agents)\b/g;
  const found = [];
  const judge = (text, element) => {
    const said = text.replace(/\s+/g, " ").trim();
    const words = said.replace(SCREENS, " ").toLowerCase().replace(/[’']/g, " ").match(/\p{L}+/gu) ?? [];
    const english = words.filter((one) => ENGLISH.test(one)).length;
    const own = words.filter((one) => FRENCH.test(one)).length;
    if (FRAME.test(said) || (english >= 2 && english > own)) found.push(`${element.nodeName.toLowerCase()}: "${said.slice(0, 90)}"`);
  };
  const inEnglish = (element) => element.closest(LEFT);
  const blocks = new Map();
  for (const top of document.querySelectorAll(root)) {
    const walk = document.createTreeWalker(top, NodeFilter.SHOW_TEXT);
    while (walk.nextNode()) {
      const parent = walk.currentNode.parentElement;
      if (!walk.currentNode.data.trim() || inEnglish(parent)) continue;
      const block = parent.closest("p, li, td, th, h1, h2, h3, h4, h5, h6, dt, dd, summary, figcaption, caption") ?? parent.closest(BLOCK) ?? parent;
      blocks.set(block, `${blocks.get(block) ?? ""} ${walk.currentNode.data}`);
    }
    for (const one of top.querySelectorAll("[aria-label], [title], [alt], [placeholder]")) {
      if (inEnglish(one)) continue;
      for (const name of ["aria-label", "title", "alt", "placeholder"]) if (one.getAttribute(name)) judge(one.getAttribute(name), one);
    }
  }
  for (const [block, text] of blocks) judge(text, block);
  judge(document.title.split("|")[0], document.documentElement);
  return [...new Set(found)];
}, where);
