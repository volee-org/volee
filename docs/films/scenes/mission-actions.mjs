// What a mission has to do: one action done, three proposed.
export default {
  columns: 60,
  rows: 24,
  command: ["demo"],
  start: "refunds-api               ◉ permission",
  before: [
    { key: "/" },
    { hold: 0.5 },
    { write: "slow-cart" },
    { see: "« slow-cart" },
    { key: "Enter" },
    { see: "▸ ◆ slow-cart" },
    { hold: 0.5 },
  ],
  steps: [
    { hold: 1.4 },
    { key: "+" },
    { see: "Find why the cart is slow" },
    { still: true },
    { hold: 3.4 },
    { key: "-" },
    { see: "▸ ◆ slow-cart" },
    { hold: 1.2 },
  ],
};
