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
  git is read, one listing at a time. What the person sees and hears (an open
  interface, the sound, the notifications) takes the newest state on the last
  numbers git gave. Until git answers, an agent that moved has no finished work,
  one that came has no number, and one that ended stays as it was. What acts
  takes only a whole reading. An act that a state allows or refuses (to merge, to
  release, to close, to tidy) first waits for the reading that
  knows every state listed before it: it is judged on what the person saw, and
  never made on an agent that went back to work. When git does not answer in 30
  seconds it is refused, and says so: it is never judged on numbers of before. A fix
  request merges and removes nothing: it takes the newest state and waits for no git.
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
- For as long as git is read, the interface may show a state that `volee ls` does
  not say yet: the first shows, the second is for scripts and agents that act.

## Alternatives considered

- **Parse Claude Code's session files.** Cheaper and richer, undocumented and
  unstable.
- **Write the hooks into the person's global settings without asking.** Every
  session in detail, at the price of editing a file the person owns.
