---
title: What volee is
description: volee is a coding agent orchestrator for your terminal. What it does, what it leaves to others, and whether it is for you.
---

**volee is the control tower for your coding agents**: a coding agent orchestrator, in your terminal.
It can hand out the work to them. It also shows who needs you, gathers what waits for your answer, and
checks before it merges their work. Each agent volee starts works in its own copy of your project, and you can
open it and talk to it when you like.

The agent it supports today is Claude Code.

## The problem

One agent is easy to follow. With four, one has been waiting for a yes for ten
minutes, another finished without a word, and you no longer know which terminal
it was in. The agents are fast. What runs out is your attention.

## What it does

- **It shows who is there.** Your agents, what each one is doing and who it works
  for. You do not have to start your agents with volee.
- **It opens them.** You talk to an agent when you like, whether it asked you something
  or not, without looking for its terminal. One you started yourself in a plain
  terminal needs [one step](../reference/agents.md#the-background) first.
- **It gathers what waits for you.** A permission, a question, finished work: you see
  together what your agents want from you, and nothing gets lost. You can answer from
  there, or in the conversation of the agent. One that only wants your opinion goes on
  while you think.
- **It prepares the reading.** When an agent has finished: what it says it did,
  what git says it changed, how risky that looks by simple rules (its size, the
  files it touches), and what it left open.
- **It takes the work when you say so.** You merge the exact commit you read. If
  the branch moved since, volee refuses.
- **It hands out work, if you want.** One agent on its own branch, or a small
  team with a session that leads it. None of it is required: [your way of
  working](../guides/your-way.md).

![In the tree, the selection starts on a worker in red, which waits for a permission. It goes up to the coordinator of its mission, up again to the lead, then back down to the worker.](../../../../public/films/tree.webp)
*Follow the selection: a worker, its coordinator, then the lead above them.*

Lead, coordinator, worker: each one is an agent, the same Claude Code session. Only its role changes, that is,
what it is asked to do. A **lead** is an agent that talks with you and follows everything, a **coordinator** an
agent that leads one mission, a **worker** an agent that does one task in one project. [Who is who](../guides/roles.md)

## What it does not do

- **It is not an AI.** The agents are yours, with your own account and your own
  settings.
- **It is not a sandbox.** What an agent may do is decided by its own
  permissions. volee shows you the requests; it does not build a wall.
- **It does not decide for you**, unless you say so: a rule can merge a change, and an
  agent you put in charge can answer the questions of the others. With no answer from
  you, volee allows nothing.
- **It is not a terminal multiplexer.** It works in a plain terminal, and beside
  tmux and a few others if you use one.
- **It is not a service.** There is no account to open and no server of ours. It does
  use your Claude account, a little, by itself: [what leaves your
  machine](security.md#what-leaves-your-machine).

## Is it for you?

| Yes, if | Not today, if |
| --- | --- |
| You often have more than one agent at work | You use one at a time, and that is fine |
| You work on macOS or Linux, in a terminal | You are on Windows |
| Your agent is Claude Code | Your agent is another one: see [Agents](../reference/agents.md) |
| You want to read before you merge | You want agents that merge without you: volee can, for changes your rules call low risk, but it is not made for that |
| You accept a young program, [in beta](#volee-is-in-beta) | You need a version that promises not to change |

Another tool may suit you better: [Are there other tools?](questions.md#are-there-other-tools)

Does your agent grant permissions by itself, as Claude Code does in its `auto`
[mode](../reference/agents.md#permission-modes)? Then no request reaches volee. Questions and
finished work still do.

## volee is in beta

volee is used for real every day, but nothing is final.

- **What it means.** Screens, keys, settings and commands may change from one version to the next. There are defects,
  and each version says its known limits in [What's new](../project/whats-new.md) and in the [CHANGELOG](https://github.com/volee-org/volee/blob/main/CHANGELOG.md).
- **What to do.** Keep your work in git, read before you merge, read the CHANGELOG before an update, and [say what
  breaks](https://github.com/volee-org/volee/issues).
- **What does not change.** The safety promises: they are what [Is it safe?](security.md) says, no more.

## Next

[How it works](how-it-works.md): five words and a few drawings. Or go straight to
[First steps](first-steps.md). Wondering what it does to your machine?
[Is it safe?](security.md)
