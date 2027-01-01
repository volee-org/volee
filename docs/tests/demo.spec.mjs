// The demo of the home page: the scroll plays it, then the person takes the
// keyboard, or a finger. `voleeDemo` is what the page leaves for these tests.
import AxeBuilder from "@axe-core/playwright";

import { GUIDE } from "../src/front/demo/words.js";
import "../src/front/demo/guide.fr.js";
import { englishOn, expect, isPhone, sideways, test } from "./site.mjs";

const settled = (page) =>
  expect.poll(() => page.evaluate(() => voleeDemo.Play.settled), { timeout: 20_000 }).toBe(true);
const beat = (page) => page.evaluate(() => voleeDemo.Play.beat);
const screen = (page) => page.locator("#screen .rows").innerText();
const selected = (page) => page.evaluate(() => voleeDemo.Demo.E.me.id);
const done = (page) => page.locator("#guide .missions > li.is-done");
/** To a place of the tour, from 0, its start, to 1, its end. The page notes it a frame later. */
const goTo = (page, at) => page.evaluate(async (to) => {
  await document.fonts.ready;
  const show = document.querySelector("#demo").getBoundingClientRect();
  scrollTo({ top: scrollY + show.top + (show.height - innerHeight) * to, behavior: "instant" });
  for (let frame = 0; frame < 3; frame++) await new Promise(requestAnimationFrame);
}, at);
/** Where the screen of the demo is in the window: what somebody sees move. */
const place = (page) => page.locator("#screen").evaluate((one) => one.getBoundingClientRect().top);

/** Selects an agent with the keys: the list, its top, then down. */
async function select(page, press, id) {
  if ((await page.evaluate(() => voleeDemo.Demo.E.shape)) === "tree") await press("v");
  await press("g");
  for (let times = 0; times < 15 && (await selected(page)) !== id; times++) await press("ArrowDown");
  expect(await selected(page)).toBe(id);
}

/** Goes from request to request until this one, then leaves the time to read it. */
async function turnTo(page, press, line) {
  const here = () => page.evaluate(() => voleeDemo.Demo.E.item?.line);
  for (let times = 0; times < 12 && (await here()) !== line; times++) await press("n");
  expect(await here()).toBe(line);
  await page.waitForTimeout(900);
}

/** Goes down To review until this work is under the cursor. */
async function reviewOf(page, press, id) {
  const here = () => page.evaluate(() => voleeDemo.Demo.E.reviewed?.id);
  for (let times = 0; times < 6 && (await here()) !== id; times++) await press("ArrowDown");
  expect(await here()).toBe(id);
}

/** The four things the guide asks for, one after the other, as it says them. */
async function followTheGuide(page, press, next) {
  const french = page.url().includes("/fr/");
  const speaks = async () => { if (french) expect(await englishOn(page, "#guide")).toEqual([]); };
  await test.step("answer a question", async () => {
    await speaks();
    await press("M");
    await turnTo(page, press, "search-spike:question");
    await press("1");
    await press("Enter");
    await expect(done(page)).toHaveCount(1);
    await speaks();
  });
  await test.step("refuse a risky command", async () => {
    await next();
    await press("M");
    await turnTo(page, press, "search-spike:permission");
    await press("2");
    await press("Enter");
    await expect(done(page)).toHaveCount(2, { timeout: 10_000 });
    await speaks();
  });
  await test.step("read, then merge", async () => {
    await next();
    // R, then the review window, ended where it is read: the keys of volee 0.34.0.
    await press("R");
    await reviewOf(page, press, "docs-fix");
    await press("Enter");
    expect(await page.evaluate(() => voleeDemo.Demo.E.win)).toBe("window");
    for (const key of ["]", " ", "d", "2", "Enter"]) await press(key);
    await page.waitForTimeout(700);
    await press("y");
    await expect(done(page)).toHaveCount(3);
    await speaks();
  });
  await test.step("ask for an explanation", async () => {
    await next();
    await press("R");
    await reviewOf(page, press, "web-1.4.1");
    for (const key of ["Enter", "a", "2", "Enter"]) await press(key);
    await expect.poll(() => page.evaluate(() => voleeDemo.Demo.E.ex?.state), { timeout: 10_000 }).toBe("there");
    await expect(page.locator("#screen .rows")).toContainText("WHAT CHANGES");
    await press("l");
    await expect(page.locator("#screen .rows")).toContainText("THE PARTS TOUCHED");
    await press("Escape");
    await expect(done(page)).toHaveCount(4);
    await expect(page.locator("#guide")).toContainText(GUIDE[french ? "fr" : "en"].all);
    await speaks();
  });
}

