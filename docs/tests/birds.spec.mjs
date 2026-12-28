// The birds, state by state (site/birds.mjs): one card for each, what needs the reader seen without its
// color, one button that stops every bird, and nothing asked for before the reader comes.
import AxeBuilder from "@axe-core/playwright";

import { expect, isPhone, sideways, test } from "./site.mjs";

const PAGES = { en: "guides/birds/", fr: "fr/guides/birds/" };
const gallery = (page) => page.locator(".birds-gallery");
const button = (page) => gallery(page).locator(".birds-bar button");
const moving = (page) => page.evaluate(() => [...document.querySelectorAll(".bird-film")].filter((one) => getComputedStyle(one).animationPlayState === "running").length);
const isFrames = (request) => /-frames\.webp$/.test(new URL(request.url()).pathname);

/** Until the pictures of the birds are taken, the cards are there without them. */
const drawn = async (page) => (await page.locator(".bird-card .bird[data-frames]").count()) > 0;

for (const [lang, path] of Object.entries(PAGES)) {
  test(`one card for each state, those that need the reader first: ${lang}`, async ({ page }, testInfo) => {
    await page.goto(path);
    const cards = page.locator(".bird-card");
    const need = await cards.evaluateAll((all) => all.map((one) => one.classList.contains("needs")));
    expect(need.length).toBeGreaterThan(5);
    expect(need, "waiting, blocked and to read come first").toEqual(need.map((_, at) => at < 3));
    for (const card of await cards.all()) {
      await expect(card.locator("h3")).toHaveCount(1);
      await expect(card.locator("li")).toHaveCount(4);
    }
    // Larger, and its last line in a band of its own: no color is needed to see it.
    const { needs, other } = await page.evaluate(() => {
      const of = (name) => { const card = document.querySelector(name), last = card.querySelector("li:last-child"); return { width: card.offsetWidth, size: parseFloat(getComputedStyle(last).fontSize), weight: Number(getComputedStyle(last).fontWeight) }; };
      return { needs: of(".bird-card.needs"), other: of(".bird-card:not(.needs)") };
    });
    if (!isPhone(testInfo)) expect(needs.width).toBeGreaterThan(other.width * 1.5);
    expect(needs.size).toBeGreaterThan(other.size);
    expect(needs.weight).toBeGreaterThan(other.weight);
    expect(await sideways(page)).toEqual([]);
  });
}

test("the birds move when they come, and one button stops them all", async ({ page }) => {
  const asked = [];
  page.on("request", (request) => { if (isFrames(request)) asked.push(request.url()); });
  await page.route(`**/volee/${PAGES.en}`, async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, body: (await response.text()).replace('<div class="birds-gallery">', (found) => `<div style="height:200vh"></div>${found}`) });
  });
  await page.goto(PAGES.en, { waitUntil: "networkidle" });
  test.skip(!(await drawn(page)), "the birds have no picture yet");
  expect(asked, "nothing before the reader comes").toEqual([]);
  await gallery(page).evaluate((one) => one.scrollIntoView({ block: "start", behavior: "instant" }));
  await expect.poll(() => moving(page)).toBeGreaterThan(0);
  await expect(button(page)).toHaveAccessibleName("Pause the birds");
  await button(page).focus();
  await page.keyboard.press("Enter");
  await expect.poll(() => moving(page)).toBe(0);
  await expect(button(page)).toHaveAccessibleName("Play the movement of the birds");
  // Those further down stay still too.
  await page.locator(".bird-card").last().evaluate((one) => one.scrollIntoView({ block: "center", behavior: "instant" }));
  await page.waitForTimeout(300);
  expect(await moving(page)).toBe(0);
  await expect(button(page), "the button follows the reader").toBeInViewport();
  await button(page).click();
  await expect.poll(() => moving(page)).toBeGreaterThan(0);
});

test("with less movement, no bird moves until the reader asks", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto(PAGES.fr);
  test.skip(!(await drawn(page)), "the birds have no picture yet");
  await gallery(page).evaluate((one) => one.scrollIntoView({ block: "start", behavior: "instant" }));
  await page.waitForTimeout(300);
  expect(await moving(page)).toBe(0);
  await button(page).click();
  await expect.poll(() => moving(page)).toBeGreaterThan(0);
});

for (const colorScheme of ["light", "dark"]) {
  test(`the cards are accessible: ${colorScheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme });
    await page.goto(PAGES.en);
    const { violations } = await new AxeBuilder({ page }).include(".birds-gallery").analyze();
    expect(violations.map(({ id, nodes }) => `${id}: ${nodes[0].html}`)).toEqual([]);
  });
}
