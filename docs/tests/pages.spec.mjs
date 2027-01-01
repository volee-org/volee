// Every page, light and dark, in every browser and size: it shows, nothing goes
// wrong, nothing sticks out, nothing comes from another site.
import AxeBuilder from "@axe-core/playwright";

import { PAGES, expect, isDeep, sideways, test, toTheBottom } from "./site.mjs";

const deepest = PAGES.filter(isDeep);

for (const path of PAGES) {
  test(`shows: ${path || "home"}`, async ({ page }, testInfo) => {
    // The pages on how volee is built are drawn alike: one browser reads them all.
    test.skip(isDeep(path) && path !== deepest[0] && !testInfo.project.name.startsWith("chromium"));
    for (const colorScheme of ["light", "dark"]) {
      await page.emulateMedia({ colorScheme });
      const response = await page.goto(path);
      expect(response.status()).toBe(200);
      await expect(page.locator("h1")).toHaveCount(1);
      await expect(page.locator("h1")).toBeVisible();
      await expect(page).toHaveTitle(/volee/i);
      expect(await page.locator("html").getAttribute("lang")).toBe(path.startsWith("fr/") ? "fr" : "en");
      await toTheBottom(page);
      expect(await sideways(page), `${colorScheme}: nothing sticks out`).toEqual([]);
    }
  });

  test(`is accessible: ${path || "home"}`, async ({ page }, testInfo) => {
    test.skip(!testInfo.project.name.startsWith("chromium"), "axe reads the page, not the browser");
    // Still, so that no colour is read halfway through a movement.
    for (const colorScheme of ["light", "dark"]) {
      await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
      await page.goto(path);
      // What a reader can open is looked at too. A block of code too wide takes the
      // keyboard a moment after it shows.
      await page.evaluate(() => { for (const one of document.querySelectorAll("main details")) one.open = true; });
      await expect.poll(() => page.evaluate(() => [...document.querySelectorAll(".expressive-code pre")]
        .filter((one) => one.scrollWidth > one.clientWidth && !one.hasAttribute("tabindex")).length)).toBe(0);
      const axe = new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"]);
      // The decisions are kept as they were written: a corner of a table may be empty.
      if (isDeep(path)) axe.disableRules("empty-table-header");
      const left = {
        // What the theme of the site writes, and the site does not choose: the button of
        // the search is named "Search", and shows its shortcut beside; a block of code too
        // wide becomes a region, all with the same name.
        "label-content-name-mismatch": ({ html }) => html.includes("data-open-modal"),
        "landmark-unique": ({ html }) => html.includes('role="region"'),
        "color-contrast": ({ target }) => drawn.has(target.join(" ")),
      };
      const { violations: found } = await axe.analyze();
      // A picture of the screen is dimmed where the program dims it: its label says it all.
      const pale = found.filter(({ id }) => id === "color-contrast").flatMap(({ nodes }) => nodes.map(({ target }) => target.join(" ")));
      const drawn = new Set(await page.evaluate((targets) =>
        targets.filter((one) => document.querySelector(one)?.closest('[role="img"]')), pale));
      const violations = found
        .map((one) => ({ ...one, nodes: one.nodes.filter((node) => !left[one.id]?.(node)) }))
        .filter(({ nodes }) => nodes.length > 0);
      const said = violations.map(({ id, help, nodes }) =>
        `${id}: ${help} (${nodes.length}): ${nodes.slice(0, 3).map((node) => `${node.target.join(" ")} ${node.any[0]?.message ?? ""}`).join(" | ")}`);
      expect(said, colorScheme).toEqual([]);
    }
  });
}

test.describe("without JavaScript", () => {
  test.use({ javaScriptEnabled: false });
  for (const path of PAGES) {
    test(`is read: ${path || "home"}`, async ({ page }, testInfo) => {
      test.skip(isDeep(path) && path !== deepest[0] && !testInfo.project.name.startsWith("chromium"));
      await page.goto(path);
      await expect(page.locator("h1")).toBeVisible();
      // What a reader opens is read too; a style or a script is no text.
      await page.evaluate(() => {
        for (const one of document.querySelectorAll("main details")) one.open = true;
        for (const one of document.querySelectorAll("main :is(style, script, template)")) one.remove();
      });
      const read = await page.locator("main").innerText();
      const written = (await page.locator("main").textContent()).replace(/\s+/g, " ");
      expect(read.split(/\s+/).length, "words one can read").toBeGreaterThan(40);
      expect(read.replace(/\s+/g, " ").length / written.length, "the share of the text that shows").toBeGreaterThan(0.6);
    });
  }
});
