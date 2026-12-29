---
title: Signs and words
description: What each sign and each word of volee's screen says about an agent, its helpers and its work.
---

You see a sign or a word beside an agent, and you wonder what it means. Look for it here.

## The state of an agent

<!-- re-read with the next release: the frame of a card says the state with a word or a sign, never with a colour
alone: red when the agent waits for you, yellow when it asks for an opinion, green when its work is finished. On a
narrow card, the word of an agent that waits for you comes before its name. A mission says "finished", in green, only
once nobody works there: before, "1 finished · 1 working", or "3 at work" when its coordinator ended its own turn. A
folded row of the list says what it hides: "+3" agents, "◉1" that waits, "◐1" that would like an opinion, "▷2" things
it runs. The list has no column for the role, and ◆ is before the name of a lead or a mission. Known limit: when a
coordinator has something to read while its agents work, the list says only "1 at work". -->

One table for both screens: the tree of your agents, and [the birds](../guides/birds.md).

| On the tree | What it means | Its bird | You |
| --- | --- | --- | --- |
| `◉` red, *permission* | It asks to run something | ![](../../../../public/birds/waiting.webp) [Bright pink, it calls](../guides/birds.md#waiting-for-you) | [Allow or refuse](../guides/answer-an-agent.md#allow-or-refuse-a-command) |
| `◉` red, *question* | It asked you something | Bright pink, it calls | [Answer](../guides/answer-an-agent.md#answer-a-question) |
| `◉` red, *waits for you* | It said that only your word lets it go on, or something else in its terminal waits for you | Bright pink, it calls | Open its conversation |
| `◉` red, *seems to wait* | It ended its turn on words that seem to wait for you. [It is a guess](../guides/answer-an-agent.md) | Bright pink, it calls | Look |
| `✗` red, *failed* | An error cut its turn, such as the limit of your quota | ![](../../../../public/birds/blocked.webp) [Feathers on end, a `!`](../guides/birds.md#blocked) | Go and see |
| `✓` green, *finished* | It ended its turn, and left commits | ![](../../../../public/birds/to-read.webp) [Proud, beside an egg](../guides/birds.md#to-read) | [Read its work](../guides/read-and-merge.md) |
| `✓` green, *to read* | It said what came of its task, with no commit to read | It sleeps | Read its answer |
| `◉` yellow, *asked*, and a name | It asked the agent above it | It sleeps | Nothing. After five minutes with no answer, it is for you |
| `◉` red, *1 waits*, *2 wait* | It rests, and agents under it wait for you | It sleeps. Those that wait are bright pink | Answer them |
| `●` *working* | It is at work | ![](../../../../public/birds/working.webp) [It weaves its nest](../guides/birds.md#working) | Nothing |
| `✓` gray, *merged* | It rests, and its work is merged | ![](../../../../public/birds/merged.webp) [Proud, beside half of a shell](../guides/birds.md#merged) | Nothing |
| `○` *idle* | It is there, with nothing to do | ![](../../../../public/birds/resting.webp) [It sleeps](../guides/birds.md#resting) | Nothing |
| `◌` *ended* | Its session is over. `.` shows or hides these | None. A lead with agents under it, or an agent of an open mission, keeps its bird, asleep | Nothing |

**The two screens do not always say the same.** The egg means commits to read. A result with no commit, or a
question to the agent above, shows on the tree only: there, the bird sleeps. To miss nothing, trust the
first line of the main screen, or Messages (`M`, that is `shift` and `m`).

<!-- re-read with the next release: a result with no commit has the egg, and an agent that asked the one above it
sits awake. The rows *to read* and *asked* of the table, *idle* for a session that said nothing yet, and the
paragraph above. -->

In the list on the left, there is only `◉`, `●`, and `○` for all the rest: the word tells them apart.

A yellow `◐` beside the state: it would like [your opinion](../guides/answer-an-agent.md#give-your-opinion), and
goes on. A `✉`: a message for it has not arrived yet, and in red, one that could not be delivered.

*to close* says that its mission is over: [put it away](../guides/tidy-up.md#close-a-mission) when you like.

<!-- re-read with the next release: on a narrow card these words get shorter: "prep 6 s", "your yes?", "no start". -->

While volee [prepares its copy](../guides/give-work.md#know-where-it-works), an agent has not started:

| Word | What it means |
| --- | --- |
| *preparing* | The packages are being installed |
| *needs your yes* | What you had agreed to run has changed since. The agent waits for your new yes. `↵` shows what changed |
| *did not start* | A command failed. `↵` shows why, and what you can do |

## What an agent launched

<!-- re-read with the next release: what an agent runs is read under its card and in the list, by a clear name (what
the agent said the command is for, or its program and what it works on), three lines at most, with since when. What
has ended goes away. A failure says "failed, exit 2" and stays in red until the agent launches something else or ends
its turn. volee says "stopped" for a command the agent stopped itself, and "ended" when nothing told how it ended. A
command the agent waits for is shown too, no more only those left in the background. The command as it was typed is
shown only in a request for permission. To check: "One that failed has a ✗". Known limit: after the left arrow in a
session that has no role in volee, the command it left in the background goes on, and volee no longer shows it. -->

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

`J` (`shift` and `j`) lists what was decided and done. One column says by whom:

| Word | Who |
| --- | --- |
| *you* | You asked for it |
| *lead* | A lead did it |
| *agent* | Another agent did it |
| *auto* | volee did it by itself, such as a merge that [your rules](rules.md#merge-by-itself) allow |
| Nothing | A setting was changed: the line says from where |

In a narrow terminal, it is written under the list, for the line you choose. The Journal does not write that you ended an
agent.

![The Journal opens after a merge. Its first line is that merge, and the bottom of the window says who asked for it. The selection then goes to the oldest line, another merge.](../../../../public/films/journal.webp)
*The newest line is at the top. Under the list, _you_ says who did it.*

The signs of the actions of a mission are in [Run a mission](../guides/run-a-mission.md#see-where-it-is).
