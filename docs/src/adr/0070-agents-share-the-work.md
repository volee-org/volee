# 0070. Agents work at the same time, in small deliveries, unless the person says otherwise

- Status: Accepted. Completes [0061](0061-all-work-is-a-mission.md) (a mission is a list of
  actions) and [0050](0050-one-branch-per-mission.md) (one branch per mission).
- Date: 2026-12-28

## Context

A lead was told that a mission is "a list of actions that an agent does one after the
other". That is true of one agent. Read as the way to work, it puts in a line what
could be done at the same time, and ends in one big delivery that everybody waits for.
Nothing in what a lead or a coordinator reads said otherwise, and the limit of three
agents at once was told to the lead only.

## Decision

1. **What the person said about how to work comes first**, and goes in the tasks that are
   given: an agent does not see the conversation it comes from.
2. **Without it, the work is cut first** into parts that do not block each other, and those
   that are ready start together. A part that needs another one says which and starts when
   that one is delivered. One part stays one part. Each agent is started by a plain command
   of its own, several in the same response: played with a real coordinator, the auto mode of
   Claude Code refused a script that started three, and nobody was.
3. **Deliveries are small**, each as soon as it stands on its own. Checks run at the same
   time when they do not hinder each other; what takes the whole machine is reserved, short
   and announced. When an agent waits, what holds it is lifted first.
4. **Two limits stay**: never more than three agents at once without the person's yes, now
   told to a coordinator too, and one owner at a time for a file that several need.
5. **One text says it** (`volee-tui`, `launch/together.rs`), in the brief of a lead and in
   the brief of a coordinator. A worker reads one sentence: deliver in small parts, and tell
   the agent above when a part of the task could go to another one.

## Consequences

- An objective made of independent parts takes the time of its longest part, and uses the
  quota faster.
- These are instructions. The daemon neither counts the agents nor refuses a fourth one, and each
  reader counts those it launched: a lead with two coordinators may have more than three
  workers under it.
- An agent that runs already keeps the brief it was started with.

## Alternatives considered

- **A setting for the number of agents.** What matters is where the work can be cut, which
  no number says. It can come later, with a limit the daemon keeps.
- **A text for each role.** They would drift apart: the limit of three was already in one only.
- **Let volee cut the work.** It observes and carries. It does not read an objective.
