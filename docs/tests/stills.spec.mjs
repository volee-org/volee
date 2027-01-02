// The real screens of a page (site/stills.mjs): read in place, and opened whole over the page.
import { expect, isPhone, sideways, test } from "./site.mjs";

for (const path of ["guides/roles/", "fr/guides/roles/"]) {
  test(`${path}: a screen opens whole over the page, and a button goes back`, async ({ page }) => {
    await page.goto(path);
    const still = page.locator('a.shot[href*="-whole"]').first();
    await still.scrollIntoViewIfNeeded();
    await still.click();
    const large = page.locator("dialog.shot-large");
    await expect(large).toBeVisible();
    const picture = large.locator("img");
    await expect(picture).toHaveJSProperty("complete", true);
    // Its letters are drawn at 20 points: three quarters of them can be read.
    expect(await picture.evaluate((one) => one.getBoundingClientRect().width / one.naturalWidth)).toBeGreaterThan(0.7);
    await large.getByRole("button").click();
    await expect(large).toBeHidden();
    await expect(page).toHaveURL(new RegExp(`${path}$`));
  });

  test(`${path}: on a narrow screen, a screen keeps letters one can read and moves in its own frame`, async ({ page }, testInfo) => {
    test.skip(!isPhone(testInfo), "a narrow screen only");
    await page.goto(path);
    expect(await sideways(page)).toEqual([]);
    for (const ratio of await page.locator("a.shot img").evaluateAll((all) => all.map((one) => one.getBoundingClientRect().width / Number(one.getAttribute("width"))))) expect(ratio).toBeGreaterThanOrEqual(0.59);
  });
}

// The demo of the home page, as who has no JavaScript or asks for less motion sees it: six screens drawn in letters.
// On a phone each has its narrow drawing. A rule meant for the pictures above once left them empty boxes.
for (const [how, options] of [["without JavaScript", { javaScriptEnabled: false }], ["with less motion", { contextOptions: { reducedMotion: "reduce" } }]]) {
  test.describe(how, () => {
    test.use(options);
    for (const path of ["", "fr/"]) test(`${path || "home"}: the six screens of the demo have a real size`, async ({ page }, testInfo) => {
      await page.goto(path);
      const sizes = await page.locator(".score .still").evaluateAll((all) => all.filter((one) => one.getClientRects().length)
        .map((one) => one.getBoundingClientRect()).map(({ width, height }) => ({ width, height })));
      expect(sizes).toHaveLength(6);
      for (const { width, height } of sizes) {
        expect(width).toBeGreaterThan(isPhone(testInfo) ? 250 : 300);
        expect(height).toBeGreaterThan(100);
      }
    });
  });
}
