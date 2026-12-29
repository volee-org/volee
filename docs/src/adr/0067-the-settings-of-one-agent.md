# 0067. The settings of an agent change while it lives

- Status: Accepted. Amends [0015](0015-launching-and-proposing.md),
  [0020](0020-ending-an-agent.md) and [0030](0030-reports-to-the-parent.md)
- Date: 2026-12-27

## Context

The model, the effort and the permission mode of an agent were chosen at its
launch and never again. To change them, the person had to stop the agent, find
its session id and type the command again, with its name, its settings file and
its brief; what was missing from that command was lost.

What Claude Code does, measured with 2.1.358 on real agents (`haiku`, then
`sonnet`), each case once unless said:

- No documented command changes these settings from outside while a session
  runs. A session takes them when it starts.
- Given options, `claude --bg --resume <id>` **starts a copy** under another id
  when the background service knows the session. Once `claude rm` took it out of
  the list, the same command **keeps the id**. The agent was away 2 to 9 seconds.
- `claude rm` on a session that did not start with `-w` left every file of its
  folder as it was, to the byte. On one that did, it removes the worktree when
  nothing holds it.
- A copy started again with `-w <folder>`, from the main checkout, keeps the
  conversation, and Claude Code goes on refusing git outside that worktree.
  Without `-w` that protection is lost. The old session stays, stopped. While
  the copy runs, `claude rm` and `ctrl+x` on the old one are refused; once the
  copy is stopped but listed, `claude rm` on the old one kept the folder.
- An unknown permission mode, or one the account does not take, is refused at
  once. **An unknown model is not:** the session starts, and its first turn fails
  (`StopFailure`, `model_not_found`).
- **A copy keeps the permission mode** of its conversation when it is started without
  `--permission-mode`: 12 of 12, with the settings file of its launch or without.
- **The process of a copy says nothing of it**: never the session it comes from nor its settings
  file, 12 of 12 (`claude bg-spare` in the 10 that were read whole). `VOLEE_LAUNCH` was there in 3 of 12, and proves nothing: the
  background service hands the one it was started with to anybody's session.
- **The transcript of a copy names every session it comes from**, the oldest first, the one that
  was copied last (`derived-from`; 12 of 12, 6 of them copies of a copy). It does so **after its
  first turn only**: 4 of 4 said nothing in the 30 seconds before it.
- A stop cuts the turn, the background commands and the question or permission
  that waits. Nothing starts them again.
- Another model reads the whole conversation again once, without its cache.
  Another effort did not, in one trial on `haiku`.
- A hook says the effort, the model and the mode of a turn. Before the first turn
  after a start, nothing does.

## Decision

- **The daemon stops the agent and starts it again**, to serve one request that
  was written down. It is an exception to "the daemon never starts an agent"
  ([0015](0015-launching-and-proposing.md)) and to "the client ends it"
  ([0020](0020-ending-an-agent.md)), beside the resume of a report
  ([0030](0030-reports-to-the-parent.md)): the change waits for a rest that can
  come hours later, when no interface is open. Nothing is typed. The exception
  holds under five conditions:
  1. The request was asked by the person, or by the lead above the agent for its
     **model and effort only**. The daemon reads who calls, not what the caller
     says, and in doubt it is not the person
     ([0059](0059-in-doubt-it-is-not-the-person.md)). It serves once, is shown
     on the agent, and can be cancelled until the last moment.
  2. The yes is about what was shown. When the agent runs something new that would
     end with it, or is in another session, nothing is touched and a new yes is
     needed. The end of the turn it waited for is expected.
  3. The stop comes only when the start is ready: the program, the folder on its
     branch, the brief and the options are there. When the start fails, the
     settings it had are put back **once**, and the person is told.
  4. What is written to the agent meanwhile is held, and handed over once, to the
     session it goes on in.
  5. The Journal says who asked, the stop, the return, the failure and the cancel.
