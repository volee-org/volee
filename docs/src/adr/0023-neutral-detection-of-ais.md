# 0023. The detection of AIs is neutral and may read the names of an AI's history folders

- Status: Accepted
- Date: 2026-12-16

## Context

The guided start ([0021](0021-guided-start.md)) must find the projects a
person works on with coding agents, whichever agents those are. The sources it
had (the open sessions, the directory it was started in, the neighbours) miss
most projects. Claude Code keeps one folder per project in
`~/.claude/projects`, named after the project's path: it is the best list of
where the person worked. [0003](0003-sources-of-truth.md) forbids reading
Claude Code's internal files.

## Decision

- The detection looks for **marks of AIs** in git repositories: `.claude/`,
  `CLAUDE.md`, `.codex/`, `GEMINI.md`, `.gemini/`, `.cursor/`, `.opencode/`,
  `AGENTS.md` and so on. A table names each AI and its marks; `AGENTS.md`
  belongs to none in particular. No AI is preferred by the detection: it
  lists every AI it sees, and only the *use* is limited (today to Claude Code,
  see [0021](0021-guided-start.md)).
- The search is **bounded**: from the home directory, at most four folders
  down, stopping at a repository, skipping hidden folders, links and the
  folders that only hold what is built or installed (`node_modules`,
  `Library`, `target`...), and giving up after a fixed number of folders read,
  saying so. The disk is never scanned whole.
- The **history** of an AI is read as the *names* of its folders, read only,
  never their content. For Claude Code, the names of the folders of
  `~/.claude/projects`. A name loses information (`/` and `.` both become `-`)
  so the path is found again by looking at what exists, never guessed. This is
  an exception to the rule of 0003, limited to those names and to this
  detection. The other AIs have the same place in the code and no reader yet.
- The detection reads the home directory it is given (the `HOME` of the
  process volee runs in), so a test or a trial with its own home never reads
  the person's real one.
- It never writes, and it is run only when the person asks.

## Consequences

- The proposal of the guided start knows many more projects, with the reason
  each one is there.
- A change of the folder naming of Claude Code makes the history find fewer
  places, never fail: a name that does not resolve is skipped.
- The folder names of `~/.claude/projects` are sent to no one: they are used
  to write the list the person sees, and the session volee opens is given the
  paths of the projects found.

## Alternatives considered

- **Scan only the repositories of the open sessions.** Misses every project
  nobody is working in right now.
- **Read the content of the history.** Far more than needed, and private.
- **Scan the whole disk for repositories.** Slow, noisy and not asked for.
