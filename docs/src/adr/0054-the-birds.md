# 0054. The birds are a screen of their own, and draw only facts

- Status: Accepted. Who chooses the side of a mission is amended by
  [0071](0071-the-tree-is-the-only-screen.md), point 9.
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
the badge counts, `n` opens it. The rules are in `idle.rs`, on facts given to them, and read no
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
otherwise, none when nothing can move: every agent is only awake, or its work is in the base. An agent
asleep (its `z`), work to read (its egg shines) and one that is stuck (its `!`) keep the five a second, for as
long as they are there. A still part of the picture costs nothing: only the cells that changed are written. Time that passed unseen is not played.

**The film replays what is stored.** `film.read` gives the moments of a period, from the
hook events, the messages, the journal and the closed missions, read when asked and stored
nowhere else. The interface plays them on the same scene in 300 ticks, whatever the period; no
gap takes more than about a twenty-fourth of it, and the clock shows the jump. The sky
gets lighter in eight steps, because each one writes the whole screen again. A
turn ended with a finished work only for the last one of an agent, when the
work is still to read: the daemon does not record it for the earlier ones. The time a
window was last closed is in `seen`, beside the view file.

**Who leads is higher, and nobody moves without a reason** (since 0.29.0). The tree is an oak with its
trunk in the middle, always. The leads are in its crown. A mission is one bough, on one side: its
coordinator where the bough leaves the trunk, its workers further along it, in one to three rows. Whoever is
of a mission is on that bough, even when nobody coordinates it, or when volee does not know who launched
them: a coordinator that goes and comes back finds its bough on the same side.
A mission has a key, what it was created as, and a name. The bough, its side, its cut, the saved shape, the farewell
and the film go by the key; the name is only read, and a new one moves nothing
([ADR 0068](0068-a-mission-has-another-name.md)). One given while the tree changes is written at the next frame,
in what is being said too. Of two coordinators that could hold a bough, the choice goes by their sessions, never
by their names.
Sessions with nobody above have a bough of their own. Before, the whole tree was planned again at each
change, so a bird that came could send ten others elsewhere, and the eye had to find everybody again.
Now the places are kept (`birds/oak`): a worker that leaves frees its perch, one that comes takes a
perch or lengthens its bough, a mission that closes takes its bough with it, a new one goes where
there is room. Its shape is written as text, so the tree is the same when the screen opens again.

The whole tree is drawn again only when somebody has no place left, when a mission starts and the birds
could be much larger, when folded teams have room again, when the number of leads changes, since the
crown is made for it, or when a coordinator comes to a bough that has no room for one; even then, and in
a window of another size, a mission changes side only if everybody would have to be folded otherwise,
and the birds may be smaller for it. The search is bounded: beyond three missions that come together
they are placed one by one, so a place that exists can be missed. When the window cannot hold the
perches, the teams are folded: the workers are in the nest of their coordinator, and come out once there
is room again.

A closed mission leaves a cut on the trunk: pale with its rings, then brown, then a knot in the bark. It
bears no name, and is never drawn over a bird or a name. A new mission may grow from an old one.

**A change never delays what is known.** Names, states and counts are those of now from the first
frame; only wood and leaves take a moment to follow. Each pixel that differs changes once, and the last
frame is exactly the new drawing, so any key can end it there.

**Only who is there.** A lead with work under it, and whoever is of an open mission, keeps its bird once its session
ended, asleep: Claude Code stops a background session that rested for hours, and the work goes on
without it. It is one rule with the Tree, asked in one place, so the two never disagree (since 0.24.3;
before, a quiet night emptied the top of the tree). The film says the same, until the mission is
closed. Any other session that ended has none: the tree filled with what is over. It is added to the number of the bottom line, so
the birds and that number are always all that the list has.

**A text can be read or it is not there.** A name of at most 24 characters, never cut under 12,
never two that look the same; without room it is left out, and the bottom line says it for the
bird that is chosen. The name of a coordinator is that of its mission, so it goes before those of
the workers: it loses its version (`volee`, or `volee-24` beside `volee-25`), then the worker beside
it loses its name, then only its first words are left. It is never cut inside a word. Short of a column
or two, it goes past its place on the side of the sky and stays whole.

A name that would be on a scarf or on wood goes beside it, on the side away from the trunk or a few lines
lower, where no bird and no other name is: the tree and the birds never move for it. Where the tree is too
tight for a free place, a letter or two may stay on wood. What is behind a letter too close to its colour is
darkened there.

