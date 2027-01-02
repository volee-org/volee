# Claude Code adapter

volee works with Claude Code through documented channels, and reads one file
format tolerantly. It never parses Claude Code's internal files
([ADR 0003](../adr/0003-sources-of-truth.md)).

| Channel | Gives volee | Used for |
| --- | --- | --- |
| Hooks, one command for each event | Every event as it happens, and a way to answer | Activity, held permissions and questions |
| `claude agents --json` | Which sessions exist and their state | The agents |
| Transcripts | What the agent was asked, planned, ran and said | The work screen, the last messages |
| `/code-review` | Findings on a branch | The review |
| The session's messaging socket, or `claude --bg --resume` | A way to say something to a session | A fix request you ask for, a message you write ([ADR 0051](../adr/0051-writing-to-an-agent.md)), a report; with no text, by the client, an agent you resume ([ADR 0052](../adr/0052-resuming-the-agents-that-were-cut.md)) |

## Hooks

`volee agents setup` writes hook entries into the account's settings file
(`~/.claude/settings.json`), or with `--project` into a project's
`.claude/settings.local.json` ([ADR 0022](../adr/0022-agents-hooks-at-account-level.md)).
Everything else in the file is kept, a rerun changes nothing, `remove` takes
volee's entries out, and a file that is not valid JSON is never overwritten.
Claude Code reads its settings again as a session goes, so a session takes the
hooks at its next turn.

Eighteen events are subscribed: `SessionStart`, `SessionEnd`,
`UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`,
`PermissionRequest`, `PermissionDenied`, `Notification`, `Stop`, `StopFailure`,
`SubagentStart`, `SubagentStop`, `TaskCreated`, `TaskCompleted`, `PreCompact`,
`PostCompact` and `InstructionsLoaded`. The last two came with 0.32.0, for what a
conversation weighs ([ADR 0079](../adr/0079-volee-looks-after-good-practice.md)):
a connection written before has sixteen, and `volee agents setup` adds them. The `PermissionRequest` entry also holds a question
(`AskUserQuestion`) while Claude Code shows its dialog
([ADR 0027](../adr/0027-question-through-its-dialog.md)); a connection written
before 0.20.0 had a second `PreToolUse` entry for it, which `volee agents
setup` takes out.

Each is a command, `VOLEE_HOOK=1 <path of volee> hook <Event>`. It reads the
event's JSON on its standard input, finds the daemon of its own home (the port
the daemon says it listens on and the per-install token, both in volee's state
directory: neither is in Claude Code's files) and posts the event to
`http://127.0.0.1:<port>/hooks/<event>`. Facts that shape the entries:

- only the answer to a permission request (a permission or a question) is printed:
  the output of a `SessionStart` command goes to the model;
- the command also sends the multiplexer variables of the session on
  `SessionStart`;
- a home that is not the default one is given to the command
  (`VOLEE_STATE_DIR=...` before the path), because the hook runs in Claude
  Code's environment;
- `VOLEE_HOOK=1` marks the entry as volee's, so that `remove` finds it; the
  earlier `http` entries have a loopback address and a token instead, and are
  recognised by those. Entries of another binary or home are left alone;
- sessions that volee launches get the same entries by `--settings`: Claude Code
  runs a handler once however many files name it, so each event arrives once.

The server accepts a request only with the token (`401` otherwise) and a JSON
object body of at most 8 MiB (`400` otherwise). `GET /healthz` answers without
a token.

**When the daemon is down,** the command finds no daemon, prints nothing and
exits 0 at once (it never starts one): the session goes on and asks its own
permissions. volee never sets `onFailure: "block"`. The events of that time are
not recorded.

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

The last messages of an agent are read from the end of the same file
(`conversation.tail`), only when you ask for them in an open interface. The
answer is bounded, kept nowhere and never logged; an agent that asks is refused.

## What a command writes

What a command of an agent writes is read the same way
([ADR 0074](../adr/0074-what-a-command-writes-is-shown.md)): when you look at it
in an open interface, bounded, kept nowhere and never logged, and an agent that
asks is refused. The interface names a command by the id volee lists it under,
never by a path (`launched.output`, and `launched.tails` for the last lines of
several). The daemon finds the file:

- for a command in the background, the path Claude Code gave in the answer to
  the call, believed only when it is whole and ends with the name of that id;
- for a command the agent waits for and for a program left on its own, the file
  the system says their process has open now (`lsof` on macOS, `/proc` on
  Linux), believed only when the process is still the one volee listed.

The file is opened for reading only, without following a link and without
waiting on a pipe, and must be a plain file of the user volee runs as. Only its
end is read: 256 KB when a window opens, then what is new. When nothing can be
read volee says which case it is: thrown away, a pipe, a file removed, a monitor
(which writes to the agent only), a subagent (which has a task, not an output).
Claude Code removes the file of a command the agent waited for when it ends:
what it gave the agent then is read from the `PostToolUse` or
`PostToolUseFailure` event volee stored, found by its `tool_use_id`, with the
same bound and for the same caller. The line `[exited with code N]` Claude Code
adds at the end of the file of a command in the background is told apart from
what the command wrote.
A path is never built: the day Claude Code moves these files, volee says that it
cannot read them and shows the rest.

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
