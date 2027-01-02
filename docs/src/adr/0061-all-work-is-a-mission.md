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
  [0093](0093-one-subject-is-one-mission.md) (proposed) would add that two open missions of
  one repository never have the same subject, as they never have the same name.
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
   nothing running behind it, is reminded once per action. A question that ends its
   turn counts, the one the agent above has first included
   ([0065](0065-an-agent-never-waits-in-silence.md), point 11): a reminder would start
   a turn and end it. Then the action stays `doing`, said to have no result yet, and
   the person or the lead above may say that it is done. One whose turn was cut says
   the same after a minute, and is not reminded: the person may have cut it.
4. **What was asked starts when the agent is free; what an agent proposed starts
   only when the person or the lead above chooses it.** The record keeps who did. It
   is `doing` once its agent has it: the letter is proven, or the agent it was launched
   with is seen. When that does not come, it is still `next`, says why, and the lead is
   told: volee hands nothing over twice by itself, since the agent may have it.
   Somebody starts it again.
   Once volee said which agent gets an action, that one gets it and no other, even when
   another is free before. When the agent that was named cannot get it any more (released,
   stopped, failed, gone, or no longer of the model named), volee chooses again, and says so
   in the Journal and, when an agent started it, to that agent.
5. **The same agent goes on**, unless the action names a model or an effort that volee
   does not know to be its own, or cannot wait. A choice volee made from the words of a request never
   replaces an agent. The model never changes inside a session. A new agent gets the
   previous result in its task, and the previous one, when it rests with everything
   delivered, is released first, so that the new one works in the worktree of the
   mission. With several agents that can do it, it goes to the one with the least to do
   (what it does, and what already waits for it). When they have as much, what one of them
   proposed goes to that one, else to the one in the worktree of the mission.
6. **Whoever asked for the mission coordinates it**: the lead, or the person. A
   coordinator is an agent started for that, with `volee launch mission`, or one that the
   person, or the lead above the mission, links to it later. That one has the same rights
   and reads the same reports while it runs, and no agent gives itself this role. A mission
   has one coordinator at a time. When it leaves, the mission is again what it was. A worker
   that becomes the coordinator still says that its own action is done; it delivers no more
   from a worktree of its own (ADR 0050), and is told how what it left there gets out.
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
- **Ready** means that and more: volee saw all the tests pass on that very commit. Only a
  command that runs the whole suite, from a closed list, ended in the foreground at the
  root of a worktree, says so. `cargo test` without `--workspace` does only where volee
  is sure that the root is not one package among others. A part that fails is a failure; a part that passes, or any
  other form, says nothing. A failure holds until the files change or the whole suite
  passes. When the tests are not known, the release starts once whoever starts it read
  that (`--untested`, or the confirmation of the window).
- **A version is said to be released only when its release started here, and its tag came
  after**, on `origin` when there is one. Then its list is closed, and volee says that the
  mission can be closed. It closes nothing itself
  ([0028](0028-closing-a-mission-tidies.md)). volee does not say whose any other tag of
  that number is: the list stays open, and the release waits for another number. A
  release that is dropped before its tag is there did not start: a later tag is not its own.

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
- An agent ended on purpose, or whose mission is being closed, gets no action and no
  reminder, as it gets no report ([0030](0030-reports-to-the-parent.md)). A new agent
  does what waits, or whoever ended the first one, or the person, opens it again.
- Nothing new goes in a mission while it is being closed. A close whose program is gone
  is over.
- Closing a mission names what was asked, or chosen, and has no result, and waits for
  one word about all of it (`--undone`, or Enter in the window). volee does not say what
  became of that work. The close is refused, before anything is stopped, when an action
  is there that whoever closes did not see: close it again.
- **No mission is closed while an agent of it lives that the close does not stop.** Whoever
  closes says which agents it stops, and which it leaves (volee could not end them, and
  its report names them). The daemon holds the rule for every close, one mission or
  several, in the window or by a command: it reads the sessions of Claude Code and the
  running programs again before anything is stopped, right before it removes each
  worktree, and right before it writes that the mission is closed. An agent that came, or
  that somebody started again, keeps its worktree and its mission: close it again. One
  that was linked elsewhere since its launch keeps its worktree only. volee
  itself starts none again in a mission that closes. A session taken up outside volee in
  the fraction of a second that is left after the last look cannot be prevented.
- An agent is started only in a mission that is open, and two open missions never have
  the same name. The mission a worker opens takes the name of its repository too
  (`api-fix`) when another repository has something of that name.
- A lead links an agent into a mission, or out of one, only where it may start one.
  The person links any ([0025](0025-roles-and-the-space-menu.md)). A link counts only
  for the mission it was made for, not for a later one of that name.
