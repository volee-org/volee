# Command line

`volee` with no command opens the [interface](interface.md). `volee --help` and
`volee <command> --help` list the options. Commands that need the daemon start
it when none runs. `--version` prints the version and the commit it was built
from.

## Setup

```sh
volee setup                       # look, then set up with a Claude Code session, or without AI
volee setup --model haiku         # the model of that session (default: sonnet)
volee setup --detect [--json]     # only print what was found; writes nothing
volee demo                        # the interface on invented agents
```

```sh
volee repos ls                    # the repositories, and which file each comes from
volee repos add <path>            # add one to repos.json
volee repos rm <name>             # forget one added that way
volee repos check <name> "<cmd>"  # declare the check of a project (--none takes it back)
```

```sh
volee config init [--repo <dir>]... [--no-auto-review]
volee config check
volee config path
volee config ls                   # the settings, their value, where each comes from
volee config set <name> <value>   # choose one, as `,` does in the interface
volee config reset <name>         # back to its default
```

The names and who may change them are in
[Settings chosen in volee](configuration.md#settings-chosen-in-volee).

## Connecting Claude Code

```sh
volee agents setup [--agent claude] [--project [DIR]] [--dry-run]   # volee's hooks, at account level
volee agents status [--agent claude] [--project [DIR]] [--json]     # found? current, missing, outdated
volee agents remove [--agent claude] [--project [DIR]] [--dry-run]  # volee's entries only
```

`setup` adds volee's hook entries to the settings file of each agent found
(`~/.claude/settings.json` for Claude Code; with `--project`, the
`.claude/settings.local.json` of the repository's main checkout, which Claude
Code reads for every work tree). It keeps everything else in the file, changes
nothing when run again, leaves the entries of another volee (another binary or
home) alone and says so, follows a link (Stow) and never writes a file that is
not valid JSON. With no `--project`, it also takes the earlier `http` entries of this daemon out of the project settings of the repositories volee knows, and says so; `status` reports them. Each entry is a command, `<volee> hook <Event>`; see
[installation](installation.md#hooks). Claude Code reads its settings again as a
session goes: a session takes the hooks at its next turn.

```sh
volee doctor [--project DIR | --user] [--remove]
```

`volee doctor` checks Claude Code, git, `gh`, the sound, the configuration, the
rules, the hooks (the account's, and those of the repository you are in or name)
and the daemon. It is a diagnosis: it writes nothing, and names the command
that would. Only `--remove`, asked for by name, changes a file: it takes volee's
hooks out of the repository's settings (the account's with `--user`), the
entries of the earlier `http` format of this daemon included, and deletes a
file volee had created when nothing else is left in it.

## The daemon

```sh
volee daemon start        # in the background, if it is not running
volee daemon status       # what runs, what it found: Claude Code, gh
volee daemon stop
volee daemon run          # in the foreground, logs on the terminal
volee daemon install      # start it at login (launchd on macOS, systemd on Linux)
volee daemon install --print
volee daemon uninstall
```

A permission or a question held when the daemon stops goes back to the
terminal. `volee daemon stop` returns once the daemon is gone: it cuts the
descriptions and reviews short, and finishes a merge first. A daemon that
starts meanwhile waits for it, so there are never two on one database. Any
command that needs the daemon starts it, an agent's too: `stop` says so when
one is back already.

## What volee sees

```sh
volee ls [--json]                  # the agents, those that need you first
volee anomalies [--json]           # what volee finds wrong by itself
volee report now <agent>           # send now the reports volee holds for an agent
volee agents [--all] [--json]      # Claude Code's sessions: repository, branch, distance from the base
volee mission ls [--all] [--json]  # the open missions; --all adds the closed ones
volee mission show <name> [--json] # what it has to do: each action, its state, its result
volee mission rename <name> <new name> # another name to show; its branch keeps the old one
volee mission coordinate <name> [--back] # a fresh coordinator above its agents; --back undoes it
volee mission handover <agent> [<name>] [--back] [--dry-run] # an agent and the commits it still holds go to another mission
volee mission close <name> [--summary <line>] [--dry-run] [--json]
volee mission close <name> --finished [--stop-nobody] [--dry-run] # only when it is entirely over
volee events [--session <id>] [--limit <n>] [--json]
```

`volee ls` and `volee agents` say `waits for you` for an agent that rests and says that it does, and
`seems to wait` when volee only guesses it. With `--json`, `state` stays what Claude Code says, and
`waits_for_person` is there beside it, with `declared: false` for a guess, or `asks_above` while
the agent above it has its question first. `interrupted` is the time an agent was cut after you
told it something, when it did not go on. `delivered` is
how many commits an agent handed over to the branch of its mission, when it works on one of
its own. An agent that `would like your opinion` says so beside its state; with `--json`,
`opinions_asked` gives the subject and the time of each. No word of a message is printed.

`volee anomalies` lists an agent that stopped or rests without a report to the
agent above it, a message or a report that did not arrive, a question or a
permission that has waited ten minutes, an agent that has waited for you for a quarter
of an hour without asking a question, and a state that the process or the hooks
contradict, the oldest first. It only looks: nothing is repaired, and it exits
with 0 whatever it finds. `--json` gives an agent that repairs the same, with the
session and the mission ([ADR 0045](../adr/0045-volee-lists-its-anomalies.md)).

An answer given through volee is an `Answered` event, by you or by the lead.
`volee events` reads the database, so it works with the daemon stopped. It has the
last 14 days unless [`history.days`](configuration.md#history) says otherwise.

`volee mission rename` gives a mission another name to show ([Another
name](interface.md#another-name-for-a-mission)). Its agents, its branch, its folder and
its journal stay as they are, and every command takes any name it had. It is
for you and the lead above the mission, on a closed mission too. `volee mission ls`
shows the name it was opened with beside, in parentheses; giving it that name again
takes the other one away.

`volee mission handover` gives an agent that still holds commits its mission did not
deliver to another open mission of the same repository, for you and a lead above both.
No commit moves: the agent becomes a worker of that mission, gets one action there
("Deliver what it left"), and reads once, at its next step, how to do it (`git merge
mission/<name>` in its worktree, the tests, `volee deliver`). Without a mission, the only
one that can take it is chosen, and several are named. `--dry-run` says what would be
done; `--back` makes it a worker of its first mission again. It is refused, with the
reason, for an agent that works, asks or still does an action, for a lead or a
coordinator, when nothing is left, and from one project to another. [More in the
interface guide](interface.md#the-work-that-is-left).

`volee mission coordinate` starts a fresh coordinator above the agents of a mission that
has none, in Claude Code's background, for you and the lead above the mission. Nobody is
stopped: its agents go on with their branch and their actions, and each is told once, at
its next step, that it reports to the coordinator from now on. The coordinator starts
from what volee stores of the mission (its objective, its actions, its agents and what
each was asked, the last reports, the questions that wait), which is whole in its
instructions. It is refused, with the reason, for a mission that has a coordinator, that
is being closed or that nobody works in. `--back` puts the mission back as it was: its
agents report to whoever is above again, and the coordinator is told that it coordinates
nothing any more. volee does not stop it: you end that session. See [A mission that
grows](interface.md#a-mission-that-grows).

`volee mission close` closes a mission exactly as `space a c` does, with the
same refusal and the same tidying ([Closing a
mission](interface.md#closing-a-mission)). It is refused, on stderr and with a
non-zero exit code, while a worker of the mission works or waits for you.
`--dry-run` prints what it would stop, tidy and keep, and changes nothing.
A coordinator that Claude Code lists as working although it ended its turn
(its latest hook is a stop, no subagent runs, nothing else of the mission is
at work) makes the command refuse and name `--frozen`, which confirms that
it may be closed past; `--dry-run` says so without the option. An agent
really at work, or waiting for you, always blocks, with or without it.
`--finished` closes it only when it is entirely over, and is what volee runs when it
closes a finished mission by itself ([Closing a mission](interface.md#closing-a-mission)).
It refuses, with one line per reason, and then stops nobody and removes nothing, as soon
as a worktree would stay, an agent would be left or cannot be stopped at rest, an action
is not done, or a consent is needed: `--remove`, `--frozen` and `--undone` cannot be given
with it. `--stop-nobody` refuses also when an agent of the mission would have to be
stopped.
What was asked in the mission and has no result makes it refuse too, with the list:
`--undone 2,3` closes past those actions, and one you did not name still blocks. What an
agent only proposed does not. No mission is closed while an agent is being launched in
it, the preparation of its project included, or while one runs that the command was not
to stop, because it came or was started again since it looked: run it again. One whose preparation failed or was stopped is given up first (`volee
prepare give-up`).
The programs its agents started and that outlive them are asked to quit, never
forced, when they are proven to be the mission's. Those that only work in one
of its worktrees are listed (name, pid, since, directory) and left alone. A worktree where a program
still runs is kept. `--dry-run` says which is which.
A worktree that holds files git ignores and nothing else keeps (not [what a build
makes again](interface.md#what-a-build-makes-again)) stays, and the report says what, how many and where; `--remove
<worktree>` (its folder, branch or a worker's name; repeatable) is the
person's consent to lose them, worktree by worktree.
With a worktree goes the local branch volee created for it, when its work is
proven in the base ([ADR 0035](../adr/0035-closing-deletes-proven-branches.md));
the report names each branch, why it goes or stays, and how to bring one back.
On a mission that is closed already, the command takes up what the first close
left (a worktree that was kept, an agent that did not stop), by the same rules;
`--json` then says `"resumed": true`. With nothing left it says so and exits
with 0.
Run by an agent (a lead you asked to close it), the journal names that agent;
it never stops the session that runs it.

### The change of an agent

```sh
volee review <agent> [--all] [--since <commit>] [--json]
volee review <agent> --file <path> [--offset <line>] [--lines <count>] [--json]
volee review <agent> --parts [--json]
volee review <agent> --summary [--whole] [--json]
volee review <agent> --approve [--json]
volee review <agent> --approve-back [--json]
volee review <agent> --explain [--with-review] [--again] [--json]
volee review <agent> --price [--json]
volee review <agent> --stop-explain [--json]
```

`volee review` prints what the branch of an agent changes against its base, as a pull
request shows it. Without `--approve` it only reads: nothing is marked, sent or merged.

The files come in the order they are best read in: tests, interfaces and data (schemas,
migrations, API descriptions), code, documentation, configuration. Lock files and
generated files hold on one line each group, with the reason volee put them there (`lock
file`, `linguist-generated in .gitattributes`, `in a folder named dist`), and their lines
are counted apart. A file is put in its group by its name;
`linguist-generated` and `gitlab-generated` in `.gitattributes` win over the name, in both
directions. Each line says how the file changed (`A` added, `M` modified, `D` deleted,
`R` renamed with the name it had, `C` copied, `T` became another kind of thing), its
lines added and removed, `binary`, a mode that changed, and `edited, not committed` for
a file that differs in the worktree from what was committed. Above 300 files the folders
are folded with their counts; `--all` lists every file. `--since` gives only what came
after a commit.

`--file` prints the diff of one file, each line with its number in the old and in the new
file. The first 2000 lines of a diff are printed; the last line then says how many are
left and the command that prints them (`--offset`; `--lines 0` prints them all). A line
longer than 4096 bytes is cut and says by how much.

`--parts` prints the parts of the repository the change touches: each package a
`Cargo.toml` or a `package.json` declares, with its files and its lines, then the links
their manifests declare between them, and which ones this change adds or removes. These
are facts from git and the manifests, read at the two commits of the change. The folders
`node_modules`, `vendor`, `target` and `third_party` are not read.

`--summary` prints what the work is, in three parts. `ASKED` is the request as the agent
received it: its first sentence as written, who wrote it (you, an agent, or "volee cannot
tell who wrote it" for a prompt of a session) and where volee read it. `DONE` is what the
agent said itself, labelled `its word, not a proof`. `TO KNOW` is what volee checked
itself, one fact a line with its source: the proof of the check, the size, the parts
touched, the file to start with, how many files you read, what you approved. `--whole`
prints the whole request and the whole report. No model is called
([ADR 0090](../adr/0090-what-a-work-is-is-said-in-three-voices.md)).

`--approve` ends your reading with nothing to report: volee keeps that you approved the
commit the branch is at, and the work leaves To review. Files you did not read are said
("2 of 5 files were not read") and do not refuse it; neither does a file edited and not
committed, which is said too: it is approved as it is at that moment, and the work comes
back when it changes. The tree then starts with
`approved at 4f1c2ab`. When the agent commits again, it says `approved at 4f1c2ab, 1
commit since: it waits to be read again`, and the work is back in To review.
`--approve-back` takes the approval away. Both are yours alone: typed by an agent, or from
a place where volee cannot tell who asks, they are refused and nothing changes. Nothing is
merged ([ADR 0089](../adr/0089-a-review-is-ended-where-it-is-read.md)).

`--explain` prints the explanation of the change: what it does, why, where to look
first, and one path through the code with each link `found` or not found in the code at
that commit ("4 of 5 links found"), then the model that answered, what it cost (the
seconds, the tokens, an equivalent in money that is never a bill) and the language asked
and come back. It asks the review session for it when this commit has none, which uses
your quota, and waits; the second time it asks nothing and says so. After one more
commit it prints the older one, said to be "of" its commit, until you ask with `--again`.
`--with-review` asks for the review in the same session. `--price` says what each of the
three asks would cost and asks nothing. `--stop-explain` stops a writing. Asking and
stopping are yours alone, as an approval is; anybody may read. The text is in the language
of the AI you chose ([the AI review](configuration.md#the-explanation-of-a-change),
[ADR 0092](../adr/0092-a-change-is-explained-where-it-is-read.md)).

`--json` prints what the daemon answers: the tree, the diff, the parts or the approval, as
the interface receives them (`change.tree`, `change.file`, `change.parts`,
`change.summary`, `change.approve` and `change.approve_back` on the socket).

## Launching

```sh
volee launch worker <repository> <name> "<task>" [--mission M] [--model M] [--effort E]
volee launch mission <name> "<objective>" --repo <repository> [--repo ...]
volee launch lead <name> ["<first task>"] [--repo <repository>]
```

`launch worker` opens the mission `<name>`, with one action and the agent that does
it, on the branch `mission/<name>`. When another repository has something of that
name, the mission is `<repository>-<name>`, and volee says so. With `--mission M` it adds an agent and an
action to the mission M. `launch mission` starts a coordinator for an objective
that needs several agents or repositories. `mission` and `lead` also take `--model`, `--effort`, `--worker-model` and
`--worker-effort`. A `<repository>` is a name volee knows or a directory.
`--permission-mode` (`manual`, `acceptEdits`, `auto` or `plan`), and `--lead-answers yes|no`
for a worker or a mission, are yours: volee refuses them from an agent.
`--questions-first`, for a worker or a mission whose task is vague, is off unless you
give it: the agent first asks its questions with the question tool, each with the answer
it advises, then works. The launch form has the same box, `questions`.

At a launch volee says what it has to say, and refuses nothing: the reason of the model it
chose from the words of the task; how many agents already work when this one makes more
than three, since each draws on the same quota; and a file that the task names and that an
action somebody does in the same repository names too. Each follows `volee practice`
(`model_by_task`, `agents_at_once`): `never` says nothing, and then the model is your own
default. The notice of a common file is always given. Only paths written in the tasks are
compared: nothing is guessed from a subject.

### Your own instructions per role

```sh
volee instructions                              # the files there are, and how long
volee instructions show worker --repo api       # the whole text a worker would get now
```

A lead, a coordinator and a worker each get a brief from volee. You add your own, in files
you write beside `config.lua`: `instructions/lead.md`, `instructions/coordinator.md` and
`instructions/worker.md` for all your projects, then
`instructions/projects/<project>/coordinator.md` and `worker.md` for one. Your words are the
first thing the agent reads, the general file then the project's, whole and as written.
volee writes none of these files, and reads none from a repository. What always holds (your
own yes for a push, a publication, an installation or a loss; the question tool; never wait
in a loop) is said last in every brief and no file changes it. A change reaches an agent at
its next launch only: one that runs keeps what it started with. A file volee cannot read as
text refuses the launch and names the file. An agent may read the text of its own role only
([ADR 0078](../adr/0078-each-role-has-instructions-of-its-own.md)).

A name is never used twice: nothing starts, the reason is printed and the exit
code is not zero when the name of a worker is a live worker's in that repository
(or its worktree exists), when a mission is already open under that name, or
when a live lead has it. The message ends with a free name, such as `cart-2`,
to run again with.

The session opens in a new tab of the multiplexer the command runs in, else as
a background session (`claude attach <id>` opens it; `↵` in volee too). A lead
and a coordinator are told to launch with these commands: what they start lands
in a tab beside them when they run in one, and in the background when they do.
From the interface a launch always opens inside volee.

### The language of the AI

```sh
volee language              # what it is, and how volee knows it
volee language français     # choose it
volee language --guess      # take your choice back: it is the guess again
volee language --skip       # keep the guess, and do not be asked again
```

The language every AI that volee starts or asks writes **to you** in: the answers, questions
and reports of agents, and the line that says what an agent is for. It is your choice, or a
guess that is said to be one: without a choice volee reads the `language` setting of Claude
Code (it never writes there), and with nothing there it is English. The name is yours, as you
write it, on one line: a name of a language, 40 characters at most.

Every agent is told at its launch, with the other half: what goes into a repository (code,
commits, documents) follows that repository's rules, and a name in the code is never
translated. An agent already at work keeps the language of its launch. Your own Claude Code
instruction files are read by every session and can win over it. volee itself stays in
English. A line `ai = { language = "..." }` in `config.lua` holds until you choose here or
in the Settings; your choice is then kept over the line, as for
[every setting](configuration.md), and `volee language --guess` goes back to the line
([ADR 0091](../adr/0091-what-volee-writes-for-the-person-is-in-their-language.md)).

### The model and the effort

When you name no model, volee chooses the model and the effort from the words of
the task, in English or in French, and prints its choice with the reason:

| The words ask to | Model | Effort |
| --- | --- | --- |
| write code | best | medium; `high` when they say it is hard or risky |
| look at something | best | medium |
| review before a release | best | high |
| analyse in depth, in so many words | best | max |
| prepare, tidy, do something mechanical | light | low |

In doubt it is code. The words are those of the action alone, never what was done
before it. `max` is chosen only when you or a lead ask for a deep analysis in so
many words: not for "fix the deep research screen", nor when they say it is not
wanted, nor when another agent asks (`volee fix`), which cannot name it either.
`best` and `light` are `opus` and `haiku` unless
[`claude`](configuration.md#claude) of `config.lua` says otherwise. `--model` and
`--effort` always win. A choice volee made never replaces the agent at work: only
a model or an effort you name does.

### The actions of a mission

```sh
volee fix <repository> "<what is wrong>" [--model M] [--effort E]
```

puts what is wrong in the mission of the next version of the repository, or opens
it ([Versions](concepts.md#versions)). Any agent may type it, from another
repository too. It gives that agent nothing else there: it cannot start, drop,
release, write, deliver or close, and gets no report. The agent that does the work
reads who wrote the words, never as yours.

It is not a **fix request**. A fix request (`f` on finished work in the interface)
sends the author of that work back to it, with your comments. `volee fix` is about
the repository: something is wrong in it, whoever wrote it, and whether or not
somebody works there.

```sh
volee mission ask <name> "<what>" [--model M] [--effort E] [--now]
volee mission start <name> <number> [--model M] [--effort E] [--now] [--untested]
volee mission drop <name> <number>
volee mission move <name> <number> [--before <number>]
volee mission version <name> <x.y.z>
```

ask for one more action, start one that waits, take one out, order them, and
change the number of the version, or give one to a mission that prepares none: it
is then the mission of that version, as if `volee fix` had opened it, with a release that
waits for a yes. That one is for you and the lead above the mission, and is refused
when another open mission prepares that version or when it is out. `--now` does not wait for the agent at work: a
new one starts beside it, or in place of one that never came. They are for you, the lead above the mission and its
coordinator; the release of a version starts and drops only for you and that lead.
A release whose tests are not known to pass is refused with why, and starts with
`--untested`.

```sh
volee done "<result>" [--action <mission>/<number>] [--next "<goal>"]...
```

is typed by an agent, in its own session: its action is done, and what came of it.
Each `--next` proposes a step, which starts when you or the lead above choose it: that
is your yes, and the agent need not ask for it. What volee writes to an agent
gives it the command with `--action`, the action its words are about. Without it,
the command is taken for the only action the agent ever had there, and refused as
soon as it had two. For the action of another agent, only you and the lead above say
it.

```sh
volee done --stuck "<what I tried, what I saw>" [--action <mission>/<number>]
```

is typed by an agent that failed twice on the same problem, as its brief tells it: the
action is marked **stuck**, not done, with its lines (six at most; the answer says when
they were cut). Only the agent that does the action says it. The agent above reads the
lines in its report. What volee then does follows
[good practice](configuration.md#practice) (`stuck_agent`): where it proposes, an
advice comes when that agent rests, and yes adds a proposed action for a fresh agent with
those lines; where you set it to "volee looks after it", the proposed action is added and
the Journal says it; under `never`, nothing more. In every case you, or the lead above,
start that action: volee starts nobody, and never stops the agent that was stuck.

```sh
volee waits "<why>"
volee waits --over
```

is typed by an agent, in its own session, when only your word unblocks it and it has no
tool to ask a question with. You see it among what waits for you, with the
reason, and hear it when its turn ends. The wait ends with your next message to it or your
next words in its terminal, when it ends a later turn that the agent above it started
without saying it again, and with `--over`, which it types for itself.
A question asked with a question tool is better: it has
choices, and volee carries the answer back.

```sh
volee waits --back <agent>
```

is yours: it shows again what that agent seemed to wait for, after you set it aside with
`x` or volee did because the guess was [old](interface.md#an-agent-that-waits-in-its-words).
volee does not set that one aside by itself again. An agent may type it for itself only.

Only an agent volee lists can say it: a session of Claude Code, recognised by the process that
types the command. Codex, OpenCode and the others are refused, with the reason. Their way is
`ask_human`, of volee's [MCP server](../reference/mcp.md).

```sh
volee feedback "<text>" [--look <address or file>] [--answer "<answer>"]... [--about <subject>]
volee feedback --over [--about <subject>]
```

is typed by an agent, in its own session, to show you something and go on: you see it in Messages
as [an opinion](decisions.md#an-opinion), never as something that waits for you. The text has 400
characters at most, and `--look` gives one `http` or `https` address, or one file. With `--answer`,
two to six, you choose; you can always write your own. Your answer reaches the agent as a message.
An agent has three open at most: asked again with the same `--about`, it replaces the one before,
and `--over` takes it back.

An opinion is never a permission: a push, a release, a deletion or a cost is asked with the question
tool. `volee release` keeps a worker that has one open, and closing a mission says how many you
did not answer, then ends them. An agent volee does not list has `ask_feedback`, of the
[MCP server](../reference/mcp.md).

### Writing, resuming, tidying

```sh
volee answer <agent> [--question <id>] "<answer>" ["<answer>" ...]
```

answers the question an agent asked, held in volee, as you would in the
interface: one answer per question, in order, in words or by the number of the
choice. `--question` says which question you answer, by the id its report
gives; you need it only when the agent asks several. The command says back the
question and the answer. Typed by an agent, it always needs `--question`, so
that an answer never goes to another question than the one it read, and it is
refused, unless that agent is the lead above the one that asks and you let it
([`lead.answers`](configuration.md#lead)). It never answers a permission, and a
question that waits in its own terminal is answered there.

```sh
volee tell <agent> "<message>" [--wait <seconds>]
volee tell mission:<name> "<message>"
volee tell --list [--json]
volee tell --take-back <number>
```

writes to an agent, or to the coordinator of a mission (to its only agent when it
has none), without opening its conversation ([what happens to it](interface.md#writing-to-an-agent)). The
command waits up to 20 seconds and says what is known: `arrived`, with the
proof; `waits`, with the reason; or handed over without a proof yet. Its exit
code is not zero when the message is refused or did not arrive. `-` as the
message reads it on the standard input. `--list` says where the last messages
are, `--take-back` withdraws one volee still holds.

Typed by an agent, the message is signed by that agent, says that you did not
write it, and goes only to the agents under it.

```sh
volee resume [--json]
volee resume <agent>
volee resume --all [--yes]
```

lists the agents that a restart or a cut ended, with the reason of each, and
starts them again where they were
([which ones, and how](interface.md#resuming-the-agents-that-were-cut)).
`--all` takes only those volee is sure you did not end: it names them, says how
many, and asks (`--yes` does not ask). Its exit code is not zero when one of them
was not resumed. A stopped worker that has nothing left to do is not listed, and
starts when you name it. Refused when an agent types it.

```sh
volee tune <agent> [--json]
volee tune <agent> [--model M] [--effort E] [--permission-mode P] [--lead-answers general|yes|no] [--yes]
volee tune <agent> --cancel
```

shows the settings an agent runs with, or changes those you name
([what happens to it](interface.md#the-settings-of-an-agent)). The command returns once
the change is written down: without options, it says where the change is. When something
runs with the agent and would end, it is named and nothing is asked, unless `--yes` says
that you agree. What is typed in the prompt of the agent and not sent is lost.
A model is `opus`, `sonnet`, `haiku`, `fable`, or one that already worked
here. Typed by an agent, it is refused, but for the lead above that agent, for the model
and the effort. `--cancel` lets go of a change that still waits.
When the agent was stopped for the change and was not seen for a minute, `--cancel` says that
it is gone: only you can, and
[the change ends as failed](interface.md#the-settings-of-an-agent).

```sh
volee fresh <lead> [--back]
volee note "<words>"
volee rename <lead> <new name>
```

`volee fresh` gives a lead that has grown heavy a fresh conversation, with the same name,
the same place and everything that is under it, from a summary volee builds
([ADR 0080](../adr/0080-a-heavy-lead-is-replaced-by-a-fresh-one.md), proposed). Only you
can ask, and only for a lead volee started in the background. It is done when the lead
rests and nothing waits: until then `volee ls` says what holds it, and your yes is kept
for thirty minutes. When its notes are older than your last word to it, volee asks it for
them first, which is one more turn of that conversation; it does not when the cache of the
lead is cold, and says so. The earlier
conversation is stopped, never removed, and `--back` goes back to it. For a lead in a
terminal of yours, volee only prepares the summary and says to type `/clear` there.

`volee rename` gives a lead another name to show
([ADR 0087](../adr/0087-a-lead-is-shown-with-another-name.md)). Only you can: an agent
that types it is refused. Its session, its role, its missions, its messages and its
links stay as they are, and every name it had still means it, in `volee tell` and in
every other command. Claude Code goes on calling its session by the first name. A name
another agent has or had is refused in one line, and nothing changes; giving the lead
the name it was launched with takes the other one away. For a coordinator, it is its
mission that gets the name, as `volee mission rename` does.

`volee note` is for a lead, not for you: when volee asks, it keeps what you decided, in a file of volee's
state directory that only that lead and you can read. Typed by anybody else, it is
refused.

`volee link` typed by an agent is refused too, unless it is a lead and
the session is under no other lead.

```sh
volee merge <agent> [--dry-run]
volee tidy <worktree> [--dry-run]
```

merge the finished work of an agent, and remove a worktree whose work landed,
exactly as `space g m` and `c` (in Worktrees) do: the same checks, and the
branch stays. A worktree is given by its path, its folder or its branch. You
can ask your lead to do it: typed by an agent, they are refused unless it is a
lead and the agent, or the worktree, is under it. A lead is also refused what
you would have to look at (a guessed base, failing tests or checks, checks that
could not be read, files git ignores), with the key to do it yourself. While checks
run, or in the two minutes after a push when none is listed yet, it is told to ask
again later. The Journal names the lead
([ADR 0036](../adr/0036-the-lead-merges-and-tidies-on-request.md)).

```sh
volee set-aside <agent or worktree> [<another> ...] [--dry-run]
```

puts away the work of stopped agents that nothing proves and nobody wants now, as
`s` then `y` do in Worktrees ([Work nobody took](interface.md#work-nobody-took)):
each worktree goes, its branch always stays, and the Journal keeps its commit and
the command that takes it up again. Each name is judged on its own, with a line
that says what was done or why not: one that is refused stops no other, and the
exit code is then not zero. A mission nobody coordinates, with nothing left but that
work, is closed with it. `--dry-run` says what would go and removes nothing. You
can ask your lead to do it: typed by an agent, it is refused unless it is a lead, and
the work is under it or under nobody, never under another lead.

```sh
volee deliver
```

is typed by a worker of a mission, in its own session: it moves the branch of the
mission, `mission/<name>`, to the worker's last commit
([One branch for a mission](concepts.md#one-branch-for-a-mission)). Nobody else
delivers, and never into another branch. It is refused, changes nothing and says
what to do when something is not committed, when somebody delivered before (`git
rebase mission/<name>`, then again), or when the worker in the mission's worktree
is changing the same file, or has a rebase, a merge or a staged change under way.

```sh
volee release <worker> [--taken-by <who>] [--dry-run]
```

says that a worker of a mission is done: its session ends, and its own worktree
goes with the branch volee made for it. Its coordinator, the lead above it or you
can ask for it. Nothing is ended, and the reason is said, when it is being launched, when
it works, asks something, has commits that are not in the mission's branch, something not
committed or a message it did not get yet, when somebody looks at it in volee or
with `claude attach`, or when a rule of [closing a
mission](interface.md#closing-a-mission) would keep its worktree. volee cannot see that you are
reading a terminal it did not open. The answer, and the Journal, say how to take
its conversation up again. A worker of a mission opened before 0.24.0 is refused:
it leaves when the mission is closed.

`--taken-by <who>`, for you and its coordinator, says that another agent or branch went on with
its work. Its commits need not be in the mission's branch then: its session ends, its
worktree and its branch stay, and volee shows who has the work.

```sh
volee propose -- git push -u origin my-branch
```

types the command at the prompt of a shell in a pane beside yours and **does
not run it**: go to the pane and press Enter. The pane does not take the
keyboard.

## Preparing a project

What runs in a new worktree before its agent
([the interface](interface.md#preparing-a-project) shows the same):

| Command | Effect |
| --- | --- |
| `volee prepare show [repo]` | What would prepare it, and what you chose. Runs nothing. |
| `volee prepare show --agent <name>` | The same for the worktree of an agent that waits: what changed since you agreed. |
| `volee prepare agree [repo] [--run <command>] [--copy <file>]` | Show it, with your own commands or with local files to copy, and the command that agrees to exactly that (it ends in `--shown <code>`). |
| `volee prepare agree --run "bun install --frozen-lockfile"` | With the install scripts, which the commands volee finds do not run. `show` gives the exact words. |
| `volee prepare agree --agent <name>` | The same for what changed for an agent that waits. |
| `volee prepare never [repo]` | Never prepare it |
| `volee prepare retry <name>`, `skip <name>` | An agent that did not start: try again, or start it without |
| `volee prepare stop <name>`, `give-up <name>` | Stop a preparation, or give the agent up |

`agree` and `never` are refused to an agent: only you answer for a project.

## Good practice

```sh
volee practice                            # what volee does by itself, and what is no longer said
volee practice --project shop             # the same, as it holds in one project
volee practice set propose                # for everything: look_after, propose or never
volee practice set never --project shop   # for one project (or --mission <name>)
volee practice set look_after --project shop --only auto_merge   # one practice set apart
volee practice reset --project shop       # take a choice away
volee practice give-back 1                # have an advice said again, by its number in the list
```

The same setting as the [good practice](interface.md#good-practice) tab of the settings
([how it is chosen](configuration.md#practice)). Only you change it: the daemon refuses an
agent that asks.

## Sound

```sh
volee sound status               # what plays, with which player (also in `volee doctor`)
volee sound ls                   # the system sounds you can name
volee sound test [kind]          # play one once: question (default), permission, opinion, finished
volee sound set volume 40        # kept in sound.json
volee sound set name Hero
volee sound set permission.enabled on
```

The keys are `enabled`, `volume`, `name` and `<kind>.<enabled|name>`; see
[`sound`](configuration.md#sound).

## Themes and completions

```sh
volee theme ls
volee theme set nord     # at once in every open interface
volee completions fish    # bash, elvish, fish, powershell, zsh
```

## For agents

```sh
volee mcp --join <name> [--harness <kind>]
```

The [MCP server](../reference/mcp.md) that lets an agent of any harness ask you
a question. It is started by the harness, not by you.
