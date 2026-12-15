# Trial: the small defects of the new user trial (2026-12-15)

A real trial of the fixes for D4 to D8 of the
[new user trial](new-user-trial.md).

## Setup

- A build of the branch behind a copy of the `volee2` wrapper, on a home of its
  own (`hooks.port = 47993`, notifications off, `review.auto = false`,
  `VOLEE_LAB_REGISTRY` and `VOLEE_LAB_REPOS` empty).
- The interface in a 190x50 pane of a private tmux server.
- One repository, `cockpit-sandbox/beta`, with two haiku workers in a Rex
  session of their own, each asking a permission, and a worktree made by hand
  at the tip of an earlier merge. Nothing was merged.

## Checks

| Check | Result |
| --- | --- |
| `--version` and `daemon status` show `0.18.0 (v2 <commit>)` and say `volee2` | pass |
| `doctor` outside a repository, then in a folder inside one: nothing written, the `--project` to give is said | pass |
| `doctor --project`, then `--remove`: the file it created is gone, `.claude` (there before) stays | pass |
| `daemon status`: "8 running", "13 hook events stored" | pass |
| Messages: `n` on the first permission, the second line takes the cursor | pass |
| Worktrees: a worker ends, its row changes with no key pressed (12 s) | pass |
| Worktrees: `y` shows "working…" on the row and below, the row leaves (11 s) | pass |

## Found and fixed

Confirming or cancelling a removal sent the cursor to the top of Worktrees: the
window closed like a card. The test had not seen it, its row being the first.

## Left

- A read of the worktrees takes about ten seconds on this machine (six
  repositories, `gh` asked for their pull requests), so a row follows its agent
  with that delay, and a removal takes as long.
