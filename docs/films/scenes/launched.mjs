// What an agent launched: what failed first, then what runs, and what a command writes.
export default {
  columns: 60,
  rows: 26,
  command: ["demo"],
  start: "M Messages 2",
  steps: [
    { hold: 1.4 },
    { key: "O" },
    { see: "launched by refunds-api" },
    { still: true },
    { hold: 3.4 },
    { key: "Tab" },
    { see: "2 of 5" },
    { hold: 2.6 },
    { key: "Escape" },
    { see: "DEMO   M Messages" },
    { hold: 1.2 },
  ],
};
