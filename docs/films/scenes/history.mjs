// The closed missions: one line each, and all that was kept of one.
export default {
  columns: 60,
  rows: 22,
  command: ["demo"],
  start: "M Messages 2",
  steps: [
    { hold: 1 },
    { key: "H" },
    { see: "closed missions" },
    { hold: 2.6 },
    { key: "Down" },
    { see: "▸ 6 days ago" },
    { hold: 2 },
    { key: "Enter" },
    { see: "WHERE TO READ IT" },
    { still: true },
    { hold: 3.4 },
    { key: "Escape" },
    { see: "closed missions" },
    { hold: 1.2 },
  ],
};