- **No agent widens a right.** The permission mode and "the lead answers for it" are
  the person's, at the launch too. An agent does not change its own settings. A start
  gives again only what volee wrote down: the options it launches agents with, and the mode
  the person chose. The **kinds** of options are a closed list (the instructions file, a folder
  given with `--add-dir`, the effort, and the tools a lead does not have), checked when a launch
  is written and again when it is read. The file and the folder can be any absolute path: a lead
  already chose them freely at a launch before this decision, since it runs that command itself. **A hook shows a mode and gives none**, since any program of the agent can send
  one: when it says another mode than the one written down, none is given, and the
  conversation keeps the one the person set in it.
- **A mode changed in the session is not undone without a word.** The person who asks for a
  change reads, before the yes, the mode of today, the one they had chosen, and which one the
  agent comes back with. The mode they had chosen stays written on the launch, and the one the
  conversation was left in is written beside it: the same is said at each later change, until
  they choose a mode here. No start gives that mode on its own. A change names none, and the
  conversation keeps the one of the session. `volee resume` never names one, after a restart of
  the machine either: it is in the conversation
  ([0052](0052-resuming-the-agents-that-were-cut.md)). When a lead asks, the agent is not restarted: the change waits for the
  yes of the person.
- **A yes is given on a request of its own.** A change that waits for the person's yes, whoever
  asked it, is a request beside the questions and the permissions: counted, with the sound, the
  notification and the reminder ([0065](0065-an-agent-never-waits-in-silence.md)). It names what ends
  with the agent, and the yes holds for that and no more: it is asked again when something else
  runs. Only the person answers it, never a lead, even one that answers the questions of the
  agent, and a message to the agent is no yes. The agent itself waits for nothing: its messages
  and its reports go on.
- **What nobody could see is not said not to have happened.** After the stop, a list of
  Claude Code that does not answer, or that misses an agent whose process lives, leaves the
  change at its step, and volee looks again. "Not changed, it runs as before" is said only
  of an agent that was seen running. After a minute out of sight, the person is told, once,
  that it may be stopped, with the command that brings it back; volee goes on looking. A process is known by its number
  and its start: a number that is used again is not the agent.
- **When volee cannot read which agents it stopped, the Journal says it.** It has the stop and
  the end of each change, by session: an agent whose stop has no end is held before anything can
  start one, handed nothing and started by nobody. When the Journal cannot be read either, volee
  does not know, and holds each agent it launched. One that is seen running a minute later is
  free. The person is told once, in the Journal, which agents are held and why; the file is not written. Put right, it says who stays held. Moved away by the person,
  nobody is: what was chosen for one agent alone goes with it, and they are told so before.
- **A session is known by its id, never by its name nor its process.** The one that goes on is
  the first one, or the one `claude` answered that it started. That answer is a lead: the session
  must also be listed by Claude Code, in the background, in the folder of the agent, absent from
  its list before the stop and the start, and of no other launch. One of these missing, it is not
  followed.
- **The answer of `claude` outlives the daemon.** It goes in a file that `claude` writes itself,
  outside the group of the daemon: one for each try, readable by the person only, written down in
  the change before it is made, and removed once the change is over. No file: `claude` never ran,
  and the start is made. A file that is empty or cut does not say that nothing started: the
  session is then looked for by what its conversation says it was copied from, with the same
  conditions. Without either, volee does not guess: it starts nothing beside, and tells the person
  what it saw and the command that brings the agent back.
- **Another session that runs in the folder under the same name** may be the person's: it is not
  taken, not stopped, and none is started beside it. The person is told.
- **It waits for a rest:** no turn, no question, no permission, no subagent. A turn that
  failed is over, too. A
  background program does not hold it, or a page served for a day would hold it for
  a day: it is named before the yes, and ends with the agent.
- **The same session, or a copy.** The same id only when volee wrote down that it
  launched the agent without `-w`: a stop, `claude rm`, a start. With `-w`, or in any
  doubt, a copy with `-w` given again, and **never `claude rm`**. No force option is ever
  given. Leads and coordinators keep their id; workers go on in a copy.
