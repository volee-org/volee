---
title: Roles
description: When one agent is enough, and when to take a worker, a lead or a mission with a coordinator.
---

An agent needs no role. You open one, you talk to it, it works. Roles help when there is more work
than one conversation can hold.

Find your situation, and read that part only:

| Your situation | What to take |
| --- | --- |
| One thing to do, and you follow it yourself | [One agent](#one-task-just-talk-to-an-agent), with no role |
| Several things to do, which have nothing to do with each other | [One worker for each](#several-unrelated-tasks-one-worker-each) |
| So much going on that you no longer want to start and follow agents yourself | [A lead](#you-no-longer-want-to-follow-it-all-a-lead) |
| One goal, too big for one agent, or that touches several projects | [A mission with a coordinator](#one-big-goal-a-mission-with-a-coordinator) |

<!-- PICTURE: roles, the only drawing of the page. Four small drawings side by side, one for each
line of the table, in the same order (two by two on a narrow screen). "You" is a round shape, an
agent is a box, an arrow means "gives work to". Few words, large.
1. "One task": you, one arrow, one box "agent".
2. "Several unrelated tasks": you, three arrows, three boxes "worker", each with its task under it:
   "fix the menu", "update the packages", "correct the guide". Nothing links the boxes.
3. "You stop following": you, one arrow, one box "lead"; from it, three arrows to the same three
   boxes "worker". You have one arrow only.
4. "One big goal": you, one arrow, one box "coordinator"; from it, two arrows to two boxes "worker",
   "in the site" and "in the API"; a thin line links these two. A frame named "mission: refunds"
   surrounds the coordinator and the workers.
Text for those who cannot see it: "With one task, you talk to one agent. With several unrelated
tasks, you start one worker for each. With a lead, you talk to it only, and it starts the workers.
With one big goal, a coordinator splits it between workers, inside one mission." -->

You can start with nothing and take a role later. And whatever the role, every agent stays yours to
open and to talk to.

## One task: just talk to an agent

**Take it when** you have one thing to do and you want to be there while it is done.

**What it does.** What you ask it, in your project, in front of you.

**What it does not do.** It gets no copy of your project: it works in the folder you opened it in,
as you do.

**What you write to it.** What you would write today:

> Why is the order page slow? Look at the cart queries.

**What you see.** volee lists it under *ON THEIR OWN*. Its line turns red, with `◉`, when it waits
for you.

**How to start it.** Open your agent in a terminal, as usual. volee finds it.

## Several unrelated tasks: one worker each

Three agents in the same folder overwrite each other's files. A **worker** has a copy of the project
to itself, so three workers can work at the same time.

**Take it when** you can say each task in a few sentences, and none waits for another. One worker
is also right for a single task, when you want to keep your own folder free.

**What it does.** It writes the code in its copy, runs the tests, commits, and stops with a short
report. If you give it the next step, it goes on, and remembers what it did.

**What it does not do.** It does not merge: volee refuses it. It does not push either: that is an
[instruction](#what-is-refused-and-what-is-only-asked). You read its work, and you merge it.

**What you write to it.** One task, and what you want to see at the end:

> The order total leaves out refunded lines. Fix it, with a test that shows it.

**What you see.** One line for each under *MISSIONS*, with the name of the task. Its card says
`✓ finished` once there is something to read.

**How to start it.** `space`, `a`, `w`, once for each task. [Give work to an agent](give-work.md)

## You no longer want to follow it all: a lead

With five workers, you spend your day starting them, reading them, and telling each one what comes
next. A **lead** does that for you. You talk to it, and only to it if you like.

**Take it when** you have several goals at once, or work that lasts for days. One lead is enough,
for all your projects.

**What it does.** It takes what you ask, starts the workers, hears from volee when one of them stops,
and tells you where things are. For a big goal, it starts a coordinator by itself.

**What it does not do.** It does not code. It does not decide in your place: a permission always
comes to you, and so does a question, unless you
[let the lead answer them](work-with-a-lead.md#let-it-answer-questions-for-you). It merges only when
you ask it to.

**What you write to it.** Everything you want, in one go:

> The menu is broken on a phone, the packages are out of date, and three links are dead in the
> guide. Have it all done, and tell me when I can read it.

**What you see.** The lead at the top of the tree, and under it all it started. Its conversation is
where you ask and where it reports.

**How to start it.** `space`, `a`, `l`. [Work with a lead](work-with-a-lead.md)

## One big goal: a mission with a coordinator

Some goals do not fit in one task: "add refunds" needs a route in the API, then a button in the
site. The parts depend on each other, and somebody has to hold them together.

A **mission** is that goal, with the agents that work on it. Its **coordinator** is the agent that
splits it and follows it to the end.

**Take it when** it is *one* goal, and it needs several agents or touches several projects. For
unrelated tasks, workers are simpler. For a goal whose parts can only be done one after the other,
a single worker is simpler too.

**What it does.** It makes the parts, starts a worker for each, checks what they deliver, and
decides when two of them want the same file. It ends with the mission.

**What it does not do.** It does not code. It cannot merge, nor close its own mission: volee refuses
both.

**What you write to it.** The goal, not the parts:

> Customers can ask for a refund from the order page. It needs a route in the API and a button in
> the site.

**What you see.** The mission in the tree, its workers side by side under it. At the end, one change
to read for each project, however many workers there were.

**How to start it.** `space`, `a`, `m`, then tick the projects. If you have a lead, tell the lead
instead. [Run a mission](run-a-mission.md)

## Lead or coordinator?

The two hand out work, and neither codes. The difference is what they look after:

| | Lead | Coordinator |
| --- | --- | --- |
| Looks after | Everything you ask, for days | One goal |
| Ends | When you end it | With its mission |
| How many | One is enough | One for each big goal |
| Reports to | You | The lead that started it, or you |

They go together: you talk to a lead, which starts a coordinator when a goal is big.

## What is refused, and what is only asked

Some of the limits above are kept by volee. Others are instructions that agents usually follow, and
that volee does not check.

| | Kept by volee | Only an instruction |
| --- | --- | --- |
| Worker | It cannot merge, close a mission, or answer for you | Do not push, do not delete a branch |
| Coordinator | It cannot merge, close its mission, or answer for you | Do not code. No more than three workers at once without your yes |
| Lead | It cannot answer a permission, nor merge work whose last tests failed | Do not code, do not push. Merge or close only when you ask |

**"Does not code" is an instruction.** volee starts a lead and a coordinator without their editing
tools, but they keep the terminal, and a command can write a file.

**Any agent can start another one**, and each uses your quota. No setting prevents it.

:::note[The release of a version]
There is one case where a worker pushes: when you, or the lead above it, start the release of a
version. It is told to ask for your yes before each step. volee checks who started the release, not
that it asked.
:::

[All that a lead may do in your place](work-with-a-lead.md#what-a-lead-may-do-in-your-place), and
[what volee cannot prevent](../start/security.md#what-volee-cannot-prevent).

## Give a role to a session you already have

Select it and press `L`. Choose one of the places offered: under a lead, in a mission, as a lead, or
on its own. Nothing is typed into the session. It learns its place in one sentence, at its next
turn.

It stays in its folder, and keeps its editing tools, even as a lead.

## Change how a role works

- **For one task**, say it in your request: "one agent at a time", "small commits". A lead and a
  coordinator are told that your way of working comes first.
- **For a project**, write it where your agent already reads its instructions, and commit the file.
  For Claude Code, that is `CLAUDE.md`.
- **Its model and its effort** are in the window that starts it, and later under `,` then `tab`.

<details><summary>Read what volee tells an agent about its role</summary>

For each agent it starts, volee writes the instructions in a text file first:

```text
~/.local/state/volee/daemon/briefs/<name>-<id>.md
```

It says its role, who is above it, where to ask, what it must not do, and the commands it may use.
No setting changes this text. A session you placed with `L` has no such file.

</details>

<details><summary>Other words you may see</summary>

- **mission**: volee uses this word for a single task too. What you give to one worker is a mission
  with one agent.
- **agent**, then **worker**: volee calls it a worker once it has written code.
- **subagent**, `◇`: a helper that an agent starts inside its own conversation. volee shows it under
  that agent, and gives it no role.
- **on its own**: a session tied to nobody. It is a place like any other, not something to repair.

</details>
