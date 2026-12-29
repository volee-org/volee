---
title: Work with a lead
description: Let one agent hand out the work to others, and know what it may do in your place.
---

A **lead** is an agent that starts others for you, follows them, and tells you where things are. You
need none to use volee: [Roles](roles.md) says when it helps, and when a single agent is enough.

## Start a lead

1. In volee, press `space`, `a`, `l`, one after the other.
2. Give it a name, and say what you would like. You can leave that empty.
3. `↵` starts it. Its conversation opens in volee: `i` to write to it.

**Nothing to ask yet?** It then begins by looking around, and changes nothing: sessions without a
role, copies already merged, finished work nobody read. It ends by asking what to do with them.

It is an agent like the others, and it uses your quota like the others.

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

`↵` then `i` brings you back to it at any time. `w` writes to it without opening its conversation.

You can open the agents under it in the same way, and talk to them yourself. If you change what one
of them does, tell the lead too.

## Follow without reading everything

<!-- re-read with the next release: the tree is drawn around a trunk at every width: the lead on top, a branch for
each mission on one side of the trunk, and a card for each agent that keeps its place whatever the agent does. Under a
card, what the agent runs. A narrow terminal no longer shows an indented list. With several leads, selecting a lead
lights up its missions and their agents, and selecting an agent lights its way up to its lead. -->

The tree shows who works for whom: the lead, its missions, their agents.

- **Red** still means you. A permission, and by default a question, comes to you, whoever the
  agent works for. Messages gathers them all: [answer there, or in the conversation](answer-an-agent.md).
- **One case goes to the lead first**: an agent that ends its turn on a question in its own words, such as
  "shall I go on?", without really asking it. The agent in charge of it has five minutes to answer. After that,
  it waits for you.
- **The lead hears the rest.** When an agent under it ends, fails or asks, volee tells the lead,
  and wakes it if it rests. To keep the reports for its next turn, change *reports* in the
  settings (`,`).
- `+` on a mission shows its actions and what each one gave.

`M` (`shift` and `m`), then `tab`, shows what the agents wrote to one another. You do not have to read it.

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

<!-- re-read with the next release: while your lead may answer for you, the settings will say that Claude Code may still ask you before a merge, and `volee doctor` says it too. A lead is held to the checks as an automatic merge is: refused when a check fails or cannot be read, and right after a push volee waits two minutes before it says that a project has no checks. To check: "When volee sees no check at all, the lead may merge".
-->

**volee refuses a lead's merge** when the last tests failed, or while the checks of the pull request fail
or still run. When volee sees no check at all, the lead may merge.

**A lead is told to merge, or to close, only when you ask it to.** volee does not check
that you did, so a lead could merge without being asked. It writes down who merged.

**Any agent can start another one**, and that spends your quota. No setting prevents it
today. A lead is told not to go over three at once without your yes; volee does not check it.

You are not held to the lead's rules: volee lets you merge when tests failed, and shows you that
they did. It does not show you the [checks of your code host](../reference/code-hosts.md). One rule holds for
both of you: a project on a code host is merged [through an open pull
request](read-and-merge.md#merge).

## Let it answer questions for you

<!-- re-read with the next release: Going back with r to an "on" of config.lua for the lead will ask "Let the lead
answer in your place, even to publish or to install?  y yes, I let it   esc no". The top line will say "the lead
answers for you (in config.lua: , changes it)". -->

Off at first. `,` opens the settings: *the lead answers for me*. volee asks for your `y`.

**Its yes then counts as yours**, for a publication too. It never answers a permission. You can
still answer first. When the lead says nothing for two minutes, the question calls you.

It is told to leave you any question about losing something, such as a deletion. volee cannot
check that either: a question is free text.

For one agent only, press `,` then `tab` on it: *the lead answers*, yes or no.

## Put your own sessions under it

You already have agents at work? The lead can take them over. They stay where they are, in the same
conversation.

1. Select the agent, and press `L` (`shift` and `l`).
2. Choose its place: a worker of this lead, a new mission under it, or a worker of one of its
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
