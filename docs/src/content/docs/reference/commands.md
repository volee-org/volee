---
title: Commands
description: Every volee command and every option, grouped by what you want to do.
---

You can do everything from volee's screen. The commands are for a script, a second terminal, or the
agents themselves.

```sh
volee               # opens the screen
volee --help        # lists the commands
volee tell --help   # explains one
volee --version
```

In the tables, `<name>` is a word you give, and `[…]` can be left out. An agent is named by its name,
or by the first characters of its session id. A command that needs the daemon, the part of volee
that runs in the background, starts it if it is not there.

## Look at your agents

`volee ls` answers "who needs me?". `volee agents` answers "where is the code?".

| Command | What it does |
| --- | --- |
| `volee ls` | Lists your agents, those that need you first |
| `volee agents` | Lists the sessions with their branch, how far it is from its base, and what is finished |
| `volee anomalies` | Lists what volee finds wrong by itself: a message that did not arrive, a question that nobody answered. It repairs nothing |
| `volee events` | Lists what your agents told volee, the oldest first |

| Option | For | What it does |
| --- | --- | --- |
| `--json` | the four | Prints JSON, for a program |
| `--all` | `volee agents` | Adds the sessions that ended |
| `--session <id>` | `volee events` | Only this session |
| `--limit <n>` | `volee events` | Only the last ones |

## Start an agent

| Command | What it does |
| --- | --- |
| `volee launch worker <repository> <name> "<task>"` | One agent, for one task |
| `volee launch mission <name> "<objective>" --repo <repository>` | A coordinator, for one goal and several agents |
| `volee launch lead <name> ["<first task>"]` | A [lead](../guides/work-with-a-lead.md) |

`<repository>` is a name that `volee repos ls` gives, or a folder. For example:

```sh
volee launch worker shop-api cart-total \
  "Leave refunded lines out of the total"
```

From a [multiplexer](multiplexers.md), the agent opens in a new tab. From a plain terminal, it runs in
the background, and volee can open it.
volee refuses a name that is already taken, and offers a free one.

