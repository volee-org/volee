# 0051. A message to an agent is stored first, handed over once, and proven

- Status: Accepted. Supersedes the parts of
  [0013](0013-merge-and-fix-requests.md) and
  [0015](0015-launching-and-proposing.md) that limit what volee sends to a fix
  request, and to reports ([0030](0030-reports-to-the-parent.md)). Amended by
  [0061](0061-all-work-is-a-mission.md): the next action of a mission is a letter too.
- Date: 2026-12-24

## Context

To say one sentence to an agent, the person had to open its conversation. With
ten agents that is most of what they do. volee already had two ways to reach a
session without typing in its terminal, for a fix request: the session's own
socket, and `claude --bg --resume` for a stopped one. But it told the person
that a text was delivered on two signs that prove nothing. Measured with Claude
Code 2.1.358 on real sessions:

- A text written on the socket of a session that works is in the transcript at
  once, as `queue-operation enqueue`. The agent has not read it: it does at its
  next step, and never if the session ends before.
- An agent that turns to work may do so for another reason.
- **The `UserPromptSubmit` hook fires with the text when the agent takes it**,
  at rest (within a second) and in the middle of a turn (when the running tool
  ends). The transcript then shows it in a turn.
- A draft at the session's prompt stays there, untouched, while the message
  starts a turn.

A person who reads "delivered" goes away. A message that is lost without a
word, sent twice, or answers a permission by accident costs more than the time
it saved.

## Decision

- **The daemon carries the messages.** `letters.send` stores one and answers;
  the daemon hands it over. A key given by the client makes a request asked
  twice one message.
- **Four states, each a fact:** `waiting` (volee holds it, and why), `sent`
  (handed over, nothing proves that it arrived), `arrived` (the prompt hook has
  it, or the transcript shows it in a turn), `not arrived` (and why). Silence
  is never an arrival. It is a loss only once the session is over, or after 24
  hours; a proof that comes late still wins.
- **Handed over once.** The message is marked `sent` in the database before a
  byte leaves. A daemon that dies right after hands nothing over again: it only
  looks for the proof. A stopped session is resumed once. Claude Code makes a
  copy of one cut a few seconds ago ([0052](0052-resuming-the-agents-that-were-cut.md)):
  volee waits five seconds first, stops a copy at once, and asks again, three
  times at most, as the session itself had nothing. A
  released worker ([0050](0050-one-branch-per-mission.md)) is resumed only in a
  directory that is there and that no other worker has. It then has its place
  again, given under the lock that gives the places. To send
  again is the person's choice, and another message.
- **Never into a question.** A session that asks a permission, a question or
  shows a dialog gets nothing until it is answered; the message waits and says
  so. Nothing is ever typed, so a draft of the person's is never touched.
- **One hand at a time on a session.** Messages, reports, fix requests and
  roles share a lock per session: two resumes at once would start a copy.
- **Each case has its way.** Working: its socket, read at its next step. At
  rest: its socket, which starts a turn. Stopped: `claude --bg --resume` with
  the text, from its directory; one the person ended in volee, only by a message of
  theirs ([0030](0030-reports-to-the-parent.md)). Starting, or its mission is being
  closed: it waits. Closed mission, missing
  directory: refused, with the reason. A multiplexer changes nothing.
- **Only the person signs as the person.** The daemon reads who calls from the
  process at the other end of the socket and its ancestors. An agent writes
  only to those under it, in its own name, with a text that says the person did
  not write it; words that copy volee's signature are refused. When volee
  cannot tell who calls, it refuses. A fix request, signed as the person's,
  now has the same check: it had none.
- **What is written is not lost.** The interface keeps one draft per agent, on
  disk and readable by the person only, whatever closes the window. It goes
  when the daemon holds the message, and comes back when a message is taken
  back or did not arrive.

## Consequences

- Without hooks the proof is the transcript, looked at from three seconds on.
- Claude Code shows the text as a message from another session, and a session
  in a stricter permission mode may hold it for the person. The state then stays
  `sent`, and volee says to look at the conversation.
- A message can arrive while volee still says that nothing proves it. The
  person who sends it again then sends it twice, knowingly.
- A session can start to ask between volee's last look and the moment the text
  is on its socket. Measured with both dialogs open: Claude Code queues the
  text, and nothing is answered by it.
- A process an agent detaches on purpose from its own ancestors was taken for
  the person's shell; without a terminal, it no longer is
  ([0059](0059-in-doubt-it-is-not-the-person.md)). This stops an agent that tries
  the obvious ways, not a program built to deceive.
- The text of the messages is in volee's database, for as long as its events
  ([0043](0043-old-events-are-erased.md)). The Journal, kept for ever, says how
  each went and never its words.
- Reports and fix requests keep their own, weaker sign of delivery for now.

## Alternatives considered

- **Type in the agent's terminal:** needs a multiplexer, breaks a draft, and
  could answer a dialog.
- **Send at once from the client:** a message to an agent that asks something
  would need the window to stay open, and two clients could send together.
- **Try again until it is proven:** the proof can be late, and an instruction
  carried out twice is worse than one said not to have arrived.
- **Refuse a message to an agent that asks:** the person would have to come
  back, which is what this avoids.
