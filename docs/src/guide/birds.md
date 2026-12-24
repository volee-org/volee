# The birds

`b` opens another way to look at your agents: a tree at night, where each one is
a small bird. It is there for the pleasure of it, and it says nothing the other
views do not. volee never opens it by itself, and nothing of it runs once it is
closed.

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
| Near the trunk, with a scarf in the color of its mission | A coordinator |
| On the branch, in a color of its own | A worker, or a session on its own |
| A chick beside a bird | Something it launched, still running or just ended |

A mission is a branch. The sessions outside a mission share the last ones. A bird
keeps its color for as long as the screen is open, whoever comes or leaves.

| What it does | What it means |
| --- | --- |
| It weaves its nest | At work. Each commit of its branch is a twig |
| It sleeps, a `z` above | At rest |
| It turns red, flaps and calls | It waits for you; the bubble says for what |
| Its feathers stand on end | It failed |
| It sits by an egg | Finished, to read |
| The egg opens, a chick wears half of the shell | Its work is in the base |
| It flies to another with an envelope | A message; the bubble shows its first line |
| Birds leave in a V | Their mission was closed |

A session that said nothing yet just sits there.

## Keys

| Key | Effect |
| --- | --- |
| `↑↓←→` or `hjkl` | The nearest bird that way; a click chooses one too |
| `↵` | [Open the agent](interface.md#the-live-view); the back key returns to the tree |
| `p`, `shift+enter` | Its pane, in your multiplexer |
| `f2`, or a click on the badge | [What waits for you](interface.md#what-waits-for-you-while-you-are-in-an-agent), over the tree |
| `f` | The feathers: swallow, pompon, nightingale |
| `x` | What it is drawn with: chosen by volee, octants, half blocks, words |
| `r` | [The film](#the-film) |
| `?` | These keys, and what a bird says |
| `b`, `q`, `esc` | Back to the views |

It is in the menu too: `space u b`. The feathers and the pixels are remembered
in [`tui.json`](configuration.md#tuijson).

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
fact does.

The decision is [ADR 0054](../adr/0054-the-birds.md).
