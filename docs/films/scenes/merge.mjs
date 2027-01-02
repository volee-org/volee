// From To review: m opens the work, m again asks, y merges.
export default {
  columns: 60,
  rows: 26,
  command: ["demo"],
  start: "M Messages 2",
  before: [
    { key: "R" },
    { see: "ASKED" },
    { hold: 0.8 },
  ],
  steps: [
    { hold: 1.4 },
    { key: "m" },
    { see: "press m again" },
    { hold: 1.8 },
    { key: "m" },
    { see: "y merge" },
    { still: true },
    { hold: 2.2 },
    { key: "y" },
    { see: "Merged docs-fix into main." },
    { hold: 2 },
  ],
};
