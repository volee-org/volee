---
title: Your way of working
description: Start your agents as you do today, and volee shows who needs you. The rest is there if you want it, one piece at a time.
---

**volee does not ask you to work in a new way.** It shows the agents you start as you do today. All the rest
is optional, and no page of this guide describes the one right method.

## The simplest use

1. Start your agents in your terminals, as before.
2. Once volee [is set up](../start/first-start.md), keep it open in another one.
3. Its top line names who needs you. Answer in the terminal of that agent, as before, or [from
   volee](answer-an-agent.md).

There is nothing else to learn, and you can stay there for good.

## What you can add

Each line stands alone. You can take one without the others, for one task only, and stop at any line.

| You can add | What it is for | Worth it when | Do without it when |
| --- | --- | --- | --- |
| [An agent started from volee](give-work.md): `space`, `a`, `w` | It works in its own copy of the project. Your files do not move | You want to go on working meanwhile | You want it in your own folder, in front of you |
| Several at once: the same keys, once for each | They do not overwrite each other's files | The tasks have nothing to do with each other | One task needs the result of another: a single agent does them in turn |
| [A coordinator](run-a-mission.md): `space`, `a`, `m` | An agent that leads one mission: it splits one goal between several agents. You read one change for each project | The parts can move forward at the same time, or cover several projects | One agent can do the parts in turn |
| [A lead](work-with-a-lead.md): `space`, `a`, `l` | An agent that talks with you and follows everything: it starts the other agents, follows them, and tells you where things are | You spend your time telling your agents what comes next | You like to follow them yourself |

Each agent you add uses your quota, a coordinator and a lead too. [Who is who](roles.md) shows each of them on the screen.

**You will meet the word *mission*.** Work you give from volee opens a mission or joins one, even with a single agent.
With one agent, there is no mission to manage. You read its work and merge it, and when you like, you [close the
mission](tidy-up.md#close-a-mission) to put its copy away. An agent you open yourself is in no mission, unless you
put it in one.

## Change your mind

You can stop in the middle, and go back to the simplest use.

| You no longer want | Do this | What becomes of the work |
| --- | --- | --- |
| An agent, a coordinator or a lead | Select it, then `space`, `a`, `k`, and `y` | It stops where it is. Its conversation is kept, and so is its copy, with [one exception](tidy-up.md#stop-one-agent). The agents it started from volee go on |
| A role you gave to one of your own sessions | Select it, `L` (`shift` and `l`), then *on its own* | The session goes on, and only its place in volee changes |
| volee | `q`, or [remove everything](../start/security.md#remove-everything) | Your agents go on. Your projects and their branches stay |

To take up a conversation you stopped, without volee, type `claude --resume` in the folder where the agent worked.

## Choose what volee does

| What | At first | To change it |
| --- | --- | --- |
| A second AI reads each finished work | Off, until you choose it. An installation that already ran it keeps it on | `,` then *automatic review* |
| An AI explains a change, with drawings | Only when you press `a` on a work | `,` then *explanation of a change* |
| The language the AI writes to you in | Asked at the first start | `,` then *language of the AI* |
| What volee does by itself: closing a mission that is over, a fresh lead, and the like | It proposes, and you say yes or no | `,`, `tab`, then [good practice](good-practice.md): *does it*, *proposes* or *nothing*, for everything or line by line |
| Who answers the questions of your agents | You | `,` then [*the lead answers for me*](work-with-a-lead.md#let-it-answer-questions-for-you) |
| The sound | Only for a question | `,` then [the sounds](make-it-yours.md#choose-when-it-calls-you) |
| The birds | After five minutes without a key | `space`, `u`, `b`, then a time or *never* |
| The model of an agent you start | volee proposes one | The window that starts it, or [later](give-work.md#change-its-model-or-what-it-may-do), with `S` on the agent |
| What volee tells each role | The instructions of volee | [Your own, before its own](make-it-yours.md#change-how-your-agents-work) |
| The keys volee keeps while you write to an agent | `ctrl+q`, to stop writing | [`view`](../reference/settings.md#view), in your settings file. No other key can be changed |

Your agents can keep your habits too: [tell them how you work](make-it-yours.md#change-how-your-agents-work).

## Next

[Answer an agent](answer-an-agent.md), the one thing you will do every day.
