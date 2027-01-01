---
title: "Lead, mission, worker: who is who"
description: One piece of work that grows, screen by screen. One agent and its mission, a second agent, a coordinator, a lead, and what an agent launched.
---

volee shows all your coding agents on one screen, and can start some for you. This page follows one
invented piece of work while it grows, and names what appears on the screen at each step.

Each picture is a real screen of volee 0.34.0. Its agents are played: no AI model ran, and their names
are invented. A number on a picture is a line under it. Select a picture to open it large.

Nothing here is a step to climb. One agent is often enough: [your way of working](your-way.md) comes
first.

## One agent, one task: a mission

You have one thing to do: fix the dead links of a guide. Press `space`, `a`, `w`, write the sentence,
then `↵`. volee starts one **agent**, a session of Claude Code, and opens a **mission** for it.
[Give work to an agent](give-work.md)

![The whole screen of volee with one agent. On the left, a list with one line under MISSIONS, links. In the middle, one card named MISSION links, at work: fix the dead links of the guide. Under the list, a panel says its project, its branch, its mission and its role.](../../../../public/who/one.webp)

1. The card of the mission. With one agent, the agent and its mission are one card.
2. The list on the left is the **rail**. Your mission has one line under *MISSIONS*.
3. The panel of the selected agent: its project, its branch, its role, who started it.
4. The bottom line says the keys of the moment.

A mission is three things:

- **A goal**, in one line: what you wrote.
- **A branch** in your project, named after the mission: `mission/links`. The agent works in a copy of
  the project, on that branch. Your own folder does not change.
- **A list of actions.** An **action** is one thing that was asked. Here there is one.

`+` on the card shows them:

![The mission links seen closer. Its goal, fix the dead links of the guide, asked by you. Its branch, mission/links, not published yet, from the project shop towards main. One action, with an agent on it, which changes guide.md now.](../../../../public/who/actions.webp)

1. The goal, and who asked for it.
2. The branch, and where its work would go: the branch `main` of the project `shop`.
3. The action. `●` means that an agent is on it.

There, `a` adds an action. The same agent takes it when it is free.

**Why a mission for a single agent?** The work has a place of its own from the first minute: a branch,
and a list. And it can grow without starting again, as the next part shows.

## The goal grows: a second agent, then a coordinator

### A second agent joins the mission

The French guide has the same dead links. You ask a second agent for it, in the same mission:

```sh
volee launch worker . links-fr \
  "Fix the same links in the French guide" \
  --mission links
```

![The whole screen with two agents. A line of advice is under the top line. In the tree, the card MISSION links says 2 working, and two cards hang under it: links and links-fr. The list on the left still has one line, links.](../../../../public/who/two.webp)

1. A line of advice. The next part explains it.
2. The card of the mission. It is no longer one agent: it counts its agents, `2 working`.
3. The first agent. It was not stopped, and it keeps its place.
4. The second agent. It has a copy of the project to itself, which starts from the branch of the
   mission.
5. The rail still has one line: the mission.

