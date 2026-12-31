# 0056. What a closed mission left is listed under it

- Status: Accepted. Its first two points are replaced by
  [0082](0082-closed-missions-have-a-page-of-their-own.md): what a closed mission left
  is in Worktrees, and the mission in History; nothing of it is in the rail or the list.
- Date: 2026-12-25

## Context

Closing a mission keeps a worker whose work is not proven to be in its base. Its
coordinator is gone, so that stopped worker went to **On their own**, for ever:
six of them were found on one machine, days after their missions. That section is
for sessions nobody ranked. A worker with a mission in its record is not one, and
its name alone does not say why it is there.

Two of the six had their commits in a release merged into the default branch.
volee did not see it: a release holds the work of several agents, their base was
an older branch, and the release had renamed one of their files.

## Decision

- **A stopped worker that a closed mission left is listed under that mission**, in
  `closed (N)` in the rail and under **Closed missions** in All, folded. It leaves
  **On their own** in the rail, All and the Tree. When the daemon no longer sends
  that mission, the record of the worker names it.
- **So is the stopped coordinator of that mission.** Closing takes its record
  back, and its session stays in the worktree of the mission: the branch
  `mission/<name>` says whose it is. This is for the list only.
- **Never one that runs or waits for the person.** Work that is finished and
  unread stays in what is to read.
- **The lead that asked for the mission does not hold it** (changed in 0.24.3).
  Closing puts what it leaves under that lead. While it lived, the first rule
  ("nor whose lead is listed") kept every such worker as a card of the lead, for
  good, beside its open missions.
- **Folded is not lost**: the selection, the filter, `.` and `space a c` find it,
  and the selection never goes out of sight.
- **Work inside a pull request merged into the default branch is not to read any
  more**, whatever its base: its commits are in the history of the pull request,
  and the default branch of `origin` has the merge. A file moved or removed in the
  pull request does not matter. When nothing of the work is left in it, the work
  stays to read.
- **That proof is for the list only.** Worktrees, `C` and closing a mission judge
  as before: nothing becomes removable by it (ADR 0006).

## Consequences

- A worker that is not proven is still there after its mission: it takes one
  gesture to see it, and it is counted.
- A worker started with no mission, whose lead is gone, stays on its own.
- Work taken over by another agent, or set aside by the person, is still not
  said. That needs a record of its own.
