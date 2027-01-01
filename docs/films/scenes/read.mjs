// Merge it, in Messages, only opens the work.
export default {
  columns: 60,
  rows: 26,
  command: ["demo"],
  start: "refunds-api               ◉ permission",
  before: [
    { key: "M" },
    { see: "Choose with ↓ or a digit" },
    { hold: 0.8 },
    { key: "n" },
    { see: "Which search index" },
    { hold: 0.8 },
    { key: "n" },
    { see: "has finished" },
    { see: "Choose with ↓ or a digit" },
    { hold: 0.8 },
  ],
  steps: [
    { hold: 1.4 },
    { key: "1" },
    { see: "Its work opens first" },
    { hold: 1.8 },
    { key: "Enter" },
    { see: "RISK LOW" },
    { still: true },
    { hold: 3 },
  ],
};
