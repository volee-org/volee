# 0085. The work that is left goes to another mission with its agent

- Status: Accepted on 2026-12-30: the person accepted its content, and it ships in 0.32.0. In this
  version volee always asks first (see "Only on a yes, for now"). One practice of [0079](0079-volee-looks-after-good-practice.md)
  (5.17, `hand_over`). Rests on [0050](0050-a-mission-has-one-branch.md) (one branch per
  mission, moved forward only by a delivery), [0061](0061-missions-are-lists-of-actions.md)
  (a mission is a list of actions) and [0006](0006-evidence-before-destruction.md).
  Adds no proof to what closing a mission may delete ([0035](0035-closing-a-mission-tidies.md)).
- Date: 2026-12-30

## Context

A mission ends, or is about to be closed, while one of its agents still holds work that
was not delivered: commits on its work branch that the branch of the mission does not
have, or a branch of the mission that is not in its base. Often another mission that is
still open is where that work belongs: the next version, the mission that took over the
subject.

Until now the person had three ways, all by hand: keep the first mission open for those
commits, cherry-pick them elsewhere, or close and leave the worktree behind. Linking the
agent to the other mission (`volee link`) did not do it: its launch stayed of the first
mission, so closing that one closed the launch of the agent, kept its worktree in the
plan of the close, and `volee deliver` went on delivering into the branch that ends.

Two things must not happen: commits that move without anybody seeing it, and work that
is deleted because a mission closed.

## Decision

**The agent goes, with what it holds. No commit moves.**

1. **What is handed over.** A worker (never a lead or a coordinator) of an open mission,
   at rest, with no question, no wait and no action of its mission still in its hands,
   that holds at least one commit its mission did not get. Counted with git only
   (`rev-list`), and never from the words of an agent.
2. **What volee writes.** One record, in place: the launch of the agent says the other
   mission, the agent above it there, and that its own worktree delivers there; it keeps
   a mark of what it was (mission, parent, seat, objective, tip, number of commits, who
   asked, when). One action is added to the other mission, `Deliver what <agent> left of
   <mission>`, already in the hands of that agent, so that no letter takes it there.
3. **What the agent reads.** One text, once, at its next step, as every notice volee
   keeps aside for an agent: not a wake. It says what changed, that nothing was moved,
   and how its commits get there: `git merge mission/<other>` in its worktree (never a
   rebase, which would write again commits that may be those of a whole branch), the
   tests, then the ordinary `volee deliver`, a fast-forward of ADR 0050. A refusal of a
   delivery says the same to an agent that was handed over. The notice says the exact fact of
   who asked: the person, in volee; a lead, by its name, and then "not the person"; or
   nobody, when the setting the person chose did it. It says that volee wrote it. It does
   not say that the merge is allowed, and asks nobody to pass over a refusal: when the
   merge or the delivery is refused to the agent, it works around nothing, keeps its
   commits where they are and says `volee done --stuck`, so that the work shows as
   waiting for the person. That is a normal end, not a failure: a real trial on
   2026-12-30 saw an agent whose merge the auto mode of Claude Code refused, and one
   that asked the person first. The words were changed once after that trial, to say who
   asked, and are not tuned until a refusal goes away.
4. **What volee never does here.** It writes no commit, rebases, merges and pushes
   nothing, moves no branch, stops, starts and wakes nobody, closes no mission, and
   reaches no other repository. Nothing is deleted, and the hand over is no proof that
   work is elsewhere: closing the first mission still asks git, as before.
5. **The way back.** `volee mission handover <agent> --back` puts the record back from
   its mark, drops the action it was given unless it is done, and tells the agent once.
   Nothing is undone in git, since nothing was done there. It is refused when the first
   mission was closed since. Taken back once, that agent is never handed over by volee
   itself again, nor proposed: the person said no, and the command stays theirs.

**Which mission.** Only an open mission with a branch in the same repository. One whose
branch has all of that work already is not one: nothing is left to deliver there. It is
*sure* by one of two facts, and both are narrow on purpose. Its branch already holds
commits of **the work that is left itself**: what the agent holds beyond the branch of
its own mission, never what that mission delivered and another one then merged or
started from. Or an action there that **the person** asked, that is **still open**,
names an action of the first mission as `<mission>/<number>`. A word proves nothing: a
mission called `tests`, and "run the tests" asked elsewhere, is no fact. So an action of
the person that only has the name as a word, one that is done, and one a lead or an
agent asked, are each a hint: the mission is a *candidate*, the advice quotes that
action, and so is the only other open mission of the repository. Two sure missions, or
several candidates, are named and none is chosen. By itself, volee reads the state of
the agent again right before it writes, as the yes of an advice does.

**Never on to a third mission.** What an agent handed over to a mission delivers there
is in the branch of that mission, beyond its base: it is not work that the agent in the
folder of that mission left. So while a mission holds an agent that was handed over to
it, volee neither proposes nor does a hand over of the agent that sits in its folder: a
real run showed the advice "B ends ... C can take it" right after A was handed over to
B. The person's own command stays allowed.

