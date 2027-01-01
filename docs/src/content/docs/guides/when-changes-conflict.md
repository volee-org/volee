---
title: When two changes conflict
description: Who settles a conflict, what volee tells you, and what to press.
---

**volee settles no conflict.** It warns the workers of a mission, the agents that share its work, and it refuses to merge, with the reason. An agent settles the
conflict, or you do.

There is a conflict when two changes touch the same place of a file: git cannot know which one to keep.

## Between two workers of a mission

A [mission](roles.md#the-goal-grows) can have several workers, agents that each do one task in one project, and a coordinator, an agent that leads the mission. They all bring their work into one branch, the branch of the mission. The second to arrive has the conflict:

1. The first one's commits are in that branch.
2. The second delivers. volee refuses, because the branch has commits that this worker does not have. Nothing has changed.
3. The second takes these commits into its own copy, settles the conflict, runs the tests, then delivers again.
4. If the two do not agree, the coordinator decides. In a mission without one, they ask you.

You have nothing to do, unless they ask you. When the work reaches you, its conflicts are settled.

**volee checks one thing here**: a worker cannot deliver until its copy has everything already in the mission's branch. The rest, tests included, is what the
workers are told to do. They can settle a conflict badly: read the result as you read any other work.

### The warning

As soon as volee sees two workers of a mission change the same file, it tells both of them who the other
is, and to agree. It has limits:

- **It covers one mission, in one project.** Two missions, or a session you opened yourself, get no warning.
- **It stops nobody.** The workers read it at their next step, and one at rest reads it when it works again.
- **It names files, not lines.** The two changes may well go together.
- **It comes while the work is under way.** If the first has already delivered, the second learns it on delivering.

volee can also say it earlier, when you start an agent whose task names a file that another task names.
[Two agents on one file](good-practice.md#two-agents-on-one-file)

## When you merge into your main branch

Your main branch may have moved since the agent started: you merged another mission, or a colleague did. **volee does
not tell you beforehand.** You learn it after `m`, then `y`:

- **Only on your machine:** volee says `Not merged, nothing changed: a conflict in`, then the files. Your folder is as it was.
- **On GitHub:** GitHub refuses, and volee shows its reason. The page of the pull request shows the conflict.
- **On another code host:** you merge there, so that is where you see it.

![A film made with volee 0.30.0. On a finished work, m then y ask for the merge. volee answers: Not merged, nothing changed, a conflict in README.md. The window closes, f opens another, a sentence asks the agent to merge main and settle the conflict, and it is sent.](../../../../public/films/conflict.webp)
*Look for _Not merged, nothing changed_. The rest is the git command that failed: you can skip it. Then `f` sends your request to the agent. A real agent, in a trial project. The film was made with volee 0.30.0: today you reach the work from To review (`R`, then `m`), and the frame around it changed. Once the work is open, the keys are those of the film.*

Then ask the agent to settle it:

1. Go back to its work: `R` (`shift` and `r`) opens To review, then choose its line.
2. Press `f`, and write what to do. For a project that is only on your machine:

   > Merge main into your branch, settle the conflict, run the tests, then commit.

   For a project on a code host:

   > Fetch, then merge origin/main into your branch. Settle the conflict, run the tests, commit, and
   > push your branch.

3. `↵` sends it. With several workers, the coordinator gets it, and passes it on.
4. The work comes back in To review. It has a new commit: read it again, `d` for the changes.
5. `m`, then `y`.

![A film made with volee 0.30.0. The same work is open again, with a new commit. Its summary says how the conflict was settled. After m then y, volee says that it is merged into main.](../../../../public/films/conflict-solved.webp)
*The agent worked for about a minute between the two films. You read its work again, then `m` and `y`: this time, it is merged. This film too was made with volee 0.30.0: today the work is opened from To review, and its keys are the same.*

**Read what the agent chose before you merge.** Here, one side said `npm` and the other `pnpm`: it kept `pnpm`, and asks you to
check. git cannot tell whether that is what you wanted.

On another code host, stop after step 4, and merge there.

**The agent has stopped?** `f` starts it again, on its conversation. **Its copy is gone?** Then `f` cannot reach it. Its branch
is still there if its work was not merged: start another agent, and ask it to merge that branch into its own.

**You would rather do it yourself?** Do it with git in the agent's copy, while the agent rests. `W` (`shift` and `w`) lists the copies.

**With automatic merging**, volee does not try the refused commit again, and the Journal (`J`, that is `shift` and `j`) says why. The commit that settles
the conflict is a new one: volee tries it by itself once the agent has finished, if your rules still allow it. In a mission, every
action asked for must also have a result.

## What git does not see

**Two changes can go in without a conflict, and not work together.** One renames a function, the other calls it by its
old name, in another file. git merges both without a word, and volee says nothing either.

Only the tests, or somebody who reads, can see it:

- After a merge, run your tests on the main branch.
- On your code host, make them required, on a branch that is up to date with the main one.
- Two goals that touch the same files? Merge the first before you start the second.

## Next

[Read and merge its work](read-and-merge.md), or [run a mission](run-a-mission.md).
