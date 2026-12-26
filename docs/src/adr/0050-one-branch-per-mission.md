# 0050. A mission has one branch per repository, and its workers deliver into it

- Status: Accepted. Amends [0006](0006-delivery-evidence.md) and
  [0028](0028-closing-a-mission-tidies.md): a coordinator may end one of its own
  workers and let its worktree go, when the work is proven in the mission's branch.
  Amends [0015](0015-launching-and-proposing.md): the daemon makes the mission's
  branch and worktree. Amended by [0061](0061-all-work-is-a-mission.md): a mission
  needs no coordinator in a session of its own.
- Date: 2026-12-24

## Context

Each worker had a branch and a worktree of its own, made by `claude -w`, and each
branch came to the person as finished work. A mission of five workers was five
branches to read, five merges, and conflicts found at the last one. Two workers
could change the same file for hours without knowing. Their worktrees stayed after
their work had landed. For the person a mission is one feature: one branch, with one,
two or more workers on it.

## What was measured

With git 2.56 and Claude Code 2.1.358, in a sandbox repository:

- git refuses to push into a branch that a worktree has checked out, also with
  `receive.denyCurrentBranch=updateInstead` given by `git -c`;
- `git merge --ff-only <commit>`, run in the worktree that has the branch, moves the
  branch and the files together. It refuses when the histories diverged, and when a
  file it must change has uncommitted changes there. Uncommitted changes in other
  files do not stop it and are left alone;
- `claude -w <name>` enters `.claude/worktrees/<name>` when that folder exists,
  whatever branch it is on. It then does not copy the files of `.worktreeinclude`;
- started from another worktree with `worktree.baseRef: head`, `claude -w <new>` makes
  its worktree beside the others, at the commit of the worktree it was started from,
  with the files of `.worktreeinclude`.

## Decision

### One branch per mission and per repository

The first worker launched in a repository for a mission makes the daemon create the
branch `mission/<name>` and its worktree, `.claude/worktrees/<name>`. The branch
starts from the default branch of `origin`, or from the local one when that has all of
it and more. The daemon copies there the ignored files that `.worktreeinclude` names,
as Claude Code does. It records the branch, the worktree and the base in the mission's
record, before it makes them, with the commit the branch starts at. A daemon that dies in
between leaves a branch the next launch takes up, if it is still at that commit; one that
moved since is somebody's work, and is not taken over. The files are copied once the place
is given, so that a large copy does not hold back the other launches.

A branch or a folder of that name that is there already is not taken over: volee cannot
tell whose work it is, and a closed mission of the same name may have left it. The launch
of the mission is refused before its coordinator starts, with the name of the branch and
the advice to choose another name; the launch of a worker checks again.

That branch is what volee shows: in the tree, in Worktrees, as finished work, to
review and to merge. It is shown on the coordinator, and is work to read only once the
coordinator and all its workers rest and nothing is left to deliver: it does not light up
between two tasks. A worker of such a mission is never
finished work of its own. With several repositories, the branches come one after the
other, in the order of the mission.

### Where a worker works

- **Nobody is in the mission's worktree**, it is clean and on the mission's branch: the worker works there,
  on the mission's branch. Its commits are the delivery, so it commits only what it
  tested.
- **Somebody is**: the worker gets a worktree of its own, from the tip of the mission's
  branch. Its branch is a detail: no screen shows it as one more branch.

The daemon gives the place, one launch at a time, from the records and not from the
sessions: two workers launched in the same second do not get the same place. A client that
records a launch gives no place and no branch: the daemon drops what it says of them. A
mission closed while a place is given stays closed, and the launch is refused.
The first worker keeps its place when a second arrives. Moving a session that works to
another folder is not possible, and nothing needs it.

A worker that gets a new task in the mission keeps its place.

### Delivering

`volee deliver`, typed by a worker, moves the mission's branch to the worker's last
commit. It takes no argument: the daemon knows the caller by its process, and the worktree
and the branch by its record. So only a worker of the mission delivers, only from its own
worktree, and never into another branch nor into the base. One delivery at a time:

1. nothing tracked is uncommitted in the worker's worktree;
2. the worker's commit descends from the tip of the mission's branch. Otherwise it is
   refused: the worker runs `git rebase mission/<name>`, settles the conflict, runs the
   quick tests and delivers again. The one who delivers second has the conflict;
3. the mission's worktree is on its branch, with no rebase, no merge, no git command and
   no staged change under way;
4. `git merge --ff-only` there. A file being changed there is refused by git, and the
   answer names the file and the worker, to be asked by message. A file git ignores there
   is not replaced either.

A refusal changes nothing. When the first worker commits while the second delivers, git's
own locks decide: one of the two is refused and does it again.

Never a merge commit, never a force. The worker of the mission's worktree is told
at its next hook that the branch moved, with how many commits and which files.

volee does not run the tests: it does not know which are the quick ones. The brief
asks for them before each delivery, and the review of the mission's branch reads what
ran.

### Not walking on each other

After each tool that may write a file (`Edit`, `Write`, `NotebookEdit`, and `Bash`, for
agents often edit with `sed -i`), and at each end of turn
from git, the daemon knows which files each worker of the mission changed and has not
delivered. When two of them have the same file, both are told which file and who has it,
at their next hook. Once per file and pair, until one of them delivers it. Two identical
files say nothing. The comparison is made after the hook is answered, so it slows no
agent down. Words nobody read yet are taken back when they are no longer true. Nobody is woken for that: a worker at rest is not writing, and reads it
at its next turn.

