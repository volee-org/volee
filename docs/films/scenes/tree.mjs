// Who works for whom: a worker, its coordinator, the lead, and back down.
export default {
  columns: 60,
  rows: 19,
  command: ["demo"],
  start: "refunds-api               ◉ permission",
  steps: [
    { hold: 1.6 },
    { key: "Up" },
    { see: "▸ ├─ ◆ refunds" },
    { hold: 1.4 },
    { key: "Up" },
    { see: "▸ ◆ lead" },
    { still: true },
    { hold: 1.6 },
    { key: "Down" },
    { see: "▸ ├─ ◆ refunds" },
    { hold: 1 },
    { key: "Down" },
    { see: "▸ │  ├─ ● refunds-api" },
    { hold: 1.6 },
  ],
};
