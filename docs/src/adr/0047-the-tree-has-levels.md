# 0047. The Tree has levels, and what does not fit becomes an overview

- Status: Accepted. What the overview and the zoom show is superseded by
  [0055](0055-the-tree-is-a-tree-at-every-level.md); how a level is chosen and kept stands, but for the cards, which
  [0071](0071-the-tree-is-the-only-screen.md) changes.
- Date: 2026-12-24

## Context

The cards of a lead with three missions are wider than any screen: the Tree scrolled
sideways, and what a mission does was never seen at once. The cards also fold what an
agent launched, so nothing showed all of it.

## Decision

- **Three levels**: the overview, one line per agent; the cards, or the indented
  list in a narrow terminal; and the zoom on one mission or one agent.
- **Nothing is folded in a zoom**: it lists every subagent and program volee
  knows of, running then ended. It scrolls up and down only.
- **volee chooses between the first two by what fits**, until the person does with
  `+` or `-`. Their choice wins and is kept in `view.json`
  ([ADR 0046](0046-all-is-a-tree-that-folds.md)); `0` gives it back to volee.
- **The zoom is never chosen by volee and never kept.** It ends when its agent
  leaves the list, or when the person selects an agent that is not in it.
- **The selected agent does not change with the level**, whoever changed it, so a key
  still acts on the agent it was meant for
  ([ADR 0041](0041-keys-follow-what-is-seen.md)).
- **The overview is the table of All**, with other columns.

## Consequences

- The level is worked out from the tree and the size of the view, not from the last
  drawing: two keys typed at once go two levels.
- A tree that grows past the width while it is read turns into lines by itself. The
  title says `overview`, the first line says why the cards are not shown, and `+` brings
  them back; the line is not there when the person chose the overview. Pressed in the half second
  after volee changed the level by itself, `+` and `-` do nothing and save nothing. While
  volee opens, for one second, nothing is such a change.
- The cards still scroll sideways when the person chose them.

## Amended by 0071

[ADR 0071](0071-the-tree-is-the-only-screen.md), points 8 to 12, gives the cards a trunk in the middle, and
they always fit across. What was decided here for cards too wide no longer has a case:

- **volee does not choose the level.** The tree opens on the cards. The overview is there when
  the person asks for it with `-`, and that choice is still kept in `view.json`. No line says
  why the cards are not shown, and no key is held after a change volee made by itself.
- **`0` chooses nothing**, as every digit in front of the tree: there is no choice to give back.
- **Nothing scrolls sideways**, and there is no indented list in a narrow terminal.
- `+` on an agent opens its mission, and `+` again that agent. `esc` and `-` go back by the same steps.

Since 0.32.0 the overview has the signs and the headings of the cards
([0071](0071-the-tree-is-the-only-screen.md), points 21 and 22).

What stands: the three levels, the zoom that is never kept and ends with its agent, and the
selected agent that does not change with the level.

## Alternatives considered

- **Smaller cards.** Twelve agents side by side do not fit at any readable size.
- **A zoom on a lead.** (Done since, with one card per mission: see
  [ADR 0055](0055-the-tree-is-a-tree-at-every-level.md).) It would be every agent whole, one under the other; the overview
  answers the question better.
