# 0055. The Tree is a tree at every level

- Status: Accepted. The cards, and what gives way when room is short, are superseded by
  [0071](0071-the-tree-is-the-only-screen.md); the overview and the zoom stand.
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
  Amended by [0071](0071-the-tree-is-the-only-screen.md), point 12: every lead is there.

## Amended in 0.26.0

The person did not see how to zoom, nor what for: on a lead the key answered that it does
nothing, and the keys were far from the card.

- **A lead is zoomed on.** One card per mission, with its goal, its counts and the names and
  states of who works there. ADR 0047 refused it because it would have been every agent whole,
  one under the other; one card per mission is not.
- **The selected card says its keys**, two or three, those that act here and now
  ([ADR 0041](0041-keys-follow-what-is-seen.md)). Where the selected agent is a line, the
  frame says them.
- **The panel under the view is there only for the person**: a request, an agent that waits
  for them, work or a result to read, the closed missions. It takes the lines of what it says,
  two fifths of the screen at most, and gives the room back. The level is chosen as if it were
  not there, so that a request does not turn cards into lines. It moves no selection, and a
  key typed as it opens answers nothing for half a second, as before.
- **What the panel said of an agent at rest** is on the card that `o` opens, and beside the
  rail on a wide screen. Where its last message is goes on the bottom line.

## Amended in 0.27.0

`+` on a mission taught nothing: a state, a name, `322 commits` against `main` on each card
and `13 done` for subagents, with three quarters of the screen empty.

- **A larger card is sentences, not fields**, in one order: the state, what it is for, what it
  does or said last, what it waits for and from whom, what became of its work, what still runs.
  They are whole, on as many lines as they take. A line that would teach nothing is not there:
  no raw command, no count of what is done, no number of commits that is not the agent's own.
- **The mission says where it is**: its objective, the last words of its coordinator, who
  waits for the person, and whether it is published. `Ready to merge.` is said only when all
  of it is known, and `Merged` only when every repository of the mission is. A branch nobody
  listed works on says nothing. This holds with and without actions.
- **The last words come from the daemon** (`last_said`): the first one or two sentences of the
  newest message that teaches something, by a rule on their length and no list of words, over
  five turns. No model is asked. They may quote anything, so they are bounded, without control
  characters, and never logged.
- **On few lines a mission is not reduced to a line any more**: it is what is read first, and
  its agents are one scroll away. A lead still is, for the room of its missions.

## Amended by 0071

[ADR 0071](0071-the-tree-is-the-only-screen.md) draws the cards around a trunk, and changes what is said
here of them:

- **The cards in the middle did change.** They have a plan of their own, in `trunk/`. The overview
  and the zoom still share the one of `layout.rs`. At each level the drawing, the arrows, the
  points and the scrolling read one plan, as decided here.
- **The overview has every lead**, one under the other, with the sessions on their own below. It
  is there only when it is asked for: no request, and no panel, turns cards into lines or back.
- **An agent that would like an opinion** ([0072](0072-an-agent-asks-what-you-think.md)) has `◐` at the end
  of its line. Its two columns are always kept, so that nothing moves when it comes or goes.
- **On the overview a name has the colour of its agent**, but for one that waits for the person,
  which stays red.
- **`+` goes by steps**: the mission of the selected agent, then that agent.

## Amended in 0.32.0

[ADR 0071](0071-the-tree-is-the-only-screen.md), point 22: on its side, the missions of a
lead come before those nobody leads, which are under a heading of their own, as the sessions
on their own are. A mission still never changes side.

## Alternatives considered

- **The indented list of narrow terminals for the overview.** It is a tree too, but one
  column: four missions of three workers take 17 lines where 8 do.
- **Smaller cards for the overview.** Twelve frames side by side fit no readable screen.
- **Scrolling sideways.** A person does not look for what is at the right.
