---
title: "Adapters: tmux, Rex, tuios, herdr"
description: What volee adds when you work in a terminal multiplexer, how it chooses, and the limits of each one.
---

**volee works alone, in any terminal.** If you also use a multiplexer, a program that holds several
terminals in one window, volee can talk to it. The piece that does so is an *adapter*: each one lets volee
drive one tool. It can find the pane an agent is in, show it, and open a command there.

There are four for multiplexers: Rex, tmux, tuios and herdr. volee itself runs on macOS and Linux.

For example, an agent works in a tmux window, and volee is in another. `↵` opens its conversation
inside volee. `p` moves tmux to its window.

## volee chooses by itself

There is nothing to set.

- **The one you are in.** Each multiplexer leaves a mark in the terminals it opens, and volee reads it.
  If one runs inside another, such as tmux inside Rex, the inner one counts.
- **The one your agent is in.** To find an agent, volee asks all those that are on your machine.

## What an adapter adds

| What you do | In a plain terminal | With an adapter |
| --- | --- | --- |
| See your agents, answer them, write to them, merge | yes | yes |
| Open the conversation of an agent started from volee | yes | yes |
| Open the one of an agent you started in another window | after you move it to the background, below | yes, at once |
| End that same agent from volee | the same. Or `/exit`, in its window | yes |
| Go to the pane of an agent (`p`) | no | yes. If it has none, volee opens a tab on it |
| Start an agent | in the background | in a tab |
| A command an agent proposes | it is written, for you to copy | it is typed for you in a pane: you press `enter` |
| Your editor, or lazygit | in the place of volee, until you close it | in a pane beside it |

**To move an agent to the background**, go to its window and, with nothing typed, press `←`. Claude Code goes on with the
conversation without that window, and `↵` opens it in volee.

Close a tab that volee opened with `p`, and the agent goes on.

## What each one can do

With all four, you go to the pane of an agent, open its conversation in volee, and end it. Only one thing differs:

| Adapter | Rex | tmux | tuios | herdr |
| --- | --- | --- | --- | --- |
| Where a command an agent proposes opens | a floating pane | a floating pane | a window | a split |
| Tried with | 0.1.0 (build 2181) | 3.8 | 0.12.1 | 0.8.2 |

There is none for Zellij: volee works in it as in a plain terminal.

**Yours is not there?** You can propose an adapter: [how to begin](../project/contributing.md#add-an-adapter).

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
- With tuios 0.12.1, on a very busy machine, a letter typed fast may be lost: read your line before `enter`.

## herdr

herdr exists as a terminal program, *Herdr TUI*, and as an app. The adapter works with the terminal program. The two
[do not share their agents](https://herdr.dev/).

In a conversation opened in volee, `shift+enter` reaches the agent as a plain `enter`: it sends your
text. Use `ctrl+j` for a new line.
