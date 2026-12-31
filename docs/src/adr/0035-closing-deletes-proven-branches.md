# 0035. Closing a mission deletes the branches and stops the programs it left, by proof

- Status: Accepted. Supersedes [0006](0006-delivery-evidence.md) on one point
  only, "volee never deletes a branch", and the line of
  [0028](0028-closing-a-mission-tidies.md) that says branches always stay,
  and its section on programs that seem left ("said, never stopped").
  Completed on 24 December 2026 for worktrees without a record (see
  "Without a record, the person says it"). What a close reads first is in
  [0083](0083-an-act-reads-again-before-it-acts.md).
- Date: 2026-12-24

## Context

Each worker gets a branch from `claude -w`. Closing a mission removed the
worktree and left the branch, so a repository collects `worktree-*` branches
whose content is in the base, and the person deletes them by hand, with `-D`
when the merge was a squash: git then checks nothing.

Agents also start programs that outlive them: a server, a watcher, a loop that
waits for a file. Closing named those it saw and stopped none. One detached
from its agent was not even seen.

## Decision

Closing a mission deletes a branch with its worktree when **all** of this
holds. Any doubt keeps it, and the account says why.

1. It is a local branch. volee never deletes a remote one.
2. volee recorded that it created it. The name (`worktree-<worker>`) is not a
   proof: anyone can make one. Right before a launch, volee checks that no
   branch has the name and writes that, with the time, in the launch record.
   The branch's reflog must then say that it was created once, between that
   time and the first hook of the session, which already runs in the
   worktree. In eight launches of December 2026 the creation always fell in
   that window, which was at most three seconds wide.
3. Its content is proven in the base, by the rule of 0006: part of it, a pull
   request merged into that base, or a squash or cherry-pick that leaves
   nothing to add. A base volee only guessed proves nothing, unless volee
   merged that very commit into it and git still shows it there.
   For a branch volee created, one more proof counts: a merged pull request
   **held** it. That is the branch of a worker whose commits went into an
   integration branch, which was then changed and squashed. All of this must
   be true: the tip of the branch is an ancestor of the head the pull request
   had when the forge merged it (what the forge says, never a local branch of
   the same name); the pull request is merged, into the same base; its merge
   commit is in the copy of that base from `origin`. volee reads the 100 pull
   requests merged last. And that head still holds the work: when undoing the
   branch there would leave one of its files as it is, that file was taken back
   before the merge, and the branch stays (0.23.0). Where undoing it conflicts,
   the file was changed again there, maybe after the work was undone: see
   below what is then asked for (0.24.2). When `gh` is missing or does not
   answer, or one point is uncertain, the worktree and its branch stay and the
   reason is said.
   Since 0.23.0 the commits may also have been **replayed** in that head, by a
   cherry-pick or a rebase: each commit of the branch the base does not have
   must then make the same change, to the byte, as a commit of that head, each
   one a commit of its own, merging the branch into that head must change
   nothing (what was taken back there since, or changed again at the same place,
   keeps the branch), and the other points hold as they are. `git cherry` is not used for this, since
   it ignores spaces. A merge or an empty commit in the branch keeps it.
4. No worktree has it checked out.
5. It still points at the commit that was proven. `git update-ref -d
   refs/heads/<branch> <commit>` compares and deletes in one step, so a commit
   that lands in between keeps the branch. Nothing is forced.

### A file changed again since

Until 0.24.1 a conflict counted as "changed again, so still there". It is not:
a pull request that merged a work, undid it, then wrote at the same place, or
that merged it with `-s ours`, conflicts too, and volee removed a worktree and a
branch of which `main` had not one line.

In the files in conflict, and only there, each commit of the branch must now
have at least 90 % of its lines left in the head the pull request had. A line
counts when the branch still had it at its tip, when it says something (a brace
or a blank does not), and as often as there are more of it than when the branch
started. One commit under that keeps everything. So does one with no line to
count there (it only removed lines, changed a mode or an image), a file renamed
since, a merge of more than two branches, more than 500 commits, and a git that
does not answer. volee says which file was changed again, and that the work can
be set aside, which keeps its branch.

This only adds to the proof: what was kept before still is. On 179 works found in
the last 98 pull requests of this repository, 152 were held before and 118 are
now. Keeping every conflict would have left 100. Most of the 34 have a commit
whose only line in these files was written again, as a version number is.

What can still go wrong, when the pull request took back only a part of a work.
The account gives the command that makes the branch again at its commit.

- In the files in conflict, up to 10 % of the lines a commit wrote, counted over
  these files together: 5 lines undone in one hide beside 60 left in another.
- With no conflict nothing is counted: one commit of two, at two places of a file,
  that a plain `git revert` undid leaves the file different, so the branch goes.
- What is no line that says something is not seen beside lines that are left: lines
  the commit removed and that were put back, an image it replaced, a commit made
  mostly of braces, blanks and lines the file already had.

Counting each commit in each file, with or without a conflict, would close the first
two. Tried on the same 179 works, it keeps 12 more (46 instead of 34), so it is
left for a later version.

An agent often moves to a branch of its own. That branch stays, volee did not
create it; the one its launch made is judged on its own and can go.

The worktree is judged apart from the branch. The proof by a merged pull
request that held the work also lets the worktree go when the branch in it is
the agent's own: the worktree is removed, the branch is kept, and the account
says that volee did not create it. Two more conditions, on top of those above,
for any worktree that goes by this proof:

- the launch volee recorded made the worktree: it is the worker's
  (`.claude/worktrees/<worker>`), and the first line of its own `HEAD` log,
  which git writes when it creates it, falls in the window of point 2. One the
  person made by hand, even at the same place, stays, and so does one without
  that line. In the 30 worktrees of one repository that line had the very
  second of the creation. A worktree an agent made elsewhere has no record,
  and stays;
