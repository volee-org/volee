---
title: "Lead, mission, worker: who is who"
description: Every role is an agent. Who is above whom, how a mission is born and grows, in one project or several, and what each sign on the screen means.
---

Lead, coordinator, worker: each one is an **agent**, the same Claude Code session. Only its role
changes: what it is asked to do.

| Its role | What this agent does | What volee refuses it | What it is only told |
| --- | --- | --- | --- |
| **Lead** | Talks with you and follows everything | The tools that edit a file, when volee starts it | Not to change a file by a command. Not to merge, close or push without your word |
| **Coordinator** | Leads one mission | The same tools, when volee starts it | To say who touches what. Never to close its mission |
| **Worker** | Does one task in one project | Nothing in its tools: your permissions apply | To keep to its files, and to bring its work into the branch of its mission |
| **On its own** | What you asked it in its terminal | Nothing | Nothing: volee wrote it no instruction |

*volee refuses* means that volee does not do it, whatever the agent asks. *It is only told* means an
instruction that the agent reads: volee does not check that it follows it. No agent can give a
permission to another: you answer.

What is not an agent:

- **You.**
- **A mission**: a goal, a branch and a list of actions. It has agents.
- **volee**: a program, with no AI in it. It shows your Claude Code agents on one screen, and can
  start some for you.
- **A subagent**: a helper inside the session of an agent. A command that an agent launched is not an
  agent either.

## Who is above whom

You open volee by typing `volee` in a terminal: [the first steps](../start/first-steps.md) tell it.
This is what it then holds together:

<!-- PICTURE: lead-missions -->

- You talk to a lead.
- The lead opens missions.
- A mission has one agent, or several.

On the screen each agent is a **card**, a small frame with its name. The cards hang under each other:
that is the **tree**.

**A mission is born in two ways.**

- You tell your lead what you want, in your own words, and the lead opens the mission. Once you have
  a lead, it is the usual way.
- You open it yourself: `space`, `a`, `w` for one agent, `space`, `a`, `m` for a mission with its
  coordinator.

Both give the same mission.

**A lead is a choice.** One mission with no lead is a full way to use volee: you are the one above it.
[Run a mission](run-a-mission.md) tells that way from start to end, and
[work with a lead](work-with-a-lead.md) tells a day with one.

Nothing here is a step to climb. One agent is often enough: [your way of working](your-way.md) comes
first.

This page follows one invented piece of work while it grows. Each picture is a real screen of volee
0.34.0. Its agents are played: no AI model ran, and their names are invented. A number on a picture is
a line under it. After the first one, a picture is a part of the screen: select it to open the whole
screen.

## The lead

A **lead** is an agent that talks with you and follows everything. You tell it what you want, as it comes. It opens the
missions, and tells you where things are. volee tells it when an agent under it ends a turn.

`space`, `a`, `l` starts one. [Work with a lead](work-with-a-lead.md)

**What a lead does not do.**

| What | For a lead |
| --- | --- |
| Change a file with an editing tool | volee refuses: a lead that volee starts has no such tool |
| Change a file with a command of the terminal | It is told not to |
| Give a permission to an agent | volee refuses: you answer |
| Answer a question for you | volee refuses, unless you [turn that on](work-with-a-lead.md) |
| Merge when the last tests failed | volee refuses. You still can |
| Merge, or close a mission, without your word | It is told not to |
| Push | It is told not to |

A session that you make a lead with `L` keeps its editing tools.

**What a lead does by itself.** It opens a mission, adds an agent to a mission under it, and gives a
mission under it a coordinator. It is told never to have more than three agents at once without your
yes.

**When to have one.** You have several goals, for days. Or you spend your time telling your agents
what comes next. For three small tasks today, three agents are enough. One lead is enough for all your
projects.

## One agent, one task: a mission

Your project is named `shop`. You tell your lead, `lead-shop`:

> The links of the guide are dead. Have them fixed.

The lead opens a mission. It runs this command in its own session:

```sh
volee launch worker shop links "Fix the dead links of the guide in docs/guide.md."
```

`shop` is the project, `links` is the name of the agent, and of the mission it opens. The command is
named `launch worker` whatever the count of agents. An agent that is alone in its mission is shown as
its mission.

Without a lead, you do the same: `space`, `a`, `w`, write the sentence, then `↵`. Or you type that
command in a terminal. [Give work to an agent](give-work.md)

