// What a check of the text cannot see: how the code of a page is cut into lines, and what
// the buttons of the demo bring into the window.
import { expect, test } from "./site.mjs";

test("the cells of a row start on the same line, and no option is cut after its dashes", async ({ page }) => {
  for (const path of ["reference/commands/", "fr/reference/commands/", "fr/reference/settings/", "start/installation/"]) {
    await page.goto(path);
    const wrong = await page.evaluate(() => {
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
      const cut = [...document.querySelectorAll("main :not(pre) > code .w")].filter((word) => {
        const tops = [...word.getClientRects()].map(({ top }) => Math.round(top));
        return new Set(tops).size > 1;
      });
      return [...rows, ...cut].map(({ textContent }) => textContent.trim().slice(0, 60));
    });
    expect(wrong, path).toEqual([]);
  }
});

test("a command to copy is shown whole", async ({ page }) => {
  for (const path of ["start/installation/", "fr/reference/commands/"]) {
    await page.goto(path);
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
  await screen.press("x");
  await expect(page.locator("#birds")).toBeHidden();
});
