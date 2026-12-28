---
title: Who does what
description: What your agents do, what volee does without any AI, and what waits for your yes.
---

**Your agent writes the code. volee merges it and removes the copies, after a yes.** The agent is an AI.
volee is a program with fixed rules: when it checks, merges or removes, no AI takes part.

<!-- PICTURE: who-does-what -->

## Each act, and who does it

| The act | Who does it | Who can ask for it |
| --- | --- | --- |
| Write the code, and commit it | The agent, in its own copy of the project | You, or the agent in charge of it |
| Push the branch, open a pull request | The agent. volee never pushes | You |
| Merge into your main branch | volee, or your code host when volee asks it | You. A lead too, or your own rules if you turned that on |
| Remove a copy of the project | volee | You, a lead, or the coordinator of a mission |
| Delete a branch | volee, on your machine only | Nobody asks for it alone: it goes with its copy, in [three cases](tidy-up.md) |

**A lead and a coordinator are agents, so AIs.** They can ask for an act. volee does it, checks more than it does for
you, and can refuse:

- **A lead** can have the work of the agents under it merged, and their copies removed. It is told to do so only
  when you ask. volee does not check that you did, but writes the lead's name in the Journal (`J`).
  [What it is refused](work-with-a-lead.md#what-a-lead-may-do-in-your-place)
- **A coordinator** can never merge into your main branch. It can end a worker without your yes, and the worker's copy
  goes: volee agrees only if all its work is already in the branch of the mission.

## Where there is an AI

| The AI | What it does | What it can change |
| --- | --- | --- |
| **Your agents** | The work | What you allow them to |
| **The AI review** | Reads a finished work and gives an opinion, which blocks nothing | Nothing: volee starts it without its editing tools |
| **The line under an agent** | Says in one sentence what the agent is for | Nothing: it has no tool |
| **The help at the first start** | Finds your projects, if you accept it | Nothing: it cannot edit files |

The last three can be [turned off or refused](../start/security.md#what-leaves-your-machine).

## What volee does without any AI

- **Merging, and removing.** git does it, or your code host.
- **Checking that nothing would be lost.** volee asks git and your code host, and looks at the files of the
  copy. No model gives its opinion.
- **The risk of a change.** It comes from its size and from the files it touches. You can change it, or
  [write your own rule](../reference/rules.md).
- **Telling two workers** of a mission that they change the same file.

## What happens when you merge

You read the work, then press `m`, then `y`. From there, volee goes step by step:

1. **It checks what you read.** The agent has finished, its branch is still at the same commit, and it goes into the
   same branch. If not, volee stops, and you read again.
2. **It merges.**
   - *On GitHub:* it looks for the open pull request that holds this commit, and asks GitHub to merge
     it. The rules you set on GitHub apply.
   - *Only on your machine:* your main folder must be on the base branch, the one the work goes into, with nothing
     left to commit. volee makes a merge commit there, with git.
   - *On another code host:* it refuses, and [you merge there](../reference/code-hosts.md#on-gitlab-or-another-host).
3. **It checks the result.** GitHub must say that the pull request is merged, or git that the commit is in the base
   branch. Otherwise volee says *not confirmed*, never *merged*.
4. **It writes it down** in the Journal.

A refusal changes nothing in your branch, and [says why](read-and-merge.md#when-volee-refuses-to-merge).
**Merging removes nothing**: the copy and the branch stay until somebody asks for [the tidying](tidy-up.md).

**You turned on automatic merging?** Then your rules say yes in your place, and the steps are the same. volee tries
each commit once, never one whose risk is high. If it is refused, the Journal says so, and the merge is yours to do. [Merge by
itself](../reference/rules.md#merge-by-itself)

## What volee does not control

**An agent has a terminal.** It can run `git merge` or `git push`, or delete a folder, without going through volee.
volee does not stop it. Three things can:

- **Its instructions.** An agent that volee starts is told not to push, not to merge into your main branch and not to
  delete a branch, unless you ask. An agent can fail to follow them, and one you started yourself did not get
  them when it started.
- **Its permissions.** If it has to ask before a command, you see the command and you decide. In a
  [mode](../reference/agents.md#permission-modes) that grants by itself, nobody asks you.
- **Your code host.** Protect your main branch there, for administrators too, since an agent pushes with your account. A push
  straight into it is then refused.

**The surest is the last one**: it does not depend on what the agent decides. An agent could still merge there a pull
request that meets your rules: ask for a review by somebody else if that matters to you.

**Claude Code can remove a copy too.** When you leave a session with `/exit`, it may ask whether to keep the copy or
remove it. Removing deletes its branch as well: in doubt, keep it, and let volee check.

## Next

[When two changes conflict](when-changes-conflict.md), or [everything volee promises](../start/security.md).
