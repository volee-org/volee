# 0061. All work is a mission, and a mission is a list of actions

- Status: Accepted. Amends [0015](0015-launching-and-proposing.md) (every launch in
  a repository opens a mission or joins one), [0025](0025-roles-and-the-space-menu.md)
  (On their own holds only what the person started by hand),
  [0050](0050-one-branch-per-mission.md) (a mission needs no coordinator in a session
  of its own), [0051](0051-writing-to-an-agent.md) (the next action reaches an
  agent as a letter) and [0058](0058-work-nobody-proved.md) (setting
  aside the work of a mission that is only that). Keeps the rules of
  [0006](0006-delivery-evidence.md) (nothing is removed without
  proof) and of [0030](0030-reports-to-the-parent.md) (what the person ended stays
  ended), and applies them to actions.
- Date: 2026-12-26

## Context

volee had two objects for one thing. A worker was a task in one repository, with a
branch of its own and a line On their own; a mission was the same with a
coordinator in a session that did nothing but wait. What was asked of an agent was
nowhere once its first task was done: the next request was a message, a fix request
or a new agent, and nobody could say what was asked, by whom, and what came of it.
Several agents that found something wrong in the same repository each launched a
worker for it, and their branches met at the merge.

## Decision

1. **Every launch in a repository opens a mission or joins one**: a name, a goal in
   one line, at most one branch per repository.
2. **An action is one thing asked**: a goal in one line, who asked and when, an
   agent, a state (`next`, `doing`, `done`) and a result. It was asked, by the
   person, their lead or `volee fix`, or proposed by an agent of the mission.
3. **An agent does one action at a time and says when it is done**, with
   `volee done "<result>" --action <mission>/<number> [--next "<goal>"]...`. It is
   known by its process, as for `volee deliver`. Without the number, the action is the
   only one it ever had there: with two, the command is refused, since the result may
   be about the one before. One that rests without a word, with no question pending and
   nothing running behind it, is reminded once per action. Then the action stays
   `doing`, said to have no result yet, and the person or the lead above may say
   that it is done. One whose turn was cut says the same after a minute, and is not
   reminded: the person may have cut it.
4. **What was asked starts when the agent is free; what an agent proposed starts
   only when the person or the lead above chooses it.** The record keeps who did. It
   is `doing` once its agent has it: the letter is proven, or the agent it was launched
   with is seen. When that does not come, it is still `next`, says why, and the lead is
   told: volee hands nothing over twice by itself, since the agent may have it.
   Somebody starts it again.
5. **The same agent goes on**, unless the action names another model or effort than
   its own, or cannot wait. A choice volee made from the words of a request never
   replaces an agent. The model never changes inside a session. A new agent gets the
   previous result in its task, and the previous one, when it rests with everything
   delivered, is released first, so that the new one works in the worktree of the
   mission.
6. **Whoever asked for the mission coordinates it**: the lead, or the person. A
   coordinator is an agent started for that, with `volee launch mission`.
7. **The agent works in the worktree of the mission from the start**, since a session
   cannot be moved. The branch is shown once it has a commit or a change.
8. **An agent is called a worker once it wrote code.**
9. **On their own holds the sessions the person started by hand.** An agent launched
   by an earlier volee with no mission is said to be so, and stays where it is.

### A version is a mission

This holds in a repository whose latest tag is a version (`v1.2.3` or `1.2.3`),
unless `repos.<name>.versions = false`.

- `volee fix <repository> "<what is wrong>"` asks for one more action in the open
  mission of the next version, or opens it (`<repository>-0.25.1`) with one agent.
  Two calls at once make one mission with two actions. Without version tags, it opens
  a mission named after its subject.
- The mission holds its version apart from its name: the number may change until the
  release, the name and the branch do not.
- **The release is the last action, there from the start.** It never starts by
  itself: the person or the lead above starts it, and nobody else. That closes the
  list, and a later `volee fix` opens the next version. Dropping it puts it back to
  wait and opens the list again. Its task holds what was done, as the base of the
  changelog.
