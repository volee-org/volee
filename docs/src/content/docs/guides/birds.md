---
title: The birds, state by state
description: The same agents, drawn as birds in an oak at night. What each bird tells you, and how to change it.
---

`b` shows your agents as birds in a great oak at night. It is there for the pleasure of it: it says
nothing that the other screens do not.

It says nothing false either. **All that moves is a fact**: a bird that weaves is an agent at work,
an envelope is a message that was sent.

To see it with no agent at all, run `volee demo`, then press `b`.

<!-- PICTURE: the animation of the oak. -->

## State by state

Look at how it stands: the color only confirms it. Each state but the last also has its light, on the branch
under the bird. The word is the one the bottom line gives for the bird you choose.

Three of them need you, and come first.

<!-- PICTURE: birds, the seven states, one small picture for each heading below. -->

### Waiting for you

- **You know it by:** wings that beat without leaving the branch, wide eyes. It is the only one that turns all red. What it asks shows
  in a bubble.
- **Its word:** *waiting for you*, or *seems to wait* when volee only guesses. Red light.
- **Your agent:** wants to run something, or asked you a question.
- **You:** [answer](answer-an-agent.md). `n` opens what it asks.

### Blocked

- **You know it by:** feathers on end, head down, and an orange `!` above it.
- **Its word:** *blocked*. Orange light.
- **Your agent:** was cut by an error, such as the limit of your quota.
- **You:** go and see. `↵` opens its conversation.

### To read

- **You know it by:** chest out, beak up, beside a whole egg that shines in its nest.
- **Its word:** *to read*. Yellow light.
- **Your agent:** has finished, and left commits.
- **You:** [read its work](read-and-merge.md).

### Working

- **You know it by:** the twig it holds in its beak, and bends down to lay in its nest.
- **Its word:** *working*. Green light.
- **Your agent:** is at work.
- **You:** nothing.

### Merged

- **You know it by:** chest out, like the one before, but only half of a shell is left in its nest.
- **Its word:** *merged*. Blue-green light.
- **Your agent:** rests, and its work is in the base branch.
- **You:** nothing. When its mission is over, [close it](tidy-up.md#close-a-mission).

### Resting

- **You know it by:** a ball of feathers, eyes closed, with a `z` that rises.
- **Its word:** *resting*. A faint blue light.
- **Your agent:** ended its turn. Or its session is over, and it keeps its place because its mission is open.
- **You:** nothing, as a rule. **It also sleeps in two cases where there is something to see:** it gave you a result with
  no commit, or it asked the agent above it. The tree says so, with *to read* or *asked*.

### Idle

- **You know it by:** upright, eyes open, and still: no twig, no `z`, no light on the branch.
- **Its word:** *idle*. The tree also says *idle* of an agent that rests.
- **Your agent:** is there, and volee has not heard yet what it does.
- **You:** nothing.

These are the postures of the swallow, the feathers you have at first. With the two others, look at the
nest, the light, the `z` and the `!`: they stay the same.

Do you know the signs of the tree better? [Each sign, with its bird](../reference/signs.md#the-state-of-an-agent).

## Who is who

The size tells the role.

| The bird | Your agent |
| --- | --- |
| The biggest, with a crest, at the top of the trunk | A [lead](roles.md), in charge of the others |
| At the start of a branch, with a scarf | A coordinator, in charge of one goal |
| Smaller, further along the same branch, by its nest | A worker of that goal |
| At the start of a branch, without a scarf | The only agent of its mission |

An agent has the same color in Messages and here. A pale cap tells two agents of the same color apart.

## In the nest

The nest is the work. It grows with each commit, up to twenty.

The little ones in it are what the agent launched: a helper, a command.

| The little one | What was launched |
| --- | --- |
| Calls, beak open | Still runs |
| Eyes closed, low in the nest | Has ended |
| Red, with a cross for an eye | Failed |

When there are too many, a number on the nest says how many more. Choose the bird: a small frame names them, those that failed
first, and says for how long the others have run.

In a small window, the workers of a mission sit in the nest of their coordinator. The one that waits for you
still turns red there.

## The tree

| On the tree | What it is |
| --- | --- |
| A branch with a ribbon | A mission. The ribbon has the color of its coordinator's scarf |
| A branch without a ribbon | Agents outside a mission, such as those you opened yourself: up to three on each |
| Birds that leave together, in a V | Their mission was just closed |
| A pale cut on the trunk | The last mission closed. The cut gets darker with each mission closed after it, then becomes a knot in the bark |
| A bird that flies to another with an envelope | A message from one agent to the other |

A mission keeps its place on the tree from one day to the next, as long as there is room. A new branch may grow from an old cut.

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
