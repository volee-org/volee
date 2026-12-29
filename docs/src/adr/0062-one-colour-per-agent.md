# 0062. Each agent has one colour, chosen once by the daemon

- Status: Accepted. Amends [0061](0061-all-work-is-a-mission.md) (the launch
  record of a mission also keeps its pair of colours). The interface keeps its
  own rule as a fallback for an older daemon.
- Date: 2026-12-27

## Context

An agent had no colour of its own outside the scene of the birds, and there the
interface computed it from a place in its own memory: it changed when volee was
started again, and a new agent took the colour of one that had left. The messages
between agents need a portrait next to each line, and the person asked that a bird
of the messages be the bird of the tree, the same from one day to the next.

## Decision

1. **The daemon chooses the colours of an agent, once**, when it first knows it, and
   writes them down. They are the same after the daemon is started again and after the
   agent ended, until its mission is closed. Who comes or leaves never changes the
   colours of somebody else, and an agent that ended still holds its own: a new one
   does not take them, since the messages of the first are still read.
2. **The rule is one pure function**, `volee_proto::plumage::choose`:
   - Mauve is for a lead. There is no red: red says that an agent waits for the
     person, and nobody wears it.
   - A mission takes a free pair: the coat of its coordinator, and a scarf. The
     coordinator wears the scarf. Its workers carry it too, for whatever shows
     their mission behind them.
   - A worker takes the coat whose nearest taken one is the farthest. Taken are
     mauve, the pair of its mission, and the coats of its mission. The distance
     is the Euclidean one in `OKLab`, between the colours as Catppuccin Mocha draws
     them, whatever the theme: the choice must not depend on who looks.
   - That makes six coats. From the seventh worker on, the same ones come again in the
     same order, with a pale cap.
   - When nobody coordinates a mission in a session of its own, its first agent wears
     the coat of the pair. Most missions have one agent: each is then told from the
     others.
   - Agents of no mission are one group, with no scarf.
3. **Where it is written.** In the launch record when volee launched the agent, and in
   the table `plumages` (migration 14) for a session opened by hand, another AI, or one
   linked elsewhere than where it was launched. A session given another role or another
   mission is chosen again; one whose mission was closed keeps its coat, without the
   scarf.
4. **Where it is shown.** On the birds and in Messages. The cards of the Tree and the
   lists show the state of an agent, not its colours.
   Replaced by [0071](0071-the-tree-is-the-only-screen.md), point 13, for the new tree: the
   cards and the list have the colours too. Since 0.32.0 a card also has the head of the
   agent's bird, on one line, in these colours only (0071, point 23).
5. `UiAgent.plumage` is absent from an older daemon, and read as absent when a newer one
   names a colour this client does not know. The rest of the agent is read.

## Consequences

- The first three or four coats of a mission are far apart, the next ones are closer:
  blue and lavender are hard to tell at a glance. The name is always written.
- Past six open missions a scarf or a coat is worn twice, but never the same pair until
  every pair is.
- A theme maps nine names to nine colours: one that draws two of them alike makes two
  agents alike.
- Agents that already run at the upgrade are given colours once, the oldest first.
- Colours of no open mission are kept for the last 5000 sessions.
- With no database there is no plumage, and the interface follows its own rule.
