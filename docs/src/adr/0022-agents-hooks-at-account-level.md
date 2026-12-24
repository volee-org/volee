# 0022. Agents' hooks at account level

- Status: Accepted. Supersedes the `http` hooks and the project-only file of
  [0003](0003-sources-of-truth.md), and the rule that volee never edits an
  agent's settings of the account on its own.
- Date: 2026-12-16

## Context

volee learned of Claude Code's events through `http` hooks that
`volee doctor --project` wrote, with the daemon's port and token, in the
`.claude/settings.local.json` of each project. That asks a person to run a
command per repository, writes a secret into a file per project, and leaves a
session without hooks until someone notices.

Jeff, on 2026-12-16 (translated from French): "Like Rex, we make two or three
simple, quick settings: we detect an AI, open a session and run something that
configures. Go and see how Rex does it, because you will wear me out if you do
not do the same."

Rex does it once, for the account: `rex skill setup|status|remove [--agent ...]
[--project] [--dry-run]` adds its hooks to each agent's settings file
(`~/.claude/settings.json`, `~/.codex/hooks.json`) without touching the rest.
The hook is a command that takes its text from the binary at each call, so
running the setup again is safe, and `status` says per agent `found` or not,
`current`, `missing` or `unsupported`.

Measured on 2026-12-16 with real Claude Code sessions (`journeys/command_hooks.py`):

- a command hook costs about 10 ms per event, against 4 ms for a bare shell
  (median, p95 12 ms): nothing next to a tool call;
- a permission request held for 71 s by the daemon was still waiting, and
  allowed from volee, with the hook's `timeout` set explicitly;
- with no daemon the command exits 0 and prints nothing, and the session asks its
  own permission without an error of the hook;
- Claude Code reads its settings again as a session goes: a project file written
  while a session ran, absent when it started, took effect at the session's next
  turn, for a session of the main checkout and for one of a work tree;
- the same command named in two settings files (`--settings` and the project's)
  runs once: each event arrives once.

## Decision

- `volee agents setup|status|remove [--agent claude] [--project [DIR]] [--dry-run]`
  puts volee's hooks in the settings of each agent found, at the level of the
  account by default. `--project` writes the same entries in the
  `.claude/settings.local.json` of the repository's main checkout, which Claude
  Code reads for every work tree. The guided start calls the same functions.
- A hook is a command, `VOLEE_HOOK=1 <absolute path of the volee binary> hook
  <Event>`, never `volee` from the `PATH`, which may be another version. It
  finds the daemon of its home by itself: the daemon writes the port its hook
  server listens on in its state directory, and the command reads that and the
  token there. No port and no token are in the agent's files. A home that is not
  the default one is given to the command (`VOLEE_STATE_DIR=...` before the
  path). The command prints the daemon's answer to a permission request or to the
  held question, nothing else (the output of a `SessionStart` command reaches the
  model), exits 0 at once when no daemon answers, and never starts a daemon.
- Merging keeps everything that is not volee's, in its place, and writes nothing
  when nothing changes, so a second run leaves the file as it was, byte for byte.
  `remove` takes out volee's entries only, the `http` entries of this daemon's
  earlier format included. `VOLEE_HOOK=1` marks an entry as volee's; an entry of
  another binary or home is another volee's: it is left alone and said. A file
  that cannot be read or is not JSON is not written and not quoted. The write is
  a temporary file renamed over the target, through a symbolic link when the
  file is one (Stow).
- Sessions volee launches keep their hooks by `--settings`, with the same
  entries; Claude Code runs a handler once however many files name it.
- An update leaves the `http` entries that `volee doctor --project` wrote in
  projects. They are a second handler beside the account's commands, so each
  event would arrive twice (measured: `UserPromptSubmit`, `PreToolUse` and
  `PermissionRequest` twice each; the daemon held one card for the two
  requests, and `y` let the session go on within about a second). `volee agents
  setup` therefore also takes the earlier `http` entries of this daemon, and only
  those of its own port, out of the project settings of the repositories volee
  knows (`config.lua`, `repos.json`), says so line by line, and `status`
  reports them. A project not in that list keeps its entries until `volee
  agents setup --project` is run there.
- Since 0.23, `volee doctor` is a diagnosis only: it says whether the account's
  and the repository's hooks are in place and names the command that writes them.
  Before, it wrote them in the repository, even when the account's covered it
  already. Only `--remove` changes a file.
- One module per agent. Only Claude Code is wired in this version: `status`
  says Codex and OpenCode found or not, and `unsupported`.
- **volee writes into the settings file of an agent's account only through
  `volee agents setup` (or the step of the guided start that calls it), only its
  own entries, always removable by `remove`. It never writes `~/.claude.json`.**
  Everything else that was read-only stays so, and trials and tests use a home of
  their own or `--settings`; the journeys check that the digest of
  `~/.claude/settings.json` did not change.

## Consequences

- One command, once, and every session of the account reports, including those
  started before it, at their next turn. No restart.
- No secret in a settings file, and none to keep out of version control.
- Every command hook costs a process per event, about 10 ms; the held decisions
  are not slower than with `http`.
- Until the earlier entries of an unlisted project are migrated, each event of
  its sessions arrives twice (journal and counts), though a permission is still
  one card.
- A hook written by one volee binary and a launched session of another name the
  same handler twice with different commands: the event arrives twice. `status`
  shows entries of another volee so that it can be cleaned.
- The hot reload of the account's file, as opposed to a project's, has not been
  measured: it would need a write to the real `~/.claude/settings.json`, which
  the journeys never do.

## Alternatives considered

- **Keep `http` hooks, written once at account level.** The token would sit in
  the account's file for every tool to read, and the port would have to be kept
  in step with the daemon.
- **A background watcher that adds hooks to new sessions.** It would type into
  or edit files behind the person's back and contradict
  [0015](0015-launching-and-proposing.md).
- **A hook that starts the daemon when it is down.** A hook must never block or
  start work; Rex's does not either.