- **`claude rm` only when the agent has no temporary file** (added for 0.32.0). Claude
  Code gives each background session a folder (`CLAUDE_JOB_DIR`, `~/.claude/jobs/<id>`),
  and its `tmp` is "Removed when the session is deleted"
  (<https://code.claude.com/docs/en/agent-view>): the `claude rm` of a change in the same
  session removed it, and a draft was lost that way on 0.30.0. So the same id needs one
  more thing: volee knows that folder and its `tmp` holds nothing, or is not there. When it
  holds something, or volee cannot tell, the agent goes on in a copy, which removes
  nothing: the old session is only stopped and its folder is left as it is. The window and
  `volee tune` say it before the yes, and the copy is told at its next hook where its
  files stayed, since Claude Code gives it another folder, empty. The folder is looked at
  again right before `claude rm`: an agent that wrote there since is started again as it
  was, nothing removed, and the change is said to have failed with that reason.
- **Looking in that folder is a narrow exception** to "volee reads none of Claude Code's
  own files" ([0003](0003-claude-code-integration.md)), like the names of
  [0023](0023-the-ais-of-the-machine.md). Its limits: the path is the one Claude Code gave
  the `SessionStart` hook of that session in its `CLAUDE_JOB_DIR` variable, which the hook
  relays, never one volee builds; it is taken only when the name of the folder starts the
  id of the session, since a process can carry the variables of another session; the
  entries of its `tmp` are counted at the first level, and no name and no content is read,
  shown, logged or stored; a folder that is not known or cannot be counted is taken as not
  empty; volee writes, moves and removes nothing there
  (`crates/volee-daemon/src/tune/temporary.rs`, and nowhere else).
- **An agent is one, whatever its session.** Its launch, role, mission, workers, reports
  and messages move to the copy before anything that was held is handed over. The old
  session is no agent any more: it is not shown, resumed, woken or written to, and does
  not hold a release or a close. It is the way back.
- **A change that waits goes with its agent.** Its mission closed, or the agent released, ended or
  stopped: the request is let go, its card leaves, and the Journal says why. It is asked again
  right before each start, since Claude Code can go on listing a session whose launch is over.
- **What was chosen for one agent follows it** wherever its conversation goes on: a copy, a
  `/clear`, the background ([0063](0063-an-agent-keeps-its-role-in-a-new-session.md)). Left behind, "the lead does
  not answer for it" would give way to the general choice, and a right would be widened without
  a word. A change asked before a `/clear` and not begun asks for a new yes.
- **From the stop to the return, nobody else starts the agent:** messages, reports and
  `volee resume` wait. No clock ends that: the end of the change does, and a daemon that
  starts takes it up again. The step reached is on disk before it is taken: a daemon that was
  killed in between finishes the change, or puts the agent back, when it starts.
- **A model is certain after its first turn.** Until then volee says "back, model to
  confirm". When that turn fails because the model does not exist, the settings written
  down right before the stop come back and the message that failed is handed over again,
  once. If that fails too, they are tried without it, and the person reads the message that
  was not handed over. Only the names Claude
  Code gives to its models are taken, and those that already worked here.
- **What is shown is what ran.** A turn wins over what was asked. What nothing says is
  "unknown".
- **"The lead answers for this agent"** is volee's own setting, over the general one
  ([0031](0031-the-lead-answers-for-the-person.md)): as for all, yes or no. It holds at once and
  restarts nothing. The brief of the agent said who answers, so it reads one line at its
  next hook, without being woken. When volee cannot read what the person chose, the lead does
  not answer.
- **What it does not do yet is greyed, with the reason:** another AI, a session in a
  terminal or a pane, which would close under the person, and an agent volee did not
  launch.
- `bypassPermissions` and `dontAsk` are not offered: the first asks nothing, the second
  refuses in silence.

## Consequences

Each change of a worker leaves one more stopped session in Claude Code's list. `ctrl+x` on an
old one, with a commit that is on no remote: the first press warned of uncommitted changes, the
next three removed nothing and said why, and the folder stayed (measured on 2.1.358). With
everything committed and pushed, two presses take the old session out, and what becomes of the
folder depends on the copy (once each): **it stays while the copy runs, and goes once the copy
is stopped**. What was pushed is safe, but the agent has no folder to come back to: volee says
so and starts nothing. The guide says to leave the old session where it is.

A file of settings the agent was launched with and that is gone is not given again, nor is
the change refused for it.

This rests on how Claude Code tells a copy from the same session, which it does not
document. A release of it can change that: the start is checked against its list, and a
session that is not the one expected is not followed.

A message handed over but not proven when the agent stops stays on the old session.

**Leads and coordinators now go on in a copy more often**: whenever they hold a temporary
file, and always when their session started before volee relayed the folder (an agent
launched by 0.31.0 or earlier, until its next start). Each such change leaves one stopped
session in Claude Code's list. That the variable reaches the hook of a background session,
and that the folder of a stopped session stays until `claude rm`, is read in the pages and
seen once on 0.30.0, not yet proven by a trial with a real session: until it is, the
doubt goes to the copy, which loses nothing.

**Words typed and not sent** in the prompt of the agent, in a terminal that shows it, are lost
(measured, 3 times out of 3). The window and `volee tune` say so before the yes, whatever is
open: volee does not see every terminal. The person who asks for a change sees what they
typed. A lead does not: its change waits while a `claude attach` shows
the agent, volee's live view included. A session opened from `claude agents` is not seen.

A copy whose answer was lost is only recognised once it had a turn, and nobody gives it one: its
messages are held. The person is told to look for it, to write it a word if it runs, and to
bring the agent back with the command only if it does not: the command alone could start a second
one.

A session that `claude` said it started and that is in no list, not even as stopped, is not taken
for one that did not start: put back then, there would be two of the agent. Nothing is started.
After a minute the person reads, once, how to look at it and the command that brings the agent
back. Its messages wait until it is seen, or until that command was run: the first session
running again ends the change.

No clock ends that doubt, so the person has a way out: once told, they can say that the agent
is gone. The sessions are listed once more, and any that runs in its folder, or that `claude`
said it started, is shown first; the word of the person holds for those and no other. The change
ends as failed, the Journal says that the person decided it, the messages that waited are not
delivered, and the agent counts as ended by them: nothing but a new message of theirs starts it
again. A search that is under way then stops at its next look, without judging what it saw: the
person does not wait for its end. No agent can say it. Until then the agent waits for the person: it is shown so, not as one
that starts. It still counts as running, so that nothing closes, tidies or starts it meanwhile.

A copy that Claude Code named and lists outside the folder of the agent is not followed until it is
listed there. The person reads that the agent is coming back, not that it is lost, and its messages
wait. One that would never be listed there would stay so.

Whether the agent was ended, or its mission closed, is asked right before each start, and not
once `claude --bg` works: an end noted in those seconds comes too late. The agent comes back,
is shown running, and can be ended again.

Given the name of a worktree that went, `claude -w` makes a new one from the base: the agent would
seem well there, without its branch. So right before each start, the one that puts it back too, the
folder must be there, be that worktree and be on its branch. Otherwise nothing is started and the
person reads why; when git does not answer, it is asked again later. The other way round, no
worktree is removed while an agent of it is held for a change or is being started again, and none is
started there from the last look to the end of the removal.

An effort and a model said by a hook are given again: they are no rights, and the person can
change them in the session. An agent could forge one, and so raise its own model or effort at
its next restart. That costs quota, and widens no right.

## Alternatives considered

- **Type `/model` in the session.** volee types nothing
  ([0015](0015-launching-and-proposing.md)), and `/model` opens a question.
- **`claude respawn`.** It keeps the id, takes no option, and starts with those of the
  launch.
- **The settings file of the agent, then a resume with no option.** The mode changes, the
  model does not. The effort only does through a variable that the programs of the agent
  inherit: a session one of them started with `--effort low` ran in `high`.
- **Know the copy by its process**, by the session it resumes or by `VOLEE_LAUNCH`. The first is
  never there; the second would take a session of the person for the agent.
- **Launch workers without `-w`.** They would keep their id, and lose the refusal of git
  outside their worktree.
- **The client does it, as for an end.** The change would be lost with the interface, and
  a client closed between the stop and the start leaves an agent stopped.
