# 0002. One daemon holds the state, its clients only show it

- Status: Accepted
- Date: 2026-11-06

## Context

Several programs need the same view of the agents of a machine: the terminal
interface, the command line, the MCP server an agent starts, and the hooks
Claude Code calls many times per turn. Each of them joining a state file with
live data on its own gives as many answers as there are readers.

## Decision

- One daemon (`volee daemon`) owns all state. A client starts it when none
  answers; `volee daemon install` can start it at login. It holds a lock until
  its process is gone, not only until it stops listening: work that cannot be
  cut, such as a merge, may still write. The next one waits for that lock.
- Clients speak JSON-RPC 2.0, one object per line, on a Unix socket only the
  person can open. They subscribe to a snapshot and receive a new one on each
  change; nobody polls the daemon.
- Claude Code's hooks reach it over HTTP on `127.0.0.1`, with a token kept in
  volee's state directory.
- What has to survive a restart is in one SQLite database (WAL mode): the hook
  events, the journal of actions, reviews, launch records, closed missions and
  questions.
- An agent is a Claude Code session, identified by its session id, never by
  the pane or the process it happens to be in.

## Consequences

- One join rule, one place to test it, one answer everywhere.
- A client computes nothing the daemon already knows, so it stays small.
- The daemon is a component to run. It is small and starts on demand. Events
  posted while it is down are lost; the sessions are still found when it
  starts, because it also lists them ([0003](0003-sources-of-truth.md)).

## Alternatives considered

- **A shared state file with file locks.** Every reader joins it with live
  data on its own.
- **A server per client.** Duplicates the reconciliation and the work.
- **jsonrpsee or tarpc for IPC.** Heavier than needed, or Rust only. Line
  delimited JSON-RPC is trivial to speak from any language and from `nc`.