| Option | For | What it does |
| --- | --- | --- |
| `--repo <repository>` | `mission`, `lead` | A project it works on. For a mission, repeat it. For a lead, the folder it starts in |
| `--mission <name>` | `worker` | Adds the agent to a mission that is open |
| `--model <model>` | the three | Its model |
| `--effort <effort>` | the three | Its effort: `low`, `medium`, `high`, `xhigh` or `max` |
| `--worker-model <model>` | `mission`, `lead` | The model of the agents it starts |
| `--worker-effort <effort>` | `mission`, `lead` | Their effort |
| `--permission-mode <mode>` | the three | `manual`, `acceptEdits`, `auto` or `plan`. Refused to an agent |
| `--lead-answers <yes or no>` | `worker`, `mission` | Whether its lead [answers its questions for you](../guides/work-with-a-lead.md#let-it-answer-questions-for-you). Refused to an agent |

### The model volee chooses

When you name no model, volee chooses one from the words of the task, in English or in French, and
says why:

| The task asks to | Model | Effort |
| --- | --- | --- |
| Write code, or volee is not sure | best | `medium`, or `high` if it says that it is hard or risky |
| Look at something | best | `medium` |
| Review before a release | best | `high` |
| Analyze in depth, if the task says those words | best | `max` |
| Prepare, tidy, do something mechanical | light | `low` |

*Best* and *light* are `opus` and `haiku`, unless [you say otherwise](settings.md#claude).

## Follow a mission

| Command | What it does |
| --- | --- |
| `volee mission ls` | Lists the open missions |
| `volee mission show <name>` | Shows its actions, which are what it has to do, with their results |
| `volee mission ask <name> "<what>"` | Adds an action |
| `volee mission start <name> <number>` | Starts an action that waits |
| `volee mission drop <name> <number>` | Takes one out |
| `volee mission move <name> <number>` | Puts one last, or before another |
| `volee mission rename <name> <new name>` | Gives it another name to show. Its branch keeps the first one |
| `volee mission version <name> <x.y.z>` | Changes the version it prepares, or makes it prepare one |
| `volee mission close <name>` | Closes the mission and [tidies what it leaves](../guides/tidy-up.md#close-a-mission) |
| `volee fix <repository> "<what is wrong>"` | Adds a fix to the [next version](../guides/run-a-mission.md#prepare-a-version) of a project |

| Option | For | What it does |
| --- | --- | --- |
| `--all` | `ls` | Adds the closed ones |
| `--json` | `ls`, `show`, `close` | Prints JSON |
| `--model <model>`, `--effort <effort>` | `ask`, `start`, `volee fix` | Another model or effort. If the agent there runs with another one, a new agent does the action |
| `--now` | `ask`, `start` | Does not wait for the agent at work: a new one starts beside it |
| `--untested` | `start` | Releases a version whose tests volee did not see pass |
| `--before <number>` | `move` | The action it goes before |
| `--summary <line>` | `close` | The line kept with it |
| `--dry-run` | `close` | Says what would stop, go and stay. Changes nothing |
| `--remove <copy>` | `close` | Removes this copy even with files that git ignores, which are lost. Repeat it for another |
| `--undone <numbers>` | `close` | Closes without these actions, asked and not done: `--undone 2,3` |
| `--frozen` | `close` | Closes even if its coordinator is said to work, when volee saw that it ended its turn |

A mission is closed, renamed or released by you or by the lead above it, never by its coordinator.

## Answer and write

| Command | What it does |
| --- | --- |
| `volee answer <agent> "<answer>"` | Answers its question: in words, or with the number of a choice. One answer for each question, in order |
| `volee tell <agent> "<message>"` | Writes to it. `mission:<name>` writes to the coordinator of a mission. `-` reads the message on the standard input |
| `volee tell --list` | Lists the last messages, and where each one is |
| `volee tell --take-back <number>` | Takes back a message that has not left |

| Option | For | What it does |
| --- | --- | --- |
| `--question <id>` | `volee answer` | Which question, when the agent asks several |
| `--wait <seconds>` | `volee tell` | How long to wait for the proof that it arrived: 20 seconds if you say nothing |
| `--json` | `volee tell --list` | Prints JSON |

A permission is never answered by a command. An agent can write only to those under it, and cannot
answer in your place, unless it is a lead you [allowed to](../guides/work-with-a-lead.md#let-it-answer-questions-for-you).

## Change an agent

| Command | What it does |
| --- | --- |
| `volee tune <agent>` | Shows its settings, or [changes them](../guides/give-work.md#change-its-model-or-what-it-may-do) |
| `volee resume [<agent>]` | Lists the agents that were cut, or resumes one |
| `volee link <session> worker` | Puts it under a lead or in a mission |
| `volee link <session> mission <name>` | Makes it the coordinator of a mission |
| `volee link <session> lead` | Makes it a lead |
| `volee link <session> alone` | Takes its role away |

| Option | For | What it does |
| --- | --- | --- |
| `--model <model>` | `tune` | Its model |
| `--effort <effort>` | `tune` | Its effort |
| `--permission-mode <mode>` | `tune` | Its permission mode. Yours only |
| `--lead-answers <who>` | `tune` | `yes`, `no`, or `general` to follow the setting for all. Yours only |
| `--yes` | `tune`, `resume --all` | Does not ask: agrees to end what runs with the agent, or to resume them all |
| `--cancel` | `tune` | Lets go of a change that waits |
| `--all` | `resume` | Resumes them all, except those you may have ended yourself |
| `--json` | `tune`, `resume` | Prints JSON |
| `--lead <lead>` | `link … worker`, `link … mission` | The lead it works for |
| `--mission <name>` | `link … worker` | The mission it works for |
| `--objective <text>` | `link … mission` | What the mission is for |

## Take finished work, and tidy

| Command | What it does |
| --- | --- |
| `volee merge <agent>` | [Merges its work](../guides/read-and-merge.md#merge) |
| `volee tidy <copy>` | Removes a copy whose work is merged. Its branch stays |
| `volee set-aside <agent or copy>…` | [Puts away work](../guides/tidy-up.md#put-away-work-you-do-not-want-now) that nobody wants now. Its branch stays |
| `volee release <worker>` | Ends a worker that delivered everything, and removes its copy |

| Option | For | What it does |
| --- | --- | --- |
| `--dry-run` | the four | Checks everything, says what would happen, changes nothing |
| `--taken-by <who>` | `volee release` | Another agent or branch went on with its work: its copy and its branch stay. A lead cannot say so, only the coordinator or you |

These commands are yours. An agent is refused, except a lead for the work under it, and a coordinator
for `volee release`.

## Set volee up

| Command | What it does |
| --- | --- |
| `volee demo` | The real screen, on invented agents. Writes nothing, costs nothing |
| `volee setup` | [Finds your projects](../start/first-start.md) with the help of an AI, or without. Writes only what you agree to |
| `volee doctor` | Says what is missing, and what puts it right. Writes nothing, except with `--remove` |
| `volee agents setup` | Adds volee's lines to [your agent's settings](agents.md#what-volee-writes-in-its-settings) |
| `volee agents status` | Says if they are there |
| `volee agents remove` | Takes them out, and nothing else |
| `volee repos ls` | Lists the projects volee knows |
| `volee repos add <path>` | Adds one |
| `volee repos rm <name>` | Forgets one. The project itself is not touched |
| `volee completions <shell>` | Prints what completes the commands with tab: `bash`, `elvish`, `fish`, `powershell` or `zsh` |

| Option | For | What it does |
| --- | --- | --- |
| `--detect` | `volee setup` | Only prints what it finds |
| `--json` | `volee setup --detect`, `volee agents status` | Prints JSON |
| `--model <model>` | `volee setup` | The model of the AI that helps: `sonnet` if you say nothing |
| `--agent <agent>` | `volee agents setup`, `status`, `remove` | Only this agent, such as `claude` |
| `--project [<folder>]` | the same three | One project, instead of your whole account |
| `--dry-run` | the same three | Says what would be done, writes nothing |
| `--project <folder>` | `volee doctor` | The project whose connection is checked |
| `--user` | `volee doctor` | Only the connection of your account |
| `--remove` | `volee doctor` | Takes volee's lines out of the project, or of your account with `--user` |

## Choose your settings

<!-- re-read with the next release: `volee config ls` will print a second line, "chosen in volee; config.lua says on,
line 12". `volee config check` will say "what is chosen in volee over a line of this file wins". The window of the
themes will say "config.lua sets theme = "nord": the one you keep here wins over it." `volee theme ls` will say "…:
`theme set` wins over it.", or "chosen in volee; config.lua says "nord": `volee config reset theme` goes back to it."
`theme set` will no longer refuse a key of config.lua. The line "config.lua sets sound.volume, which wins: change it
there" goes away: the setting changes, and `sound set` no longer refuses a key of config.lua. `volee sound status`
will say "(config.lua holds the rest, key by key)". -->

| Command | What it does |
| --- | --- |
| `volee config ls` | Lists the settings, their value, and where each comes from |
| `volee config set <name> <value>` | Changes one |
| `volee config reset <name>` | Goes back to its default |
| `volee config init` | Writes an example of `config.lua`, if there is none |
| `volee config check` | Says whether `config.lua` is right |
| `volee config path` | Says where it is |
| `volee theme ls` | Lists the [themes](themes.md) |
| `volee theme set <name>` | Chooses one |
| `volee sound status` | Says what rings, and with which player |
| `volee sound ls` | Lists the sounds of your system |
| `volee sound test [<kind>]` | Plays one: `question`, `permission`, `opinion` or `finished` |
| `volee sound set <name> <value>` | Changes one, such as `volume 40` or `permission.enabled on` |

| Option | For | What it does |
| --- | --- | --- |
| `--repo <folder>` | `volee config init` | Writes a file that lists this project. Repeat it for another |
| `--no-auto-review` | `volee config init` | Writes a file that turns the automatic review off. Without a file: `volee config set review.auto off` |

The names are in [Settings](settings.md). An agent is refused.

## Prepare the copies

What volee runs in a new copy of a project, before the agent starts: installing the packages, most
often. [Where you choose it](../guides/give-work.md#know-where-it-works)

| Command | What it does |
| --- | --- |
| `volee prepare show [<project>]` | Shows what would run. Runs nothing |
| `volee prepare agree [<project>]` | Shows it, with the command that agrees to exactly that |
| `volee prepare never [<project>]` | Never prepares this project |
| `volee prepare retry <agent>` | Tries again, for an agent that did not start |
| `volee prepare skip <agent>` | Starts it without |
| `volee prepare stop <agent>` | Stops a preparation. The agent does not start |
| `volee prepare give-up <agent>` | Gives up an agent that did not start |

| Option | For | What it does |
| --- | --- | --- |
| `--agent <agent>` | `show`, `agree` | For an agent that waits: what changed since you agreed |
| `--run <command>` | `agree` | Runs this instead of what volee found. Repeat it, in order |
| `--copy <file>` | `agree` | Copies this file, that git ignores. Repeat it for another |
| `--shown <code>` | `agree` | Agrees to what you have just read. The code is given with it |

`volee prepare agree` and `volee prepare never` are refused to an agent.

## Run the background part

| Command | What it does |
| --- | --- |
| `volee daemon status` | Says whether it runs, and what it found |
| `volee daemon start` | Starts it, if it does not run |
| `volee daemon stop` | Stops it. Your agents go on, and ask in their own terminal |
| `volee daemon run` | Runs it in this terminal, with its logs |
| `volee daemon install` | Starts it with your session, by launchd on macOS and systemd on Linux |
| `volee daemon uninstall` | Stops doing that |

`--print`, with `volee daemon install`, only shows the file and where it would go.

## The commands your agents type

volee tells an agent about these when it starts it. You do not need them.

| Command | What it does |
| --- | --- |
| `volee done "<result>"` | Its action is done, and what came of it |
| `volee waits "<why>"` | It cannot go on without your word, and has no other way to ask |
| `volee feedback "<text>"` | Shows you something, asks what you think, and goes on |
| `volee deliver` | Brings the work of a worker into the branch of its mission |
| `volee propose <command>` | Types a command in [a pane or a window near it](multiplexers.md#what-each-one-can-do), and does not run it: you press Enter |
| `volee mcp --join <name>` | Serves the [MCP tools](mcp.md) to another AI |

| Option | For | What it does |
| --- | --- | --- |
| `--next <goal>` | `volee done` | An action it proposes, for you or the agent in charge of it to choose. Repeat it for another |
| `--action <mission>/<number>` | `volee done` | Which action, when it had several |
| `--over` | `volee waits`, `volee feedback` | It no longer waits, or takes back what it asked |
| `--look <address or file>` | `volee feedback` | What you are to look at |
| `--answer <answer>` | `volee feedback` | An answer to choose from: two to six of them |
| `--about <subject>` | `volee feedback` | A name for the subject. Asked again, it replaces the one before |
| `--harness <kind>` | `volee mcp` | What the AI runs in, such as `codex` |
| `--project <path>` | `volee propose` | During the setup only: a project to propose |
| `--ignore <path>`, `--because <why>` | `volee propose` | During the setup only: a project to leave out, and why |

## What a command answers

A command that is refused says why, changes nothing, and ends with a code that is not zero.
`volee anomalies` always ends with zero, whatever it finds.
