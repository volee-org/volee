# 0030. The agent above another hears when it ends, fails or asks, and is woken

- Status: Accepted. Amended by [0067](0067-the-settings-of-one-agent.md): while an agent is
  stopped to change its settings, its reports wait, and it did not end. Amended in 0.33.0: a
  report three wakes could not carry is kept for the next turn of its parent, and the reports
  that wait for one parent have a limit
- Date: 2026-12-23

## Context

Between 2026-12-20 and 2026-12-23, three things went wrong in a real release,
all on the same seam: an agent and the agent above it lost track of each other.

1. A worker finished at 21:31; nothing told its coordinator, which waited six
   hours. volee showed the coordinator `working` the whole time: Claude Code
   listed it `status: idle, state: working`, and volee took the task state for
   what the process did.
2. A coordinator launched a worker and ended its turn. Its background session
   then stopped: Claude Code's supervisor retires a background session that
   rested 8 hours (`bg retire 3201b2cf: idle-prompt, idle 8h` in
   `~/.claude/daemon.log`). A message to a stopped background session is only
   queued: nothing woke it.
3. The worker asked its question with the question tool. volee held it for an
   hour, then only its terminal could answer it. Nobody looked; the release
   waited two days.

The worker had no brief at all, so nothing told it to report or where to ask,
and the lead could only follow by being asked: the briefs said "volee does not
wake you" ([0015](0015-launching-and-proposing.md), and
[0025](0025-roles-and-the-space-menu.md) for the notice of a role). The person
asked that no communication problem remain between worker, coordinator and lead,
and chose to have volee wake the parent.

## Decision

- **A report goes to the parent.** When a worker ends its turn and rests,
  fails, or waits on a question or a permission, volee makes a short report
  for the agent above it: its coordinator, or its lead when it has no mission.
  When a coordinator rests after all its workers rested, its lead gets one,
  but only once the coordinator has read what its workers' reports said: a lead
  told before that would hear "all is at rest" of a mission about to go on. A
  coordinator with no worker reports the end of its turn like a worker.
  The report says who, what happened, the branch with its added and removed
  lines, commits and uncommitted changes, the child's last words (the
  `last_assistant_message` of its `Stop`), and for a question the question,
  its choices and who answers it. It is signed `From volee`, says nobody
  typed it, and asks for no answer to volee.
- **No way of ending is silent.** A child whose process disappears in the
  middle of its turn (a crash, a kill) is reported as failed after a minute
  without a hook, even when Claude Code no longer lists it. One that rests
  without its `Stop` having reached volee (a lost hook, an interruption) is
  reported after that same minute. One that ends its
  turn with a background task still running is reported after 10 minutes, since
  a server it left behind may never end. A message a child sends to a parent
  whose session is stopped is only queued by Claude Code: volee quotes it in a
  report that brings the parent back.
- **It rides on the parent's next hook while it works**, as
  `additionalContext` of `UserPromptSubmit`, `PreToolUse` or `PostToolUse`, as
  the notice of a role does. Not `SessionStart`: Claude Code also restarts the
  process of a session at rest (an update of Claude Code does), and nothing
  then makes the session read what the hook answered. Every report that waits
  goes with that one hook. A hook sent from within a subagent of the parent
  carries nothing: its answer would reach the subagent only.
- **Never with a question.** The `PreToolUse` of `AskUserQuestion` or
  `ExitPlanMode` carries nothing: the parent would read it only once the person
  answered, and volee would say `delivered` meanwhile. The report waits, says why,
  and goes with the `PostToolUse` of that call, which proves the answer came. A
  question nobody answers leaves it waiting; one that is dismissed leaves it to the
  next turn; a session that stops is resumed as for any report. Limit: a tool called
  beside the question in the same message still carries it, and is read with it. So does a
  call that then waits for a permission.
