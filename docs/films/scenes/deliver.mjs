// A small mission with two agents: each delivers its part, and the actions of the mission are done.
const readme = "# shop-api\n\nThe orders of the shop.\n\n## Install\n\nRun `npm install`.\n";
const test = `const assert = require("node:assert");\nconst { test } = require("node:test");\n\ntest("an order has a total", () => assert.equal(2 + 3, 5));\n`;

export default {
  columns: 60,
  rows: 30,
  note: "Two real agents, on the haiku model, in the auto mode of Claude Code. The home of the trial allowed in advance: Edit, Write, Read, and the commands cd, git, grep, cat, head, tail, ls, volee, echo, printf, pwd, npm, node, wc, od, sed, sort, true, test. Without the last eleven, the auto mode refused the rebase volee asks for, two runs out of four, and the agent asked the person instead of delivering.",
  agents: [
    ["project", "shop-api", { "README.md": readme, "package.json": `${JSON.stringify({ name: "shop-api", scripts: { start: "node server.js", test: "node --test" } }, null, 2)}\n`, "test/shop.test.js": test }],
    ["worker", "shop-api", "start-guide", "Add one line at the end of README.md: \"Run `npm start` to start.\" Commit it with the message \"docs: say how to start\". Nothing else."],
    ["worker", "shop-api", "price-test", "Add one test at the end of test/shop.test.js, named \"a price is multiplied\", that checks 2 * 3 equals 6. Run npm test. Commit it with the message \"test: multiply a price\". Nothing else.", "start-guide"],
  ],
  start: "start-guide",
  before: [
    { hold: 1 },
    // The card of the mission is the one volee opens on, or the first one above.
    { key: "Up", unless: "┏━ ▣ start-guide" },
    { hold: 0.4 },
    { key: "Up", unless: "┏━ ▣ start-guide" },
    { hold: 0.4 },
    { key: "Up", unless: "┏━ ▣ start-guide" },
    { hold: 0.4 },
    { see: "┏━ ▣ start-guide" },
  ],
  steps: [
    { hold: 1.5 },
    { key: "+" },
    { hold: 2.5 },
    { ask: ["delivered", "shop-api", "start-guide", 2, "start-guide", "price-test"], out: true },
    { hold: 3 },
    { key: "-" },
    { hold: 1.5 },
  ],
};
