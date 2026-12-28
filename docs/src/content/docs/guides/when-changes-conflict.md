---
title: When two changes conflict
description: Who settles a conflict, what volee tells you, and what to press.
---

**volee settles no conflict.** It warns, it refuses to merge, and it says which files are in the way. An agent
settles the conflict, or you do.

There is a conflict when two changes touch the same place of a file: git cannot know which one to keep.

## Between two workers of a mission

They all bring their work into one branch, the branch of the mission. The second to arrive has the conflict:

1. The first one's commits are in that branch.
2. The second delivers. volee refuses, because the branch has commits that this worker does not have. Nothing has changed.
3. The second takes these commits into its own copy, settles the conflict, runs the tests, then delivers again.
4. If the two do not agree, the coordinator decides. In a mission without one, they ask you.

You have nothing to do. When the work reaches you, its conflicts are settled.

**volee checks one thing here**: nobody delivers over commits they do not have. The rest, tests included, is what the
workers are told to do. They can settle a conflict badly: read the result as you read any other work.

### The warning

As soon as volee sees two workers of a mission change the same file, it tells both of them who the other
is, and to agree. It has limits:

- **It covers one mission, in one project.** Two missions, or a session you opened yourself, get no warning.
- **It stops nobody.** The workers read it at their next step, and one at rest reads it when it works again.
- **It names files, not lines.** The two changes may well go together.
- **It comes while the work is under way.** If the first has already delivered, the second learns it on delivering.

## When you merge into your main branch

Your main branch may have moved since the agent started: you merged another mission, or a colleague did. **volee does
not tell you beforehand.** You learn it after `m`, then `y`:

- **Only on your machine:** volee says `Not merged, nothing changed: a conflict in`, then the files. Your folder is as it was.
- **On GitHub:** GitHub refuses, and volee shows its reason. The page of the pull request shows the conflict.
- **On another code host:** you merge there, so that is where you see it.

Then ask the agent to settle it:

1. Go back to its work: `M`, then choose it under **TO READ** and open it with `↵`.
2. Press `f`, and write what to do. For a project that is only on your machine:

   > Bring main into your branch with git merge, settle the conflict, run the tests, then commit.

   For a project on a code host:

   > Fetch, then bring origin/main into your branch with git merge. Settle the conflict, run the tests, commit, and
   > push your branch.

3. `↵` sends it. With several workers, the coordinator gets it, and passes it on.
4. The work comes back under **TO READ**. It has a new commit: read it again, `d` for the changes.
5. `m`, then `y`.

On another code host, stop after step 4, and merge there.

**You would rather do it yourself?** Do it with git in the agent's copy, while the agent rests. `W` lists the copies.

**With automatic merging**, nothing is tried again for that commit. The Journal (`J`) says why it was refused.

## What git does not see

**Two changes can go in without a conflict, and not work together.** One renames a function, the other calls it by its
old name, in another file. git merges both without a word, and volee says nothing either.

Only the tests, or somebody who reads, can see it:

- After a merge, run your tests on the main branch.
- On your code host, make them required, on a branch that is up to date with the main one.
- Two goals that touch the same files? Merge the first before you start the second.

## Next

[Read and merge its work](read-and-merge.md), or [run a mission](run-a-mission.md).
