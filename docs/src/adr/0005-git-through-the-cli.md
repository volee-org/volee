# 0005. Git is read through the git CLI behind a trait

- Status: Accepted
- Date: 2026-11-06

## Context

volee needs worktrees, branches, upstream tracking, ahead and behind counts,
dirty state, diff statistics against a merge base and commit lists, for many
repositories. It also merges and removes worktrees. What it says has to match
what people see in their own git.

## Decision

- All git access goes through the `Git` trait of `volee-git`.
- The implementation runs the `git` CLI with porcelain formats, a timeout, no
  optional lock for reads and no prompt.
- The daemon reads a cheap fingerprint of a worktree and reads the rest again
  only when it changed.
- Tests use real temporary repositories.

## Consequences

- The same results as the person's git, configuration included.
- A native implementation can replace hot paths later without touching
  callers.

## Alternatives considered

- **gix everywhere.** Faster, more code and edge cases for little gain at
  volee's rate.
- **libgit2.** A C dependency that lags behind git features.
