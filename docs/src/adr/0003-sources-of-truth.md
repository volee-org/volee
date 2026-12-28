# 0003. Each kind of fact has one source

- Status: Accepted
- Date: 2026-11-06

## Context

No single source knows everything about an agent:

- hooks give rich, immediate events, only for sessions that have them;
- `claude agents --json --all` lists every Claude Code session of the machine
  with a coarse state, and is the documented way to read it;
- git knows worktrees, branches, commits and push state;
- the forge knows pull requests and checks;
- the transcript of a session knows why and how it did something, in a format
  of Claude Code's own that changes between versions.

## Decision

- Each source is authoritative for one kind of fact; a conflict is resolved
  by that rule, not by which answer came last.
- Hooks are `http` hooks (a `curl` command for `SessionStart`, which does not
  take `http`). `volee agents setup` writes them into the one settings file
  the person names, and only when run ([0022](0022-agents-hooks-at-account-level.md)); sessions volee launches get them through
  `--settings`. Hooks add to the person's own.
- `claude agents --json --all` is read every few seconds (`agents.poll_interval`)
  and reconciled with the events by session id.
- The state of an agent never waits for git. A listing takes a tenth of a
  second, git takes seconds over many agents, so the sessions are listed while
  git is read, one listing at a time. There is one snapshot, for the person and
  for whoever acts: the newest states, on the last numbers git gave. Until git is
  read again for an agent that moved, its work is not finished; one that came has
  no number, and one that ended is over at once and keeps its last numbers, which
  count as not read. A state never goes back to what an older reading had. A session
  left out of a listing ended only when the listing is complete, and when no question
  of its own is still open. What the daemon does by itself with the work of an agent
  (a report, the sound of finished work, the next action, a merge the rules decide)
  waits for that reading.
- An act of the person that a state allows or refuses (to merge, to release, to
  tidy, to set aside) waits for the reading that knows every state listed before
  it: it is judged on what the person saw, and never made on an agent that went
  back to work. When git does not answer in 30 seconds, or the sessions cannot be
  listed, it is refused, and names the repository that does not answer: they are
  read in turn, so it may not be the one of the act. The forge is asked in the same
  reading, so the refusal says "git or GitHub" and accuses neither. A fix request
  merges and removes nothing: it waits for no git.
- A close asks git before anything is stopped: when git is silent for a
  repository of the mission, nobody is stopped. Once the agents are stopped the
  close goes to its end; a worktree or a branch git does not answer for then
  stays, and the report names it.
- Only a yes of the daemon lets a close stop agents. It says yes or no in 8
  seconds; silence, a daemon that is off or one too old to be asked is no yes. The
  refusal says which, and the command that brings the daemon back. The end of one
  agent needs the daemon to say where it runs, and is refused in the same words
  without it. It asks for no yes: the person named that agent.
- Git and the forge are asked through the person's own `git`
  ([0005](0005-git-through-the-cli.md)) and `gh`.
- volee reads no internal file of Claude Code. Transcripts are the one
  exception, read by one module that skips what it does not understand and
  degrades to hooks and git ([0012](0012-finished-work.md)).

## Consequences

- A session without hooks is still listed, with a coarse state; a session with
  hooks is followed event by event, and its permissions and questions can be
  decided from volee.
- A change of Claude Code's internal files cannot break the list.
- Listing sessions costs a process start every few seconds, and at most one
  every 0.6 second while hooks arrive.

## Alternatives considered

- **Parse Claude Code's session files.** Cheaper and richer, undocumented and
  unstable.
- **Write the hooks into the person's global settings without asking.** Every
  session in detail, at the price of editing a file the person owns.
