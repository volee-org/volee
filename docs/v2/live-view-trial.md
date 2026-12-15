# Live view trial: an agent inside volee (2026-12-14)

The build of [ADR 0045](../src/adr/0045-a-live-view-of-an-agents-pane-in-the-terminal-interface.md),
tried for real on the machine of the design: macOS, Claude Code 2.1.347, Rex,
tmux 3.8.

## Setting

- An isolated daemon (own `VOLEE_*` directories, socket and hook port), every
  process under `env -i`; `review`, notifications and summaries off.
- Real agents (`claude --model haiku`) in `cockpit-sandbox/beta`, hooks through
  `--settings`: in a Rex session made for it and in a tmux server of the trial
  (`tmux -L volee-live-test`).
- The release build of volee running inside a test pane (Rex, then tmux) and
  driven by keys, so that a key goes through the outer terminal, crossterm,
  volee, the multiplexer and Claude Code.
- Everything opened was closed afterwards; the sandbox repository was left as
  it was.

## Results

Both directions were tried: volee in Rex and in tmux, the agent in Rex and in
tmux.

| # | What was checked | Result |
|---|---|---|
| 1 | `↵` on a Rex agent and on a tmux agent, from the same and from the other multiplexer | pass |
| 2 | `p view in Rex/tmux` offered only where volee runs in the agent's multiplexer | pass: shown in the two same-multiplexer cases, absent in the two others |
| 3 | `p` in tmux with a client attached | pass: the client switched to the agent's session |
| 4 | `p` in Rex, Remote Control off | pass: pane focused, the session not switched, said so |
| 5 | Text, with accented and CJK characters | pass |
| 6 | Arrows, `Backspace`, `Tab` (completion), `Shift+Tab` (mode) | pass |
| 7 | `Shift+Enter` | pass as a key: a new line. In tmux without `extended-keys` the outer terminal sends `Enter` (the trial sent the CSI u sequence) |
| 8 | `Enter`, then the reply shown live | pass |
| 9 | `Esc` (leaves vim INSERT mode, interrupts a turn), `Ctrl+C` (clears the prompt, volee stays) | pass |
| 10 | A multi-line paste | pass: one paste, three lines, not submitted |
| 11 | `ctrl+space` back to the tree | pass |
| 12 | A pane larger than the view (200x50 in 100x30) | pass **after a fix** (below): cut, cursor followed, `›` on cut lines |
| 13 | A pane smaller than the view (60x16) | pass: framed, "volee never resizes it" |
| 14 | The pane is never resized | pass: its size unchanged while viewed (`p` then attaches a tmux client, which resizes as any client does) |
| 15 | The agent exits and its pane closes (tmux and Rex) | pass: `GONE`, last screen kept, nothing sent |
| 16 | The agent exits and a shell stays in the pane | pass: `LEFT`; a text typed afterwards did not reach the shell |
| 17 | The multiplexer hangs (tmux server stopped) | pass at the next key: "cannot read this pane" after 3 s; `r` reopens. Without a key nothing is noticed |
| 18 | Leaving the view closes what it opened | pass: no tmux control client, no child process, no connection to Rex or tmux left |

**Since (2026-12-15):** the way back is `ctrl+q`. Row 11 passed here only
because `tmux send-keys` types past macOS, which keeps `ctrl+space` for itself:
with a real keyboard the key never arrived. A trial that types through tmux
says nothing of the keys the system takes.

Not tried for real: a Rex server that does not answer (it is the user's own
server; covered by unit tests only), herdr (unchanged: `↵` goes to the pane),
Zellij.

## CPU of the terminal interface

`ps -o time` on the volee process.

| State | CPU | Memory |
|---|---|---|
| View open on a tmux pane, at rest, 60 s | 0.00 s | 10 MB |
| View open on a tmux pane, the agent streaming, 15 s | 0.13 s (0.9 %) | 15 MB |
| View open on a Rex pane, at rest, 60 s | 0.00 s | 17 MB |
| View open on a Rex pane, the agent streaming, 15 s | 0.13 s (0.9 %) | 20 MB |
| No view open, after one was used, 60 s | 0.00 s | 16 MB |

## What the trial changed

- **The reply was not on screen.** Claude Code pins its prompt to the bottom of
  a tall pane, so the bottom of a 40 row pane in a 28 row view was blank rows
  and the prompt. Runs of three blank rows or more are now folded into one
  line when the pane does not fit (the rule of ADR 0028).
- A multiplexer that did not answer while the pane was looked for was reported
  as "no pane"; it now says it cannot be reached. `rex` is never asked to
  start a server.
- The header of an agent that left its pane said `gone`; it says `left`.

## What does not hold

- A hung multiplexer is noticed only at the next key or change. A key typed
  during the hang may still be delivered when it wakes.
- In tmux, `Shift+Enter` needs `set -g extended-keys on`.
- With vim mode in Claude Code, `Esc` in the view goes to Claude as it does in
  its pane: keys typed afterwards are vim commands.
