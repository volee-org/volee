# Configuration

Everything volee reads is in `~/.config/volee/` (or `$XDG_CONFIG_HOME/volee`,
or `$VOLEE_CONFIG_DIR`). Every file is optional.

| File | Holds | Written by | Read |
| --- | --- | --- | --- |
| `config.lua` | The machine's settings | You, or the setup when there is none | When the daemon starts, and [some keys](#settings-chosen-in-volee) when it changes |
| `settings.json` | [Settings chosen in volee](#settings-chosen-in-volee) that have no other file | volee | When it changes |
| `repos.json` | Repositories added without editing Lua | `volee repos add`, `rm`, the setup | When it changes |
| `rules.lua` | Risk, review, merge and held questions | You | When it changes |
| `tui.json` | The theme and the birds chosen in volee | volee | When it changes |
| `sound.json` | The sounds chosen in volee | volee | At each sound |

Rules are covered in [Rules files](../reference/rules.md), since a repository
can bring its own. The other files are described here.

```sh
volee config init                          # write a commented example config.lua
volee config init --repo ~/code/api        # or one that lists these repositories
volee config check                         # run it and show what it sets
volee config path                          # where it is
```

Restart the daemon after changing `config.lua` (`volee daemon stop`; the next
command starts it), except for the settings of the next section, which are
read again by themselves. A `config.lua` written while the daemon runs without one is
picked up as it is.

## Settings chosen in volee

`,` in the interface opens [the settings](interface.md#settings). They can also be
written in `config.lua`, under the same names:

| Name | In the window | Default |
| --- | --- | --- |
| `lead.answers` | the lead answers for me | off |
| `review.auto` | automatic review | off. An install from before volee 0.31.0 keeps it on |
| `reports.enabled`, `reports.wake` | reports: `wake`, `wait` or `none` | `wake` |
| `sound.enabled` | sounds | on |
| `sound.volume` | volume | 70 |
| `sound.question`, `sound.permission`, `sound.opinion`, `sound.finished` | a question, a permission, an opinion asked for, finished work: a sound or `none` | a sound, `none`, `none` |
| `sound.remind_after` | remind me after: minutes, `0` for never | 30 minutes |
| `sound.quiet_hours` | quiet hours, such as `22:00-08:00`. For none, leave it out of `config.lua` | none |
| `notifications.enabled`, `sound.notify_unfocused` | system notification: `unseen` (no volee in front of you, open or not), `closed` (only while none is open) or `none` | `unseen` |
| `theme` | theme | `auto` |
| `animations` | animations | on |
| `birds_after` | birds at rest | 5 minutes |
| `birds.feathers` | plumage: `swallow`, `pompon` or `nightingale`. Not in `config.lua` | `swallow` |

**Every line changes in volee, whether or not `config.lua` says it.** What you choose in
volee over a line of `config.lua` wins from then on; the window and `volee config ls` give
both, and `r` (or `volee config reset`) goes back to the line. A line you write in
`config.lua` after a choice wins until you choose again. volee never writes `config.lua`.
A change holds at once, in the daemon and in every open interface; an edit by hand,
within two seconds.

What you choose goes to `settings.json`, `tui.json` or `sound.json`. What was chosen over
a line of `config.lua` is there twice, the second time in `over_config_lua`: without it,
as for a choice made before volee 0.31.0, the line wins. `lead.answers` counts only when
you chose it in the window; a "no" you write in `config.lua` after a yes holds. A `notify_unfocused`
written in `sound.json` for volee 0.26 counts until you choose one here. volee keeps what
it does not know in them. When one of them cannot be read, volee leaves it as it
is, refuses to change it and says so in the window and in the Journal. The lead then
does not answer for you, and nothing is reviewed by itself unless volee remembers
that you chose it, or `config.lua` turns it on. When it is `config.lua` that does not load, what it said last holds.

The automatic review switched off starts nothing more, not even a review that was
waiting; one that runs already completes. Switched on again, it reads what finishes from then on: ask
with `r` for the rest.

```sh
volee config ls                   # each setting, its value, where it comes from
volee config set reports wait     # choose one
volee config reset reports        # back to config.lua, or to the default
```

No agent changes a setting: the daemon looks at who calls. A script with no terminal
may change the theme, the animations, the birds and the sounds, among those of the
system (`volee sound ls`), but neither the reminder nor the quiet hours. The rest
needs a terminal of yours, and `lead.answers` the window or `config.lua`. A program
in a terminal is not proven to be you, and the Journal says so: while the lead answers
for you, the top line of every open volee says it, and when `config.lua` gives it. If something else writes `lead.answers` in `settings.json`, it does not
count, and the Journal says so. An agent that can run any command can still edit
`config.lua` itself: see
[ADR 0066](../adr/0066-settings-volee-writes.md).

## config.lua

It is Lua that returns a table, run in the same sandbox as the rules (no `io`,
no `require`, limited time and memory). It is data: a function in it is an
error. Unknown keys are errors, so a typo never becomes a setting that
silently does nothing. When the file fails, the error says the file and the
line, and the daemon runs with the defaults.

```lua
return {
  repos = {
    api = { path = "~/code/api", base = "develop", merge = "squash" },
    web = { path = "~/code/web" },
  },
  hooks = { port = 47835, permission_timeout = 3600 },
  review = { auto = false },
  editors = {
    { name = "nvim", where = "pane", open = "nvim +{line} {file}", open_dir = "nvim {dir}" },
  },
  theme = "nord",
}
```

Because it is Lua, a value can be computed:

```lua
local repos = {}
for _, name in ipairs({ "api", "web", "docs" }) do
  repos[name] = { path = "~/code/" .. name }
end
return { repos = repos }
```

## repos

One entry per repository you want to name. The key is a name made of letters,
digits, `-`, `_` and `.`. volee finds the repository of every session by its
directory whether it is listed or not; an entry adds a name and settings.

| Key | Meaning |
| --- | --- |
| `path` | The main checkout. `~` is expanded. Required. |
| `base` | The branch work is compared with and merged into. When unset, volee reads it from git. |
| `merge` | How a pull request is merged: `"merge"`, `"squash"` or `"rebase"`. When unset, the first the repository allows. A repository without a remote is merged with a merge commit. |
| `check` | The command that says whether work on it passes, run from the root of a worktree. volee never runs it: it sees an agent run it, and says before a merge whether what is delivered is what it passed on ([The proof](decisions.md#the-proof)). `volee repos check <name> "<command>"` declares it without editing Lua, and wins. |
| `versions` | Whether what is wrong in it goes in its next version (`volee fix`, [Versions](concepts.md#versions)). When unset, it does when its latest tag is a version: `v1.2.3` or `1.2.3`. |

`repos.json`, beside `config.lua`, holds the repositories added with
`volee repos add <path>` or by the setup. An entry of `config.lua` wins over one
of the same name or path, and volee never rewrites `config.lua`.

### The base branch

Every screen and the merge use the same rule. The first of these applies:

1. `repos.<name>.base`;
2. the other branch the branch tracks;
3. the branch its reflog says it was created from;
4. the branch checked out in the main checkout, when it holds the commit the
   branch was created at (where `claude -w` forks from);
5. the default branch of `origin`;
6. else a **guess**: the default branch, or the nearest local branch that is
   not already merged into another.

A guess is shown as `(guess)`. The merge confirmation says it, nothing is
merged by itself on it, and a refused merge asks you to set `base`.

## hooks

| Key | Default | Meaning |
| --- | --- | --- |
| `port` | unset | The port on `127.0.0.1` where the daemon receives Claude Code's hooks. Unset, the daemon takes `47835` or, when that is taken, a free port, and remembers the choice in `hook-port` in the state directory so that it stays the same across restarts. `volee doctor` says which port is in use and why. Set it to choose; a port you set that is taken stops the daemon. |
| `permission_timeout` | `3600` | Seconds a permission request waits for your decision; afterwards only Claude Code's own dialog remains. A question waits for a day, or for this when it is longer. |

Both are written into the hook entries by `volee agents setup`: run it again
after a change. A connection written before 0.26 says an hour for a question too:
until you accept the update volee offers when it starts, Claude Code ends the hold
after that hour ([what happens then](interface.md#a-question-volee-no-longer-holds)).

## review

| Key | Default | Meaning |
| --- | --- | --- |
| `enabled` | `true` | Whether finished work is reviewed at all. |
| `auto` | `false` | `true`: review as soon as an agent has finished work, on your quota; `false`: only when you ask (`r`). |
| `timeout` | `300` | Seconds one reviewer may run. |
| `concurrency` | `1` | Reviews running at once. |
| `explain` | `"on_a_key"` | When the explanation of a finished work is written without being asked: `"on_a_key"` (never), `"several_parts"` (when the work touches several parts), `"always"`. Also in the Settings (`,`), line "explanation of a change", which says what each value spends; what you choose there is kept over this line, and `r` goes back to it. |

The review is a session of Claude Code that volee starts in the agent's worktree, on
your Claude account, with a request of its own. It can only read: three tools (`Read`,
`Grep`, `Glob`), no shell, no tool that writes, no network tool, no tool of an MCP
server, no hook, and a ceiling on its cost. volee reads the commits and the diff itself
and gives them to it as data. **This is no longer Claude Code's `/code-review`; you can
still run it yourself** in a session of your own.

Before 0.34.0 the review session had a shell limited to git commands, and it read the
settings of the worktree. A repository whose configuration names a program could make
it run that program, and it could read or write outside the worktree. Update if you
review the work of agents in a repository you do not fully trust, or with `review.auto`
on.

The model and the number of reviewers come from the [rules](../reference/rules.md). One
reviewer reads quickly and gives at most six findings. A second reviewer, which a high
risk change has by default (`high_reviewers = 2`), reads thoroughly, with more to look
for, and gives at most twelve. On the made-up changes volee was measured on, the quick
reading found four planted defects of five on the largest one and the thorough reading
five.

### The explanation of a change

The same session can explain a change before you read its diff: what changes, why, at
most five places to look at first, what is not in it, and, when it helps, one path through
the code. You ask for it in the review window, or from a shell:

```sh
volee review <agent> --price              # what it would cost; nothing is asked
volee review <agent> --explain            # ask for it, wait, print it
volee review <agent> --explain --with-review   # the review too, in one session
```

- **What it costs is said before.** The seconds first, then the tokens, which count in
  your quota: a few cents at most as an equivalent, never a bill. The figures come from
  sessions volee measured, then from your own machine's. After, it says what it really
  cost and which model answered.
- **It is kept for the commit.** Asking again for the same commit asks nothing. After one
  more commit it is still shown, said to be "of" the older commit.
- **volee checks what it can.** Each place must exist at that commit. Each link of the
  path must have its name on that exact line: a link not found is kept, marked, and
  counted ("4 of 5 links found"). The rest is an opinion of a model, and is said to be.
- **In your language.** The language of the AI you chose (`volee language`, or the line
  "language of the AI" of the Settings, where `↵` lets you type it), names
  of the code left as they are. When the answer came back in another language, it says
  "asked in X, came back in Y": your own Claude Code instructions can win over volee's
  request.
- **Only you ask**, and only you stop a writing. An agent can read what is written.
- Above 250 KB of diff nothing is asked, and volee says so.

### What the session reads of your project

The session loads your own Claude Code settings and instructions, and no settings file of
the worktree: the agent whose work is read could have written it. volee gives it the
project's instructions itself, from the **base** of the change: `CLAUDE.md` and
`AGENTS.md` of the root, and the files they name with `@` in the repository (one level,
twenty files, 60 KB in all). Not given: the `CLAUDE.md` of a sub-folder, `.claude/rules`,
and a rule that the change itself adds. Having no shell, the session cannot run your
tests or read more history than the commits of the change.

## descriptions

| Key | Default | Meaning |
| --- | --- | --- |
| `enabled` | `true` | Whether each agent gets a one-line description. |
| `model` | `true` | `false`: the line is the first sentence of the task and no model is called. |
| `language` | unset | The language to write in, in words (`"french"`). Unset: the `language` setting of Claude Code, else the language of your messages, else the system's. |
| `model_name` | `"haiku"` | The model Claude Code runs. |
| `timeout` | `90` | Seconds one description may take. |

The line says what an agent is for. It is written once, from the task the agent
was given or the first thing you asked, by a small model run with no tool and no
hook on your Claude account (about twenty calls on a day with twenty agents),
and again only when the task really changes. It shows in the card (`o`) and
under an idle card in the tree. See
[ADR 0033](../adr/0033-agent-description.md).

## claude

| Key | Default | Meaning |
| --- | --- | --- |
| `command` | `"claude"` | The Claude Code program volee runs itself: the review and the resume of a stopped session. Set it when `claude` is not on the daemon's `PATH`. |
| `best` | `"opus"` | The model of the work that needs the best one: code, a review, an analysis. A name that follows new versions, or an exact one. |
| `light` | `"haiku"` | The model of what needs no thought: preparing, tidying. |

`best` and `light` are what volee chooses between when a launch names no model
([how it chooses](cli.md#the-model-and-the-effort)).

## practice

What volee does of good practice by itself
([ADR 0079](../adr/0079-volee-looks-after-good-practice.md)): one position, among three.

| Position | What volee does |
| --- | --- |
| `look_after` | What costs you nothing, said in the Journal with how to undo it. What has a cost is still only proposed. |
| `propose` | Nothing by itself: it advises at a calm moment, and one key does it. |
| `never` | Nothing is done, nothing is said. |

It is asked once, in the guided start; somebody who updates is asked once in the
interface, and until they answer volee does and says nothing new. It is changed in
[the window](interface.md#good-practice), or written here:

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

The narrowest wins: a mission, then its project, then everything. A practice set apart by
its name wins over the position of a scope, even a narrower one; between two that name
it, the narrowest wins. The names are `heavy_session`, `model_by_task`, `quiet_reports`,
`agents_at_once`, `coordinator_worth`, `auto_merge`, `old_guessed_waits`,
`close_finished`, `stuck_agent`, `share_machine` and `hand_over`.
`same_file` protects the work: no position turns it off.
`check_in_brief`, `short_instructions`, `quota_stop`, `right_window` and `long_wait` are
not in this version: nothing reads them yet, so they are shown nowhere and volee refuses
to set one. A line that names one still loads, is kept, and changes nothing.

As for every setting, what you choose in volee wins over the line, and `r` goes back to
it. What you choose goes to `settings.json`, under `practice`. Only you change it, from
the interface: no agent does.

Some things are never done under a general position. `coordinator_worth` is advice
only. Set to `look_after` by its name, `coordinator_worth`
still proposes the coordinator of [a mission that
grows](interface.md#a-mission-that-grows) in this version, and the command that launches
the agent says why: that start was not yet seen whole twice in a row. `close_finished` is done only
where it is set apart by its name. For a mission in several projects the most careful of them holds (a project set to
`never` always wins), and a mission whose projects volee cannot all name is proposed at
most. `stuck_agent` (an agent said
[`volee done --stuck`](cli.md)) adds its proposed action without an advice only where it
is set apart by its name; it never starts or stops anybody. `share_machine` holds the next
action of a mission only where it is set apart by its name ([share](#share)). `hand_over`
([the work that is left](interface.md#the-work-that-is-left)) does nothing in this
version, whatever is chosen: no advice, nobody handed over, only your command `volee
mission handover`. When it comes back it hands an agent over to
another mission only on your yes, even where it is set apart by its name:
the trial where the agent delivers by itself in the mission it joined passed once in
three, and doing the clean case alone comes back when it passes each time; it never moves
a commit. `auto_merge` is done only where it is set apart by
its name, or in a repository that `auto_merge_repos` of your
[rules](../reference/rules.md) lists, and with every limit of
[the automatic merge](decisions.md). Whatever you choose, volee never deletes work,
merges on red or publishes without your yes.

A practice added by a later version is proposed, not done, to somebody who answered
before it existed in the interface. A position written here covers what comes later.

Where volee proposes, an advice is one part of the row of notices of the main screen, and
`!` opens it: yes, not now, or always (see
[the interface](interface.md#an-advice)). It is said only while the agent it is about
rests and nothing waits for you, one at a time. An advice you answer "not now" twice, for
the same agent, project or mission, is not said again. The window lists what was
silenced, and `g` gives it back.

For `auto_merge`, per project: `never` merges nothing and says nothing; `propose` offers
the merge as an advice once the work would pass, and yes merges it; `look_after`, set
apart for the project, merges by itself. A repository listed in `auto_merge_repos` merges
as before until you choose something for `auto_merge` in that project. Under every
position, nothing is merged on checks that fail, still run or cannot be read.

In volee 0.32.0 eight practices follow the setting: `quiet_reports`, `auto_merge`,
`old_guessed_waits`, `close_finished`, `stuck_agent`, `share_machine`, and, only on
your yes whatever is chosen, a fresh conversation for a heavy lead (`heavy_session`)
and a coordinator for a mission that grows (`coordinator_worth`). `hand_over` does
nothing in this version but by your command. At a launch the interface also reads
`model_by_task`, `agents_at_once` and `same_file`: it fills in or says one line, the
same under "volee looks after it" and "volee proposes". `check_in_brief`,
`short_instructions`, `quota_stop`, `right_window` and `long_wait` are not in this
version and are not shown.

## reports

| Key | Default | Meaning |
| --- | --- | --- |
| `enabled` | `true` | When a worker ends its turn, fails or asks, the agent above it (its coordinator or its lead) gets a short report, and a lead hears when a coordinator and all its workers rest ([ADR 0030](../adr/0030-reports-to-the-parent.md)). |
| `wake` | `true` | A parent at rest is woken on its socket, or resumed when its session stopped, at most once a minute. `false`: the report waits for its next turn. |

## history

| Key | Default | Meaning |
| --- | --- | --- |
| `days` | `14` | How long volee keeps the hook events Claude Code sends (what `volee events` prints). `0` keeps every one. The daemon reads it when it starts. When `config.lua` does not load, nothing is erased and `volee daemon status` says so. |

Hook events are nearly all of the database: a tool call carries what it wrote
or read. The daemon erases the old ones a minute after it starts, then every six
hours, and gives the space back to the disk
([ADR 0043](../adr/0043-old-events-are-erased.md)).

The text of the messages between agents, which the interface shows, comes from
these events and goes with them. So do the reports volee gave to agents, but the
last one of each ([ADR 0044](../adr/0044-the-messages-between-agents.md)).

What is **kept**, whatever their age: the journal (every decision, merge and
closing made through volee), missions and what they left to say, launches and
roles, questions asked with `ask_human` and their answers, reviews, comments and
descriptions. An agent idle for longer still says what it said: its summary (its
first request, its last words, what it launched, its last activity) is stored
before its events go, and stays while its session is listed or a launch names
it.

What is **lost**: the raw events themselves, so the text of old prompts, tool
calls and answers, and the trace of a permission answered in the terminal and
not through volee. Claude Code's own transcripts are not touched.

## lead

| Key | Default | Meaning |
| --- | --- | --- |
| `answers` | `false` | `true`: the lead above an agent may answer, in your place, a question that agent asks with its question tool, at any depth ([ADR 0031](../adr/0031-the-lead-answers-for-the-person.md)). Its yes counts as yours, to publish or to install included, and the agent reads that the lead gave it. You may still answer first; the Journal says who did. Tool permissions and questions asked with `ask_human` stay yours: volee refuses them from any agent. A yes to losing something (unpublished work, ignored files, an unproven branch) is yours too, but there volee can only tell the lead to leave it to you: it cannot guess what a free question means. A question the lead may answer makes no sound and no notification for two minutes (half of its hold when that is shorter), then calls you if nobody answered; it calls you at once when no lead can answer it. |

It is also the first line of [the settings](interface.md#settings), and holds as
soon as it changes. Agents already running keep the instructions they started with.

## prepare

| Key | Default | Meaning |
| --- | --- | --- |
| `minutes` | `15` | How long [preparing](interface.md#preparing-a-project) a worktree may take before volee stops it. |

What prepares each project is not in `config.lua`: you agree to it in the interface
or with `volee prepare`, and volee keeps your answer.

## disk

| Key | Default | Meaning |
| --- | --- | --- |
| `warn_below` | `20` | The top line warns when fewer GB than this are free on a disk your repositories are on. `0` never warns. |

## share

Read only where the practice `share_machine` holds something
([practice](#practice)). volee counts the whole test runs the hooks of your agents say
are running: at least that many run, since a wrapper, a command in the background or
another terminal is not counted. It reads no load average. From two, the top line says
how many, for everybody.

| Key | Default | Meaning |
| --- | --- | --- |
| `at_once` | `2` | From how many whole test runs seen at once the next action of a mission waits. `0` holds nothing. |
| `first` | `"nobody"` | Who goes first when a run ends. `"nobody"`: every held action goes on together. `"by_hand"`: none goes by itself, you say who with `U`. `"nearest"`: the mission with the fewest actions left, then one more a minute; a rule of thumb, not a measure. |

Both are read again when you save the file: the daemon is not started again. A mission
whose action waited the whole 15 minutes is not held again while the same runs go on:
a run volee never saw end costs it one wait, not one for each action.

Only the next action of a mission waits, where an agent rests: no command is delayed,
refused or stopped. A hold lasts 15 minutes at most, ends by itself when a run ends, when
the runs cannot be counted and when the daemon starts again, and `U` lets it go. An action
you started yourself is never held. It spares the disk and sets who starts first; it
saves no minutes.

## notifications

| Key | Default | Meaning |
| --- | --- | --- |
| `enabled` | `true` | A system notification (`osascript` on macOS, `notify-send` elsewhere) when an agent starts waiting for you and no volee interface is open, or none has the focus (`sound.notify_unfocused`). |

## sound

A sound when an agent needs you. The daemon plays it, so you hear a question
with no interface open; see [Sound](interface.md#sound) for how to choose it
without editing this file.

```lua
return {
  sound = {
    enabled = true,
    volume = 70,
    name = "Glass",
    question   = { enabled = true },
    permission = { enabled = false, name = "Ping" },
    opinion    = { enabled = false, name = "Purr" },
    finished   = { enabled = false, name = "Hero" },
  },
}
```

| Key | Default | Meaning |
| --- | --- | --- |
| `enabled` | `true` | `false`: never a sound. |
| `volume` | `70` | 0 to 100. `0` is silence. |
| `name` | per kind | The sound of every kind that names none: a system sound (`volee sound ls`) or the path of a file (`~/` works). |
| `question` | on | A question for you (`AskUserQuestion`, or `ask_human` from any AI), and an agent that [waits for you in its words](interface.md#an-agent-that-waits-in-its-words). `{ enabled, name }`. |
| `permission` | off | A permission request. `{ enabled, name }`. |
| `opinion` | off | An agent [would like your opinion](decisions.md#an-opinion) and goes on. It is heard once, with no reminder, and sends no system notification. `{ enabled, name }`. |
| `finished` | off | An agent finished work that is not merged. `{ enabled, name }`. |
| `remind_after` | `30` | Minutes after which the sound plays once more, and only once, for what still waits. `0`: never. A kind that is off has no reminder. |
| `quiet_hours` | none | Hours such as `"22:00-08:00"`, in local time, with neither sound nor system notification, whatever the kind. What waits stays on the screen, as always. At their end, one sound and one notification for all that still waits: see [below](#the-end-of-the-quiet-hours). |
| `notify_unfocused` | `true` | The system notification also shows while volee is open in a terminal you are not looking at. It needs a terminal that reports its focus; one that does not counts as looked at. |
| `player` | the system's | A command line that plays instead of the system's player. It gets the sound file and the volume (0 to 100) as its last two arguments. `"none"` plays nothing. |

The system's player is `afplay` on macOS, then `paplay`, `pw-play` or
`canberra-gtk-play` on Linux, found on the daemon's `PATH`. The system sounds
are those of `/System/Library/Sounds` and `~/Library/Sounds` (macOS) and of the
freedesktop sound theme (Linux). `canberra-gtk-play` has no volume: the
system's is used. `volee doctor` says which player and which sounds were found.

One sound at most per change on the screen, and one every three seconds: several
questions that arrive together are one sound. A question you answered in the
terminal before volee noticed it plays nothing. Finished work that was
already finished when the daemon started plays nothing either.

`volee sound set`, the settings and the sound window write `sound.json` beside
`config.lua`; what is chosen there over a key of `config.lua` wins, key by key. The daemon reads both
at each sound, so a change applies without a restart. No command writes `player`,
which names a program volee runs: the one of `config.lua` always wins.

A value of `sound.json` that cannot be read costs no other key:

- a wrong `enabled` or `quiet_hours`, or a whole file that cannot be read (`config.lua` too): no
  sound, since you may have asked for silence. A wrong `enabled` of one kind silences that kind;
- any other key: its default;
- the system notification keeps its defaults: `notify_unfocused` on, no quiet hours.

volee says so beside the counts at the top of the screen until it is fixed, for example
`sound.json: "enabled" unreadable, no sound`, and so does `volee doctor`. `"quiet_hours": "none"`
means none.

### The end of the quiet hours

One sound and one notification, each by its own settings, however many things wait, and
nothing when nothing does:

- what had its reminder before these hours does not ring at their end;
- what came during them rings at their end only, with no reminder after;
- work that finished during them is not told at their end, even with `finished` on;
- with `remind_after = 0`, their end tells only what came during them.

## diff and editors

```lua
return {
  diff = "delta",  -- "delta", "lazygit", "nvim", or a command line
  editors = {
    { name = "nvim", where = "pane", open = "nvim +{line} {file}", open_dir = "nvim {dir}" },
    { name = "vscode", where = "app", open = "code -g {file}:{line}", open_dir = "code {dir}" },
  },
}
```

`delta` falls back to `less` when it is not installed; `nvim` needs
`diffview.nvim`; `lazygit` shows only what is not committed, and when there is
nothing, volee opens its own diff instead. A command line of
your own receives `{base}`, `{branch}` and `{dir}`.

Set or not, the diff opens in a popup over volee. Without `diff` in `config.lua`,
`d` asks which one to open when `lazygit` is installed (volee's own or lazygit)
and remembers the last in `tui.json`; with `diff` set, it opens that one with no
question.

An editor with `where = "pane"` is a terminal program, `"app"` opens its own
window; `e` uses `open` on a file, `E` uses `open_dir` on a worktree. Commands
are split into words before the placeholders are filled: no shell reads a path
or a branch name. Without `editors`, those of your personal `rules.lua` are
used, then `nvim`. A repository's rules file cannot define editors.

## view

| Key | Default | Meaning |
| --- | --- | --- |
| `view.back` | `"ctrl+q"` | In a [conversation](interface.md#the-live-view), the key that goes from INSERT back to NORMAL; pressed again, it closes it. In INSERT every other key goes to the agent. `"ctrl+<key>"` or `"alt+<key>"`. |
| `view.requests` | unset | A key that opens, over a conversation, [what waits for you elsewhere](interface.md#what-waits-for-you-while-you-are-in-an-agent), in INSERT too. It is taken only while the red badge shows; the rest of the time it goes to the agent. Same forms, and not the same key as `view.back`. Unset, `n` does it in NORMAL, so `ctrl+q` then `n` from INSERT. |

```lua
return { view = { back = "alt+q", requests = "alt+n" } }
```

A key that you type to an agent is a bad choice here: it would no longer reach
it. An old configuration that names a function key still loads.

## mouse

| Key | Default | Meaning |
| --- | --- | --- |
| `mouse.copy` | unset | The command that gets a [text selected with the mouse](interface.md#the-mouse) on its standard input. `"terminal"`: your terminal copies (OSC 52). Unset: `pbcopy`, `wl-copy`, `xclip` or `xsel`; over SSH, or with none of them, your terminal. |
| `mouse.open` | unset | The command that gets a web address as its last argument. Unset: `open` on macOS, `xdg-open` elsewhere; over SSH the address is copied instead. |

```lua
return { mouse = { copy = "wl-copy --primary", open = "firefox --new-tab" } }
```

Both are split into words and run with no shell. A command that has not ended after
three seconds is stopped, and volee says so.

## animations and theme

| Key | Default | Meaning |
| --- | --- | --- |
| `animations` | `true` | Cards that unfold, messages that travel, a border that pulses for you, a spinner on a working agent. They run only while something moves. `false`: a still screen. |
| `birds_after` | `5` | Minutes without a key or the mouse before the [birds](birds.md) show by themselves: `1`, `5`, `10`, `30` or `"never"`. The interface changes it too, in `tui.json`. |
| `theme` | unset | A name from `volee theme ls`. `space u t` changes it too, in `tui.json`. Unset and unchosen, the interface [follows the terminal](../reference/themes.md). |

## agents

| Key | Default | Meaning |
| --- | --- | --- |
| `agents.poll_interval` | `5` | Seconds between two listings of Claude Code's sessions, at least 1. A hook event asks for a new listing anyway. |

## tui.json

```json
{ "theme": "nord", "background": "terminal" }
```

`background` is `"terminal"` (keep your terminal's) or `"theme"` (paint the
theme's own). `birds` keeps the feathers and the pixels of [the birds](birds.md):
`{ "feathers": "swallow", "pixels": "auto" }`. The feathers are the setting `birds.feathers`. `birds_after` is the wait chosen with
`space u b`: minutes, or `"never"`. volee writes this file and keeps
what else it holds.