- A script with no terminal (cron, launchd) may open a mission, and then adds nothing
  to it: volee cannot tell it from an agent
  ([0059](0059-in-doubt-it-is-not-the-person.md)). Earlier it could add a worker.
- Whoever asks for something with `volee fix` launches the first agent of a mission
  nobody coordinates, and only that one.
- The agent placed in the worktree of the mission may bring the published base
  (`origin/<base>`) into its branch, with `git merge`, never by a rebase, which would copy
  its commits there. Pushing, publishing, merging towards the base and deleting a branch
  need the person's yes, or the answer of a lead they let answer for them
  ([0031](0031-the-lead-answers-for-the-person.md)): a coordinator does it on that yes,
  a worker only for the release action it was given.
- **A branch is finished work, to read and to merge, once its agents rest and nothing
  asked waits to start** ([0050](0050-one-branch-per-mission.md)). What was proposed holds
  nothing, and the silence of an agent neither: one that commits and ends its turn, or its
  process, without `volee done` leaves work to read like any other, and its action stays
  without a result. That silence gives no right: no rule merges that work by itself, the
  release of a version still waits for that action, and closing the mission still asks
  about it. It holds no agent either: once volee noted it (after the reminder, or a minute
  after its process ended or failed), the next action goes to that agent when it can take
  it, else to a new one, and the first stays without a result until somebody says it. An action
  its agent did not receive hides nothing either, since nothing starts it again by itself: the
  work is there to read, and its merge waits for that action. The next action may also
  wait, for fifteen minutes at most and where the person chose so, while several whole
  test runs share the machine ([0079](0079-volee-looks-after-good-practice.md), 5.16):
  it stays a next action, shown with its reason, and one key lets it go. While something asked did
  not start, the first line of the terminal interface counts it (`1 next`).
  The branch of a version is there to read, and only its release merges it.
- An agent that only the person's word unblocks asks for it with the question tool, never
  in its text, which nothing shows them. A technical question goes to the agent above, by
  message. This replaces what [0030](0030-reports-to-the-parent.md) told workers and
  coordinators.
- `volee fix` writes to an agent, so it is refused to whoever volee cannot tell, with
  what to do, as in [0051](0051-writing-to-an-agent.md).
- **A request sent twice is done once**: it has a key, and a client that had no answer
  sends it again. The same words typed twice are two requests. An action whose agent is
  being launched is not started again before two minutes: then that launch is taken for
  dead, what it left goes, and its action waits for somebody to give it again.
- Words that copy the signature of volee are refused, as in
  [0051](0051-writing-to-an-agent.md).
- The daemon alone writes actions, versions and what goes with them. What a client
  says of them when it puts a record is not read.
- The daemon still starts no agent. The next action goes to the agent there as a
  letter: stored, handed once, proven. When it needs a new agent, the client that
  chose it launches it; with no client there it waits, says so, and the report to the
  lead names it.

- **A launch is under way from the moment it is asked for until its agent is seen**, or
  until it is sure that none comes. The preparation of its project is part of it. A launch
  is known by its id, never by its name: two may have one name. While it is under way:
  - it is not released, its mission is not closed, and the refusal says why. Either would
    say that something ended which is about to run;
  - its folder is taken, for another launch of the same name too;
  - the client asks the daemon again (`launch.starts`) right before it starts the agent,
    and starts nothing when the launch was released or given up, when the mission is
    closed or closes, when that agent runs already, or when its action is done or
    another agent's by now. One believed lost whose action nobody took does start, and has
    it again, also when it was asked for once more: whoever takes the place second is
    refused. A launch that names no action, written by an earlier volee, starts as before;
  - its action is not given again, `--now` included, and the refusal says why: that it is
    prepared, or may run, and where;
  - nobody else takes the place of its action, even once it is said missed, before
    somebody gives that action again.
- **What a new agent was asked for goes to no other agent in silence.** When its launch
  fails or brings nobody, the action stays asked, and says that the new agent was not heard.
  The coordinator, or the lead above when nobody coordinates, reads it once in a letter
  with the two ways to go on, which the Journal keeps for the person:
  `volee mission start <name> <number> --now` launches a new agent, and the same without
  `--now` gives it to the one that is free. If the first agent comes after all while nobody
  took the action, it has it, and a second letter says that nobody is to be launched. An
  action whose agent was closed on it is said and given again the same way.
  The person sees each of these actions in For you, under `NOBODY DOES IT`, and on the top
  line: at once with nobody above, else when the coordinator or the lead did not settle it
  within five minutes of that letter, the time a question has
  ([0065](0065-an-agent-never-waits-in-silence.md), point 11), or is stopped. It says what was
  asked, why nobody has it, and the answers. They launch a new agent, drop the action, or give it
  to an agent that is free, when one is; the release of a version opens its own window. It is no
  wait: no agent is held by it, and it makes no sound.

  The agent is taken for not coming two minutes after it was to start. volee only knows that
  it was not heard, and says no more: its tab may be open on a question, such as whether its
  folder is trusted. The letter says to look at that tab first: as long as its program is seen
  to run, volee refuses to launch another agent. One whose preparation failed or was stopped waits for the person, who
  gives it up before the mission is closed.

  A client that could not start an agent says so, and says whether its program was started
  without an answer: then the launch stays open, keeps its action, and is judged after two
  minutes as any other. Else it is closed at once. When Claude Code says for five minutes that
  an agent is starting, who is above reads it as a doubt, and not to give the action again.