for (const home of ["", "fr/"]) {
  test(`the scroll plays the demo, both ways: ${home || "in English"}`, async ({ page }, testInfo) => {
    test.skip(isPhone(testInfo), "a phone shows pictures");
    await page.goto(home);
    await goTo(page, 0);
    await settled(page);
    const first = await screen(page);
    const seen = [await beat(page)];
    expect(first).toContain("search-spike");
    for (const at of [0.2, 0.4, 0.55, 0.7, 0.85, 1]) {
      await goTo(page, at);
      await settled(page);
      seen.push(await beat(page));
      await expect(page.locator("#screen")).toBeInViewport();
      await expect(page.locator(".score > li.is-on")).toHaveCount(1);
    }
    expect(seen, "each place is further in the demo").toEqual([...new Set(seen)].sort((a, b) => a - b));
    expect(await screen(page)).not.toBe(first);
    await goTo(page, 0);
    await settled(page);
    expect(await beat(page), "back up is back in time").toBe(seen[0]);
    expect(await page.evaluate(() => voleeDemo.Demo.hand), "the scroll takes no keyboard").toBe(false);
  });
}

test("a wheel goes through the whole demo and out of it", async ({ page }, testInfo) => {
  test.skip(isPhone(testInfo), "a phone has no wheel");
  await page.goto("");
  await page.mouse.move(640, 400);
  const out = () => page.locator("#problem").evaluate((one) => one.getBoundingClientRect().top < innerHeight / 2);
  for (let times = 0; times < 200 && !(await out()); times++) {
    await page.mouse.wheel(0, 240);
    await page.waitForTimeout(30);
  }
  expect(await out()).toBe(true);
});

for (const home of ["", "fr/"]) {
  test(`the keyboard alone does all the guide asks: ${home || "in English"}`, async ({ page, browserName }, testInfo) => {
    test.skip(isPhone(testInfo), "a phone uses the buttons");
    await page.goto(home);
    // Safari leaves the links out of `tab`, unless one asks.
    const alt = browserName === "webkit" ? "Alt+" : "";
    const tabTo = async (what, key) => {
      for (let times = 0; times < 40; times++) {
        if (await page.evaluate((one) => document.activeElement?.matches(one), what)) return;
        await page.keyboard.press(key);
      }
      throw new Error(`the keyboard does not reach ${what}`);
    };
    await tabTo("#play", `${alt}Tab`);
    await page.keyboard.press("Enter");
    await expect(page.locator("#screen")).toBeFocused();
    await expect(page.locator("#back")).toBeVisible();
    await expect(page.locator("#try")).toBeHidden();
    await expect(page.locator("#guide")).toBeVisible();
    await followTheGuide(page, (key) => page.keyboard.press(key), async () => {
      // In Messages tab changes part, as in volee: esc first, as the guide says.
      if (await page.evaluate(() => voleeDemo.Demo.E.win === "messages")) await page.keyboard.press("Escape");
      await tabTo("#guide .go", `${alt}Tab`);
      await page.keyboard.press("Enter");
      await expect(page.locator("#screen"), "the next task gives the keyboard to the screen").toBeFocused();
    });
    await page.keyboard.press(`${alt}Tab`);
    await expect(page.locator("#screen"), "tab leaves the screen").not.toBeFocused();
    await tabTo("#back", `${alt}Shift+Tab`);
    await page.keyboard.press("Enter");
    await expect(page.locator("#try")).toBeFocused();
    expect(await page.evaluate(() => voleeDemo.Demo.hand)).toBe(false);
  });
}

test("in Messages tab goes to the other part, as in volee, and shift+tab still leaves", async ({ page }, testInfo) => {
  test.skip(isPhone(testInfo), "a phone uses the buttons");
  await page.goto("");
  await page.locator("#play").click();
  await page.locator("#screen").focus();
  await page.keyboard.press("M");
  await expect(page.locator("#screen .rows")).toContainText("tab the other part");
  const between = () => page.evaluate(() => voleeDemo.Demo.E.between);
  await page.keyboard.press("ArrowRight");
  expect(await between(), "an arrow is not a key of Messages").toBeFalsy();
  await page.keyboard.press("Tab");
  expect(await between()).toBe(true);
  await expect(page.locator("#screen")).toBeFocused();
  await page.keyboard.press("Tab");
  expect(await between()).toBeFalsy();
  await page.keyboard.press("Shift+Tab");
  await expect(page.locator("#screen")).not.toBeFocused();
});

test("the demo is taken in the middle of the tour, and given back", async ({ page }, testInfo) => {
  test.skip(isPhone(testInfo), "a phone has no tour");
  await page.goto("");
  await goTo(page, 0.5);
  await settled(page);
  const before = await place(page);
  await page.locator("#try").click();
  await expect(page.locator("#screen")).toBeFocused();
  expect(Math.abs((await place(page)) - before), "the screen does not jump").toBeLessThan(3);
  await page.locator("#back").click();
  await settled(page);
  await expect(page.locator("#try")).toBeVisible();
  await expect(page.locator("#back")).toBeHidden();
});

test("the demo can be skipped", async ({ page }) => {
  await page.goto("");
  await page.locator("#skip-demo").focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("#problem")).toBeInViewport();
});

