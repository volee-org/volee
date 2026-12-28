// The site in two languages: nobody is sent to another one, a search stays in
// its own, and a French page speaks French.
import { PAGES, englishOn, expect, test } from "./site.mjs";

const french = PAGES.filter((path) => path.startsWith("fr/"));

for (const [locale, path, lang] of [["fr-FR", "", "en"], ["fr-FR", "start/security/", "en"], ["en-US", "fr/", "fr"], ["en-US", "fr/start/security/", "fr"]]) {
  test.describe(`a browser in ${locale}`, () => {
    test.use({ locale });
    test(`stays on the page it asked for: ${path || "home"}`, async ({ page }) => {
      await page.goto(path, { waitUntil: "networkidle" });
      await expect(page).toHaveURL(new RegExp(`/volee/${path}$`));
      await expect(page.locator("html")).toHaveAttribute("lang", lang);
    });
  });
}

for (const [path, name, asked, lang] of [["start/security/", "Search", "decision", "en"], ["fr/start/security/", "Rechercher", "architecture", "fr"], ["fr/start/security/", "Rechercher", "travail", "fr"]]) {
  test(`a search in "${lang}" gives pages in "${lang}" only: ${asked}`, async ({ page, request }) => {
    await page.goto(path);
    await page.getByRole("button", { name, exact: false }).first().click();
    await page.getByRole("dialog").getByRole("textbox").fill(asked);
    const results = page.getByRole("dialog").getByRole("link");
    const said = page.getByRole("dialog").locator(".pagefind-ui__message, [role=status], pagefind-summary").first();
    await expect(results.first().or(said)).toBeVisible();
    // The count comes with the first results: then what is there is all there is.
    await page.waitForTimeout(500);
    const addresses = await results.evaluateAll((links) => [...new Set(links.map((one) => one.href.split("#")[0]))]);
    if (asked !== "architecture") expect(addresses.length, "pages found").toBeGreaterThan(0);
    for (const address of addresses) {
      const html = await (await request.get(address)).text();
      expect(html.match(/<main\b[^>]*\slang="?(\w+)/)?.[1] ?? html.match(/<html\b[^>]*\slang="?(\w+)/)[1], address).toBe(lang);
    }
  });
}

test.describe("a French page speaks French", () => {
  test.skip(({ browserName }) => browserName !== "chromium", "the words are the same in every browser");
  for (const path of french) {
    test(`${path}`, async ({ page }) => {
      await page.goto(path);
      expect(await englishOn(page, "body")).toEqual([]);
    });
  }
  test("the page of an address that leads nowhere", async ({ page }) => {
    await page.goto("fr/");
    await page.goto("404.html");
    await expect(page.locator("html")).toHaveAttribute("lang", "fr");
    await expect(page.locator("h1")).toHaveText("Aucune page ici");
    expect(await englishOn(page, "body")).toEqual([]);
  });
});

const button = (page, name) => page.getByTestId("language").getByRole("link", { name }).filter({ visible: true }).first();
const homeLinks = (page) => page.locator("header a").evaluateAll((links) => links.map((one) => new URL(one.href).pathname).filter((path) => /^\/volee\/(fr\/)?$/.test(path)));

test("the language taken is kept, on a page that is only in English too", async ({ page }) => {
  await page.goto("");
  await button(page, "Français").click();
  await expect(page).toHaveURL(/\/volee\/fr\/$/);

  await page.goto("project/roadmap/");
  await expect(page).toHaveURL(/\/volee\/project\/roadmap\/$/);
  await expect(page.locator(".in-english")).toBeVisible();
  await expect(page.locator(".in-english a")).toHaveAttribute("href", /\/volee\/fr\//);
  expect(new Set(await homeLinks(page))).toEqual(new Set(["/volee/fr/"]));

  await page.goto("");
  await expect(page).toHaveURL(/\/volee\/$/);
  await button(page, "Français").click();
  await expect(page).toHaveURL(/\/volee\/fr\/$/);
  await button(page, "English").click();
  await expect(page).toHaveURL(/\/volee\/$/);
  await page.goto("project/roadmap/");
  await expect(page.locator(".in-english")).toBeHidden();
  expect(new Set(await homeLinks(page))).toEqual(new Set(["/volee/"]));
});

test("who opens a page in English keeps English", async ({ page }) => {
  await page.goto("project/roadmap/");
  await expect(page.locator(".in-english")).toBeHidden();
  await expect(page.getByTestId("language").getByRole("link", { name: "Français" })).toHaveCount(0);
});
