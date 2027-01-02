---
title: Good practice
description: What volee does so that your agents use less of your quota and lose no work, one practice at a time, and how to turn each one off.
---

**Working well with agents has rules, and volee looks after them so that you do not have to think of them.** Most come
from [Claude Code's own documentation](https://code.claude.com/docs/en/best-practices). None is imposed: you choose
between three positions, and you can turn each practice off alone.

## The simplest use

volee asks you one question, once: at the [first start](../start/first-start.md), or at a calm moment after an update.

| You choose | Its name | What volee does |
| --- | --- | --- |
| *volee proposes* | `propose` | Nothing by itself. It gives one advice at a time, at a calm moment, and one key does what it advises |
| *volee looks after it* | `look_after` | What costs you nothing is done, and the Journal (`J`) says it with how to undo it. What has a cost is still only proposed |
| *never* | `never` | Nothing is done, nothing is said |

The cursor starts on *volee proposes*. Until you answer, volee does nothing new and says nothing new. With *never*, volee
only shows your agents, and you lose nothing you had.

## Change your choice

The setting is called `practice`. It is changed in three places, and they say the same thing.

- **In volee:** `,` then `tab` opens the page *good practice*. `←` `→` change the position. `s` goes from everything to
  the project, then to the mission. On the line of a practice, `←` `→` set that practice apart. `r` takes your choice away.
- **In a terminal:** `volee practice` shows what volee does where you are. `volee practice set never` changes the
  position, and `volee practice set never --only quiet_reports` turns one practice off.
- **In `config.lua`:**

```lua
practice = "propose"
```

The narrowest choice wins: a mission, then its project, then everything. A practice you set apart by its name wins over
all three. What you choose in volee wins over the line of `config.lua`. No agent can change this setting.

## An advice

Where volee proposes, what it saw is one part of the row under the top line. `!` opens it.

| Key | Effect |
| --- | --- |
| `y` | Yes: volee does it at once |
| `n` | Not now. After two "not now" for the same agent, project or mission, it is not said again |
| `a` | Always: volee looks after that practice from now on, for the project or the mission the window names |
| `esc` | Later: the advice stays in the row |

An advice is said only while the agent it is about rests and nothing waits for you, and one at a time. Each answer is a
line of the Journal, with how to undo it.

## What volee never does alone

Whatever you choose, these wait for your yes, given for that act:

- deleting work that is not proven to be somewhere else;
- merging while a check fails, still runs or cannot be read;
- publishing: a tag, a release, a push to your main branch;
- stopping an agent that works, changing what it may do, or answering in your place.

volee is [in beta](../start/what-volee-is.md#volee-is-in-beta): the names, the settings and the sizes on this page may change
from one version to the next. This list does not change because of it.

## The practices

Lead, coordinator, worker: each one is an agent, the same Claude Code session. Only its role changes, that is,
what it is asked to do. A **lead** is an agent that talks with you and follows everything, a **coordinator** an
agent that leads one mission, a **worker** an agent that does one task in one project. [Who is who](roles.md)

Each one has a name. It is the name you give to `--only`, and the one the page *good practice* shows.

### A report that asks nothing

**The problem.** When an agent ends its turn, the agent above it gets a report. A message that reaches an agent at rest
starts a new turn, and Claude Code then sends the whole conversation of that agent again.

**What volee does.** A report that asks nothing of the agent above waits for its next turn, and goes with it. An example:
a worker asks *you* a question, and the agent above has nothing to do about it. Another: a worker did its action and gave
its result, its check did not fail, it proposes nothing, and another action of the mission goes on. Once that one stops
or fails, the report leaves at once, and the last action of a mission always wakes. Reports that come within 5 minutes go
together, and say which of them volee held and why. A report that needs the agent above still wakes it at once. A report that waits is shown, and `space`, `a`, `h`
sends it now, as `volee report now` does.

**Your choice:** `quiet_reports`. *volee looks after it*: as above. *volee proposes*: every report leaves at once, and an
advice says what that wake sent again. *never*: every report leaves at once.

**Source.** [Manage costs](https://code.claude.com/docs/en/costs), in the documentation of Claude Code.

### A model for each kind of task

**The problem.** The largest model for every task uses your quota for nothing. And a change of model in the middle of a
conversation is not free: each model has its own cache, so the whole conversation is computed again.

**What volee does.** When you start an agent from volee, the window fills in a model and an effort from the words of the
task, and says why: the strongest for hard work, a middle one for ordinary work, a small one to read or to tidy. In
doubt, the work is ordinary. The model you name always wins, and volee says what it means for your quota. An agent that names
the effort `max` [makes you choose](../reference/commands.md#when-an-agent-names-more) before anything starts. volee never
chooses the effort `max`, and never changes the model of an agent by itself. [The three
levels](../reference/commands.md#the-model-volee-chooses)

An agent that is free, and whose conversation is recent and not too long, goes on whatever the level: a new one would
read everything again.

**Your choice:** `model_by_task`. it also says what happens when an agent names the strongest model for work that is not hard.
*volee looks after it*: volee uses its own model, and says so. *volee proposes*: you are asked. *never*: the model passes,
and volee says so. With *never*, the window proposes nothing either, and a launch only speaks of a model that is named
and that volee would not have chosen.

**Source.** [Prompt caching](https://code.claude.com/docs/en/prompt-caching) and [Manage
costs](https://code.claude.com/docs/en/costs).

### Not too many agents at once

**The problem.** Every agent at work uses your quota: ten at once use it about ten times as fast as one. The documentation
of Claude Code advises three to five for most work.

**What volee does.** When a launch puts more than 3 agents at work, the window says so in one line. The agent starts as
you asked. The number is fixed in this version.

**Your choice:** `agents_at_once`. *volee looks after it* and *volee proposes* do the same here. *never*: nothing is said.

**Source.** [Agent teams](https://code.claude.com/docs/en/agent-teams) and [agent
view](https://code.claude.com/docs/en/agent-view). Our own figures [found no limit](../project/how-we-measured.md): the 3
is the low end of what these pages advise, not a measure.

### Two agents on one file

**The problem.** Two agents that change the same file overwrite each other, or leave you a conflict.

**What volee does.** Each agent you start from volee works in its own copy of the project. When you start one whose task
names a file that another agent's action also names, the window says so in one line. Later, two workers of a mission that
change the same file are [both told](when-changes-conflict.md#the-warning). Nothing is stopped.

**Your choice:** none. It protects your work, so no position turns it off. Its name is `same_file`.

**Source.** [Agent teams](https://code.claude.com/docs/en/agent-teams).

### A lead that has grown heavy

**The problem.** A lead lives for days, and each wake sends its whole conversation again. A fresh conversation costs less,
but a lead knows things that you do not want to lose.

**What volee does.** The cards show how full a conversation is, and whether its cache is `warm` or `cold`. When a lead is
heavy and rests, volee proposes a fresh conversation for it: the same name, the same place, the same agents under it. The
fresh lead starts from two things. One is a summary that volee builds from what it stored: the missions, their actions,
the agents, the questions that wait. The other is the notes of the lead: volee asks it once to write down what you
decided. The earlier conversation is stopped, never removed, and one key goes back to it.

volee replaces nothing when something could be lost, and says why: something still runs with the lead, a question waits,
you are writing to it, or its notes are older than your last word.

- **In this version, only on your yes:** `space`, `a`, `f`, or `volee fresh <lead>`. `volee fresh <lead> --back` goes
  back. Nobody has proven yet that a fresh lead works as well as the one it replaces.
- **Only a lead that volee started in the background.** For a lead in your own terminal, volee prepares the summary and
  its line tells you to type `/clear` there.
- **Only a lead.** A coordinator is never replaced, and a worker has its own way, below.

**Your choice:** `heavy_session`. *volee proposes* and *volee looks after it*: an advice. *never*: nothing is said, and the
size is still shown. The same name decides for a heavy worker.

**Source.** [Best practices](https://code.claude.com/docs/en/best-practices). The sizes come from [our own
figures](../project/how-we-measured.md): a lead is called heavy from about 250,000 tokens, and from 120,000 once its
cache is cold.

### A worker that has grown heavy

**The problem.** A worker that goes from one action to the next keeps the whole conversation of the ones before, and each
turn sends it again.

**What volee does.** When a heavy worker has finished its action and another one waits, a fresh agent takes that one. It
works in the same folder, and starts from the result of the action before. The heavy worker is released first: its
conversation is stopped, never removed, and the Journal says how to take it up again.

When no action waits for it, the heavy worker is released too, in the same way. volee first waits until the agent above it
has read its result, and then five minutes, or less when its cache is about to end, in case that agent answers. With nobody
above it, volee only proposes it to you: you may want to go on with it.

volee keeps the worker that is there when something could be lost, and the Journal says why: a commit that is not
delivered, a file that is not committed, something that still runs, a question, a message on its way, or words you wrote to
it during its action. A fact that volee cannot read counts as one of these.

- **volee must be open.** The daemon starts no agent: with no volee open, the action goes to the worker that is there.
- **If the fresh agent does not start**, the action waits, and volee says so.
- **During an action, nobody is replaced** and volee writes nothing to the worker. The agent above it is told once: the
  size, what is not committed, and what to advise. If nobody is above it, the advice is for you.

**Your choice:** `heavy_session`, as for a lead. *volee proposes*: you have five minutes to answer, then the action goes to
the worker that is there. *volee looks after it*: done. *never*: the action goes to the worker that is there.

**Source.** [Best practices](https://code.claude.com/docs/en/best-practices), and the sizes of a lead.

### A coordinator when a mission grows

**The problem.** A coordinator uses your quota as any agent does, so a small mission often starts with one agent and no
coordinator. Then a second agent joins, and a third, and nobody knows who touches what.

**What volee does.** It proposes a fresh coordinator above the agents of a mission when it reads one of three facts: two
tasks name the same file or folder, a task names the action of another agent, or three agents work in the mission. Two
agents with nothing in common get no advice. The coordinator starts with the state of the mission in its instructions.
Nobody is stopped, and each agent is told once, at its next step, whom it reports to.

- **In this version, only on your yes:** `y` on the advice, or `volee mission coordinate <mission>`. Started by itself,
  the coordinator was not yet seen to start whole twice in a row.
- **The way back:** `volee mission coordinate <mission> --back`. The coordinator is told, and its session is yours to end.

**Your choice:** `coordinator_worth`. *volee proposes* and *volee looks after it*: an advice. *never*: nothing is said.

**Source.** None in the documentation of Claude Code: missions are volee's own. The reason is in [our own
figures](../project/how-we-measured.md).

### The work that is left

**The problem.** A mission ends while one of its agents still holds commits that were not delivered, and another open
mission of the same project is where they belong.

**What volee does.** In this version, only what you ask: `volee mission handover <agent>` makes the agent a worker of the
other mission, with one action there: deliver what it holds. `--dry-run` says what would be done, and `--back` takes it
back. No commit is moved: the agent merges the other branch into its own, then delivers. Nobody is woken or stopped, and
nothing is deleted.

**Your choice:** `hand_over`. It is kept, and does nothing in this version: a real trial showed an advice for the wrong
agent and the wrong mission. Its line says `nothing`.

**Source.** None in the documentation of Claude Code: it is volee's own.

### An agent that is stuck

**The problem.** After two failed tries on the same problem, a conversation is full of what did not work, and a fresh one
does better.

**What volee does.** The instructions of every worker tell it to stop after two failed tries and to say so, with `volee
done --stuck`. Its action is then shown as stuck, not as done, and its mission is neither finished nor closed. volee counts
no tries and reads nothing in the words of the agent: only the agent says it.

**Your choice:** `stuck_agent`. *never*: the action is marked, and nothing is proposed. *volee proposes*: an advice, whose
yes adds the action to the mission for a fresh agent. *volee looks after it*, only where you set this practice apart by
its name: the action is added without the advice. In every case you start that action: volee starts nobody and stops
nobody.

**Source.** [Best practices](https://code.claude.com/docs/en/best-practices).

### A finished mission

**The problem.** A mission that is over stays in every list until you [close it](tidy-up.md#close-a-mission).

**What volee does.** It calls a mission finished when every action is done, nobody in it works, asks or waits, and nothing
changed for 10 minutes. The close is the one you would do by hand. It refuses as a whole when anything could be lost: work
that is not in its base, a change that is not committed, an agent that does not rest.

**Your choice:** `close_finished`. *never*: nothing. *volee proposes*: an advice, whose yes closes the mission. *volee
looks after it*, only where you set this practice apart by its name: the mission is closed, and the Journal says what was
removed and how to find each conversation again. Only its own agents at rest are stopped, never a lead, and their
conversations stay.

**Source.** None in the documentation of Claude Code: it is volee's own.

### The automatic merge

**The problem.** Small, safe work waits for you to press a key.

**What volee does.** It can merge a finished work of low risk whose checks pass. It is chosen for each project.

**Your choice:** `auto_merge`. *never*: nothing. *volee proposes*: once a work would pass, an advice whose yes merges it.
*volee looks after it*, only where you set this practice apart by its name for a project: the merge. A project that
`auto_merge_repos` lists in your [rules](../reference/rules.md#merge-by-itself) merges as before. Nothing is merged on
checks that fail, still run or cannot be read.

**Source.** None in the documentation of Claude Code: it is volee's own.

### An old guess

**The problem.** volee sometimes reads in the last words of an agent that it seems to wait for you. It is a guess. It
stays among what waits for you until you answer it or set it aside with `x`, and old ones pile up.

**What volee does.** A guess older than 24 hours is set aside, exactly as `x` does. Nothing is sent to the agent, and it is
not stopped. The Journal says whose it was, and `volee waits --back <agent>` shows it again. A real question, a
permission, and what an agent said with `volee waits` never leave this way.

**Your choice:** `old_guessed_waits`. *volee looks after it*: as above. *volee proposes*: an advice for each agent.
*never*: nothing.

**Source.** None in the documentation of Claude Code: it is volee's own.

### The machine your agents share

**The problem.** Several agents that run all their tests at the same time fill the processors, and their builds fill the
disk.

**What volee does.** It counts the whole test runs that your agents say are running. From two, the top line says so, to
everybody. Where you chose it, the next action of a mission waits meanwhile: 15 minutes at most, and `U` lets it go. No
command of an agent is delayed, refused or stopped, and an action you started yourself never waits. This spares the disk
and sets who goes first. It saves no minutes.

**Your choice:** `share_machine`. *never*: nothing. *volee proposes*: an advice. *volee looks after it*, only where you
set this practice apart by its name: the wait. `share.at_once` and `share.first`, in `config.lua`, say from how many runs
and who goes first.

**Source.** None in the documentation of Claude Code: it is volee's own, measured on one machine.

### The limit of your subscription

**The problem.** At the limit, every agent stops in the middle of its work, until the reset.

**What volee does.** It reads the share that is used, of the 5 hours and of the week. From 80 % of either, what is next
can wait for the reset: the next action of a mission, the fresh agent that would do it, and a launch that an agent asks
for. After the reset they go on one at a time, a minute apart. Nobody at work is stopped. **What you launch yourself
never waits**: volee only tells you. The Journal says what waits, why and until when, and `volee usage --let-go` lets it go.

Claude Code gives this share to a status line only. So volee puts one on the agents it starts, and it runs yours: same
output, same colours. It writes in no file of yours. In a project that has a status line of its own, or when volee
cannot read which one is yours, it puts none. Then the limit is *unknown*, and volee offers the same pause at the
first stop by the limit.

**Your choice:** `quota_stop`. *volee looks after it*: what is next waits. *volee proposes*: one advice each time a window
comes near, with the agents that used the most in the last hour; on your yes, it waits. *never*: nothing.
`limit.near` and `limit.read`, in `config.lua`, say from which share, and whether volee reads it at all.

**Source.** [The status line](https://code.claude.com/docs/en/statusline) of Claude Code, for the share. The 80 % is a
default of volee, not measured.

## With another AI than Claude Code

The agent volee supports today is [Claude Code](../reference/agents.md). These practices are not all tied to it.

- **What holds for any agent program:** the rules, which are volee's own. The choice between three positions, a model
  for each kind of task, the number of agents at once, the coordinator of a mission that grows, the finished mission, the
  work that is left, the agent that says it is stuck, and the same file, seen through git.
- **What does not:** everything volee measures through Claude Code. The size of a conversation, the state of its cache,
  a stop by the quota, a guessed wait, a running test. So no fresh lead, and no report that waits for a cheaper moment.

A program that gives volee no measure gets no advice. volee does not guess a size from a count of words, nor a quota from
a clock.

## Next

[How we measured](../project/how-we-measured.md): what these practices rest on, and what goes against them.
