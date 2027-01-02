// The main branch moved on the same line: volee refuses, and the agent is asked to settle it.
import { before, project, request } from "../conflict.mjs";

export default {
  columns: 60,
  rows: 30,
  agents: project,
  start: "install-guide",
  before,
  steps: [
    { hold: 1.2 },
    { key: "m" },
    { see: "press m again" },
    { hold: 1.2 },
    { key: "m" },
    { see: "y merge" },
    { hold: 1.2 },
    { key: "y" },
    { see: "Not merged, nothing changed" },
    { still: true },
    { hold: 2.4 },
    { key: "Escape" },
    { hold: 0.8 },
    { key: "f" },
    { see: "for a fix" },
    { hold: 0.6 },
    { write: request },
    { hold: 0.6 },
    { key: "Enter" },
    { see: "Fix request delivered" },
    { hold: 1.6 },
  ],
};
