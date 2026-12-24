# 0042. The daemon keeps one summary of each session's events

- Status: Accepted
- Date: 2026-12-24

## Context

Every hook event is stored as it arrived, and what a session does is derived
from them: its last activity, its last stop, what it launched, its last words,
its first request. Each reader (the agents view, the interface, the reports to
parents, the descriptions) read the events again at each question, up to 500
per session, and each hook wakes them all. With 25 sessions and 84 MB of
events, four hooks a second cost 58 % of a core, and the daemon was nearly
always busy (`scripts/bench-daemon.py`, macOS, Apple M1 Max).

## Decision

- **One summary per session**, `Digest`, in one module
  (`volee-daemon/src/digest.rs`). It takes each event once, in the order they
  were stored, and every reader asks it. No reader interprets events on its own.
- **It equals a full reading, in any order.** Hooks arrive over separate
  connections: a notification can come before the start it tells of. What
  depends on order is decided when the summary is read, not when the event is
  taken. The old readers are kept in the tests, and compared with the summary at
  many moments of 300 made-up histories, stops before starts and clocks that go
  back included.
- **It is bounded**: a hundred subagents and a hundred background tasks, those
  that ended forgotten first.
- **It lives in memory.** A restart takes the events again, once; what an
  erasure of old events needs is stored with it.

## Consequences

- The same bench costs 1.9 % of a core, and 0.2 % when nothing happens (8.9 %
  before). Starting takes 0.1 s of processor instead of 1 s.
- A new fact about a session is a field of the summary, with a test that
  compares it.
- `events` on a card counts every event of the session, no longer the newest
  500 at most.

## Alternatives considered

- **Read less often.** Hooks would show late, and the cost would still grow with
  the history.
- **Better indexes.** The time went into reading and parsing payloads, not into
  finding them.
- **Write the summary at each event.** One more write per hook, for a start
  that costs a tenth of a second.
