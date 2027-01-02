// What a page weighs, and how fast it comes on a slow network and a slow
// computer. A limit that is passed fails: raise it only with a reason.
import { expect, isPhone, test } from "./site.mjs";

const KB = 1024;
/** In kB, as they travel. `all` counts the fonts and the pictures too. */
const LIMITS = {
  "": { page: 30, script: 75, all: 260 },
  "fr/": { page: 30, script: 75, all: 260 },
  // 22 and not 20 for the page: it is long, and each of its fifteen screens has a text that says what it
  // shows. All the rest stays under the common limits.
  "fr/guides/roles/": { page: 22, script: 45, all: 160 },
  // 165 and not 160 for all: the poster of the film "tree", made again on volee 0.34.0, weighs 45.5 kB
  // where it weighed 39.0 (its screen holds more). The page then weighs 163 kB. Nothing else changed,
  // and the limits of the page itself and of its script stay.
  "start/what-volee-is/": { page: 20, script: 45, all: 165 },
  "guides/roles/": { page: 22, script: 45, all: 160 },
  "reference/commands/": { page: 25, script: 45, all: 160 },
};
test.skip(({ browserName }) => browserName !== "chromium", "measured in one browser");

for (const [path, limits] of Object.entries(LIMITS)) {
  test(`is light and fast: ${path || "home"}`, async ({ page }, testInfo) => {
    const network = await page.context().newCDPSession(page);
    await network.send("Network.enable");
    await network.send("Network.emulateNetworkConditions", {
      offline: false, latency: 150, downloadThroughput: (1.6 * KB * KB) / 8, uploadThroughput: (0.75 * KB * KB) / 8,
    });
    await network.send("Emulation.setCPUThrottlingRate", { rate: isPhone(testInfo) ? 4 : 2 });
    await page.addInitScript(() => {
      const box = ({ x, y, width, height }) => [x, y, width, height].map(Math.round).join(" ");
      window.seen = { largest: 0, moved: 0, what: [] };
      new PerformanceObserver((list) => { window.seen.largest = list.getEntries().at(-1).startTime; })
        .observe({ type: "largest-contentful-paint", buffered: true });
      new PerformanceObserver((list) => {
        for (const one of list.getEntries()) {
          if (one.hadRecentInput) continue;
          window.seen.moved += one.value;
          const moved = one.sources.map(({ node, previousRect: was, currentRect: is }) =>
            `${node?.nodeName.toLowerCase()} "${(node?.textContent ?? "").trim().slice(0, 20)}" from ${box(was)} to ${box(is)}`);
          window.seen.what.push(`${one.value.toFixed(3)} at ${one.startTime | 0} ms: ${moved.join(", ")}`);
        }
      }).observe({ type: "layout-shift", buffered: true });
    });
    const came = [];
    page.on("requestfinished", (request) => came.push(request));
    await page.goto(path, { waitUntil: "networkidle" });
    const seen = await page.evaluate(() => window.seen);
    const weight = { page: 0, script: 0, all: 0 };
    for (const request of came) {
      const size = (await request.sizes()).responseBodySize / KB;
      weight.all += size;
      if (request.resourceType() === "document") weight.page += size;
      if (request.resourceType() === "script") weight.script += size;
    }
    const sizes = Object.entries(weight).map(([name, size]) => `${name} ${Math.round(size)} kB`).join(", ");
    console.log(`${path || "home"}: ${sizes}; largest at ${Math.round(seen.largest)} ms, moved ${seen.moved.toFixed(3)}: ${seen.what.join(" | ")}`);
    for (const [name, limit] of Object.entries(limits)) expect.soft(weight[name], `kB of ${name}`).toBeLessThan(limit);
    expect.soft(seen.largest, "the largest piece was seen").toBeGreaterThan(0);
    expect.soft(seen.largest, "ms until the largest piece shows").toBeLessThan(2500);
    expect.soft(seen.moved, `what moves while the page comes: ${seen.what.join(" | ")}`).toBeLessThan(0.1);
  });
}
