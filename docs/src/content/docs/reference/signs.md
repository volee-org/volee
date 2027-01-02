---
title: Signs and words
description: What each sign and each word of volee's screen says about an agent, its helpers and its work.
---

You see a sign or a word beside an agent, and you wonder what it means. Look for it here.

## The state of an agent

One table for both screens: the tree of your agents, and [the birds](../guides/birds.md).

| On the tree | What it means | Its bird | You |
| --- | --- | --- | --- |
| `◉` red, *permission* | It asks to run something | ![](../../../../public/birds/waiting.webp) [Bright pink, it calls](../guides/birds.md#waiting-for-you) | [Allow or refuse](../guides/answer-an-agent.md#allow-or-refuse-a-command) |
| `◉` red, *question* | It asked you something | Bright pink, it calls | [Answer](../guides/answer-an-agent.md#answer-a-question) |
| `◉` red, *waits for you* | It said that only your word lets it go on, or something else in its terminal waits for you | Bright pink, it calls | Open its conversation |
| `◉` red, *seems to wait* | It ended its turn on words that seem to wait for you. [It is a guess](../guides/answer-an-agent.md) | Bright pink, it calls | Look |
| `✗` red, *failed* | An error cut its turn | ![](../../../../public/birds/blocked.webp) [Feathers on end, a `!`](../guides/birds.md#blocked) | Go and see |
| `◔` yellow, *waits for quota* | A usage limit stopped its turn. When the limit was reset while your machine slept, Claude Code waits for a key in its terminal, and the card says that it waits for you | ![](../../../../public/birds/awake.webp) [It sits, awake](../guides/birds.md#awake-and-nothing-asked-of-you) | Nothing |
| `!` yellow, *stuck* | It said that two tries on the same problem failed. Its action is not done | ![](../../../../public/birds/awake.webp) [It sits, awake](../guides/birds.md#awake-and-nothing-asked-of-you) | [Read what it tried](../guides/good-practice.md#an-agent-that-is-stuck) |
| `◉` red, *interrupted* | You stopped its turn after you told it something, and it did not go on within a minute. No sound: you may be writing what comes next | Bright pink, it calls | Tell it to go on, or set the line aside, in Messages |
| `✓` green, *finished* | It ended its turn, and left commits, or said what came of its task with no commit | ![](../../../../public/birds/to-read.webp) [Proud, beside an egg](../guides/birds.md#to-read) | [Read its work](../guides/read-and-merge.md), or its answer |
| `◉` yellow, *asked*, and a name | It asked the agent above it | ![](../../../../public/birds/awake.webp) [It sits, awake](../guides/birds.md#awake-and-nothing-asked-of-you) | Nothing. After five minutes with no answer, it is for you |
| `◉` red, *1 waits*, *2 wait* | It rests, and agents under it wait for you | It sleeps. Those that wait are bright pink | Answer them |
| `●` *working* | It is at work | ![](../../../../public/birds/working.webp) [It weaves its nest](../guides/birds.md#working) | Nothing |
| `✓` gray, *merged* | It rests, and its work is merged | ![](../../../../public/birds/merged.webp) [Proud, beside half of a shell](../guides/birds.md#merged) | Nothing |
| `○` *idle* | It is there, with nothing to do | ![](../../../../public/birds/resting.webp) [It sleeps](../guides/birds.md#resting) | Nothing |
| `◌` *ended* | Its session is over. `.` shows or hides these | None. A [lead](../guides/roles.md) with agents under it, or an agent of an open mission, keeps its bird, asleep | Nothing |

While animations are on, the `●` of an agent at work is a small wheel of dots that turns.

**A color never speaks alone.** The frame of a card is red when the agent waits for you, yellow when it asks for
an opinion, green when its work is finished, and the word or the sign always says it too. On a narrow card, the
word of an agent that waits for you comes before its name. To miss nothing, trust the first line of the main
screen, or Messages (`M`, that is `shift` and `m`).

**A mission says *finished*, in green, only once nobody works in it.** Until then it has the sign of work:
`1 finished · 1 working`, or `3 at work` when its [coordinator](../guides/roles.md) has ended its own turn. A mission whose agent is
stuck says `! stuck`, and is not finished work. When a coordinator has something to read while its agents work,
the list says only `1 at work`: it is a known limit.

**A folded row of the list says what it hides:** `+3` agents, `◉1` that waits for you, `◐1` that would like an
opinion, `▷2` things that run.

In the list on the left, there is only `◉`, `●`, and `○` for all the rest: the word tells them apart. The word is the
short one where room is short, such as `◔ quota`.

A yellow `◐` beside the state: it would like [your opinion](../guides/answer-an-agent.md#give-your-opinion), and
goes on. A `✉`: a message for it has not arrived yet, and in red, one that could not be delivered.

*to close* says that its mission is over: [put it away](../guides/tidy-up.md#close-a-mission) when you like.

While volee [prepares its copy](../guides/give-work.md#know-where-it-works), an agent has not started:

| Word | What it means |
| --- | --- |
| *preparing*, or *prep 6 s* | The packages are being installed |
| *needs your yes*, or *your yes?* | What you had agreed to run has changed since. The agent waits for your new yes. `↵` shows what changed |
| *did not start*, or *no start* | A command failed. `↵` shows why, and what you can do |

The second word is the one of a narrow card.

## What a card is

It is said three times, and never by a color, which stays for the state and for the agent.

| Card | Sign and word | Frame, then frame when selected |
| --- | --- | --- |
| A lead | `◆ LEAD` | Double, and the widest card. Double still, in the color of the selection |
| A mission | `▣ MISSION` | Single, square corners. Thick |
| A [worker](../guides/roles.md) | None | Light, round corners. Thick |
| A session on its own | None | Dashes, linked to nothing. Thick dashes |

When the card is narrow the word leaves before the name is cut, and the sign stays. The same signs are before the
names in the list on the left, in the list of all agents and on the overview.

- **`Without a lead`** is the heading of the missions that a lead does not lead, below its own. **`On their own`**
  is the heading of the sessions nobody started from volee. Nothing links them to the trunk, on purpose.
- **The head of its bird** is at the start of the first line of a card, in the colors the agent has on the oak and
  in Messages. It never moves and says nothing of the state. It is not drawn without true colors, nor on a card too
  narrow for it.
- **When room is short**, the cards get shorter together, and the least useful line goes first: the curve, then the
  model. Then the missions that rest become one card, those that rest for the longest first. Only then does the
  tree scroll. The frame counts the agents out of sight, `▴ 2 more` above and `▾ 5 more` below, and turns red when
  some of them wait for you: `▾ 31 more · 1 waits`.
- **The card of a mission** has the last words of its coordinator, and names the agents that wait for you.

## What an agent launched

What an agent runs is read under its card and in the list: a helper inside its own session, a command, something
it watches, a program it started and left running. Each has a clear name (what the agent said the command is for,
or its program and what it works on) and says since when. A command the agent waits for is shown too.

- **Three lines at most** under a card. What has no line is counted on the frame of the card: `▷4` that run, `✗1`
  that failed. [`O`](keys.md#what-an-agent-launched-on-o) opens the rest, and what each one writes.
- **What has ended goes away.** A failure says `failed, exit 2` and stays in red until the agent launches something
  else or ends its turn.
- **`stopped`** is a command the agent stopped itself, and **`ended`** one that nothing told volee how it ended.
- **The command as it was typed** is shown only in a request for permission, and in the window of `O`.

The detail of the agent (`o`) also says what each one is, and how it ended:

| Sign | What it is |
| --- | --- |
| `◇` | A helper: an agent inside its own session |
| `▷` | A command it runs |
| `◎` | Something it watches. Its last line is shown |
| `▫` | A program it started and left running |
| `✓`, `✗` | How it ended |

There the last few that ended stay for five minutes, then fold into a count, such as `3 finished`.

On a card and in the list of all agents, the sign of what runs blinks between its empty and its full shape while
animations are on: `◇` `◆`, `▷` `▶`, `◎` `◉`, `▫` `▪`. It is the same sign.

Zoomed on an agent (`+`), its card names each one with its kind, such as `command: Run all the tests` or
`monitor: watch the migration`, then counts what ended under `FINISHED` and says what the agent did last under
`LAST ACTIONS`. It also says the last lines of each command and program that runs, three each at most, under
`LAST LINES`: the first thing a card leaves out when room is short.

After the left arrow in a session that has no role in volee, the command it left in the background goes on, and
volee no longer shows it: it is a known limit.

## How full a conversation is

A card says how full the conversation of its agent is, in numbers volee read and never guessed.

| On the card | What it means |
| --- | --- |
| *38%*, or *ctx 38%* | The share of the window where Claude Code compacts the conversation by itself. When that is turned off, the share of the whole window of the model |
| *152k* | Tokens alone: the window is not known. That is the case before the first tool call of a session, with a Claude Code older than 2.1.345, and for a model whose window the documentation does not give |
| *38% warm* | The last answer is younger than the lifetime of the prompt cache |
| *38% cold* | It is older: the next request writes the whole conversation again |

A card has the number alone at the end of a line, and a taller card a line of its own with a gauge:
`ctx ▰▱▱▱▱▱▱▱▱▱▱▱ 12%`. The panel under the list on the left and the detail of the agent say `ctx 48%`.

The detail of the agent (`o`) names the window and where it was read: `stated by Claude Code`, `from your settings`
or `Claude Code's default`. The lifetime of the cache is read in the conversation, never assumed from the kind of
account, and the detail says `unknown` when it could not be read. volee does not read managed settings, nor a
variable set in the shell that started the session: a window named only there is not seen.

[What volee proposes for a lead that has grown heavy](../guides/good-practice.md#a-lead-that-has-grown-heavy)

## Its work

| Word | What it means |
| --- | --- |
| *+212 −18 ↑3* | Lines added, in green, lines removed, in a quiet red, and 3 commits that the base branch does not have. A count of zero has no color |
| *dirty*, *not committed* | It has changes that no commit holds |
| *no commit* | It has written nothing yet |
| *merged → main* | Its work is in that branch |
| *delivered, can end* | All it did is in the branch of its mission |

The red of removed lines is quieter than the red of an agent that waits for you, and never bold: the full red of a
card is still always somebody to answer. The green is the one of your [theme](themes.md), made lighter or darker
where it would not read well.

### The proof of a work

When you [declared the check of a project](commands.md#set-volee-up), finished work says one of five things, in To
review, above the merge key, in the detail of the agent and in `volee ls`:

| Sign and word | When |
| --- | --- |
| `✓` *tested on this result* | The check passed on exactly the files that are delivered |
| `≠` *changed since the test* | It passed, and files differ since: how many is said |
| `✗` *the check failed* | Its last run failed |
| `○` *never tested* | No run of it was seen |
| `○` *unknown* | volee cannot tell, and says why |

volee never runs the check: it sees an agent run it. Only a plain run counts: the declared words, from the root of
the copy. A pipe, a redirection, another folder, a run that was cut or sent to the background, files that changed
while it ran: all of them say *unknown*, never *tested*. It forbids nothing, and you merge what you want. The
[automatic merge](rules.md#merge-by-itself) is stricter: in a project that declares a check it only merges, or
proposes, what is *tested on this result*.

## The lines at the top and at the bottom

- **The top line** says who waits for you, by name and since when, then who would like your opinion, how much
  finished work is to review, how many agents are at work and how many missions there are:
  `◉ 2 wait for you`, `✓ 3 to review`, `3 at work · 4 missions`. When there is no room, the names stay first and `+2`
  counts the others. `1 next` says that something you or an agent asked for did not start yet.
- **A second line** is there only when something is wrong or is asked of you: the daemon does not answer, the disk
  is almost full, agents are to resume, an advice waits, or this window is older than what is installed.
- **The bottom line** names the windows, `M`, `R`, `J`, `W` and `H`, with how many things wait for you in Messages
  and how much finished work is in To review. Then come the settings, the menu, the help and `q`, when there is
  room. Where the line is short, Worktrees then the Journal give their place.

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