![The whole screen of volee. In the middle, the tree: a card with a double frame, LEAD lead-shop, and under it, on a branch, one card named MISSION links, at work: fix the dead links of the guide. On the left, a list with lead-shop under LEADS and links under MISSIONS, then a panel about the selected agent.](../../../../public/who/one.webp)

1. The lead. Its card says `missions 1  workers 0`: an agent that is alone in its mission is counted
   as the mission, not as a worker.
2. The card of the mission. With one agent, the agent and its mission are one card. It hangs under
   the lead that opened it.
3. The list on the left is the **rail**. Your mission has one line under *MISSIONS*.
4. The panel of the selected agent: its project, its branch, its role. `ctx ?`: volee does not know
   yet how full its memory is. *not committed*: it has changes that no commit holds.
5. The bottom line says the keys of the moment. `J` opens the Journal, the list of what happened.

`○ idle` on the lead: it is there, with nothing to do.

A mission is three things:

- **A goal**, in one line: what you wrote.
- **A branch** in your project, named after the mission: `mission/links`. The agent works in a copy of
  the project that volee makes for the mission, right on that branch. Your own folder does not change.
- **A list of actions.** An **action** is one thing that was asked. Here there is one.

`+` on the card shows them:

![The mission links seen closer. Its goal: fix the dead links of the guide. Its branch, mission/links, not published yet. One action, with an agent on it, which changes guide.md now.](../../../../public/who/actions.webp)

1. The goal.
2. The branch of the mission. *Not published yet*: its work is not in `main` yet.
3. The action. `●` means that an agent is on it.

There, `a` adds an action. The same agent takes it when it is free.

**Why a mission for a single agent?** The work has a place of its own from the first minute: a branch,
and a list. And it can grow without starting again, as the next part shows.

## The goal grows

A mission grows in three steps. These three drawings are ours, not screens. Each agent has a round
frame, and the mission a square one.

```text
1. One agent. The mission and its agent share one card.

   ┌─ MISSION links ────────────────┐
   │ the agent links                │
   └────────────────────────────────┘

2. A second agent. The top card is the mission alone.
   The first agent goes one step down, with a card of its own.

   ┌─ MISSION links ────────────────┐
   │ no agent behind this card      │
   └────────────────────────────────┘
      ├── ╭─ links ────────╮   agent: the first one, the same session
      │   ╰────────────────╯
      └── ╭─ links-docs ───╮   agent: the second one
          ╰────────────────╯

3. A coordinator. A new agent holds the top card.

   ┌─ MISSION links-coordinator ────┐
   │ the agent links-coordinator    │
   └────────────────────────────────┘
      ├── ╭─ links ────────╮   agent
      │   ╰────────────────╯
      └── ╭─ links-docs ───╮   agent
          ╰────────────────╯
```

In words: with one agent, one card is both the mission and its agent. With a second agent, the
mission has a card of its own at the top, and each agent has a card under it. With a coordinator, the
top card is the card of that new agent.

Three things confuse at first:

- The mission and its first agent have the same name, `links`.
- It is the same mission from start to end: the same goal, the same branches, the same actions.
- The first agent is neither stopped nor started again. Only its card moves.

### A second agent, in a second project

A mission can work in several projects. The documentation of the shop is another project,
`shop-docs`, and its links are dead too. The lead adds an agent to the same mission:

```sh
volee launch worker shop-docs links-docs \
  "Fix the dead links of the documentation." \
  --mission links
```

- The lead runs it in its session. You can type it in any terminal.
- `shop-docs` is the project: a name that volee knows, or a folder. `.` is the folder you are in.
- `links-docs` is the name of the new agent.
- `--mission links` puts it in the mission. Without it, a new mission opens.

From the screen, `space`, `a`, `w` opens the launch window. One of its lines is named *under*: there
you choose the mission that the new agent joins. Only a mission that has a coordinator is in that
list. For a mission with no coordinator, use the command.

![The mission links with two agents. At the top, the card MISSION links, 2 working, which names two projects: shop, shop-docs. Under it, two cards: links, which changes guide.md, and links-docs, in shop-docs.](../../../../public/who/projects.webp)

1. The card of the mission. It is no longer one agent: it counts its agents, `2 working`, and its
   actions that are being done, `2 doing`.
2. The projects of the mission.
3. The first agent. It was not stopped, and it keeps its place in the project.
4. The second agent, in the other project.

