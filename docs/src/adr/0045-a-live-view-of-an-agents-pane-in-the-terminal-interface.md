# 0045. A live view of an agent's pane in the terminal interface

- Status: Accepted (amends 0042 and 0043)
- Date: 2026-12-14

## Context

The terminal interface of
[0042](0042-a-terminal-interface-that-is-a-client-of-the-daemon.md) read no
screen and typed into no agent: `Enter` took the person to the agent's pane in
its multiplexer. That only works from the same multiplexer, moves the person
away from volee, and does not work at all from another terminal. The person
wants to see an agent and answer it without leaving volee. The cost was
measured first ([measurements](../../v2/live-view-measure.md)).

## Decision

- `Enter` opens the agent's screen inside volee, wherever volee runs. `p`
  goes to its pane in Rex or tmux, and is offered only when volee runs in that
  multiplexer, on the same server.
- **volee reads a pane's screen and relays keys only while the view is open,
  and only in a pane found for sure**: by the variables the session sent, or
  by the agent's process. A pane guessed from its directory is never read nor
  typed into.
- Keys stop as soon as the agent's process is no longer in front of the
  pane's terminal (same terminal, foreground process group), so that nothing
  typed reaches a shell. The view then says so and keeps the last screen.
- The pane is never resized or moved. A larger one is cut around its cursor,
  keeping the bottom, with runs of blank rows folded ([0028](0028-one-screen-reader-for-every-view.md));
  a smaller one is framed.
- Every key goes to the pane but the way back, `ctrl+q` by default
  (`view = { back = ... }` in `config.lua`). It was `ctrl+space` first: macOS
  keeps that key to select the previous input source, so it never reaches the
  terminal there. The trial did not see it, because `tmux send-keys` types
  past the system.
- `p` is offered in the bar and on the card only where "view in" applies.
  Pressed elsewhere, it says in one line why not and what `Enter` does. The
  card names the multiplexer of a pane found for sure.
- The view lives in the client, in a crate of its own (`volee-live`), with
  `alacritty_terminal` as the screen emulator. The daemon is unchanged: it
  still reads no screen and types into nothing.
- Redraws follow events: Rex's data connection, tmux's control mode. Nothing
  is polled, and with no view open volee holds no connection to a pane.
- Rex and tmux only. In herdr, `Enter` goes to the pane as before.

## Consequences

- The rule of 0043, "nothing is typed into a session once it runs", now has
  one exception: what the person types in the view.
- Keys are relayed as keys: a paste stays one bracketed paste, and volee
  composes no message of its own.
- tmux delivers `Shift+Enter` to volee only with `extended-keys on`; without
  it the key arrives as `Enter`.
- A multiplexer that hangs is noticed at the next key or change, not before:
  an idle view does not poll.