- **Nothing holds the release back** when nothing asked waits, nothing is in progress,
  the branch of the mission has something, everything there is committed, and the last
  tests did not fail. What was proposed holds nothing back.
- **Ready** means that and more: volee saw all the tests pass on what is there. Only one
  thing changes what it knows of them: a command that runs the whole suite, from a closed
  list of commands and options, that ended in the foreground, at the root of the
  worktree of the mission, or of another one that holds the very same commit. A part of
  the suite that fails is a failure, and one that passes says nothing. Any other form (a
  pipe, a variable, a script of the project) says nothing either. A failure holds the
  release back until the files change or the whole suite passes; volee names the command.
- When the tests are not known, the release may still start, once whoever starts it
  read that (`--untested`, or the confirmation of the window).
- **A version is said to be released only when its release started here, and its tag came
  after.** Once that tag is on `origin` (or here, with no `origin`), its list is closed,
  and volee says that the mission can be closed. It closes nothing itself
  ([0028](0028-closing-a-mission-tidies.md)). A release that stopped after its tag starts
  again.
- **volee does not say whose any other tag is**, made by hand, elsewhere or from a squash:
  "v1.2.1 is out, and this mission did not release it here: close it, or take 1.2.2". The
  list stays open, and only the release of that number does not start.

### Who may do what

| | The person | The lead above | The coordinator | An agent of the mission | Any other agent |
| --- | --- | --- | --- | --- | --- |
| Ask for an action | yes | yes | yes | proposes, with its result | `volee fix` |
| Start, drop, order, change the version, launch an agent in it | yes | yes | yes | no | no |
| Start or drop the release | yes | yes | no | no | no |
| Say that an action is done | yes | yes | its own | its own | no |

- `volee fix` gives nothing else: the agent that asked is not above the mission,
  even when it launched its first agent. Above it is the lead above that agent, else
  the person. Its words reach the agent that works as data, with who wrote them.
- What one agent reads of the others (the next action, what was done before it, the
  list of a release, the report to its lead) is quoted, each goal and each result with
  who wrote it, apart from what volee says. The text says that none of it is the person's yes.
- An agent ended on purpose, by the person or by its lead, or whose mission is being closed, gets no action and no
  reminder, as it gets no report ([0030](0030-reports-to-the-parent.md)), from the
  moment it is asked to end: the action still waits, and its answer says who stopped
  the agent. A new agent does it, or whoever ended the first one, or the person, opens
  it again.
- Nothing new goes in a mission while it is being closed: what is asked then is
  refused, with why. A close whose program is gone is over at once, and an agent it
  was to stop, which still runs 15 seconds later, is not said to be ended.
- Closing a mission names what was asked, or chosen, and has no result, and waits for
  one word about all of it (`--undone`, or Enter in the window). volee does not say what
  became of that work. The close is refused, before anything is stopped, when it does not
  name one of them, or when an agent is there, or on its way, that whoever closes did not
  see: close it again. Setting a work aside leaves its mission open when something chosen
  still waits.
- An agent is started only in a mission that is open: a name with no mission is
  refused, whoever asks, with the missions that are open there. A name that an agent
  still bears from an earlier mission is not free either. The mission a worker opens
  takes the name of its repository too (`api-fix`) when another repository has
  something of that name, and volee says so.
- A lead links an agent into a mission, or out of one, only where it may start one.
  The person links any ([0025](0025-roles-and-the-space-menu.md)), and only they
  link one to a mission that is not there. A link counts only for the mission it
  was made for: one that is older than the mission of that name says nothing.
- A script with no terminal (cron, launchd) may open a mission, and then adds nothing
  to it: volee cannot tell it from an agent
  ([0059](0059-in-doubt-it-is-not-the-person.md)). Earlier it could add a worker.
- Whoever asked for something in a mission nobody coordinates launches its first agent,
  and only that one: when the client of the first one died, the next `volee fix` launches
  it, two minutes later. Nothing else starts an agent in a mission, coordinated or not, by
  its record either.
