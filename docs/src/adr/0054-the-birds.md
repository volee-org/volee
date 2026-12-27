# 0054. The birds are a screen of their own, and draw only facts

- Status: Accepted
- Date: 2026-12-24

## Context

The person asked for a view that is a pleasure to look at: every agent a small
bird in a tree. A picture that moves all the time costs a processor and a
terminal, it can hide what needs a decision, and it is tempting to make it
livelier than the truth.

## Decision

**A screen of its own.** The other views stay sober. Once it
is closed its scene is dropped, and no timer is left.

**It comes by itself when nobody is there** (since 0.25.0; before, only a key opened it). A
window left open says something at a glance from across the room. After five minutes without a
gesture, or the wait the person chose, never included. It covers nothing that is being
done: no window, text, question or view of an agent. What brings the screen back does nothing
on it, because a key pressed to wake a screen was not meant for what it hides; what
follows without a pause goes with it, a key held down and the end of `space a` included. A request does not close the birds, since they show it: the bird calls,
the badge counts, `f2` opens it. The rules are in `idle.rs`, on facts given to them, and read no
clock. The only timer is the wait itself, and there is none with "never".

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

**Who leads is higher.** The leads are on the trunk, a coordinator where the bough of its
mission is born, each of its workers on a twig under it, in one to three rows. The place says the
rank before the size or the name does. At each size of birds the plan is asked
whether everybody holds, with the trunk in the middle, then aside when a mission needs a long
bough, and the biggest size wins. Sessions with nobody above sit on plain boughs, last.

**Only who is there.** A lead with work under it, and whoever is of an open mission, keeps its bird once its session
ended, asleep: Claude Code stops a background session that rested for hours, and the work goes on
without it. It is one rule with the Tree, asked in one place, so the two never disagree (since 0.24.3;
before, a quiet night emptied the top of the tree). The film says the same, until the mission is
closed. Any other session that ended has none: the tree filled with what is over. It is added to the number of the bottom line, so
the birds and that number are always all that All lists.

**A text can be read or it is not there.** A name of at most 24 characters, never cut under 12,
never two that look the same; without room it is left out, and the bottom line says it for the
bird that is chosen. The name of a coordinator is that of its mission, so it goes before those of
the workers: it loses its version (`volee`, or `volee-24` beside `volee-25`), then the worker beside
it loses its name, then only its first words are left. It is never cut inside a word.

**One bubble, that can be read.** A bubble over each bird had room for one cut line. There is one for
the whole screen, over the birds, with who speaks to whom and three to five lines. It does not follow
the bird: it stays 6 to 15 seconds, by the length of its text, wherever the bird is by then. It is placed where it hides
the least, birds weighed by who speaks, who listens, who is chosen and who waits; a name it would cut is
not drawn. The others wait 30 seconds at most, because a late message reads as a new one, then they
are counted and Messages has them. A question to the person never leaves that way: it is a state,
not an event, and the badge shows it all along. `m` opens the window of a message
([ADR 0044](0044-the-messages-between-agents.md)); no other window was made.

In the film a bubble keeps the same time, so only a few fit: the questions, the messages of a
lead, the last word of each worker to its coordinator, chosen in that order and never two at once.
For them `film.read` gives the first 400 characters of a message instead of its first line. In the same
field, so any interface reads any daemon.

**An agent before what it launched.** When room is short the chicks leave first,
then the birds shrink. What does not fit is counted on the bottom line.

## What it costs

Measured on 2026-12-24 with release builds (an M1 Max, a terminal of 190x50, three agents
out of five at work, 20 seconds each), 0.23.1 before, this screen after:

| Agents | Tree, before | Tree, after | Birds | Daemon, before and after |
| --- | --- | --- | --- | --- |
| 5 | 1.7 kB/s, 1.1 % of a core | 1.7 kB/s, 0.6 % | 7.3 kB/s, 0.5 % | 0.2 %, 0.2 % |
| 15 | 4.1 kB/s, 0.5 % | 4.0 kB/s, 0.7 % | 22 kB/s, 0.7 % | 0.3 %, 0.4 % |
| 30 | 6.2 kB/s, 0.6 % | 6.2 kB/s, 0.8 % | 47 kB/s, 1.0 % | 0.6 %, 0.7 % |

At 80x24 the birds write 2, 6 and 13 kB/s. Closed, the screen costs nothing: the Tree is
as before, and with everybody at rest not a byte is written in ten seconds. The film
is the most expensive. The night of `volee demo`, ten birds, 34 seconds, on a terminal that
draws octants (measured on 2026-12-25):

| Terminal | On average | The busiest second | Of a core |
| --- | --- | --- | --- |
| 80x24 | 53 kB/s | 99 kB/s | 2.0 % |
| 100x30 | 56 kB/s | 109 kB/s | 2.8 % |
| 190x50 | 122 kB/s | 235 kB/s | 4.5 % |

With half blocks it is a fifth less. A real night with more birds writes more. Once it
ends, not a byte is written. For it the daemon reads a day in 12 ms out of 20,000 stored events, and a week in
0.6 s out of 200,000.

The levels and the bubble of 0.24.2 were compared with 0.24.1 on the same story, 1,040 frames in
octants: bytes written for each frame.

| Terminal | 14 agents, before and after | 30 agents, before and after |
| --- | --- | --- |
| 80x24 | 2,294, 2,316 | 2,064, 2,165 |
| 120x40 | 2,749, 2,868 | 2,196, 4,953 |
| 190x50 | 4,907, 4,942 | 6,097, 6,379 |

Thirty birds at 120x40 cost more because they are larger: the levels leave room for the size above. A week with 2,100 messages, all long, makes a
film of 1.2 MB instead of 0.8 MB at most.

## Consequences

- The badge and the window of the requests work over the tree as over an agent
  ([ADR 0040](0040-requests-over-the-live-view.md)).
- The messages between agents are read every few seconds while the screen is open
  ([ADR 0044](0044-the-messages-between-agents.md)), and not otherwise.
- `animations = false` applies here: each fact makes a new still picture.
- At 80x24 two leads are partly hidden by their first coordinators. Their names, beside them, are not.
- A terminal that draws octants but is not on the list needs `x` once.

## Alternatives considered

- **Images in the terminal (Kitty, Sixel).** Finer, but lost in most multiplexers,
  and a frame weighs far more.
- **Birds in the Tree view.** The view where one decides would move all the
  time.
- **A tab beside the five others.** It would be one key away from being opened by
  mistake, and it is not a way to work.
