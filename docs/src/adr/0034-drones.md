# 0034. What an agent launched is shown under it, as drones

- Status: Accepted
- Date: 2026-12-18

## Context

volee showed an agent's subagents under it and nothing else. A command the
agent ran in the background, a monitor, a script it detached: none of it was
visible, so a coordinator waiting on `gate.sh` looked like the only thing at
work. The person asked to see everything an agent launched, below it, "like a
subagent". (The first cockpit called these drones: tower, pilot, wingman,
drone.)

Measured on Claude Code 2.1.352, on a test account, with hooks that only log:

- A subagent: `PreToolUse` of `Agent`, then `SubagentStart` and `SubagentStop`
  (known since 0.2).
- A background command (`Bash` with `run_in_background`): the `PostToolUse`
  carries `tool_response.backgroundTaskId` and the command in `tool_input`.
  Its end arrives as a synthetic `UserPromptSubmit` whose prompt is a
  `<task-notification>` with `task-id`, `status` and a `summary` such as
  `completed (exit code 0)`.
- A monitor: the `PostToolUse` of `Monitor` carries `tool_response.taskId`;
  each line it emits arrives as a `<task-notification>` with an `<event>`,
  and its end as `stream ended` with a `status`.
- `Stop` carries `background_tasks`, the exact list of what still runs when
  the turn ended (empty when all ended).
- A script detached with `nohup`, `setsid` or a trailing `&` has no hook at all
  and is reparented to launchd (on Linux, to pid 1 or the service manager of the user), but it keeps its environment. `ps eww` shows it
  for programs that are not Apple's own: it hides the environment of the system's
  `sh`, `bash`, `zsh`, `sleep` (measured: a copy of `sleep` shows it, `/bin/sleep`
  does not). On Linux `/proc/<pid>/environ` would be read the same way.
- `TaskCreated` and `TaskCompleted` never fired in `claude -p` (the task tools
  are not offered there); they stay out of this decision.
- For an AI without hooks only the process table exists.

## Decision

- **A drone is anything an agent launched that runs or ended a short while ago.**
  `UiAgent.drones` replaces `subagents` (the socket keeps the old name, so that a
  window older than the daemon still reads it) and each drone says its source (`subagent`, `command`, `monitor`, `program`), its
  state (running, done, failed), its age and, when volee can know it without
  reading a file Claude Code keeps for itself, its last line.
- **Commands and monitors come from hooks**, not from Claude Code's output
  files (ADR 0003): the start from the `PostToolUse`, the end and the failure
  from the task notification (a status other than `completed`, or an exit code
  other than 0), the last line of a monitor from its `<event>`, and the newest
  `Stop` closes a task it no longer lists. A subagent's own commands (the
  event carries `agent_id`) are its, not the agent's.
- **Programs come from the process table, for any AI.** A program is shown when
  it descends from the agent's process, or when it or one of its children says so
  in its environment (the drone is then the root of that tree: a `bash gate.sh`
  that Apple hides is found through the `python3` or `cargo` it runs):
  `CLAUDE_CODE_SESSION_ID`, which Claude Code sets, to its own session, in what
  an agent runs, decides alone; without one, for another AI, it is
  `VOLEE_LAUNCH=<launch id>`, which volee sets on every agent it launches (in the
  environment of the command, or of the tab). Only the top-most program is shown, tool wrappers
  (`sh -c` run by the agent, the shell snapshot), the agent's helpers (started
  with the session, `caffeinate`), the git Claude Code runs for itself to watch
  the repository (`git -c protocol.ext.allow=never`) with all that is under it and anything younger than three seconds are
  not. A program that stops running ended: the exit code is not in the
  process table, so how it ended is not known, and that is said (since 0.31.0; it was
  `done` before).
- **Said once.** The process of a command or a monitor the hooks told of is not
  listed again as a program: its shell is recognised by the command it runs.
- **An agent is itself a boundary.** What runs under another agent is shown under
  that one only, and what is older than the agent (the multiplexer it runs in) is
  never its doing.
