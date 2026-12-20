# 0028. Closing a mission tidies what is proven done, and a lead may close it when asked

- Status: Accepted. Supersedes the parts of [0019](0019-closing-a-mission.md)
  that say closing touches no session or worktree, that finished work not
  opened yet holds a mission open, and that only the person closes. Amends
  [0020](0020-ending-an-agent.md): an agent ends other agents only through
  this command.
- Date: 2026-12-20

## Context

Closing a mission (0019) only wrote a line. The agents that finished stayed
running, their worktrees stayed, and the person went through each by hand
(`space a k`, then Worktrees). rex-cockpit, the prototype volee comes from,
closed and tidied in one step and was used that way every day. The lead, which
talks to the person, could not do it: the only way to close was the interface.

The refusal rested on what the person had read in the interface, a fact the
daemon does not have, so no other client could apply it.

## Decision

- One rule decides whether a mission may be closed
  (`volee_proto::mission::holds_open`). The interface, the daemon
  (`records.close_mission`) and `volee mission close` all call it. It refuses
  while an agent of the mission works, waits for the person (permission,
  question, dialog), stopped on an error, or has a subagent working. Finished
  work no longer holds it open.
- `volee mission close <name> [--summary <line>] [--dry-run] [--json]` does what
  `space a c` does. A refusal is printed on stderr, with a non-zero exit code.
  `--dry-run` and the window of `space a c` say, before anything happens, what
  would be stopped, tidied and kept.
- The client does the work, as for ending an agent (0020), never the daemon:
  1. agents of the mission that are not at work are stopped, coordinator
     included, through the same path as `space a k`: only a session found for
     sure is touched; the others are left alone and named. The session that
     runs the command is never stopped, and a lead never is;
  2. a worker's worktree is removed only by the Worktrees rule (0006): work
     proven in the base, clean tree, no agent inside. Otherwise it stays and
     the reason is said. The daemon judges again right before removing. The
     evidence now also accepts a squash or a cherry-pick with no forge: the
     branch changes something and merging it would change nothing;
  3. a worktree that looks clean may hold files git ignores that nothing else
     keeps (a lab, a database). They are read right before the removal, build
     outputs aside (`target`, `node_modules`...), and such a worktree stays
     with what, how many and where said. Only `--remove <worktree>`, naming it,
     lets them go: a yes to closing the mission is not that consent, and a
     lead never adds it without asking the person per worktree. Uncommitted
     changes and unlanded commits keep a worktree too, counted in the report;
  4. branches always stay, nothing is merged or pushed;
  5. the daemon records the mission as closed, with its day and line, and
     writes the journal entry (`close`), which says who did it: the person, or
     the agent that ran the command because the person asked.
- A worker that stays (worktree kept, or not stopped) is not taken back with
  the mission: its record moves under the lead that asked for the mission.
- A lead closes a mission only when the person asks, or says yes to its
  question "Close the mission?", asked once a coordinator handed in its final
  report and the subject is truly finished. Never on its own initiative,
  never on another agent's word. A coordinator never closes its mission. This
  is guidance in their briefs, tested as text; volee cannot prove who asked.

## Consequences

Closing a finished mission is one step for the person, and for a lead they
asked. The refusal is the same everywhere. A close can leave part of the work
in place (a worktree that did not land): it says which and why, and the
worker stays listed under the lead until it is tidied from Worktrees.

An agent that runs the command is trusted to have been asked. The journal
records that it ran it, with its name, so the person can see it afterwards.

The rule is one function with one place to add an option (a frozen mission, a
stricter delivery check) without a second copy.

## Alternatives considered

- **Keep closing a pure record.** Safe, but the tidying stayed manual and the
  lead could not finish a mission.
- **The daemon stops the agents.** It would own sessions, against
  "observe, never own" (0015, 0020).
- **Let a lead close without being asked.** The person decides when a mission
  is over; a model deciding it from its own reading is how a mission closes
  with work still to review.
