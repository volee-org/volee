// The copies that can go, and why the others stay.
export default {
  columns: 60,
  rows: 26,
  command: ["demo"],
  start: "refunds-api               ◉ permission",
  steps: [
    { hold: 0.8 },
    { key: "W" },
    { see: "1 can go" },
    { hold: 1.8 },
    { key: "C" },
    { see: "GOES · 1" },
    { still: true },
    { hold: 3 },
    { key: "y" },
    { see: "Removed 1 worktree" },
    { hold: 2 },
  ],
};
