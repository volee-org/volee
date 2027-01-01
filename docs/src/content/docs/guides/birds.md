---
title: The birds, state by state
description: The same agents, drawn as birds in an oak at night. What each bird tells you, and how to change it.
---

`b` shows your agents as birds in a great oak at night. It is there for the pleasure of it: it says
nothing that the other screens do not.

Nothing in it is invented either: a bird that weaves is an agent at work, an envelope is a message that
was sent.

To see it with no agent at all, run `volee demo`, then press `b`.

![volee demo, seen as birds. A great oak at night, under the moon. The lead stands at the top of the trunk, the others along the branches. Two bright pink birds beat their wings, and a bubble says in turn what each one asks. Others weave or sleep.](../../../../public/films/birds.webp)
*The two pink birds wait for you. The bubble says what one asks, then the other: here, a permission, then a question.*

## State by state

Look at how it stands, then at its nest. The color only confirms it, as does the light on the branch,
under the bird. When you select a bird, its state shows at the bottom of the screen.

Three states need you, and come first. A bird at rest may also have [something for you](#resting).

<!-- PICTURE: birds, the six states, one small picture for each heading below. -->

### Waiting for you

![A bird with bright pink feathers, eyes wide open, beats its wings on the branch. The light under it is pink.](../../../../public/birds/waiting.webp)

- **You know it by:** wings that beat on the spot, and feathers that turn bright pink, whatever its usual
  color. A bubble near it, as in the film above, says what it asks.
- **Its word:** *waiting for you*, or *seems to wait* when volee only guesses. Pink light.
- **Your agent:** wants to run something, or asked you a question.
- **You:** [answer](answer-an-agent.md). `n` opens what it asks.

### Blocked

![A gray bird, head down, all its feathers on end. An orange exclamation mark is above it, and the light under it is orange.](../../../../public/birds/blocked.webp)

- **You know it by:** feathers on end, head down, and an orange `!` above it.
- **Its word:** *blocked*. Orange light.
- **Your agent:** was cut by an error. The limit of your quota is not one: that agent [sits awake](#awake-and-nothing-asked-of-you).
- **You:** go and see. `↵` opens its conversation.

### To read

![A yellow bird stands proud, chest out, beside a whole white egg in its nest. The light under it is yellow.](../../../../public/birds/to-read.webp)

- **You know it by:** chest out, beside a whole egg.
- **Its word:** *to read*. Yellow light.
- **Your agent:** has finished, and left commits, or a result without one.
- **You:** [read its work](read-and-merge.md): `esc`, then `o`.

### Working

![A yellow bird takes a twig in its beak, then bends down to lay it in its nest. The light under it is green.](../../../../public/birds/working.webp)

- **You know it by:** the twig it lays in its nest.
- **Its word:** *working*. Green light.
- **Your agent:** is at work.
- **You:** nothing.

### Merged

![A yellow bird stands proud, chest out. Only half of a white shell is left in its nest. The light under it is blue-green.](../../../../public/birds/merged.webp)

- **You know it by:** it stands like a bird with work to read, but only half of a shell is left in its nest.
- **Its word:** *merged*. Blue-green light.
- **Your agent:** rests, and its work is in the base branch.
- **You:** nothing. When its mission is over, [close it](tidy-up.md#close-a-mission).

### Resting

![A gray bird, round, eyes closed, with a small z that rises above it. The light under it is a faint blue.](../../../../public/birds/resting.webp)

- **You know it by:** eyes closed, with a `z` that rises.
- **Its word:** *resting*, where the tree of your agents says *idle*. A faint blue light.
- **Your agent:** ended its turn. Or its session is over, and it keeps its place because its mission is open.
- **You:** nothing.

### Awake, and nothing asked of you

![A yellow bird sits upright on its branch, its eye open and nothing in its beak. No sign is above it.](../../../../public/birds/awake.webp)

- **You know it by:** it just sits there, upright, eyes open and nothing in its beak. No `z`, no `!`.
- **Its word:** *idle*. Lavender light.
- **Your agent:** is a session that said nothing yet. Or it asked the agent above it, and waits for that answer.
  Or the limit of your quota holds it: it did not fail, and nobody can do anything for it until the limit is reset.
  Or it said that it is stuck: [read what it tried](good-practice.md#an-agent-that-is-stuck).
- **You:** nothing. Nothing is asked of you.

These are the postures of the swallow, the feathers you have at first. With the two others, look at the
nest, the light, the `z` and the `!`: they stay the same.

In the replay (`r`, *FILM* on the screen), a bird that has just arrived stands upright for an instant,
eyes open and nothing in its beak: nothing is known of its agent yet.

Do you know the signs of the tree of your agents better? [Each sign, with its
bird](../reference/signs.md#the-state-of-an-agent).

## Who is who

The size shows the role. A mission keeps its side of the trunk from one start to the next, and it is the same
side as in the tree of your agents.

| Picture | The bird | Your agent |
| --- | --- | --- |
| ![](../../../../public/birds/lead.webp) | The biggest, with a crest, at the top of the trunk | A [lead](roles.md), an agent that talks with you and follows everything |
| ![](../../../../public/birds/coordinator.webp) | At the start of a branch, with a scarf | A coordinator, an agent that leads one mission |
| ![](../../../../public/birds/worker.webp) | Smaller, further along the same branch, by its nest | A worker, an agent that does one task in one project |
| ![](../../../../public/birds/alone.webp) | At the start of a branch, without a scarf | The only agent of its mission |

An agent has the same color in Messages and here. A pale cap tells two agents of the same color apart.

## In the nest

The nest is the work. It grows with each commit, up to twenty.

The little ones in it are what the agent launched: a helper, a command.

| Picture | The little one | What was launched |
| --- | --- | --- |
| ![](../../../../public/birds/little-running.webp) | Calls, beak open | Still runs |
| ![](../../../../public/birds/little-ended.webp) | Eyes closed, low in the nest | Has ended |
| ![](../../../../public/birds/little-failed.webp) | Pink, with a cross for an eye | Failed |

When there are too many, a number on the nest says how many more. Select the bird: a small frame names
them, those that failed first, and says for how long the others have run.

In a small window, the workers of a mission sit in the nest of their coordinator. The one that waits for you
still turns pink there.

## The oak

| Picture | In the oak | What it is |
| --- | --- | --- |
| ![](../../../../public/birds/branch-ribbon.webp) | A branch with a ribbon | A mission. The ribbon has the color of its coordinator's scarf |
| ![](../../../../public/birds/branch-plain.webp) | A branch without a ribbon | Agents outside a mission, such as those you opened yourself: up to three on each |
| ![](../../../../public/birds/leaving.webp) | Birds that leave together, in a V | Their mission was just closed |
| ![](../../../../public/birds/cut.webp) | A pale cut on the trunk | The last mission closed. The cut gets darker with each mission closed after it, then becomes a knot in the bark |
| ![](../../../../public/birds/letter.webp) | A bird that flies to another with an envelope | A message from one agent to the other |

A mission keeps its place in the oak from one day to the next, as long as there is room. A new branch may
grow from an old cut.

## Move around

| Press | To |
| --- | --- |
| `↑` `↓` `←` `→` | Go to the bird above, below, or along the branch |
| `↵` | Open its conversation |
| `n` | Open what waits for you |
| `m` | Read the whole message of the bubble |
| `S` | Open the settings of the selected agent |
| `esc` | Come back |

`?` lists the others. They are all in [Keys](../reference/keys.md#birds).

## See what you missed

`r` replays, in half a minute, what happened since you last closed volee: who worked, who called you,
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
