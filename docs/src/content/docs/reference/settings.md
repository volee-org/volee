---
title: Settings
description: Every setting of volee, its default, and the ways to change it.
---

Everything works with no setting at all. When you want to change something, there are three ways:

- **in volee**: press `,`. It has the settings that people change most, and each change counts immediately;
- **from a terminal**: `volee config set` changes the same ones, all but one;
- **in a file**, `~/.config/volee/config.lua`. It has more of them, and wins over the two others.

<!-- re-read with the next release: config.lua no longer wins. What you choose in volee wins over it, both are shown,
r goes back to the file, and volee never writes that file. A line held by config.lua will say "Written in config.lua.
What you choose here wins over it:", with the keys "←→ change   e open it". A line chosen over it will say "Chosen in
volee; config.lua says "on": r to go back to it.", with "←→ change   r config.lua   e open it". Elsewhere the key
stays "r default". -->

volee creates `config.lua` when there is none, during the first start or with `volee config init`. It
never changes a file that exists. A setting written there can no longer be changed in volee, which
says so on its line.

## An example

```lua
return {
  repos = {
    shop = { path = "~/code/shop", base = "develop", merge = "squash" },
  },
  review = { auto = false },
  sound = { quiet_hours = "22:00-08:00" },
  theme = "nord",
}
```

`volee config init` writes a file with every setting explained. `volee config check` says whether yours
is right. A name volee does not know is an error, with its line, so that a typing mistake never passes
for a setting. Until you put it right, volee keeps what the file said before, or the defaults if it has
just started.

