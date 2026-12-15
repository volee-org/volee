# 0014. The interface is a terminal interface, a client of the daemon

- Status: Accepted
- Date: 2026-12-14

## Context

The people who run coding agents all day live in a terminal, and want an
interface that is light there.

## Decision

- `volee` with no subcommand opens a terminal interface (`volee-tui`,
  ratatui).
- It is a client: it holds no agent's terminal. It reads one snapshot of
  everything over the daemon's socket and a new one on each change, so it
  computes nothing the daemon knows and draws only when something changed.
- Going to an agent is the client's job, through the adapters of
  [0004](0004-multiplexers-are-optional.md), because the client knows where
  the person is.
- Reading an agent's screen and typing into it is a matter of its own
  ([0017](0017-live-view.md)).

## Consequences

One interface, in the place the work happens. A multiplexer volee has no
adapter for is not an error: the interface says where the agent is.

## Alternatives considered

- **A graphical interface.** Moves the person out of the terminal where their
  agents are, and adds a second toolchain to the project.
