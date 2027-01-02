// What birds.mjs takes. `by` is a name written under a bird: a picture ends right above it, and `right`
// and `up` move it from there, in points. No picture has a letter in it: it would not be read at this size.
// `frames` is a loop of so many pictures, at least and at most; `once` is all that happens in `seconds`.
const window = { columns: 280, rows: 80 };
const state = (take) => ({ take, by: "refunds-api", width: 90, height: 48, right: 2, frames: [20, 40] });
const small = { width: 48, height: 36 };
const nest = { width: 48, height: 28, right: 8 };
// A new home is asked two things once, since 0.34.0: what volee does by itself, and the language of the AI.
// Escape answers neither, and the birds come after.
const asked = [{ see: "good practice" }, { key: "Escape" }, { see: "The language of the AI" }, { key: "Escape" }, { hold: 1 }];

export default [
  {
    // One worker, from one state to the next.
    ...window,
    steps: [
      { ask: ["comes", "lead", "lead"] },
      { ask: ["comes", "refunds", "mission", "refunds", "lead"] },
      { ask: ["comes", "refunds-api", "worker", "refunds", "refunds"] },
      { ask: ["comes", "search-spike", "own"] },
      { hold: 2 }, ...asked, { key: "b" }, { hold: 5 },
      state("resting"),
      { ask: ["commits", "refunds-api", "6"] }, { ask: ["works", "refunds-api"] }, { hold: 6 },
      // The twig in the beak is what tells this state: the still picture has it.
      { ...state("working"), still: "rare" },
      { ask: ["asks", "refunds-api", "make migrate"] }, { hold: 2 },
      // Somebody else asks after it: the bubble with the words of the question goes over there.
      { ask: ["asks", "search-spike", "make index"] }, { hold: 4 },
      state("waiting"),
      // The limit of the quota holds it: it did not fail and does not sleep, and nothing is asked of the
      // person. It sits awake, as one whose session said nothing yet, or that asked the agent above it.
      { ask: ["fails", "refunds-api", "rate_limit"] }, { hold: 4 },
      state("awake"),
      { ask: ["works", "refunds-api"] }, { hold: 1 }, { ask: ["fails", "refunds-api"] }, { hold: 4 },
      // The `!` above it comes and goes: the still picture has it.
      { ...state("blocked"), still: "rare" },
      { ask: ["works", "refunds-api"] }, { hold: 1 }, { ask: ["rests", "refunds-api"] }, { hold: 6 },
      state("to-read"),
      { ask: ["merged", "refunds-api"] }, { hold: 14 },
      state("merged"),
    ],
  },
  {
    // What an agent launched, in its nest.
    ...window,
    steps: [
      { ask: ["comes", "lead", "lead"] },
      { ask: ["comes", "refunds", "mission", "refunds", "lead"] },
      ...["refunds-api", "refunds-web"].flatMap((name) => [
        { ask: ["comes", name, "worker", "refunds", "refunds"] },
        { ask: ["commits", name, "6"] }, { ask: ["works", name] },
      ]),
      { hold: 2 }, ...asked, { key: "b" }, { hold: 4 },
      { ask: ["launches", "refunds-api", "one"] }, { hold: 3 },
      { take: "little-running", by: "refunds-api", ...nest },
      { ask: ["lands", "refunds-api", "one"] }, { hold: 1 },
      { take: "little-ended", by: "refunds-api", ...nest },
      { ask: ["runs", "refunds-web", "make check"] }, { hold: 1 },
      { ask: ["breaks", "refunds-web", "make check"] }, { hold: 2 },
      { take: "little-failed", by: "refunds-web", ...nest },
    ],
  },
  {
    // The roles, all in one screen: their sizes can be compared.
    ...window, demo: true,
    steps: [
      { see: "refunds-api" }, { key: "b" }, { hold: 4 },
      { take: "lead", by: "lead", ...small, height: 44 },
      { take: "coordinator", by: "refunds", ...small },
      { take: "worker", by: "refunds-web", ...small, height: 28, right: -12 },
      { take: "alone", by: "slow-cart", ...small, height: 32 },
    ],
  },
  {
    // The tree. volee writes no name under a bird whose name has neither a letter nor a digit.
    ...window,
    steps: [
      { ask: ["comes", "lead", "lead"] },
      { ask: ["comes", "_", "mission", "_", "lead"] },
      { ask: ["comes", "__", "worker", "_", "_"] },
      { ask: ["comes", "___", "worker", "_", "_"] },
      { ask: ["comes", "____", "own"] },
      { ask: ["comes", "_____", "own"] },
      { ask: ["commits", "__", "6"] }, { ask: ["commits", "___", "6"] },
      { ask: ["works", "_"] }, { ask: ["works", "__"] }, { ask: ["works", "___"] },
      { hold: 2 }, ...asked, { key: "b" }, { hold: 6 },
      { take: "branch-ribbon", by: "lead", width: 120, height: 72, right: 52, up: -98 },
      { take: "branch-plain", by: "lead", width: 96, height: 72, right: -58, up: -34 },
      { ask: ["merged", "__"] }, { ask: ["merged", "___"] },
      { ask: ["rests", "_"] }, { ask: ["rests", "__"] }, { ask: ["rests", "___"] }, { hold: 14 },
      { ask: ["closes", "_", "_", "__", "___"] }, { hold: 2 },
      { take: "leaving", by: "lead", width: 120, height: 72, right: 64, up: -50, once: true, frames: true, seconds: 4.8, still: 24 },
      { hold: 5 },
      { take: "cut", by: "lead", ...small, right: -4, up: -108 },
    ],
  },
  {
    // A message, in the film of the demo.
    ...window, demo: true,
    steps: [
      { see: "refunds-api" }, { key: "b" }, { hold: 2 }, { key: "r" },
      { clock: "02:20" }, { hold: 1.2 },
      { take: "letter", by: "lead", ...small, right: -31, once: true, frames: true, seconds: 1.8, still: 4 },
    ],
  },
];
