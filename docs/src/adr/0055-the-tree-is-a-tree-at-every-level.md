# 0055. The Tree is a tree at every level

- Status: Accepted
- Date: 2026-12-25

## Context

[ADR 0047](0047-the-tree-has-levels.md) gave the Tree three levels. Only the cards were a
tree: the overview was the table of All with other columns, and the zoom was text, with the
whole goal, the last words of the agent and everything it ever launched. The person found
the zoom too detailed, and lost the tree both when going out and when going in.

## Decision

- **Out, a compact tree.** One line per agent: the lead, the missions side by side under
  it, the workers of each stacked under it. Missions that do not fit in the width go on
  another row, linked to the lead by a line along the left edge. It never goes sideways.
- **In, a tree of larger cards.** The mission and its workers under it, in as many rows as
  needed. A worker zoomed on is one large card, still under its mission.
- **A larger card is short.** The state, what the agent is for on one line, the changes, all
  that runs, and a count of what is done. The whole goal and the conversation are in the
  card that `o` opens. The detailed list is All.
- **The cards in the middle do not change.**
- **One plan for the three levels.** `layout.rs` says where each agent goes and the
  corners of its link. The drawing, the messages that travel, the arrows, the wheel and the
  scrolling read that same plan, so they cannot disagree.
- **What is out of sight is said.** The frame counts the agents above and below, those cut
  by the edge included, and says in red how many of them wait for the person; the cards and
  the outline that replaces them on a small screen do the same.

How a level is chosen, kept and protected from a key typed too early stays as in ADR 0047.

## Consequences

- A color says a state, the same at the three levels. On a line, the name of an agent that
  waits for the person is red as well as its mark.
- The arrows follow the drawing in the overview and the zoom: sideways to the mission or
  the card beside, down a column. In the overview they went line by line.
- The overview has no column for the age, the changes and what ended: All and the cards do.
- On few lines (80x24), a zoomed mission with nothing running is one line, so that its
  workers are on screen.
- A tree with no lead, or a lead with workers and no mission, is one column under its root;
  a single worker beside missions hangs from the lead as they do.
  Sessions on their own are side by side, with no link.
- Only the tree of the selected agent is shown, as before: another lead has its own.

## Alternatives considered

- **The indented list of narrow terminals for the overview.** It is a tree too, but one
  column: four missions of three workers take 17 lines where 8 do.
- **Smaller cards for the overview.** Twelve frames side by side fit no readable screen.
- **Scrolling sideways.** A person does not look for what is at the right.