What a shell command writes is seen when the command ends. git is asked once the hook is
answered, and only for the workers of a mission.

The briefs say who decides. The coordinator says who touches what before it launches. A
worker tells the other one before it changes a file the other is changing. Two workers
settle a conflict between them, then the coordinator decides, never the person.

A worker's brief names its folder, and says that a path of the task in the main
checkout means the same file in its folder: coordinators copy the main folder into
the task (seen 2 times out of 10).

### No worktree outlives its use

A worker's own worktree is of use until **somebody says the worker is done**. A
session at rest may get another task, and one that Claude Code or a restart of the
machine stopped will be resumed: neither is the end. The end is one of these acts:

- the coordinator, or the lead above it, runs `volee release <worker>`;
- the person ends the worker (`space a k`) or closes the mission.

`volee release` ends the session, then removes the worktree. It asks for all of this:

- the worker is of the caller's own mission, or of one under the calling lead;
- it rests, with no question and no permission waiting, no message sent to it since its
  last turn, and nobody looking at it: no live view of volee and no `claude attach` is open
  on it. volee cannot see that somebody looks at a terminal it did not open. The interface tells the
  daemon which agent its live view shows (`live.looking`);
- everything is delivered: its last commit is an ancestor of the mission's branch, for the
  one in the mission's worktree too, which must still be on that branch;
- every condition of closing a mission: a clean tree, no ignored file that nothing else
  keeps, no program, no other agent, no lock of a live process.

When one is missing nothing is ended, and the answer says which. The branch goes by the
rule of [0035](0035-closing-deletes-proven-branches.md), its proof being the mission's
branch. The Journal says who released whom, and how to come back: the conversation is kept
by Claude Code, and the commits are in the mission's branch. The daemon does the same for
the worktree when the person ends the worker.

From the last look to the end of its worktree, the daemon keeps the session for the client
that releases it: nothing is handed to it and nothing starts it again. A message written in
between waits. A client that disappears loses it after 150 seconds.

A worker whose delivered worktree was removed from Worktrees is done too. One that is in no
list five minutes after it was given its place no longer holds back the finished work of the
mission, unless its worktree is there with something not delivered.

The brief tells the coordinator to do it as soon as a worker has no task left. The interface
says it too, on a worker that delivered and rests.

This changes one rule of [0028](0028-closing-a-mission-tidies.md): an agent ended another
only by closing a mission, on the person's word. A coordinator now ends a worker of its own
without that word, because it loses nothing: its work is in the branch the person reads, and
it has nothing to answer. The rest stays: a coordinator does not close its mission, ends
no other coordinator and no lead, and nothing at work is ever stopped.

The mission's worktree stays until the mission closes: it is where the person reads,
tests and merges. After the merge, closing removes it with its branch.

A worktree without a branch (`git worktree add --detach`, to check something) keeps no
work when its commit is in the default branch or in the mission's branch. Worktrees now
says that it can go, and `C` takes it. volee does not know who made it, so it does not
remove it alone.

A lock that Claude Code left (`claude session … (pid …)`) no longer keeps a worktree
when that process is gone.

### When the branch is gone

Closing a mission deletes its branch once proven, while a worker whose work nothing
proves stays, and started from that branch. Since 0.24.2 volee then compares the worker
with what the mission itself was compared with, and says that the branch it started from
is gone. That base proves nothing alone, not even that a commit which is in it landed:
the mission never had it. The person may agree to remove the worktree, or set the work
aside. Before, volee could not read such a worktree at all, and it stayed for ever.

### Missions opened before

A mission carries the new way in its record. One without it, opened by an older volee,
goes on as it began until it closes: a branch per worker, each one finished work. Nothing
is moved and no branch is made for it.

## A worker that only reads

It still gets a worktree. Working in the main checkout would be right only if it could
not write, and that holds only without `Bash`: `--disallowedTools=Edit,Write` leaves
`sed -i`, a build or `git checkout`. Without `Bash` it could not read the history or
run a test, which is most of what such a worker is for. Its worktree is cheap, has
nothing to deliver, and leaves at `volee release`.

## Consequences

The person reads and merges a mission once per repository. Conflicts are met during
the work, by those who made them. A worker of the mission's worktree sees files change
between two of its commands: Claude Code refuses to edit a file that changed since it
was read, but a build under way may fail once.

A worker at rest with uncommitted changes can hold back a delivery to the same file.
The refusal names it, and a message wakes it.

## Alternatives considered

- **A worktree for the mission with nobody in it, always.** Simpler to describe, but
  a mission with one worker, the usual one, would pay a second checkout and build.
- **Give the first worker a branch of its own when a second arrives** (`git switch -c`
  in its folder). It isolates better, but changes the branch of a session at work, and
  leaves the mission's branch without a worktree to read it in.
- **Workers push into the branch themselves.** git refuses it while the branch is
  checked out, and nothing would serialise them or tell the others.
- **Remove a worktree as soon as its work is delivered.** Its session, at rest, would
  lose its folder and could not take another task.
- **Remove it when its session ended.** A restart of the machine ends them all, and they
  are resumed in their folders.
