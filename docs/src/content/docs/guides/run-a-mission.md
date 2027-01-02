---
title: Run a mission
description: Follow one goal from its first action to its end, with one agent or several.
---

A **mission** is a goal, the agents that work on it, and the list of what
they have to do. volee opens one each time you give work, even to a single agent.

A mission is not an agent: it has agents. Each **worker** is an agent that does one task in one project. A mission
with several agents may also have a **coordinator**, an agent that leads one mission: it splits the goal between the
workers, and follows them. Without one, whoever asked for the mission is in charge of it: you, or your lead.

volee proposes a coordinator when the tasks of two agents meet, or from three agents. You can also open the mission
with one: `space`, `a`, `m`. [The goal grows](roles.md#the-goal-grows) shows a mission that gets its coordinator on
the way.

## One mission, without a lead

A mission needs no lead. You open it, you follow it, you merge it: nobody stands between you and its agents.

<!-- PICTURE: one-mission -->

**When it is enough.** You have one goal, and you want to follow it yourself.

**How to open it.** `space`, `a`, `w` for one agent in one project, or `space`, `a`, `m` for a coordinator and
its workers: [the steps are below](#start-a-mission-with-a-coordinator).

**What you do yourself, that a lead would do:**

| You | How | More |
| --- | --- | --- |
| Answer the agents | `M` opens Messages, where you answer those that wait for you | [Answer an agent](answer-an-agent.md) |
| Follow | The tree, and `+` to go closer to a mission or an agent | [See where it is](#see-where-it-is) |
| Give the next step | `w` writes to an agent, `↵` then `i` opens its conversation | [Change its course](#change-its-course) |
| Read and merge | `m` on a finished work | [Read and merge its work](read-and-merge.md) |
| Close | `space`, `a`, `c` | [Close the mission](#close-the-mission) |

A permission comes to you in both cases: a lead never allows a command.

**Put a lead above it later.** It depends on who is in the mission:

- **It has a coordinator.** Select the coordinator, press `L`, and choose *new mission under* your lead. volee asks for
  a name: give the one of the mission, then `↵`. The mission hangs under the lead, with its workers.
- **It has one agent and no coordinator.** Select that agent, press `L`, and choose *worker of lead*, with the name of
  your lead. Its mission goes with it.

From a shell, the same two:

```sh
# The coordinator of a mission:
volee link <session> mission <name> --lead <lead>
# The only agent of a mission:
volee link <session> worker --lead <lead>
```

`<session>` is the name of that agent, `<name>` the one of the mission, `<lead>` the one of your lead. `volee ls`
lists them. Nothing is typed into the agents and nothing moves: the branch, the copies and the work stay as they
are. What changes is who hears: from then on volee tells the lead when the mission ends, fails or asks, and the lead
can give it the next action.
[Put your own sessions under it](work-with-a-lead.md#put-your-own-sessions-under-it)

**When a lead becomes worth it.** Several goals at once, or you no longer want to follow each one. It is a choice,
not a step: [a day with a lead](work-with-a-lead.md).

## Start a mission with a coordinator

There are two ways, and both give the same mission.

**With a lead, say it to the lead.** A [lead](work-with-a-lead.md) is an agent that talks with you and follows everything.
Tell it what you want, in your own words: it opens the mission, and puts a coordinator in charge when the goal is
large. [A day with a lead, from a wish to a merge](work-with-a-lead.md#from-a-wish-to-a-merge) follows one. This
page is the mission in detail. A lead is a choice: without one, the keys below do the same.

**Yourself, with the keys:**

1. In volee, press `space`, `a`, `m`, one after the other.
2. In `what`, write the goal. The coordinator makes the parts itself.
3. In `repositories`, `space` ticks each project it touches.
4. Read the command under **WILL RUN**, then `↵`.

You choose two models here: the one of the coordinator, and, on the lines *its agents*, the one of
the agents it starts.

The coordinator is told not to write code, and volee does not check it: it keeps the terminal. It is
also told not to go over three workers at once without your yes. Each one uses your quota.

![In the window of a new mission, a goal is typed: Let people ask for a refund. The name comes by itself. A second project is ticked beside the first, and the command that will run is below. After Enter, the mission is in the tree, at work.](../../../../public/films/mission-start.webp)
*Two projects are ticked, and **WILL RUN** shows the command. `↵` starts the mission. The demo starts nothing for real, and says so.*

## See where it is

In the tree, a mission is a branch: the card of its coordinator, or of the mission alone when it has none, and under it a card for each worker. The card of
the mission says `finished` only once nobody works there. Until then it counts: `1 finished · 1 working`.

`+` goes closer, one step at a time, and `-` goes back. A mission seen closer has what its coordinator says above
its agents. On a mission that one agent does, `+` shows what it has to do: its **actions**.

| Mark | The action |
| --- | --- |
| `✓` | It is done, with who did it and what came of it |
| `●` | An agent is on it |
| `○` | It was asked for. It starts by itself when an agent is free |
| `?` | An agent proposed it. It starts only if you, or the agent in charge, choose it |

`↑` `↓` choose one, and `o` opens its whole result.

![In the tree, the mission slow-cart is one card: 1 done, 3 next. The + key comes closer and lists its actions: the first is done, with its result, and the agent proposes three others. The - key goes back to the card.](../../../../public/films/mission-actions.webp)
*`✓` is done, and its result is _to read_. _Nothing written yet_: no file was changed. Each `?` is only proposed, and waits for a choice.*

To see what it used, type `volee usage` and the name of the mission in a terminal. It gives
[the tokens of each agent](../reference/commands.md#what-your-agents-used), with those that already left.

## Change its course

| You would like to | Do this |
| --- | --- |
| Add something | `a` in the mission, and say what. It waits its turn |
| Start what an agent proposed | `s` on that action |
| Say something to its coordinator | Select the coordinator, `w`, and write |
| Give the mission a clearer name | Select the mission, then `space`, `a`, `n`, or the line `name` in the settings of its coordinator (`S`). Its branch keeps the first name |

The same can be typed:

```sh
# Its actions, each with its number:
volee mission show refunds
# One more:
volee mission ask refunds \
  "Send an e-mail once accepted"
# Action 4 off the list, if it is not done:
volee mission drop refunds 4
```

## One subject, one mission

Two missions on the same subject read the same files twice, and meet at the merge. So volee compares each
launch with the open missions of its project:

- **The same subject**: the launch joins that mission, as one more action. volee says which one, and why.
- **Not sure**: nothing starts. volee names the mission it may be, and the agent that launched it adds its
  task there, or says why it is another subject.
- **Another subject**: its mission opens. An agent is also told which other missions are open.

When an agent says that it is another subject, **only you answer**, whoever answers your other questions. The
question comes in Messages (`M`), and the top line counts it. It says what the agent wants, what is open, what the two
have in common, and the reason of the agent:

- **Join**: one more action in the open mission.
- **Open it beside**: a mission of its own, and its agent starts.
- **Drop it**: nobody does it.

Nothing is chosen for you: pick with `↓` or a digit, then `↵`. If the open mission closes first, the question leaves,
and volee asks the agent to launch again.

In a terminal:

```sh
# What waits for you, with the reason:
volee mission choose
# It is another subject, its agent starts:
volee mission choose 3 open
# It is the same one:
volee mission choose 3 join refunds
# Nobody does it:
volee mission choose 3 drop
```

**When you start a mission yourself**, the window says it before you press `↵`:

- `SAME SUBJECT`: `↵` joins the open mission, and `ctrl+n` opens another one.
- `NOT SURE`: you say which, *the same* or *another subject*, and `↵` does it.

volee reads words, not ideas: it stops the doubles it can see, and not every one.

### When volee was wrong

An action can leave its mission, or join another one. Its number is in `volee mission show`, and the Journal names the
command each time volee joins a launch, or opens one beside another:

```sh
# Action 3 is another subject: a mission of its own.
volee mission split landing/3
# The mission "menu" was the same subject after all.
volee mission split menu/1 --into landing
```

| The action | What happens |
| --- | --- |
| Is not started | It moves. A mission left with nothing is closed |
| Has an agent in a copy of its own, and delivered nothing | Its agent goes along with its commits. It has to be at rest |
| Is mixed with the work of its mission | It stays. volee lists the commits made since it started, and proposes an action in the other mission to bring them over |

No branch is changed, and no commit is lost. An action that is done stays where it is.

## One branch for each project

A mission makes one branch in each project it touches, named `mission/` and the name of the
mission. No worker that the mission starts works in your own folder. In each project, the first one works in the copy
volee makes for the mission, right on its branch. Each other one gets a copy of its own, and **delivers**: it brings
its commits into that branch, piece by piece. When two of them change the same
file, volee tells both. [Who settles the conflict](when-changes-conflict.md#between-two-workers-of-a-mission)

![In the tree, the mission start-guide has two actions under way, and two agents at work. The plus key opens the mission: what was asked, then its two actions. Later, the same view says that one agent rests and the other has finished: each action says what its agent did, and the top line counts one work to review. The minus key goes back to the tree, where the three cards have a tick.](../../../../public/films/deliver.webp)
*Two agents deliver into the branch of the mission, and one change is left to read. About twenty seconds are cut. Real agents, in the auto mode of Claude Code, in a trial project where a few commands were allowed in advance.*

**To deliver, an agent runs two commands** that volee asks of it: `git rebase` on the branch of the mission, then
`volee deliver`. In the auto mode of Claude Code, it happens that Claude Code refuses the first one: *Permission for
this action was denied by the Claude Code auto mode classifier*. The agent then asks you a question, and **nothing
is delivered until you have answered**. [Answer an agent](answer-an-agent.md)

<!-- to try: what the agent does after each answer to that question. -->

So you have **one change to read for each project**, whether two or six agents worked on it. It
is in To review (`R`) when everybody has finished. [Read and merge its work](read-and-merge.md)

Nothing reaches your own branch until you merge.

## Prepare a version

This is optional. If your project numbers its versions with git tags, such as `v1.4.0`, volee can keep what is
found for the next one in the same place:

```sh
volee fix web \
  "The menu does not close on a phone"
```

The first one opens the mission of the next version, `web-1.4.1`. The others add to it. You, or any
agent that finds a problem on its way, can type it.

**The release is its last action, and it never starts by itself.** `V` (`shift` and `v`) on the mission shows the
number, which you can change, then `release`, which asks for your `y`. It is offered when nothing is
left to do and no test failed. If volee did not see the tests pass, it says so before you confirm.

**It says *tests not known*?** volee believes only a plain command that runs all the tests, such as
`npm test`, after the last change. With `npm test | tail`, or a part of the tests, it cannot tell. Ask
the agent to run them all again, with the plain command.

The agent then pushes, tags and publishes. It is told to ask for your yes before each of these steps.
**volee checks who started the release, not that the agent asked.** A lead may start one too, and
if you [let it answer for you](work-with-a-lead.md#let-it-answer-questions-for-you), its yes to the agent
counts as yours.

## Close the mission

`space`, `a`, `c` closes it. The window says first what stops, what goes and what stays.
Its coordinator cannot close it, and a lead does it only when you ask.
[Tidy up](tidy-up.md#close-a-mission)

volee can also propose to close a mission that is over, or close it by itself if you choose so.
[Good practice](good-practice.md#a-finished-mission)

## When something does not go as planned

**The coordinator says nothing.** It rests while its workers work: volee wakes it when one of them
finishes. Open it with `↵` to read what it said last.

**A mission says `! stuck`.** Its agent last said that it is stuck. The mission is not counted as finished work,
until a later action is done. Open the agent to read what it tried.

**An action says `no result yet`.** Its agent finished its turn without a report. Its commits are there: read
them, or write to it with `w`.

**An action says `not received`.** The agent did not get it. `s` on that action sends it again.

**Two agents wait for each other.** Tell the coordinator, with `w`: deciding between them is its
work.

**An agent fails twice on the same thing.** It is told to stop and say so, and the agent above it decides. volee
can [tell you as well](good-practice.md#an-agent-that-is-stuck).

**An action has nobody to do it.** Messages lists it under `NOBODY DOES IT`.
[What you can do](answer-an-agent.md)

**The coordinator has grown heavy, or an agent left work behind.** volee can give the mission [a fresh
coordinator](good-practice.md#a-lead-that-has-grown-heavy), and hand [the work that is
left](good-practice.md#the-work-that-is-left) to another mission. Both are choices.

**A worker asks whether to deliver.** Claude Code refused it a command volee asks for: [nothing is delivered until you
answer](#one-branch-for-each-project).

## Next

[Read and merge its work](read-and-merge.md), once it is ready.
