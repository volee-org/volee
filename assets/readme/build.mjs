// Makes the pictures of the README from the site: the tree of the demo, and the oak.
//
//   (cd docs && npm ci && npm run build)
//   node assets/readme/build.mjs
//
// The demo of the site draws the screen of `volee demo` cell by cell, with neutral names of
// models. The two lines that speak of the browser say here what the program says.
import { spawn } from "node:child_process";
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url)), docs = fileURLToPath(new URL("../../docs/", import.meta.url));
const { chromium } = createRequire(docs)("@playwright/test");
const PORT = "4397", SITE = `http://127.0.0.1:${PORT}/volee/`;

const server = spawn(process.execPath, ["scripts/check-site.mjs"], { cwd: docs, env: { ...process.env, PORT }, stdio: "ignore" });
try {
  for (let i = 0; i < 100 && !(await fetch(SITE).catch(() => null)); i++) await new Promise((done) => setTimeout(done, 100));
  const browser = await chromium.launch();
  for (const colorScheme of ["light", "dark"]) {
    const page = await browser.newPage({ viewport: { width: 1042, height: 900 }, deviceScaleFactor: 2, colorScheme, reducedMotion: "reduce" });
    await page.goto(SITE);
    await page.waitForFunction(() => globalThis.voleeDemo && document.fonts.status === "loaded");
    await page.locator("#try").click();
    await page.evaluate(() => document.activeElement.blur());
    const { words } = await page.evaluate(() => {
      const { Demo } = globalThis.voleeDemo, said = { words: 0 };
      Demo.after.push(() => {
        for (const line of document.querySelectorAll("#screen .rows > div")) for (const one of [line, ...line.querySelectorAll("*")]) for (const text of one.childNodes) {
          if (text.nodeType !== 3) continue;
          const real = text.data.replace("nothing runs, nothing is sent · tab leaves the screen", "no daemon, no Claude, no quota · q leaves").replace(/^tab $/, "q ");
          if (real !== text.data) { text.data = real; said.words++; }
        }
      });
      Demo.render();
      return said;
    });
    if (words < 2) throw new Error("the lines that speak of the browser were not found: look at the picture");
    await page.locator("#screen").screenshot({ path: `${here}tree-${colorScheme}.png` });
    await page.evaluate(() => globalThis.voleeDemo.Demo.press("b"));
    await page.waitForTimeout(500);
    const oak = await page.evaluate(() => {
      const from = document.querySelector("#birds"), to = document.createElement("canvas");
      to.width = from.width * 2; to.height = from.height * 2;
      const pen = to.getContext("2d"); pen.imageSmoothingEnabled = false; pen.drawImage(from, 0, 0, to.width, to.height);
      return to.toDataURL("image/png").split(",")[1];
    });
    writeFileSync(`${here}oak-${colorScheme}.png`, Buffer.from(oak, "base64"));
    await page.close();
  }
  await browser.close();
} finally {
  server.kill();
}
