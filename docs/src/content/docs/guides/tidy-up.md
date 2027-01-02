---
title: Tidy up
description: Put away what is over, and know what volee refuses to remove.
---

**Nothing here is urgent.** A finished **mission** (a goal and its agents), a copy of your project, a
stopped agent can stay for weeks. They only take room, on the screen and on the disk.

A capital letter below means `shift`: `W` is `shift` and `w`.

## Close a mission

1. Select it, then press `space`, `a`, `c`.
2. Read the window: what is stopped, what is removed, what stays and why.
3. `↵` closes, `esc` changes nothing.

Closing stops its agents, all at rest by then, and the programs they left running, and removes the copies whose work is
merged. **What is not proven merged stays**, with the reason.

It is refused while one of its agents works, or waits for your answer. An agent can never close its
own mission: you do it, or [a lead](work-with-a-lead.md), an agent that talks with you and follows everything, when you ask it to. volee does not check that
you asked.

It is refused too when nobody can say what would be lost. Nothing is stopped, and the message says what to do:

- **A project does not answer**, because git or GitHub cannot be reached. The message names it. Bring back the
  disk or the network, then close again.
- **The daemon does not answer.** The message gives the command that starts it.

![On the mission docs-fix, whose work is merged, the menu opens with space, then a and c. A window asks whether to close the mission. It would stop its agent, remove its copy and keep its branch. After Enter, volee says that it is done, and the mission is no longer in the tree.](../../../../public/films/close.webp)
*The window says what stops, what goes and what stays, before you say yes.*

**Several at once.** A mission that is over says *to close*. On one of them, `space`, `a`, `z`
looks at all of them, and `y` closes those that lose nothing.

**Or let volee propose it.** It can tell you when a mission is over, or close it by itself if you choose so.
[Good practice](good-practice.md#a-finished-mission)

### Find a closed mission again

A closed mission leaves the tree. `H` (`shift` and `h`) opens History: the closed missions, the newest first, each
with its day, its project, its version or its pull request, who did it, and the line that was left when it was
closed. `↵` opens all that was kept of one.

What a closed mission left on the disk is in `W`, under **left by** and its name. The window that closes says
nothing of it. A known limit: the line of History can say `not proven to be in its base` for a copy that was
kept for another reason. `W` says the true one.

![H opens History: two closed missions, each on one line with its day and its version or its pull request. The selection goes down to stock-alerts, and Enter opens all that was kept of it: its project, its pull request, and what it left in Worktrees.](../../../../public/films/history.webp)
*A closed mission leaves the tree and keeps one line here.*

## Remove the copies you no longer need

Each agent of a mission works in a copy of your project. `W` lists them, and says of each one
*can go*, or what keeps it.

| Press | It removes |
| --- | --- |
| `c`, then `y` | The selected copy |
| `C`, then `y` | All those that can go. The window names them first |

volee checks each one again right before it removes it.

![The list of the copies opens and says that one can go. A window names old-links as the one to remove, then the others with the reason they stay. After y, volee says that one copy is removed.](../../../../public/films/worktrees.webp)
*Each copy that stays says why.*

### When a copy stays

| What volee says | What you can do |
| --- | --- |
| Uncommitted changes | Ask its agent to commit, or look with `d` |
| No proof that its work landed | [Merge it](read-and-merge.md), or set it aside, below |
| A program runs in it | End that program yourself. volee gives its number, and does not stop it here |
| Files that git ignores | Move them if you want them, delete them if you do not |
| *Can go if you say so* | volee did not make this copy. It may be yours: you decide |

What a build makes again, such as `node_modules`, is removed with the copy, without a warning. **A file
of yours inside such a folder is removed too.**

Two known limits of the list. Once the weight of a folder is shown, the reason on its row is cut: the lines under
the list say it whole. In a terminal narrower than 90 columns, the words *not committed* push that reason to
the right.

## Put away work you do not want now

In `W`, `s` then `y` sets a work aside. **The copy goes, the branch stays**, with every commit. The
Journal (`J`) keeps the command that brings the copy back. Its mission must be closed first, and
everything committed.

## Get disk space back

The title of `W` says what is free, and each row what its copy weighs.

- `z`, then `y`: remove the builds of the selected copy.
- `Z`, then `y`: the same for every copy no agent is in.

The work stays. The next build takes longer.

## Stop one agent

Select it, `space`, `a`, `k`, then `y`. volee asks its program to quit. What the agent was
doing is cut there.

Its copy and its branch stay, with what is not committed. One exception: an agent that has
delivered all its work to the branch of its mission. Its own copy and branch go, since that work
is already there.

## Bring back agents that were cut

Your computer restarted, or a terminal closed? The top says how many agents you can resume, and
**nothing starts by itself**.

`A` opens the list. `↵` resumes the selected one. `a`, then `y`, resumes them all, except those you
may have stopped yourself. Each goes on in the same conversation, and rests until you write to it.

An agent you ended yourself with `space`, `a`, `k` is not in the list.

<!-- PICTURE: the list of agents to resume.
     Recorded screen: act__again__tests__again_100x30. -->

<details><summary>Get back a branch that volee deleted</summary>

volee deletes only branches it made, on your machine, and only in three cases: its mission is closed and its
work is merged; its agent delivered everything to the branch of the mission; or its agent never started, so
nobody used it. For work that was merged, the Journal keeps the command that brings the branch back:

```sh
git branch <name> <commit>
```

volee never deletes a branch on your code host.

</details>

<details><summary>Give up files that keep a copy</summary>

When you close a mission, files that git ignores keep their copy, and the window says how many
there are, and where. To lose them on purpose, name that copy. The
first command only says what would happen:

```sh
volee mission close <name> --remove <copy> --dry-run
volee mission close <name> --remove <copy>
```

</details>

## Next

[Who removes what](who-does-what.md), agent or volee? Every promise about removing is in [Is it safe?](../start/security.md#what-it-never-does-and-the-exceptions). To choose what
volee looks and sounds like, [make it yours](make-it-yours.md).
