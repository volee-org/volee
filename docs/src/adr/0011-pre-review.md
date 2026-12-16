# 0011. The pre-review is Claude Code's `/code-review`, run read-only, and an opinion

- Status: Accepted
- Date: 2026-11-22

## Context

A finished change is easier to judge with a second pair of eyes. Claude Code
has a review command of its own, which runs non-interactively with a small
model in seconds and for a few cents. Its findings come back as text: there is
no typed output for a slash command, and the layout varies with the level,
the model and the language. Hooks, the person's included, run in that mode
unless switched off.

## Decision

- The daemon runs `claude -p "/code-review <level> <base>...<tip>"` in the
  agent's worktree, in plan mode, with the editing tools disallowed, all hooks
  disabled and a name starting with `volee-review`. Never `--fix`.
- The model and the number of reviewers come from the rules
  ([0009](0009-lua-config-and-rules.md)): one reviewer is a `low` pass, a
  second is a `medium` pass run after it. Findings are merged, one per file
  and line.
- A tolerant parser turns the text into findings (file, line, severity,
  summary, failure scenario); the raw text is stored too.
- One review per repository, branch and tip, stored. A tip is never reviewed
  twice; a failed one runs again only when asked.
- `[review]` of `config.lua` switches reviews off, makes them on demand,
  bounds their time and how many run at once.
- A review session is not an agent: it is left out of the list, and with its
  hooks off it posts nothing and cannot start a loop.
- **The review is an opinion.** It gates nothing, and the screen says so. Its
  text is model output and is only ever shown as text.

## Consequences

- The opinion costs a little per finished branch, and nothing when switched
  off.
- The parser can miss a finding when the layout changes. The raw text is
  still there, and the cost is a missing finding, never a wrong merge.
- Line numbers are the reviewer's own and are not checked against the diff.

## Alternatives considered

- **Ask for JSON** (`--json-schema`): does not apply to a slash command.
- **A second model call to structure the text**: more cost for what the parser
  already does.
- **`--bare`** to skip hooks: needs an API key, which a subscription does not
  give.
