# Multiplexers

volee needs none: in a plain terminal you see every agent, decide, and merge.
`↵` opens an agent inside volee, and so does what you launch from volee, in a
multiplexer or not. Rex, tmux, tuios and herdr are adapters, optional and of the
same rank: in one of them, `p` or `shift+enter` also shows the agent there.

| | Rex | tmux | tuios | herdr |
| --- | --- | --- | --- | --- |
| Find an agent's pane | yes | yes | yes | yes |
| Go to its pane, else open a tab on it (`p`, `shift+enter`) | yes | yes | yes, a free workspace | yes |
| [Live view](interface.md#the-live-view) (`↵`) | yes | yes | yes | yes |
| End an agent (`space a k`) | yes | yes | yes | yes |
| Proposed command | floating pane | floating pane | window | split |

Tried with Rex 0.1.0 (build 2181), tmux 3.8, tuios 0.12.1 and herdr
0.8.2.

## Copying with the mouse

[Selecting a text](interface.md#the-mouse) works the same inside tmux, tuios and
herdr, once their own mouse mode is on (`set -g mouse on` in tmux). On your own
machine the text goes straight to the system's clipboard. Over SSH:

- **tmux** 3.2 or later: volee hands the text to tmux (`tmux load-buffer -w`),
  which keeps it in a buffer and passes it to your terminal. `set-clipboard` may
  stay at its default.
- **tuios** and **herdr** pass the request (OSC 52) to your terminal.

The terminal must accept it: see [the table](interface.md#with-your-terminals-own-selection).

## In the multiplexer: `p` or `shift+enter`

Both do the same thing, for the multiplexer volee runs in:

- the agent has a pane there: volee goes to it;
- it has none (a background session of Claude Code, or a pane of another
  multiplexer that has a command to show one): volee opens a new tab on it, and
  goes back to that tab the next time, until volee is restarted. Closing the tab
  leaves the agent running.

`p` exists because many terminals send `shift+enter` as a plain `enter`, which
opens the agent inside volee. volee cannot tell which one you have, so `p` is the
key it shows. Measured, with volee asking for the kitty keyboard protocol:

| volee runs in | `shift+enter` |
| --- | --- |
| A terminal with the kitty keyboard protocol | works |
| A terminal without it | arrives as `enter`, or not at all: use `p` |
| tmux 3.8, as it comes | arrives as `enter`: use `p` |
| tmux 3.8 with the two options [below](#tmux) | works |
| tuios 0.12.1 | works |
| herdr 0.8.2 | works |
| Rex, Zellij | not measured |

In a multiplexer, the terminal around it must send the key too.

## How a pane is found

volee's `SessionStart` hook sends the multiplexer variables of each session, so
that volee knows its pane; it also matches by process. When neither works (a
session started before the hooks were installed), volee can only guess from
the directory, and says so. A guessed pane is never read nor typed into.

## Rex

While the [live view](interface.md#the-live-view) of a Rex pane is open, volee
makes the pane as big as the inside of its window, and gives it back its size when
the conversation closes ([ADR 0026](../adr/0026-live-view-resizes-the-pane.md)).

Focusing a pane of another Rex session needs Remote Control to be on in Rex;
otherwise volee says which session to open. `REX_BIN` points volee at another
Rex command.

## tmux

- The history of a conversation is read with `capture-pane`, as far as
  `history-limit` goes. volee never enters copy mode: your pane does not move.
- `p` switches your tmux client to the agent's pane. An agent on a session no
  terminal shows gets one line with the command to attach to it.
- A floating pane needs tmux 3.7 or later; before that, volee splits.
- `shift+enter` needs two options, for volee and for the agent in the live
  view: `set -g extended-keys on` and `set -g extended-keys-format csi-u`.
  Without them `p` does the same.

## tuios

- `p` moves the tuios client you are looking at to the agent's window. An agent
  in a session you are not attached to, when volee runs outside tuios, gets one
  line with the command to attach to it.
- The live view runs `tuios pane-view` on the agent's window: the window takes
  the size of the view and gets its own back when you leave.
- With tuios 0.12.1, a character typed fast in the live view may be lost when the
  machine is very busy: `tuios pane-view` drops a key when too many wait, and says
  nothing, so volee cannot know it. Read your line before `enter`. According to
  tuios, 0.13.1 and later fix it; volee was not tried with them.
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

What you launch from volee is a Claude Code background session
(`claude --bg`), as in a multiplexer, and opens at once inside volee, in a terminal of its own that
runs `claude attach <id>`. `↵` opens it again, and closing it does not stop the
session. [ADR 0024](../adr/0024-terminal-inside-volee.md) says why.
