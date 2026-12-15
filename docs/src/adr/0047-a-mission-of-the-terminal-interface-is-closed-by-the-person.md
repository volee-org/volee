# 0047. A mission of the terminal interface is closed by the person

- Status: Accepted (amends [0043](0043-the-client-launches-agents-and-proposes-commands.md); for these missions, replaces what [0007](0007-missions.md) and [0032](0032-a-mission-is-merged-only-after-the-person-approved.md) say of closing)
- Date: 2026-12-15

## Context

A mission launched from the terminal interface is a set of launch records
([0043](0043-the-client-launches-agents-and-proposes-commands.md)): the
daemon links the sessions Claude Code lists to them. A new user trial found
two consequences. Nothing could close a mission, since the only closing
command acted on the 0.x registry. And once its sessions had ended, Claude
Code no longer listed them, so the mission, its lead and its workers left the
interface without a trace.

## Decision

- A mission is open from its first record until the person closes it. Only
  the person closes it (`x` in the terminal interface), with a line that says
  how it ended; the objective's first line when they write none.
- While it is open, its coordinator, its workers and who asked for it stay
  listed after their sessions end, as ended. An ended session is one the
  daemon saw listed and no longer does, or whose hooks say it ended or have
  been silent for a minute.
- Closing is refused while one of its agents, or a subagent of one, is
  working, or waits for the person: a permission, a question, a dialog, an
  error, or finished work not opened yet in this interface.
- Closing takes the records of the mission back and writes the mission, its
  day and its line in a table of its own. It touches no session, branch or
  worktree, and merges nothing. A session still running goes on, on its own.
- Closed missions are folded under the missions, as `closed (N)`.

## Consequences

The record of a mission outlives its sessions, and the list of open missions
says what the person still has to conclude. A mission nobody closes stays for
ever.

The refusal is a guard of the interface, not of the daemon: it rests on what
the person has read there, which the interface forgets when it quits. volee
cannot say what an ended session left unmerged: the Worktrees screen does.
The work of a mission is not checked against delivery evidence
([0011](0011-safety-and-delivery-evidence.md)) to close it, because closing
destroys nothing; removing a worktree still needs that proof.

An ended agent shows the branch it was last seen on while the daemon runs;
after a restart it shows none.

A session is recognised by its id. After `/clear` it has another one: the
record then reads as ended and the new session is on its own.

## Alternatives considered

- **Close by itself once every session ended.** The person would not know how
  it ended, and a restart of the machine would close every mission.
- **Close only when every branch is merged.** A mission may deliver a report
  and no code, and an abandoned one could never be closed.
