---
title: Settings
description: Every setting of volee, its default, and the ways to change it.
---

Everything works with no setting at all. When you want to change something, there are three ways:

- **in volee**: press `,`. It has the settings that people change most, and each change counts immediately;
- **from a terminal**: `volee config set` changes the same ones, all but one;
- **in a file**, `~/.config/volee/config.lua`. It has more of them.

volee creates `config.lua` when there is none, during the first start or with `volee config init`. It
never changes a file that exists.

## What you choose in volee wins

Every line of the settings changes in volee, whether or not `config.lua` says it. What you choose in volee, or
with `volee config set`, over a line of `config.lua` wins from then on.

- **Both are shown.** The line in volee and `volee config ls` give your choice and what the file says.
- **One key goes back.** `r` on the line, or `volee config reset <name>`, takes your choice away: the line of
  `config.lua` holds again, or the default when the file says nothing.
- **The file can win again.** A line you write in `config.lua` after a choice wins until you choose again.
- **`lead.answers` is more careful.** It counts only when you chose it in the window, and a "no" you write in
  `config.lua` after a yes holds. Going back with `r` to a line of `config.lua` that lets the lead answer asks you
  first.

Before 0.31.0 the file won, and a setting written there could not be changed in volee.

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
| `review.auto` | Automatic review: an AI reviews each finished work, without your asking, on your quota. `on` or `off` | off. An installation from before 0.31.0 keeps it on |
| `review.explain` | When [the explanation of a change](#the-explanation-of-a-change) is written without your asking: `on_a_key` (never), `several_parts` or `always` | `on_a_key` |
| `ai.language` | [The language the AI writes to you in](../guides/make-it-yours.md#the-language-of-the-ai). Also with `volee language` | a guess |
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

To turn the automatic review on, for example:

```sh
volee config set review.auto on
```

The automatic review switched off starts nothing more, not even a review that was waiting. One that runs already
completes. Switched on again, it reads what finishes from then on: ask with `r` for the rest.

[Good practice](#practice) is chosen in volee too, on its own page of the settings (`,` then `tab`), or with
`volee practice`.

`volee config ls` prints them, with where each value comes from. No agent can change them: volee looks
at who calls. A script with no terminal may change the theme, the animations, the birds and the sounds, but
neither the reminder nor the quiet hours. The rest needs a terminal of yours, and `lead.answers` the window or
`config.lua`.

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
| `check` | none | The command that says whether work on the project passes, run from the root of a copy. volee never runs it: it sees an agent run it, and says before a merge whether what is delivered is what it passed on. `volee repos check <name> "<command>"` declares it without this file, and wins |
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

| Name | Default | What it is |
| --- | --- | --- |
| `auto` | `false` | `true`: automatic review, as soon as an agent has finished work, on your quota. `false`: work is reviewed only when you press `r` |
| `enabled` | `true` | `false`: no review at all, not even with `r` |
| `timeout` | `300` | Seconds one reviewer may take |
| `concurrency` | `1` | How many run at the same time |
| `explain` | `"on_a_key"` | When the explanation of a finished work is written without your asking: `"on_a_key"` (never), `"several_parts"` (when the work touches several parts) or `"always"`. The line *explanation of a change* of the settings says what each value spends |

The model and the number of reviewers are in the [rules](rules.md#review). One reviewer reads quickly and gives at
most six findings. A second reviewer, which a change of high risk has by default, reads thoroughly and gives at
most twelve.

#### The AI review

[What it is for, when it starts and where its findings are](../guides/ai-review.md).

The review is a session of Claude Code that volee starts in the copy of the agent, on your Claude account, with a
request of its own. It can only read:

- three tools, `Read`, `Grep` and `Glob`;
- no shell, no tool that writes, no network tool, no tool of an MCP server;
- no hook, and a ceiling on its cost.

volee reads the commits and the diff itself and gives them to the session as data. Having no shell, the session
cannot run your tests or read more history than the commits of the change.

This is no longer `/code-review` of Claude Code, which you can still run yourself in a session of your own.
Before 0.34.0 the review session had a shell limited to git commands and read the settings of the copy:
[update if you use the AI review](../start/security.md#from-0190-to-0330-update-if-you-use-the-ai-review).

That the session cannot read outside the copy it reviews is measured on Claude Code 2.1.358, and no option of
Claude Code promises it. The MCP servers of your account are listed to the session, and were not called in two
tries.

#### The explanation of a change

The same session can explain a change before you read its diff: what changes, why, at most five places to look at
first, what is not in it, and, when it helps, one path through the code. You ask for it [in the review
window](../guides/read-and-merge.md#ask-an-ai-to-explain-it-or-to-read-it-too), or with
[`volee review <agent> --explain`](commands.md#read-a-change).

- **What it costs is said before.** The seconds first, then the tokens, which count in your quota. The equivalent
  in money is never a bill. After, it says what it really cost and which model answered.
- **It is kept for the commit.** Asking again for the same commit asks nothing. After one more commit it is still
  shown, said to be of the older commit.
- **volee checks what it can.** Each place must exist at that commit, and each link of the path must have its name
  on that exact line. A link not found is kept, marked and counted, as in `4 of 5 links found`. The rest is the
  opinion of a model, and is said to be.
- **In your language.** It is written in [the language of the AI](#ai), names of the code left as they are. When
  the answer came back in another language, it says so: your own Claude Code instructions can win over the request
  of volee.
- **Only you ask**, or `review.explain` if you set it so, and only you stop a writing. An agent can read what is
  written.
- **Not above 250 KB of diff.** Nothing is asked then, and volee says so.

Two known limits of 0.34.0: in French, a line of an explanation may begin with `:`, and names of the code keep
their backticks in the text a session wrote.

#### What the session reads of your project

The session loads your own Claude Code settings and instructions, and no settings file of the copy: the agent
whose work is read could have written it. volee gives it the instructions of the project itself, from the base of
the change: `CLAUDE.md` and `AGENTS.md` of the root, and the files they name with `@` in the project (one level,
twenty files, 60 KB in all). It is not given the `CLAUDE.md` of a sub-folder, `.claude/rules`, or a rule that the
change itself adds.

### ai

| Name | Default | What it is |
| --- | --- | --- |
| `language` | a guess | The language every AI that volee starts or asks writes to you in, as you name it: `"français"`, `"Deutsch"`, `"pt-BR"`. One line, 40 characters at most |

```lua
ai = { language = "français" }
```

Without a choice and without this line, volee reads the `language` setting of Claude Code, where it never writes,
and with nothing there it is English. The line holds until you choose in volee or with `volee language`;
`volee language --guess` goes back to it. volee itself stays in English.

### practice

What volee does of [good practice](../guides/good-practice.md) by itself: one position, among three.

| Position | What volee does |
| --- | --- |
| `"look_after"` | What costs you nothing, said in the Journal with how to undo it. What has a cost is still only proposed |
| `"propose"` | Nothing by itself: it advises at a calm moment, and one key does it |
| `"never"` | Nothing is done, nothing is said |

```lua
practice = {
  position = "propose",                    -- for everything
  apart = { quiet_reports = "never" },     -- one practice, by its name
  projects = {
    docs = "look_after",                   -- a project, by its name in volee
    api = { position = "never", apart = { auto_merge = "look_after" } },
  },
  missions = { ["big-move"] = "never" },   -- a mission, by its name
}
```

`practice = "propose"` alone is the position for everything. The narrowest wins: a mission, then its project, then
everything. A practice set apart by its name wins over the position of a scope, even a narrower one. Between two
that name it, the narrowest wins.

The names are `heavy_session`, `model_by_task`, `quiet_reports`, `agents_at_once`, `coordinator_worth`,
`auto_merge`, `old_guessed_waits`, `close_finished`, `stuck_agent`, `share_machine`, `quota_stop` and
`hand_over`. [What each one does](../guides/good-practice.md#the-practices). `same_file` protects the work: no position turns it
off.

- **Only you change it**, in volee or with `volee practice`: no agent does. What you choose there goes to
  `settings.json` and wins over this line, and `r` goes back to it.
- **Some things are never done under a general position.** `close_finished`, `stuck_agent`, `share_machine` and
  `auto_merge` act by themselves only where they are set apart by their name. `auto_merge` also acts in a project
  that `auto_merge_repos` of your [rules](rules.md) lists, until you choose something for it in that project.
- **Some are only proposed in 0.34.0, whatever you choose.** A fresh conversation for a heavy lead
  (`heavy_session`) and a [coordinator](../guides/roles.md) for a mission that grows (`coordinator_worth`) wait for your yes.
  `hand_over` does nothing but by your command, `volee mission handover`.
- **`quiet_reports` is also for an action that is done** while another one of the mission goes on, when it leaves the
  agent above [nothing to decide](../guides/good-practice.md#a-report-that-asks-nothing).
- **`heavy_session` is also for a [heavy worker](../guides/good-practice.md#a-worker-that-has-grown-heavy).** Its next
  action goes to a fresh agent, and with no next action it is released: done under `look_after`, on your yes under
  `propose`. With no agent above it, it is released only on your yes.
- **Whatever you choose**, volee never deletes work, merges on checks that fail, still run or cannot be read, or
  publishes without your yes.
- **A practice added by a later version** is proposed, not done, to somebody who answered in volee before it
  existed. A position written here covers what comes later.

### share

Read only where the practice `share_machine` holds something. volee counts the whole test runs that the hooks of
your agents say are running. At least that many run: a wrapper, a command in the background or another terminal
is not counted. From two, the top line says how many.

| Name | Default | What it is |
| --- | --- | --- |
| `at_once` | `2` | From how many whole test runs seen at once the next action of a mission waits. `0` holds nothing |
| `first` | `"nobody"` | Who goes first when a run ends. `"nobody"`: every held action goes on together. `"by_hand"`: none goes by itself, you say who with `U`. `"nearest"`: the mission with the fewest actions left, then one more a minute |

Both are read again when you save the file. Only the next action of a mission waits, where an agent rests: no
command is delayed, refused or stopped. A hold lasts 15 minutes at most, ends by itself when a run ends, when the
runs cannot be counted and when the daemon starts again, and `U` lets it go. An action you started yourself is
never held.

### limit

The [limit of your subscription](../guides/good-practice.md#the-limit-of-your-subscription), for the practice
`quota_stop`.

| Name | Default | What it is |
| --- | --- | --- |
| `read` | `true` | The agents volee starts get a status line that reads the share used, and runs yours. `false`: they get none, and the limit is unknown |
| `near` | `80` | From which share the limit is near, in percent, of the 5 hours or of the week |

`near` is read again when you save the file. `read` counts for the agents started after. An agent keeps the status
line you had when it was started.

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
| `hard` | `"fable"` or the one of `best`: see below | The model of hard work |
| `best` | `"opus"` | The model of ordinary work: write code, review, and anything volee is not sure of |
| `reads` | `"sonnet"` | The model of light work that only reads, lists or checks |
| `light` | `"haiku"` | The model of light work that tidies or prepares |

volee chooses between them [when you name none](commands.md#the-model-volee-chooses). The review of
finished work has [a model of its own](rules.md#review).

**What `hard` is at first.** If you start with this version, it is `"fable"`, from the moment you answer the question of
[good practice](../guides/good-practice.md) in the guided start. If you already had volee, it stays the model of `best`
until you write the line yourself: an update never moves your hard work to a dearer model.

**Your account may not have that model.** volee cannot know it before it starts an agent. So it tells Claude Code to go
on with the model of `best` in that case, and says so when it starts the agent. On some plans, Fable is also [paid with
usage credits](https://code.claude.com/docs/en/model-config): write `hard = "opus"` if you do not want it.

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
| `settings.json` | What you chose with `,`, good practice included | volee |
| `tui.json` | The theme and the birds | volee |
| `sound.json` | The sounds | volee |
| `repos.json` | The projects you added | volee |
| `instructions/` | [Your own instructions](commands.md#your-own-instructions) per role | You |

`background` in `tui.json` is what `b` changes in the theme window: `"terminal"` or `"theme"`. `birds` keeps the
plumage and the way the birds are drawn, and `birds_after` the wait you chose. volee keeps what else the file
holds.

What you chose over a line of `config.lua` is in these files twice, the second time under `over_config_lua`.
Without it, as for a choice made before 0.31.0, the line of the file wins. For the sounds, what you chose wins key
by key, and `config.lua` holds the rest. The program that plays the sound is only in `config.lua`.

`sides.json`, in the folder where volee keeps what it remembers ([`VOLEE_STATE_DIR`](environment.md)), holds the
side of the tree each mission has, so that nobody moves from one start to the next. `sides.lock`, beside it, is
held by the window that writes. Losing them costs only the sides. `view.json`, in the same folder, keeps the tree or
the list, how close the tree is, the order of the list and what is folded in it.

If volee cannot read one of its files, it says so, leaves it as it is, and takes the careful side: no
sound, no review by itself unless it remembers that you chose it, and a lead that does not answer for
you.
