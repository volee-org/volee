// Talk to an agent that rests: open it, write, read its answer, come back.
import { project } from "../conflict.mjs";

export default {
  columns: 60,
  rows: 30,
  // The agent of the conflict, before anybody else changed the line.
  agents: project.slice(0, 3),
  start: "install-guide",
  before: [{ hold: 1.5 }],
  steps: [
    { hold: 1.2 },
    { key: "Enter" },
    { see: "i write" },
    { hold: 1 },
    { key: "i" },
    { see: "INSERT" },
    { hold: 0.6 },
    { write: "Which file did you change?" },
    { hold: 0.5 },
    { key: "Enter" },
    { ask: ["answers", "install-guide"], out: true },
    { hold: 3 },
    // Once leaves the writing, once more closes the agent.
    { key: "C-q" },
    { hold: 0.8 },
    { key: "C-q" },
    { see: " VOLEE " },
    { hold: 1.5 },
  ],
};
