// Makes the oak of the README, and the one of a home page without JavaScript, from the site: the birds of
// its demo, as `b` shows them.
// The tree of the agents is taken from the program itself, by tree.mjs.
//
//   (cd docs && npm ci && npm run build)
//   node assets/readme/build.mjs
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
  /* The oak is always at night in volee: one picture for a dark and for a light page. */
  const page = await browser.newPage({ viewport: { width: 1042, height: 900 }, deviceScaleFactor: 2, colorScheme: "dark", reducedMotion: "reduce" });
  await page.goto(SITE);
  await page.waitForFunction(() => globalThis.voleeDemo && document.fonts.status === "loaded");
  await page.locator("#try").click();
  await page.evaluate(() => globalThis.voleeDemo.Demo.press("b"));
  await page.waitForTimeout(500);
  const picture = (times) => page.evaluate((times) => {
    const from = document.querySelector("#birds"), to = document.createElement("canvas");
    to.width = from.width * times; to.height = from.height * times;
    const pen = to.getContext("2d"); pen.imageSmoothingEnabled = false; pen.drawImage(from, 0, 0, to.width, to.height);
    return to.toDataURL("image/png").split(",")[1];
  }, times);
  writeFileSync(`${here}oak.png`, Buffer.from(await picture(2), "base64"));
  writeFileSync(`${docs}public/oak.png`, Buffer.from(await picture(1), "base64"));
  await browser.close();
} finally {
  server.kill();
}
