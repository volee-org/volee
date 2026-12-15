# 0046. The base of a branch follows one rule

- Status: Accepted
- Date: 2026-12-15

## Context

Every part of volee that compares or merges a branch needs its base: the card,
the finished work, the review, the merge, the Worktrees screen. They did not
agree. The agents view guessed from the branch's reflog and the nearest branch
and ignored `repos.<name>.base`; the Worktrees screen read the configuration,
else the default branch.

A [new user trial](https://github.com/volee-org/volee/blob/v2/docs/v2/new-user-trial.md)
showed the cost (defects D1 and D2). `claude -w` creates its branch from a
commit, so the reflog names no branch. Once a sibling branch was merged into
`main`, `main` was further from the fork than an old unrelated branch, which
became the base: the merge refused and advised checking that branch out.

## Decision

One function, `Git::base_of`, used everywhere. The first of these applies, and
is kept with the base as `base_source`:

| `base_source` | The base |
| --- | --- |
| `config` | `repos.<name>.base` of `config.lua` |
| `upstream` | the other branch the branch tracks |
| `reflog` | the branch the reflog says it was created from |
| `main-checkout` | the branch of the main checkout, when its history holds the commit the branch was created at (`claude -w` forks from there) |
| `remote-default` | the branch `origin/HEAD` names |
| `guess` | the default branch when it holds all of the branch, else the nearest local branch, else the default branch |

A guess never picks a branch that is already merged into another candidate
(the default branch excepted: a long-lived branch may contain it), and on a tie
in the commits the branch adds, the default branch wins.

A guessed base is never used in silence:

- it is shown as a guess wherever the base is shown;
- the merge confirmation says it, and a refused merge says how to set
  `repos.<name>.base` instead of advising a checkout;
- an automatic merge and the merge of an approved mission do not happen on it;
- it is no proof that a worktree's work was delivered.

The confirmation also sends the base it named: a base that changed in between
is not merged into.

## Consequences

- In a repository without a remote, a worker's base is what the main checkout
  has checked out, as long as that branch holds the commit the worker started
  from. Switching the main checkout to such a branch changes the base shown;
  set `repos.<name>.base` to pin it.
- The base of an agent can change while it runs (the main checkout moved). The
  screen follows.
- A branch whose reflog expired skips the `reflog` and `main-checkout` rows.

## Alternatives considered

- Recording the base when volee first sees a branch: volee observes sessions it
  did not start, often after the fork, and the record would be a guess too.
- Only the configuration: every new user would meet a refused merge before
  learning the key.
