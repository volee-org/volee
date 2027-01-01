---
title: Work with a lead
description: Let one agent hand out the work to others, and know what it may do in your place.
---

A **lead** is an agent that starts others for you, follows them, and tells you where things are. You
need none to use volee: [Who is who](roles.md) says when it helps, and when a single agent is enough.

## Start a lead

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

## Ask it for something

Talk to it as you would to a person who runs a team:

> The refund total is wrong on the order page, and three links are dead in the guide. Have both
> fixed.

For each thing it opens a **mission**: a goal, and the agent that works on it. When the goal is
large, it puts a **coordinator** in charge, an agent that shares the goal between several others. Things that do not depend on each other are done at the same time.

It is the same mission as the one you open yourself with `space`, `a`, `w` or `space`, `a`, `m`, and you can still
open one that way under your lead. The lead opens missions and starts agents without asking you. It merges a work,
and closes a mission, only when you ask it to.

`↵` then `i` brings you back to it at any time. `w` writes to it without opening its conversation.

You can open the agents under it in the same way, and talk to them yourself. If you change what one
of them does, tell the lead too.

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
  "shall I go on?", without really asking it. The agent in charge of it has five minutes to answer. After that,
  it waits for you.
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

## Take the result

One mission makes one branch in each project, however many agents worked on it. You read it once
everybody has finished, and you [merge it](read-and-merge.md).

Or you tell the lead to: "merge the refunds mission", then "close it".

## What a lead may do in your place

| Who may | You | A lead | Any other agent |
| --- | --- | --- | --- |
| Allow a command | Yes | No | No |
| Answer another agent's question | Yes | Only if you turn it on, and only for agents under it | No |
| Give an opinion | Yes | No | No |
| Merge | Yes | Work under it, on the condition below | No |
| Change an agent's model or effort | Yes | Agents under it | No |
| Change what an agent may do without asking | Yes | No | No |
| End an agent whose work is delivered, and put its copy away | Yes | One under it | Only the coordinator of its mission |
| Close a mission | Yes | One under it, or one with no running lead above it | No |
| Start an agent | Yes | Yes | **Yes** |
| Start a lead | Yes | Yes | No |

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

**Its yes then counts as yours**, for a publication too. It never answers a permission. You can
still answer first. When the lead says nothing for two minutes, the question calls you.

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
