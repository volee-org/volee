---
title: How it works
description: Who talks to whom, what volee works with, and five words to know.
---

## Who talks to whom

<!-- PICTURE: replaces the drawing below, with the paragraph under it as its text. -->

```text
   your agents                 volee                      you

  +-------------+   tells   +-----------+   shows   +--------------+
  |   agent     | --------> |           | --------> |              |
  |   agent     | --------> |  daemon   |           |  volee, in   |
  |   agent     | --------> |           | <-------- | your terminal|
  +-------------+ <-------- +-----------+  answers  +--------------+
                   answer        |
                                 | asks
                                 v
                         git, and your code host
```

Your agents tell volee what happens. volee shows it to you. Your answer goes back
by the same way. You can also open any agent from volee and talk to it, whether it
asked something or not. One you started yourself in a plain terminal needs [one
step](../reference/agents.md#the-background) first. For everything about the code, volee asks git, and
[your code host](../reference/code-hosts.md) when it can.

## What volee works with

volee speaks to other tools through *adapters*: each one knows how to talk to a single tool. volee finds by itself
those you have.

<!-- PICTURE: adapters, volee in the middle, and the three families around it. It comes before the table, which stays as its text. -->

| What | Today | If yours is not there |
| --- | --- | --- |
| **AI tools** | [Claude Code](../reference/agents.md) | Another AI [can ask you questions](../reference/mcp.md), and volee does not see its work |
| **Terminals** | [Rex, tmux, tuios, herdr](../reference/multiplexers.md) | volee works in any terminal. `p` is not there, and [some actions change](../reference/multiplexers.md#what-an-adapter-adds) |
| **Code hosts** | [GitHub](../reference/code-hosts.md), through `gh` | You read the work in volee, and merge it on your code host |

What is not there today is in [the roadmap](../project/roadmap.md).

## Five words

**Agent.** An AI at work on your code, in a session of its own. One you opened
yourself counts as much as one volee started. Here, it is
[Claude Code](../reference/agents.md#claude-code). What an agent runs, such as a command in the background, is
listed under its card. A failure stays there, in red.

**Daemon.** The small program that listens, in the background, on your machine
only. You never look at it. What you look at is volee's screen, in your terminal.

- **It starts** when you type `volee`, if it does not run already.
- **It goes on** when you close the screen, and so do your agents.
- **It stops** with `volee daemon stop`, or with your computer. The next `volee` starts it again. To
  have it start with your computer: `volee daemon install`.

While it is stopped, your agents work, and ask you in their own terminals.

**Decision.** Something that waits for you: a permission ("may I run this
command?"), a question ("which of these two?") or finished work to read. volee
gathers what waits for an answer in one window, Messages, and finished work in another, To review. Each stays
there until you have dealt with it. You can answer in Messages, or in the agent's own conversation: the first
answer counts. From volee, a permission can be answered for an hour, and a
question for a day. After that, only the agent's conversation takes the answer: in Messages, `o` opens it. An agent can also ask for your
opinion, and go on without waiting.

**Mission.** Something you want done: a goal, and the agents that work on it, each
in its own copy of the project. A mission can have a single agent. You open one yourself, or a
[lead](../guides/work-with-a-lead.md) opens it from what you tell it, if you chose to have one. A mission is not an agent: it has agents.

**Lead.** A lead is an agent that talks with you and follows everything: it hands out the work to
others. You tell it what you want. You need none to start.

That is all you need. When several agents work together, [the roles](../guides/roles.md) say who does what.

## A story

1. You ask for a login page. An agent starts, on a branch of its own.
2. It wants to install a package, and asks for a permission. volee holds the
   request and shows it to you. The agent waits.
3. You allow it, once. The agent goes on.
4. It finishes, with three commits. volee reads git and shows you the work: what was asked, what the agent says
   it did, what volee checked itself, then what changed, file by file.
5. You ask for a correction. It comes. You merge the commit you read.

Were you at lunch at step 2? Nothing was decided: the agent is still waiting. After an hour, it waits in its own
conversation only, and `o`, in Messages, opens it.

## Two ideas behind it

**Watch, do not own.** Your agents do not depend on volee to run. Close volee, stop
it, remove it: they go on.

**Prove before removing.** Before volee puts away an agent's copy of the project,
it checks that no work would be lost: what git has not saved, and files git ignores
that no build makes again. Otherwise it keeps it, and says why.

*How to check: with an agent at work, run `volee daemon stop`. The agent goes on
in its own terminal.*

**Nothing by itself, unless you choose it.** volee can do a few things without you, such as closing a mission that
is over. Each is a choice with three positions: volee does it, volee proposes it, or never.
[Good practice](../guides/good-practice.md)

## Next

[First steps](first-steps.md), or [Is it safe?](security.md) To know how it is
built: [the architecture](../../../architecture/overview.md).
