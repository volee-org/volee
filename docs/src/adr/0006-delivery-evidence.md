# 0006. Destructive actions require delivery evidence

- Status: Accepted. "volee never deletes a branch" is superseded by
  [0035](0035-closing-deletes-proven-branches.md), on that point only,
  which also adds one proof for the branches volee created. The branch of a mission
  is a base for its workers ([0050](0050-one-branch-per-mission.md))
- Date: 2026-11-06

## Context

A tool that cleans up after agents can destroy work: a worktree removed
because its session disappeared, a branch deleted because its name looked
finished. A session disappears when its window closes or a multiplexer
restarts, which says nothing about its work.

## Decision

- **Delivery evidence** is computed from git and the forge: the branch is part
  of its base, or its pull request is merged into that very base (one merged
  into another branch says nothing here). That volee merged it once is not
  evidence: somebody may have undone it, so git is asked again. The base is
  the local branch or its copy on `origin`, where work merged on the forge
  arrives first. The absence of
  a session is never evidence.
- A worktree is removed only from the Worktrees screen, on the person's
  confirmation, when its work is delivered, its tree is clean, no agent is in
  it, git ignores nothing in it that nothing else keeps
  ([0028](0028-closing-a-mission-tidies.md)), it is not locked and it is not the main checkout. Otherwise the screen
  says why it stays. Nothing is forced.
- A base volee only guessed is no proof ([0018](0018-base-of-a-branch.md)),
  unless volee merged this very commit into it on the person's word: the
  journal then says which base it is, and git that the work is in it.
- volee never deletes a branch (since 0.22.0: except as
  [0035](0035-closing-deletes-proven-branches.md) says).
- A merge is checked afterwards: git or the forge must show it. What was
  refused before anything changed and what failed on the way (a draft marked
  ready, a merge queue, a forge that does not answer) are said apart.

## Consequences

Cleanup is slower to reach "all tidy", and always safe to run. People see why
something is kept.

## Alternatives considered

- **Trust absence as completion.** Loses work during a restart.
