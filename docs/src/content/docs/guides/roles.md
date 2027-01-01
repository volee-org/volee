---
title: Roles
description: One agent is often enough. What a worker, a lead or a coordinator can bring you, and when.
---

volee shows all your coding agents on one screen, and can start some for you. An agent needs no
role: you open one, you talk to it, it works. Roles help when there is more work than one
conversation can hold. They are possibilities, not steps to climb: [your way of working](your-way.md) comes
first.

If one of these situations is yours, here is what can help:

| Your situation | What can help |
| --- | --- |
| One thing to do, and you follow it yourself | [One agent](#one-task-just-talk-to-an-agent), with no role |
| Several things to do, which have nothing to do with each other | [One worker for each](#work-you-hand-out-a-worker) |
| One long job, one step after the other | [One worker](#work-you-hand-out-a-worker) |
| You spend your time telling your agents what to do next | [A lead](#you-no-longer-want-to-follow-it-all-a-lead) |
| Several goals, for days | [A lead](#you-no-longer-want-to-follow-it-all-a-lead) |
| One goal, whose parts can move forward at the same time | [A coordinator](#one-big-goal-a-coordinator) |

<!-- PICTURE: roles, the only drawing of the page. Four small drawings side by side, in the
order of the page (two by two on a narrow screen). The line "one long job" of the table has none: it
is a single worker. "You" is a round shape, an
agent is a box, an arrow means "gives work to". Few words, large.
1. "One task": you, one arrow, one box "agent".
2. "Several unrelated tasks": you, three arrows, three boxes "worker", each with its task under it:
   "fix the menu", "update the packages", "correct the guide". Nothing links the boxes.
3. "You stop following": you, one arrow, one box "lead"; from it, three arrows to three boxes
   "worker": "refunds", "search", "new packages". You have one arrow only.
4. "One big goal": you, one arrow, one box "coordinator"; from it, two arrows to two boxes "worker",
   "in the site" and "in the API"; a thin line links these two. A frame named "mission: refunds"
   surrounds the coordinator and the workers.
Text for those who cannot see it: "With one task, you talk to one agent. With several unrelated
tasks, you start one worker for each. With a lead, you talk to it only, and it starts the workers.
With one big goal, a coordinator splits it between workers, inside one mission." -->

You can take a role later, or never. Whatever the role, you can open any agent and talk
to it. One you started yourself in a plain terminal needs [one
step](../reference/agents.md#the-background) first.

Four things to know before you choose:

- **Each agent uses your quota**, the amount of work your subscription allows. Several
  at work use it up sooner than one.
- **To merge** is to bring finished work into the main branch of your project. Until then,
  that branch has not changed.
- **"volee refuses"** means that volee does not do it for that agent, whatever it asks. Where a
  setting of yours can allow it, this page says so.
- **"It is told not to"** means an instruction that the agent reads. volee does not check that it
  follows it.

The keys on this page are pressed in volee, one after the other. Those that
start an agent open a window: write your sentence on the line `what`, then press `↵`.

## One task: just talk to an agent

**Worth it when** you have one thing to do and you want to be there while it is done.

**How to start it.** Open your agent in a terminal, as usual. volee finds it.

**What it does.** What you ask it, in your project, in front of you. It gets no copy of your project:
it works in the folder you opened it in, as you do.

**What you write to it.** What you would write today:

> Why is the order page slow? Look at the cart queries.

**What you see.** Its name in volee, under *ON THEIR OWN*. It turns red, with `◉`, when it waits for
you.

## Work you hand out: a worker

Three agents in the same folder overwrite each other's files. A **worker** has a copy of the project
to itself, so three workers can work at the same time, and your own folder stays free.

**Worth it when** you can say the task in a few sentences. Several tasks that do not wait for one
another can each have their worker. For one long job, a single worker does the steps in turn.
A worker works in one project only.

**How to start it.** `space`, `a`, `w`, once for each worker. [Give work to an agent](give-work.md)

**What it does.** It writes the code in its copy, runs the tests, commits, and finishes with a short
report.

**Do you have to start each step?** Not those you asked for. Write them all in your first sentence, or
add one later: the worker takes each in turn. A step that the worker *proposes* waits for your
choice.

**What it does not do.** volee refuses to merge for it: you read its work, and you merge it. It is
told not to push.

**What you write to it.** What to do, and what you want to see at the end:

> The order total leaves out refunded lines. Fix it, with a test that shows it. Then do the same for
> the invoice.

**What you see.** Its name, under *MISSIONS* in the list on the left: in volee, any work you hand out is a
**mission**, even with a single agent. Its card says `✓ finished` when there is something to read.

## You no longer want to follow it all: a lead

With five workers, you may spend your day starting them, reading them, and telling each one what comes
next. A **lead** does that for you. You talk to it, and only to it if you like.

**Worth it when** you have several goals at once, and they last for days. For three small tasks to do
today, three workers are enough. One lead is enough for all your projects.

**It is not the answer when** you follow a single agent from step to step: take [one
worker](#work-you-hand-out-a-worker), and write all the steps at once. Nor when your agents stop to ask for
permissions: a lead cannot give them. For that, choose [what your agents may do without
asking](../reference/agents.md#permission-modes).

**How to start it.** `space`, `a`, `l`. [Work with a lead](work-with-a-lead.md)

**Your agents are already at work?** Select one, press `L` (`shift` and `l`), choose its place under the
lead, then `↵`. It goes on where it is.

**What it does.** It starts the workers, and tells you where things are. volee tells it when one of
them finishes, and wakes it if it rests. For a big goal, it starts a coordinator by itself.

**What it does not do.** volee refuses to take a **permission** from it, which is the answer to an agent
that asks to run a command: you answer. volee also refuses to let it answer a question for you, unless
you [turn that on](work-with-a-lead.md#let-it-answer-questions-for-you), and to merge for it when the
last tests failed. That last limit is for the lead only: you can still merge. It is told not to write code.

It is also told to merge or close only when you ask, but **volee does not check that you did**.

**What you write to it.** Everything you want, as it comes:

> This week: customers can ask for a refund, the search answers faster, and the site moves to the new
> version of its packages. Start with the refunds. Tell me each time there is something to read.

On Wednesday, you add a goal in the same conversation. The lead knows the others.

**What you see.** In the middle of the screen, the lead at the top, and under it a branch for each mission, with a
card for each agent. You ask, and it reports, in its conversation.

A lead that talks with you for days carries a long conversation, which costs more at each turn. volee can give
it [a fresh one](good-practice.md#a-lead-that-has-grown-heavy), if you choose so.

**With a second lead**, the tree shows one lead at a time. A row of tabs names them: `]` and `[` go from one to
the next, and `v` lists everybody.

## One big goal: a coordinator

Some goals are too big for one agent. "Customers can ask for a refund" needs a page in the site and
a route in the API. Once both sides agree on the address of the route and on what it answers, two
agents can write them at the same time. Somebody has to settle that, and see it through.

That is the **coordinator**: the agent in charge of one mission.

**Worth it when** it is *one* goal, and its parts can move forward together, in one project or
several. **In a single project, one worker may be enough**: it can do the page, then the route. A
coordinator is worth it when two agents would gain time side by side, or when the goal covers several projects,
since a worker works in one only.

**How to start it.** `space`, `a`, `m`, then tick the projects. If you have a lead, you can ask it
instead. [Run a mission](run-a-mission.md)

**What it does.** It makes the parts, starts a worker for each, checks what they deliver, and decides
when two of them want the same file. Each worker delivers into the branch of the mission, so there is
one change for each project.

**What it does not do.** volee refuses to merge for it, and to close its mission for it. You do both, or your lead when you ask it to. Like a lead, it is told not to write code.

**What you write to it.** The goal, not the parts:

> Customers can ask for a refund from the order page. It touches the site and the API. Agree on the
> route first, then do both sides at the same time.

**What you see.** The mission, and its workers under it. At the end, one change to read
for each project, however many workers there were.

**It started with one worker, and it grew?** You need not start again: volee can put [a coordinator above the
agents that are there](good-practice.md#a-coordinator-when-a-mission-grows).

![In the tree, the selection starts on a worker in red, which waits for a permission. It goes up to the coordinator of its mission, up again to the lead, then back down to the worker.](../../../../public/films/tree.webp)
*Follow the selection: a worker, its coordinator, then the lead above them.*

## At the end of a mission

The three steps are the same, whoever did the work:

1. **Read.** `R` (`shift` and `r`) opens To review: each finished work is on one line there.
2. **Merge.** In the open work, `m`, then `y`. [Read and merge its work](read-and-merge.md)
3. **Close.** Select the mission, then `space`, `a`, `c`. Its agents at rest are stopped, and the
   copies whose work is merged are removed. The mission leaves the screen, and `H` keeps its line.
   [Tidy up](tidy-up.md#close-a-mission)

With a lead, you can ask it for the last two: "merge the refunds, then close the mission".
The lead itself stays for your next goals. To end it, select it, then `space`, `a`, `k`, and `y`.

## Lead or coordinator?

The two hand out work. The difference is what they look after:

| Compare | Lead | Coordinator |
| --- | --- | --- |
| Looks after | Everything you ask, for days | One goal |
| Ends | When you end it | With its mission |
| How many | One is enough | One for each big goal |
| Reports to | You | The lead that started it, or you |

## Go further

- [What a lead may do in your place](work-with-a-lead.md#what-a-lead-may-do-in-your-place), beside
  what you and the others may do.
- [Give a role to a session you already have](work-with-a-lead.md#put-your-own-sessions-under-it).
- [Change how your agents work](make-it-yours.md#change-how-your-agents-work): their model, your
  habits, and what volee tells them.
- [What volee cannot prevent](../start/security.md#what-volee-cannot-prevent).
