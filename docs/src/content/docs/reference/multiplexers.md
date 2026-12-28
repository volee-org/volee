---
title: With tmux, Rex, tuios or herdr
description: What volee adds when you work in a terminal multiplexer, and the limits of each one.
---

A multiplexer is a program that holds several terminals in one window. **volee needs none**: in a plain
terminal you see your agents, answer them, open them and merge. Only an agent you started yourself in
another window needs [one more step](agents.md#the-background) to open.

In Rex, tmux, tuios or herdr, it adds one thing: `p` takes you to the agent, in its own pane. If the
agent has no pane, volee opens a tab on it. Close that tab, and the agent goes on.

For example, an agent works in a tmux window, and volee is in another. `↵` opens its conversation
inside volee. `p` moves tmux to its window.

## What each one can do

| What you can do | Rex | tmux | tuios | herdr |
| --- | --- | --- | --- | --- |
| Go to the pane of an agent (`p`) | yes | yes | yes | yes |
| Open its conversation in volee (`↵`) | yes | yes | yes | yes |
| End an agent | yes | yes | yes | yes |
| Where a command an agent proposes opens | a floating pane | a floating pane | a window | a split |
| Tried with | 0.1.0 (build 2181) | 3.8 | 0.12.1 | 0.8.2 |

Zellij is not in the list: volee works in it as in a plain terminal.

## How volee knows the pane

When a session starts, the [connection](agents.md#what-volee-writes-in-its-settings) tells volee which
pane it is in. For a session that started before the connection was there, volee can only guess from
the folder. It says so, and **never reads or types in a pane it only guessed**.

While a conversation is open in volee, the pane takes the size of the window. It gets its own size back
when you close.

## `p` or `shift+enter`

They do the same. Many terminals send `shift+enter` as a plain `enter`, which opens the agent in volee
instead: use `p` if yours does. In tmux, these two lines make `shift+enter` work:

```sh
set -g extended-keys on
set -g extended-keys-format csi-u
```

## Rex

To go to a pane of another Rex session, Remote Control must be on in Rex. If it is off, volee says which
session to open.

## tmux

- To copy with the mouse, `set -g mouse on` must be there. Over SSH, tmux 3.2 or later passes the text
  to your terminal.
- The history of a conversation goes as far as `history-limit`.
- Floating panes need tmux 3.7. Before that, volee splits the window.
- For an agent in a session that no terminal shows, volee gives the command that opens it.

## tuios

- A new tab is a window in the first free workspace. With the nine taken, it opens in the current one.
- With tuios 0.12.1, a letter typed fast in a conversation may be lost when the machine is very busy,
  and volee cannot know it: read your line before `enter`. tuios says that 0.13.1 fixes it. volee was
  not tried with that version.

## herdr

In a conversation opened in volee, `shift+enter` reaches the agent as a plain `enter`: it sends your
text. Use `ctrl+j` for a new line.
