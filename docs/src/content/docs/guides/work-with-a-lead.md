---
title: Work with a lead, from a wish to a merge
description: A day with a lead, from what you ask to what you merge, who does what at each moment, and why the work is shared between several agents.
---

A **lead** is an agent that talks with you and follows everything: it starts others for you, follows them, and
tells you where things are. It is an agent like the others, the same Claude Code session: only its role changes.
You say what you want; it hands the work out; you read and you merge. This page follows one work from its first
sentence to its end, then says who does what, why the work is shared out, and when not to.

A lead is a choice. You need none to use volee: [when not to](#when-not-to) is as much a part of this page as the
rest, and [Who is who](roles.md) shows each role on the screen.

## Start a lead

To open volee, type `volee` in a terminal, in any folder. The first time, [First
steps](../start/first-steps.md#open-volee-for-the-first-time) goes through its short screens.

volee must know your project first: a lead gets the list of the projects volee knows, and is told to look nowhere
else. You choose them the first time. To add one later: `volee repos add <its folder>`.

1. In volee, press `space`, `a`, `l`, one after the other.
2. Give it a name, and say what you would like. You can leave that empty.
3. `↵` starts it. Its conversation opens in volee: `i` to write to it.

**Nothing to ask yet?** It then begins by looking around, and changes nothing: sessions without a
role, copies already merged, finished work nobody read. It ends by asking what to do with them.

It is an agent like the others, and it uses your quota like the others.

**Its name does not suit you?** `space`, `a`, `n` gives it another one, and so does `volee rename`. Every screen then
shows the new name, and the old one still finds it. Only you rename a lead, never an agent.

**It is told not to write code, and volee does not check it.** It starts without its editing tools,
but it keeps the terminal, and a command can write a file.

<!-- PICTURE: the tree with a lead, two missions, their workers, one that waits.
     Recorded screen: shell_tests__tree_120x40. -->

## From a wish to a merge

One work, followed from its first sentence to its end. It is the same invented world as in
[Who is who](roles.md): a project named `shop`, its documentation in a second project, `shop-docs`, and a lead
named `lead-shop`.

### 1. You say what you want

Talk to the lead as you would to a person who runs a team. `↵` on its card opens its conversation, `i` lets you
write. For example:

> The links of the guides are dead, in the shop and in its documentation. Have them fixed.

You give no command, no name and no plan. When it lacks something to decide, it asks you, with choices to pick
from.

### 2. The lead chooses, writes the task and launches

Every work goes into a **mission**: a name, a goal, a branch, and the list of what there is to do. A mission is
not an agent: it has agents. The lead first looks at the missions that are open: when one already covers the subject, it asks there. Else it
opens one, in one of two shapes:

- **One agent, in one project.** The lead starts one **worker**, an agent that does one task in one project.
- **Several agents, or several projects.** The lead starts a **coordinator**, an agent that leads one mission: it
  splits the goal, gives each part to a worker, and follows them to the end.

Here your sentence names two projects from the start, so the lead opens the mission `links` with a coordinator. In
[Who is who](roles.md#the-goal-grows), the same work starts smaller, with one agent, and grows. The lead writes the goal so
that it is enough on its own: the agents under it do not see your conversation with the lead.

It is the same mission as the one you open yourself with `space`, `a`, `w` or `space`, `a`, `m`, and you can still
open one that way under your lead. The lead opens missions and starts agents without asking you first.

### 3. volee gets the place of work ready for the mission

This part is volee's. volee is a program with fixed rules, not an agent, and no AI takes part in it:

- **One branch for the mission in each project**, `mission/links` here.
- **A copy of the project to work in.** No worker that the mission starts works in your own folder. In each project,
  the first one works in the copy volee makes for the mission, right on its branch. Each other one gets a copy of
  its own, and **delivers**: it brings its commits into that branch.
- **The tools of the project**, if you agreed to it: in a new copy, volee can run the commands that install what
  the project needs, before the agent starts. It runs exactly the commands you said yes to, and nothing you did not
  see. [Prepare the copies](../reference/commands.md#prepare-the-copies)

The coordinator then gives each worker its part, and says which files are its own and which are another's. Here
`links-shop` works in `shop`, and `links-docs` in `shop-docs`.

![The tree once the mission is launched. At the top, the card LEAD lead-shop, idle, missions 1, workers 2. Under it, the card MISSION links, working, for shop and shop-docs. Under the mission, two cards: links-docs and links-shop, both working.](../../../../public/lead/tree.webp)

1. The lead, `lead-shop`. It is `idle`: the others work.
2. The mission `links`, with its two projects.
3. Its coordinator: the session behind that same card. The card has the name of the mission.
4. The worker `links-shop`, in `shop`.
5. The worker `links-docs`, in `shop-docs`.

The agents of these screens are played: no AI model ran. The screens are those of volee 0.34.0.

### 4. The workers work, and their questions go up

Each worker knows its task and nothing else. It writes, tests what it touches, commits, and ends with a short
report: what it did, what it checked, what it did not.

- **A technical question** is a message between agents. It goes to the agent above, which answers it: here, the
  coordinator. In a mission without a coordinator, that is the lead that started the worker. When you started it
  yourself and no agent is above it, it asks you.
- **A report** goes to the agent above: from a worker to the coordinator, from the coordinator to the lead. volee
  carries it, and wakes the one above if it rests.
- **A permission**, such as running a command, comes to you. No agent ever allows a command for another, a lead
  included.
- **A question for you** is about what only you can decide. It comes with choices, and volee holds it until it is
  answered: by you, or by the lead above that agent if you [turned that on](#let-it-answer-questions-for-you). A
  coordinator never answers it.

![The same tree, with the whole screen around it. The card of links-docs is red: permission, npm publish. The top line says 1 waits for you, links-docs. The card of lead-shop says 1 worker waits.](../../../../public/lead/permission.webp)

1. The card of `links-docs` is red: it asks for a permission, to run `npm publish`.
2. The top line counts who waits for you, and names it.
3. `lead-shop` only shows that one of its workers waits. It is not the one that is asked.

`M` opens the request:

![Messages, on the request of links-docs: it asks you a permission. It wants to run the command npm publish. A line in red says that a published version cannot be replaced. Then the choices: allow this time only, deny, answer it in its own terminal.](../../../../public/lead/permission-asked.webp)

1. Who asks, and what: a permission.
2. The command.
3. Your answer, for this time only.

### 5. The lead follows, and brings you what is yours

The lead does not read every line the workers write. It reads their reports, a few lines each, and so it can hold
the whole of your work in mind. It answers what it may, gives the next step, and tells you what was done and what
it proposes. What only you can decide reaches you as a question, with choices.

Meanwhile you can talk to it about something else: it is not the one that codes.

![Messages, on a question of links-shop: the guide links to a page that no longer exists, what do I do with that link? The choices: remove the link, point it to the new page, answer it in its own terminal, or answer in your own words.](../../../../public/lead/question.webp)

1. The question of `links-shop`, held for you.
2. Its choices. `i` answers in your own words.

If you [turned that on](#let-it-answer-questions-for-you), the lead may answer this one in your place. This screen
does not show it: here the question waits for you.

### 6. You read, you leave a remark, you merge

However many agents worked, a mission makes one branch in each project. Here there are two changes to read: one in
`shop`, one in `shop-docs`. To review (`R`) shows them one after the other, in the order of the mission: the second
comes once the first is merged. You [read each one](read-and-merge.md), you write a remark on a line if something is
wrong, and you merge.

Or you tell the lead to: "merge the links mission". It merges only when you ask, and volee refuses its merge when
the last tests failed.

![To review, with one finished work: links, mission, shop. It has finished. The choices: read the result, keep it for later, seen: put it away.](../../../../public/lead/review.webp)

1. The work to read, and its project: `shop`. The one of `shop-docs` comes after it.
2. `Read the result` opens the change:

![The review of links, mission/links into main, 1 commit. On the left, the files to read: guide.md. On the right, its change, one line added.](../../../../public/lead/review-changes.webp)

1. What is left to read. On the same line, the keys for the explanation, for the AI review and to end the review.
2. The change, file by file.

### 7. The lead proposes to close

When everything is merged, the lead asks you whether to close the mission. On your yes, volee closes it, and says
first what stops, what goes and what stays. [Tidy up](tidy-up.md) Nothing closes without your yes, unless you chose in
the settings that volee closes finished missions.

![Messages, on a question of lead-shop: the mission links is finished, close it? The choices: close the mission, keep it open, answer it in its own terminal, or answer in your own words.](../../../../public/lead/close.webp)

1. The question of the lead, held for you. Its words are an example: a real lead writes its own.
2. Its two choices.

What such a day looks like on screen, with one agent: [the film of one work, from its sentence to its merge](../start/first-steps.md#the-whole-way-in-one-film).

## Who does what

The rows are the moments of a work. The mission itself does nothing: it is a goal, a branch and a list. "volee" is
the program: what it does, no AI does.

volee has no column of its own. Before a worker starts, it is volee that makes the branch of the mission and the
copies, and runs the commands you agreed to.

| Moment | You | The lead (an agent) | The coordinator of the mission (an agent) | The workers (agents) |
| --- | --- | --- | --- | --- |
| Decide the goal | You say it, in your words | Asks what it lacks, and writes a goal that is enough on its own | Splits it into parts, one for each worker | Get one part each |
| Prepare the place of work | You agree once to the commands that prepare a copy | Nothing | Says which files are whose | Start in a copy that is ready |
| Write code | If you like | No: it is told not to, and starts without its editing tools | No: it is told not to | Yes |
| Test | If you like | No | Checks the work when a report comes | Test what they touch, then run all the tests once all is committed. volee reads the result |
| Follow | The tree shows who works for whom | Reads the reports of its missions | Reads the reports of its workers. volee carries every report | End each turn with a report |
| Answer a question held for you | Yes, always | Only if you turned it on, and only for agents under it | Never | Ask it |
| Answer a technical question, sent by message | When no agent is above the one that asks | For the agents it started itself | For its workers. It also decides when two of them want the same file | Ask it |
| Allow a command | Only you | Never | Never | Never |
| Read the work | Yes | From the reports | Checks it. [An AI review](ai-review.md) if you ask for one | No |
| Merge | Yes | Only when you ask. volee refuses when the last tests failed | Never | Deliver: bring their commits into the branch of the mission, never into your main branch |
| Close the mission | Yes | Only on your yes | Never, even when another agent asks | Never |

Three kinds of lines are in this table, and they are not equally strong:

- **What volee does or refuses** holds whatever an agent wants: the branch, the copies, who may answer a question,
  the refused merge.
- **What an agent is told** is an instruction that volee writes at its start: not to code, to ask before it
  merges. An agent usually follows it, and volee does not check it.
- **What only you do**: allow a command, and say yes to what can be lost.

[What a lead may do in your place](#what-a-lead-may-do-in-your-place) gives each right, one by one.
[Who does what](who-does-what.md) says the same for volee and your agents without a lead.

## Why separate the work

### What a context is

An agent keeps in mind everything it read and did since its conversation began: your words, the files it opened,
the output of each command. That is its **context**. Three things are true of it:

- **It fills.** It has a size, and a long work reaches it.
- **It is sent again at each turn.** The whole conversation goes back to the model every time the agent acts, so
  the price of a turn follows the size of the conversation.
- **A long one is summed up.** Claude Code compacts a conversation by itself before its context is full: what
  was said an hour ago is then a summary, not the words.

Claude Code says the first two of its own sessions, in [what they cost](https://code.claude.com/docs/en/costs).
Read more in its [best practices](https://code.claude.com/docs/en/best-practices).

### One agent that holds everything, or the same work shared out

| What | One agent does it all | The work is shared out |
| --- | --- | --- |
| What a worker holds | Your wish, both projects, every file read, every test run, every dead end | Its task in one project |
| What the coordinator holds | | The mission: the parts, who has which, what is delivered |
| What the lead holds | | The whole of your work, from reports of a few lines |
| What you talk to | An agent in the middle of its work | A lead that is not coding |

### What it brings

- **Clear heads.** Each agent holds only what its task needs.
- **Work side by side.** Two workers go on at the same time, each in its copy.
- **A mistake stays where it was made.** It is in one copy, on one branch, and your own files do not move.
- **Somebody reads the work who did not write it.** The coordinator checks what a worker reports, before you do.
- **A lead free to answer you** while the others work.

### What it costs

As true as the rest:

- **More sessions on your quota.** A lead, a coordinator and two workers are four conversations, not one.
- **The time of handing over.** Each task must be written so that it is enough on its own, and each report read.
  A message that wakes an agent at rest has a price too:
  [How we measured](../project/how-we-measured.md) gives what was counted, on one
  machine.
- **A task that is misunderstood** is done wrong in good faith: the worker saw only its task.

No figure here says that sharing out costs less or more than one agent: that comparison is not made.

## When not to

- **A small task.** One sentence, one file, ten minutes: one agent is better. Handing it over would take longer
  than doing it.
- **A work you want to follow line by line.** Talk to the agent that does it.
- **A day with one thing to do.** A lead is useful when there is more to follow than you can.
- **A tight quota.** Each agent more is a conversation more.

One agent without a lead stays a full way to use volee, and many days need nothing else. So does
[one mission, without a lead](run-a-mission.md#one-mission-without-a-lead):
[give work to an agent](give-work.md), or start your agents as you do today and let volee show who waits.
[Your way of working](your-way.md)

## Follow without reading everything

The tree shows who works for whom. The lead is on top of a trunk. Each mission is a branch on one side of it, and
keeps that side. Each agent is a card that keeps its place, whatever the agent does. Under a card, what the agent
runs.

When room is short, the cards get shorter together, and the least useful line goes first: the curve, then the
model. Then the missions that rest become one card each. Only then does the tree scroll, and its frame counts the
agents out of sight, in red when one of them waits for you.

- **Red** still means you. A permission, and by default a question, comes to you, whoever the
  agent works for. Messages gathers them all: [answer there, or in the conversation](answer-an-agent.md).
- **One case goes to the lead first**: an agent that ends its turn on a question in its own words, such as
  "shall I go on?", without really asking it. The agent in charge of it has five minutes to answer. After
  that, the question waits for you.
- **The lead hears the rest.** When an agent under it ends, fails or asks, volee tells the lead,
  and wakes it if it rests. To keep the reports for its next turn, change *reports* in the
  settings (`,`). An agent that a usage limit stopped makes one report, and wakes nobody: waking the lead
  would spend what is left.
- `+` goes closer to what you selected, one step at a time: a mission, then one agent and its last actions.

`M` (`shift` and `m`), then `tab`, shows what the agents wrote to one another. You do not have to read it.

**With two leads or more**, the tree shows one lead at a time. A row of tabs names each one, with what matters most
under it: who waits, finished work, how many work. `]` and `[` go from one to the next, and a digit goes straight
to one. `v` lists everybody.

![A second lead, night, has just been started. A row of tabs is above the tree: lead, night, on their own. The tree shows night alone. The left bracket key shows the first lead with its missions, the right bracket comes back to night, and the right bracket once more shows the agents on their own.](../../../../public/films/lead-tabs.webp)
*One lead at a time. Each tab says who waits under it.*

**A lead that lasts for days grows heavy.** Its conversation gets long, and each turn costs more. volee can start [a
fresh conversation for it](good-practice.md#a-lead-that-has-grown-heavy), with its notes, if you choose so.

## What a lead may do in your place

| Who may | You | A lead | Any other agent |
| --- | --- | --- | --- |
| Allow a command | Yes | No | No |
| Answer a question held for you, asked by another agent | Yes | Only if you turn it on, and only for agents under it | No |
| Give an [opinion](answer-an-agent.md#give-your-opinion), when an agent shows something and goes on without waiting | Yes | No | No |
| Merge | Yes | Work under it, on the condition below | No |
| Change an agent's model or effort | Yes | Agents under it | No |
| Change what an agent may do without asking | Yes | No | No |
| End an agent whose work is delivered, and put its copy away | Yes | One under it | Only the coordinator of its mission |
| Close a mission | Yes | One under it, or one with no running lead above it | No |
| Start an agent | Yes | Yes | **Yes** |
| Start a lead | Yes | Yes | No |

**A question held for you is not a message.** Agents also write to one another, and answer: a coordinator answers the
technical questions of its workers. [The two, side by side](#4-the-workers-work-and-their-questions-go-up)

**volee refuses a lead's merge** when the last tests failed, or while the checks of the pull request fail,
still run or cannot be read. When volee sees no check at all, the lead may merge. Right after a push, volee waits
two minutes before it says that a project has none.

**A lead is told to merge, or to close, only when you ask it to.** volee does not check
that you did, so a lead could merge without being asked. It writes down who merged.

**Any agent can start another one**, and that spends your quota. No setting prevents it
today. A lead is told not to go over three at once without your yes; volee does not check it.

You are not held to the lead's rules: volee lets you merge when tests failed, and shows you that
they did. It does not show you the [checks of your code host](../reference/code-hosts.md). One rule holds for
both of you: a project on a code host is merged [through an open pull
request](read-and-merge.md#merge).

## Let it answer questions for you

Off at first. `,` opens the settings: *the lead answers for me*. volee asks for your `y`.

**Its yes then counts as yours**, even when an agent asks whether it may push, or publish or install a version of your
project. It never answers a permission. You can still answer first. When the lead says nothing for two minutes, the
question calls you. These two minutes are for a question held for you, asked with its choices. The five minutes
[above](#follow-without-reading-everything) are for a question that an agent only left in its text.

While it is on, the top line says `the lead answers for you`, with the key that takes it back. Claude Code may
still ask you before a merge: the settings say so, and so does `volee doctor`.

It is told to leave you any question about losing something, such as a deletion. volee cannot
check that either: a question is free text.

For one agent only, select it and press `S` (`shift` and `s`): *the lead answers*, yes or no.

## Put your own sessions under it

You already have agents at work? The lead can take them over. They stay where they are, in the same
conversation.

1. Select the agent, and press `L` (`shift` and `l`).
2. Choose its place: a worker of this lead (an agent that does one work for it), a new mission under it, or a worker of one of its
   missions.
3. `↵`.

From then on, volee tells the lead when that agent finishes, fails or asks something, and the lead can
give it the next action.

Nothing is typed into the agent. It learns its new place in one sentence, at its next turn. To tell
it now, press `t` in the same window.

The window has two more choices: *make it a lead*, for a session you want to talk to, and *on its
own*, which takes the role away. A session you make a lead keeps its editing tools.

<details><summary>End a lead</summary>

Select it, then `space`, `a`, `k` and `y`, like any agent. Its missions stay, and so do their agents. Start another lead
when you like, and link them to it with `L`.

</details>

## Next

[Tidy up](tidy-up.md) once a mission is over.
