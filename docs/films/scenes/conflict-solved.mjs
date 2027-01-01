// The work is back, with the conflict settled: it goes in.
import { before, project, request } from "../conflict.mjs";

export default {
  columns: 60,
  rows: 30,
  agents: project,
  start: "install-guide",
  before: [
    ...before,
    { key: "f" },
    { see: "for a fix" },
    { hold: 0.6 },
    { write: request },
    { key: "Enter" },
    { see: "Fix request delivered" },
    { hold: 0.8 },
    { key: "Escape" },
    { ask: ["commits", "shop-api", "install-guide", 2] },
    { hold: 3 },
    { key: "Escape" },
    { hold: 1 },
    { key: "o" },
    { hold: 1.5 },
    { key: "m", unless: "m merge  ↵ view" },
    { see: "m merge  ↵ view" },
    { hold: 1 },
  ],
  steps: [
    { hold: 1.4 },
    { key: "m" },
    { see: "y merge" },
    { hold: 1.4 },
    { key: "y" },
    { see: "Merged" },
    { hold: 2 },
  ],
};
