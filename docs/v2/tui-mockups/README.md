# TUI mockups

Drawings of the terminal interface proposed in
[`../tui-framing.md`](../tui-framing.md) and, from 49, in
[`../onboarding-framing.md`](../onboarding-framing.md). One plain text file per screen and
state, as the TUI would draw it. The content is invented, except the agent's
screen in 39 to 44, captured from a real test agent.

## See them

From the root of the repository:

```sh
sh docs/v2/tui-mockups/show.sh
```

`:n` next, `:p` previous, arrows to scroll, `q` quit. With a terminal of 190
columns or more, every screen is shown; on a narrower one, only the small
ones. To choose:

```sh
sh docs/v2/tui-mockups/show.sh large   # the 190x50 screens
sh docs/v2/tui-mockups/show.sh small   # the 100x30 screens
sh docs/v2/tui-mockups/show.sh color   # the screens kept with their colors
```

For the large screens, make the terminal 190 columns by 51 rows or more.

## The screens

| Files | Screen |
| --- | --- |
| 01, 02 (and `01-tree-190x50.ansi`) | Tree: lead, two missions, workers, subagents |
| 03, 04 | All |
| 05, 06 | Messages: waiting for you, to read, between agents, to tidy |
| 07, 08 | Journal |
| 09, 10 | Worktrees |
| 11, 12 | A permission |
| 13, 14, 15 | A question: one choice, several, free text |
| 16 to 19 | Finished work, merge confirmation, fix request |
| 20 to 24 | "See": Rex, Rex without Remote Control, tmux, background session, no multiplexer |
| 25, 26, 27 | Launch a worker, a mission; a proposed command in a floating pane |
| 28, 29, 30 | Help, first run, daemon unreachable |
| 31, 32 | Open in an editor, nvim in a floating pane |
| 33 | All, with several AIs (not in the stages) |
| 34, 35, 36 | In the long run, inside an agent: plan progress, missing against the request, change diagram (not in the stages) |
| 37, 38 | In the long run: a tmux agent opened beside, attach a session to a lead (not in the stages) |
| 39 to 42 | The live view of an agent inside volee: cut, narrow, typing, pane smaller than the view ([measurements](../live-view-measure.md)) |
| 43, 44 | Live view: the pane is gone, the multiplexer does not answer |
| 45 to 48 | `Enter` views the agent everywhere: with `p` for Rex, for tmux; the `view.back` setting; no multiplexer |
| 49 to 51 | The guided start ([note](../onboarding-framing.md)): what volee found, what it would write, what it wrote |
| 52, 53 | The empty tree that teaches; a new user's first sessions |
| 54 to 57 | `+` with one line per choice: worker, mission, lead, a path to type |
| 58, 59 | The setup reopened on repositories; the demo mode |
| 60, 61 | `volee2 setup`: what it says before, and the Claude session proposing a command |
| `reference-rex-cockpit-*` | the lab's demo, captured: the layout these screens follow (names replaced and the French interface roughly translated, same columns) |

Colors are only in the `.ansi` files: red waits for you, green is done, blue
works, mauve names a section, lavender is the selection.