**What the action says.** The action added to the other mission names who really handed
over: the person, the lead by its session, or volee by the setting; never the person for
what somebody else did. It is given at rest and on purpose without a wake, so it is not
taken for a turn that was cut while the agent has rested since before it: `volee mission
show` says "given by a hand over, no result yet". Once the agent left that rest, the
ordinary rules are its own again (one reminder, then "no result yet").

**What is written to git.** No ref, no index and no file of a worktree. Reading whether
a merge would conflict asks `git merge-tree --write-tree`, which leaves loose objects
that nothing refers to in the object store of the repository, for git to prune by itself.

**Who may.** The person, or a lead above both missions, by `volee mission handover
<agent> [<mission>]` (`--dry-run` says what would be done). The agent itself may not.

**The setting** (`hand_over`, class advised, read when a mission is finished as
`close_finished` judges it, before that close):

- `never`: nothing is said. The mission stays open with that work.
- `propose`: an advice of ADR 0079 (section 4) names the agent, what it holds, the
  mission and why that one. Its yes hands over as the command does, judged again.
- `look_after`, set apart by its name: volee hands over by itself only when exactly one
  mission is sure, everything is committed, the work is on a remote, and bringing the
  other branch in conflicts nowhere. Any other case is written once in the Journal with
  the reason and the command, and nothing is done. A general `look_after` proposes.

**Only by the command, in 0.32.0.** What ships: volee makes no hand over advice and
hands nobody over by itself, whatever the setting says. One named constant,
`volee_proto::hand::ONLY_BY_THE_COMMAND`, with its sentence beside it
(`WHY_ONLY_BY_THE_COMMAND`), which the settings window shows on the row of the practice.
The setting stays, is stored and is read as before; nothing is migrated. The command
`volee mission handover`, its dry run and `--back` are exactly as they were. Why: at the
release gate a real run handed an agent from a mission A over to B, the agent delivered
there, and the advice then proposed to hand the agent in the folder of B, with the whole
branch of B, over to a third mission C: the wrong agent and the wrong mission. A first
rule (no advice while B holds an agent handed over to it) was read and judged not sure:
its mark goes when that agent is released or taken back, while the commit stays, and the
advice would come again. That rule is kept, as it only removes advice, but it is not the
proof. What lifts the constant: a rule that hangs on a fact lasting as long as the commit
does (what a branch has beyond its base only by a delivery of a hand over is not work
left), with a test on that sequence after a release and after `--back`, and the round no
longer dropping an advice while a mission is only unread or not published.

**Only on a yes, after that.** When the advice comes back, volee always asks before it hands
work over. In the version that brings this, `look_after` proposes too,
even set apart by its name: one named constant, `volee_proto::hand::ONLY_ON_A_YES`, and
the settings window says why in one sentence (`WHY_ONLY_ON_A_YES`). The real trial where
the agent delivers by itself in the mission it joined passed once in three: in the two
other runs the auto mode of Claude Code refused it the merge, then `volee deliver`; it
worked around nothing, kept its commits and said that it was stuck, and the person
merged. Handing over alone would then leave work waiting where nobody looks. The day the
trial passes each time, that one line changes; the tests of what volee does alone run
with it off, and one test proves that with it on nothing is done alone.

Under the command and the advice, work that is only on this machine and a merge that
conflicts are said, not refused: the person decides with them in front of them.

**The agent that sits in the folder of its mission.** The first agent of a mission
works in the worktree of the mission itself, on its branch. Handed over, it stays
there, and what it delivers is that whole branch. The first mission then stays open,
and the advice says so: its folder is where that agent works, and closing it is the
person's. That folder is given to nobody else while the agent is there.

**The close of a finished mission** (5.14) is unchanged and reads the same facts: the
mission the agent joined is not finished while its action there is not done, so nobody
stops it; the mission it left has it no more among the agents a close stops.

## Consequences

- The person gets one line in the Journal for each hand over, with what was left, why
  that mission and the command that takes it back.
- The agent is not woken: it starts its action at its next turn. Somebody who wants it
  now writes to it. volee does not, because a wake is a cost nobody asked for.
- An agent whose launch names another mission than the folder it sits in is a new
  state. `volee deliver` already delivered into the mission of the record; the folder of
  a mission is now also held by the agent that was handed over from it.
- One agent alone and no mission: nothing applies, nothing is said. Two projects: each
  is read alone, and nothing crosses.
- The text the agent reads is one more thing volee writes to an agent. It is bounded as
  the others: once, at its next step, never a wake, and it says who asked and that volee
  wrote it.

## Alternatives considered

- **Cherry-pick or rebase the commits onto the other branch.** It writes commits again,
  under volee's hand, and loses the link with what was reviewed. Rejected: no silent
  move of commits.
- **Merge the first branch into the other by volee.** A merge is the person's, or a
  lead's they asked (ADR 0036), and a conflict needs somebody who knows the code.
- **Link the agent to the other mission** (`volee link`). The launch stays of the first
  mission: its close takes the agent with it.
- **Start a fresh agent in the other mission with the branch.** It pays a new context
  to deliver commits somebody else wrote, and leaves the first agent with nothing.
- **Do it at the close, without a setting.** It would impose one way of working. It is
  a choice among three, turned off alone.
