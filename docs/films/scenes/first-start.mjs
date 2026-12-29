// The first start: an AI proposes the projects, and the person decides.
const project = (name, does) => ["project", name, { "README.md": `# ${name}\n\n${does}\n`, "CLAUDE.md": `# ${name}\n\n${does}\n` }, false];

export default {
  columns: 60,
  rows: 30,
  agents: [
    project("shop-api", "The orders and the payments of the shop."),
    project("shop-web", "The pages of the shop."),
    project("shop-docs", "The help of the shop, for its customers."),
    project("old-test", "A copy of shop-web to try a color. Not used any more."),
    ["starts_in", "volee-start"],
  ],
  start: "welcome to volee",
  before: [
    { hold: 3 },
    { key: "Enter" },
    { see: "the colors of volee" },
    { hold: 1 },
    { key: "Enter" },
    { see: "your choices" },
    { hold: 1 },
    { key: "Enter" },
    { hold: 1 },
    { key: "y" },
    { see: "choose your AI" },
    { ask: ["quiet"] },
    { hold: 1.5 },
  ],
  steps: [
    { hold: 1.5 },
    { key: "Enter" },
    { hold: 12 },
    { ask: ["proposed"] },
    { hold: 2 },
    { key: "C-q" },
    { hold: 1 },
    { key: "C-q" },
    { hold: 3 },
    { key: "Enter" },
    { hold: 2 },
  ],
};
