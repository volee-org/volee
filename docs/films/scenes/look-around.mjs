// The first look: the tree of cards, then Messages, and back.
export default {
  columns: 60,
  rows: 26,
  command: ["demo"],
  start: "M Messages 2",
  steps: [
    { hold: 1.6 },
    { key: "Up" },
    { see: "┏━ ▣ refunds" },
    { hold: 1.2 },
    { key: "Down" },
    { see: "┏━ refun" },
    { hold: 1.2 },
    { key: "M" },
    { see: "Choose with ↓ or a digit" },
    { still: true },
    { hold: 2.4 },
    { key: "Escape" },
    { see: "DEMO   M Messages" },
    { hold: 1.6 },
  ],
};
