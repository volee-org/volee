# 0042. A terminal interface that is a client of the daemon

- Status: Accepted (reading a screen and typing: amended by [0045](0045-a-live-view-of-an-agents-pane-in-the-terminal-interface.md))
- Date: 2026-12-14

## Context

The web page of [0036](0036-the-web-interface-is-a-svelte-app-the-daemon-embeds.md)
was the only interface of v2. The person who uses volee all day lives in a
terminal and wants one that is very light. `docs/v2/tui-framing.md` frames it
and draws its screens.

## Decision

- `volee` with no subcommand opens a terminal interface (`volee-tui`, ratatui).
  It is a client: it holds no agent's terminal, reads no screen and types into
  no agent ([0008](0008-multiplexers-are-optional.md) and the v2 framing stay).
  *(Superseded in part by [0045](0045-a-live-view-of-an-agents-pane-in-the-terminal-interface.md): the live view reads one pane and relays keys to it while it is open.)*
- It reads one snapshot of everything over the daemon's socket
  (`ui.subscribe`: the snapshot, then a new one on each change), so that it
  computes nothing the daemon already knows and writes to the terminal only
  when something changed.
- Going to an agent is the client's job, through an adapter per multiplexer
  (`volee-mux`): the client knows where the person is. The daemon only says
  what it knows of the agent's terminal (`agents.panes`), from the variables
  the `SessionStart` hook command sends and from the process id.
- The lead and mission links are read, read only, from the registry of
  rex-cockpit until volee launches agents itself.
- The web page stays as it is while the terminal interface is built.

## Consequences

The terminal interface and the web page show the same daemon. A multiplexer
volee has no adapter for is not an error: the interface says where the agent
is. The registry of another program is a dependency that has to go when volee
keeps its own records.
