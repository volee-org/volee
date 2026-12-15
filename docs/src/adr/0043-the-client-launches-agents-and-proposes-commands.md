# 0043. The client launches agents and proposes commands

- Status: Accepted (typing into a running session: amended by [0045](0045-a-live-view-of-an-agents-pane-in-the-terminal-interface.md))
- Date: 2026-12-14

## Context

v2 so far only observed: no code started an agent. The terminal interface of
[0042](0042-a-terminal-interface-that-is-a-client-of-the-daemon.md) is where
the person spends the day, and they want to hand out work from it: a worker,
a mission, a lead. `docs/v2/tui-framing.md` draws the dialog. A lead must be
able to do the same from its own pane.

A second need comes from the lab: a command an agent must not run by itself
(a push, a deploy) is put in front of the person, ready.

## Decision

- **The daemon never starts an agent nor types into one. The client starts
  one only when the person asks, or a lead the person started** (`+` in the
  interface, `volee launch` in a lead's or a coordinator's pane). This amends
  the "never starts an agent" rule.
- A launch opens a new tab of the multiplexer the client runs in (Rex, tmux,
  herdr), running `claude` with its task as the first prompt; without a
  multiplexer, a Claude Code background session (`claude --bg`). Nothing is
  typed into a session once it runs.
  *(Superseded in part by
  [0045](0045-a-live-view-of-an-agents-pane-in-the-terminal-interface.md):
  the keys the person types in the live view reach the session's pane.)*
- volee's hooks go with it through `--settings`, in a file in volee's state
  directory, since a new worktree has not got the repository's local
  settings. No file of the person is edited.
- The session inherits from the client only its `PATH`, `CLAUDE_CONFIG_DIR`
  and the `VOLEE_*` variables. A coordinator and a lead get their
  instructions from a file appended to the system prompt, and no editing
  tools.
- The client tells the daemon what it launched (`records.put`, taken back
  with `records.close` when the launch failed). The daemon keeps these
  records and links the snapshot from them. For what volee did not launch, an
  external agent registry can be named (`VOLEE_LAB_REGISTRY`), read only;
  there is none by default.
- A proposed command (`volee propose`) is typed at the prompt of a shell in a
  floating pane (a split in herdr) and **not** run. That pane **never takes
  the keyboard**: it opens at a moment the person does not choose, and an
  Enter meant for something else would run it. Text with a line break or a
  control character is refused.
- The session of `volee setup`, and no other, runs `volee propose` and
  `volee setup --detect --json` without Claude Code asking: two rules given to
  it with `--allowedTools`, nothing written in a settings file. One reads and
  the other only types, so the person's Enter is the agreement. Any other
  command still asks, also one chained to these (added on 2026-12-15, decided
  without Jeff).
- An adapter closes only the panes it opened, and checks that the pane still
  holds the same shell.

## Consequences

volee now acts in the person's terminal, so each adapter is something that
can be wrong there; each was tried on a server of its own
(`docs/v2/tui-stage4-trial.md`). The client that launches must stay alive for
a few seconds only. A record outlives its session: an ended agent keeps its
role. A repository Claude Code was never trusted in still asks in the new
tab, and only the person answers.

The person has to go to a proposal to press Enter: one step more than in the
lab, in exchange for never running it by accident.

## Alternatives considered

- **The daemon launches**: it does not know which multiplexer and session the
  person is in, and it would then own agents, which v2 dropped.
- **Always background sessions**: no terminal to look at without attaching,
  and nothing lands where the person works.
- **Give the proposal the focus**, as the lab does: tried in herdr, the view
  jumped to the agent's tab and keys meant for the interface ran the command.
