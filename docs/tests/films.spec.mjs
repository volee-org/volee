// The films of the pages (site/films.mjs): what is asked for and when, what plays, and what the
// reader can stop. Tried on a real page that has one, with that film put at three places of it.
import AxeBuilder from "@axe-core/playwright";

import { addressOf, builtPages, readPage } from "../scripts/check-site.mjs";
import { expect, sideways, test } from "./site.mjs";

const FIGURE = /<figure class="film"[^>]*>[^]*?<\/figure>/;
const withFilms = builtPages().map(readPage).filter(({ html }) => FIGURE.test(html));
const pathOf = ({ file }) => addressOf(file).replace("/volee/", "");
const isFilm = (request) => /\/films\/[^/]+\.(webm|mp4)$/.test(new URL(request.url()).pathname);

test.skip(withFilms.length === 0, "no page has a film yet");

/** Far down the page: two films one under the other, then a third one, further. */
async function open(page, { html, file } = withFilms[0]) {
  const [film] = html.match(FIGURE), far = '<div style="height:200vh"></div>';
  const asked = [];
  page.on("request", (request) => { if (isFilm(request)) asked.push(request.url()); });
  await page.route(`**/volee/${pathOf({ file })}`, (route) => route.fulfill({ contentType: "text/html; charset=utf-8", body: html.replace(FIGURE, () => far + film + film + far + film + far) }));
  await page.goto(pathOf({ file }), { waitUntil: "networkidle" });
  return asked;
}
const film = (page, at) => page.locator(".film").nth(at);
const button = (page, at) => film(page, at).locator(".film-button");
const show = (page, at) => film(page, at).evaluate((one) => one.scrollIntoView({ block: "start", behavior: "instant" }));
const playing = (page) => page.evaluate(() => [...document.querySelectorAll(".film")].flatMap((one, at) => {
  const video = one.querySelector(":scope .film-frame > video");
  return video && !video.paused ? [at] : [];
}));
const time = (page, at) => film(page, at).locator(".film-frame > video").evaluate((video) => video.currentTime);
/** It truly moves: a browser that cannot read the file would stay at 0. */
const moves = async (page, at) => {
  await expect.poll(() => playing(page)).toEqual([at]);
  await expect.poll(() => time(page, at)).toBeGreaterThan(0.1);
};

test("a film is asked for when it comes, plays without sound and stops when it leaves", async ({ page }) => {
  const asked = await open(page);
  expect(asked, "nothing before the reader comes").toEqual([]);
  await expect(page.locator(".film-frame > video")).toHaveCount(0);
  await show(page, 0);
  await moves(page, 0);
  expect(await film(page, 0).locator(".film-frame > video").evaluate(({ muted, loop, playsInline }) => ({ muted, loop, playsInline }))).toEqual({ muted: true, loop: true, playsInline: true });
  await show(page, 2);
  await moves(page, 2);
  await page.evaluate(() => scrollTo({ top: 0, behavior: "instant" }));
  await expect.poll(() => playing(page)).toEqual([]);
});

test("one film plays at a time, and playing one stops the other", async ({ page }) => {
  await page.setViewportSize({ width: 700, height: 1400 });
  await open(page);
  await show(page, 0);
  await moves(page, 0);
  await button(page, 1).click();
  await moves(page, 1);
});

test("the button stops the film and plays it again, with the keyboard alone", async ({ page }) => {
  await open(page);
  await show(page, 0);
  await moves(page, 0);
  const french = withFilms[0].file.startsWith("fr/");
  const [play, pause] = french ? ["Lire le film", "Mettre le film en pause"] : ["Play the film", "Pause the film"];
  await expect(button(page, 0)).toHaveAccessibleName(pause);
  expect(await button(page, 0).evaluate((one) => one.tabIndex)).toBe(0);
  await button(page, 0).focus();
  await page.keyboard.press("Space");
  await expect.poll(() => playing(page)).toEqual([]);
  await expect(button(page, 0)).toHaveAccessibleName(play);
  // A pause holds for the page: another film does not start by itself.
  await show(page, 2);
  await page.waitForTimeout(400);
  expect(await playing(page)).toEqual([]);
  await show(page, 0);
  await button(page, 0).focus();
  await page.keyboard.press("Enter");
  await moves(page, 0);
});

test("with less movement, nothing starts by itself and the button plays", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  const asked = await open(page);
  await show(page, 0);
  await page.waitForTimeout(400);
  expect(asked, "nothing is asked for").toEqual([]);
  await expect(film(page, 0).locator("img")).toBeVisible();
  await button(page, 0).click();
  await moves(page, 0);
  await show(page, 2);
  await expect.poll(() => playing(page)).toEqual([]);
});

test("the place of a film is kept: nothing moves when it comes", async ({ page }) => {
  await open(page);
  const box = () => film(page, 0).evaluate((one) => { const { height, width } = one.getBoundingClientRect(); return [Math.round(width), Math.round(height)]; });
  const before = await box();
  await show(page, 0);
  await moves(page, 0);
  expect(await box()).toEqual(before);
  expect(await sideways(page)).toEqual([]);
});

test.describe("without JavaScript", () => {
  test.use({ javaScriptEnabled: false });
  test("the picture is there, with the commands of the browser", async ({ page }) => {
    await page.goto(pathOf(withFilms[0]));
    const video = page.locator(".film video").first();
    await expect(video).toHaveAttribute("controls", "");
    await expect(video).toHaveAttribute("poster", /\.webp$/);
    await expect(video).toHaveAttribute("preload", "none");
    await expect(video).toBeVisible();
    await expect(page.locator(".film-button").first()).toBeHidden();
  });
});

for (const colorScheme of ["light", "dark"]) {
  test(`a film that plays is accessible: ${colorScheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme });
    await open(page);
    await show(page, 0);
    await moves(page, 0);
    const { violations } = await new AxeBuilder({ page }).include(".film").analyze();
    expect(violations.map(({ id, nodes }) => `${id}: ${nodes[0].html}`)).toEqual([]);
  });
}

test("every page that has a film has its three files, its text and its caption", async ({ page, request }) => {
  void page;
  for (const { file, html } of withFilms) {
    for (const [one] of html.matchAll(new RegExp(FIGURE, "g"))) {
      expect(one, file).toMatch(/ alt="[^"]{10,}"/);
      expect(one, file).toMatch(/<figcaption><span>.*\S.*<\/span>/);
      for (const url of new Set([...one.matchAll(/(?:src|poster)="([^"]+)"/g)].map((found) => found[1]))) expect((await request.head(url)).status(), url).toBe(200);
    }
  }
});
