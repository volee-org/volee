# 0046. All is a tree that folds, and what is folded is remembered

- Status: Accepted
- Date: 2026-12-24

## Context

All was one flat list, the most urgent first. With a lead, three missions and
twelve agents, nothing said who worked for whom, and the list could not be made
shorter.

## Decision

- **Every agent is listed under the one that leads it**, in one table. Only the name
  moves with the depth. The sessions on their own come last, under a heading,
  or before the trees less urgent than them when one of them waits.
- **Nobody is left out.** Agents that lead each other in a circle are listed
  too, their lead on top, and a link that would make such a circle is neither
  offered nor accepted.
- **The name is the last thing a narrow screen drops**: the changes, the
  context, the time, the repository, then the state go before it.
- **Most urgent first stays, between neighbours**, and a branch where someone waits
  comes before the others. The header and Messages still say what waits, whatever
  is on screen.
- **`←` folds, `→` unfolds**, as in the rail. A folded row says how many agents it
  hides and turns red when one of them waits: a fold never hides a request.
- **The selection is never hidden.** A fold that holds the selected agent is shown
  open while it is selected; the fold itself does not change. So a selection that
  moves by itself to what waits is always on screen, and the keys act on what is
  seen ([ADR 0041](0041-keys-follow-what-is-seen.md)).
- **The filter ignores the folds** and shows what is above each match. The arrows
  stop on matches only.
- **The folds are state, not configuration**: `view.json` in the state directory, written by
  the interface alone. A file that cannot be read is no fold at all.

## Consequences

- Two windows open at once each write the file: the last one that folds wins.
- The fold of a session that is not listed any more is kept, up to 200 of them:
  it may come back.
- `volee ls` keeps its flat list, for scripts.
