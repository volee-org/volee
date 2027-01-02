---
title: Give work to an agent
description: Start an agent from volee, talk to it when you like, and give it the next step.
---

## Start an agent

With a [lead](work-with-a-lead.md), an agent that talks with you and follows everything, you can say what you want to
it: it starts the agent, in a mission of its own. Yourself, with or without a lead:

1. In volee, press `space`, `a`, `w`, one after the other.
2. Say what you want, in your own words. `repository` is the project it works in.
3. Read the command under **WILL RUN**. `ctrl+o` shows all of it.
4. `↵` starts the agent. Its conversation opens inside volee.

volee calls this a **mission**: a goal, and the agent that works on it. `tab` and
the arrows change the rest: its name, its model, its effort (how long it thinks).

**Is the task still vague?** Tick `questions`. The agent first asks you its questions, each with the answer it
advises, then works.

The window may add a line before you start: the agents that already work when this one makes more than three,
or a file that the task of another agent names too. It says so and refuses nothing.
[Good practice](good-practice.md#not-too-many-agents-at-once)

When an open mission has the same subject, or may have it, the window says so in the place of the command, and you
choose. [One subject, one mission](run-a-mission.md#one-subject-one-mission)

The first time in a project, your agent may ask whether you trust the folder. Answer in its conversation. If it does not
start, and the reason is *Workspace not trusted*, type `claude` once in that project, choose *Yes, I trust this folder*, and
start again.

**You do not have to start agents this way.** One you open yourself in a terminal shows up in
volee too. What a mission adds is a separate copy, a branch, and a list of actions.

![The menu opens with space, then a and w. In the window of a new mission, a sentence is typed: Show the empty state. The name show-empty-state comes by itself. After Enter, a new card is in the tree.](../../../../public/films/launch.webp)
*volee finds the name in your words. The demo starts nothing, and says so: for real, the conversation of the agent opens.*

## Write a good request

The agent sees your project, and not what you have in mind. Three things help:

- **What you want to see at the end**, not only what to change: "the total leaves out refunded
  lines, and a test shows it".
- **What it must not touch.**
- **"Commit your work"**, if the instructions of your project tell agents not to. For volee, work is
  finished only once it is committed.

## Know where it works

In a separate copy of your project, on its own branch: `mission/` and the name of the mission.
Your files do not move, and you can go on working.

The copy starts from what is **committed** on your base branch, or from the online one when it
has commits yours lacks. The rest does not come by itself:

- **Changes you have not committed.** Commit them first if the agent needs them.
- **The packages of the project.** `W` (`shift` and `w`) lists the copies, and `p` there lets volee install them in each new
  copy. It shows the exact commands and runs them only once you have agreed.
- **Files that git ignores**, such as `.env.local`. The same window offers them, one by one. **One
  exception: those that your project lists in a file named `.worktreeinclude` are copied without a
  question.** [What an agent can then read](../start/security.md#what-it-reads-and-writes).

## Talk to it when you like

**You do not have to wait until it asks you something.** `↵` opens its conversation, and nothing you
type reaches it. `i` lets you write there, `ctrl+q` stops writing, and once more closes it.

![In the tree, the agent install-guide has finished. Enter opens its conversation, for reading: its change to the README and its report. The key i changes the bottom line from NORMAL to INSERT, and the sentence Which file did you change? is typed, then sent with Enter. The agent answers: only README.md, on line 7. Ctrl+q once goes back to NORMAL, once more to the tree.](../../../../public/films/talk.webp)
*The agent had finished: a question is enough to start it again. The wait for the answer, two seconds, is cut. A real agent, in a trial project.*

`w` writes to the selected agent without opening it. What happens to your message:

| The agent | Your message |
| --- | --- |
| Works | It reads it at its next step. Nothing is interrupted |
| Rests | It starts working again |
| Waits for your answer | Your message waits until you have answered: [answer first](answer-an-agent.md) |
| Is stopped | volee starts it again, on the same conversation |

A `✉` stays beside its name until the message has arrived. If you leave before sending, your
text is kept.

## See what it runs

An agent launches things: a command, a test run, a subagent. Each one is under its card, three lines at most, with
its name and since when. What has ended goes away. A failure stays, in red, until the agent launches something
else or ends its turn.

`O` (`shift` and `o`) opens them for the selected agent: what failed, what runs, then what has ended. For the one
you choose, the window gives the whole command, how it stands in plain words, such as *failed, exit 2*, when it
last wrote, and what it writes, as it comes. `tab` goes to the next one, `o` to the conversation of the agent, and
`esc` back.

volee says when a command last wrote. It never says that a command hangs: that is yours to judge.

![On the agent refunds-api, O opens what it launched: five things, and first a check of the code that failed. Below are its command, failed with exit 2, and the last lines it wrote. Tab goes to the next one, which has run for 40 minutes. Escape goes back to the tree.](../../../../public/films/launched.webp)
*What failed comes first, then what runs. volee says when a command last wrote, not whether it hangs.*

## Give the next step

What you ask an agent is an **action**: one item on the list of its mission. When it ends, its result is in To
review (`R`), even if there is nothing to merge, such as an answer to a question. `o` opens the result
and what could come next.

- A digit chooses an action the agent proposes, `↵` starts it. **Nothing it proposes starts by itself**:
  you choose it, or the agent in charge of this one does.
- `a` asks for something else. While the agent works, `+` on its card shows its actions, and `a`
  there adds one: it starts by itself when the agent is free.

The same agent goes on, so it remembers what it did.

<!-- PICTURE: a result with its next steps. Recorded screen: missions__tests__result_100x30. -->

## Change its model, or what it may do

Select it, then `S` (`shift` and `s`): its model, its effort, its permission mode. `←` and `→` choose, and nothing
changes before `↵`. volee waits until the agent rests, stops it, and starts it again on the same conversation. The window says first what
would be lost: words typed at its prompt and not sent, a server it left running, which stops. The temporary files
of its session are kept: when there are some, the window says how many and where.

Claude Code may then list the agent twice in `claude agents`, the old session being stopped. **Leave the
old one there**: both share one folder, and removing the old one can remove that folder.

## When the work is too big for one

Say it to your lead if you have one, or press `space`, `a`, `m`: both start a **coordinator**, an agent that leads
one mission: it splits the goal between several others, in one project or more. Each project still ends with one branch to read and merge.
[Run a mission](run-a-mission.md)

To hand out several unrelated things from one conversation, [work with a lead](work-with-a-lead.md).
Not sure which one? [Who is who](roles.md).

**Each agent uses your quota.** Those that hand out work are told not to go over three at once
without your yes. volee does not check it.

**It started small and it grew?** A mission that gets a second agent can get [a coordinator
later](good-practice.md#a-coordinator-when-a-mission-grows), above the agents that are there.

<details><summary>volee refuses to start it</summary>

The reason is in red. Usually, the name is taken, by an agent, a mission or a branch: `tab` takes
the free one it offers, `↵` starts. A name is never used twice, so that two agents never work in
the same copy.

</details>

<details><summary>From a script, or a terminal</summary>

```sh
volee launch worker shop-api cart-total \
  "Leave refunded lines out of the total"
volee tell cart-total "Keep the old rounding"
```

[All the commands](../reference/commands.md).

</details>

## Next

It asks you something? [Answer an agent](answer-an-agent.md). It has finished?
[Read and merge its work](read-and-merge.md).
