# 0044. Decisions in the terminal interface

- Status: Accepted
- Date: 2026-12-14

## Context

The terminal interface of [0042](0042-a-terminal-interface-that-is-a-client-of-the-daemon.md)
showed what needs a decision and sent the person elsewhere to make it. A key
press in a terminal is quicker than a click, and easier to send by mistake.

## Decision

- Decisions and actions are methods of the daemon's socket. They call the same
  code as the web routes: there is one merge, one fix request, one journal.
- No key decides during the first half second a request is under the cursor.
  A permission whose command is not whole on screen is opened, not allowed.
  Text pasted into the interface is text, never a key.
- A merge names the commit the person read: the daemon refuses when the branch
  moved since.
- A held question is extended while its answer is typed, two minutes from the
  last key, never past ten minutes over the configured hold.
- **An editor never comes from a repository.** `editors` in a repository's
  `.volee/rules.lua` is ignored even when the repository is trusted, for the web
  page as for the terminal interface: it is a command line that runs on the
  person's machine at a key press.
- The diff is read in the person's own tool; the terminal interface draws no
  diff, line comments or diagram. The web page keeps them.
- A worktree is removed only with delivery evidence, never forced, and its
  branch is kept ([0011](0011-safety-and-delivery-evidence.md)).

## Consequences

A repository that defined editors in its rules loses them; they move to the
personal file. `volee doctor` writes a question hook timeout long enough for the
extensions: run it again after upgrading.
