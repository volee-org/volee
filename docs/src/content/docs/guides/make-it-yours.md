---
title: Make it yours
description: Choose how volee looks, and when it calls you.
---

**Try it without risk.** `volee demo` opens the same settings and keeps nothing.

## Change a setting

1. Press `,` from any screen.
2. `↑` `↓` choose a line, `←` `→` change it. The change counts immediately.
3. `esc` closes.

The window says what the chosen line does, and where its value comes from. `r` goes back to its default.

`tab` goes to a second page, [good practice](good-practice.md): what volee may do by itself. The settings of one
agent are elsewhere: select it, then `S` (`shift` and `s`).

![The settings open. The selection goes down to the sound of a question, which the right arrow changes from Glass to Hero. Then the window closes.](../../../../public/films/settings.webp)
*The change is made at once: there is nothing to save.*

## Choose when it calls you

At first, **only a question makes a sound**: one sound, and one more after half an hour if it
still waits. A question you answer at once makes none.

| You would like | The line to change |
| --- | --- |
| No sound at all | *sounds* |
| A sound for a permission too, or for finished work | *a permission*, *work to review*. `p` plays the sound |
| A softer sound | *volume*, or another sound for *a question* |
| Silence at night | *quiet hours*. What waits stays on the screen, and rings once when they end |
| No second call | *remind me after* |
| No message from your computer | *system notification* |

With *system notification* on *when unseen*, your computer shows a message only when volee is not
in front of you.

Sounds and messages come whether or not volee is open on your screen.

## Choose the colors

`space`, `u`, `t` shows the themes, each on the whole screen as you move. `↵` keeps one, `esc`
goes back.

![The list of the themes opens. At each line, all of the screen takes other colors. Enter keeps the last one.](../../../../public/films/theme.webp)
*The whole screen shows each theme before you keep one.*

At first, volee follows your terminal, light or dark, and keeps its background. `b` paints the
background of the theme instead.

## Meet the birds

`b` shows your agents as birds in an oak at night. One weaves its nest: it works. One turns bright
pink and calls: it waits for you. [All of them, state by state](birds.md#state-by-state). `esc` comes back.

- They come by themselves after five minutes without a key. Any key brings your screen back, and
  does nothing else.
- `r` replays, in half a minute, what happened since you last closed volee.
- `f` changes their feathers.

To choose when they come, or never: `space`, `u`, `b`. To stop everything that moves: *animations*
in the settings.

![volee demo, seen as birds. A great oak at night, under the moon. The lead stands at the top of the trunk, the others along the branches. Two bright pink birds beat their wings, and a bubble says in turn what each one asks. Others weave or sleep.](../../../../public/films/birds.webp)
*The two pink birds wait for you, and the bubble says what each one asks.*

## Decide who does what without you

These lines change more than the look, under **who decides**:

| Line | At first | What it does |
| --- | --- | --- |
| *the lead answers for me* | off | [Its yes then counts as yours](work-with-a-lead.md#let-it-answer-questions-for-you) |
| *automatic review* | off. An installation that already ran it keeps it on | A second AI reads each finished work, on your quota. Off, you ask with `r` |
| *explanation of a change* | only on a key | An AI explains a finished work, with drawings, on your quota: when you press `a`, *when several parts* are touched, or *always*, ahead of time. [What it costs](read-and-merge.md) |
| *language of the AI* | a guess, until you answer at the first start | The language the agents that volee starts write to you in. The review and the explanation follow it |
| *reports* | wake | A lead is woken when an agent under it finishes, fails or asks. *wait*: it learns it at its next turn. *none*: never |

**No agent can change them through volee.** An agent that can run any command could still edit
the file below: volee shows, on the top line, when the lead answers for you.

### The language of the AI

`↵` on that line lets you type a language, by its name. `r` goes back to the guess, which volee takes from the
language setting of Claude Code, or else English. `volee language` says what it is and how volee knows it.

The screens of volee stay in English. Inside an explanation, the sentences that volee writes itself are in your
language when it is English or French, and in English for any other. Names from the code are never translated.

Your own instructions for Claude Code are read by every session, and can win over this setting. When an answer
comes back in another language than the one asked, volee says so.

## Change how your agents work

- **For one task**, say it in your request: "one agent at a time", "small commits". Those that hand
  out work are told that your way of working comes first, and to pass it on.
- **For a project**, write it where your agent already reads its instructions, and commit the file.
  For Claude Code, that is `CLAUDE.md`. An agent starts from what is committed.
- **Its model and its effort** are in the window that starts it. For an agent that is already there:
  select it, then `S` (`shift` and `s`). [What the change does to
  it](give-work.md#change-its-model-or-what-it-may-do)
- **For every agent of one role**, write your own instructions: one file for each [role](roles.md) (lead, coordinator,
  worker, the agent that does one part of the work of a mission) in the folder `instructions`, beside `config.lua`. They are read at each launch and put before those of
  volee, which never rewrites them. `volee instructions` says where the files are, and so does the last line of the settings, *your instructions*:
  `e` opens the file shown. An agent that already runs is told nothing.

<details><summary>Read what volee tells an agent</summary>

For each agent it starts, volee first writes the instructions in a text file:

```text
~/.local/state/volee/daemon/briefs/<name>-<id>.md
```

It says its role, the name of the agent in charge of it, where to ask, what it must not do, and the commands it may use.
An agent you opened yourself has no such file.

To read what an agent of one role would get now, yours first, then that of volee:

```sh
volee instructions show lead
```

</details>

<details><summary>Write your settings in a file</summary>

`~/.config/volee/config.lua` holds the same settings, and others. `volee config init` writes a
commented example, and `volee config check` says whether it is right.

**What you choose in volee wins over this file**, and volee never writes it. The window shows both: a line that
the file holds says `config.lua`, and `e` opens it there. On a line you chose over it, `r` goes back to the
file. [Every setting](../reference/settings.md).

One line asks before it goes back: *the lead answers for me*, when the file says `on`.

</details>

<details><summary>The birds look wrong</summary>

They need a terminal with true color, of at least 80 columns and 24 rows. Without that, volee
shows them as a list in words. If you see empty boxes, press `x` until the drawing is right.

</details>

## Next

You now know the most of volee. Keep [When something is
wrong](troubleshooting.md) for the day you need it.