- **A parent at rest is woken; a stopped one is resumed.** This replaces "volee
  never wakes a session" of [0025](0025-roles-and-the-space-menu.md), and the
  "volee does not wake you" said to a lead and a coordinator under
  [0015](0015-launching-and-proposing.md), for reports only. The wake uses the
  two paths of [0013](0013-merge-and-fix-requests.md): one line on the
  session's own socket when it runs, `claude --bg --resume <id> "<text>"` from
  its directory when it stopped. Nothing is typed into a terminal. A socket
  delivery is proven by the transcript (the report's nonce) or by the parent
  turning to working; a resume that exits well and shows in the transcript is
  proven, one that does not show is said so. A report handed over by a wake to a
  parent that rests a minute later, without a sign of a turn since, goes again,
  three times at most. Anything else is said *not delivered*, with the reason, in
  the Journal and on the parent's row.
- **A report three wakes could not carry is told later, not dropped** (since
  0.33.0; before, it was *not delivered* and never said). Three wakes that fail,
  or three that nobody read, end the wakes for that report, and nothing else: it
  stays among those that wait, and the next turn its parent does by itself reads
  it, as any report rides on a hook. It also leaves with the next report that
  wakes that parent, in the same letter, and `volee report now` tries it again.
  Meanwhile it is said as it is: the Journal says that no wake carries it any
  more and that its parent reads it at its next turn, the parent's row and
  Messages show it *not delivered* with the reason, `volee anomalies` lists it,
  and whatever counts on that parent takes it as not reached (a question its lead
  may answer goes to the person, a coordinator's rest is no longer held back by
  it). When that parent is a coordinator, its lead is told at once, as before. It
  is given up after 24 hours like any other.
- **What the person ended stays ended.** A session ended through volee (the end
  key, the close of a mission) is not started again to read a report, until
  someone opens it again and it does a turn. Nor, since 0.25.0, is one the person quit
  in its own terminal, until it is opened again: `/exit`, ctrl+c twice and ctrl+d
  give `SessionEnd` a reason that nothing else has (`prompt_input_exit`, measured on
  Claude Code 2.1.358). The report goes up instead: a
  coordinator's to its lead. A lead has nobody above it, nor has a coordinator that
  the person started, so its reports wait for it, a day at most. A session that stopped another way, by Claude Code
  itself, by `claude stop` or with its terminal, is resumed as before: they all say
  `other`, and volee cannot tell that the person meant it. In `claude attach` the same
  keys only leave the view: the session goes on. After `←`, which moves the
  conversation to a new session, or `/clear`, the reports go to the new one and the old
  one is never started again ([0063](0063-an-agent-keeps-its-role-in-a-new-session.md)).
  The same rule, at one place in the code, holds for
  the messages of agents ([0051](0051-writing-to-an-agent.md)) and for actions
  ([0061](0061-all-work-is-a-mission.md)).
- **Nobody is woken about a mission being closed.** Whoever closes it tells the
  daemon before stopping the first agent (`records.ending`) and when it is over,
  done or failed. The daemon takes this only from the person, or from a lead
  that may close the mission ([0028](0028-closing-a-mission-tidies.md)), and reads the caller as for an answer
  ([0031](0031-the-lead-answers-for-the-person.md)). Meanwhile the reports of its agents and about them stay; ten
  minutes later they leave anyway, since the one that closes may have died.
- **A wake is looked at again right before it leaves,** on what volee sees then:
  the ones before it may have taken a minute, in which a hook carried its
  reports, a question was answered or a mission was closed.
- **No wake without its mark.** What leaves is first written down. When the
  file cannot be written (a full disk), nothing leaves, or the same report would
  wake the same parent for ever; it waits and leaves once the file can be
  written. A `claude` command that does not answer is stopped after a minute, so
  that it does not hold back the other reports.
- **Guards.** At most one wake a minute per parent; a report waits 5 seconds
  so that the ones that follow it go in the same wake. Each report is about
  one event of one child and is said once (its key: the end of a turn by its
  `Stop`, a question by its card). A parent's own turn is never reported to it.
  The end of a coordinator's turn reaches its lead only when one of its workers
  did something since the last time and the coordinator rested after it, so a
  turn a report caused cannot make another report. A permission is told but
  never wakes by itself: only the person gives it. A closed mission reports
  nothing. A report that waited 24 hours, or whose parent Claude Code no
  longer lists, is *not delivered*; when that parent is a coordinator, its lead
  is told instead, as it is when three wakes could not carry a report. A report that no
  longer holds is taken back before it leaves: its question was answered, or
  its mission was closed (it must not resume a coordinator the close stopped).
  One taken back while its event still stands is said again, to who is above
  the child then.
  What ended before volee first made reports, or more than a day ago, is old
  news and is not reported: updating volee wakes nobody.
- **The reports that wait for one parent have a limit** (since 0.33.0): 50, a
  constant of the daemon (`WAITING_PER_PARENT` in `reports.rs`), not a setting.
  A parent that takes no turn for hours, under agents that end turn after turn,
  had hundreds of reports waiting, in a file read and written whole at each
  change. Over the limit the oldest are set aside, under three rules that make
  it lose no work: only a report that only tells (a turn that ended, a mission
  that rests) can be, never a question, a failure, a message, a permission, a
  stop by the quota or a report nobody could be told; the newest report of each
  agent always stays, so more than 50 may wait; and what is set aside is said,
  not lost: one Journal line each, on the agent it is about, with all its words
  (its branch and its last words are there), and one line in the next letter of
  that parent, which says how many, about whom, and where to read them. It
  leaves the file and is shown nowhere as a failure: nothing failed, and what
  that agent said last still waits.
- **The file is held in memory and written once a round** (since 0.33.0).
  `child-reports.json` stays one whole, current file, which other programs may
  read; it is still written whole when a report changes. The daemon reads and
  parses it once, and again only when somebody else wrote it. A round of the
  watcher writes it once at most, and not at all when it changes nothing; a wake
  adds one write, of its mark, before it leaves, and a hook that hands reports
  over writes that at once, before it answers.
- **A question never dies in a dialog nobody sees.** Its card stays in the
  person's For you while volee holds it, and its report reaches the parent.
  Only the person answers it, or their lead when they let it
  ([0031](0031-the-lead-answers-for-the-person.md)). When the hold runs out the terminal asks; volee
  keeps it under For you with "answer in its terminal", and the parent is told
  where to answer. A question a subagent's work goes past stays held: only the
  session's own next step shows that its dialog is over.
- **Briefs.** A worker launched by volee gets one: commit on its branch, end
  the turn with a short report (what, commits, tests, what is left), ask the
  parent by message. What only the person can decide is asked with the question
  tool since [0061](0061-all-work-is-a-mission.md), which replaces what this record
  said of it.
  A lead and a coordinator are told that volee reports to them and wakes them,
  so they end their turn instead of waiting. A lead and a coordinator
  ask the person as a worker does.
- **State is true.** A session whose process is at rest shows `idle`, whatever
  its task state says; one with no process shows `ended`.
- **The person decides.** `reports = { enabled = false }` turns reports off,
  `reports = { wake = false }` keeps them for the parent's next turn.

## Consequences

- A coordinator or a lead no longer waits on nothing: the end of a worker
  brings it back within a minute, even after Claude Code stopped its session.
- A wake spends a turn of the parent, and so the person's quota. The minute
  between wakes and the grouping bound it; `wake = false` removes it.
- A parent woken by volee can start more work. That is what the person asked
  for: the coordinator takes the next step without them.
- An AI without hooks gets no report in its context and cannot be woken by
  volee; its parent row still shows what waits.

## Alternatives considered

- **Reports at the next turn only** (option A of the framing): costs nothing
  and changes no decision, but a parent at rest learns nothing until someone
  writes to it, which is exactly what failed.
- **Only the person is told** (option C): the state of 0.21; the release
  waited two days on it.
- **Let the worker message its parent itself**: kept in the briefs, but a
  message to a stopped background session is only queued, and a worker that
  crashes or forgets says nothing.
