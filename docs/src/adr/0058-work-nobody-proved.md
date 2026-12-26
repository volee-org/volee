# 0058. What becomes of work nobody proved is said, not guessed

- Status: Accepted. Amended by [0061](0061-all-work-is-a-mission.md): work that is all there is of
  a mission nobody coordinates is set aside with it, and closes it
- Date: 2026-12-25

## Context

[ADR 0056](0056-what-a-closed-mission-left.md) folds what a closed mission left
under that mission, and says that work taken over by another agent, or that
nobody wants, is still not said. On one machine, six stopped workers stayed in
the lists for days:

- two had their commits in the history of merged pull requests, and left the list
  with 0056;
- three had been carried into them, by `cherry-pick` or by a rebase, some changed on the
  way: no commit and no diff matches any more;
- the work of the last one was nowhere.

Three had been launched by a lead with no mission, and that lead was gone. One was left by
a mission closed by an older volee, which kept no word of it.

## Decision

- **Every worker left behind is in one of four states:** its work landed; somebody
  took it over; it was set aside; or nobody decided yet. The last one is the state of
  a worker nothing was said of, and nothing is done to it.
- **A take-over is noted or deduced, and always shown as such.** Noted: the person,
  or the coordinator of its mission and no agent further up, says who (`volee
  release --taken-by`, or the window that closes the mission). Deduced: each of its own
  commits is in the history of the other branch, or a commit there has the same author,
  the same author date and the same subject. One commit missing, and nothing is deduced. The
  mark means "taken over", never "identical".
- **A take-over is deduced only while the content is there:** at the head of the branch that
  has it, or in the default branch right after the last merge. A branch with the very commits
  in its history has it, unless it undid all of them. For a copy, each commit of the work is
  judged on its own; one that is not there, and nothing is deduced. A commit is not there when
  fewer than half of the lines it added are; when half of the lines it removed are back in their
  file; or when all its files are as they were before it, unless what it wrote in a new file is
  now in another one. A commit with no line to look for (a mode, an image) must have left its
  files as they are, or their mode. Only what the work itself kept is looked for, counted from
  the last of its bases it left: a release that `main` took as one commit is not of the work. No
  file is judged alone: whoever takes a large work over writes some of its files again. In doubt,
  the worker stays listed.
- **Taken over by merged pull requests is landed**, when the default branch of `origin` has
  each merge: the worker leaves the lists, as with 0056.
- **A deduction deletes no branch.** It removes a worktree only on the person's yes,
  never when a mission is closed or a lead tidies. The daemon checks, for each worktree a close
  removes, who asks and that it is of that mission.
- **Nothing is removed on a guessed folder.** An agent works where volee put it, else where its
  session started. The folder of its last command (after a `cd`) proves nothing: closing a
  mission keeps that worktree, and says so. So it does when the session was started again in
  another worktree: either may be its own.
- **What a stopped agent left is read where it works,** by the same rule, not where its last
  command ran. When that is only a guess, it is still listed and proposed.
- **Setting aside is the person's decision.** They do it, or, since 2026-12-26, a lead does as
  they asked it to ([0036](0036-the-lead-merges-and-tidies-on-request.md)), for work under it or
  under nobody. The daemon checks who calls: a coordinator, a worker, another lead, a caller it
  cannot tell and a worktree where it knows no agent are refused. The Journal names the lead. It
  does not say who took the work over: that stays with the person and the coordinator.
- **The checks are the same for both.** The daemon refuses
  uncommitted changes, files git ignores that nothing else holds, an agent or a program
  inside, an open mission, and a branch that moved since it was read. The worktree goes
  without force and the branch always stays; the Journal keeps the commit and the command that
  brings it back. Who took the work over is noted once it is set aside, never by a refusal.
- **The window that closes a mission asks, worker by worker.** Without an answer the work
  stays, under the closed mission. A decision is carried out once the mission is
  closed, and the daemon judges each again.
- **How many of its added lines the default branch has is a hint.** It is shown when nothing
  better is known, computed in the background, and decides nothing.
- **A stopped worker with no mission, whose lead is no longer listed, is folded under the
  name of that lead.**
- **What a closed mission left is not proposed to resume** ([0052](0052-resuming-the-agents-that-were-cut.md)),
  whatever an earlier launch of the same session says.

## Consequences

- A worktree nobody wants takes one gesture, and nothing is lost: its branch is there.
- A work rewritten by its taker (another author, another subject) is not deduced. Somebody says
  it, or the person sets it aside.
- A worker that a mission closed by an older volee left stays where that volee put it. The person
  ends it or sets its work aside.
- A copy of which only a part of one commit was undone (an image, in a commit that also has text) is
  still taken for a take-over. Nothing is deleted on it.
- A work a pull request merged, undid, then wrote over at the same place still leaves the list:
  the conflict looks like work gone further. Its worktree and its branch stay
  ([0035](0035-closing-deletes-proven-branches.md)).
- So does a work that was undone when something else looks like it since: a file it deleted that
  came back under another name, one it renamed that has a third name, a new file whose
  header another new file has, lines that others wrote the same.
- A small commit written again on the way (a version number) is not found, and the worker stays
  listed.
- A noted take-over is a word, not a proof: it never makes work count as landed.
- A lead that starts a new conversation has a new session: its stopped workers go under its
  former name.
- A file git ignores, made in the instant between the last check and the removal, goes with the
  worktree: git itself keeps only what it tracks or sees as new.
- A program or an agent that comes back in that same instant does not stop the removal: its
  folder goes from under it. The branch stays, with every commit.
- `volee mission close` offers no choice per worker: what nothing proves stays.

## Alternatives considered

- **Find in the Journal which mission left a worker of an older volee,** by the names its close
  line gives: a name is not an agent. Another one that has it, in another repository, was
  taken for it, and the next close stopped it.
- **Compare the content only** (`git patch-id`, the merged tree): already done for what
  landed (ADR 0006). It says nothing once the taker changed a line.
- **A threshold on the lines found** ("90% is in main"): it calls work landed that is not.
- **Let the lead set aside on its own:** the person is the one who knows that nobody wants a
  work. The lead's brief says to do it only when they ask, for that very work; volee cannot
  prove who asked, as for a merge.
- **Delete the branch with the worktree:** it costs nothing to keep, and it is the only copy.
