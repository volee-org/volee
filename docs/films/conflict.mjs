// What the two films of the conflict share: one agent and somebody else change the same line.
const readme = (line) => `# shop-api\n\nThe orders of the shop.\n\n## Install\n\n${line}\n`;

const test = `const assert = require("node:assert");\nconst { test } = require("node:test");\n\ntest("an order has a total", () => assert.equal(2 + 3, 5));\n`;

export const project = [
  ["project", "shop-api", { "README.md": readme("Run `npm install`."), "package.json": `${JSON.stringify({ name: "shop-api", scripts: { start: "node server.js", test: "node --test" } }, null, 2)}\n`, "test/shop.test.js": test }],
  ["worker", "shop-api", "install-guide", "Say in the README how to start. Replace the line \"Run `npm install`.\" by \"Run `npm install`, then `npm start`.\" Commit it with the message \"docs: say how to start\". Nothing else."],
  ["commits", "shop-api", "install-guide", 1],
  ["commit", "shop-api", { "README.md": readme("Run `pnpm install`.") }, "docs: move to pnpm"],
];

export const request = "Merge main into your branch, settle the conflict, run the tests, then commit.";

/** The work of that agent, open. */
export const before = [
  { hold: 1 },
  { key: "o" },
  { hold: 1.5 },
  // `o` opens the work, or what came of the action when the agent said it: `m` then opens the work.
  { key: "m", unless: "m merge  ↵ view" },
  { see: "m merge  ↵ view" },
  { hold: 1 },
];