- The agent placed in the worktree of the mission may bring the published base
  (`origin/<base>`) into its branch, on this machine, with `git merge` and never by a
  rebase, which would copy the commits of the base there. Pushing, publishing, merging towards the base and deleting
  a branch need the person's own yes: a coordinator does it on that yes, a worker only
  for the release action it was given.
- Once the release started, nothing else starts in that version, and a launch never
  starts a release: `volee mission start` does, which looks at what still waits.
- **A branch is finished work, to read and to merge, once nothing asked waits or is in
  progress** ([0050](0050-one-branch-per-mission.md)). What was proposed holds nothing.
  The branch of a version is there to read, and only its release merges it.
- `volee fix` writes to an agent, so it is refused to whoever volee cannot tell, with
  what to do, as in [0051](0051-writing-to-an-agent.md).
- Two open missions never have the same name: the second one is refused.
- **A request sent twice is done once.** It has a key, as a letter of
  [0051](0051-writing-to-an-agent.md): the one of a launch is its id. When the daemon
  stops before it answers, the client starts it again and sends the same request once
  more. The same words typed twice are two requests.
- A launch is written whole, the agent with its action. What a daemon that stopped
  halfway leaves, a mission with no agent and an untouched branch, holds no name: the
  next launch takes its place, and volee clears it after two minutes.
- Words that copy the signature of volee are refused, as in
  [0051](0051-writing-to-an-agent.md).
- The daemon alone writes actions, versions and what goes with them. What a client
  says of them when it puts a record is not read.
- The daemon still starts no agent. The next action goes to the agent there as a
  letter: stored, handed once, proven. When it needs a new agent, the client that
  chose it launches it; with no client there it waits, says so, and the report to the
  lead names it.

### Where it is kept

The mission stays the launch record of kind mission, now with its actions in its
body, and without a session when nobody coordinates it. The version of the database
does not change. The `session_id` of such a record is its own id, which no session
has: an earlier volee, which looks for the agent of a record by name when it has no
session, does not take the agent of the same name for a coordinator.

An earlier volee opens the database and shows these missions. It keeps their agents,
branches and worktrees. It does not know their actions, and a record it writes again
loses them: so does the record of a mission when it makes a branch in one more
repository, or notes a session. What was in the list is still in the Journal.

## Consequences

- There is one way to start work and one place to read what was asked. A task in one
  repository costs no more than before: one agent, one worktree.
- A mission with one agent has no coordinator to wake for a report: its lead hears
  the agent directly, and its finished work shows on that agent.
- An agent must say when it is done. One that forgets costs one reminder, and never
  more: a second one would be the start of a loop.
- When the first launch of `volee launch worker` fails, its mission goes with it:
  nothing was opened. Any other action whose launch fails waits again, and the answer
  says how to start it: what was asked with `volee fix` is not lost with a terminal.
- Work that nobody took ([0058](0058-work-nobody-proved.md)) is now in
  an open mission, which that decision refused. When nobody coordinates the mission,
  this work is all there is in it and nothing asked waits, setting it aside closes the
  mission with it, on the same yes. Any other open mission is closed first, as before.
- Linking an agent to a lead ([0025](0025-roles-and-the-space-menu.md)) used to be
  all there was to move. The only agent of a mission nobody coordinates now takes its
  mission along, so that no mission is left with nobody in it.
- A dropped action leaves the list, and the Journal keeps it.

## Alternatives considered

- **A coordinator for every mission.** It costs a session that waits, for a task one
  agent does alone.
- **A table for actions.** Cleaner to query, but it changes the version of the
  database, and an earlier volee refuses to open it. A mission has a few actions and
  is always read whole.
- **Let the daemon launch the agent an action needs.** It would work at night, but it
  is what [0015](0015-launching-and-proposing.md) keeps for the person and their
  leads.
- **Start what an agent proposed.** Agents propose more than anybody wants, and
  nobody would have asked for the work that follows.
- **Remind until the agent answers.** Each reminder is a turn, and an agent that did
  not understand the first one does not understand the third.
