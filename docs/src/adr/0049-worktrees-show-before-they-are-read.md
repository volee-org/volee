# 0049. The worktrees show before they are read, and what shows is no proof

- Status: Accepted
- Date: 2026-12-24

## Context

The Worktrees view stayed on "reading the worktrees…" for 20 to 34 seconds
with 40 to 57 worktrees, which reads as broken. The daemon answered once every
row was read whole. Measured on a repository of 60 worktrees, with a forge that
takes one second to answer: 35 seconds, of which 31 waiting for `gh pr list`,
asked once for each worktree, two at a time. Without a forge: 4.5 seconds. With
40 worktrees in 12 repositories: 29 seconds. On a loaded machine: 38.

A list that shows before it is read is a risk of its own: a row half read, or
kept from an earlier reading, could let a worktree go whose work did not land
([0006](0006-delivery-evidence.md)).

The daemon also did not look at the programs in a worktree. The interface and
the command did, so another client of the socket could remove one from under a
running program.

## Decision

- **The rows come first.** `worktrees.list` takes `now`: it answers at once
  with what is known and says whether it is still `reading`; the interface asks
  again until it is not. The rows are there as soon as git names the worktrees,
  then git's facts complete them, then the forge's. Without `now`, as closing a
  mission and older clients ask, the answer waits until everything is read.
- **A name costs no reading.** With `names`, `worktrees.list` says which
  worktrees there are and reads nothing of them. `volee tidy` finds by it the one
  it is given, which the daemon then reads and judges alone.
- **One call for the pull requests of a repository.** The last 500 are listed
  in one call, without their checks. A branch that list cannot speak for,
  because it does not go back far enough, is asked about alone. A forge that
  fails is not asked again for each branch. What it said serves the view for 30
  seconds, never a removal.
- **What waits is bounded.** Four repositories are listed at once, eight
  worktrees read at once, and at most four git and two `gh` commands run, each
  with its deadline. A repository where git does not answer in time costs one
  such wait, not one for each of its worktrees. Each repository waits for its
  forge on its own.
- **The last list is kept** and shown while the next one is read. A worktree
  whose branch, commit or agents changed starts over; one that is gone leaves.
- **What shows is no proof.** A row says `unread` until it was read whole, and
  one nothing was read of has a reason to stay, for every client. The proof is
  read at the moment of the action: `worktrees.tidy` reads that worktree again
  from git and the forge, and uses nothing the list kept.
- **What could not be read keeps the worktree.** When git does not say what is
  uncommitted, the row says so, where it used to pass for clean.
- **The daemon looks at the programs**, right before it removes, whoever asks.
  A machine it cannot read keeps the worktree.

## Consequences

- On the same repository: the rows in under 0.1 second, loaded machine
  included, git's facts in 4.6 seconds, everything in 4.6 (loaded: 8.2).
- The person can press `c` on a row that still reads, when git already proved
  it landed. The removal then takes the time of a whole reading of it.
- A pull request merged on the forge can take 30 seconds to show.
- With more than 500 pull requests, the branches older than those are still
  asked one by one, after the rest.

## Alternatives considered

- **Only make it faster:** a slow network or a large repository would bring
  the empty screen back.
- **Push each row to the client:** a second kind of message on the socket, for
  a list read a few times a day.
- **Refuse `c` until a row is read whole:** one slow forge would hold back what
  git alone proves, and it is not what protects: the second reading does.