- **A launch record that another agent carries proves nothing.** Claude Code's
  background service is shared by every background session and hands its own
  environment down: a session the person started with `claude --bg` after a worker
  of volee carried that worker's record, and so did volee's next worker (measured).
  That is why the session decides when there is one. For what says no session, once
  an agent that this one did not start carries the same record, only descent counts,
  and it stays so after that agent ended.
- **A detached script outlives its agent**: it stays listed, running, under the
  ended agent, as long as the agent is.
- **A cheap table, only when someone looks.** While an interface is open the
  process table is read every five seconds, without the command lines, which cost
  most: they are asked once per program, with both variables, when it is three
  seconds old. With no interface
  open it is not read at all. When it cannot be read, the last one stays.
- **One reader.** `volee_mux::process` reads the table for the daemon and for the
  closing of a mission ([0028](0028-closing-a-mission-tidies.md)).
- **Folded after a while.** Running drones are always listed; the last three that
  ended in the past five minutes stay; the rest fold into `N finished`
  (`.` lists them all).
- **The command the agent waits for** (since 0.31.0) is listed like the others. The hooks
  give the call and its end; its shell in the process table proves that it runs, because
  no hook says that the person allowed it. Without that shell its program is shown, as
  before. One that ended within three seconds is only among the last tool calls.
- **How it ended is only what something said** (since 0.31.0): `done`, `failed` with its
  code, `stopped`, or `unknown`: a task a `Stop` no longer lists, a program that went, a
  session that was cut, a command that ended after the left arrow (its code is lost: Claude
  Code says `-1`), or one the person cut with `esc`, which no hook tells. For that one, the
  process table says when, a few seconds late, and only while an interface is open. A failure stays among what runs until the agent launches something
  again or its turn ends.
- **A clear name** (since 0.31.0, [ADR 0071](0071-the-tree-is-the-only-screen.md)): what the agent
  said the command is for, else its program and its own argument. A command can hold a
  secret: its name shows no option, path, variable, address nor value, and the program
  alone when in doubt. The whole command stays in the daemon.
- **Bounded** (since 0.31.0): what runs, the failures that stay and the last five ends are
  sent, the others are counted.
- **What runs follows its agent** into its next session
  ([ADR 0063](0063-an-agent-keeps-its-role-in-a-new-session.md)) while the program it was started in runs.
- **Words.** The interface says "launched" (neutral), the code says drone.

## Consequences

- `gate.sh` run detached by an agent volee launched is listed under that agent,
  with its age. What it prints (`32 of 48 journeys`) is not: no hook and no
  file volee may read gives it, so the drone shows "alive for N minutes", not
  progress.
- Nothing tells the daemon that a program started or ended: it shows up to
  eight seconds late. A snapshot is published only when something in it changed.
- A detached script that runs only Apple's own programs (a bare `sh` loop of
  `sleep`) has no readable tag and is not found; one that runs anything else
  (`cargo`, `python3`, `node`, `tmux`) is.
- An agent that volee did not launch (a session of the person) has no
  `VOLEE_LAUNCH`: only what still descends from it is found. A script it
  detached is lost, which is stated, not guessed.
- The variable reaches a session volee starts in Claude Code's background
  (`claude --bg`), and what that session detaches (measured).
- Only a subagent at work holds a mission open. A command, a monitor or a program
  may never end (a development server): closing lists what still runs instead.
- Task lists (`TaskCreate`) are not drones: they are plans and stay in the
  transcript reading.

## Alternatives considered

- **Read the `.output` files of background tasks** for their last line:
  rejected, they are Claude Code's internal files (ADR 0003); the monitor's
  `<event>` and the summary give a last line without them.
- **A process-tree-only design**: rejected for Claude Code, where the hooks give
  the exact description, the failure and the end; kept for the others.
- **Match a detached script by working directory and command text**: fragile
  (two agents in one directory); the launch variable is exact when it is there.
- **Poll `claude agents --json` for tasks**: it lists sessions, not what a
  session launched (measured).
