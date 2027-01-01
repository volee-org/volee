// An agent asks a question, and the person chooses an answer.
export default {
  columns: 60,
  rows: 26,
  command: ["demo"],
  start: "refunds-api               ◉ permission",
  before: [
    { key: "M" },
    { see: "Choose with ↓ or a digit" },
    { hold: 0.8 },
  ],
  steps: [
    { hold: 0.8 },
    { key: "n" },
    { see: "Which search index" },
    { see: "Choose with ↓ or a digit" },
    { hold: 1.8 },
    { key: "2" },
    { see: "↵ Send" },
    { still: true },
    { hold: 1.2 },
    { key: "Enter" },
    { see: "leaves in 5 s" },
    { hold: 1.4 },
    { cut: "It arrived." },
    { hold: 1.8 },
  ],
};
