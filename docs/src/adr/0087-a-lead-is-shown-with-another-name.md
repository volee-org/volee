# 0087. A lead is shown with another name, and keeps its own

- Status: Accepted. Follows [0068](0068-a-mission-has-another-name.md), which did the
  same for a mission, and uses [0063](0063-an-agent-keeps-its-role-in-a-new-session.md)
  to know which session a lead has now.
- Date: 2026-12-31

## Context

A lead is named when it is launched, often by a number or by the folder it starts in.
Since 0.33.0 the tree shows one lead at a time, with a tab for each: the name is what
the person reads to choose. They want to call a lead after what it leads.

The name of a lead is the name of its session in Claude Code (`--name`). The launch
record has it, a resume gives it again, a fresh conversation
([0080](0080-a-heavy-lead-is-replaced-by-a-fresh-one.md)) is started with it, the
agents under the lead were told it, and the messages and the Journal are written with
it. Claude Code has no command that volee may run to rename a session that works, and
volee types nothing in one.

## Decision

1. **The name it was launched with never changes.** Nothing that is stored is
   rewritten: its session, its launch, its role, its missions, its messages and its
   links are as they were, and the name of its session in Claude Code stays.
2. **It has a name that is shown** (`UiAgent.shown`). The interface, `volee ls` and
   whatever prints the name of an agent through `display_name` read it. `UiAgent.name`
   is still the name it was launched with.
3. **Every name it had means it**: the first, the present one and those in between
   (`UiAgent.before`), in `volee tell` and in every command that takes the name of an
   agent, through the one function that finds an agent by a name
   (`volee_proto::mission::agents_named`).
4. **So a name is refused when another listed agent has it or had it**, or an open
   launch whose session is not listed yet, in one line that names it: "a lead is called
   billing already: choose another name". Nothing is changed then. A name is what a
   session can be called (letters, digits, `-`, `_`, `.`, forty at most), so that it
   can be typed in a command. Changes are made one at a time.
5. **Only the person renames a lead.** The daemon checks who calls, as for every act
   that is theirs: an agent is refused, the lead itself too, and so is a caller that
   cannot be told ([0059](0059-in-doubt-it-is-not-the-person.md)). It is in the Journal, under the
   first name. The name it was launched with takes the other one away.
6. **The names are a list the daemon keeps**, in its database: which session, which
   name, when. A name is given to the session the lead has at that moment. When the
   lead goes on in another session, by a proven step, its names are those of the
   session that has its work: the list is read through the steps and nothing is
   rewritten. The session it left is listed with the first name alone. There is no
   migration, and an older volee shows the first names. A list that cannot be read is
   left as it is: the first names are shown, and a change is refused.
7. **One call**, `lead.rename`, with the session of the lead and the name, and
   `volee rename <lead> <new name>`. Asked for the session of a coordinator, it renames
   its mission, with the rights and the words of [0068](0068-a-mission-has-another-name.md):
   a coordinator is called as its mission is.

## Consequences

- Nobody is told and nobody is woken. The agents under the lead go on with the name
  they know, which still means it; no word of volee's is added for a name.
- What Claude Code shows (`claude agents`, the title of its terminal) keeps the first
  name. The answer of the command says so.
- A worker and an agent of its own get no such name: their name is their worktree and
  their branch.
- A name that was given stays taken for as long as its lead is listed.

## Alternatives considered

- **Rewrite the name on the launch record**: the session then has another name than
  its launch, a resume and a fresh conversation would start under a name Claude Code
  does not know it by, and everything that ties a listed session to its launch by
  name would have to learn the difference.
- **Put the new name in `UiAgent.name`** and keep the first one beside: every reader
  would show it with no change, but the daemon and the interface also use that field
  to find a pane, a launch and a session, where the first name is the true one.
- **Let a lead rename itself, or the agents above it**: a name is how the person
  finds their leads; an agent that changes it moves what they look for.
