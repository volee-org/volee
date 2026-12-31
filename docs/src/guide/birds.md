# The birds

`b` opens another way to look at your agents: a great oak at night, where each one is
a small bird. It is there for the pleasure of it, and it says nothing the other
views do not. It also comes [by itself](#by-themselves) when nobody has touched volee for a
while. Nothing of it runs once it is closed.

<figure class="tour">
  <img src="../images/tour/birds.gif" alt="volee demo: the birds, then the film of a night, from a mission at work to the dawn">
  <figcaption><kbd>b</kbd> opens the birds of <code>volee demo</code>, <kbd>r</kbd> plays its night.</figcaption>
</figure>

Everything that moves is a fact. A bird that weaves is an agent at work, an
envelope is a message that was sent.

## Who is who

| Bird | Agent |
| --- | --- |
| The biggest, with a crest, at the top of the trunk | A lead |
| Where a branch leaves the trunk | A coordinator, with a scarf in the color of its mission; or the one agent of a mission, without it |
| Further along the branch, beside its nest | A worker |
| On a branch without a ribbon, with nobody above | A session on its own |
| A little one in a nest | A subagent or a command, still running or just ended |

The tree reads from the top: who leads is above who is led. The trunk is always in the
middle. A mission is one branch, on one side: missions alternate right and left. A ribbon in the
color of the mission is tied where its branch starts, beside its coordinator; its workers are
further along, in two or three rows when there are many. The one agent of a mission is
alone on its branch, where a coordinator would be. A mission of several agents without a coordinator has its name at the
empty place. The sessions outside a mission share branches, three on each; folded in one nest, they have
one name, `no mission`, or their own when there is only one. A bird
has the color its agent has everywhere in volee, its portrait and its name in
[Messages](interface.md#between-agents) included. It keeps it until its mission is closed, whoever
comes or leaves. In a mission of more than six workers the same colors come again, with a pale cap on the head.

A lead with work under it, and everybody in an open mission, keeps a bird when the session ends: it sleeps. Claude Code
stops a session that rested for some hours, and the mission is still there. Once a mission is [over](interface.md#the-missions-that-are-over) and you read what came of it, its birds leave, as it leaves the Tree. Any other session that
ended has no bird: the tree is for who works, waits for you or rests. It is counted on the bottom line (`+2 in the list`), and [the list](interface.md#all-as-a-list) has it (`v`).

A name is there when it can be read. A long one loses what its mission already says
(`login-tests` in the mission `login` is `tests`), and one with no room is left out,
a worker's before that of a mission:
the bottom line has the whole name of the bird you choose, and who leads it.
A mission you [give another name](interface.md#another-name-for-a-mission) has it here at once, in the film too. Its branch, its
side and its colors stay.

| What it does | What it means |
| --- | --- |
| It weaves its nest | At work. Each commit of its branch is a twig |
| Little ones in its nest | What it launched; a red one failed. A command you stopped shows as failed too, as in the other views |
| It sleeps, a `z` above | At rest, or its session ended |
| It turns red, flaps and calls | It waits for you; the bubble says for what, `seems to wait` when volee only guessed it from its last words, and `interrupted` when you stopped it and it did not go on |
| Its feathers stand on end | It failed |
| It stands proud, an egg in its nest | Finished, nobody waits: commits, or a result without one |
| The egg opens, a chick wears half of the shell | Its work is in the base |
| It flies to another with an envelope | A message; [the bubble](#what-they-say) says it |
| Birds leave in a V, and their branch goes | Their mission was closed |

A session that said nothing yet just sits there, awake. So does an agent that asked the one above it: it
waits for that answer, and nothing is asked of you.

Choose a bird that launched something, or a coordinator, and a small panel opens by its nest: each
command in clear and for how long it has run, each worker of the coordinator and what it does. The
last line counts those it has no room for (`+ 4 more`). Who waits for you comes first there, and always
has a place among the little ones you see in the nest.

## A tree that stays the same

A mission keeps its side and its height whoever comes or leaves, so you find a bird where you left
it: closing the screen, the terminal or volee itself, then starting it again, brings back the same
tree. A worker
that leaves frees its place for the next one. In a window of another size the heights are others; the
sides are the same, even when the birds could be larger otherwise, unless the teams would have to be folded.

A mission that closes takes its branch with it, and leaves a cut on the trunk: pale with its rings,
then brown as others close, then a knot in the bark. A new mission may grow from an old cut. Sessions on
their own leave none.

The whole tree is drawn again only when it has to be:

- there is no room left for who comes: the birds get smaller, then the workers fold into the nest of their
  coordinator, and come out once there is room again;
- a mission starts, and the birds can be much larger;
- a lead comes or leaves: the top of the tree is made for their number;
- a coordinator comes to a mission that had none, on a branch without room for it.

What changes takes a moment to follow, and hides nothing: names, states and counts are those of now at
once, and the bottom line says what just happened. A name whose place still has the bird of a closed mission waits
for it to leave, less than a second. Any key, or a click, ends it at once and
still does its own work.

## What they say

One bubble at a time, large enough to be read: who speaks to whom, then up to three lines in a
small window and five in a larger one. It covers what matters least, never the name of a bird by
half. Under 100 columns it takes the whole width, at the top or at the bottom.

It stays six seconds at least and fifteen at most, as long as its text takes to read; only the last
words of a mission may go earlier, once read, when its birds take off. The other messages
wait for their turn, and the frame says how many (`+2`). After half a minute it would no longer be news:
the bottom line counts it (`+3 in Messages`), and it is in Messages (`M`).

`m` opens the whole message of the bubble; with no bubble, the last one of the bird you chose. What
the bird you chose says stays on screen until you choose another.

A question to you is a red bubble, shown when no message speaks, and at once for the bird you
chose. It never expires, and the badge says all along that somebody waits.

When you choose another bird while somebody waits, you see what your bird does beside the red bubble,
or in its place when there is no room for both: the one that waits stays red, and the bottom line says
who it is and why until you choose again.

## Keys

| Key | Effect |
| --- | --- |
| `↑↓←→` or `hjkl` | `↑` goes to who leads, `↓` to who is led, `←` `→` along the branches; a click chooses a bird too |
| `↵` | [Open its conversation](interface.md#the-live-view) in NORMAL, `i` in INSERT; closing it returns to the tree |
| `m` | The [whole message](#what-they-say) of the bubble, or the last one of the bird |
| `p`, `shift+enter` | Its pane, in your multiplexer |
| `n`, or a click on the badge | [What waits for you](interface.md#what-waits-for-you-while-you-are-in-an-agent) and who would like your opinion, over the tree. Once nobody is blocked, the bottom line names who would like one (`◐`). When there is nothing to open there, it says who waits and where: in its terminal, for its lead |
| `f` | The feathers: swallow, pompon, nightingale |
| `x` | What it is drawn with: chosen by volee, octants, half blocks, words |
| `r` | [The film](#the-film) |
| `,` | [The settings](interface.md#settings) of volee, over the tree; closing them shows the birds as they are, and plays nothing again |
| `S` | [The settings of the selected agent](interface.md#the-settings-of-an-agent), over the tree |
| `?` | These keys, and what a bird says |
| `u` | Takes back the last answer you gave, while it did not leave: the bottom line says for how long |
| `b`, `q`, `esc` | Back to what was there: a window they were opened over is as you left it |

The feathers and the pixels are remembered
in [`tui.json`](configuration.md#tuijson). The feathers are also the line `plumage` of the settings: it is
the same choice, and every open volee follows it.

## By themselves

After five minutes without a key or the mouse, the birds come, as a screen saver does.
What you do then only brings back the screen that was there, as it was: a key, a click,
the wheel or a paste does nothing else, and neither does what follows without a pause: a key held down, the end of a
sequence such as `space a`. A
mouse that is only pushed aside brings nothing back.

They never come over a window, a text you are writing, a question, or the view of an agent. A
request that arrives while they are there does not close them: its bird calls you, the badge counts
it, and `n` opens it over them; they go with it. A window that opens by itself is shown.

`space u b` says after how long: 1, 5, 10 or 30 minutes, or never. The choice is kept in
[`tui.json`](configuration.md#tuijson), and is the line `birds at rest` of the [settings](interface.md#settings); `birds_after` in
[`config.lua`](configuration.md#animations-and-theme) says it too, and a choice made here wins over it. While the terminal does not have
the focus, they are drawn once every two seconds at most.

## The film

`r` plays what happened since you were last here in half a minute: who worked, who
called you, what they told each other, the commits, the merges, the missions that
left. It starts where the last window of volee was closed, or a day ago when
volee does not know. The clock is on the bottom line; it runs through the quiet hours, and
the sky follows it, dawn included.

| Key | Effect |
| --- | --- |
| `space` | Pause, and on again |
| `←` `→` | The moment before, the next one; the film holds there |
| `↵` | Open what the moment is about: the message, or the agent if it is still there |
| `+` `-` | A longer time, a shorter one: an hour, 8 hours, a day, a week |
| `0` | From the start |
| `esc` | Back to the birds as they are now |

Not every message has time to be read in half a minute. The bubble says the ones that matter: what you were asked,
what a lead wrote or was told, the last word of each worker to its coordinator, the line of a
closed mission. The others only fly; the arrows stop on each one and say it.

The film shows what the daemon stored and nothing else. A commit is in it when git
printed its line in the agent's session, so a quiet one (`git commit -q`) is not; a
merge is when it was made from volee. A request answered at once is left out. The badge
stays: what waits for you now is one key away. With the animations off, it does not
play by itself: the arrows go through it.

## When there are many

Birds shrink so that everybody stays in the window: nothing scrolls sideways.
Then the teams fold: the workers of a mission are little ones in the nest of their coordinator, each in
its own color, and the one that waits for you still turns red. The arrows and the click still
reach each of them. When the tree is full, the
bottom line says how many agents are left out: they are in the list (`v`).

## Your terminal

The drawing needs true color. With octants, each character holds eight
pixels; with half blocks, two. volee uses octants where it knows that the terminal
draws them itself: Ghostty since 1.2, outside a multiplexer. Anywhere else it
takes half blocks, which every font has. If yours draws octants, press `x`
once; empty boxes mean that it does not.

Without true color, or in a window under 80x24, the same flock is a list in words,
with the same keys.

`animations` switched off in the [settings](interface.md#settings), or `animations = false` in
[`config.lua`](configuration.md#animations-and-theme), stops everything that moves, at once, and a film
that plays holds where it is. The picture is still right, and changes when a
fact does. A message is then a still bubble, for the time it takes to read.

The decision is [ADR 0054](../adr/0054-the-birds.md).