The settings of [the next part](#settings-you-can-change-in-volee) hold within two seconds. For the
others, start the background part of volee again. Your agents go on:

```sh
volee daemon stop && volee daemon start
```

## Settings you can change in volee

With `,`, or with `volee config set <name> <value>`.

| Name | What it is | Default |
| --- | --- | --- |
| `lead.answers` | [The lead answers for you](../guides/work-with-a-lead.md#let-it-answer-questions-for-you). Not with `volee config set` | off |
| `review.auto` | Automatic review: an AI reviews each finished work, without your asking. `on` or `off` | on, unless you chose otherwise at the first start |
| `reports` | An agent that finishes wakes the one above it (`wake`), waits for its next turn (`wait`), or says nothing (`none`) | `wake` |
| `sound.enabled` | Sounds | on |
| `sound.volume` | The volume, from 0 to 100 | 70 |
| `sound.question` | The sound of a question, or `none` | a sound |
| `sound.permission` | The sound of a permission, or `none` | `none` |
| `sound.opinion` | The sound of an opinion, or `none` | `none` |
| `sound.finished` | The sound of finished work, or `none` | `none` |
| `notifications` | A system notification when you are not looking at volee (`unseen`), when no volee is open (`closed`), or `none` | `unseen` |
| `sound.remind_after` | After how many minutes it calls you again. `0` for never | 30 |
| `sound.quiet_hours` | Hours without a sound or a notification, such as `22:00-08:00` | none |
| `theme` | [The colors](themes.md) | `auto` |
| `animations` | What moves on the screen | on |
| `birds_after` | After how many minutes [the birds](../guides/birds.md) come: 1, 5, 10, 30 or `never` | 5 |
| `birds.feathers` | `swallow`, `pompon` or `nightingale`. Not in `config.lua` | `swallow` |

<!-- re-read with the next release: the automatic review is off until you choose it on a new installation, and an installation that already runs keeps it on. -->

To turn the automatic review off, for example:

```sh
volee config set review.auto off
```

<!-- re-read with the next release: `volee config ls` will print a second line, "chosen in volee; config.lua says on,
line 12". `volee config check` will say "what is chosen in volee over a line of this file wins". The line "config.lua
sets sound.volume, which wins: change it there" goes away: the setting changes, and `sound set` no longer refuses a
key of config.lua. `volee sound status` will say "(config.lua holds the rest, key by key)". For the birds and their
delay, the window will say "…: what you keep here wins over it." -->

`volee config ls` prints them, with where each value comes from. No agent can change them: volee looks
at who calls.

:::caution
An agent that may run any command on your machine can still edit `config.lua`, as it can edit any of
your files. [What volee cannot do for you](../start/security.md)
:::

## The parts of config.lua

The rest of this page has one title for each part of the file. A name alone in a table belongs to the
part: `auto`, under `review`, is written `review = { auto = false }`.

### At the top

| Name | Default | What it is |
| --- | --- | --- |
| `theme` | `auto` | A name of `volee theme ls` |
| `animations` | `true` | `false` for a still screen |
| `birds_after` | `5` | Minutes: `1`, `5`, `10`, `30`, or `"never"` |
| `diff` | asks | What `d` opens: `"delta"`, `"lazygit"`, `"nvim"` (with `diffview.nvim`), or a command of yours, that receives `{base}`, `{branch}` and `{dir}` |
| `mouse.copy` | your system's | The command that gets a text you select. `"terminal"` lets your terminal copy |
| `mouse.open` | your system's | The command that opens a web address |

Over SSH, volee copies through your terminal, and copies an address instead of opening it.

### repos

One entry for each project you want to name. volee sees your agents wherever they work: an entry only
gives a name and settings. Those you add with `volee repos add` need nothing here.

| Name | Default | What it is |
| --- | --- | --- |
| `path` | required | Its folder. `~` works |
| `base` | volee finds it | The branch that work is compared with and merged into |
| `merge` | the first your code host allows | How a pull request is merged: `"merge"`, `"squash"` or `"rebase"` |
| `versions` | volee finds it | Whether a fix goes into the [next version](../guides/run-a-mission.md#prepare-a-version). By default, yes when the latest tag looks like `v1.2.3` |

#### The base branch

The base is the branch your work goes back to, `main` most often. volee takes the first of these:

1. `repos.<name>.base`;
2. another branch that this one follows;
3. the branch git remembers it was made from;
4. the branch open in your own folder, if it holds the commit this one started at;
5. the default branch of `origin`;
6. a guess.

A guess says `(guess)` on the screen, and nothing is ever merged by itself on a guess. Write `base` to
settle it.

### review

The review is the one of Claude Code, `/code-review`. It only reads, and uses your account.

| Name | Default | What it is |
| --- | --- | --- |
| `auto` | `true` | Automatic review. `false`: work is reviewed only when you press `r` |
| `enabled` | `true` | `false`: no review at all, not even with `r` |
| `timeout` | `300` | Seconds a review may take |
| `concurrency` | `1` | How many run at the same time |

The model and the number of reviewers are in the [rules](rules.md#review).

### lead

| Name | Default | What it is |
| --- | --- | --- |
| `answers` | `false` | `true`: a lead may answer, in your place, the questions of the agents under it |

**Its yes then counts as yours, to publish or to install included.** The Journal says who answered.
Permissions stay yours: volee refuses them from any agent.

### reports

| Name | Default | What it is |
| --- | --- | --- |
| `enabled` | `true` | An agent that finishes, fails or asks is reported to the one above it |
| `wake` | `true` | `false`: the one above hears it at its next turn, and is not woken |

### claude

| Name | Default | What it is |
| --- | --- | --- |
| `command` | `"claude"` | The program, if volee does not find it |
| `best` | `"opus"` | The model of an agent you start to write code, to review or to analyze |
| `light` | `"haiku"` | The model of an agent you start to tidy or to prepare |

volee chooses between the two [when you name none](commands.md#the-model-volee-chooses). The review of
finished work has [a model of its own](rules.md#review).

### descriptions

Each agent has a line that says what it is for. A small model writes it once, from the task, and uses
your account.

| Name | Default | What it is |
| --- | --- | --- |
| `enabled` | `true` | `false`: no line |
| `model` | `true` | `false`: the first sentence of the task, and no model is called |
| `language` | yours | The language, in words: `"french"` |
| `model_name` | `"haiku"` | The model |
| `timeout` | `90` | Seconds it may take |

### sound

| Name | Default | What it is |
| --- | --- | --- |
| `enabled` | `true` | `false`: never a sound |
| `volume` | `70` | From 0 to 100 |
| `name` | one for each kind | The sound of all kinds: one of `volee sound ls`, or a file |
| `question` | on | A question, or an agent that waits for you in its words |
| `permission` | off | A permission |
| `opinion` | off | An agent would like your opinion, and goes on. Rings once, with no reminder |
| `finished` | off | Work that is finished and not merged |
| `remind_after` | `30` | Minutes before it rings again, once, for what still waits. `0` for never |
| `quiet_hours` | none | `"22:00-08:00"`: no sound and no notification. At the end, one sound for all that waits |
| `notify_unfocused` | `true` | The notification also comes when volee is open and you look elsewhere |
| `player` | your system's | A command that plays the sound: it gets the file and the volume. `"none"` plays nothing |

Each of the four kinds has two settings of its own, `enabled` and `name`:

```lua
sound = {
  permission = { enabled = true, name = "Ping" },
}
```

Several questions that come together ring once.

### notifications

| Name | Default | What it is |
| --- | --- | --- |
| `enabled` | `true` | A notification of your system when an agent waits and you are not looking at volee |

### editors

What `e` and `E` open. With several, volee asks which one. Without any, it uses those of your own
[rules](rules.md#editors), then `nvim`.

| Name | Default | What it is |
| --- | --- | --- |
| `name` | required | The name you choose it by |
| `where` | `"pane"` | `"pane"` for a program of the terminal, `"app"` for one with its own window |
| `open` | required | Opens a file: `{file}` and `{line}` are filled in |
| `open_dir` | from `open` | Opens a folder: `{dir}` is filled in |

```lua
editors = {
  { name = "nvim", where = "pane", open = "nvim +{line} {file}", open_dir = "nvim {dir}" },
  { name = "vscode", where = "app", open = "code -g {file}:{line}", open_dir = "code {dir}" },
}
```

### view

The keys that volee keeps for itself while you write to an agent. All the others are the agent's.

| Name | Default | What it is |
| --- | --- | --- |
| `back` | `"ctrl+q"` | Stops writing, then closes the conversation |
| `requests` | none | Opens what waits for you elsewhere, without leaving the text first |

A key is `ctrl` or `alt` with another, such as `"alt+n"`.

### prepare

| Name | Default | What it is |
| --- | --- | --- |
| `minutes` | `15` | How long [preparing a copy](../guides/give-work.md#know-where-it-works) may take, before volee stops it |

### disk

| Name | Default | What it is |
| --- | --- | --- |
| `warn_below` | `20` | volee warns you under this many GB free. `0` for never |

### history

| Name | Default | What it is |
| --- | --- | --- |
| `days` | `14` | How long volee keeps the detail of what your agents sent it. `0` for always |

What you decided is kept, whatever its age: the Journal, the missions, the questions and their
answers. The text of old tool calls, and of messages between agents, goes.

### hooks

How your agent reaches volee.

| Name | Default | What it is |
| --- | --- | --- |
| `port` | `47835` | The port on your machine, never open to the network. If it is taken, volee finds another one |
| `permission_timeout` | `3600` | Seconds a permission waits in volee. A question [waits longer](../start/how-it-works.md#five-words) |

After a change, run `volee agents setup` again.

### agents

| Name | Default | What it is |
| --- | --- | --- |
| `poll_interval` | `5` | Seconds between two looks at the list of your sessions. 1 at least |

`messages` and `git`, two parts of older versions, are read and do nothing.

## The files

| File, in `~/.config/volee` | What it holds | Who writes it |
| --- | --- | --- |
| `config.lua` | Your settings | You. volee creates it when there is none |
| `rules.lua` | Your [rules](rules.md) | You |
| `settings.json` | What you chose with `,` | volee |
| `tui.json` | The theme and the birds | volee |
| `sound.json` | The sounds | volee |
| `repos.json` | The projects you added | volee |

`background` in `tui.json` is what `b` changes in the theme window: `"terminal"` or `"theme"`.

If volee cannot read one of its files, it says so, leaves it as it is, and takes the careful side: no
sound, no review by itself unless it remembers that you chose it, and a lead that does not answer for
you.
