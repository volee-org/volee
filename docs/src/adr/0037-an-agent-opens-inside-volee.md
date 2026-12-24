# 0037. An agent opens inside volee, whatever runs it

- Status: Accepted. Amends [0017](0017-live-view.md) and
  [0026](0026-live-view-resizes-the-pane.md) (which panes have a live view).
- Date: 2026-12-24

## Context

`Enter` opened an agent inside volee when it ran in Rex, in tmux or in Claude
Code's background, and went to its pane when it ran in herdr. tuios was not
known at all, and worse: a tuios pane has `HERDR_*` variables whose socket
(`tuios.sock.herdr`) answers like herdr, so volee took itself to be in herdr.

Both programs have a command that shows one pane in any terminal, measured on
private servers of tuios 0.12.1 and herdr 0.8.2: `tuios pane-view -s <session>
-w <window>` and `herdr terminal attach <terminal>`. The pane takes the size of
the viewer, and gets its own back when the viewer ends.

## Decision

- **tuios is an adapter of the same rank** as Rex, tmux and herdr. A pane is
  found with `resolve-pane` on the processes above the agent, and by its
  variables; the server is the one the variables name. A herdr socket that is
  tuios's is left to tuios.
- **The live view of a tuios or herdr pane is the multiplexer's own viewer**,
  run on the terminal volee already holds for `claude attach`
  ([0024](0024-terminal-inside-volee.md)). It is a client: ending it leaves the
  pane and the agent as they were.
- **A key is relayed only while the agent is in front in that pane**, as for
  the other panes: volee looks at the processes of the pane's terminal before
  it writes, and says that the agent left when it did.

## Consequences

- `Enter` does the same thing in the four multiplexers.
- A pane shown at the same time in the multiplexer is redrawn at the size of
  the view while it is open, the cost already accepted for Rex.
- What the viewer does not pass on, volee cannot: `Shift+Enter` arrives as
  `Enter` through `herdr terminal attach`.

## Alternatives considered

- **Read the screen and type through the API** (`capture-pane`, `send-text`), as
  for tmux. Two protocols to keep up with, polling, and keys the API has no name
  for; the viewers do it exactly.
- **Take tuios for herdr**, since it answers like it. The emulation has no
  viewer and does not say which tuios server it is.
