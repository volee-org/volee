# 0052. The agents that were cut are resumed when the person says so

- Status: Accepted. A worker is read again before it is said to have nothing left:
  [0083](0083-an-act-reads-again-before-it-acts.md).
- Date: 2026-12-25

## Context

When the machine restarts, every agent is gone. Their conversations, worktrees
and branches are still there, but the person has to remember who worked on what,
find each session id, and type each command with the right directory, name and
settings. Claude Code also stops background sessions at rest.

What Claude Code does, measured with 2.1.358 on real sessions:

- `SessionEnd` has a reason of its own for `/exit` and `ctrl+d`
  (`prompt_input_exit`), `/clear`, `/resume` and `/logout`. A signal, a closed
  terminal, `claude stop`, `ctrl+x` in `claude agents` and a service that shuts
  down all say `other`. A killed process says nothing.
- Claude Code's documentation says that it can stop the process of a background
  session finished or waiting, with nobody attached, for an hour or more, or when
  memory is low. It gives no other duration, and does not say what the hooks get.
- Such a stop leaves no `SessionEnd`. It was **observed once**, on a session at
  rest with nobody attached: its process was gone 8 hours after its last `Stop`,
  within 30 seconds, and no hook said so. That every such stop does the same is
  deduced: on a machine in use for eight days, no background session that ended
  alone had a `SessionEnd`; those that had one ended within two minutes of
  others, with the service. The shorter rest the documentation speaks of was not
  seen.
- `claude --bg --resume <id>` with no text wakes a session, which rests at its
  prompt. The conversation keeps the model and the permission mode; the
  effort is not kept, nor are the name and the settings file.
- A session the background service knows goes on with the options it saved.
  **Given any option, Claude Code starts a copy** under another id. It does the
  same when the session already runs in the background.
- For about four seconds after a session was killed, the service still takes it
  for running, although `claude agents` lists it without a process: a resume
  makes a copy (seen up to 3.9 seconds, 4 times out of 6 between 1 and 4
  seconds, never after 8). It sometimes brings the session back by itself.
- Two terminals can resume one conversation: nothing refuses the second. An id
  that does not exist "starts" too.

## Decision

- **Nothing resumes by itself.** volee says how many can be, and why each one
  ended. The person resumes one, or all after volee said how many sessions
  will start. An agent cannot: the daemon reads who calls.
- **Only agents volee follows are proposed:** launched by it, or linked. A
  session with no role cannot be told from the many short programs that run
  Claude Code; a link is enough to bring it in.
- **What the person ended is never proposed:** the reasons above, an end asked
  through volee, or "leave it ended" (`x`). Nor is an agent of a closed mission,
  a worker its coordinator released, or a worker whose work is merged and whose
  worktree holds nothing more. A worker on the branch of its mission
  ([0050](0050-one-branch-per-mission.md)) that delivered everything is
  proposed: only a release says that it is done. It goes on in its place.
  A message may still start a released one again (0051).
- **A worker with nothing left to do is not proposed** (since 0.24.1): git counts no
  commit of its own and no change, its last turn is known to have ended, without an
  error, a question mark in its last paragraph or a background program, and no message
  or decision waits for it. It is still in the lists, and `volee resume <name>` starts
  it. Cut in a turn, it is proposed, and so is it in any doubt: git says nothing, where
  it works is a guess, it was in another checkout too, or it had a branch of its own in
  a mission, whose delivered commits are no longer counted. A question without a mark is
  not seen. A lead or a coordinator is always proposed. One that just ended is proposed
  once git was read for it, a few seconds later: nobody knows before what it left.
- **"All" takes only the ends volee is sure of:** the machine stopped (its
  start time, against the last time the daemon wrote that it ran), others ended
  in the same three seconds, or it ended while the daemon ran without a
  `SessionEnd`, which every way the person has to end one leaves. Any other end
  with the reason `other` may be a `claude stop` or a tab the person closed,
  however long the session had rested: it is shown apart, and resumed only by
  name. So is a session whose end was heard by a volee older than 0.24, which did
  not note how it ended. So is a worker git says nothing of, and an end older than 14 days.
- **What cannot go on says why:** the directory is gone (it is never made
  again), the conversation is not on disk, a session of the same name runs in
  the same directory. It is said, not tried.
- **A yes that starts nothing says why by what volee reads then** (0.33.0). The
  agent is read again at the yes: when it runs by then it is said to run already,
  when git is being read for it the person is told to try again in a moment, and
  when nothing says why, that it cannot be resumed right now. Until 0.33.0 the
  reason came from a reading taken a moment before the one acted on, so an agent
  volee still proposed could be told "it has nothing left to do", which no rule
  had found: that rule only keeps a worker out of what is proposed.
- **One client, one process.** The client claims the agent from the daemon,
  under the same lock as messages and reports, so that no resume of volee's
  meets another. It then asks Claude Code whether the session runs, and does
  nothing when that is not known. After the start it looks again: a copy, or a
  second process, is stopped at once, and only the one it started. A session cut
  less than five seconds ago is waited for; if a copy starts all the same, it
  asks again three times, then says so.
- **The same agent.** One the background service knows is resumed with no
  option. Any other gets its name, the effort of its last turn, and, when volee
  launched it, its settings, instructions and limits, which the launch now
  records. The model and the permission mode are left to the conversation: the
  person may have changed them since the launch.
- **Always in the background,** with no text. The tabs of a multiplexer are
  gone after a restart, and any place can open a background session. It costs
  no turn until the person writes.

## Consequences

- An agent that ran in a tab comes back in Claude Code's background.
- A `claude stop`, a closed tab or a terminal application that quits with only
  one agent in it are not told apart: volee asks instead of guessing.
- A `kill -9` the person gives counts as a cut: like any killed process, it says
  nothing.
- Should Claude Code ever leave a `SessionEnd` when it stops a session at rest, that
  session is asked about, one by one, and not resumed with "all": the safe side.
- Two agents the person stops in the same three seconds outside volee count as
  cut. They are listed as such; nothing starts without a yes.
- When the daemon did not run, or the hooks are not installed, volee has less
  to say, and asks more.
- A person who resumes the same conversation in a terminal in the second volee
  does is seen just after, and volee's process is stopped. Two such processes
  can live side by side for that moment.
- A linked session started with its own `--settings` comes back without them:
  volee does not know them.
- A directory Claude Code was never allowed to work in could not be reproduced.
  What Claude Code answers then is shown as it is, and nothing is tried again.
- A restart is simulated in the journey by quitting every agent at once. The
  path that compares the start time of the machine is proven by tests only.

## Alternatives considered

- **Resume at login, or when the daemon starts:** a machine that restarts at
  night would spend the quota with nobody there, and could start again what
  the person had stopped for a reason.
- **The daemon starts them:** it never starts an agent
  ([0015](0015-launching-and-proposing.md)).
- **Put them back in their tabs:** the tabs are gone, and a wrong guess would
  open them in the person's way.
- **Send "go on" to each:** many were waiting for the person, not cut in a
  turn. `w` says it to those that need it.
