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
| `volee usage [mission]` | Shows how near the limit of your subscription is, then what each mission and each of its agents used. [More below](#what-your-agents-used) |
| `volee usage [mission] --let-go` | Lets what waits for the limit of your subscription go on now |

| Option | For | What it does |
| --- | --- | --- |
| `--json` | the five | Prints JSON, for a program |
| `--all` | `volee agents` | Adds the sessions that ended |
| `--session <id>` | `volee events` | Only this session |
| `--limit <n>` | `volee events` | Only the last ones |

`volee ls` and `volee agents` say `waits for you` for an agent that rests and says that it does, and `seems to
wait` when volee only guesses it. `interrupted` is the time an agent was cut after you told it something, when it
did not go on. `delivered` is how many commits an agent handed over to the branch of its mission. No word of a
message is printed.

### What your agents used

`volee usage` shows the missions that are open, then the agents in no mission, such as a lead. With a name, it shows
that mission only, even closed.

```text
$ volee usage cart
cart
2 of 3 agents read

tokens, read             requests   input  read again written 5m      1h       ?  output   largest
all                           212      3k       21.4M          0    610k       0    184k      163k
  Sonnet 5.6 66%, Opus 5.6 34%
cart                           96      1k        7.2M          0    240k       0     52k      118k
  Opus 5.6 100%
api, released                 116      2k       14.2M          0    370k       0    132k      163k
  Sonnet 5.6 100%
web                       unknown

weight, an estimate by the list prices read on 2 January 2027
all                            $8.63
cart                           $4.40
api, released                  $4.22
web                       unknown

unknown: volee has no transcript of it to read. No sum counts it.
```

The first line, above this, is the limit of your subscription:

```text
Limit: 82 % of the 5 hours (again in 1 h 10), 40 % of the week (again in 3 days); read 2 min ago
```

It is what Claude Code said last to an agent that volee started. After half an hour with nothing newer, it is said to be
`old`. `Limit unknown` says why. Under it is what [waits for the
limit](../guides/good-practice.md#the-limit-of-your-subscription). `volee usage --let-go` lets it go, and nothing waits
then before another window comes near. With the name of a mission, only what waits there goes. No agent can type it.

There are two tables, because they do not say the same thing.

- **The tokens are read** in the files Claude Code writes. Each request counts once. `read again` comes from the cache,
  `written 5m` and `1h` went to the cache for that time, and `?` is when Claude Code does not say. `largest` is the
  longest conversation sent in one request. Under each agent, the part of each model.
- **The weight is an estimate**, by the list prices of the models and their date. It compares two agents. It is not what
  you pay, and nobody publishes how a subscription counts.

An agent counts with its subagents and its earlier conversations. One that was `released`, or `moved` to another
mission, still counts for what it did here. `unknown` is an agent whose file volee cannot read: it is never shown as
zero, and no sum counts it. `in part` means that the rest is not read yet, or is gone.

volee reads what is new every 30 seconds, and keeps only numbers. Seven days after a mission is closed, it keeps the
sums of each agent and model, and no longer each request. When two agents share the start of a conversation,
the mission counts it once: it can be less than the sum of its agents.

## Start an agent

| Command | What it does |
| --- | --- |
| `volee launch worker <repository> <name> "<task>"` | One agent, for one task |
| `volee launch mission <name> "<objective>" --repo <repository>` | A coordinator, an agent that leads one mission, for one goal and several agents |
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
| `--because "<why>"` | `worker`, `mission` | Says why it is another subject than an open mission, when volee is not sure. [You are asked](../guides/run-a-mission.md#one-subject-one-mission), and nothing starts before you answer |
| `--questions-first` | `worker`, `mission` | For a vague task: the agent first asks you its questions, each with the answer it advises, then works. Off unless you give it. Anybody may ask for it |

A launch on the subject of an open mission [joins that mission](../guides/run-a-mission.md#one-subject-one-mission).
For the rest, volee says what it has to say, and refuses nothing: why it chose this model, how many agents already
work when this one makes more than three, and a file that this task and the action of another agent both name.
The first two follow [good practice](../guides/good-practice.md#the-practices): set to `never`, they say nothing, but for
a model or an effort you name that volee would not have chosen.
The notice of a common file is always given. Only paths written in the tasks are compared.

### The model volee chooses

When you name no model, volee chooses one from the words of the task, in English or in French. There are three levels:

| Level | The task | Model | Effort |
| --- | --- | --- | --- |
| Hard | Says that it is hard or risky, reviews before a release, or analyzes in depth | `hard` | `high` |
| Ordinary | Writes code, looks into something, reviews, or volee is not sure | `best` | `medium` |
| Light | Only reads, lists or checks | `reads` | `low` |
| Light | Tidies, renames, prepares | `light` | `low` |

[Your settings](settings.md#claude) name the model of each. An agent that leads nobody never gets the model of `hard`
for what it asks.

One line says the level, the model, the effort and why:

```text
model      light work, sonnet, low effort: only reads, lists or checks
```

If you name a model or an effort yourself, it is used. When volee would have chosen another, the line says what yours
means for your quota, and what volee would have chosen:

```text
model      opus, max effort, as named: max uses far more of the quota, and only the person asks for it. By its words: light work, haiku, low effort: prepares or tidies
```

volee never chooses the effort `max` by itself. Name it when you want it: `--effort max`.

### When an agent names more

An agent can name a model or an effort too. For two of them, you choose before anything starts:

| The agent names | What happens |
| --- | --- |
| The effort `max` | You are asked, each time |
| The strongest model, for work that is ordinary or light | It follows [your choice](../guides/good-practice.md#a-model-for-each-kind-of-task) for `model_by_task`: volee uses its own model and says so, asks you, or lets it pass and says so |

The question gives the price of that model, and the date it was read. Nobody can tell before how much the agent will
use. For `max`, once volee has measured at least three agents at `max` and three below it, the question says what each
wrote for a request here. The agent is told not to wait. If it asks again with less, its work starts at once, and the question goes. When the
subject is not sure either, you are asked that first.

```text
4  cart: Fix the total of the cart
   launched by boss: effort max on opus?
   by its words: ordinary work, opus, medium effort: writes code
   list price of Opus 5.6, read on 2 January 2027: $20 for a million tokens it writes, $4 for a million it is sent
   what it will use: nobody can tell before
   high effort, and it starts  volee mission choose 4 high
   max, this time              volee mission choose 4 max
   nobody does it              volee mission choose 4 drop
```

It is the same for a launch, an action, a fix, and a change of settings that a lead asks: that one comes as a card.
Only you answer, even where your lead answers your other questions. A script is refused.

### Your own instructions

A lead, a coordinator and a worker each get a brief from volee. You add your own, in files you write beside
`config.lua`: `instructions/lead.md`, `instructions/coordinator.md` and `instructions/worker.md` for all your
projects, then `instructions/projects/<project>/coordinator.md` and `worker.md` for one.

| Command | What it does |
| --- | --- |
| `volee instructions` | Lists the files there are, and how long each is |
| `volee instructions show <role>` | Prints the whole text an agent of that role would get now: yours, then volee's. `<role>` is `lead`, `coordinator` or `worker` |

`--repo <project>`, with `volee instructions show`, is the project it would work in.

Your words are the first thing the agent reads, the general file then the project's, whole and as written. volee
writes none of these files, and reads none from a repository. What always holds (your own yes for a push, a
publication, an installation or a loss, the question tool, never wait in a loop) is said last in every brief, and
no file changes it. A change reaches an agent at its next launch only. A file volee cannot read as text refuses the
launch and names the file. An agent may read the text of its own role only.

### The language of the AI

The language every AI that volee starts or asks writes to you in: the answers, questions and reports of agents.
[More in the guide](../guides/make-it-yours.md#the-language-of-the-ai)

| Command | What it does |
| --- | --- |
| `volee language` | Says what it is, and how volee knows it: your choice, or a guess and where it comes from |
| `volee language <name>` | Chooses it, as you name it: `français`, `Deutsch`, `pt-BR`. One line, 40 characters at most |
| `volee language --guess` | Takes your choice back: it is the guess again, or the line of `config.lua` |
| `volee language --skip` | Keeps the guess as a guess, and you are not asked again |

`--json` prints what the daemon answers. Without a choice, volee reads the `language` setting of Claude Code, where
it never writes, and with nothing there it is English. Only you choose: an agent is refused. An agent already at
work keeps the language of its launch, and what goes into a repository follows that repository's rules. volee
itself stays in English.

## Follow a mission

| Command | What it does |
| --- | --- |
| `volee mission ls` | Lists the open missions |
| `volee mission show <name>` | Shows its actions, which are what it has to do, with their results |
| `volee mission ask <name> "<what>"` | Adds an action |
| `volee mission choose` | Lists the launches that wait for you, each with its answers. `beside` is another word for `choose` |
| `volee mission choose <number> open`, `join [<name>]` or `drop` | Is it [another subject](../guides/run-a-mission.md#one-subject-one-mission)? Opens it in a mission of its own, joins it to the open mission, or drops it. Refused to an agent |
| `volee mission choose <number> high`, `max` or `drop` | It names the effort `max`. [What you are asked](#when-an-agent-names-more) |
| `volee mission choose <number> table`, `named`, `always` or `drop` | It names the strongest model for work that is not hard: the model volee chooses, the named one this time, or always in this mission |
| `volee mission start <name> <number>` | Starts an action that waits |
| `volee mission drop <name> <number>` | Takes one out |
| `volee mission move <name> <number>` | Puts one last, or before another |
| `volee mission rename <name> <new name>` | Gives it another name to show. Its branch keeps the first one |
| `volee mission version <name> <x.y.z>` | Changes the version it prepares, or makes it prepare one |
| `volee mission close <name>` | Closes the mission and [tidies what it leaves](../guides/tidy-up.md#close-a-mission) |
| `volee mission coordinate <name>` | Starts a fresh [coordinator](../guides/good-practice.md#a-coordinator-when-a-mission-grows) above the agents of a mission that has none. Nobody is stopped |
| `volee mission handover <agent> [<name>]` | Hands an agent over to another mission of the same project, with [the commits it still holds](../guides/good-practice.md#the-work-that-is-left). No commit moves |
| `volee mission split <name>/<number>` | Takes an action [out of its mission](../guides/run-a-mission.md#when-volee-was-wrong), into one of its own. No branch moves |
| `volee fix <repository> "<what is wrong>"` | Adds a fix to the [next version](../guides/run-a-mission.md#prepare-a-version) of a project |

| Option | For | What it does |
| --- | --- | --- |
| `--all` | `ls` | Adds the closed ones |
| `--json` | `ls`, `show`, `beside`, `close` | Prints JSON |
| `--model <model>`, `--effort <effort>` | `ask`, `start`, `volee fix` | Another model or effort. If the agent there runs with another one, a new agent does the action |
| `--model <model>`, `--effort <effort>` | `coordinate` | The model and the effort of the coordinator |
| `--now` | `ask`, `start` | Does not wait for the agent at work: a new one starts beside it |
| `--untested` | `start` | Releases a version whose tests volee did not see pass |
| `--before <number>` | `move` | The action it goes before |
| `--summary <line>` | `close` | The line kept with it |
| `--dry-run` | `close`, `handover` | Says what would stop, go and stay, or what would be done. Changes nothing |
| `--remove <copy>` | `close` | Removes this copy even with files that git ignores, which are lost. Repeat it for another |
| `--undone <numbers>` | `close` | Closes without these actions, asked and not done: `--undone 2,3` |
| `--frozen` | `close` | Closes even if its coordinator is said to work, when volee saw that it ended its turn |
| `--finished` | `close` | Closes it only when it is entirely over: refuses, and changes nothing, as soon as a copy would stay, an agent would be left, an action is not done or a consent is needed. What volee runs when it [closes a finished mission by itself](../guides/good-practice.md#a-finished-mission) |
| `--stop-nobody` | `close --finished` | Refuses also when an agent would have to be stopped |
| `--back` | `coordinate` | The way back: the mission is again under whoever asked for it. Its agents are told once. The coordinator is told that it coordinates nothing any more, and stays until you end it |
| `--into <name>` | `split` | The open mission it goes to, instead of a new one |
| `--back` | `handover` | Takes it back: the agent is a worker of its first mission again. Nothing is undone in git |

- **`volee mission coordinate`** is for you and the lead above the mission. The coordinator starts in Claude
  Code's background, from what volee stores of the mission: its objective, its actions, its agents and what each
  was asked, the last reports, the questions that wait. Each agent is told once, at its next step, that it reports
  to the coordinator. It is refused, with the reason, for a mission that has a coordinator, that is being closed or
  that nobody works in.
- **`volee mission handover`** is for you, or a lead above both missions. The agent becomes a worker of the other
  mission, gets one action there, and reads once, at its next step, how to deliver what it left. Without a mission,
  the only one that can take it is chosen, and several are named. It is refused, with the reason, for an agent that
  works, asks or still does an action, for a lead or a coordinator, when nothing is left, and from one project to
  another. In 0.34.0 it happens only by this command: volee proposes no hand over and does none by itself.
- **`volee mission split`** is for you, or a lead above both missions once you agreed. It is refused, with the reason,
  for an action that is done, for the release of a version, for an agent that works or asks, and from one project to
  another. Without `--into`, it is also refused for the only action of a mission.
- **`volee mission close --finished`** refuses with one line per reason. `--remove`, `--frozen` and `--undone`
  cannot be given with it.

A mission is closed, renamed or released by you or by the lead above it, never by its coordinator.

## Read a change

`volee review` prints what the branch of an agent changes against its base, as a pull request shows it.
[The same, in the interface](../guides/read-and-merge.md#read-the-change)

| Command | What it does |
| --- | --- |
| `volee review <agent>` | The tree of its files in reading order, with its groups and its counts. It only reads |
| `volee review <agent> --file <path>` | The diff of one file, each line with its number in the old and in the new file |
| `volee review <agent> --parts` | The parts of the project the change touches, and the links between them |
| `volee review <agent> --summary` | What the work is, in three parts: what was asked, what the agent says it did, and what volee checked itself |
| `volee review <agent> --approve` | Ends your reading with nothing to report: volee keeps that you approved the commit the branch is at |
| `volee review <agent> --approve-back` | Takes your approval back |
| `volee review <agent> --explain` | The [explanation](../guides/read-and-merge.md#ask-an-ai-to-explain-it-or-to-read-it-too) of the change by an AI: what it does, why, where to look first, and one path through the code |
| `volee review <agent> --price` | What the explanation, the review, or both would cost: the time, then the tokens. Asks nothing |
| `volee review <agent> --stop-explain` | Stops the explanation that is being written |

| Option | For | What it does |
| --- | --- | --- |
| `--all` | the tree | Lists every file: unfolds the lock files, the generated files and the folders of a large change |
| `--since <commit>` | the tree | Only what changed after this commit, given by its whole name |
| `--offset <line>` | `--file` | The first line to print, counted over the diff |
| `--lines <count>` | `--file` | How many lines to print at most. `0` prints them all |
| `--whole` | `--summary` | The whole request and the whole report, not their first sentence |
| `--with-review` | `--explain` | Asks for the review too, in the same session |
| `--again` | `--explain` | Asks again, for the last commit, even when an explanation is already written |
| `--json` | all | Prints what the daemon answers, as JSON |

- **The tree** gives the files in the order they are best read in: tests, interfaces and data, code,
  documentation, configuration. Lock files and generated files hold on one line each group, with the reason volee
  put them there, and their lines are counted apart. Each line says how the file changed (`A` added, `M` modified,
  `D` deleted, `R` renamed, `C` copied, `T` became another kind of thing), its lines added and removed, and
  `edited, not committed` for a file that differs in the copy from what was committed. Above 300 files the folders
  are folded with their counts.
- **`--file`** prints the first 2000 lines of a diff. The last line then says how many are left, and the command
  that prints them. A line longer than 4096 bytes is cut and says by how much.
- **`--parts`** reads each package a `Cargo.toml` or a `package.json` declares, and the links their manifests
  declare between them. The folders `node_modules`, `vendor`, `target` and `third_party` are not read.
- **`--summary`** prints `ASKED`, `DONE` and `TO KNOW`. `DONE` is the word of the agent, not a proof. Each line of
  `TO KNOW` says where it comes from. No AI is called.
- **`--approve`** says the files you did not read, and a file edited and not committed, and is refused for neither.
  When the agent commits again, the work waits to be read again. Nothing is merged.
- **`--explain`** asks the [review session](settings.md#the-ai-review) when this commit has no explanation, which
  uses your quota, and costs nothing the second time. After one more commit it prints the older one, said to be of
  its commit, until you ask with `--again`. The cost it prints is an equivalent in money, never a bill. Nothing is
  asked for a change above 250 KB of diff.

Approving, taking an approval back, asking for an explanation and stopping one are yours alone: typed by an
agent, or from a place where volee cannot tell who asks, they are refused and nothing changes. Anybody may read.

## Answer and write

| Command | What it does |
| --- | --- |
| `volee answer <agent> "<answer>"` | Answers its question: in words, or with the number of a choice. One answer for each question, in order |
| `volee tell <agent> "<message>"` | Writes to it. `mission:<name>` writes to the coordinator of a mission. `-` reads the message on the standard input |
| `volee tell --list` | Lists the last messages, and where each one is |
| `volee tell --take-back <number>` | Takes back a message that has not left |
| `volee report now <agent>` | Sends now the [reports volee holds](../guides/good-practice.md#a-report-that-asks-nothing) for an agent because they ask it nothing. `volee report` alone lists this command. The agent is woken to read them, once |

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
| `volee fresh <lead>` | Gives a [lead that has grown heavy](../guides/good-practice.md#a-lead-that-has-grown-heavy) a fresh conversation: same name, same role, same agents under it |
| `volee rename <lead> <name>` | Gives a lead another name to show: up to 40 letters, digits, `-`, `_` or `.` |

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
| `--back` | `fresh` | Goes back to its earlier conversation, which is read again in full |

- **`volee fresh`** is yours alone, and only for a lead volee started in the background. It is done once the lead
  rests and nothing waits: until then `volee ls` says what holds it, and your yes is kept for thirty minutes. When
  its notes are older than your last word to it, volee asks it for them first, which is one more turn of that
  conversation. It does not ask when the cache of the lead is cold, and says so. The earlier conversation is
  stopped, never removed. For a lead in a terminal of yours, volee only prepares the summary and says to type
  `/clear` there.
- **`volee rename`** is yours alone. Its session, its role, its missions, its messages and its links stay as they
  are, and every name it had still means it. Claude Code goes on calling its session by the first name. A name
  another agent has or had is refused. Giving the lead the name it was launched with takes the other one away. For
  a coordinator, it is its mission that gets the name, as `volee mission rename` does.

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
for `volee release`. `volee release` says a wait volee only guessed before an opinion that is known to be asked: it
is a known limit.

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
| `volee repos check <name> "<command>"` | Declares the command that says whether work on a project passes, or prints the one declared. volee never runs it: it sees an agent run it, and says before a merge whether what is delivered is what it passed on |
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
| `--none` | `volee repos check` | Takes the declaration back |

## Choose your settings

| Command | What it does |
| --- | --- |
| `volee config ls` | Lists the settings, their value, and where each comes from |
| `volee config set <name> <value>` | Changes one |
| `volee config reset <name>` | Takes your choice away: back to what `config.lua` says, or to its default |
| `volee config init` | Writes an example of `config.lua`, if there is none |
| `volee config check` | Says whether `config.lua` is right |
| `volee config path` | Says where it is |
| `volee theme ls` | Lists the [themes](themes.md) |
| `volee theme set <name>` | Chooses one, at once in every open window of volee |
| `volee sound status` | Says what rings, and with which player |
| `volee sound ls` | Lists the sounds of your system |
| `volee sound test [<kind>]` | Plays one: `question`, `permission`, `opinion` or `finished` |
| `volee sound set <name> <value>` | Changes one, such as `volume 40` or `permission.enabled on`. Kept in `sound.json` |
| `volee practice` | Shows what volee does of [good practice](../guides/good-practice.md) by itself, and the advice that is no longer said. Until you choose, it says `not chosen yet` and each practice says `nothing`, except `same_file`, which always says `does it` |
| `volee practice set <position>` | Chooses `look_after` (volee does it), `propose` or `never`, for everything |
| `volee practice reset` | Takes a choice away: it follows what is above it again |
| `volee practice give-back <number>` | Has an advice said again, by its number in the list of `volee practice` |

| Option | For | What it does |
| --- | --- | --- |
| `--repo <folder>` | `volee config init` | Writes a file that lists this project. Repeat it for another |
| `--no-auto-review` | `volee config init` | Writes a file that turns the automatic review off. Without a file: `volee config set review.auto off` |
| `--project <project>`, `--mission <mission>` | `volee practice` and its three commands | For one project or one mission, and not for everything |
| `--only <practice>` | `volee practice set`, `reset` | Only this practice, by its name, such as `auto_merge` |

The names are in [Settings](settings.md). An agent is refused.

What you choose with these commands [wins over a line of `config.lua`](settings.md#what-you-choose-in-volee-wins),
as what you choose with `,` in volee does. `volee config ls` then prints a second line under the setting, such as
`chosen in volee; config.lua says on, line 12`, and `volee config reset` goes back to the file. `volee theme set`
and `volee sound set` no longer refuse a setting that `config.lua` holds.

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
| `volee note "<words>"` | For a lead: keeps in its notes what you decided. They are what it starts from if its conversation is replaced by a fresh one |
| `volee feedback "<text>"` | Shows you something, asks what you think, and goes on |
| `volee deliver` | Brings the work of a worker into the branch of its mission |
| `volee propose <command>` | Types a command in [a pane or a window near it](multiplexers.md#what-each-one-can-do), and does not run it: you press Enter |
| `volee mcp --join <name>` | Serves the [MCP tools](mcp.md) to another AI |

| Option | For | What it does |
| --- | --- | --- |
| `--next <goal>` | `volee done` | An action it proposes, for you or the agent in charge of it to choose. Repeat it for another |
| `--action <mission>/<number>` | `volee done` | Which action, when it had several |
| `--stuck` | `volee done` | It is stuck after two failed tries: the words are what it tried and what it saw. The action is marked stuck, not done |
| `--over` | `volee waits`, `volee feedback` | It no longer waits, or takes back what it asked |
| `--look <address or file>` | `volee feedback` | What you are to look at |
| `--answer <answer>` | `volee feedback` | An answer to choose from: two to six of them |
| `--about <subject>` | `volee feedback` | A name for the subject. Asked again, it replaces the one before |
| `--harness <kind>` | `volee mcp` | What the AI runs in, such as `codex` |
| `--project <path>` | `volee propose` | During the setup only: a project to propose |
| `--ignore <path>`, `--because <why>` | `volee propose` | During the setup only: a project to leave out, and why |

- **`volee done --stuck`** keeps six lines at most, and the answer says when they were cut. Only the agent that
  does the action says it, and the agent above reads the lines in its report. What volee then does follows
  [good practice](../guides/good-practice.md#an-agent-that-is-stuck). In every case you, or the lead above, start
  the action of a fresh agent: volee starts nobody, and never stops the agent that was stuck.
- **`volee waits --back <agent>`** is yours: it shows again what that agent seemed to wait for, after you set it
  aside with `x` or volee did because [the guess was old](../guides/good-practice.md#an-old-guess). volee does not
  set that one aside by itself again. An agent may type it for itself only.
- **`volee note`** writes in a file of volee's state folder that only that lead and you can read. Typed by anybody
  else, it is refused.

## What a command answers

A command that is refused says why, changes nothing, and ends with a code that is not zero.
`volee anomalies` always ends with zero, whatever it finds.
