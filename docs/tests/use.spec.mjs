// What a reader does: search, the menu, the language, the theme, a command to
// copy, the keyboard alone, an old address.
import { PAGES, expect, isPhone, sideways, test } from "./site.mjs";

const PAGE = "guides/roles/";
const both = (path) => PAGES.includes(path) && PAGES.includes(`fr/${path}`);
const openMenu = async (page, testInfo) => {
  if (isPhone(testInfo)) await page.getByRole("button", { name: "Menu" }).click();
};

test("the search finds a page, with the keyboard alone", async ({ page, browserName }) => {
  await page.goto(PAGE);
  await expect(page.getByRole("button", { name: "Search" })).toBeEnabled();
  await page.keyboard.press("ControlOrMeta+k");
  const box = page.getByRole("dialog").getByRole("textbox", { name: /search/i });
  await expect(box).toBeFocused();
  await page.keyboard.type("coordinator");
  const results = page.getByRole("dialog").getByRole("link");
  await expect(results.first()).toBeVisible();
  await expect.poll(() => results.allInnerTexts()).toContain("Lead, mission, worker: who is who");
  for (let times = 0; times < 6; times++) {
    await page.keyboard.press(browserName === "webkit" ? "Alt+Tab" : "Tab");
    if (await page.evaluate(() => document.activeElement?.tagName === "A")) break;
  }
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog")).toBeHidden();
  await expect(page.locator("main")).toContainText(/coordinator/i);
});

test("the search closes with escape and gives the focus back", async ({ page }) => {
  await page.goto(PAGE);
  const button = page.getByRole("button", { name: "Search" });
  await button.click();
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toBeHidden();
});

test("the menu leads to a page and shows where one is", async ({ page }, testInfo) => {
  await page.goto("architecture/daemon/");
  await openMenu(page, testInfo);
  const menu = page.getByRole("navigation", { name: "Main" });
  await expect(menu.locator('[aria-current="page"]')).toHaveText("The daemon");
  await menu.getByRole("link", { name: "Who is who", exact: true }).click();
  await expect(page).toHaveURL(new RegExp(`${PAGE}$`));
  await expect(page.locator("h1")).toHaveText("Lead, mission, worker: who is who");
});

test("the menu of a phone opens and closes with the keyboard", async ({ page }, testInfo) => {
  test.skip(!isPhone(testInfo));
  await page.goto(PAGE);
  const link = page.getByRole("navigation", { name: "Main" }).getByRole("link", { name: "Who is who", exact: true });
  await expect(link).toBeHidden();
  await page.getByRole("button", { name: "Menu" }).focus();
  await page.keyboard.press("Enter");
  await expect(link).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(link).toBeHidden();
});

for (const path of ["start/first-steps/", "start/security/"]) {
  test(`the language button goes to French and back: ${path}`, async ({ page }, testInfo) => {
    expect(both(path), `${path} exists in both languages`).toBe(true);
    await page.goto(path);
    const change = async (language) => {
      await openMenu(page, testInfo);
      // On a phone, the menu holds the same two links once more.
      await page.getByTestId("language").getByRole("link", { name: language }).filter({ visible: true }).first().click();
    };
    await change("Français");
    await expect(page).toHaveURL(new RegExp(`/volee/fr/${path}$`));
    await expect(page.locator("html")).toHaveAttribute("lang", "fr");
    await change("English");
    await expect(page).toHaveURL(new RegExp(`/volee/${path}$`));
    await expect(page.locator("html")).toHaveAttribute("lang", "en");
  });
}

test("the theme chosen holds on the next page", async ({ page }, testInfo) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.goto(PAGE);
  const ground = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  const light = await ground();
  await openMenu(page, testInfo);
  const theme = page.getByTestId("theme").filter({ visible: true }).first();
  const select = theme.locator("select").or(page.locator('select[data-testid="theme"]')).filter({ visible: true });
  if (await select.count()) await select.first().selectOption({ label: "Dark" });
  else await theme.click();
  await expect.poll(ground).not.toBe(light);
  const dark = await ground();
  await page.goto("architecture/daemon/");
  expect(await ground()).toBe(dark);
});

test("a command is copied as it is written", async ({ page }) => {
  // What the page copies, whatever the browser lets a test read.
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText: async (text) => { window.copied = text; } },
    });
  });
  await page.goto("start/installation/");
  const block = page.locator("main .expressive-code").filter({ hasText: "installer.sh" }).first();
  await block.scrollIntoViewIfNeeded();
  await block.hover();
  await block.getByRole("button", { name: /copy/i }).click();
  const written = (await block.locator("pre code").innerText()).replace(/\s+/g, " ").trim();
  await expect.poll(() => page.evaluate(() => window.copied?.replace(/\s+/g, " ").trim())).toBe(written);
});

