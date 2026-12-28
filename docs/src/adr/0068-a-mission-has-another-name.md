# 0068. A mission is shown with another name, and keeps its own

- Status: Accepted. Amends [0061](0061-all-work-is-a-mission.md) (the name of a
  mission) and keeps the rule of [0050](0050-one-branch-per-mission.md): the branch
  is `mission/<name>`.
- Date: 2026-12-27

## Context

A mission is named when it is opened, when the least is known of it: `proto` becomes
a version, `volee fix` names one after the first thing that was wrong. The person
wants to call it something else, with its agents, its branch, its journal and its
history.

The name is what tells a mission apart everywhere: the records of its launches, its
branch and its folder, the links of hand-linked agents, the letters, the lines of the
Journal, the closed missions. It is also what its agents were told, in a conversation
nobody rewrites: a coordinator goes on typing `volee launch --mission proto`.

## Decision

1. **The name it was opened with never changes.** It is the identity of the mission:
   nothing that is stored, no branch, no folder and no session is renamed, and what
   compares names is as it was.
2. **It has a name that is shown.** What people read has it: the lists, the cards, the
   windows, `volee mission ls`, new lines of the Journal. What was written before stays as it was
   written. The details of an agent and `volee mission show` say which name it
   was opened with. A version shows the name somebody chose, with its number beside.
3. **Every name it had means it**: the first, the present one and those in between, in
   every command and from every agent. One pure function (`volee_proto::mission::meant`)
   says which mission a name is, and the daemon puts the first name in its place
   once, before anything else reads the request. An open mission comes before a closed
   one, and a first name before the others.
4. **So a name is refused when another mission has it or had it**, open or closed, and a
   new mission does not take a name that an open one shows or showed. Changes are made one at
   a time: of two that ask for one name at once, the second is refused.
5. **The person renames, and the lead above the mission.** Neither its coordinator
   nor its workers, nor who cannot be told (ADR 0059). It is in the
   Journal, with who did it. The first name takes the other one away. A closed
   mission can be named too; one that is being closed cannot.
6. **The names are a list the daemon keeps**, in its database, beside what it keeps
   of its own: which mission, which name, when. There is no migration, and an older
   volee shows the first names. A name can be used again once its mission is
   closed: the moment says of which of the two a line is. A list that cannot be
   read is left as it is: the first names are shown, and a change is refused.

## Consequences

- The branch in a pull request, the folder and the session of the coordinator
  keep the first name. The window says so before the person confirms.
- An agent is neither stopped nor woken for it. Those of the mission and the lead above
  them read the new name with their next hook, once, and that they have nothing to do. The reports volee
  writes from then on have the new name.
- A name that was given stays taken for as long as its mission is known.

## Alternatives considered

- **Rename everything**: the branch, the worktree, the records, the sessions. The
  worktree is the directory of agents that run, the branch may be on `origin` with a
  pull request, and what agents were told would mean nothing.
- **Give missions a number as identity.** Cleaner, at the price of a migration of every
  table and file that has a name, and older data that only has names.
- **A new name for the record alone, with aliases.** Every comparison of names, in the
  daemon and in the interface, would have to know the aliases. One forgotten would
  lose an agent or a branch.
