// A correction is asked for from To review, on the line of the work.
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
    { hold: 1.2 },
    { key: "f" },
    { see: "ask docs-fix for a fix" },
    { hold: 0.8 },
    { write: "Say which page the link is on" },
    { still: true },
    { hold: 1 },
    { key: "Enter" },
    { see: "Sent to docs-fix." },
    { hold: 2 },
  ],
};