- **An agent that comes late is told so at its first words.** Nothing seen from outside says
  for sure that no agent comes: a session in the background has nothing of its launch in its
  command. So volee does not guess longer: it judges the agent when it speaks. The hook of its
  own launch ([0059](0059-in-doubt-it-is-not-the-person.md)) runs before it reads its first
  prompt, and gives the daemon the session and that prompt. When the prompt is exactly the task
  volee launched it with, and that launch had no turn before:
  - its action is still its own, free, only said to go to somebody, or given to another new
    agent that read nothing yet: it does it, and its launch is open again if it was closed. The
    first that speaks has it;
  - another agent got it, by a letter or by its first words, or it is done, or was dropped, or
    its mission is closed: it reads why, and to change nothing and end its turn. Who is above
    reads once that it came too late;
  - its mission was closed and one of that name is open, or another one asks for the same, or
    another session of that launch read the same task and nothing says that it ended: volee
    does not guess. The agent works, and who is above is told. A session that was cleared and is
    asked the same again is the same agent, and nothing is said.

  Its launch keeps which action it was for by its mission, its number and when it was written:
  the number of a dropped action is given again. One launched by an earlier volee is not judged.

  An agent that read anything else first, or that was resumed, cleared or moved, is never
  judged, nor is one its hook does not prove. Of the first prompt, only the session and the
  time are kept, on the launch. Nothing is read from git or from the running programs before the
  answer.

  The agent is told, never blocked: a model may pass over these words, which is why who is above
  is told too. The hook waits one second. When the launches are held for longer, what it did not
  hear goes with the next hook of that session, most often `PreToolUse`, before its first tool:
  the words are read with the result of that tool, so that one tool may have run. With no daemon,
  or with hooks turned off, it works and nobody is told.

  A letter has one key for each thing it says, so that a daemon which dies in between does not
  say it twice. Only a reason that takes the place of another is said by a letter of its own.
  No letter tells that the launch of a release failed: whoever launched it reads that at once,
  and the release waits for a new yes.

  No letter says that something failed when somebody stopped the agent of an action before it
  read it, or gave up its launch. The coordinator, or the lead above, reads that the action
  waits and why, unless they did it themselves; with nobody above, the person did it, and
  nothing is sent. Nor is anything sent while the mission is being closed.

### Where it is kept

The mission stays the launch record of kind mission, now with its actions in its
body, and without a session when nobody coordinates it. The version of the database
does not change. The `session_id` of such a record is its own id, which no session
has: an earlier volee, which looks for the agent of a record by name when it has no
session, does not take the agent of the same name for a coordinator.

An earlier volee opens the database, shows these missions and keeps their agents,
branches and worktrees. A record it writes again loses its actions, which are still in
the Journal.

- **A mission that is over makes room, and is never closed by itself.** Read, with nothing asked
  left, its sessions ended and its work merged, it leaves the Tree and the birds: with every
  task a mission, they would fill with what is done. It stays listed, to close, and one
  yes closes all of them but those that would lose something.

## Consequences

- There is one way to start work and one place to read what was asked. A task in one
  repository costs no more than before: one agent, one worktree.
- A mission with one agent has no coordinator to wake for a report: its lead hears
  the agent directly, and its finished work shows on that agent.
- An agent must say when it is done. One that forgets costs one reminder, and never
  more: a second one would be the start of a loop. What it did is reported after the
  turn the reminder starts, and its mission is not said to rest before that, for a
  minute at most.
- When the first launch of `volee launch worker` fails, its mission goes with it:
  nothing was opened. Any other action whose launch fails waits for somebody to give it
  again, and the answer says how: what was asked with `volee fix` is not lost with a terminal.
- Work that nobody took ([0058](0058-work-nobody-proved.md)) is now in
  an open mission, which that decision refused. When nobody coordinates the mission,
  this work is all there is in it and nothing asked waits, setting it aside closes the
  mission with it, on the same yes. Any other open mission is closed first, as before.
- Linking an agent to a lead ([0025](0025-roles-and-the-space-menu.md)) used to be
  all there was to move. The only agent of a mission nobody coordinates now takes its
  mission along, so that no mission is left with nobody in it. A daemon that dies between
  the two writes leaves the mission where it was: linking the agent again moves it.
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
