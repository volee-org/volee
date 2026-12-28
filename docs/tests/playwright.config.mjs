// The site in three browsers, at the size of a computer and of a phone.
// It is served as it is built, by a server that answers as GitHub Pages does.
import { defineConfig } from "@playwright/test";

// Two checkouts on one computer can be tried at once: give each its port.
const PORT = Number(process.env.VOLEE_SITE_PORT ?? 4329);
const computer = { viewport: { width: 1280, height: 800 } };
const phone = { viewport: { width: 390, height: 844 }, hasTouch: true };

export default defineConfig({
  testDir: ".",
  outputDir: "../node_modules/.cache/playwright",
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  // A test that passes the second time is a test to look at, not a pass.
  retries: 0,
  // On a computer somebody works on, half of it at most.
  workers: process.env.CI ? undefined : "40%",
  timeout: 60_000,
  reporter: process.env.CI ? [["list"], ["github"]] : [["list"]],
  use: { baseURL: `http://127.0.0.1:${PORT}/volee/`, screenshot: "only-on-failure", trace: "retain-on-failure" },
  webServer: {
    command: "node ../scripts/check-site.mjs",
    env: { PORT: String(PORT) },
    url: `http://127.0.0.1:${PORT}/volee/`,
    reuseExistingServer: false,
  },
  projects: ["chromium", "firefox", "webkit"].flatMap((browserName) => [
    { name: `${browserName}-computer`, use: { browserName, ...computer } },
    { name: `${browserName}-phone`, use: { browserName, ...phone } },
  ]),
});
