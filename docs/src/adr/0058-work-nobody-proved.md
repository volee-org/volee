# 0058. What becomes of work nobody proved is said, not guessed

- Status: Accepted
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
- **Taken over by merged pull requests is landed**, when the default branch of `origin` has
  each merge: the worker leaves the lists, as with 0056. A branch that has the commits and
  undid them did not take them over.
- **A deduction deletes no branch.** It removes a worktree only on the person's yes,
  never when a lead closes a mission or tidies.
- **Setting aside is the person's alone.** The daemon checks who calls. It refuses
  uncommitted changes, files git ignores that nothing else holds, an agent or a program
  inside, an open mission, and a branch that moved since it was read. The worktree goes
  without force and the branch always stays; the Journal keeps the commit and the command that
  brings it back.
- **The window that closes a mission asks, worker by worker.** Without an answer the work
  stays, under the closed mission. A decision is carried out once the mission is
  closed, and the daemon judges each again.
- **How many of its added lines the default branch has is a hint.** It is shown when nothing
  better is known, computed in the background, and decides nothing.
- **A stopped worker with no mission, whose lead is no longer listed, is folded under the
  name of that lead.**
- **The Journal says which mission left a worker of an older volee.** Its close line names
  those it kept. It is noted on the launch only when a single mission names it, the
  worker was launched before that close, and no other session has its name. Else it stays
  as it was.
- **What a closed mission left is not proposed to resume** ([0052](0052-resuming-the-agents-that-were-cut.md)),
  whatever an earlier launch of the same session says.

## Consequences

- A worktree nobody wants takes one gesture, and nothing is lost: its branch is there.
- A work rewritten by its taker (another author, another subject) is not deduced. Somebody says
  it, or the person sets it aside.
- A noted take-over is a word, not a proof: it never makes work count as landed.
- A lead that starts a new conversation has a new session: its stopped workers go under its
  former name.
- `volee mission close` offers no choice per worker: what nothing proves stays.

## Alternatives considered

- **Compare the content only** (`git patch-id`, the merged tree): already done for what
  landed (ADR 0006). It says nothing once the taker changed a line.
- **A threshold on the lines found** ("90% is in main"): it calls work landed that is not.
- **Let the lead set aside:** the person is the one who knows that nobody wants a work. It
  can be opened later in one place, the function that judges who asks.
- **Delete the branch with the worktree:** it costs nothing to keep, and it is the only copy.
