# 0082. Closed missions have a page of their own, History

- Status: Accepted. Replaces the first two points of
  [0056](0056-what-a-closed-mission-left.md) (a stopped worker a closed mission left is
  listed under it in the rail and in the list) and adds a fourth window to
  [0071](0071-the-tree-is-the-only-screen.md), point 2. The rest of 0056 stands: a lead
  that is gone still folds what it left in the rail, and the proof by a merged pull
  request is still for the lists only.
- Date: 2026-12-29

## Context

A closed mission stayed on the screen of the work in progress: a `closed (N)` line
under **Missions** in the rail, a **Closed missions** heading in the list. The person
saw fourteen of them unfolded take 28 of the 40 lines of their rail, and said that
closed missions should not be in the same screen as the ones that are open.

The daemon kept little of a closed mission: its name, what it was for, the day and one
line. Where it worked, the version it released, who did it and what came of each
action were lost with its launch records. The journal had the sentence said at the
close, among everything else.

ADR 0056 put a stopped worker whose work is not proven under its closed mission, so
that it is not lost. That reason stands, and the place it chose is the one that goes.

## Decision

1. **A closed mission is nowhere on the screen of the work in progress**: not on the
   rail, not in the tree, not in the list, not in the counts of the top line, not in
   what is to read, and no filter brings it back.
2. **History is a window like the three others** (`H`, and `space H`), in the frame of
   ADR 0060: one line per closed mission, the newest first, with the day, the name,
   the project, the release or the pull request, who did it, and the line left at the
   close. `/` filters on all of that. On a narrow screen the project and who did it
   are said under the list, for the line the cursor is on.
3. **`↵` opens all that was kept**: what it was for, where to read it, what was said
   when it was closed, each action with what came of it and who said so. `y` copies
   its address, and says why when there is none.
4. **What it was is written once, when it is closed**, from what the daemon knew then:
   the repositories of its branches and of its agents, the version on its card, the
   pull requests of its agents, their names with the coordinator first, its actions.
   A release is linked only once its tag was seen. An address is built from the remote
   `origin` of the repository, without the user, the port or anything a remote keeps
   to sign in; with no such remote there is a label and no address.
5. **Nothing is guessed for a mission closed before this.** It has its day, its name
   and its line, the other columns are empty, and the page says that an earlier volee
   kept only that.
6. **The snapshot has one line of each**, the last fifty. The actions and the words of
   the close are read when the person opens one (`missions.past`): fifty results at
   each change would be most of what an interface receives.
7. **NOTHING LOST: what a closed mission left is in Worktrees**, under **left by** and
   its name, never folded, until the person decides there (remove it once it landed,
   set it aside). It is a stopped agent of that mission, its coordinator included,
   whose work nothing proves to be in its base. One that runs or waits for the person
   is not put away: it is in the tree like any session.
8. **It is said once.** When a mission is closed, by the person, a lead or a shell, an
   interface that is open names who it left, that nothing is lost and where they are.
   History says it again on the line of that mission, in the colour of a warning.

   *In 0.32 the interface says nothing at the close: only History and Worktrees do.* A
   close made in a window marks the mission closed and then removes the worktrees the
   person decided of, and the daemon forgets that close the moment the mission is
   marked closed: no interface, the one that closes or another, knows when it is over,
   and one that read the worktrees too early counted some that were going. A window
   that says what Worktrees does not show is worse than none. It comes back when the
   daemon holds the close until what the person decided is carried out, or carries it
   out before it marks the mission closed, with one mark for that close that every
   interface reads.
9. **The oak keeps its traces** (ADR 0054): they are its memory.
   `volee mission ls --all` does not change.

## Consequences

- A person who wants to know what a mission did no longer searches the journal.
- What a mission left is one window away from the tree, and no longer counted on the
  top line: finished work of a mission that is closed is not news. It is still there,
  with the reason it stays, each time Worktrees is opened.
- Closing a mission again to take up what it left is done from a shell
  (`volee mission close <name>`): no agent of it is on the tree to select.
- The store has one more column. A database written by an earlier volee opens as it
  is, and loses nothing.
- A mission renamed since keeps the name it has now on its line, and is found by the
  one it was opened with too.

## Alternatives considered

- **Fold the closed missions and keep them in the rail**: it is what there was. Folded
  they are one line, but the person unfolds them to find one, and they stay unfolded.
- **A filter of the tree** ("closed"): the tree draws agents, and a closed mission has
  none left to draw.
- **Read History from the journal**: it has the sentence of the close, not the actions,
  and it is erased with the old events.
- **Send every result in the snapshot**: simpler for the interface, and ten times what
  it receives at each change.
- **Keep what was left in the rail, under a heading of its own**: it is not work in
  progress. Worktrees is where the person decides what becomes of a worktree.
