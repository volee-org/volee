---
title: Make it yours
description: Choose how volee looks, and when it calls you.
---

**Try it without risk.** `volee demo` opens the same settings and keeps nothing.

## Change a setting

1. Press `,` from any screen.
2. `↑` `↓` choose a line, `←` `→` change it. The change counts immediately.
3. `esc` closes.

<!-- re-read with the next release: on a line chosen over config.lua, r goes back to config.lua ("r config.lua").
Elsewhere the key stays "r default". -->

The window says what the chosen line does. `r` goes back to its default.

![The settings open. The selection goes down to the sound of a question, which the right arrow changes from Glass to Hero. Then the window closes.](../../../../public/films/settings.webp)
*The change is made at once: there is nothing to save.*

## Choose when it calls you

At first, **only a question makes a sound**: one sound, and one more after half an hour if it
still waits. A question you answer at once makes none.

| You would like | The line to change |
| --- | --- |
| No sound at all | *sounds* |
| A sound for a permission too, or for finished work | *a permission*, *finished work*. `p` plays the sound |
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

<!-- re-read with the next release: For the birds and their delay, the window will say "…: what you keep here wins
over it." -->

To choose when they come, or never: `space`, `u`, `b`. To stop everything that moves: *animations*
in the settings.

![volee demo, seen as birds. A great oak at night, under the moon. The lead stands at the top of the trunk, the others along the branches. Two bright pink birds beat their wings, and a bubble says in turn what each one asks. Others weave or sleep.](../../../../public/films/birds.webp)
*The two pink birds wait for you, and the bubble says what each one asks.*

## Decide who does what without you

<!-- re-read with the next release: the automatic review is off until you choose it on a new installation, and an installation that already runs keeps it on. -->

These lines change more than the look, under **who decides**:

| Line | At first | What it does |
| --- | --- | --- |
| *the lead answers for me* | off | [Its yes then counts as yours](work-with-a-lead.md#let-it-answer-questions-for-you) |
| *automatic review* | off if you left it unticked at the first start, on if you skipped that screen | A second AI reads each finished work, on your quota. Off, you ask with `r` |
| *reports* | wake | A lead is woken when an agent under it finishes, fails or asks. *wait*: it learns it at its next turn. *none*: never |

<!-- re-read with the next release: The top line will say "the lead answers for you (in config.lua: , changes it)".
-->

**No agent can change them through volee.** An agent that can run any command could still edit
the file below: volee shows, on the top line, when the lead answers for you.

## Change how your agents work

- **For one task**, say it in your request: "one agent at a time", "small commits". Those that hand
  out work are told that your way of working comes first, and to pass it on.
- **For a project**, write it where your agent already reads its instructions, and commit the file.
  For Claude Code, that is `CLAUDE.md`. An agent starts from what is committed.
- **Its model and its effort** are in the window that starts it. For an agent that is already there:
  select it, then `,` and `tab`. [What the change does to
  it](give-work.md#change-its-model-or-what-it-may-do)

<details><summary>Read what volee tells an agent</summary>

For each agent it starts, volee first writes the instructions in a text file:

```text
~/.local/state/volee/daemon/briefs/<name>-<id>.md
```

It says its role, the name of the agent in charge of it, where to ask, what it must not do, and the commands it may use.
No setting changes this text. An agent you opened yourself has no such file.

</details>

<details><summary>Write your settings in a file</summary>

`~/.config/volee/config.lua` holds the same settings, and others. `volee config init` writes a
commented example, and `volee config check` says whether it is right.

<!-- re-read with the next release: config.lua no longer wins. What you choose in volee wins over it, both are shown,
r goes back to the file, and volee never writes that file. A line held by config.lua will say "Written in config.lua.
What you choose here wins over it:", with the keys "←→ change   e open it". A line chosen over it will say "Chosen in
volee; config.lua says "on": r to go back to it.", with "←→ change   r config.lua   e open it". Elsewhere the key
stays "r default". -->

**What this file says wins.** The window then shows `config.lua` beside the line, and `e` opens it
there. [Every setting](../reference/settings.md).

</details>

<details><summary>The birds look wrong</summary>

They need a terminal with true color, of at least 80 columns and 24 rows. Without that, volee
shows them as a list in words. If you see empty boxes, press `x` until the drawing is right.

</details>

## Next

You now know the most of volee. Keep [When something is
wrong](troubleshooting.md) for the day you need it.
