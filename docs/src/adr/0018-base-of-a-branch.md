# 0018. The base of a branch follows one rule

- Status: Accepted
- Date: 2026-12-15

## Context

The card, the finished work, the review, the merge and the Worktrees screen
all need the base of a branch, and they must agree. Git records no base:
`claude -w` creates its branch from a commit, so the reflog names no branch,
and guessing by the nearest branch can pick an old sibling, which makes a
merge refuse and advise the wrong checkout.

## Decision

One function, `Git::base_of`, used everywhere. The first of these applies, and
is kept with the base as its source:

| Source | The base |
| --- | --- |
| `config` | `repos.<name>.base` of `config.lua` |
| `upstream` | the other branch the branch tracks |
| `reflog` | the branch the reflog says it was created from |
| `main-checkout` | the branch of the main checkout, when its history holds the commit the branch was created at |
| `remote-default` | the branch `origin/HEAD` names |
| `guess` | the default branch when it holds all of the branch, else the nearest local branch, else the default branch |

A guess never picks a branch already merged into another candidate (the
default branch excepted), and on a tie the default branch wins.

A guess is never used in silence:

- it is shown as a guess wherever the base is shown;
- the merge confirmation says it, and a refused merge says how to set
  `repos.<name>.base` instead of advising a checkout;
- no automatic merge happens on it;
- it is no proof that a worktree's work was delivered.

The merge confirmation also sends the base it named: a base that changed in
between is not merged into.

## Consequences

- Without a remote, a worker's base is what the main checkout has checked out,
  as long as that branch holds the commit the worker started from. Set
  `repos.<name>.base` to pin it.
- The base of an agent can change while it runs; the screen follows.

## Alternatives considered

- **Record the base when volee first sees a branch.** volee observes sessions
  it did not start, often after the fork: the record would be a guess too.
- **Only the configuration.** Every new user would meet a refused merge before
  learning the setting.
