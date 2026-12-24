# 0006. Destructive actions require delivery evidence

- Status: Accepted. "volee never deletes a branch" is superseded by
  [0035](0035-closing-deletes-proven-branches.md), on that point only,
  which also adds one proof for the branches volee created
- Date: 2026-11-06

## Context

A tool that cleans up after agents can destroy work: a worktree removed
because its session disappeared, a branch deleted because its name looked
finished. A session disappears when its window closes or a multiplexer
restarts, which says nothing about its work.

## Decision

- **Delivery evidence** is computed from git and the forge: the branch is part
  of its base, its pull request is merged, or volee merged it. The base is
  the local branch or its copy on `origin`, where work merged on the forge
  arrives first. The absence of
  a session is never evidence.
- A worktree is removed only from the Worktrees screen, on the person's
  confirmation, when its work is delivered, its tree is clean, no agent is in
  it, git ignores nothing in it that nothing else keeps
  ([0028](0028-closing-a-mission-tidies.md)), it is not locked and it is not the main checkout. Otherwise the screen
  says why it stays. Nothing is forced.
- A base volee only guessed is no proof ([0018](0018-base-of-a-branch.md)).
- volee never deletes a branch (since 0.22.0: except as
  [0035](0035-closing-deletes-proven-branches.md) says).
- A merge is checked afterwards: git or the forge must show it, or it is
  reported as failed.

## Consequences

Cleanup is slower to reach "all tidy", and always safe to run. People see why
something is kept.

## Alternatives considered

- **Trust absence as completion.** Loses work during a restart.
