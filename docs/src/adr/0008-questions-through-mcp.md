# 0008. An agent of any harness can ask the person a question through MCP

- Status: Accepted
- Date: 2026-11-07

## Context

volee observes Claude Code. An agent of another harness, or a script driven
by a model, gives volee no hooks and no listing, but it can start an MCP
server over stdio. It should still be able to ask the person something and
get the answer, without blocking on a terminal nobody watches.

## Decision

- `volee mcp --join <name> [--harness <kind>]` is an MCP server with two
  tools. `ask_human` takes a question and, optionally, two to six short
  answers to offer. `read_answers` returns what the person answered.
- The asker is its name, its harness and the directory the server runs in,
  which is what the person wrote in that harness's configuration. The same
  three find the answers again.
- The question waits in the terminal interface, among the decisions, without
  a time limit.
- Nothing wakes the asker: it reads its answers when its model calls
  `read_answers`, and the server's instructions say so.

## Consequences

Any harness that starts MCP servers gets its questions in the same place as
Claude Code's, with one line of configuration and no adapter. A model that
never reads leaves its answer unread.

## Alternatives considered

- **A token or a file to keep the identity.** Robust across renames, one more
  thing to configure and to lose.
- **Block the tool call until the person answers.** Simple for the model,
  broken by the tool timeouts of harnesses and by a person away for an hour.
