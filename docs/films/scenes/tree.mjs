// Who works for whom: a worker, its coordinator, the lead, and back down.
export default {
  columns: 60,
  rows: 22,
  command: ["demo"],
  start: "M Messages 2",
  steps: [
    { hold: 1.6 },
    { key: "Up" },
    { see: "┏━ ▣ refunds" },
    { hold: 1.4 },
    { key: "Up" },
    { see: "o detail" },
    { still: true },
    { hold: 1.6 },
    { key: "Down" },
    { see: "┏━ ▣ refunds" },
    { hold: 1 },
    { key: "Down" },
    { see: "┏━ refun" },
    { hold: 1.6 },
  ],
};
