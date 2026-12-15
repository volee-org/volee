# Lot 5 trial: follow, merged, end

2026-12-15, Claude Code 2.1.347, Rex. A debug build with its own
`VOLEE_V2_HOME` and hook port, haiku agents in a sandbox repository.

| Item | What was done | Result |
| --- | --- | --- |
| A lead follows what it launched and names a model | A lead started from `+` with haiku for its workers, asked to launch one mission | Passed: it launched with `--model` and `--worker-model`, then read `volee ls`, `agents` and `mission ls --all`; the coordinator started its worker on haiku |
| A merged work says so | The worker's commit merged from the finished work | Passed: card, detail and table say `merged → main` with the commit |
| `X` on an agent in a worktree | The merged worker | Passed: process gone, pane closed, no question from Claude Code, worktree and branch kept, lock gone; **Worktrees** `c` then removed the worktree and kept the branch |
| `X` on a background session | `claude --bg -w`, one file not committed | Passed: stopped with `claude stop`, worktree, file and branch kept, no lock left |
| `X` on agents of the main checkout | The lead and the coordinator | Passed |
| `X` refused | A session in a bare pseudo-terminal | Passed: refused with the reason, the session went on |

Found during the trial and fixed: the table and the small cards cut
`merged → main` with its commit; a narrow place now leaves the commit out.
The refusal read badly and was reworded.

Not covered: `X` in tmux and herdr panes (the same code path, unit tests
only), and `X` on an agent in the middle of a turn.
