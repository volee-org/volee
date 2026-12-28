---
title: What's new
description: What each version of volee brought, and what to know before you update.
---

The main changes, the latest first. The complete list, with the fixes and the known limits of each
version, is in the [changelog](../../../../../CHANGELOG.md).

[How to update](../reference/update.md) is the same each time. Under a version, **To know** says what
is particular to it.

<!-- The date of 0.30.0 goes in its title, here and on the French page, the day it is published. -->

## 0.30.0

**One screen.** The tree of your agents is always there. Messages, the Journal and the Worktrees open over
it, and `esc` brings you back where you were.

- The top line says who waits for you, and since when. `n` goes to the next one.
- You choose an answer, then `↵` sends it. For five seconds, `u` takes it back.
- `/` shows only some agents: those that wait, one project, one mission, a word.
- An agent can ask for your opinion on a page or an image, and go on without waiting.
- volee calls you when an agent ends its turn with a question while a command still runs behind it. Before,
  it could wait in silence.

**To know:**

- **This version changes the database**, and an older volee then refuses to open it. To be able to go back,
  [make a copy first](../reference/update.md#before-you-update-if-you-may-want-to-go-back).
- `1` to `5` no longer change the screen: `v` shows the tree as a list, `M` opens Messages, `J` the Journal,
  `W` the Worktrees.
- A permission is no longer answered from the tree: `M` opens it, for you to read it whole.

## 0.29.0, 28 December 2026

**The birds have a tree of their own.** A great oak, where each mission is one branch and keeps its
place, from one day to the next.

- See in its nest what an agent launched, and in red what failed.
- A mission you close leaves a cut on the trunk, where a new one may grow.
- `,` opens the settings over the birds too.

**To know:** everybody has a new place among the birds, the first time.

## 0.28.0, 28 December 2026

**You change the settings while everything runs.**

- `,` opens the settings of volee. No file to edit, nothing to start again.
- `tab`, there, opens those of one agent: its model, its effort, what it may do. It keeps its
  conversation.
- `space a n` gives a mission a better name.
- Agents share the work by themselves when parts of it can go together: three at once at most, without
  your yes.

**To know:** only the agents started from now on know how to share the work.

## 0.27.0, 28 December 2026

**You open a conversation to read it, and write only when you mean to.**

- `↵` opens it in a window, where nothing you press reaches the agent. `i` writes.
- `]` and `[` go to the next agent, `d` shows its changes, `f` takes the whole screen.
- If the agent goes away in the middle of your sentence, the sentence stays on the screen.
- `+` on a mission says in sentences where it is.

**To know:** press `i` before you write, and `ctrl+q` to stop.

## 0.26.0, 28 December 2026

**Nothing waits for you in silence.**

- An agent that ends with "I wait for your go" is counted, and rings like one that asks a question.
- What still waits after half an hour rings once more, and never in your quiet hours.
- Messages shows each request whole, and the story of what your agents wrote to each other.
- An agent has the same colors everywhere, until its mission closes.

**To know:** this version changes the database. Accept the update of the connection that volee offers.

## 0.25.0, 27 December 2026

**You say what you want, and see what came of it.**

- All work is a mission, with a list of actions: done, in progress, next.
- An agent proposes what could come next. You start it with one digit, or not at all.
- `volee fix` gathers what is wrong in a project, for its next version.
- The birds come by themselves when you rest.

**To know:** volee chooses the model when you name none, and says why.

## 0.24.0, 25 December 2026

**A mission has one branch, however many agents worked on it.**

- You read and merge it once.
- `w` writes to an agent without opening it. `A` resumes those that a restart cut.
- The packages can be installed before an agent starts, once you agreed.
- Select and copy text with the mouse.
- `b` shows your agents as birds.

**To know:** this version changes the database. 0.24.1 to 0.24.3 added the ways to put away old work,
and made volee stricter about what only you decide.

## 0.23.0, 24 December 2026

**You stay in volee.**

- The changes, and every agent, open inside it.
- A red badge says that something waits for you while you are in a conversation.
- You can read what your agents write to each other.
- It works in tuios too, and uses far less of your processor.

**To know:** this version changes the database, and the detail of what your agents did is kept for 14
days. [You can keep it all](../reference/settings.md#history).

## 0.22.0, 24 December 2026

**Agents hear each other, and you hear them.**

- The agent above a worker is told when it finishes, fails or asks.
- A sound calls you for a question.
- Each agent has a line that says what it is for, and shows what it launched.
- A lead can answer its agents' questions for you, if you let it.

**To know:** this version changes the database.

## 0.21.0 and 0.20.0, December 2026

- Close a mission and tidy it from the command line.
- A question shows in volee and in the terminal at the same time: the first answer wins.

## 0.19.0, 16 December 2026

**volee starts again, on a new base**: it watches the agents you have, and no longer holds their
terminals.

- Permissions, questions and finished work are on one screen.
- A guided start finds your projects.
- 0.19.1 made it work in any terminal, and gave each session a role.

**To know:** it does not read the data of the versions before it. For those, from 0.1.0 to 0.18.0, see
the [changelog](../../../../../CHANGELOG.md).
