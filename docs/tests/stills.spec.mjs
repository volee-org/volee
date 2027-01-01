// The real screens of a page (site/stills.mjs): read in place, and opened whole over the page.
import { expect, isPhone, sideways, test } from "./site.mjs";

for (const path of ["guides/roles/", "fr/guides/roles/"]) {
  test(`${path}: a screen opens whole over the page, and a button goes back`, async ({ page }) => {
    await page.goto(path);
    const still = page.locator('a.still[href*="-whole"]').first();
    await still.scrollIntoViewIfNeeded();
    await still.click();
    const large = page.locator("dialog.still-large");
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
    for (const ratio of await page.locator("a.still img").evaluateAll((all) => all.map((one) => one.getBoundingClientRect().width / Number(one.getAttribute("width"))))) expect(ratio).toBeGreaterThanOrEqual(0.59);
  });
}
