# 0057. A yes answers what was read

- Status: Accepted
- Date: 2026-12-25
- Amends: [0041](0041-keys-follow-what-is-seen.md)
- Completed by [0075](0075-an-act-reads-again-before-it-acts.md): the merge window opens again
  when a fact it names appeared since.

## Context

ADR 0041 holds the keys when something changes by itself. A window the person
opens had no such wait. Tried with words typed in the wrong place: `Copy` in
Worktrees opened the window of `C` and its `y` removed 60 worktrees, `Friday`
removed the builds of 60, `Always` resumed 40 agents. And those windows took the
yes while most of what they list was below their edge.

In the window of `A`, the cursor also followed its row number: an agent cut at
that moment came under it, and `↵` or `x` acted on that one.

## Decision

- **A key that commits waits for half a second after its window came**, whoever
  opened it: the `y` of a merge, of the removal of a worktree, of all of them or
  of their builds, of an ignored project, of an ended session, of a resume, of a
  question of the setup, and `↵`, `a` and `x` in the window of `A`.
- **A letter that means nothing in that window starts the wait again**: it is a
  word, and its last letter says yes to nothing.
- **A list longer than its window is read to its end first**, as the commands
  that prepare a worktree are (ADR 0053). `j` and `G` go down, and the bottom
  line says so.
- **The window of `A` keeps its cursor on a session.** When that session leaves
  the list, the cursor takes the one in its place, and the rule of ADR 0041
  holds the next key.
- It is one place, before any window has the key (`confirm.rs`). A new window
  that asks for a yes is listed there.

## Consequences

- Someone who knows the answer waits half a second, or presses twice: the bottom
  line says that the key was dropped.
- Removing 60 worktrees takes `C`, `G`, then `y`.
- A script that drives volee pauses before a yes.
- A word typed very slowly, more than half a second between its letters, can
  still open a window and answer it.
