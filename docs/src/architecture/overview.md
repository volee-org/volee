# Architecture overview

volee is a Rust workspace that builds one binary. A **daemon** observes Claude
Code and holds what waits for you; **clients** (the terminal interface, the
command line, the MCP server) talk to it over a Unix socket. Each significant
choice has a [decision record](../adr/README.md).

## Principles

- **Observe, never own.** The daemon starts no agent, holds no terminal and
  types into none. Claude Code says what happens through its own hooks, and a
  decision goes back as a hook response. The client starts an agent when you,
  or a lead you started, ask
  ([ADR 0015](../adr/0015-launching-and-proposing.md)). The daemon stops an agent
  and starts it again only to change its settings, when that was asked
  ([ADR 0067](../adr/0067-the-settings-of-one-agent.md)). The one exception to
  typing is the [live view](../adr/0017-live-view.md) (also [a terminal of volee's own](../adr/0024-terminal-inside-volee.md)), where you type into an
  agent's pane. Besides what you ask it to send, a fix request or
  [a message](../adr/0051-writing-to-an-agent.md), the daemon sends two on its
  own: a [report to the agent above](../adr/0030-reports-to-the-parent.md)
  a worker or a coordinator, on that agent's socket, or by resuming its stopped
  session; and [the next action](../adr/0061-all-work-is-a-mission.md) of a mission,
  asked or chosen by somebody, to the agent that is free for it (with one reminder
  when it rests and does not say that its action is done).
- **Never get in the way.** A session does not depend on volee being up: when no
  daemon answers, the hook says nothing and Claude Code asks in its own terminal.
- **Keep what was said, raw.** Each hook event is stored as it arrived; what it
  means is decided later, from the raw text. Two weeks later, the raw text is
  erased and a summary stays ([ADR 0043](../adr/0043-old-events-are-erased.md)).
- **Local and authenticated.** The daemon listens on the loopback interface and
  on a socket only you can open, and every hook request carries a per-install
  token. It sends nothing to a server of volee: there is none. What leaves the
  machine goes through `claude`, `git` and `gh`, with your own accounts
  ([what, and when](../content/docs/start/security.md#what-leaves-your-machine)).
- **Evidence before action.** Removing a worktree or merging needs
  [delivery evidence](git.md#delivery-evidence).

## Components

```mermaid
flowchart LR
  subgraph CC[Claude Code sessions]
    A1[session]
    A2[session]
  end
  subgraph D[volee daemon]
    H[hook server<br/>127.0.0.1]
    P[agents view]
    T[transcript reader]
    G[git and gh]
    L[Lua rules]
    DB[(SQLite)]
    ACT[actions<br/>merge, fix, editor]
    S[socket server<br/>JSON-RPC]
  end
  TUI[terminal interface]
  CLI[command line]
  MCP[MCP server]
  MUX[multiplexer<br/>Rex, tmux, tuios, herdr]
  A1 -- hook commands --> H
  A2 -- hook commands --> H
  H --> DB
  P -- claude agents --json --> CC
  T --> CC
  P --> G
  L --> P
  P --> S
  ACT --> G
  ACT -- messages, fix requests --> A1
  S <--> TUI
  S <--> CLI
  S <--> MCP
  TUI --> ACT
  TUI -- show, open, live view --> MUX
```

| Part | Does |
| --- | --- |
| [Daemon](daemon.md) | Observes, holds decisions, evaluates rules, reviews and acts, and serves clients. |
| [Claude Code adapter](claude-code.md) | The hooks, the session listing, the transcripts, the review and the fix request. |
| [git and the forge](git.md) | Your own `git` and `gh`. |
| Terminal interface | A client of the daemon: it draws a snapshot and sends your choices ([ADR 0014](../adr/0014-terminal-interface.md)). |
| Multiplexer adapters | Find a pane, show it, open a tab or a floating pane ([ADR 0004](../adr/0004-multiplexers-are-optional.md)). Used by the client, never by the daemon. |

## Where things are

| Path | What lives there |
| --- | --- |
| `crates/volee-daemon` | The daemon: hook server, agents view, held decisions, rules host, review, actions, the work screen, the socket |
| `crates/volee-rules` | The sandboxed Lua engine and the typed `Change` and `FinishedFacts`; depends on no other volee crate |
| `crates/volee-config` | `config.lua`, the settings chosen in volee, and `repos.json` |
| `crates/volee-setup` | Read-only detection of the machine for the guided start |
| `crates/volee-prepare` | What prepares a new worktree: the guess, what a yes binds, the bounded run, the weights (ADR 0053) |
| `crates/volee-sound` | The sound played when an agent needs the person (ADR 0032) |
| `crates/volee-store` | SQLite |
| `crates/volee-git` | git and the forge through your own `git` and `gh` |
| `crates/volee-harness` | The Claude Code profile and the hook settings |
| `crates/volee-tui` | The terminal interface (ratatui) |
| `crates/volee-live` | The live view: one pane, or a terminal of volee's own |
| `crates/volee-mux` | The multiplexer adapters |
| `crates/volee-mcp` | The MCP server |
| `crates/volee-core`, `crates/volee-proto` | The domain types and the socket protocol |
| `crates/volee-cli` | The `volee` binary: argument parsing and wiring |
