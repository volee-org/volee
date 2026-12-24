# Multiplexers

volee needs none: in a plain terminal you see every agent, decide, and merge.
Rex, tmux, tuios and herdr are adapters, optional and of the same rank: each can
also take you to an agent, show its screen, and open what it launches beside
your work.

| | Rex | tmux | tuios | herdr |
| --- | --- | --- | --- | --- |
| Find an agent's pane | yes | yes | yes | yes |
| Go to the pane (`p`) | yes | yes | yes | yes |
| [Live view](interface.md#the-live-view) (`↵`) | yes | yes | yes | yes |
| End an agent (`space a k`) | yes | yes | yes | yes |
| Launch in a new tab (`space a w`) | yes | yes | yes, a free workspace | yes |
| Proposed command | floating pane | floating pane | window | split |

Tried with Rex 0.1.0 (build 2181), tmux 3.8, tuios 0.12.1 and herdr
0.8.2.

## How a pane is found

volee's `SessionStart` hook sends the multiplexer variables of each session, so
that volee knows its pane; it also matches by process. When neither works (a
session started before the hooks were installed), volee can only guess from
the directory, and says so. A guessed pane is never read nor typed into.

## Rex

While the [live view](interface.md#the-live-view) of a Rex pane is open, volee
makes the pane as big as the view, and gives it back its size when `ctrl+q`
goes back to volee ([ADR 0026](../adr/0026-live-view-resizes-the-pane.md)).

Focusing a pane of another Rex session needs Remote Control to be on in Rex;
otherwise volee says which session to open. `REX_BIN` points volee at another
Rex command.

## tmux

- `p` switches your tmux client to the agent's pane. An agent on a session no
  terminal shows gets one line with the command to attach to it.
- A floating pane needs tmux 3.7 or later; before that, volee splits.
- For `shift+enter` to reach the agent in the live view, set
  `set -g extended-keys on`.

## tuios

- `p` moves the tuios client you are looking at to the agent's window. An agent
  in a session you are not attached to, when volee runs outside tuios, gets one
  line with the command to attach to it.
- The live view runs `tuios pane-view` on the agent's window: the window takes
  the size of the view and gets its own back when you leave.
- A new tab is a window in the first workspace that holds nothing, named after
  what it runs. With the nine workspaces taken, it opens in the current one.
- A proposed command is typed in a window of its own that does not take the
  keyboard. A tool you open (editor, diff) is a popup.
- volee talks to the server the pane names (`TUIOS_SERVER`), and to the default
  one otherwise. It never starts a server.

## herdr

herdr has no floating pane: a proposed command opens in a split. The live view
runs `herdr terminal attach` on the agent's terminal: the pane takes the size of
the view and gets its own back when you leave. `shift+enter` reaches the agent
as a plain `enter` through it.

## Without a multiplexer

What you launch from volee becomes a Claude Code background session
(`claude --bg`) and opens at once inside volee, in a terminal of its own that
runs `claude attach <id>`. `↵` opens it again, and `ctrl+q` leaves it without
stopping it. [ADR 0024](../adr/0024-terminal-inside-volee.md) says why.
