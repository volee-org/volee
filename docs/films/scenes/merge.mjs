// The work is open: m asks, y merges.
export default {
  columns: 60,
  rows: 26,
  command: ["demo"],
  start: "refunds-api               ◉ permission",
  before: [
    { key: "Down" },
    { see: "▸ │  ╰─" },
    { key: "Down" },
    { see: "▸ ╰─ ◆ docs-fix" },
    { key: "o" },
    { see: "Fix the dead links of the guide" },
    { hold: 0.5 },
    { key: "m" },
    { see: "m merge  ↵ view" },
    { hold: 0.8 },
  ],
  steps: [
    { hold: 1.4 },
    { key: "m" },
    { see: "y merge" },
    { still: true },
    { hold: 2.2 },
    { key: "y" },
    { see: "Merged docs-fix into main." },
    { hold: 2 },
  ],
};
