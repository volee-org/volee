# 0035. Closing a mission deletes the local branches volee created, by proof

- Status: Accepted. Supersedes [0006](0006-delivery-evidence.md) on one point
  only, "volee never deletes a branch", and the line of
  [0028](0028-closing-a-mission-tidies.md) that says branches always stay.
- Date: 2026-12-24

## Context

Each worker gets a branch from `claude -w`. Closing a mission removed the
worktree and left the branch, so a repository collects `worktree-*` branches
whose content is in the base, and the person deletes them by hand, with `-D`
when the merge was a squash: git then checks nothing.

## Decision

Closing a mission deletes a branch with its worktree when **all** of this
holds. Any doubt keeps it, and the account says why.

1. It is a local branch. volee never deletes a remote one.
2. volee recorded that it created it. The name (`worktree-<worker>`) is not a
   proof: anyone can make one. Right before a launch, volee checks that no
   branch has the name and writes that, with the time, in the launch record.
   The branch's reflog must then say that it was created once, between that
   time and the first hook of the session, which already runs in the
   worktree. In eight launches of December 2026 the creation always fell in
   that window, which was at most three seconds wide.
3. Its content is proven in the base, by the rule of 0006: part of it, a merged
   pull request, a merge by volee, or a squash or cherry-pick that leaves
   nothing to add. A base volee only guessed proves nothing.
   For a branch volee created, one more proof counts: a merged pull request
   **held** it. That is the branch of a worker whose commits went into an
   integration branch, which was then changed and squashed. All of this must
   be true: the tip of the branch is an ancestor of the head the pull request
   had when the forge merged it (what the forge says, never a local branch of
   the same name); the pull request is merged, into the same base; its merge
   commit is in the copy of that base from `origin`. volee reads the 100 pull
   requests merged last. When `gh` is missing or does not answer, or one point
   is uncertain, the worktree and its branch stay and the reason is said.
4. No worktree has it checked out.
5. It still points at the commit that was proven. `git update-ref -d
   refs/heads/<branch> <commit>` compares and deletes in one step, so a commit
   that lands in between keeps the branch. Nothing is forced.

An agent often moves to a branch of its own. That branch stays, volee did not
create it; the one its launch made is judged on its own and can go.

The worktree is judged apart from the branch. The proof by a merged pull
request that held the work also lets the worktree go when the branch in it is
the agent's own: the worktree is removed, the branch is kept, and the account
says that volee did not create it. Two more conditions, on top of those above,
for any worktree that goes by this proof:

- the launch volee recorded made the worktree: it is the worker's
  (`.claude/worktrees/<worker>`), and the first line of its own `HEAD` log,
  which git writes when it creates it, falls in the window of point 2. One the
  person made by hand, even at the same place, stays, and so does one without
  that line. In the 30 worktrees of one repository that line had the very
  second of the creation. A worktree an agent made elsewhere has no record,
  and stays;
- its `HEAD` is exactly the tip of its branch: a detached `HEAD` can hold
  commits nothing else keeps.

`--dry-run` and the window of `space a c` name each branch, and whether it goes
or stays and why, before the person confirms. The journal records the name and
the commit, with the proof (the pull request's number when that is the proof),
and both it and the account give the command that brings the branch
back: `git branch <name> <commit>`.

`c` in Worktrees still keeps every branch: it says so, and one key should not
come to do more than it did.

## Consequences

A closed mission whose work landed leaves nothing behind when its workers
stayed on their own branch, and only the branches the agents made when they did
not. Branches of agents launched before 0.22.0 have no record and stay.

The commits of a squashed branch are no longer named by anything once it is
gone. git keeps them for a while (two weeks by default, `gc.pruneExpire`), and
the journal's command works during that time only.

## Alternatives considered

- **Trust the name.** A person's `worktree-x` would go.
- **`git config branch.<name>.volee-created`.** Readable without volee, but it
  writes in the person's repository, and it can only be written after the
  branch exists, so a launch that fails in between leaves no trace.
- **`git branch -d`.** It refuses a squash, and `-D` checks nothing.
