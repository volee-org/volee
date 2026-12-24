# The birds

`b` opens another way to look at your agents: a tree at night, where each one is
a small bird. It is there for the pleasure of it, and it says nothing the other
views do not. volee never opens it by itself, and nothing of it runs once it is
closed.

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
| `?` | These keys, and what a bird says |
| `b`, `q`, `esc` | Back to the views |

It is in the menu too: `space u b`. The feathers and the pixels are remembered
in [`tui.json`](configuration.md#tuijson).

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