**One bubble, that can be read.** A bubble over each bird had room for one cut line. There is one for
the whole screen, over the birds, with who speaks to whom and three to five lines. It does not follow
the bird: it stays 6 to 15 seconds, by the length of its text, wherever the bird is by then. It is placed where it hides
the least, birds weighed by who speaks, who listens, who is chosen and who waits; a name it would cut is
not drawn. The others wait 30 seconds at most, because a late message reads as a new one, then they
are counted and Messages has them. A question to the person never leaves that way: it is a state,
not an event, and the badge shows it all along. Since a wait may last for hours
([ADR 0065](0065-an-agent-never-waits-in-silence.md)), it does not hide what the person looks at: the card of another bird they
chose is shown beside the bubble, and in its place where the bubble would cover the card, that bird or
who waits. The bottom line then says who waits and why. The birds never move for that. `m` opens the window of a message
([ADR 0044](0044-the-messages-between-agents.md)); no other window was made.

In the film a bubble keeps the same time, so only a few fit: the questions, the messages of a
lead, the last word of each worker to its coordinator, chosen in that order and never two at once.
For them `film.read` gives the first 400 characters of a message instead of its first line. In the same
field, so any interface reads any daemon.

**What an agent launched is in its nest** (since 0.29.0; before, chicks beside it). The nest is the
work, so who works on it is there: what failed first, then what runs, then what ended, then the egg. A
chick beside a bird took the room of an agent, and was the first to go. The panel of the bird that is
chosen says each in words, with how long it has run and the true number of those not listed.

**At work, upright** (since 0.29.0; from 0.24.0 a swallow at work leaned over its nest). Leaning, it hid the first
little one. It bends down only to lay a twig.

**A change is played after it is told** (since 0.29.0). While the whole tree is drawn again, the names
of now are written over the old one. The scene knows two trees: the one of now, which gives
the names, the states and the counts, and the one on its way. Changes that come together are one
movement, those that follow wait for their turn, and when several wait they go twice as fast, then
at once. None is lost: the last picture is the one of the facts.

Before the whole tree is drawn again, the names are still at the places of the tree on screen: at their next
ones they would be on the wrong birds. So **a name never waits more than one second**. When that change brings
somebody who has no place yet, what comes before it ends at once and the new tree starts at the next tick
(a tenth of a second), with the birds of a closed mission leaving over it. When somebody begins to
wait for the person then, or waits and would have no name, nothing moves: the tree of now is there directly.
The counts and the bottom line are right from the first frame in every case.

So it is when a mission, or a worker, takes the place of birds that have yet to leave: under them, its name
would be theirs. It is not written there while they sit, what comes before their leaving ends at once, and
they take off at the next tick. The bottom line says who comes from the first frame. When the one that comes
waits for the person and its name would be hidden so, nothing moves, as above. When the place of its name is
free, the change is played: the name, on red, the bubble and the badge are there from the first frame, and its
bird comes once the others left and its bough has grown, which takes some seconds. Whoever is still listed after its mission closed keeps its name
under it until it leaves.

What a full redraw replaces is not played first: when a closed mission makes room for folded teams, its bough
does not go back before the new tree comes, which has the cut. The eggs of a mission open one after the
other, within a second. Its last words wait for them, since a bubble as wide as the window would cover them, and
leave when its birds take off, once there was time to read them: only then do they stay under 6 seconds.

A question that arrives while everything moves ends the movement. So does any key, which still does its own work: a key that only
skipped would be a key lost.

**The same tree tomorrow** (since 0.29.0). Its shape is in `tree`, beside the view file, written whole
or not at all. It is written once the tree has settled after a change of who has a place in it or of the size of the window,
and at the end for what is not written yet: a terminal that closes, or a `kill`, leaves volee no time to write. Nothing is
written while the tree moves, nor while nothing changes, so it costs nothing at rest. A write that fails is in
the log, and is tried again at the next change. A file that is missing, damaged, too long or of another version gives a fresh
tree; one of another window size gives its cuts, and its sides by the same rule. The film writes nothing. It starts from the same tree without the cuts of
what it tells, and a jump in it shows the tree of that moment without playing it. Only a mission that
was closed by then has a cut, not one that had yet to begin. Of two windows the last one that
changed has its tree kept; one that never showed the birds writes no `tree`, as another one may have kept a newer one.

**The side is shared with the cards** (since 0.31.0, [ADR 0071](0071-the-tree-is-the-only-screen.md), point 9). It is
in `sides.json`, beside the view file, and the oak is told it. The first time, the sides are those of the `tree` that
0.29.0 wrote, so no mission moves. When everybody would have to be folded otherwise, a mission still goes to the other
side here, for this drawing alone: the file and the cards do not change, and the next time the whole tree is drawn again
with room for it, the mission is back on its side.

## What it costs

Measured on 2026-12-24 with release builds (an M1 Max, a terminal of 190x50, three agents
out of five at work, 20 seconds each), 0.23.1 before, this screen after:

| Agents | Tree, before | Tree, after | Birds | Daemon, before and after |
| --- | --- | --- | --- | --- |
| 5 | 1.7 kB/s, 1.1 % of a core | 1.7 kB/s, 0.6 % | 7.3 kB/s, 0.5 % | 0.2 %, 0.2 % |
| 15 | 4.1 kB/s, 0.5 % | 4.0 kB/s, 0.7 % | 22 kB/s, 0.7 % | 0.3 %, 0.4 % |
| 30 | 6.2 kB/s, 0.6 % | 6.2 kB/s, 0.8 % | 47 kB/s, 1.0 % | 0.6 %, 0.7 % |

At 80x24 the birds write 2, 6 and 13 kB/s. Closed, the screen costs nothing: the Tree is
as before, and with everybody at rest not a byte is written in ten seconds. Open, it writes nothing only when
nothing can move, as said above. The film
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

The great oak of 0.29.0, measured on 2026-12-27 on a loaded M1 Max, with release builds without
link-time optimization. First volee itself, about ten sessions with birds at work, some five frames in a
second, its daemon reading them each second; octants, then half blocks:

| Terminal | Of a core | One frame | Written |
| --- | --- | --- | --- |
| 80x24 | 0.25 %, 0.25 % | 0.5 ms, 0.5 ms | 11 kB/s, 8 kB/s |
| 120x40 | 1.0 %, 0.4 % | 2.0 ms, 0.75 ms | 16 kB/s, 15 kB/s |
| 190x50 | 1.9 %, 0.75 % | 3.75 ms, 1.5 ms | 49 kB/s, 44 kB/s |

The most expensive moment is a mission that starts and has the whole tree drawn again: 4.4 % of a core
during 9 seconds, at 190x50 in octants. With everybody at rest the open screen takes 0.1 to 0.5 %; once
it is closed, not a byte is written. The first picture comes 13 to 180 ms after `b`, by the size of the window.

Then against 0.28.0, on 2026-12-28, in half blocks at 280x84 with 24 agents: a lead and 23 workers in seven
named missions, each with a tool call every 1.5 to 3.5 s. One run of each, in slices of 10 s:

| At work | Frames in a second | One frame | Of a core |
| --- | --- | --- | --- |
| 0.28.0, 0 to 40 s | 7.0 | 7.7 kB | 1.9 % |
| 0.29.0, 0 to 40 s | 7.4 | 13.3 kB | 2.6 % |
| 0.29.0, 160 to 200 s | 7.1 | 11.9 kB | 2.0 % |

The first ten seconds are the dearest, 3.7 %. 0.28.0 was not measured past 40 s, so nothing is said of the two after
three minutes. A frame writes more because the birds are larger. Before that run 0.29.0 took 3.9 %: a third of it
went to the places of the names, searched at each frame without need.

With the 23 works finished and not read, the screen does not calm down: five frames a second after 70 s, in both.
That took 0.7 to 1.5 % of a core in 0.28.0 and 1.3 to 2.4 % in 0.29.0, measured before the names were corrected.

Then the drawing alone, with 30 agents, the median:

| Terminal | Octants | Half blocks |
| --- | --- | --- |
| 80x24 | 1.0 ms | 0.3 ms |
| 120x40 | 2.4 ms | 0.6 ms |
| 190x50 | 2.8 ms | 1.0 ms |
| 254x78 | 4.0 ms | 1.3 ms |

To find the places after a change takes 0 to 1.1 ms. One to six missions that come together in a tree of
one to fourteen boughs take 29 ms at worst, 39 ms on a busier machine. This is paid once for each change.

## Consequences

- The badge and the window of the requests work over the tree as over an agent
  ([ADR 0040](0040-requests-over-the-live-view.md)).
- The messages between agents are read every few seconds while the screen is open
  ([ADR 0044](0044-the-messages-between-agents.md)), and not otherwise.
- An agent has the color the daemon chose ([ADR 0062](0062-one-colour-per-agent.md)), through the function
  that gives the one of its portrait and of its name. With a daemon that chose none, that function follows the order of
  the agents: a color may then change when one comes or leaves, and that moves nothing in the tree. Only
  a film gives colors by place, to the agents that are gone.
- Animations switched off apply here at once: what moves ends, a film holds, and each fact makes a new still picture.
- The feathers are a setting ([ADR 0066](0066-settings-volee-writes.md)). `f` asks the daemon for it, as the window of the
  settings does, so that no snapshot on its way brings the old ones back. With no daemon to answer, or an older
  one, the interface writes them itself, as it always does for the pixels, which are not a setting.
- At 80x24 two leads are partly hidden by their first coordinators. Their names, beside them, are not.
- A terminal that draws octants but is not on the list needs `x` once.

## Alternatives considered

- **The tree planned again at each change** (until 0.28). Always the best use of the room, and
  nobody where they were.
- **Images in the terminal (Kitty, Sixel).** Finer, but lost in most multiplexers,
  and a frame weighs far more.
- **Birds in the Tree view.** The view where one decides would move all the
  time.
- **A tab beside the five others.** It would be one key away from being opened by
  mistake, and it is not a way to work.
