# 0010. A permission or a question is held by its hook until the person decides

- Status: Accepted. The way a question is held (its `PreToolUse` hook, the
  short delay) is superseded by [0027](0027-question-through-its-dialog.md). A
  question is held for a day, not an hour, by
  [0065](0065-an-agent-never-waits-in-silence.md).
- Date: 2026-11-22

## Context

The person decides from volee what an agent asks: a permission to run a tool,
and a question (`AskUserQuestion`). volee types into no session. A blocking
`http` hook can carry the answer: a `PermissionRequest` hook returns allow or
deny, and a `PreToolUse` hook on `AskUserQuestion` returns the answers. What
remains is what the terminal does while the request is held, and who wins when
both can answer.

## Decision

- **The daemon holds the request** and answers the hook when the person
  decides.
- **A permission is a concurrent decider.** Claude Code shows its own dialog
  at the same time; whoever answers first wins. The card goes when the person
  decides (allow, allow with the rule Claude Code suggested, or deny with a
  message the model reads), when a later event of the session shows the
  terminal answered, when Claude Code closes the connection, or when the hold
  runs out (`hooks.permission_timeout`, one hour by default). A request has no
  id, so it is matched by session, tool name and input; a wrong match only
  drops a card early.
- **A question is held for a short delay, then handed back.** While the hook
  runs the terminal shows no dialog, so the hold is short
  (`held_question_timeout` of the rules, ten minutes by default). Answering
  extends it: two minutes from the last key, never more than ten minutes over
  the delay. The person can hand a question or a permission back to the
  terminal at once.
- **Two hook entries for questions**: the plain `PreToolUse` entry that stores
  every event, and one for `AskUserQuestion` alone that holds and stores
  nothing. Its timeout is longer than the delay and its extension, so the
  daemon always hands back before Claude Code gives up.
- **Answers** follow Claude Code's formats. A question is answered with
  `allow` and the original questions plus the chosen labels or the free text;
  several choices are joined by a comma and a space, as the terminal records
  them. `AskUserQuestion` and `ExitPlanMode` never become permission cards.
- **A daemon that stops decides nothing**: the connection closes and Claude
  Code asks in the terminal.

## Consequences

- Both decisions work for any session that has the hooks, without an SDK and
  without typing into a terminal.
- A person at the terminal sees nothing while a question is held: that is the
  cost of the delay.
- A held permission nobody looks at keeps its session blocked on a hook; the
  dialog in the terminal remains answerable meanwhile.
