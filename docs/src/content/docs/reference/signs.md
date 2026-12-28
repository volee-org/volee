---
title: Signs and words
description: What each sign and each word of volee's screen says about an agent, its helpers and its work.
---

You see a sign or a word beside an agent, and you wonder what it means. Look for it here.

## The state of an agent

| Sign | Word | What it means |
| --- | --- | --- |
| `◉` red | *permission* | It asks to run something: you allow or refuse |
| `◉` red | *question* | It asked you something |
| `◉` red | *waits for you* | It said that only your word lets it go on, or something else in its terminal waits for you |
| `◉` red | *seems to wait* | It ended its turn on words that seem to wait for you. [It is a guess](../guides/answer-an-agent.md) |
| `◉` yellow | *asked*, and a name | It asked the agent above it. After five minutes with no answer, it is for you |
| `◉` red | *1 waits*, *2 wait* | It rests, and agents under it wait for you |
| `✗` red | *failed* | An error cut its turn, such as the limit of your quota. It needs you |
| `●` | *working* | It is at work |
| `✓` | *finished* | It ended its turn, and left commits to read |
| `✓` | *to read* | It said what came of its task, and you have not read it |
| `✓` | *merged* | It rests, and its work is merged |
| `○` | *idle* | It is there, with nothing to do |
| `◌` | *ended* | Its session is over. `.` shows or hides these |

In the list on the left, there is only `◉`, `●`, and `○` for all the rest: the word tells them apart.

A yellow `◐` beside the state: it would like [your opinion](../guides/answer-an-agent.md#give-your-opinion), and
goes on. A `✉`: a message for it has not arrived yet, and in red, one that could not be delivered.

*to close* says that its mission is over: [put it away](../guides/tidy-up.md#close-a-mission) when you like.

While volee [prepares its copy](../guides/give-work.md#know-where-it-works), an agent has not started:

| Word | What it means |
| --- | --- |
| *preparing* | The packages are being installed |
| *needs your yes* | What you had agreed to run has changed since. The agent waits for your new yes. `↵` shows what changed |
| *did not start* | A command failed. `↵` shows why, and what you can do |

## What an agent launched

They are under the agent, on its card.

| Sign | What it is |
| --- | --- |
| `◇` | A helper: an agent inside its own session |
| `▷` | A command it runs in the background |
| `◎` | Something it watches |
| `▫` | A program it started and left running |

One that failed has a `✗`.

## Its work

| Word | What it means |
| --- | --- |
| *+212 −18 ↑3* | Lines added, lines removed, and 3 commits that the base branch does not have |
| *dirty*, *not committed* | It has changes that no commit holds |
| *no commit* | It has written nothing yet |
| *merged → main* | Its work is in that branch |
| *delivered, can end* | All it did is in the branch of its mission |

## Who did it, in the Journal

`J` lists what was decided and done. One column says by whom:

| Word | Who |
| --- | --- |
| *you* | You asked for it |
| *lead* | A lead did it |
| *agent* | Another agent did it |
| *auto* | volee did it by itself, such as a merge that [your rules](rules.md#merge-by-itself) allow |
| Nothing | A setting was changed: the line says from where |

On a narrow screen, `↵` opens the line, which says it too.

The signs of the actions of a mission are in [Run a mission](../guides/run-a-mission.md#see-where-it-is).
