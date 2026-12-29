# 0069. Messages is a box to answer in, and a story to read

- Status: Accepted. Amends [0057](0057-a-yes-answers-what-was-read.md) for the
  screen Messages: an answer leaves three seconds after its key. Amended by
  [0071](0071-the-tree-is-the-only-screen.md), point 7, for that delay and what
  ends it. Amended on 2026-12-29 for finished work: see « Finished work asks
  nothing » below. Builds on
  [0051](0051-writing-to-an-agent.md) and
  [0062](0062-one-colour-per-agent.md).
- Date: 2026-12-27

## Context

The first tab of Messages listed what waits in one line each, and `o` opened a
window to answer. The second listed what the agents wrote, one line per message,
in threads: after a night of work, 200 lines that say who wrote to whom but not
what happened. The person tried a prototype of five shapes with the messages of a
real night, and kept one shape for each tab.

## Decision

1. **« For you » shows the whole request beside the list, and answers there.** A
   digit gives the answer it is in front of and goes to the next request. The rail
   and the panel at the bottom are not on this screen: they said the same thing twice.
2. **Each answer says what it does, and nothing is made up.** The effect of a command
   is read from the command itself by a pure function of the interface, which says
   what it knows for sure and otherwise that it does not know. The effect of an answer
   to a question is the description the agent gave. Without one there is no line.
3. **An answer can be taken back for three seconds, by not sending it.** Nothing sent
   to an agent can be taken back, so the answer waits in the interface. The screen says
   that the agent still waits. A refusal never waits. Nor does the answer to a request
   that would end first. Another answer, another screen, a program that takes the
   terminal (an editor) and quitting send what waits. If the request left meanwhile, the
   person is told that the answer was not given. Words the person typed for an
   answer that did not leave are given back to them.
4. **What is typed as a request arrives answers nothing**, as everywhere (ADR 0057).
   Each part of a question counts as a request that arrives, and so does each line
   without one, such as an agent that seems to wait.
5. **« Between agents » is told in steps.** A step is what one mission wrote until ten
   minutes of silence. Its title is the `summary` its author gave to the last message
   that goes up to who leads, else the first sentence of that message. **No AI writes a
   summary**: it would cost something each time and could say what nobody wrote.
6. **Only facts.** "Not delivered" is said of a message proven not to have arrived.
   Nothing says that a message answers another: no agent tells it.
7. **A face is the bird of the tree.** The portrait is the drawing of the birds, cropped
   around the eye, in the colors of ADR 0062, so an agent is the same one on both
   screens. volee has no face: its reports are a grey line. When the terminal cannot
   draw a bird, a face in characters takes its place, and the name is always written.

### Finished work asks nothing (2026-12-29)

« To read » did not say whether an answer was expected, and its count never went down
but by a merge: after a day of work it was a number nobody looked at.

- The group is called **Finished · nobody waits for an answer**, and the same word,
  *finished*, is the one of the top line, the filter of the tree and of the list, the
  cards and the birds. « To read » is said nowhere.
- Each line says in a few words why it is there (`2 commits are not in main`, `said
  what came of an action`), and the request says in one sentence what can be done:
  merge it, ask for a correction, keep it for later, say that it was seen.
- **Seen** takes it out of the list and of every count, and sends nothing. It is a
  mark of the interface, kept with the views (`view.json`) as what was read of a
  mission already is: it is about what the person looked at, not about the agent,
  and the daemon decides nothing with it. The mark is what the work was (its branch,
  its commits, its lines): work that changes is new again. Nothing is hidden from
  Worktrees, where the work stays until it is proven to be in its base.
- The count of the top line is what is finished and not seen.
- A report volee holds (ADR 0079, 5.3) is one grey line under the list, with why
  and the key that sends it now. It is no line of the list, nothing selects it, and
  it is counted nowhere: it asks the person nothing.

## Consequences

- A yes reaches the agent up to three seconds later than before from this screen. The
  other screens did not change: `y` on a card leaves at once.
- If the interface is killed (not quit) in those three seconds, the answer is lost and
  the request still waits.
- A step whose agents wrote no summary has a title as good as their first sentence.
- Ten minutes is a guess that held on the nights that were tried; it is one constant.

## Alternatives considered

- **Mail**, a list of threads and a reader: it answers "who wrote" before "what
  happened".
- **A summary by a small model**: better titles in the prototype, but see point 5. It can
  come later, on demand, without changing the rest.
- **Sending at once with a way to undo**: there is nothing to undo once Claude Code
  has the answer.
