# 0026. The live view makes a Rex pane as big as the view

- Status: Accepted. Supersedes the part of [0017](0017-live-view.md) that says
  the pane is never resized (a pane is still never moved). Since
  [0064](0064-a-conversation-has-two-modes.md) the view is a window, and its size the
  inside of that window; the pane follows when the person gives it the whole screen.
- Date: 2026-12-17

## Context

A pane that Rex never displayed stays 80x24, and the live view frames it in the
middle of the screen under "the pane is 80x24: volee never resizes it". Rex
reports it as `{"columns":80,"rows":24,"owner":null,"desired":[]}`. Rex's
`com.superlogical.terminal.resize` "applies at once if the caller owns the block
or no client does, and otherwise when the caller becomes the owner", and
`session.own_block` (mode `take`) makes the caller the owner. The agent then
draws in a corner of a large screen, and the person chose the other trade: the
view should be the agent at the size of the view.

## Decision

- **While a live view of a Rex pane is open, volee makes the pane as big as the
  view**, whether or not Rex displays that pane. It takes the block
  (`session.own_block`, `take`), then asks for the size of the view
  (`terminal.resize`), and asks again when the volee window changes size.
- **The pane is given back when the view ends**, on every way out of it
  (`ctrl+q`, the agent leaving the pane, the pane being lost, volee quitting):
  volee records the size and asks for it again, then gives the block up
  (`session.disown_block`). It is done when the view's connection is dropped, so
  a view that fails is undone like one that is closed. If volee is killed, Rex
  lets go of the block when the connection closes; nothing else is done.
- While the view is open, a Rex tab that displays the pane is deformed. This
  is the accepted cost.
- **tmux is not resized.** Making a pane larger there means changing the window
  or its layout, which other clients and panes share, and giving it back needs
  more than a size. A tmux pane keeps today's behaviour: framed when smaller,
  cut around its cursor when larger, with a note that says volee does not resize
  it. tuios and herdr resize the pane
  themselves ([0037](0037-an-agent-opens-inside-volee.md)); the terminal of volee's own is unchanged (it is
  already the size of the view, ADR 0024).
- With no multiplexer nothing changes: there is no pane.
- A pane is still never moved, and the daemon still reads no screen and holds no
  terminal (ADR 0015, 0017).

## Consequences

- An agent in a pane that was never displayed fills the view, like one volee
  runs itself.
- Typing and the agent's own redraw happen at the view's size, so a program that
  reflows (Claude Code) shows its real layout.
- Another Rex client that owns the block loses it while the view is open. Whether
  Rex gives it back to that client on release is Rex's business; the evidence is
  in the pull request.

## Alternatives considered

- **Only resize a pane no client displays.** Keeps Rex tabs intact, but the
  common case (the pane is displayed) stays framed. Rejected by the person.
- **Never resize (0017).** Predictable, but the frame wastes the screen.
- **Resize tmux too.** No safe equivalent today (see above).