```text
                  MISSION links: one goal
           ┌────────────────┴────────────────┐
     project shop                     project shop-docs
     branch mission/links             branch mission/links
     ╭─ links ─────────╮              ╭─ links-docs ────╮
     ╰─────────────────╯              ╰─────────────────╯
     one merge into main              one merge into main
```

In words: one goal, and in each project one branch `mission/links`, its agents, and its own merge.

- An agent works in one project.
- Each project has its own branch, named after the mission.
- In a project, the first agent works in the copy of the mission, right on that branch. Each other
  agent of the same project gets a copy of its own, and brings its work into that branch.
- You read and merge each project on its own, in *To review* (`R`). With a coordinator, they come one
  after the other, in the order of the mission. Nothing merges them all at once.
- [One branch for each project](run-a-mission.md#one-branch-for-each-project)

The rail still has one line: the mission. No agent leads this mission yet: whoever asked for it
is in charge of it, the lead here, or you.

### When volee proposes a coordinator

A **coordinator** is an agent that leads one mission. It says who touches what, and reads what the
agents of the mission report. It is told not to write code.

Here the work starts small and grows. A wish that names several projects from the start gets a
coordinator at once: [work with a lead](work-with-a-lead.md) tells that day.

volee proposes one only when it reads a fact. It reads the tasks and the actions, never what an agent
said:

| The fact | What the advice says |
| --- | --- |
| Two tasks name the same file or folder | *the tasks of links and links-fr both name docs/guide.md* |
| A task names the action that another agent does | *the task of links-fr names action 1, which links does* |
| Neither, and three agents work in the mission | *3 agents work in it* |

Two agents whose tasks have nothing in common get no advice: the two above got none.

The French guide has the same dead links. The lead adds a third agent, `links-fr`, and its task names
`docs/guide.md`, which the first task names too:

![The top of the screen with three agents. Under the top line, a line of advice that ends with: both name docs/guide.md, a fresh coordinator, ! answers. Below, the card LEAD lead-shop says missions 1, workers 3.](../../../../public/who/two.webp)

1. A line of advice. `!` opens it.
2. The lead now counts one mission and three workers: the agents of a mission that has several.

![The window of the advice, about links. Seen: 3 agents and no coordinator, the tasks of links and links-fr both name docs/guide.md. Why: a fresh coordinator above them says who touches what and reads their reports. Then the choices: y yes, n not now, a always, esc later.](../../../../public/who/advice.webp)

1. The mission it is about.
2. *Seen*: the fact.
3. *Why*: what a coordinator would bring, and what it costs. The whole sentence ends with: *It adds
   about a third to what two workers cost, a quarter from three, by what was measured on few missions.
   Nobody is stopped, and one command goes back.*
4. `y`: volee starts a coordinator above the agents, now.
5. `a`: the same as `y`, now, and your choice is kept, here for this mission. In 0.34.0 it does no
   more: for another mission, volee still asks before it starts a coordinator.
6. `n`: not now. A second *not now* for the same mission ends this advice. `esc`: later.

**Who decides?** You, with `y`: only you answer the advice. A lead above the mission can give it a
coordinator too, with `volee mission coordinate links`, and so can you. An agent of the mission
cannot.

**You never want this advice?** Press `,` then `tab`, go to the line *a coordinator when needed*, and
choose *never*. Or type `volee practice set never --only coordinator_worth`. [A coordinator when a
mission grows](good-practice.md#a-coordinator-when-a-mission-grows)

### Before and after your yes

The same place of the tree, before and after:

![Before: the card MISSION links, 3 working, with the agents links, links-docs and links-fr under it.](../../../../public/who/before.webp)
![After: the card at the top is now MISSION links-coordinator, at work, with the same three agents under it, at the same place.](../../../../public/who/after.webp)

1. The card of the mission. Before, no agent is behind it. After, it is the card of the coordinator,
   a new agent named `links-coordinator`.
2. The first agent, at the same place.
3. The second agent, at the same place.
4. The third agent, at the same place.

**Is the mission renamed?** No. A card shows the name of the agent behind it, and so does the rail:
`links-coordinator`. The mission is still `links`, and the commands take that name.

**What stays.** The three agents, in the same sessions: nobody is stopped or started again. Their
commits, their copies, the branches `mission/links` and the actions.

**What changes.** One more session uses your quota, the amount of work your subscription allows. The
agents now report to the coordinator. Each one is told once, at its next step, and nobody is woken.
The Journal (`J`) keeps a line of it.

`+` on the card of the coordinator shows the same mission:

![The mission links seen closer, after the yes. Two lines for its branches: mission/links for shop into main, and mission/links for shop-docs into main, both not published yet. Then its three actions, each with an agent on it.](../../../../public/who/branches.webp)

1. The branch of the mission in `shop`.
2. The branch of the mission in `shop-docs`.

**To go back:**

```sh
volee mission coordinate links --back
```

The mission is again under whoever asked for it. The coordinator is told that it coordinates nothing
any more. Its session stays until you end it.

**When it is not worth it.** With one agent, never: volee does not propose it. With two agents whose
tasks do not meet, you can go without. A coordinator adds about a third to the cost of two agents, and
about a quarter from three. [These figures](../project/how-we-measured.md) come from few missions.

**You know from the start that the goal is big?** Tell your lead so. Or `space`, `a`, `m` opens a
mission with its coordinator: you tick its projects there. [Run a mission](run-a-mission.md)

## One lead, several missions

A coordinator looks after one mission. A lead looks after everything you ask, for days. Here the lead
opened two more missions, and you opened one yourself:

![The tree with one lead and three missions under it. At the top, a card with a double frame, LEAD lead-shop: missions 3, workers 3. Under it, on the left, the missions search and refunds, one agent each. On the right, the mission of links-coordinator and its three agents. Below on the left, under the words Without a lead, the mission stock, then under On their own, a card with a dashed frame, try-cache.](../../../../public/who/tree.webp)

1. The lead. `missions 3  workers 3`: three missions under it, and the three agents of the one that
   has several.
2. A mission with one agent.
3. Another one.
4. The mission that has a coordinator and three agents, in two projects.
5. *Without a lead*: a mission you opened yourself. It stays yours.
6. *On their own*: a session you started in a terminal, with no role. Its frame is dashed.

At the top, `all 9` counts every card of the tree.

### The rail

![The rail. Under LEADS, one line: lead-shop. Under MISSIONS, four lines: links-coordinator, refunds, search and stock. Under ON THEIR OWN, one line: try-cache. Below, the panel of the selected agent, lead-shop.](../../../../public/who/rail.webp)

1. *LEADS*: one line for each lead.
2. *MISSIONS*: one line for each mission.
3. *ON THEIR OWN*: the sessions with no role.
4. The panel of the selected agent. *where a terminal*: its session runs in a terminal, not in the
   background.

The rail lists the leads, the missions and the sessions on their own. The agents of a mission are seen
in the tree, under its card.

### With a second lead

The tree shows one lead at a time, and a row of tabs names them:

![The top of the tree with two leads. A row of three tabs: 1 lead-shop, where one agent waits, search, 2 lead-docs, at rest, 3 on their own, two at work.](../../../../public/who/tabs.webp)

`]` and `[` go from one tab to the next, a digit opens that tab, and `v` lists everybody.

## Launched: what an agent started itself

An agent starts things inside its own session: a command that runs in the background, such as the
tests or a server, or a **subagent**, a helper that Claude Code runs for it. volee calls all of them
**launched**, and shows them under the card of their agent.

![The card MISSION search, at work, with the mark ▷4 on its frame. Under the card, one line: npm test, failed.](../../../../public/who/launched.webp)

1. `▷4`: four launched things run, which have no line under the card.
2. `✗`: a command that failed. It stays there until the agent launches something again or ends its
   turn.

**It is not a worker.**

| Compare | A worker | Something launched |
| --- | --- | --- |
| What it is | A session of Claude Code | A command, a subagent or a program, inside the session of an agent |
| Started by | You, a lead or a coordinator, through volee | Its agent |
| Has | A card, a copy of the project, a branch, an action | A line under the card of its agent |
| You can | Open it, write to it, read its work | Read what it writes |

volee starts none of them and stops none of them. It shows them.

`O` (`shift` and `o`) opens them for the selected agent:

![The top left of the window launched by search. A list of five: npm test, failed, then three commands that run, then Explore, a subagent. Below, the command npm test in full, and its state: failed.](../../../../public/who/launched-window.webp)

1. What failed comes first.
2. Then what runs.
3. A subagent writes no output: it has a task.
4. The whole command of the one you chose, and how it stands. Under it comes what the command writes.
   Here, *Nothing said where it writes*: Claude Code did not say where this command writes, so volee
   cannot show it.

**When to look.** When a card says *failed*. Or when an agent has been *working* for long: the window
says when each command last wrote. [What it
launched](give-work.md#see-what-it-runs)

## One card, sign by sign

![The card MISSION search, with a red frame. On its frame: the sign of a mission and its name, then ▷3, then a red sign and the word permission. Inside: npm publish, then +2 −0 ↑2. Under the card, one line: Explore, for less than a minute.](../../../../public/who/card.webp)

1. The sign of the role, and the name. `▣` is a mission, `◆` is a lead.
2. `▷3`: three launched things run, which have no line.
3. The state. `◉` in red: it waits for you. Here it asks for a permission.
4. What it asks: the command waits for your answer, it did not run.
5. Its changes: lines added, lines removed, and `↑2`, two commits that `main` does not have.
6. A subagent it launched.

The states:

| Sign | The agent |
| --- | --- |
| `◉` red | Waits for you: a permission, a question |
| A sign that turns | Works |
| `✓` green | Has finished: there is something to read |
| `○` | Is idle: it is there, with nothing to do |
| `✗` red | Failed |
| `◐` yellow | Would like your opinion, and goes on |

The signs of what it launched: `◇` a subagent, `▷` a command. While it runs, the sign blinks between
hollow and filled, `◇` `◆` or `▷` `▶`: both are the same thing. `✗`: it failed. The `◆` before *LEAD*
is another sign, the one of the lead.

The frames:

| Frame | Who |
| --- | --- |
| Double | A lead |
| Single, with square corners | A mission |
| Light, with round corners | A worker |
| Dashed | A session on its own |

In the panel, the line *role* of an agent of a mission says *agent* until it changed a file, then
*worker*: it is the same agent. [All the signs](../reference/signs.md)

## I want to...

| I want to | Use | Tell your lead, or the key |
| --- | --- | --- |
| Do one thing, and be there | One agent, in your terminal | None: volee finds it |
| Hand out one task | One agent and its mission | "Have the links fixed", or `space` `a` `w` |
| Add a step to that task | One more action | "Add this to links", or `+` on the card, then `a` |
| Do a second thing at the same time, in the same mission | A second agent | "Put a second agent on it", or `volee launch worker` with `--mission` |
| Work in a second project for the same goal | One more agent, in that project | "The documentation too", or `volee launch worker` with `--mission` |
| Have somebody say who touches what | A coordinator | `!` then `y`, when volee proposes it. Or "Give links a coordinator" |
| Start one big goal, in one project or several | A mission with its coordinator | "It is a big one, in both projects", or `space` `a` `m` |
| Stop telling each agent what comes next | A lead | `space` `a` `l` |
| Give a role to a session I already have | A link: `L` opens the window *link*, which puts a session under a lead or in a mission, or takes it out | `L` |
| See what an agent launched | The window of what it launched | `O` |
| Answer the agent that waits | Messages | `M` |
| Read what is finished | To review | `R` |

## The words

- **Agent**: a session of Claude Code that volee shows. A lead, a coordinator and a worker are agents.
- **Worker**: an agent that does one task in one project.
- **Coordinator**: an agent that leads one mission, above its workers.
- **Lead**: an agent that talks with you and follows everything, above the missions it opens.
- **On their own**: the agents you started in a terminal, with no role.
- **Mission**: a goal, a branch in each project it touches, and a list of actions. Any work you hand
  out is one.
- **Action**: one thing asked in a mission.
- **Branch**: the line of work of a mission in a project, `mission/` and its name. The agents of the
  mission bring their commits there.
- **Card**: the frame of an agent on the screen.
- **Tree**: the cards, each one under the one above it.
- **Rail**: the list on the left.
- **Subagent**: a helper that Claude Code runs inside the session of an agent.
- **Launched**: what an agent started itself: commands, subagents, programs.

## Go further

- [Who does what](who-does-what.md): what is an AI, what is volee, and what only you do.
- [Work with a lead](work-with-a-lead.md): a day with one, and what it may do in your place.
- [Read and merge its work](read-and-merge.md), then [close the mission](tidy-up.md#close-a-mission).
- [What volee cannot prevent](../start/security.md#what-volee-cannot-prevent).
