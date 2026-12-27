# 0045. volee lists what is wrong by itself, when asked

- Status: Accepted. [0065](0065-an-agent-never-waits-in-silence.md) adds a fifth kind,
  `not-asked`.
- Date: 2026-12-24

## Context

The failures of the last weeks were all found by a person who wondered why
nothing moved: an agent that ended and nobody heard, a message that never
arrived, a question nobody saw, an agent shown at work that had stopped. volee had
what it takes to see each of them, in four different places.

## Decision

- **`volee anomalies`** lists them, and `--json` gives the same to an agent that
  repairs, with a stable `id`, the session and the mission.
- **Four kinds**, each from facts volee already has:

  | Kind | What it is |
  | --- | --- |
  | `no-report` | An agent under another stopped, or ended its turn 15 minutes ago, and no report was made about it since it was last given something to do |
  | `not-delivered` | In the last three days, a message Claude Code did not send, a report or a role that did not arrive; or a report that has waited an hour |
  | `unanswered` | A question or a permission that has waited ten minutes, in volee or in the agent's own terminal |
  | `contradiction` | Listed as working or waiting with no process; listed as working five minutes after its turn ended, with nothing running; waiting, with no hook received |

- **Looked for when asked, never stored.** An anomaly that is over is not in the list any more. No
  notification, no sound.
- **Nothing is repaired.** The list says what is wrong; who reads it decides.
- **What is only not proved is not listed.** A message volee cannot say was read
  ([ADR 0044](0044-the-messages-between-agents.md)) is no anomaly.

## Consequences

- The delays are constants: long enough that a normal turn is never in the list. A person who
  leaves a question for the night finds it there in the morning.
- An agent the person ended through volee is not listed, nor what ended before volee
  made reports, nor anything about reports when they are turned off.
- Finding something is not an error: the command exits with 0.

## Alternatives considered

- **A screen, or a line in For you.** Later, if the list proves right in use.
- **Record them in the journal.** The journal says what was done, not what may be wrong.
- **Repair at once.** A wrong guess would wake or end an agent at work.