- its `HEAD` is exactly the tip of its branch: a detached `HEAD` can hold
  commits nothing else keeps.

### Without a record, the person says it

A worktree made before 0.22.0, or made by an agent, has no record. volee said
"no proof that its work landed" of it even when a merged pull request held its
work, which was false: the proof was there, and what was missing is who made the
worktree. It now says both.

The person can then agree, in Worktrees, that such a worktree goes: `c` or `C`
says that volee did not note it, and shows the proof. Every other condition
holds, and is read again after the yes: the merged pull request holds the work
and still has it, `HEAD` is the tip of its branch, nothing is uncommitted, git
ignores nothing in it that nothing else keeps, no agent and no program is in it,
it is not locked. The pull request may also have gone into the default branch of
`origin` when the base is another branch, or a guess: that is where work ends.
Replayed commits do not count here. The branch always stays, so no commit
depends on that yes. The yes stands for the record, for nothing else.

It is the person's alone: closing a mission keeps such a worktree, and a lead is
refused.

`C` removes in one yes all that can go. Its window names each worktree that
goes, with its proof, and each one that stays, with the reason. The daemon
judges them one by one, each at its turn: one that changed since is kept, and
the account says so.

`--dry-run` and the window of `space a c` name each branch, and whether it goes
or stays and why, before the person confirms. The journal records the name and
the commit, with the proof (the pull request's number when that is the proof),
and both it and the account give the command that brings the branch
back: `git branch <name> <commit>`.

`c` in Worktrees still keeps every branch: it says so, and one key should not
come to do more than it did.

### Programs

A program is **proven** to be the mission's when it descends from one of the
agents being stopped, read before they are stopped, or when it carries both the
launch of one of the mission's agents (`VOLEE_LAUNCH`) and the session of one of
them (`CLAUDE_CODE_SESSION_ID`, which Claude Code sets in what a session
starts) and works in a worktree of the mission. A detached program keeps both
marks.

The place counts because a command of an agent can start a service of the
person's on demand: `gpg-agent` for a signed commit, `adb`, `watchman`, a build
daemon, a browser through `open`. It keeps both marks and serves everybody.
Those work in `/`, in the home or in a folder of their own: they are shown, not
stopped. So is a server an agent started and moved out of its worktree.

The launch alone is not a proof. Claude Code keeps one background service for
all `claude --bg` sessions, and hands the environment it was started with to
those a person starts by hand: measured, such a session carried the launch of
volee's worker. Once it is over, no living agent says that its script is not
the mission's. The service does not carry a session, and each program names the
one that started it. A program with only one of the two is shown, never
stopped; so are those of an AI that sets no session.

So volee gives each background session it starts a settings file of its own,
which sets its launch: otherwise it would carry the launch of the first agent
the service ran, and what it detached would only be shown.
When that file cannot be written, the session is not started and volee says why.
Nothing else rests on that launch: who calls volee and who an agent reports to
are read from its processes and its session.

A program that only works inside a worktree about to be removed is not:
it can be a person's shell.

Being proven is not enough. These are only shown, whatever they carry:

- Claude Code itself, volee, a multiplexer or a terminal, and what runs under
  one of them short of the agent. They serve several sessions;
- what another living agent runs under, is, or runs;
- the command that closes, and its ancestors.

When `ps` or `lsof` does not answer (each has a deadline), that is not "nothing
runs": no program is stopped, every worktree stays, and the account says why.
A session of an ignored project has no card, and its worktree stays too.

The plan can be minutes old when the person confirms. Right before the first
agent is stopped, the refusal of [0028](0028-closing-a-mission-tidies.md) is
judged again: an agent that went back to work ends the close, with nothing done.

The daemon may take ten minutes to remove a large worktree. When it does not
say what it did, the account says "not known", never "kept".

When Claude Code does not say which sessions run, nothing is proven. When one
of the mission's agents could not be stopped, no program is stopped either.

Once the agents are gone, each proven program that still runs gets `SIGTERM`:
that one process by its number, never a group, with its pid and start time and
the living agents read again right before. It has five seconds. One that still
runs is said to, and is never sent `SIGKILL`: the person has the pid. Only what
the person was told of is stopped; what appears between the plan and the close
is shown.

The others are shown with their pid and the command that ends one (`kill
<pid>`), for the person to run: volee has no option for it. A worktree where a
program still runs is kept, as before, and closing again takes it up.

A program that hides its environment (on macOS, Apple's own: `sh`, `sleep`,
`python3` from Xcode) and is detached from its agent cannot be tied to it. It
is shown when it works in a worktree of the mission, and not seen otherwise.
Neither is one started by an agent launched before 0.22.0.

## Consequences

A closed mission whose work landed leaves nothing behind when its workers
stayed on their own branch, and only the branches the agents made when they did
not. Branches of agents launched before 0.22.0 have no record and stay.

The commits of a squashed branch are no longer named by anything once it is
gone. git keeps them for a while (two weeks by default, `gc.pruneExpire`), and
the journal's command works during that time only.

## Alternatives considered

- **Stop whatever runs in the worktree.** A person's shell or editor would go.
- **Signal the agent's process group.** A detached program has left it, and a
  group can hold what somebody else started.
- **`SIGKILL` after a delay.** A database could be cut in the middle of a
  write; the person can do it knowingly.
- **Trust the name.** A person's `worktree-x` would go.
- **`git config branch.<name>.volee-created`.** Readable without volee, but it
  writes in the person's repository, and it can only be written after the
  branch exists, so a launch that fails in between leaves no trace.
- **`git branch -d`.** It refuses a squash, and `-D` checks nothing.