for (const home of ["", "fr/"]) {
  test(`a phone shows six pictures, and its buttons play: ${home || "in English"}`, async ({ page }, testInfo) => {
    test.skip(!isPhone(testInfo), "a computer has the keys");
    await page.goto(home);
    const pictures = page.locator(".score > li");
    await expect(pictures).toHaveCount(6);
    for (const picture of await pictures.all()) await expect(picture).toBeVisible();
    await page.locator("#play").click();
    await expect(page.locator("#screen")).toBeVisible();
    await expect(page.locator("#pad")).toBeVisible();
    const button = (name) => page.locator(`#pad [data-press="${name}"]`);
    const win = () => page.evaluate(() => voleeDemo.Demo.E.win);
    // To review, the review window and its end, then the explanation: all by the buttons.
    await button("R").click();
    expect(await win()).toBe("review");
    await button("enter").click();
    expect(await win()).toBe("window");
    expect(await sideways(page)).toEqual([]);
    await button("a").click();
    expect(await win()).toBe("explain");
    await button("2").click();
    await button("enter").click();
    await expect.poll(() => page.evaluate(() => voleeDemo.Demo.E.ex?.state), { timeout: 10_000 }).toBe("there");
    await button("l").click();
    await expect(page.locator("#screen .rows")).toContainText("THE PARTS TOUCHED");
    expect(await sideways(page)).toEqual([]);
    await button("esc").click();
    await button("d").click();
    expect(await win()).toBe("end");
    await button("2").click();
    await button("enter").click();
    await page.waitForTimeout(700);
    await button("y").click();
    expect(await page.evaluate(() => voleeDemo.Demo.E.agent("docs-fix").status)).toBe("merged");
    expect(await sideways(page)).toEqual([]);
  });
}

/** The windows of the demo, each reached by the keys of volee. */
const WINDOWS = {
  "To review": ["R"],
  "a result in To review": ["R", "ArrowDown"],
  "the review window": ["R", "Enter"],
  "the files of the review": ["R", "Enter", "t"],
  "the keys of the review": ["R", "Enter", "?"],
  "the end of the review": ["R", "Enter", "d"],
  "the explanation, asked": ["R", "Enter", "a"],
  "the explanation, its text": ["R", "Enter", "a", "2", "Enter", "there"],
  "the parts touched": ["R", "Enter", "a", "2", "Enter", "there", "l"],
  "the path": ["R", "ArrowDown", "ArrowDown", "Enter", "a", "2", "Enter", "there", "l", "l"],
  "History": ["H"],
};

for (const home of ["", "fr/"]) {
  test(`the demo is accessible with a window open: ${home || "in English"}`, async ({ page }, testInfo) => {
    test.skip(!testInfo.project.name.startsWith("chromium"), "axe reads the page, not the browser");
    test.setTimeout(120_000);
    for (const colorScheme of ["light", "dark"]) {
      await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
      for (const [name, keys] of Object.entries(WINDOWS)) {
        await page.goto(home);
        await page.locator("#play").click();
        await page.locator("#screen").focus();
        for (const key of keys) {
          if (key === "there") await expect.poll(() => page.evaluate(() => voleeDemo.Demo.E.ex?.state), { timeout: 10_000 }).toBe("there");
          else await page.keyboard.press(key);
        }
        const { violations: found } = await new AxeBuilder({ page }).include("#demo")
          .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"]).analyze();
        // What is under a window is dimmed, as volee dims it: nobody reads it there. The
        // pictures of the tour are pictures. The window itself is held to the rule.
        const pale = found.filter(({ id }) => id === "color-contrast").flatMap(({ nodes }) => nodes.map(({ target }) => target.join(" ")));
        const under = new Set(await page.evaluate((targets) =>
          targets.filter((one) => document.querySelector(one)?.closest('.off, [role="img"]')), pale));
        const violations = found
          .map((one) => ({ ...one, nodes: one.nodes.filter(({ target }) => !(one.id === "color-contrast" && under.has(target.join(" ")))) }))
          .filter(({ nodes }) => nodes.length > 0);
        const said = violations.map(({ id, help, nodes }) =>
          `${id}: ${help} (${nodes.length}): ${nodes.slice(0, 3).map((node) => `${node.target.join(" ")} ${node.any[0]?.message ?? ""}`).join(" | ")}`);
        expect(said, `${name}, ${colorScheme}`).toEqual([]);
        if (home) expect(await englishOn(page, "#guide"), name).toEqual([]);
      }
    }
  });
}

test("who asks for less motion gets six pictures, and can play", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("");
  const pictures = page.locator(".score > li");
  await expect(pictures).toHaveCount(6);
  for (const picture of await pictures.all()) await expect(picture).toBeVisible();
  await page.locator("#play").click();
  await expect(page.locator("#screen")).toBeFocused();
});

test("the command that installs volee is copied", async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText: async (text) => { window.copied = text; } },
    });
  });
  await page.goto("");
  for (const id of ["cmd", "cmd2"]) {
    await page.evaluate(() => { window.copied = null; });
    await page.locator(`[data-copy="${id}"]`).click();
    const written = (await page.locator(`#${id}`).textContent()).trim();
    expect(written).toContain("install");
    await expect.poll(() => page.evaluate(() => window.copied)).toBe(written);
  }
});
