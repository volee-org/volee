---
title: Questions
description: The questions people ask first, with a short answer and a link to the details.
---

## Is it Claude that merges and removes folders?

No. Your agent writes the code and commits it, in its own copy of the project. volee merges it and
removes the copies, and checks first that nothing would be lost. Merging into your main branch takes your yes, the one of a [lead](../guides/roles.md)
you asked, or your automatic merging rules. In a mission, the [coordinator](../guides/roles.md) can let a [worker](../guides/roles.md) go, with its copy, once all its work is
delivered.

Two exceptions. An agent has a terminal, and could run git itself: its permissions and your code host then protect you, not volee.
And when you leave a session with `/exit`, Claude Code may offer to remove its copy. [Who does what](../guides/who-does-what.md)

## Does volee use an AI to merge and remove?

No. Merging, removing, checking and rating the risk follow fixed rules. There is an AI in your agents, and in three
helps that change nothing in your project: the AI review, the line that says what an agent is for, and the first
start. [Where there is an AI](../guides/who-does-what.md#where-there-is-an-ai)

## How does volee handle conflicts?

It settles none. In a mission, volee tells two workers that they change the same file, and the second to deliver settles
the conflict. When you merge, volee refuses, changes nothing and names the files, or gives the reason of your code host: you ask the agent to settle it.
[When two changes conflict](../guides/when-changes-conflict.md)

## What do the tests do, exactly?

At each change, small tests try each piece of the program. Before a version, scripts use volee as you do, by keyboard, with real
agents on a test account, and the new version is measured against the one before. A real merge on GitHub is not
among these trials. [How volee is tested](../project/how-volee-is-tested.md)

## Does it send my code somewhere?

volee has no server and no account. But it runs `claude`, with your own Claude account. The start of each agent's
task goes to Anthropic, to write the line that says what the agent is for. A finished change goes there too when
you ask for an AI review or for an explanation of it, or each time a work finishes if you turned that on: on a new
installation, neither starts by itself. An installation from before 0.31.0 keeps the automatic review on. A report,
a message, your opinion or the next task goes there as well, when volee gives it to an agent at rest: of these, only
the reports can be switched off. What is named before them can all be switched off.

## Does it use my tokens?

Watching your agents: no. These use your Claude quota: that line about each agent (a short
call to a small model), AI reviews and the explanation of a change, and the help of an AI at the first start if you accept
it. And whatever reaches a resting agent starts it again: a message, a report from an agent
under it, the next action of a mission.

## Do I need tmux, or another multiplexer?

No. volee works in a plain terminal. If you already use Rex, tmux, tuios or herdr, it
finds your agents in their panes.

## Are there other tools?

Yes. What follows comes from their official pages, read on December 29, 2026. They change fast: look at the page before you choose.

- **[Claude Code's agent view](https://code.claude.com/docs/en/agent-view)** shows all your background sessions on one screen: what
  runs, what needs you, what is done.
- **[Claude Code's agent teams](https://code.claude.com/docs/en/agent-teams)** let one session lead others, which also talk to each
  other. They are experimental, and off until you turn them on.
- **[Conductor](https://www.conductor.build/)** is an app that runs a team of agents in the cloud, each in its own sandbox.
- **[Paradev](https://paradev.com/)**, formerly Superset, is an open source app that runs agents side by side, each on its own branch,
  on your machine or in the cloud.
- **[Agent Orchestrator](https://github.com/OrchestratorInc/agent-orchestrator)**, or Orchestrator.inc, is an open source desktop app: a
  main agent plans the work, and starts a worker for each piece.
- **[Agent of Empires](https://github.com/agent-of-empires/agent-of-empires)** is an open source orchestrator that runs agents on your
  machine, on top of tmux, and that you use from a terminal or a browser.
- **[herdr](https://herdr.dev/)** is an open source home for agents, which go on when you close it, on one machine or several. It is an
  app or a terminal program. volee also has [an adapter](../reference/multiplexers.md#herdr) for the terminal program: you can use both.
- **[GitHub's agent management](https://docs.github.com/en/copilot/concepts/agents/coding-agent/agent-management)**, announced as
  *mission control*, starts, follows and steers agents on github.com.

**Another one suits you better if you want:**

| You want | Look at |
| --- | --- |
| Agents in the cloud | Conductor, Paradev, GitHub |
| An app with windows, rather than a terminal | Conductor, Paradev, Agent Orchestrator, herdr |
| Another AI than Claude Code | All of them, except Claude Code's own two |
| Windows, without WSL | Agent Orchestrator, herdr |
| Claude Code, and nothing more to install | Its agent view |

**volee is made for** Claude Code on macOS or Linux, in a terminal, when you want to read the work before it is merged.

## What happens if I close volee?

Your agents go on. `q` closes the screen, and a small program stays in the background to
keep track. If that program stops too, your agents ask their questions in their own
terminals, as if volee did not exist.

## Can I remove everything?

Yes. `volee agents remove` takes its lines out of your agent's settings and leaves yours.
Then you delete the program and two folders. Your projects, your branches and the copies
agents worked in stay. [The commands](security.md#remove-everything).

## Do I have to change how I work?

No. Start your agents in your projects as before, and volee shows them. Missions and
leads are there for the day you want them. [What you can add, and what you can do
without](../guides/your-way.md).

## Can an agent answer in my place?

Never for a permission. For questions, only a lead, only for the agents under it, and only
if you turned that on: it is off at first. volee checks which program is calling. That stops
an agent that oversteps, not a program made to pass for you.

## Next

[Installation](installation.md), or [First steps](first-steps.md).