Each agent brings its work into the branch of the mission, so there is [one branch to
read](run-a-mission.md#one-branch-for-each-project) at the end.

Nobody is in charge of this mission yet. You asked for it, so you are.

### When volee proposes a coordinator

A **coordinator** is an agent in charge of one mission. It says who touches what, and reads what the
agents of the mission report. It is told not to write code.

volee proposes one only when it reads a fact. It reads the tasks and the actions, never what an agent
said:

| The fact | What the advice says |
| --- | --- |
| Two tasks name the same file or folder | *the tasks of links and links-fr both name docs/guide.md* |
| A task names the action that another agent does | *the task of links-fr names action 1, which links does* |
| Neither, and three agents work in the mission | *3 agents work in it* |

Two agents whose tasks have nothing in common get no advice.

Here both tasks name `docs/guide.md`. `!` opens the advice:

![The window of the advice, about links. Seen: 2 agents and no coordinator, the tasks of links and links-fr both name docs/guide.md. Why: a fresh coordinator above them says who touches what and reads their reports. Then the choices: y yes, n not now, a always, esc later.](../../../../public/who/advice.webp)

1. The mission it is about.
2. *Seen*: the fact.
3. *Why*: what a coordinator would bring, and what it costs. The whole sentence ends with: *It adds
   about a third to what two workers cost, a quarter from three, by what was measured on few missions.
   Nobody is stopped, and one command goes back.*
4. `y`: volee starts a coordinator above the two agents.
5. `a`: the same, and your choice is kept for this project. In this version volee still asks before
   it starts one.
6. `n`: not now. A second *not now* for the same mission ends this advice. `esc`: later.

**Who decides?** You, with `y`. You can also type `volee mission coordinate links`, and so can a lead
above the mission. An agent of the mission cannot.

**You never want this advice?** Set `coordinator_worth` to *never*. [A coordinator when a mission
grows](good-practice.md#a-coordinator-when-a-mission-grows)

### Before and after your yes

The same place of the tree, before and after:

![Before: the card MISSION links, 2 working, with the agents links and links-fr under it.](../../../../public/who/before.webp)
![After: the card at the top is now MISSION links-coordinator, at work, with the same two agents under it, at the same place.](../../../../public/who/after.webp)

1. The card of the mission. Before, no agent is behind it. After, it is the card of the coordinator,
   a new session named `links-coordinator`.
2. The first agent, at the same place.
3. The second agent, at the same place.

**What stays.** The two agents, in the same sessions: nobody is stopped or started again. Their
commits, their copies, the branch `mission/links` and the actions.

**What changes.** One more session uses your quota, the amount of work your subscription allows. The
agents now report to the coordinator. Each one is told once, at its next step, and nobody is woken.
The Journal (`J`) keeps a line of it.

**To go back:**

```sh
volee mission coordinate links --back
```

The mission is yours again. The coordinator is told that it coordinates nothing any more. Its session
stays until you end it.

**When it is not worth it.** With one agent, never: volee does not propose it. With two agents whose
tasks do not meet, you can go without. A coordinator adds about a third to the cost of two agents, and
about a quarter from three. [These figures](../project/how-we-measured.md) come from few missions.

**You know from the start that the goal is big?** `space`, `a`, `m` opens a mission with its
coordinator. [Run a mission](run-a-mission.md)

![In the tree, the selection starts on a worker in red, which waits for a permission. It goes up to the coordinator of its mission, up again to the lead, then back down to the worker.](../../../../public/films/tree.webp)
*Follow the selection: a worker, its coordinator, then the lead above them.*

## The lead

A **lead** is the session you talk to. You tell it what you want, as it comes. It opens the missions,
and tells you where things are. volee tells it when an agent under it ends a turn.

A coordinator looks after one mission. A lead looks after everything you ask, for days.

`space`, `a`, `l` starts one. [Work with a lead](work-with-a-lead.md)

![The whole screen with a lead. At the top of the tree, a card with a double frame, LEAD lead-shop. Under it, on a branch, the mission search. On the right, under the words Without a lead, the mission of links-coordinator and its two agents. Below, under On their own, a card with a dashed frame, try-cache.](../../../../public/who/lead.webp)

1. The lead, at the top, with a double frame.
2. A mission that the lead opened. It hangs under the lead.
3. *Without a lead*: the missions you opened yourself. They stay yours.
4. *On their own*: a session you started in a terminal, with no role. Its frame is dashed.

**What a lead does not do.** Two different things are written here. *volee refuses* means that volee
does not do it for the lead, whatever it asks. *It is told not to* means an instruction that the lead
reads: volee does not check that it follows it.

| What | For a lead |
| --- | --- |
| Change a file with an editing tool | volee refuses: a lead that volee starts has no such tool |
| Change a file with a command of the terminal | It is told not to |
| Give a permission to an agent | volee refuses: you answer |
| Answer a question for you | volee refuses, unless you [turn that on](work-with-a-lead.md#let-it-answer-questions-for-you) |
| Merge when the last tests failed | volee refuses. You still can |
| Merge, or close a mission, without your word | It is told not to |
| Push | It is told not to |

A session that you make a lead with `L` keeps its editing tools.

**When to have one.** You have several goals, for days. Or you spend your time telling your agents
what comes next. For three small tasks today, three agents are enough. One lead is enough for all your
projects.

**With a second lead**, the tree shows one lead at a time, and a row of tabs names them:

![The top of the tree with two leads. A row of three tabs: 1 lead-shop, where one agent waits, 2 lead-docs, at rest, 3 on their own. Under it, the card LEAD lead-shop says that one worker waits.](../../../../public/who/tabs.webp)

`]` and `[` go from one tab to the next, a digit opens that tab, and `v` lists everybody.

## Launched: what an agent started itself

An agent starts things inside its own session: a command that runs in the background, such as the
tests or a server, or a **subagent**, a helper that Claude Code runs for it. volee calls all of them
**launched**, and shows them under the card of their agent.

![The card MISSION search, at work, with the mark ▷2 on its frame. Under the card, three lines: npm test, failed, then Explore, a subagent, for less than a minute, then a command that runs, for less than a minute.](../../../../public/who/launched.webp)

1. `▷2`: two more things run, which have no line under the card.
2. `✗`: a command that failed. It stays there until the agent launches something again or ends its
   turn.
3. A subagent that runs.
4. A command that runs, and for how long.

**It is not a worker.**

| Compare | A worker | Something launched |
| --- | --- | --- |
| What it is | A session of Claude Code | A command, a subagent or a program, inside the session of an agent |
| Started by | You, a lead or a coordinator, through volee | Its agent |
| Has | A card, a copy of the project, a branch, an action | A line under the card of its agent |
| You can | Open it, write to it, read its work | Read what it writes |

volee starts none of them and stops none of them. It shows them.

`O` (`shift` and `o`) opens them for the selected agent:

![The top of the window launched by search. A list of five: npm test, failed, then three commands that run, then Explore, a subagent. Below, the command npm test in full, and its state: failed.](../../../../public/who/launched-window.webp)

1. What failed comes first.
2. Then what runs.
3. A subagent writes no output: it has a task.
4. The whole command of the one you chose, how it stands, and what it writes.

**When to look.** When a card says *failed*. Or when an agent has been *working* for long: the window
says when each command last wrote. [What it
launched](give-work.md#see-what-it-runs)

## One card, sign by sign

![The card MISSION search, with a red frame. On its frame: the sign of a mission and its name, then ▷2, then a red sign and the word permission. Inside: npm publish, then +2 −0 ↑2, then Last did: runs npm publish. Under the card, two lines of launched things.](../../../../public/who/card.webp)

1. The sign of the role, and the name. `▣` is a mission, `◆` is a lead.
2. What it launched and that has no line.
3. The state. `◉` in red: it waits for you. Here it asks for a permission.
4. What it asks, or what it does now.
5. Its changes: lines added, lines removed, and `↑2`, two commits that `main` does not have.
6. The last thing it did.
7. What it launched.

The states:

| Sign | The agent |
| --- | --- |
| `◉` red | Waits for you: a permission, a question |
| A sign that turns | Works |
| `✓` green | Has finished: there is something to read |
| `○` | Is idle |
| `✗` red | Failed |
| `◐` yellow | Would like your opinion, and goes on |

The frames:

| Frame | Who |
| --- | --- |
| Double | A lead |
| Single, with square corners | A mission |
| Light, with round corners | A worker |
| Dashed | A session on its own |

An **agent** of a mission is called a **worker** once it wrote code. [All the
signs](../reference/signs.md)

### The rail

![The rail. Under LEADS, one line: lead-shop. Under MISSIONS, two lines: links-coordinator and search. Under ON THEIR OWN, one line: try-cache. Below, the panel of the selected agent, lead-shop.](../../../../public/who/rail.webp)

1. *LEADS*: one line for each lead.
2. *MISSIONS*: one line for each mission.
3. *ON THEIR OWN*: the sessions with no role.
4. The panel of the selected agent.

The rail lists the leads, the missions and the sessions on their own. The workers of a mission are seen in the tree, under its card.

## I want to...

| I want to | Use | The key |
| --- | --- | --- |
| Do one thing, and be there | One agent, in your terminal | None: volee finds it |
| Hand out one task | One agent and its mission | `space` `a` `w` |
| Add a step to that task | One more action | `+` on the card, then `a` |
| Do a second thing at the same time, in the same mission | A second agent | `volee launch worker` with `--mission` |
| Have somebody say who touches what | A coordinator | `!` then `y`, when volee proposes it |
| Start one big goal, in one project or several | A mission with its coordinator | `space` `a` `m` |
| Stop telling each agent what comes next | A lead | `space` `a` `l` |
| Give a role to a session I already have | A link | `L` |
| See what an agent launched | The window of what it launched | `O` |
| Answer the agent that waits | Messages | `M` |
| Read what is finished | To review | `R` |

## The words

- **Agent**: a session of Claude Code that volee shows.
- **Mission**: a goal, a branch in each project it touches, and a list of actions. Any work you hand
  out is one.
- **Action**: one thing asked in a mission.
- **Branch**: the line of work of a mission in a project, `mission/` and its name. The agents of the
  mission bring their commits there.
- **Worker**: an agent that does the actions of a mission, in one project.
- **Coordinator**: the agent in charge of one mission, above its workers.
- **Lead**: the session you talk to, above the missions it opens.
- **Subagent**: a helper that Claude Code runs inside the session of an agent.
- **Launched**: what an agent started itself: commands, subagents, programs.
- **On their own**: the sessions you started in a terminal, with no role.

## Go further

- [Who does what](who-does-what.md): what is an AI, what is volee, and what only you do.
- [What a lead may do in your place](work-with-a-lead.md#what-a-lead-may-do-in-your-place).
- [Read and merge its work](read-and-merge.md), then [close the mission](tidy-up.md#close-a-mission).
- [What volee cannot prevent](../start/security.md#what-volee-cannot-prevent).
