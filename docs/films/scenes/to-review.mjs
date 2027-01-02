// Finished work has a window of its own: one line each, and what the work is in three parts.
export default {
  columns: 60,
  rows: 34,
  command: ["demo"],
  start: "M Messages 2",
  steps: [
    { hold: 1.2 },
    { key: "R" },
    { see: "TO KNOW" },
    { still: true },
    { hold: 3.6 },
    { hold: 1.4 },
    { key: "Escape" },
    { see: "DEMO   M Messages" },
    { hold: 1.2 },
  ],
};
