@AGENTS.md

## Claude Code specifics

- Project permissions live in `.claude/settings.json`; put personal overrides
  in `.claude/settings.local.json` (ignored by git).
- Work on a branch in a git worktree, never directly on `main`.
- When you change the terminal interface, run it once for real: start an
  isolated daemon (own config and state directories, own hook port), use it in
  a terminal and say what you saw, in addition to the tests.
- Never touch `~/.claude/settings.json` or `~/.claude.json`: trials use
  `--settings` with an isolated daemon.
