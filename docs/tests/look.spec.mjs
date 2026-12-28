// What a check of the text cannot see: how the code of a page is cut into lines, and what
// the buttons of the demo bring into the window.
import { expect, test } from "./site.mjs";

test("the cells of a row start on the same line, and no option is cut after its dashes", async ({ page }) => {
  const looked = { rows: 0, options: 0 };
  for (const path of ["reference/commands/", "fr/reference/commands/", "fr/reference/settings/", "start/installation/"]) {
    await page.goto(path);
    await page.evaluate(async () => { await document.fonts.ready; });
    const { seen, wrong } = await page.evaluate(() => {
      const first = (cell) => {
        const range = document.createRange();
        range.selectNodeContents(cell);
        const lines = [...range.getClientRects()].filter(({ width }) => width > 0);
        return lines.length ? Math.min(...lines.map(({ top, height }) => top + height / 2)) : null;
      };
      const rows = [...document.querySelectorAll("main tr")].filter((row) => {
        const tops = [...row.cells].map(first).filter((top) => top !== null);
        return Math.max(...tops) - Math.min(...tops) > 6;
      });
      // Read in the text itself, whatever the page does to keep an option whole.
      const cut = [], options = [];
      for (const code of document.querySelectorAll("main :not(pre) > code")) {
        const letters = [];
        const walk = document.createTreeWalker(code, NodeFilter.SHOW_TEXT);
        while (walk.nextNode()) for (let at = 0; at < walk.currentNode.length; at++) letters.push([walk.currentNode, at]);
        for (const { 0: option, index } of code.textContent.matchAll(/--[a-z][\w-]*/g)) {
          options.push(option);
          // A very long one may go on lower at a dash of its own, but never right after the first two.
          const kept = option.length > 24 ? 3 : option.length;
          const lines = letters.slice(index, index + kept).map(([node, at]) => {
            const range = document.createRange();
            range.setStart(node, at);
            range.setEnd(node, at + 1);
            return range.getBoundingClientRect().top;
          });
          if (Math.max(...lines) - Math.min(...lines) > 6) cut.push(option);
        }
      }
      return {
        seen: { rows: document.querySelectorAll("main tr").length, options: options.length },
        wrong: [...rows.map(({ textContent }) => textContent.trim().slice(0, 60)), ...cut],
      };
    });
    expect(wrong, path).toEqual([]);
    looked.rows += seen.rows;
    looked.options += seen.options;
  }
  // Nothing wrong among nothing would say nothing.
  expect(looked.rows).toBeGreaterThan(20);
  expect(looked.options).toBeGreaterThan(20);
});

test("a command to copy is shown whole", async ({ page }) => {
  for (const path of ["start/installation/", "fr/reference/commands/"]) {
    await page.goto(path);
    await page.evaluate(async () => { await document.fonts.ready; });
    expect(await page.locator("main .expressive-code pre").count(), path).toBeGreaterThan(0);
    const wide = await page.evaluate(() => [...document.querySelectorAll("main .expressive-code pre")]
      .filter((one) => one.scrollWidth > one.clientWidth + 1).map(({ textContent }) => textContent.slice(0, 60)));
    expect(wide, path).toEqual([]);
  }
});

test("who asks for the demo has all of its screen, and `b` shows the birds", async ({ page }) => {
  await page.goto("");
  await page.waitForFunction(() => globalThis.voleeDemo);
  await page.evaluate(() => scrollTo({ top: document.querySelector("#demo").getBoundingClientRect().top + scrollY - innerHeight / 2, behavior: "instant" }));
  await page.locator("#try").click();
  const screen = page.locator("#screen");
  await expect.poll(() => screen.evaluate((one) => {
    const { top, bottom } = one.getBoundingClientRect();
    return top >= 0 && bottom <= innerHeight + 1;
  })).toBe(true);
  await screen.press("b");
  await expect(page.locator("#birds")).toBeVisible();
  // Something is drawn: more than one color of sky.
  await expect.poll(() => page.locator("#birds").evaluate((one) => {
    if (!one.width || !one.height) return 0;
    const { data } = one.getContext("2d").getImageData(0, 0, one.width, one.height);
    return new Set(new Uint32Array(data.buffer)).size;
  })).toBeGreaterThan(8);
  await screen.press("x");
  await expect(page.locator("#birds")).toBeHidden();
});
