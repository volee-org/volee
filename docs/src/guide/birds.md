# The birds

`b` opens another way to look at your agents: a tree at night, where each one is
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
| The biggest, with a crest, at the top | A lead |
| Where a branch is born, with a scarf in the color of its mission | A coordinator, or the one agent of a mission |
| Lower, on a small branch of its own with its nest | A worker |
| On a plain branch at the bottom, with nobody above | A session on its own |
| A chick beside a bird | Something it launched, still running or just ended |

The tree reads from the top: who leads is above who is led. A mission is a branch,
with its coordinator where it is born and its workers under it, in two or three rows when
there are many. With two leads, the missions of each are on its side as long as
the birds do not have to shrink for it. The one agent of a mission is alone on its branch, where a coordinator
would be. A mission of several agents without a coordinator has its name at the
empty place. The sessions outside a mission share the last branches. A bird
keeps its color until its mission is closed, whoever comes or leaves, and has the same in
[Messages](interface.md#between-agents).

A lead with work under it, and everybody in an open mission, keeps a bird when the session ends: it sleeps. Claude Code
stops a session that rested for some hours, and the mission is still there. Once a mission is [over](interface.md#the-missions-that-are-over) and you read what came of it, its birds leave, as it leaves the Tree. Any other session that
ended has no bird: the tree is for who works, waits for you or rests. It is counted on the bottom line (`+2 in All`) and listed in All (`2`).

A name is there when it can be read. A long one loses what its mission already says
(`login-tests` in the mission `login` is `tests`), and one with no room is left out,
a worker's before that of a mission:
the bottom line has the whole name of the bird you choose, and who leads it.

| What it does | What it means |
| --- | --- |
| It weaves its nest | At work. Each commit of its branch is a twig |
| It sleeps, a `z` above | At rest, or its session ended |
| It turns red, flaps and calls | It waits for you; the bubble says for what |
| Its feathers stand on end | It failed |
| It sits by an egg | Finished, to read |
| The egg opens, a chick wears half of the shell | Its work is in the base |
| It flies to another with an envelope | A message; [the bubble](#what-they-say) says it |
| Birds leave in a V | Their mission was closed |

A session that said nothing yet just sits there.

## What they say

One bubble at a time, large enough to be read: who speaks to whom, then up to three lines in a
small window and five in a larger one. It covers what matters least, never the name of a bird by
half. Under 100 columns it takes the whole width, at the top or at the bottom.

It stays six seconds at least and fifteen at most, as long as its text takes to read. The other messages
wait for their turn, and the frame says how many (`+2`). After half a minute it would no longer be news:
the bottom line counts it (`+3 in Messages`), and it is in Messages (`3`).

`m` opens the whole message of the bubble; with no bubble, the last one of the bird you chose. What
the bird you chose says stays on screen until you choose another.

A question to you is a red bubble, shown when no message speaks, and at once for the bird you
chose. It never expires, and the badge says all along that somebody waits.

## Keys

| Key | Effect |
| --- | --- |
| `↑↓←→` or `hjkl` | `↑` goes to who leads, `↓` to who is led, `←` `→` along the branches; a click chooses a bird too |
| `↵` | [Open its conversation](interface.md#the-live-view) in NORMAL, `i` in INSERT; closing it returns to the tree |
| `m` | The [whole message](#what-they-say) of the bubble, or the last one of the bird |
| `p`, `shift+enter` | Its pane, in your multiplexer |
| `n`, or a click on the badge | [What waits for you](interface.md#what-waits-for-you-while-you-are-in-an-agent), over the tree |
| `f` | The feathers: swallow, pompon, nightingale |
| `x` | What it is drawn with: chosen by volee, octants, half blocks, words |
| `r` | [The film](#the-film) |
| `?` | These keys, and what a bird says |
| `b`, `q`, `esc` | Back to the views |

The feathers and the pixels are remembered
in [`tui.json`](configuration.md#tuijson).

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
[`tui.json`](configuration.md#tuijson); `birds_after` in
[`config.lua`](configuration.md#animations-and-theme) wins over it. While the terminal does not have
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
stays: what waits for you now is one key away. With `animations = false`, it does not
play by itself: the arrows go through it.

## When there are many

Birds shrink so that everybody stays in the window: nothing scrolls sideways.
The chicks go first, because an agent and its name matter more; the bottom line
still counts what the chosen one launched. When the tree is full, the
bottom line says how many agents are left out: they are in All (`2`).

## Your terminal

The drawing needs true color. With octants, each character holds eight
pixels; with half blocks, two. volee uses octants where it knows that the terminal
draws them itself: Ghostty since 1.2, outside a multiplexer. Anywhere else it
takes half blocks, which every font has. If yours draws octants, press `x`
once; empty boxes mean that it does not.

Without true color, or in a window under 80x24, the same tree is a list in words,
with the same keys.

`animations = false` in [`config.lua`](configuration.md#animations-and-theme)
stops everything that moves: the picture is still right, and changes when a
fact does. A message is then a still bubble, for the time it takes to read.

The decision is [ADR 0054](../adr/0054-the-birds.md).
