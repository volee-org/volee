# The daemon

One daemon per user holds the state
([ADR 0002](../adr/0002-one-daemon-holds-the-state.md)). Commands that need it
start it in the background; `volee daemon run` runs it in the foreground.

## The socket

Clients speak JSON-RPC 2.0 over a Unix socket (mode `0600`, in a directory of
mode `0700`). The protocol is an internal interface between the parts of one
`volee` binary, not a public API. The interface subscribes to a **snapshot**:
the daemon publishes a new one only when it differs from the last, so there is
nothing to redraw while nothing changes.

Any process of your user can reach the socket. That is the trust boundary:
whoever can run programs as you can also decide in your place.

A client may leave before its answer: a terminal closed, a command cut. What it asked for
that acts (a decision, a merge, a message, a change of a mission) goes to its end, and the
Journal says how it ended. Who asked is read when the request arrives; when nobody can be
named, it is refused, and the Journal says so. Readings, and what is held for the client
alone, end with it. A daemon that stops gives what it is doing two seconds,
then writes in the Journal what it cuts.

## Agents

The daemon lists Claude Code's sessions with `claude agents --json` every
[`agents.poll_interval`](../content/docs/reference/settings.md#agents) seconds, and again
shortly after a hook event. git is read after each listing, on its own: a
state shows as soon as it is listed, and what acts on the work waits for git.
Each session is joined to two other sources
([ADR 0003](../adr/0003-sources-of-truth.md)):

| Source | Gives | Joined by |
| --- | --- | --- |
| `claude agents --json` | Name, state, what it waits for, process, directory | |
| Hook events | The newest event, when it last acted and last stopped, its last tool calls in words, subagents, commands and monitors | session id |
| Process table | The programs an agent launched that still run (any AI), by descent or by `VOLEE_LAUNCH` ([ADR 0034](../adr/0034-drones.md)) | process id, launch id |
| git, in the session's directory | Repository, worktree, branch, base, commits ahead and behind, uncommitted changes, merged or not, diff summary | directory |

A session outside a repository is never given a git command. For one inside,
each reading runs one cheap `git status`; the full facts are read again when
the branch, the commit, the index or the base moved, or after a minute. A
reading the daemon makes by itself after a listing skips the folder that
answered less than two seconds ago, while no listing shows its agent moving and
git keeps nothing new of it, and for nine seconds where every agent of the
folder rests, which is asked every ten seconds; a reading somebody asks for, and
an act, skip none
([ADR 0083](../adr/0083-an-act-reads-again-before-it-acts.md)).

A listing that fails or changes shape keeps the previous agents and says why.
A directory git cannot read gives an agent without git facts.

### Finished work

The `finished` [rule](../content/docs/reference/rules.md) decides. The built-in one says an
agent has finished work when it is not busy, its newest sign of life is a stop
that came after its last activity, and its branch has at least one commit the
base does not have, even as a patch, and is not merged.

A merge is recognised from history (the last tip seen with commits of its own
is now part of the base, a memory kept in the database) or, after a squash,
from the pull request merged at that tip. When neither can tell, the work
stays finished and says so.

## Held decisions

A `PermissionRequest`, for a tool or for `AskUserQuestion`, is not answered at
once. The daemon **holds** it until you decide, while Claude Code shows its own
dialog ([ADR 0010](../adr/0010-held-permissions-and-questions.md),
[0027](../adr/0027-question-through-its-dialog.md)). A connection written
before 0.20.0 also holds the `PreToolUse` of `AskUserQuestion`, for the delay
`held_question_timeout`.

| What happens | Answer to Claude Code |
| --- | --- |
| Allow, optionally with a suggested rule | allow, with the permission update |
| Deny, with a message | deny, and the message the agent reads |
| Answer a question | allow, with your answers |
| The terminal answers first | nothing; the request leaves volee |
| The hold runs out | nothing; Claude Code's own dialog stays or appears |
| Claude Code closes the connection, or the daemon stops | nothing; Claude Code asks in the terminal |

The hold of a permission is `hooks.permission_timeout`, that of a question a day, or
the same when it is longer. `volee agents setup` writes the longer of the two into the
hook entry. A question whose hold ended, or that was held when the daemon stopped, is
not lost: the hook events say that it was asked and not answered. It stays in the
snapshot (`lapsed`), with whether volee can still carry an answer, as a message of the person
([ADR 0065](../adr/0065-an-agent-never-waits-in-silence.md)).

An agent that waits for the person in its words has `waits_for_person` in the snapshot:
what it declared with `waits.declare`, or what the daemon reads in the last message of
its turn (`waits/words.rs`, a pure function).

Questions asked with [`ask_human`](../content/docs/reference/mcp.md) are stored and wait
without a limit. When no interface is open, or none has the focus (`ui.focus`), the
daemon sends a system notification for each new request and each new wait. Whether or not one is open, it plays a
sound for a new question ([ADR 0032](../adr/0032-sound-when-an-agent-needs-you.md),
[`sound`](../content/docs/reference/settings.md#sound)).

## Rules

Lua never runs on the daemon's async loop. A worker thread owns the loaded
rules, one set per repository, and a caller waits a limited time: a late answer
counts as the safest one, and the worker is replaced. Files are read again when
they change, and evaluations are cached per branch tip.

A repository's file is not trusted unless your own file says so: the rules are
then evaluated with it and without it, and the higher risk and your own merge
answer win ([ADR 0009](../adr/0009-lua-config-and-rules.md)).

The rules feed the finished-work test, the risk and its reasons, the review
plan, the automatic merge and the hold of questions. You can raise or lower the
risk of one branch tip by hand; a lowered risk never turns the automatic merge
on.

## Review

When finished work appears, unless the automatic review is off (`review.auto`), the daemon asks Claude Code's `/code-review` for an
opinion on the branch: read-only, in the agent's worktree, with no hooks, in a
session the agents view ignores. Findings are stored per branch tip. They never
gate anything ([ADR 0011](../adr/0011-pre-review.md)).

## The work screen

What the interface shows for finished work
([ADR 0012](../adr/0012-finished-work.md)) is built on demand: git is the
source of the files, commits and diff; the
[transcript](claude-code.md#transcripts) adds what was asked, planned, run and
said, when it can be read.

## Actions

Merge, fix request, editor command, worktree removal and line comments
([ADR 0013](../adr/0013-merge-and-fix-requests.md)). Merges, fix requests and
worktree removals are recorded in the journal, as are decisions on permissions
and questions; editor commands and line comments are not. git and the forge run on background threads, never on a request path
that waits for them.

## Messages to an agent

`letters.rs` ([ADR 0051](../adr/0051-writing-to-an-agent.md)) carries what is
written in volee for an agent. A message is a row of the database: it goes from
`waiting` to `sent` before a byte leaves, then to `arrived` when the
`UserPromptSubmit` hook or the transcript shows its mark in a turn, or to
`not-arrived`. The loop looks when the snapshot changes, when a message is
written, and every second while one is on its way. What to do is decided by pure
functions (`step`, `doubt`, `may_write`).

## Agents to resume

`again.rs` ([ADR 0052](../adr/0052-resuming-the-agents-that-were-cut.md)) says
which agents ended without the person asking for it. It joins the open launches
and the links with the summary of each session's hooks (its `SessionEnd` and the
reason, its last turn, its effort), what was ended through volee, and
`alive.json`, where the daemon writes every 30 seconds that it runs: with the
start time of the machine, that tells a shutdown. `end_of` and `held` decide,
and are pure. A worker with nothing left to do goes in `rested`, not in `again`:
only its name starts it. The daemon starts none: `again.claim` gives one to a client of the
person, under the lock that messages and reports take, and `again.done` ends
that. The client starts it (`volee-tui/src/again.rs`).

## Reports to the parent

`reports.rs` ([ADR 0030](../adr/0030-reports-to-the-parent.md)) reads each
snapshot: a worker that ended its turn (its `Stop` settled, no background task
left), failed, or waits on a question or a permission makes a report for the
session above it, and a coordinator that rests after all its workers makes one
for its lead. Reports wait in `child-reports.json` of the state directory, with
the key of each event already said: the daemon holds them in memory, reads the
file again only when another program wrote it, and writes it whole, once a round
at most. Fifty wait for one parent at most; what goes over is in the Journal and
in that parent's next letter. The hook server hands every waiting report
to the parent's next `UserPromptSubmit`, `PreToolUse` or `PostToolUse` (not
`SessionStart`: Claude Code restarts a resting session when it updates, and
nothing reads it then; nor the `PreToolUse` of a question, read only with its
answer, which `PostToolUse` carries); a parent at rest is woken through the fix request's two paths
(its socket, or `claude --bg --resume`), at most once a minute, and the
delivery is confirmed by its transcript. A report three wakes could not carry
is kept for the next turn of its parent. Each step is a `report` line of the
journal.

## Messages between agents

`between.rs` ([ADR 0044](../adr/0044-the-messages-between-agents.md)) answers
`messages.between`: the text of each `SendMessage`, read from the stored events
only when it is asked for, with the reports above. A partial index
finds them.

## The film of the birds

`film.rs` ([ADR 0054](../adr/0054-the-birds.md)) answers `film.read`: what happened
since a moment, in order, with who was there. It goes through the stored events once,
adds the messages of `between.rs`, the merges of the journal and the closed missions,
and stores nothing.

## Who answers

`delegation.rs` ([ADR 0031](../adr/0031-the-lead-answers-for-the-person.md))
says who may answer a held question: the caller is found from the process at
the other end of the socket and its ancestors, against the processes of the
listed agents. No agent is the person. The lead above the agent that asks
passes when `lead.answers` is set, which `settings.rs` says at that moment;
any other agent is refused.

The same module says who may merge and tidy besides the person: a lead, for
what is under it ([ADR 0036](../adr/0036-the-lead-merges-and-tidies-on-request.md)).

## Settings

`settings.rs` ([ADR 0066](../adr/0066-settings-volee-writes.md)) holds the settings of
the moment: what was chosen in volee over a line of `config.lua`, that file, what was
chosen besides, then the defaults. It looks
at the files each time a value is needed and reads them again when one changed. The
reports, the reviews, the notifications and the rights ask it, never the
configuration read at the start. It is what writes `settings.json`, for the person
only, and remembers in the database what it accepted: a right found in the file and
not there does not count. The table of the settings, their order and their
defaults are in `volee-config` (`settings.rs`), without any file.

## Leads and missions

What volee launches is recorded: who is a lead, a coordinator or a worker, for
whom, and which missions are closed. A mission is closed by you, or by the lead
above it ([ADR 0019](../adr/0019-closing-a-mission.md),
[ADR 0028](../adr/0028-closing-a-mission-tidies.md)).

A mission is told apart by the name it was opened with, everywhere and for good. The name
it is shown with is a list of its own (`missions/names.rs`, kept under
`mission-names` in the database): the snapshot says it on the card of the mission, and
a request that names a mission by another of its names gets the first one before its
handler reads it (`handlers.rs`). Nothing else in the daemon knows that a mission has
two names ([ADR 0068](../adr/0068-a-mission-has-another-name.md)).

## Store

One SQLite database (`volee.db`, WAL) in the state directory: hook events (raw,
appended, erased after 14 days once the summary of their session is stored,
[ADR 0043](../adr/0043-old-events-are-erased.md)), questions, launch records and closed missions, the journal, line
comments, reviews and their findings, risk overrides, the one-line description
of each agent ([ADR 0033](../adr/0033-agent-description.md)), and caches (merged
branches, pull requests). A newer volee upgrades it the first time it opens it,
and an older one then refuses it ([going back](../content/docs/reference/update.md#going-back-to-an-older-version)). A database written by volee 0.18 is left untouched.

The store asks SQLite for its stable planner: a statement keeps the plan it was
prepared with, whatever is bound to it. Without it, a statement that reads
through an index covering part of the rows (the hook events of one session) was
parsed and planned again at each call. It is a setting of the connection:
nothing in the file changes, and a test plans every statement of the store with
and without it and fails when a plan differs.

The hook token is in `hook-token` beside it, readable by you only, and the logs
are in `logs/`.
