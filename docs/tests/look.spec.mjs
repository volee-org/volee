// What a check of the text cannot see: how the code of a page is cut into lines, and what
// the buttons of the demo bring into the window.
import { expect, isPhone, sideways, test } from "./site.mjs";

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

test("the words of the home page never touch its drawing", async ({ page }, testInfo) => {
  test.skip(isPhone(testInfo), "a phone has the drawing under the words");
  for (const width of [800, 1024, 1100, 1280, 1366, 1440]) for (const path of ["", "fr/"]) {
    await page.setViewportSize({ width, height: 800 });
    await page.goto(path);
    await expect(page.locator("#ask-bird")).toBeVisible();
    const { words, bubble, oak, ground, edge, folded, room } = await page.evaluate(async () => {
      await document.fonts.ready;
      for (let frame = 0; frame < 3; frame++) await new Promise(requestAnimationFrame);
      const box = ({ left, right, top, bottom }) => ({ left, right, top, bottom });
      const words = [...document.querySelectorAll(".pitch > :not(.cmd), .pitch .doors a")].flatMap((one) => {
        const range = document.createRange();
        range.selectNodeContents(one);
        return [...range.getClientRects()].map((line) => ({ what: one.className || one.localName, ...box(line) }));
      });
      words.push({ what: "command", ...box(document.querySelector(".pitch .cmd").getBoundingClientRect()) });
      const canvas = document.querySelector("#oak");
      const { data } = canvas.getContext("2d").getImageData(0, 0, 1, canvas.height), edge = new Set();
      for (let at = 0; at < data.length; at += 4) edge.add(`rgb(${data[at]}, ${data[at + 1]}, ${data[at + 2]})`);
      return {
        words, edge: [...edge], bubble: box(document.querySelector("#ask-bird").getBoundingClientRect()),
        oak: box(document.querySelector(".oak").getBoundingClientRect()),
        ground: getComputedStyle(document.querySelector(".open")).backgroundColor,
        folded: [...document.querySelectorAll(".top nav a")].filter((one) => one.getClientRects().length && one.offsetHeight > 48).map(({ textContent }) => textContent),
        room: document.querySelector(".top .lang").getBoundingClientRect().left - document.querySelector(".top nav").getBoundingClientRect().right,
      };
    });
    const where = `${path || "home"} at ${width}`;
    expect(words.length, where).toBeGreaterThan(5);
    expect(words.filter(({ right }) => right > oak.left - 16), `${where}: over the drawing, or with no gap beside it`).toEqual([]);
    expect(words.filter((one) => one.right > bubble.left && one.left < bubble.right && one.bottom > bubble.top && one.top < bubble.bottom), `${where}: under the question`).toEqual([]);
    expect(edge, `${where}: the drawing begins with the ground of the words`).toEqual([ground]);
    expect(folded, `${where}: a link of the top on two lines`).toEqual([]);
    expect(room, `${where}: the top has room to spare, for a system that draws letters wider`).toBeGreaterThan(24);
    expect(await sideways(page), where).toEqual([]);
  }
});

test("a table of sentences is read row by row on a phone, and stays a table for a screen reader", async ({ page }) => {
  for (const path of ["guides/your-way/", "fr/guides/your-way/", "reference/signs/", "fr/reference/signs/"]) {
    await page.goto(path);
    for (const [width, blocks] of [[320, true], [390, true], [800, false]]) {
      await page.setViewportSize({ width, height: 800 });
      const table = page.locator("table.rows");
      await expect(table, path).toHaveCount(1);
      const { titles, cells, frame } = await table.evaluate((one) => ({
        titles: [...one.querySelectorAll("th")].map(({ textContent }) => textContent.trim()),
        cells: [...one.querySelectorAll("tbody tr")].map((row) => [...row.cells].map((cell) => ({ title: cell.dataset.title, wide: cell.offsetWidth, top: cell.offsetTop }))),
        frame: one.parentElement.clientWidth < one.parentElement.scrollWidth ? "slides" : one.parentElement.clientWidth,
      }));
      expect(cells.length, path).toBeGreaterThan(3);
      for (const row of cells) {
        expect(row.map(({ title }) => title), path).toEqual(titles);
        expect(new Set(row.map(({ top }) => top)).size, `${path} at ${width}`).toBe(blocks ? 4 : 1);
        if (blocks) expect(row.every(({ wide }) => wide === frame), `${path} at ${width}: each cell has the whole width`).toBe(true);
      }
      await expect(page.getByRole("table").first().getByRole("columnheader")).toHaveCount(4);
      expect(await page.getByRole("table").first().getByRole("cell").count()).toBe(cells.length * 4);
    }
  }
});

test("a film of a whole screen takes the full width, and opens large", async ({ page, request }) => {
  for (const path of ["guides/birds/", "fr/guides/birds/"]) {
    await page.goto(path);
    const film = page.locator(".film.wide").first(), link = film.locator(".film-large");
    const { figure, frame } = await film.evaluate((one) => ({ figure: one.clientWidth, frame: one.querySelector(".film-frame").offsetWidth }));
    expect(frame, path).toBe(figure);
    await expect(link, path).toBeVisible();
    expect((await request.head(await link.evaluate(({ href }) => href))).ok(), path).toBe(true);
  }
});
