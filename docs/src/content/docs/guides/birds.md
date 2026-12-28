---
title: The birds
description: The same agents, drawn as birds in an oak at night. What each bird tells you, and how to change it.
---

`b` shows your agents as birds in a great oak at night. It is there for the pleasure of it: it says
nothing that the other screens do not.

It says nothing false either. **All that moves is a fact**: a bird that weaves is an agent at work,
an envelope is a message that was sent.

To see it with no agent at all, run `volee demo`, then press `b`.

<!-- PICTURE: the animation docs/src/images/tour/birds.gif, or the oak of the site. -->

## Who is who

| The bird | Your agent |
| --- | --- |
| The biggest, with a crest, at the top of the trunk | A [lead](roles.md), in charge of the others |
| At the start of a branch, with a scarf | A coordinator, in charge of one goal |
| Further along the same branch, by its nest | A worker of that goal |
| Alone at the start of a branch | The only agent of its mission |
| On a branch without a ribbon | An agent you opened yourself |
| A little one in a nest | Something an agent launched: a helper, a command |

One branch of the tree is one mission, with a ribbon in its color. An agent has the same color in
Messages and here, and keeps its place on the tree from one day to the next.

## What a bird tells you

| It | Your agent |
| --- | --- |
| Turns red, flaps and calls | Waits for you |
| Weaves its nest | Works. Each commit adds a twig |
| Sleeps, with a `z` | Rests, or has ended |
| Stands proud beside an egg | Has finished: there is something to read |
| Has a chick that wears half of the shell | Its work is merged |
| Has its feathers on end | Failed |
| Flies to another with an envelope | Sends it a message |

When a mission is closed, its birds leave in a V.

## Move around

| Press | To |
| --- | --- |
| `↑` `↓` `←` `→` | Go to the bird above, below, or along the branch |
| `↵` | Open its conversation |
| `n` | Open what waits for you |
| `m` | Read the whole message of the bubble |
| `esc` | Come back |

`?` lists the others. They are all in [Keys](../reference/keys.md#birds).

## See what you missed

`r` plays, in half a minute, what happened since you last closed volee: who worked, who called you,
what was merged. `space` stops it, `←` and `→` go from one moment to the next, and `+` goes further
back, up to a week.

## When they come by themselves

After five minutes without a key, the birds come, as a screen saver does. Any key brings your screen
back, and does nothing else. They never come over a window, a text you are writing, or the
conversation of an agent.

`space`, `u`, `b` changes the time, or says *never*.

## Change how they look

- `f` changes the feathers: swallow, pompon or nightingale.
- `x` changes how they are drawn. Use it if you see empty boxes.
- To stop all that moves: *animations*, in the settings (`,`). The picture stays true, and still.

They need a terminal with true color, of at least 80 columns and 24 rows. Without that, you get the
same agents as a list in words, with the same keys.

## Next

[Make it yours](make-it-yours.md): the colors, the sounds, and when volee calls you.
