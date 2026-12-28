---
title: Roles
description: When one agent is enough, and when to take a worker, a lead or a mission with a coordinator.
---

volee shows all your coding agents on one screen, and can start some for you. An agent needs no
role: you open one, you talk to it, it works. Roles help when there is more work than one
conversation can hold.

Find your situation:

| Your situation | What to take |
| --- | --- |
| One thing to do, and you follow it yourself | [One agent](#one-task-just-talk-to-an-agent), with no role |
| Several things to do, which have nothing to do with each other | [One worker for each](#several-unrelated-tasks-one-worker-each) |
| So much going on that you no longer want to start and follow agents yourself | [A lead](#you-no-longer-want-to-follow-it-all-a-lead) |
| One goal, too big for one agent, or that touches several projects | [A coordinator](#one-big-goal-a-coordinator) |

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

You can start with nothing and take a role later. Whatever the role, you can open any agent and talk
to it. Each one uses your quota.

The keys on this page are pressed in volee, one after the other. A window opens: write your
sentence on the line `what`, then press `↵`.

## One task: just talk to an agent

**Take it when** you have one thing to do and you want to be there while it is done.

**What it does.** What you ask it, in your project, in front of you.

**What it does not do.** It gets no copy of your project: it works in the folder you opened it in,
as you do.

**What you write to it.** What you would write today:

> Why is the order page slow? Look at the cart queries.

**What you see.** Its name in volee, under *ON THEIR OWN*. It turns red, with `◉`, when it waits for
you.

**How to start it.** Open your agent in a terminal, as usual. volee finds it.

## Several unrelated tasks: one worker each

Three agents in the same folder overwrite each other's files. A **worker** has a copy of the project
to itself, so three workers can work at the same time.

**Take it when** you can say each task in a few sentences, and none waits for another. One worker is
also right for a single task, when you want to keep your own folder free. A worker works in one
project only.

**What it does.** It writes the code in its copy, runs the tests, commits, and stops with a short
report. It goes on when you give it the next step.

**What it does not do.** It cannot merge: volee refuses it. You read its work, and you merge it. It
is told not to push, and volee does not check that. Nor does anything stop it from starting another
agent.

**What you write to it.** One task, and what you want to see at the end:

> The order total leaves out refunded lines. Fix it, with a test that shows it.

**What you see.** Its name under *MISSIONS*: in volee, any work you hand out is a **mission**, even
with a single agent. A green `✓` says that there is something to read.

**How to start it.** `space`, `a`, `w`, once for each task. [Give work to an agent](give-work.md)

## You no longer want to follow it all: a lead

With five workers, you spend your day starting them, reading them, and telling each one what comes
next. A **lead** does that for you. You talk to it, and only to it if you like.

**Take it when** you have several goals at once, or work that lasts for days. One lead is enough for
all your projects.

**What it does.** It starts the workers, and tells you where things are. volee tells it when one of
them stops, and wakes it if it rests. For a big goal, it starts a coordinator by itself.

**It can also take over the agents you already have.** You put them [under
it](work-with-a-lead.md#put-your-own-sessions-under-it), and they go on where they are.

**What it does not do.**

- It does not allow a command for you: volee refuses it. Nor does it answer a question for you, unless
  you [turn that on](work-with-a-lead.md#let-it-answer-questions-for-you).
- It is told not to code, and to merge only when you ask. **volee does not check either.** It starts
  the lead without its editing tools, but the lead keeps the terminal, and a command can write a
  file. What volee does refuse is a merge when the last tests failed.

**What you write to it.** Everything you want, in one go:

> The menu is broken on a phone, the packages are out of date, and three links are dead in the
> guide. Have it all done, and tell me when I can read it.

**What you see.** In the middle of the screen, the lead at the top, and under it all the agents it
started. You ask, and it reports, in its conversation.

**How to start it.** `space`, `a`, `l`. [Work with a lead](work-with-a-lead.md)

## One big goal: a coordinator

Some goals are too big for one agent. "Customers can ask for a refund" needs a page in the site and
a route in the API. Once both sides agree on the address of the route and on what it answers, two
agents can write them at the same time. Somebody has to settle that, and see it through.

That is the **coordinator**: the agent in charge of one mission.

**Take it when** it is *one* goal, and its parts can move forward together, in one project or
several. If each part has to wait for the one before, in a single project, one worker does them in
turn, and it is simpler.

**What it does.** It makes the parts, starts a worker for each, checks what they deliver, and decides
when two of them want the same file. The workers bring their work together in one change for each
project.

**What it does not do.** It cannot merge, nor close its mission, which means putting it away once it
is over: volee refuses both. You do that, or your lead when you ask it to. Like a lead, it is told
not to code, it keeps the terminal, and volee does not check.

**What you write to it.** The goal, not the parts:

> Customers can ask for a refund from the order page. It touches the site and the API. Agree on the
> route first, then do both sides at the same time.

**What you see.** The mission, and its workers side by side under it. At the end, one change to read
for each project, however many workers there were.

**How to start it.** `space`, `a`, `m`, then tick the projects. If you have a lead, tell the lead
instead. [Run a mission](run-a-mission.md)

## Lead or coordinator?

The two hand out work. The difference is what they look after:

| | Lead | Coordinator |
| --- | --- | --- |
| Looks after | Everything you ask, for days | One goal |
| Ends | When you end it | With its mission |
| How many | One is enough | One for each big goal |
| Reports to | You | The lead that started it, or you |

They go together: you talk to a lead, which starts a coordinator when a goal is big.

## Go further

- [What a lead may do in your place](work-with-a-lead.md#what-a-lead-may-do-in-your-place), beside
  what you and the others may do.
- [Give a role to a session you already have](work-with-a-lead.md#put-your-own-sessions-under-it).
- [Change how your agents work](make-it-yours.md#change-how-your-agents-work): their model, your
  habits, and what volee tells them.
- [What volee cannot prevent](../start/security.md#what-volee-cannot-prevent).
