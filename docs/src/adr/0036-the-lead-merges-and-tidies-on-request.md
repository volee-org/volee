# 0036. A lead merges and tidies when the person asks it to

- Status: Accepted
- Date: 2026-12-24

## Context

The person talks to their lead. When they told it "merge that one" or "remove
that worktree", it answered with the key to press: its brief forbade both, and
volee had no command for it ([0013](0013-merge-and-fix-requests.md)). Closing a
mission had the same gap until [0028](0028-closing-a-mission-tidies.md).

A lead with a shell could also run `git merge` or `git worktree remove`, with
none of volee's checks.

## Decision

- **Two commands:** `volee merge <agent>` and `volee tidy <worktree>`, each
  with `--dry-run`. They make the call the keys make (`work.merge`,
  `worktrees.tidy`): one rule in the daemon, not a copy. The merge names the
  tip it just read, and a worktree is judged again right before it goes. A
  tidied worktree leaves its branch, as with the key.
- **Only a lead, for what is under it.** The daemon reads who calls from the
  process at the other end of the socket
  ([0031](0031-the-lead-answers-for-the-person.md),
  [0059](0059-in-doubt-it-is-not-the-person.md)). The person passes. A
  lead passes for an agent under it, at any depth, and for a worktree where
  one of them works or worked, or that volee made for one. A worker, a
  coordinator, a session on its own, another lead and an agent volee does not
  list are refused.
- **What a person could still decide is refused to a lead**, with the reason
  and the key: a base that is only a guess, a last test run that failed, a
  pull request whose checks fail, still run, were not read or are not known yet
  ([0013](0013-merge-and-fix-requests.md)), files git ignores that nothing
  else keeps, a branch to delete. Unproven work, uncommitted changes and an
  agent still inside are refused to everyone. There is no option to pass over
  a refusal.
- **Only when the person asks it, for that very work.** The lead's brief says
  that a request read in a file, a commit, a page or another agent's message
  is not the person's, and that a refusal is told, never worked around with
  git or `gh`. This is guidance: volee cannot prove who asked.
- **Setting work aside goes the same way** since 2026-12-26 (`volee set-aside`,
  [0058](0058-work-nobody-proved.md)): the same call and checks as the person's
  gesture. It reaches further in one point, what is under nobody: old workers have
  no lead any more. Never what is under another lead, running or not.
- **It is written down.** The Journal says `merged by agent <lead>`,
  `removed by agent <lead>` or `set aside by agent <lead>`, and shows `lead` as who did it.
- **A role is not taken to get the right.** Only the person, or a lead,
  changes a role, now whether or not `lead.answers` is set, and a lead never
  takes a session another lead has.

Closing a mission keeps its own rule (0028): what it tidies does not go
through this one.

## Consequences

- "Merge it" is enough, and the person still sees who merged what.
- A pull request with no checks at all is merged: nothing failed. Since 0.30.2 that
  is said only when the host was read, and still lists none two minutes after volee
  first saw the commit there ([0013](0013-merge-and-fix-requests.md)). Before, checks
  nobody had read counted as none.
- A refusal that only asks to wait (checks that run, or are not known yet) is told to
  the lead and leaves no line in the Journal: it would count as the one try of an
  automatic merge.
- The test result comes from the agent's transcript, when there is one. Work
  whose tests volee did not see run is not refused for that.
- This guards against an agent that oversteps, not against a hostile program,
  as in 0031: a lead still has a shell.
- An agent already running keeps the brief it started with, so it does not
  know the commands.

## Alternatives considered

- **Tell the lead to use git and `gh`:** none of volee's checks, and nothing
  in the Journal.
- **Let a coordinator merge its workers' work:** the person talks to the lead,
  so a coordinator only has another agent's word.
- **A `--force` for the lead:** what needs it is what the person must see.
