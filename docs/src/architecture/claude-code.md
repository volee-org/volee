# Claude Code adapter

volee works with Claude Code through documented channels, and reads one file
format tolerantly. It never parses Claude Code's internal files
([ADR 0003](../adr/0003-sources-of-truth.md)).

| Channel | Gives volee | Used for |
| --- | --- | --- |
| Hooks over `http` | Every event as it happens, and a way to answer | Activity, held permissions and questions |
| `claude agents --json` | Which sessions exist and their state | The agents |
| Transcripts | What the agent was asked, planned, ran and said | The work screen |
| `/code-review` | Findings on a branch | The review |
| The session's messaging socket, or `claude --bg --resume` | A way to say something to a session | A fix request you ask for |

## Hooks

`volee doctor` writes hook entries into one settings file: the project's
`.claude/settings.local.json`, or `~/.claude/settings.json` with `--user`.
Everything else in the file is kept, a rerun replaces volee's entries,
`--remove` takes them out, and a file that is not valid JSON is never
overwritten.

Sixteen events are subscribed: `SessionStart`, `SessionEnd`,
`UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`,
`PermissionRequest`, `PermissionDenied`, `Notification`, `Stop`, `StopFailure`,
`SubagentStart`, `SubagentStop`, `TaskCreated`, `TaskCompleted` and
`PreCompact`. A second `PreToolUse` entry, for `AskUserQuestion`, is the one
that can answer a question.

Each posts the event's JSON to `http://127.0.0.1:<port>/hooks/<event>` with the
per-install token. Two facts shape the entries:

- the token is written in the file, which is created readable by its owner
  only: Claude Code would only read it from a variable set in every environment
  that starts it;
- `SessionStart` takes no `http` hook, so it is a silent `curl` command, which
  also sends the multiplexer variables of the session.

The server accepts a request only with the token (`401` otherwise) and a JSON
object body of at most 8 MiB (`400` otherwise). `GET /healthz` answers without
a token.

**When the daemon is down,** a refused connection, a timeout and any non-`2xx`
answer are non-blocking errors for Claude Code: the session goes on. volee
never sets `onFailure: "block"`. The events of that time are not recorded.

## The listing

`claude agents --json` lists interactive and background sessions, not
`claude -p` runs nor Agent SDK sessions, so volee does not see those. Hook
payloads carry the session id and no process id, so the two are joined by
session id.

## Transcripts

One module, `crates/volee-daemon/src/transcript.rs`, knows the format of
`~/.claude/projects/<directory>/<session>.jsonl`. A line that does not parse,
or of an unknown type, is skipped and counted. An unreadable file means "no
transcript", and the work screen shows git and hook facts only.

## A fix request

The text you write is delivered to the agent's session
([ADR 0013](../adr/0013-merge-and-fix-requests.md)). A live session is written
to through its messaging socket, which must be yours and closed to others; it
is never resumed, since that would start a copy. A stopped session is resumed
in the background from its own directory, and a copy, if one starts, is
stopped. volee confirms by the transcript or by the agent working again;
otherwise it says the request was **not delivered**.

## Updates of Claude Code

An update can change what volee shows without any change in volee: hook
payloads, the listing, the transcript and the socket are Claude Code's. Each is
read leniently, and what volee cannot read degrades to what it can.
