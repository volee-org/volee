# 0044. The text of the messages between agents is shown, on demand

- Status: Accepted
- Date: 2026-12-24

## Context

volee showed that an agent had written to another, to whom and when, and never
what. The person who follows a mission wants to read what its agents say to each
other, and what volee told them, without opening each terminal.

The text was already there: the `PreToolUse` event of `SendMessage` holds it, and
the hook server stores every event as it comes.

## Decision

- **volee shows this text**, in the terminal interface, on this machine only.
  Nothing is stored that was not, and nothing leaves.
- **On demand.** `messages.between` reads the newest messages when the
  person opens the tab. A snapshot still says only to whom and when. The events
  that matter are found by a partial index, so that a reading does not cross the
  whole table.
- **The reports volee delivers are there too** ([ADR 0030](0030-reports-to-the-parent.md)),
  marked as volee's, from the agent they speak of. One that waits has not left: it
  is not shown yet.
- **The names are those of the list of agents**, or of the launch for a session that is
  gone. When two agents have the name a sender wrote, the message goes to that name
  and to no session.
- **A delivery is said only when it is proved.** Delivered: a turn of the receiver started
  with these words, or a hook carried the report. Failed: the call failed, or
  Claude Code answered that it did not send. Everything else is *sent*: Claude Code
  puts the message in an inbox, and an agent at work reads it in the middle of its
  turn, which no hook tells.
- **It follows `history.days`** ([ADR 0043](0043-old-events-are-erased.md)): a message is gone
  with its event. The reports made before that go too, but the newest of each parent, which
  the list of agents shows.
- An ignored project shows nothing here either.

## Consequences

- Whoever can read volee's state directory could read these texts before, and still
  can. They are now also on the screen.
- What subagents write to one another inside a session is shown under the
  session.
- Other AIs than Claude Code send nothing this way: they have no message here.

## Alternatives considered

- **Put the texts in the snapshot.** It goes to every window at each change.
- **A table of messages.** A second copy, with its own retention to keep right.
- **Read the transcripts.** They are Claude Code's own format, and
  [ADR 0012](0012-finished-work.md) allows it for the work screen only.
