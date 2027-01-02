// The oak with every bird. It is a picture, with nothing to read in it: it may be wider than a phone.
export default {
  picture: true,
  columns: 160,
  rows: 48,
  command: ["demo"],
  start: "refunds-api",
  before: [{ hold: 1 }, { key: "b" }, { hold: 3 }],
  steps: [{ hold: 8 }],
};
