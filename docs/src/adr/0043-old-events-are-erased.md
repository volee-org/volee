# 0043. Hook events are erased after 14 days, once what they said is stored

- Status: Accepted
- Date: 2026-12-24

## Context

The database kept every hook event for ever: 60 MB after a week of work, nearly
all of it the text of tool calls. A person who uses volee every day would carry
gigabytes of old commands and answers, on disk and in every backup.

But the events are also the only source of what an agent did, and an agent can
be idle for longer than any delay and still be there, with its last words
unread.

## Decision

- **Events older than 14 days are erased.** `history.days` changes it, and 0
  keeps every one. It is the time an event was received that counts.
- **The summary first** ([ADR 0042](0042-one-summary-per-session.md)). In one
  transaction, the summary of each session concerned is stored
  (`session_digests`), with the number of the last event it counts, and the
  events go. A daemon that starts later takes the stored summary, then the events
  after that number.
- **Nothing is erased while `config.lua` does not load**, a link that leads
  nowhere included. The defaults apply to
  the rest, but the file that cannot be read may be the one that says to keep
  everything. `volee daemon status` says why it is not used.
- **Nothing else is touched**: journal, missions, launches, questions, reviews,
  comments, descriptions.
- **A summary goes when its session is gone**: no event left, not in a listing
  that succeeded (ignored projects included), no open launch, silent for longer
  than the delay. When the sessions cannot be listed, every summary stays.
- **In small batches**: 500 events at a time, with a pause, a minute after the
  daemon starts, then every six hours. A failure is logged and tried again.
- **The space goes back to the disk.** New databases use SQLite's incremental
  `auto_vacuum`. One made before is written anew once, as soon as a tenth of
  it is free, after an erasure then; a failure is tried again at the next look.

## Consequences

- The schema is version 11: volee 0.22 and older refuse the database.
- On a 0.22.0 database of 84 MB covering 28 days, the file went to 22 MB in one
  pass, no field of any agent changed, before or after a restart, and the slowest
  hook sent meanwhile waited 0.1 s.
- Writing an old database anew needs, for a moment, the room of what is left.
- While a database is written anew, a hook waits up to five seconds, then is lost,
  and Claude Code goes on: on a file of about 1 GB (measured on 84 MB only) that
  can lose the hooks of a few seconds, once. Agents are listed as before.
- `volee events` shows two weeks. A permission answered in the terminal was never
  in the journal, so its trace goes with the events.
- A field added to the summary later says nothing of what was already erased.

## Alternatives considered

- **Erase by session, when it ends.** One that never ends is the one that grows.
- **Keep the events without their text.** Many rows for what the summary says
  in one, and each reader would have to know what is missing.
- **A limit on size.** What is kept would depend on how talkative the tools are.
