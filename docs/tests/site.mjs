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
      if (["error", "warning"].includes(message.type())) say(`console ${message.type()}: ${message.text()}`);
    });
    context.on("weberror", (error) => say(`error in the page: ${error.error()?.stack ?? error.error()}`));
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

/** Down to the bottom, so that what waits for the scroll comes. */
export async function toTheBottom(page) {
  await page.evaluate(async () => {
    const step = innerHeight * 0.8;
    for (let y = 0; y < document.documentElement.scrollHeight; y += step) {
      scrollTo({ top: y, behavior: "instant" });
      await new Promise((next) => requestAnimationFrame(() => setTimeout(next, 10)));
    }
  });
}
