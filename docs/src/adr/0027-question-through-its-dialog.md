# 0027. A question is held like a permission, beside its terminal dialog

- Status: Accepted. Supersedes the parts of
  [0010](0010-held-permissions-and-questions.md) about how a question is held
  (the `PreToolUse` hook, the short delay and its extension). How long a question is
  held is amended by [0065](0065-an-agent-never-waits-in-silence.md): a day, whatever
  a permission has.
- Date: 2026-12-17

## Context

0010 held a question by the `PreToolUse` hook of `AskUserQuestion`, because it
was thought that only that hook could carry the answers. While that hook runs,
Claude Code draws no dialog: the terminal shows "running PreToolUse hooks" for
up to ten minutes, and the person who is at the terminal and not at volee can
neither see nor answer the question.

Measured on Claude Code 2.1.352, on a test account, with a hook that only logs
and answers on command:

- Claude Code sends a `PermissionRequest` for `AskUserQuestion`, about 50 ms
  after its `PreToolUse`, with the same `tool_input` (`questions`), whether the
  permission mode is `default` or `auto`.
- While that hook is held, the real question dialog is on screen and works.
  Answering in the terminal ends the call at once and a `PostToolUse` arrives
  within 40 ms; the hook process is not killed.
- A hook answer `{"hookSpecificOutput": {"hookEventName": "PermissionRequest",
  "decision": {"behavior": "allow", "updatedInput": {"questions": ..., "answers":
  {...}}}}}` answers the question, the model receives the answer, and the
  dialog closes by itself if it was open.
- The `tool_input` of that `PostToolUse` carries the `answers`, so it is not
  equal to the request's.

## Decision

- **A question is a concurrent decider, like a permission.** The `PermissionRequest`
  hook for `AskUserQuestion` is held by the daemon for as long as a permission
  (`hooks.permission_timeout`), a card shows in volee, and Claude Code shows its
  own dialog meanwhile. Whoever answers first wins, and the other surface
  follows: an answer from volee is returned as `decision.updatedInput` with the
  original `questions` and the `answers` (the formats of 0010 are kept), and the
  dialog closes; an answer in the terminal ends the call, and the `PostToolUse`
  that follows closes the card.
- **A held question matches its call by its `questions`**, not by the whole
  `tool_input`, because the `PostToolUse` carries the answers.
- **The `AskUserQuestion` `PreToolUse` entry is no longer written.** The hook
  entries volee writes are one per event. `held_question_timeout` and the
  extension of the hold while typing no longer apply to a question held this
  way. The route of the old hold stays for a connection written before
  0.20.0, which keeps working until it is updated.
- **An outdated connection is updated only when the person says so.** At start,
  volee reads the account settings of Claude Code (it writes nothing) and, when
  they hold the entry of an earlier version, asks once "Update the Claude Code
  connection?". Only Enter writes the file, through the same code as
  `volee agents setup` and only volee's own entries. `n` is remembered (a file
  in the state directory) so it is not asked again; `esc` asks again at the next
  start; `volee agents status` says the connection is outdated whatever was
  answered. This keeps 0022: volee never edits the file without a yes.

## Consequences

- A person at the terminal sees the real question; a person at volee sees the
  card; neither has to choose in advance.
- The card and the dialog are both live, so the card says the question is
  open in the terminal too.
- It depends on Claude Code sending a `PermissionRequest` for `AskUserQuestion`
  (measured on 2.1.352). On a version that does not, volee shows no card for a
  question and the terminal dialog is the only way, never a stuck session. Other
  permission modes (`bypassPermissions`, `plan`, `acceptEdits`) were not measured.
- A connection written before 0.20.0 keeps its short hold, with the terminal
  silent, until the person agrees to the update.

## Alternatives considered

- **Keep the `PreToolUse` hold and make it shorter.** The terminal stays silent
  while it lasts, so the person at the terminal still cannot answer. Rejected.
- **Type the answer into the terminal.** volee types into no session
  ([0015](0015-launching-and-proposing.md)); the hook answer is exact and needs
  no keys. Rejected.
- **Write the new hooks without asking.** Rejected by
  [0022](0022-agents-hooks-at-account-level.md): the person's Enter writes the
  account settings, and a no is remembered.
