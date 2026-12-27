# 0019. A mission is closed by the person

- Status: Accepted. Partly superseded by [0028](0028-closing-a-mission-tidies.md):
  what closing does to sessions and worktrees, and who may run it.
- Date: 2026-12-15

## Context

A mission is a set of launch records
([0015](0015-launching-and-proposing.md)): the daemon links the sessions
Claude Code lists to them. Once its sessions have ended Claude Code no longer
lists them, and a mission that left with them would disappear without the
person having concluded it.

## Decision

- A mission is open from its first record until the person closes it (`x`),
  with a line that says how it ended; the first line of the objective when they
  write none.
- While it is open, its coordinator, its workers and who asked for it stay
  listed after their sessions end, as ended.
- Closing is refused while one of its agents, or a subagent of one, is working
  or waits for the person: a permission, a question, a dialog, an error, or
  finished work not opened yet.
- Closing takes the records back and writes the mission, its day and its line.
  It touches no session, branch or worktree, and merges nothing. A session
  still running goes on, on its own.
- Closed missions are folded under the missions, as `closed (N)`.

## Consequences

The record of a mission outlives its sessions, and the open ones say what
remains to conclude. A mission nobody closes stays for ever.

The refusal is a guard of the interface, resting on what the person has read
there, which the interface forgets when it quits. Closing does not ask for
delivery evidence ([0006](0006-delivery-evidence.md)) because it destroys
nothing.

A session is recognised by its id. After `/clear` it has another one: since
0.26.0 the record goes on with it
([0063](0063-an-agent-keeps-its-role-in-a-new-session.md)).

## Alternatives considered

- **Close by itself once every session ended.** The person would not know how
  it ended, and a restart of the machine would close every mission.
- **Close only when every branch is merged.** A mission may deliver a report
  and no code.
