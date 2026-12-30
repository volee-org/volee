# 0020. The person ends an agent from the interface

- Status: Accepted. Amended by [0050](0050-one-branch-per-mission.md): ending a worker
  of a mission that delivered everything removes its worktree too. Amended by
  [0067](0067-the-settings-of-one-agent.md): to change the settings of an agent, the
  daemon stops it and starts it again, and `claude rm` is used on a session without `-w`
  Amended by [0079](0079-volee-looks-after-good-practice.md), 5.14: where the person set
  `close_finished` apart to `look_after`, closing a finished mission stops its agents
  that rest without a confirmation each time, by the same client and the same means
- Date: 2026-12-15

## Context

Removing a worktree needs its agent ended
([0006](0006-delivery-evidence.md)). By hand that is going to each tab, typing
`/exit` and answering whether to keep or remove the worktree, where removing
also deletes the branch.

Measured with Claude Code 2.1.347: on `SIGTERM` a session started with `-w`
quits within a second, asks nothing, and keeps its worktree and branch. It
also leaves its `git worktree lock`, whose reason names its process.

## Decision

- `X` ends the selected agent, after a confirmation that says what happens.
  The client does it, never the daemon. There is no command for it: a lead
  does not end agents.
- A session in a pane is told to quit with `SIGTERM`, sent to the process
  Claude Code gives for it, read again after the confirmation. Nothing is
  typed.
- A background session is stopped with `claude stop`, which keeps its
  conversation. `claude rm`, which deletes, is never used.
- Only a session identified for sure can be ended: a pane found by its
  variables or process, or a background session.
- Once the process is gone, the lock it left is taken off, only when its
  reason names that process.
- One case needs no confirmation each time (ADR 0079, 5.14): the person chose that
  volee closes finished missions (`close_finished` set apart to `look_after`, never a
  default). The close, still run by the client, then stops the agents of that mission
  that rest: of that mission and of no other, never a lead, with nothing running, no
  question, no wait and no message they did not read. The means do not change, the
  conversation stays, the Journal says it, and one agent that does not fit means that
  nobody is stopped.

## Consequences

A turn in progress stops where it was, and the confirmation says so. What the
session did is on disk: its transcript, its worktree and its branch. A
worktree with no change stays too; the person removes it from Worktrees.

This rests on how Claude Code answers a signal, which nothing documents: a
release of it could change that, and only a real trial would show it.

## Alternatives considered

- **Type `/exit` and answer.** Reads and types a screen outside the live view,
  and breaks at the first change of the dialog.
- **Close the pane.** It may hold the person's shell, and volee closes only
  the panes it opened.
