# 0004. Multiplexers are optional adapters

- Status: Accepted
- Date: 2026-11-06

## Context

People run their agents in Rex, tmux, herdr, other multiplexers or plain
terminal tabs. volee has to show an agent and take the person to it, without
requiring any multiplexer.

## Decision

- An adapter per multiplexer (`volee-mux`) finds the pane of a session, shows
  it, opens a tab for a launch and a floating pane for a proposed command, and
  closes only the panes it opened. There are adapters for Rex, tmux, tuios and herdr.
- The client uses them, never the daemon: it knows where the person is. The
  daemon only says what it knows of an agent's terminal, from the variables
  the `SessionStart` hook sends and from the process id.
- A pane is found for sure (by those variables, or by the process) or guessed
  from its directory, and the difference is kept: what reads or types takes
  only a pane found for sure.
- Without an adapter the agent is still listed with its state, and launches
  use Claude Code's background sessions.

## Consequences

volee works in a plain terminal; people with a multiplexer get more
shortcuts. Each adapter is a handful of commands, and each is something that
can be wrong in the person's terminal, so each is tried on a server of its
own.

## Alternatives considered

- **Build on one multiplexer.** Excludes most people and brings back an
  identity made of panes.
