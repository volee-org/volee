# 0054. The birds are a screen of their own, and draw only facts

- Status: Accepted
- Date: 2026-12-24

## Context

The person asked for a view that is a pleasure to look at: every agent a small
bird in a tree. A picture that moves all the time costs a processor and a
terminal, it can hide what needs a decision, and it is tempting to make it
livelier than the truth.

## Decision

**A screen, opened by a key, never by itself.** The other views stay sober. Once it
is closed its scene is dropped, and no timer is left.

**Only facts.** A status comes from the same function as in the other views, and
so do the counts. A message flies because the daemon read it, once, if it is less than
ten seconds old when first seen: older, it is in Messages. A mission leaves
when its closing is recorded. An agent of which nothing is known sits still. Where
the daemon records nothing, nothing is drawn: volee knows that a work is in its
base, and not that a version was released, so an egg hatches at the merge.

**The scene does not know the screen.** `birds/` holds the flock, the moves and the
drawing, in steps of one column by half a row, and knows neither the daemon nor
the terminal. `aviary/` gives it the facts and the keys.

**Characters, not an image.** Pixels are octants or half blocks, so the
picture goes through any multiplexer and over SSH, and text stays text. Octants only
for a terminal known to draw them itself: nothing can be asked of one, and an empty
box is worse than a big pixel. Without true color, or under 80x24, words.

**Few frames.** Ten a second while a bird flies, calls or hatches, five
otherwise, none when nothing can move. A still part of the picture costs nothing: only the
cells that changed are written. Time that passed unseen is not played.

**The film replays what is stored.** `film.read` gives the moments of a period, from the
hook events, the messages, the journal and the closed missions, read when asked and stored
nowhere else. The interface plays them on the same scene in 300 ticks, whatever the period; no
gap takes more than about a twenty-fourth of it, and the clock shows the jump. The sky
gets lighter in eight steps, because each one writes the whole screen again. A
turn ended with a finished work only for the last one of an agent, when the
work is still to read: the daemon does not record it for the earlier ones. The time a
window was last closed is in `seen`, beside the view file.

**An agent before what it launched.** When room is short the chicks leave first,
then the birds shrink. What does not fit is counted on the bottom line.

## Consequences

- The badge and the window of the requests work over the tree as over an agent
  ([ADR 0040](0040-requests-over-the-live-view.md)).
- The messages between agents are read every few seconds while the screen is open
  ([ADR 0044](0044-the-messages-between-agents.md)), and not otherwise.
- `animations = false` applies here: each fact makes a new still picture.
- A terminal that draws octants but is not on the list needs `x` once.

## Alternatives considered

- **Images in the terminal (Kitty, Sixel).** Finer, but lost in most multiplexers,
  and a frame weighs far more.
- **Birds in the Tree view.** The view where one decides would move all the
  time.
- **A tab beside the five others.** It would be one key away from being opened by
  mistake, and it is not a way to work.