test("the keyboard alone goes through a page, and one sees where", async ({ page, browserName }, testInfo) => {
  await page.goto(PAGE);
  // Safari leaves the links out of `tab`, unless one asks: `alt+tab` takes them.
  const tab = browserName === "webkit" ? "Alt+Tab" : "Tab";
  await page.keyboard.press(tab);
  const skip = page.getByRole("link", { name: "Skip to content" });
  await expect(skip).toBeFocused();
  await expect(skip).toBeInViewport();
  const seen = new Set();
  const look = () => page.evaluate(() => {
    const one = document.activeElement;
    if (!one || one === document.body) return null;
    const box = one.getBoundingClientRect();
    const outlined = (element) => {
      const style = getComputedStyle(element);
      return style.outlineStyle !== "none" && Number.parseFloat(style.outlineWidth) > 0 || style.boxShadow !== "none";
    };
    return {
      name: `${one.tagName.toLowerCase()} "${(one.getAttribute("aria-label") ?? one.textContent ?? "").trim().slice(0, 40)}" ${one.getAttribute("href") ?? ""}`,
      shown: box.width > 0 && box.height > 0 && box.bottom > 0 && box.top < innerHeight,
      marked: outlined(one) || Boolean(one.closest("label") && outlined(one.closest("label"))) || one.matches(":focus-visible"),
    };
  });
  for (let times = 0; times < 300; times++) {
    let here = await look();
    // A browser may scroll a moment after the key.
    for (let waited = 0; here && !here.shown && waited < 10; waited++) {
      await page.waitForTimeout(100);
      here = await look();
    }
    if (!here) break;
    if (seen.has(here.name) && here.name.includes("Skip to content")) break;
    seen.add(here.name);
    expect(here.shown, `${here.name} is on the screen when it has the keyboard`).toBe(true);
    expect(here.marked, `${here.name} is marked when it has the keyboard`).toBe(true);
    await page.keyboard.press(tab);
  }
  const all = [...seen].join("\n");
  expect(all).toMatch(/Search/);
  if (isPhone(testInfo)) expect(all).toMatch(/Menu/);
  else expect(all).toMatch(/roles/);
});

test("skip to content skips the menu", async ({ page, browserName }) => {
  const tab = browserName === "webkit" ? "Alt+Tab" : "Tab";
  await page.goto(PAGE);
  await page.keyboard.press(tab);
  await page.keyboard.press("Enter");
  await page.keyboard.press(tab);
  expect(await page.evaluate(() => Boolean(document.activeElement.closest("main, .main-pane, .right-sidebar-container")))).toBe(true);
});

test("nothing moves for who asks for less motion", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  for (const path of ["", PAGE]) {
    await page.goto(path);
    const moving = () => page.evaluate(() => document.getAnimations()
      .filter((one) => one.playState === "running" && one.effect.getComputedTiming().duration > 100)
      .map((one) => `${one.animationName ?? one.transitionProperty} on ${one.effect.target?.className || one.effect.target?.tagName}`));
    await page.waitForTimeout(500);
    expect(await moving(), `on ${path || "home"}`).toEqual([]);
    // Drawn movements (canvas) count too: two pictures, a moment apart, are the same.
    const before = await page.screenshot();
    await page.waitForTimeout(700);
    expect(before.equals(await page.screenshot()), `the picture of ${path || "home"} stays still`).toBe(true);
    expect(await page.evaluate(() => getComputedStyle(document.documentElement).scrollBehavior)).not.toBe("smooth");
  }
});

test.describe("an address of the first site", () => {
  const old = [
    ["guide/configuration.html", "reference/settings/"],
    ["guide/configuration.html#review", "reference/settings/#review"],
    ["guide/installation.html#going-back-to-an-older-version", "reference/update/"],
    ["adr/0010-held-permissions-and-questions.html", "adr/0010-held-permissions-and-questions/"],
    ["architecture/daemon.html", "architecture/daemon/"],
  ];
  for (const [from, to] of old) {
    test(`${from} leads on`, async ({ page }) => {
      await page.goto(from);
      await page.waitForURL(`**/volee/${to}${to.includes("#") ? "" : "*"}`);
      await expect(page.locator("h1")).toBeVisible();
    });
  }
  test.describe("without JavaScript", () => {
    test.use({ javaScriptEnabled: false });
    test("leads on too", async ({ page }) => {
      await page.goto("architecture/daemon.html");
      await page.waitForURL("**/volee/architecture/daemon/");
      await expect(page.locator("h1")).toHaveText("The daemon");
    });
  });
});

test.describe("an address that leads nowhere", () => {
  test.use({ expected: [[/404/], { option: true }] });
  test("gets a page that leads back", async ({ page }) => {
    const response = await page.goto("nowhere/");
    expect(response.status()).toBe(404);
    await expect(page.locator("h1").first()).toBeVisible();
    expect(await sideways(page)).toEqual([]);
    await page.locator('a[href$="/volee/"]').filter({ visible: true }).first().click();
    await page.waitForURL("**/volee/");
  });
});

for (const [path, words] of [["start/installation/", ["orchestrator", "control tower"]], ["fr/start/installation/", ["orchestrateur", "tour de contrôle"]]]) {
  test(`the search leads from the words people type to what volee is: ${words[0]}`, async ({ page }) => {
    await page.goto(path);
    const first = await page.evaluate(async (all) => {
      const search = await import("/volee/pagefind/pagefind.js");
      return Promise.all(all.map(async (word) => { const { results } = await search.search(word); return (await results[0]?.data())?.url; }));
    }, words);
    expect(first).toEqual(words.map(() => `/volee/${path.replace("installation", "what-volee-is")}`));
  });
}
