# 0083. An act reads again before it acts

- Status: Accepted, and applied in steps (see [Applied so far](#applied-so-far))
- Date: 2026-12-28
- Amends: [0013](0013-merge-and-fix-requests.md) (the merge),
  [0035](0035-closing-deletes-proven-branches.md) (closing a mission),
  [0052](0052-resuming-the-agents-that-were-cut.md) (who is proposed),
  [0057](0057-a-yes-answers-what-was-read.md) (what a yes answers)

## Context

The daemon keeps what git said of the folder of each agent, and whether its work is
finished. Screens read what is kept. So do three acts: the merge the person asks for, the
automatic merge, and the choice of the agents to resume. The merge reads the tip of the
branch again, not whether the agent went back to work. Nobody says that files are not
committed: "finished" never looked at them. They stay in the worktree, so nothing is lost,
but they are not in what was merged.

Delivering, releasing a worker, removing a worktree, setting work aside and removing a build
already read git again.

While agents work, all of it is read again about once a second, and `git status` is run for
each of them. Reading less often would cost less and make what is kept older, so the acts stop
relying on it first.

## Decision

1. **One function reads again**, when an act is about to be done: git in the folder of the
   agent, without what was kept, and the state of its session, from Claude Code's listing and
   its hooks. The three acts call it, and nothing else decides for them.
   - **"Not committed" is what Worktrees counts today**: tracked files that changed, and
     untracked files that git does not ignore. An ignored file never counts. So a stray file
     holds the automatic merge until it is committed, ignored or removed, as it already holds
     `volee deliver`, a release and the removal of a worktree. The Journal names what to do.
   - **The work of a mission is read as a whole**, where volee takes it for finished today: the
     worktree of the mission in that repository, whose branch is merged; the state of its
     coordinator and of every worker on that branch; and the folder of each worker that has
     one of its own, for what it did not commit or did not deliver. Another repository of the
     mission is not read: it has its own branch and its own merge. The other conditions of
     today stay (nobody is about to start, no action waits). What is new: a listed worker that
     has files not committed in its own folder counts. Today only its commits do.
2. **When it cannot read, the safest answer holds.** Nothing is merged. Nobody is said to have
   nothing left to do, nor to be merged already.
3. **The automatic merge does not go** when files are not committed, when the agent is
   working, or when somebody else in the same folder works or waits for an answer, and the
   Journal says why, once per tip and kind of reason (files, work, answer, reading failed), so that another number of files adds no line. This is not an attempt: the rule
   "once per tip" of 0013 counts merges only, or a branch held for a moment would never be
   merged. volee looks again every five seconds while it holds one: nothing else says that
   git answers again, or that a file is gone from a folder no agent is in. It does so on the
   last listing of Claude Code, at most five seconds old, and lists the sessions again only
   right before it merges: each listing has git read again for every agent. It is held no more
   once its agent goes on, or once somebody merged it. A daemon that stops writes no reason. A held merge is not left to the Journal alone: the work stays among what is to read
   in Messages, a reading that fails included, and its screen says why in one line. An agent
   that works leaves that list as today, and comes back to it when it stops.
4. **The merge a person or a lead asks for is refused while the agent works**, as today, and now
   on the fresh reading. Files that are not committed are said before the yes, and refuse
   nothing. The yes answers what was read (0057): if files appeared after the window opened,
   nothing is merged and the window opens again with them. If the agent went back to work in
   between, it is the same refusal, and the window does not open again. `volee merge` names the
   files in its answer, `--dry-run` included.
5. **A worker is read again before it leaves the list of those to resume**, not at each
   snapshot. The answer holds until what volee keeps of its folder changes.
6. **Closing a mission starts with a reading of the agents and of the worktrees**, for
   `--dry-run` and the window too. It adds no refusal, and keeps the one there is: when git or
   Claude Code's listing does not answer, nothing is closed and volee says so, because a close
   on what was known before could end an agent that went back to work. Each worktree is still
   judged again right before it goes (0035).
7. **A report to the agent above reads again too**: it is what that agent decides on.
8. **What is only shown may be five seconds old**: "delivered" on a card, an agent a closed
   mission left, the sound, the open points of a work, and when the automatic review starts.

9. **A repository that does not answer holds back only itself.** Repositories are read one
   beside the other. After two seconds without an answer, one gives its place up, and it is asked
   again later and later, or at once when somebody acts there. An act waits for git where it is
   made and nowhere else, and is refused with the name of that repository when it stays silent.
   For the work of a mission that is also in the folders of its workers, and the refusal names
   the folder where git was silent. After a long silence volee asks again once a minute at most,
   so that git answers again may be seen a minute later, unless somebody acts there.
   Merges take turns by repository. **What is merged is the commit that was judged**: the rules
   take the turn before they read again, and any merge, by the person and a lead too, is refused
   when the branch moved while it waited. When the daemon stops, it ends the git commands
   that only read for it, the search for a proof that work landed included: nobody would be
   left to stop one that hangs. A merge goes to its end.
   What refuses a merge at once, and a dry run, wait for no turn; a merge is judged again once
   it has its turn. One that was asked for while another one took the same branch at the same
   commit says that it is merged already. The base is not compared: the Journal does not keep
   it apart, and its line, which is shown, names it.
10. **What git said last stays on the screen, with since when it is silent, and no act rests on
    it.** An agent whose repository was never read is said to be so. The state of an agent comes
    from Claude Code's listing and waits for no git. Work that was finished stays to be read
    while git is read again, or is still asked whether a worker delivered, as long as nobody
    who did it did more.
11. **An act waits for ONE answer asked after it, not for a moment when git does nothing.** Slow
    is not silent: a `git status` of three seconds, in a very large repository, always answers.
    The act rests on an answer git gave to a question asked after the call, in each folder it is
    about, though git is at something else there. Those questions are asked next, before the
    others of the repository. In a folder where nobody works, any answer of its repository
    asked after the call will do: what removes a worktree or sets work aside reads it by itself.
    The question git is at when the act comes was asked before it, so its answer is of no use
    to the act, and it may hang for the thirty seconds git is given though git answers again
    to whoever asks now. Once that question has kept the place of its repository for two
    seconds, volee ends it, that one command alone, and asks what the act waits for at once.
    One that answers within two seconds is waited for, as ever, and nothing is ended while
    another act waits there, maybe for that very answer. Before this, a merge asked right
    after a silence waited what was left of those thirty seconds (27 in a measure).
    When nobody acts, a question is asked once for a listing, and a repository that took more
    than two seconds to read is left alone for as long as it took, one minute at most: that
    limit wins over the length of the reading. So git does not run there all the time, the
    others are not read more often for it, and its numbers are older. Only a reading nobody
    waited for opens such a rest, and only what was just read rests: whether a worker delivered
    is asked though the folders of the others rest. One that was silent is left alone at least
    as long as well, with the same limit.
    **Two things do not wait for the end of that rest**: an act, and an agent that ends its turn
    or delivers. Its folder, or the one of its mission, is read at once, before the others: this
    is what the person looks at.

### What the person reads

The refusal of today says two things at once ("it is working, or has nothing the base lacks").
Each case has its own words now. `<...>` is filled in. One file: "1 file is not committed", and
"It stays in the worktree and is not in this merge". For a mission, `<agent>` is the coordinator or the worker it is about.

File names come from the repository, so nobody at volee chose them. At most two are shown, each
cut at 60 characters with `…`, and control characters are replaced before anything is drawn or
printed. They are in the window only: never in the Journal, nor in a diagnostic log.

| Where | When | Text |
| --- | --- | --- |
| Journal | automatic merge, files not committed | `Not merged automatically, nothing changed: <n> files are not committed in the worktree of <agent>. Commit, ignore or remove them: volee looks again.` |
| Journal | automatic merge, agent working | `Not merged automatically, nothing changed: <agent> is working. volee looks again when it stops.` |
| Journal | automatic merge, somebody waits for the person | `Not merged automatically, nothing changed: <agent> waits for an answer. volee looks again once it has one.` |
| Journal | automatic merge, reading failed | `Not merged automatically, nothing changed: the work of <agent> could not be read again (<why>). volee tries again.` |
| Screen of the work, first line of LEFT OPEN | automatic merge held, whatever the kind | `Not merged automatically: <n> files are not committed in the worktree of <agent>.`, `Not merged automatically: <agent> is working.`, `Not merged automatically: <agent> waits for an answer.` or `Not merged automatically: this work could not be read again (<why>).` The line goes once the reason is gone. |
| Window of `m`, in yellow, above "No branch is deleted" | files not committed | `<n> files are not committed: <first>, <second> and <n> more. They stay in the worktree and are not in this merge.` |
| Message after `m`, no window opens, and after `y` | agent working | `Not merged, nothing changed: <agent> is working. Press m again when it has finished.` |
| Answer of `volee merge` and of `--dry-run` | agent working | `Not merged, nothing changed: <agent> is working. Ask again when it has finished.` |
| Same three places | it asks something, or a worker of the mission is starting | `Not merged, nothing changed: <agent> has not finished.` and the same second sentence |
| Same three places | nothing to merge | `Not merged, nothing changed: <base> has everything <branch> holds.` |
| Message after `m`, no window opens | reading failed | `Not merged, nothing changed: this work could not be read again (<why>). Press m to try again.` |
| Window of `m`, opened again after `y`, first line | files appeared since | `Not merged yet: files were written since you read this.` |
| Answer of `volee merge`, after the result, and of `--dry-run` | files not committed | `<n> files are not committed in the worktree of <agent>: they are not in this merge.` |
| Answer of `volee merge` | reading failed | `Not merged, nothing changed: this work could not be read again (<why>).` |
| Window of `A` and `volee resume`, beside the agent | reading failed | `git does not say where its work is` (the text of today) |
| Report to the agent above, in place of the changes | reading failed | `what it changed could not be read` |

### Applied so far

- The automatic merge (points 1 to 3), and points 8 to 11. In the interface, the cards and the
  list do not mark numbers of before yet (10): no act rests on them already.
- Not yet: the files named in the window of `m` and in the answer of `volee merge`, with the
  window that opens again (4), the workers to resume (5), the reading at a close (6) and the
  report to the agent above (7). Until then each refuses or says nothing when git is silent, and
  the merge asked for is refused on the last reading, made after the call.

### Reading less often, later

`git status` only in the folder of the session that moved, and the others every five seconds,
is a delivery of its own. It comes after this one is in use, and only if the count of the git
commands by kind still says that `git status` is most of their cost. Measured before and after,
by somebody who did not write it, on two binaries in turns under one load, at 4, 16 and 40
agents:

- the git commands a second, by kind, and their processor time;
- the processor time of the daemon and of what it starts;
- the time from a file changed by hand in the folder of an agent at rest to the screen;
- how long a merge, a list of the agents to resume and a close take: what reading again adds.

Each case has its test, and each fails before the change.

#### A first step, in 0.33.0

The count was made (`python3 journeys/perf.py --before <0.31.0> --volee <0.32.0> --count`, which
writes one line for each program a daemon starts): with 40 agents at work, `git status` was run
26 times a second by 0.31.0 and 58 times by 0.32.0, and it was nearly all of what the daemon
starts. Each reading asked every folder once in both; 0.32.0 reads git beside the listing, so
each listing got its reading, every 0.7 s where 0.31.0 made one every 1.25 s.

So the reading that follows a listing no longer asks a folder that answered less than two
seconds ago, while nothing shows that it moved: no listing shows one of its agents moving or
coming to rest since, and git keeps nothing new of it (its `HEAD` and the log of it, its index,
the refs of its base: read without a process, as the full facts already are). A commit, a
checkout, a file added and a merge into the base are seen at once as before; a file that is
edited and not added shows two seconds later at most.

This holds nothing for an act, nor for whoever asks for the agents now: both have every folder
asked, and an act still rests on an answer asked after it (11). Only the readings the daemon
makes by itself hold an answer. The folders of the others every five seconds is still not done.

#### A second step, in 0.33.0: where every agent rests

Counted the same way over one minute of rest with 40 agents (`--count --rest 60 --agents 40`), on
a loaded machine and on a calm one: 0.31.0 started 25.9 programs a second and this version 29.7,
`git status` being 5.9 then 7.7. Both ask each folder once at each round of the daemon, five
seconds apart; the rounds of 0.31.0 asked the folders one after the other and were late with 40
of them, and those that came after keep their pace.

So where every agent a folder is asked for rests, the answer of git holds for nine seconds on the
same conditions as above: the daemon's own round asks such a folder every ten seconds, not five.
An agent that comes to rest still has its folder read at once, a commit, a checkout, a file added
and a merge into the base are seen at once, and an act and whoever asks for the agents now have
every folder asked, as in the first step: the review of an agent, which runs git itself, too. The
price: a file the person edits by hand in the folder of an agent at rest, and does not add,
shows ten seconds later at most where it was five.

## Consequences

- A merge that is held says why, and goes by itself once the reason is gone.
- Each of these acts takes a few more git commands, and the listing of Claude Code. How long is
  measured, not guessed.
- An act takes one answer of git at least: where git takes eight seconds, up to twice as long,
  as it may be at another question when the act is asked. Where all the folders an act is about
  take more than half a minute together, it is still refused, with the name of the repository.
- While another repository of a mission is silent, nothing of that mission is merged by itself.
- A file may still be written between the reading and the merge. It is not in the commit that
  is merged, and it stays in the worktree.

## Alternatives considered

- **Read less often first, and fix what breaks.** What is kept would be older while acts still
  rely on it.
- **A reading in each act.** Three rules would drift apart, and one would forget the state of
  the agent.
- **Refuse a requested merge when files are not committed.** The person may know of them: a
  local file nobody will commit would block every merge.
- **Count a held merge as the one attempt of its tip.** A branch held for a moment would wait for
  the person for ever.
- **Let the person merge while the agent works,** at the commit they read. It took away a
  protection that exists: work under way is often about to change what was read.
