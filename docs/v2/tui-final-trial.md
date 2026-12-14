# Terminal interface: the final trial (2026-12-14)

The installed `volee2`, used as on a first morning, end to end. macOS, Claude Code
2.1.346, Rex, tmux 3.8, `scripts/install-local.sh` into `~/.local/volee-v2/bin`.

## Setup

- `VOLEE_V2_HOME` in a temporary directory: the real `~/.local/volee-v2/home` was
  never created.
- Real agents in `cockpit-sandbox/volee-journeys`, hooks from `volee2 doctor
  --project` in that repository and from `--settings` for launched agents. An `ask`
  rule for `Bash(touch:*)` there, because Claude Code runs in auto mode on this
  machine.
- A private tmux server (`volee-final`) and two Rex sessions made for the trial
  (`volee-test-final`, `volee-test-final2`), every process without the caller's
  `REX_*`, `TMUX*` or `HERDR_*`.
- The first worker ran on Sonnet by a mistake in the trial's keys; the others on
  Haiku.

## Results: 18 of 18, three after a fix

| # | What was checked | Result and proof |
| --- | --- | --- |
| 1 | Install with `scripts/install-local.sh` | pass |
| 2 | `volee2` with an empty home starts its daemon and opens the interface | pass **after a fix**: 11 s on `connecting` before, sessions in 0.3 s after |
| 3 | `volee2 doctor --project` | pass: hooks written, daemon answers; suggested commands now say `volee2` |
| 4 | A worker launched with `+` (tmux) | pass: new window, worktree, under `worker` |
| 5 | A multiple-choice question answered in the interface | pass: tool result `"Which fruits?"="apple, cherry"`, the line in `note.txt`, the journal |
| 6 | A permission allowed with `y` | pass: the file exists, tool result without error, the journal |
| 7 | Finished work opened: summary, risk, AI review, files, commits | pass |
| 8 | `d` with `diff = "lazygit"` | pass: a tmux pane in the worktree; lazygit shows uncommitted changes only, so nothing on committed work |
| 9 | `d` with `diff = "nvim"` | pass: Diffview on `main...worktree-fin-work` in a pane |
| 10 | `E` with an editor `where = "app"` | pass: a stand-in script got the worktree's path, "Opened." |
| 11 | `m` then `y` | pass: `git log` shows the merge commit |
| 12 | The merged branch afterwards | **failed**: compared with a sibling branch and finished again. Pass **after a fix**: base `main`, `merged` |
| 13 | `↵` on an agent in tmux, a client attached | pass: the client switched to its window |
| 14 | A worker launched with `+` from volee2 in Rex | pass: new tab |
| 15 | `↵` on an agent in the same Rex session | pass **after a fix**: the window switched but the interface said to open the session |
| 16 | Hooks from both the project and `--settings` | pass: one event each |
| 17 | First run with an empty home inside Rex | pass |
| 18 | The final build again in Rex: launch, permission, merge | pass: cut command opens first and the second `y` allows; commit `f2fcf93`, merge `782dbf7`, listed `merged` |

## Captures

The multiple-choice question:

```text
┏━ fin-work asks · the terminal asks in 9:34 ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃  volee-journeys · worktree-fin-work · worker                                                 ┃
┃                                                                                              ┃
┃  Which fruits?                                                                               ┃
┃                                                                                              ┃
┃    1 [x] apple                                                                               ┃
┃      apple                                                                                   ┃
┃    2 [ ] banana                                                                              ┃
┃      banana                                                                                  ┃
┃  ▸ 3 [x] cherry                                                                              ┃
┃      cherry                                                                                  ┃
┃    4 Other answer…                                                                           ┃
┃                                                                                              ┃
┃  space tick   ↵ send   t answer in its terminal   esc later                                  ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
```

The permission:

```text
┏━ fin-perm wants to run a command · held 59 min ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃  volee-journeys · worktree-fin-perm · worker                                                 ┃
┃                                                                                              ┃
┃  BASH                                                                                        ┃
┃  touch fin-perm.txt                                                                          ┃
┃  Create empty file fin-perm.txt in the working directory                                     ┃
┃                                                                                              ┃
┃  y allow once   a allow always   n deny   r deny with a reason                               ┃
┃  t answer in its terminal   ↵ see the agent   esc later                                      ┃
┃  The terminal shows its own dialog too: the first answer wins.                               ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
```

Diffview in its pane:

```text
    Changes (2)
    A   fin-allowed.txt 0, 0
    M   note.txt 1, 0

    Showing changes for:
    main...worktree-fin-work
```

## Fixed during the trial

- The daemon sent nothing until git was read for every session (5 to 11 s).
- A branch merged into the default branch of a repository without a remote was
  compared with a sibling branch.
- `↵` in the person's own Rex session said to open that session.
- `volee doctor` and the daemon's messages suggested `volee`, which is 0.18 on a
  machine that runs both.
- An open web page could miss a change of rules that another evaluation read first
  (the likely cause of an intermittent CI failure on Linux; not reproduced).

## Not tried

- A mission and a lead from the dialog, and herdr: tried in
  [stage 4](tui-stage4-trial.md), not again here.
- The fix request and a review asked with `r`: [stage 3](tui-stage3-trial.md).
- A notification as macOS shows it.
- Zellij (no adapter).
