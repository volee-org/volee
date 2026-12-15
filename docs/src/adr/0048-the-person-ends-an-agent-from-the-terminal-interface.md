# 0048. The person ends an agent from the terminal interface

- Status: Accepted (amends [0043](0043-the-client-launches-agents-and-proposes-commands.md))
- Date: 2026-12-15

## Context

volee could start an agent and not end one. Tidying a worktree takes its agent
ended ([0011](0011-safety-and-delivery-evidence.md)), so a new user had to go
to each tab, type `/exit` and answer Claude Code's "Keep or Remove worktree",
where "Remove" deletes the branch too, which volee never does.

Measured with Claude Code 2.1.347 on sessions started with `-w`, with and
without a commit of their own: on `SIGTERM` (and on `SIGHUP` or `SIGINT`) the
process quits within a second, asks nothing, and keeps the worktree and the
branch. It also keeps its `git worktree lock`, whose reason names its process.

## Decision

- `X` in the terminal interface ends the selected agent, after a confirmation
  that says what happens. The client does it, never the daemon, and only when
  the person asks. There is no command for it: a lead does not end agents.
- A session in a multiplexer pane is told to quit with `SIGTERM`, sent to the
  process `claude agents --json` gives for that session, read again after the
  confirmation. Nothing is typed into any pane.
- A background session is stopped with `claude stop`, which keeps its
  conversation. `claude rm`, which deletes, is never used.
- It is offered only for a session identified for sure: a pane found by the
  variables of the session or by its process
  ([0045](0045-a-live-view-of-an-agents-pane-in-the-terminal-interface.md)),
  or a background session. A pane guessed from its directory, or none, is
  refused with the reason.
- Once the process is gone, the lock Claude Code left is taken off, only when
  its reason names that process. The worktree and the branch are never touched
  otherwise.

## Consequences

A turn in progress stops where it was, and the confirmation says so. What the
session did is on disk: its transcript (`claude --resume` takes it up again),
its worktree and its branch. The worktree of an ended session, unlocked, can
then be removed from Worktrees with the usual proof.

A worktree with no change at all stays too, where `/exit` would have removed
it with its branch: the person removes it from Worktrees, or by hand.

A session in a plain terminal, outside any multiplexer volee knows, is ended
where it runs.

This rests on how Claude Code answers a signal, which no documentation
promises; a release of Claude Code could change it, and only a real trial
would show it.

## Alternatives considered

- **Type `/exit` into the pane and answer "Keep".** It reads and types a
  screen outside the live view, breaks on the first change of Claude Code's
  dialog, and a wrong pane gets the words.
- **Close the pane or the tab.** It may hold the person's shell, and volee
  closes only the panes it opened.
