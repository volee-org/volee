# Trial: closing a mission (2026-12-15)

A real trial of [ADR 0047](../src/adr/0047-a-mission-of-the-terminal-interface-is-closed-by-the-person.md),
which answers D3 of the [new user trial](new-user-trial.md).

## Setup

- A build of the branch, run with the variables the `volee2` wrapper sets, on a
  home of its own (`hooks.port = 47997`, notifications off,
  `review.auto = false`, `VOLEE_LAB_REGISTRY` and `VOLEE_LAB_REPOS` empty).
- The interface in a 190x50 pane of a Rex session of its own.
- One repository, `cockpit-sandbox/beta`. From `+`: a lead, then a mission
  under it (haiku), whose coordinator started one worker (haiku) that ran
  `sleep 150` and listed the files. Nothing was merged.

## Checks

| Check | Result |
| --- | --- |
| `x` while the worker works: "Not closed, nothing changed: rc-files is working." | pass |
| `x` on the lead: told to select a coordinator or a worker | pass |
| Coordinator and worker ended (`/exit`, tabs gone): still listed, as ended | pass |
| The same after a restart of the daemon | pass, without the worker's branch |
| `volee2 ls` and `volee2 mission ls` list the mission and its agents (`2 (2 ended)`) | pass |
| `x`, the offered line replaced, `↵`: "Mission rc-test-close is closed." | pass |
| Ended agents gone, `closed (1)` under MISSIONS, unfolded by `.` and `↵` | pass |
| `volee2 mission ls --all` gives the day and the line | pass |
| Worktrees: `c` on the worker's worktree (no commit) | refused, "no proof that its work landed" |

The worktree was then removed with `git worktree remove`. Its branch,
`worktree-rc-files`, is still in `beta`.

## Found and fixed

An ended worker had no branch on screen, and its panel said `where a
terminal`. The daemon now keeps the repository and the branch it last saw, and
the panel says nothing of a terminal that is gone. The branch fix is covered by
`crates/volee-daemon/tests/ui.rs`, not replayed by hand.

## Left

- After a restart of the daemon, an ended worker shows no branch; its worktree
  is on the Worktrees screen.
- Text typed in the `+` dialog appeared several seconds late (debug build, not
  measured, not part of this change).
- No agent asked for a permission or a question, so that refusal was tried by
  the tests only.
