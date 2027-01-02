---
title: What's new
description: What each version of volee brought, and what to know before you update.
---

The main changes, the latest first. The complete list, with the fixes and the known limits of each
version, is in the [changelog](../../../../../CHANGELOG.md).

[How to update](../reference/update.md) is the same each time. Under a version, **To know** says what
is particular to it.

volee is [in beta](../start/what-volee-is.md#volee-is-in-beta): read **To know** and the known limits of a version
before you update to it.

## 0.34.0, 1 January 2027

**A finished work says what it is before its diff.** What was asked, what the agent says it did and what volee
checked, each line with whose word it is.

- **If you use the AI review, update**: this version closes a weakness of the review session of 0.19.0 to 0.33.0.
  [Who should update, and how](../start/security.md#from-0190-to-0330-update-if-you-use-the-ai-review).
- The AI review is now a session volee starts itself, which only reads. `r` and the automatic review work as before
  from your side. It is no longer Claude Code's `/code-review`, which you can still run yourself.
- `a` in the review window asks a small model to explain the change: what it does, why, where to look first.
  Nothing is written until you ask, and what it costs is said before, unless you set it to be written ahead of
  time. volee checks each place it names; the rest is the opinion of a model, and it gates nothing.
- `d` in the review window approves what you read. The work comes back to To review when the agent commits again.
- One setting for the language an AI writes to you in: `volee language`, or the settings (`,`). volee's own screens
  stay in English.

**To know:**

- The database does not change: 0.33.0 opens it afterwards.
- Restart the daemon, then quit and run volee again in every window: `volee daemon stop && volee daemon start`.
- You are asked once which language the AI writes to you in. `esc` keeps what volee guesses.

**Known limits:**

- When the git configuration of a project names a program (a filesystem monitor, a filter, an ssh command, a
  hook), git runs it when volee reads the state of that project, as any git does there. volee does not switch them
  off yet, except for what the review reads.
- That the review session cannot read outside the copy it reviews is measured on Claude Code 2.1.358, and no option
  of Claude Code promises it. The MCP servers of your account are listed to it; they were not called in two tries.
- In the review window, a line longer than its column ends with `…`: `u` shows one column twice as wide, and `D`
  opens your own diff tool.
- In French, a line of an explanation may begin with ":".
- The others are in the changelog, under "Known limits".

## 0.33.0, 31 December 2026

**The work of an agent is read as a pull request.** A window shows the tree of the change beside its diff. You mark
the files you have read, and your remarks leave together as one fix request, shown to you before it goes.

- Finished work has a window of its own, To review (`R`), apart from what waits for an answer.
- With several leads, the tree shows one at a time, with a tab for each: `]` and `[` change the tab.
- `volee rename <lead> <new name>` gives a [lead](../guides/roles.md) another name.
- volee costs less while your agents work than 0.31.0 did, where 0.32.0 cost about twice as much.

**To know:**

- The database does not change: 0.32.0 opens it afterwards.
- `d` on finished work opens the review window. Your own diff tool is `D` inside it.
- `R` is To review. The risk raised by hand is `K` now.
- The settings of an agent are `S`. `,` is the settings of volee and good practice only.
- Finished work left Messages: `M` keeps what waits for an answer.

## 0.32.0, 30 December 2026

**volee looks after good practice with your agents**: what Claude Code's own documentation recommends, done or
proposed at a calm moment, and only where you chose so. [Good practice](../guides/good-practice.md)

- You choose one position, for everything, for a project or for a mission: volee looks after it, volee proposes, or
  never. Some of it is held back on purpose in this version: it is off, or it asks first.
- Closed missions have a page of their own, History (`H`).
- Each role has instructions that you can read and complete.
- The AI of the guided start is fenced: [a hook of volee refuses what it was not asked to
  read](../start/security.md#what-the-ai-sessions-of-volee-may-do).
- `O` opens what the selected agent launched, and what each command writes.

**To know:**

- **This version changes the database**, and 0.31.0 then refuses to open it. To be able to go back, [make a copy
  first](../reference/update.md#before-you-update-if-you-may-want-to-go-back), of your state and of your
  configuration.
- You are asked once about good practice, with the cursor on **volee proposes**. Until you answer, volee does and
  says nothing new.
- A report or a message that could not be handed over after three tries is not tried again later: a red line in
  the Journal says so, and Messages says `NOT arrived`.

## 0.31.0, 29 December 2026

**The new tree.** A trunk in the middle, your lead on top, a branch for each mission, and every agent on a card that
keeps its place whatever it does. Under a card you read what the agent runs.

- `+` goes closer and `-` goes back, from the overview to the cards, then into a lead, a mission or a [worker](../guides/roles.md).
- `s` changes the order of the list, which is the same tree put in lines.
- You can change every setting in volee, even one written in `config.lua`: your choice wins, both values are shown,
  and `r` goes back to the file, which volee never writes.
- An automatic merge waits for the checks of the pull request: it is refused when one fails or cannot be read.

**To know:**

- The database does not change. Going back to 0.30.0 still needs [a copy made
  first](../reference/update.md#before-you-update-if-you-may-want-to-go-back).
- The automatic review is off until you choose it, on a new installation: it uses your quota. An installation that
  already runs keeps it on.
- The column ROLE is gone from the list: the role is read where the row is.
- A check listed for the first time more than a minute after all the others passed is not waited for, unless GitHub
  requires it.

## 0.30.0, 28 December 2026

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

**The birds live in a great oak.** Each mission is one of its branches, and keeps its place from one day to
the next.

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
