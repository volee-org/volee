# 0017. A live view shows one agent's pane inside volee

- Status: Accepted. Its rule "the pane is never resized or moved" is superseded by [0026](0026-live-view-resizes-the-pane.md) for resizing (a pane is still never moved). Amended by [0064](0064-a-conversation-has-two-modes.md): the view opens in a window, and keys go to the agent only in its INSERT mode.
- Date: 2026-12-14

## Context

Going to an agent's pane only works from the same multiplexer, moves the
person away from volee, and does not work at all from another terminal. The
person wants to see an agent and answer it without leaving volee. Reading a
screen and relaying keys is the one thing volee otherwise refuses to do, so
its limits have to be exact.

## Decision

- `Enter` opens the agent's screen inside volee, wherever volee runs. `p`
  goes to its pane, and is offered only when volee runs in that multiplexer.
- **volee reads a pane and relays keys only while the view is open, and only
  in a pane found for sure**: by the variables the session sent, or by the
  agent's process. A pane guessed from its directory is never read nor typed
  into.
- Keys stop as soon as the agent's process is no longer in front of the pane's
  terminal, so nothing typed reaches a shell. The view says so and keeps the
  last screen.
- The pane is never resized or moved. A larger one is cut around its cursor,
  keeping the bottom, with runs of blank rows folded; a smaller one is framed.
- In INSERT ([0064](0064-a-conversation-has-two-modes.md)), every key goes to the
  pane but the way back, `ctrl+q` by default (`view = { back = ... }`). In NORMAL
  none does; turns of the wheel may, to a program that reads the mouse. Not `ctrl+space`, which macOS keeps for itself.
- The view lives in the client (`volee-live`), with `alacritty_terminal` as
  the screen emulator. The daemon reads no screen.
- The lines above the screen are read too, where the terminal kept them, and the
  pane is never put in a mode of its multiplexer for that.
- Redraws follow events (Rex's data connection, tmux's control mode). Nothing
  is polled, and with no view open volee holds no connection to a pane.
- Rex and tmux only at first; tuios and herdr since
  [0037](0037-an-agent-opens-inside-volee.md).

## Consequences

- What the person types in the view is the one thing that reaches a running
  session by keys. A paste stays one bracketed paste; volee composes nothing.
- tmux delivers `Shift+Enter` only with `extended-keys on` and
  `extended-keys-format csi-u`.
- A multiplexer that hangs is noticed at the next key or change.
