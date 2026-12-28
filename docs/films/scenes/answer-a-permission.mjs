// An agent asks for a permission, and the person answers it from Messages.
export default {
  columns: 60,
  rows: 26,
  command: ["demo"],
  start: "refunds-api               ◉ permission",
  // The README shows it too.
  gif: true,
  steps: [
    { hold: 1.6 },
    { key: "M" },
    { see: "asks you a permission" },
    // Until volee takes a digit, it says that the request just came.
    { see: "Choose with ↓ or a digit" },
    { hold: 0.8 },
    { key: "1" },
    { see: "↵ Send" },
    { still: true },
    { hold: 1.2 },
    { key: "Enter" },
    { see: "leaves in 5 s" },
    { hold: 1.4 },
    // The five seconds that are left to take the answer back.
    { cut: "It arrived." },
    { hold: 1.8 },
  ],
};
