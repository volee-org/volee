// The first look: the tree, then Messages, and back.
export default {
  columns: 60,
  rows: 26,
  command: ["demo"],
  start: "refunds-api               ◉ permission",
  steps: [
    { hold: 1.4 },
    { key: "Down" },
    { see: "▸ │  ╰─" },
    { hold: 0.7 },
    { key: "Down" },
    { see: "▸ ╰─ ◆ docs-fix" },
    { hold: 1 },
    { key: "M" },
    { see: "Choose with ↓ or a digit" },
    { still: true },
    { hold: 2.4 },
    { key: "Escape" },
    { see: "▸ ╰─ ◆ docs-fix" },
    { hold: 1.6 },
  ],
};
