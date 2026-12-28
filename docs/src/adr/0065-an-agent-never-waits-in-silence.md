# 0065. An agent never waits for the person in silence

- Status: Accepted. Amends [0010](0010-held-permissions-and-questions.md) and
  [0027](0027-question-through-its-dialog.md) (how long a question is held),
  [0032](0032-sound-when-an-agent-needs-you.md) (one reminder) and
  [0045](0045-volee-lists-its-anomalies.md) (a fifth kind).
- Date: 2026-12-27

## Context

Work stopped for whole nights while nobody knew that it waited for the person. Three
ways, all seen:

- an agent ended its turn with "I wait for your go" as text. volee listed it as idle
  or finished, among those that need nobody: no color, no count, no sound;
- a question was asked with the question tool and nobody was there for an hour. The
  hold ended, the card left, and only the agent's terminal still asked;
- a lead had told its agents not to use the question tool, or an agent asked the
  person to go and type a sentence in another session.

The sound of 0032 plays once. The notification was not sent while a volee was open,
even behind other windows.

## Decision

1. **Waiting for the person is a state**, whatever way the agent says it. An agent
   carries `waits_for_person`: since when, its words, and whether it said so itself. It is
   counted, listed, colored and called as a question is.
2. **Two sources, told apart on screen.**
   - *Said*: the agent runs `volee waits "<why>"`, from a session volee lists: Claude Code's
     today. The process that calls says which one; the session it names is no proof.
   - *Guessed*: the daemon reads the last words of the turn, in English and French, by a pure
     function with a table of sentences that match and of sentences that must not. It prefers to
     miss one than to call for nothing: a courtesy, a build, another agent are not the person. The
     screen says "seems to". "You" is the person only when the person started the turn; in an answer
     to an agent, only words that name the person count, and the question the message ends with
     (point 11). The one who waits must be the agent, or its own work: a form that waits for the
     user is something it tells about. A question that ends the report of an agent under another is
     for that one first (point 11). Who started a turn is read from the envelope of the message
     before its words: an agent may quote the person.
3. **What ends a wait** is the word of the person, from volee or in the terminal. `x`, in the
   tree, in Messages and in its conversation in NORMAL, sets a guess aside, until a later turn
   says it again. The screen changes at once, and back if the daemon refuses. What an agent
   says, a question and a permission are answered, while the agent is there. Once its session ended, `x` also sets
   aside what it said or asked: it may never start again (its folder is gone, each resume
   fails), and its line would stay for ever, and hold its mission open. Besides:
   - a guess comes from the last message only. Another agent that speaks ends it, and so does
     a turn that ends with other words, a report of volee included. The same sentence
     after a report is the same wait; another one is a new wait;
   - what an agent said ends when it ends a later turn that the agent above it started, without
     saying it again, and when it says so (`volee waits --over`). A turn that a report of
     volee started ends nothing;
   - after a left arrow, the next session shows what the one before waited for, until it has a
     turn of its own. A `/clear` ends it.
4. **A question is held for a day**, or for `hooks.permission_timeout` when that is
   longer. A permission keeps its hour: a night-old permission is about a state that
   may have changed.
5. **A question whose hold ended is not lost.** The hook events say that it was asked and
   not answered, so it stays in For you. When its session ended, the answer goes as a
   message of the person ([0051](0051-writing-to-an-agent.md)) that quotes the question.
   While its dialog is still open, no message can answer it: volee says that only
   the terminal can, and never types there. A session that starts again shows no dialog:
   its question is answered by message.

   Only the person's answer, a turn they started or `x` once its session ended ends it. One they
   closed with `esc` is over when Claude Code says that it waits at its prompt. A message that does not arrive
   brings it back, with the answer to send again.

   A session that is killed says nothing, and the hook that held its question may go on without
   it. `volee hook` looks for its parent every second and ends with it, but its parent may be a
   shell that outlives the agent. So the daemon also lets go of a card whose session ended, or
   whose process is gone when the person answers. Claude Code lists a session opened by hand
   only while it runs: volee keeps the process of each one that asks, and once it is listed no
   more **and** its process is gone, shows it as ended, with its question. A listing says who
   ended as of the moment it was asked for, not of the moment git was read. An answer is recorded as given only once the hook has taken it.
6. **The sound comes back once**, after `sound.remind_after` (30 minutes), for what still
   waits.

   **In `sound.quiet_hours`, neither sound nor notification**, the first one of a call
   included, and for every kind. What waits stays on the screen: marks, counts and
   lists do not change. Their end is one sound and one notification, each by its own
   settings, whatever the number of things that wait, and nothing when nothing does.
   There are none by default. Four choices go with it:

   - what had its reminder before these hours does not ring at their end: an old wait would
     ring every morning;
   - what came during them rings once, at their end, with no reminder after: that alert is
     the only one;
   - work that finished during them is not told at their end: it waits for no answer;
   - without reminders (`remind_after = 0`), their end tells only what came during them.

   The daemon looks at the clock and at the settings every five minutes while they last,
   so that a daylight saving change or other hours apply. It keeps when they
   ended: a daemon that starts later tells an end that none told, and never one twice. It
   waits for any such time by steps of a minute, because its timer should stop while the
   computer sleeps; that was not measured.
   **A setting that cannot be read never cuts both the sound and the notification.** Each key of
   `sound.json` is read apart. A wrong `enabled` or `quiet_hours`, or a broken file, makes
   no sound: silence may be what was asked. The notification keeps its defaults, and volee says on
   screen which file and which key, and what it cuts, until it is fixed.
7. **An open volee nobody looks at does not count.** The interface tells the daemon when its
   terminal gains or loses the focus, and the notification is sent when no open one has
   it (`sound.notify_unfocused`).
8. **Every instruction volee writes says the same**: what only the person can decide is
   asked with the question tool, by the agent that needs it; the person never types or
   copies a sentence from one session to another; a lead never forbids that tool to
   its agents. An agent with no such tool runs `volee waits`, or `ask_human` when volee does
   not list it.
9. **`volee anomalies` lists** an agent that has waited in its words for 15 minutes
   (`not-asked`), and a question whose hold ended.
10. **What waits for the person is not skipped.** An agent with something to answer is not free,
    whatever way it asked and even when its session ended: the next action of its mission
    ([0061](0061-all-work-is-a-mission.md)) stays in the list, goes to no other agent in its
    place, and reaches it after the answer. It is not reminded, not released, and the
    report to the agent above says what it waits for. What goes with it:

    - a guess holds the next action too, although it can be wrong. The report to the
      coordinator says that it is a guess, and that it frees the agent when it writes to it;
      the person frees it with an answer or with `x`;
    - to start, after those words, a step that agent proposed itself is an answer to the
      guess: it reaches the agent at once. Only the person's start counts, or that of a lead
      they let answer (ADR 0031), and only for a guess: a question, a permission or a wait it
      declared still holds it. volee told agents that a step they propose "waits for a yes";
      they repeated it, and the yes itself was held for ever. No sentence volee writes to
      an agent may be read as a wait when the agent repeats it, and a test reads them all;
    - an action that is held is said to be, with what holds it and the two ways out, by
      `volee mission start` and in the list of the mission;
    - only that agent waits. Another agent of the mission that is free, or an action started
      with `now`, goes on beside an unanswered question: volee does not know which actions
      depend on the answer, and who does says so with what an action waits for.

    A question whose hold ended, and what an agent says itself, also keep its mission from
    closing; the refusal says to answer, or to set it aside when its session ended. A guess
    does not: "shall I close the mission?" is answered by closing it.

11. **The question that ends a turn is for whoever reads it** (2026-12-28). The person chose an
    answer in the question of an agent, and that turn was cut within seconds. The message of another
    agent then started a turn, which ended with a plain question ("Do you want me to go on with the
    refunds?") and a task still running behind it. volee listed the session as finished, for two
    reasons, each enough: it took "you" for that agent, since an answer chosen in a question was not
    counted as the person's word in that turn; and it read no question while a task ran. The person
    waited for hours for something that waited for them. But the last words of a turn are never read
    by the agent that started it: it gets only what is sent to it. The person reads them, or the
    agent above, in the report. So:

    - **with nobody above**, that question is the person's, whoever started the turn. Not when
      something shows that another agent is to answer: the question names it, or a role, first
      (`Question for the lead: ...`), or the same question went to an agent with `SendMessage` in
      that turn (two telling words in common at least, and half of those of the shorter one). A turn
      the person started has no such exception;
    - **with an agent above**, that one has it first: the report starts with it. The person sees it
      at once, without a sound: the card says `asked <who>`, and For you has a line for it, apart
      from what waits for them. Without an answer in five minutes, or at once when the one above is
      stopped or cannot be told, it becomes a wait of the person, by the rule of the questions held
      for a lead ([0031](0031-the-lead-answers-for-the-person.md)). One that said in the same turn
      what came of its action, and has no other to do, only offers more ("Do you want me to do X
      too?"): its line stays, until `x`, and never rings. Meanwhile the agent is not reminded of its
      action: a reminder would start a turn, and end the question. Nor does it get its next action,
      for the same reason, unless the person or an agent above asked for that action, or chose it,
      after the question;
    - **the person's from the start**, whoever is above: a question that names them, or asks for
      "your approval" in a turn no agent started;
    - **and what follows a turn they cut**. The person spoke, typed or chose an answer, no turn
      ended since, and somebody else speaks: the turns that follow speak to the person too, until
      they speak again or a turn ends asking nothing. `esc` pressed on purpose, then a message of an
      agent, may then call for nothing.

    A task left running hides no question: it may run for hours, and when it ends the agent has
    another turn, whose last words count. The report to the one above does not wait for it either.

    An outright "I wait for your go" in an answer to an agent still counts for nothing, but in that
    last case: agents do write it after they sent the same thing.

    The report to the agent above starts with what the agent waits for, `waits for the person, in
    words: "..."`, and no more with the end of its turn.

12. **A turn that was cut and did not go on is said** (2026-12-28). In the case of point 11, volee also
    listed the agent as idle for the minutes after the cut: the person had answered, and nothing
    said that the answer led nowhere. No hook tells a cut. The transcript does: its last entry is
    `[Request interrupted by user]`, with its time, until something else happens in the session.
    So, when the person had told the agent something in that turn (typed, or chosen in a
    question), the agent rests, and a minute went by:

    - the card, the list, Messages, `volee agents` and the report to the agent above say
      `interrupted`. In Messages, one answer sends "go on" as the person's message, and another
      sets the line aside. It goes by itself as soon as the agent works again;
    - **it makes no sound and no notification.** The person pressed `esc`, most often to write
      something else, and nothing tells volee whether they are writing it;
    - **it holds nothing**: the next action, a release and a close go on as before. It is no
      question, and what comes next is what ends it;
    - a turn that another agent started, and in which the person said nothing, is not said:
      nobody waits for its end. A request taken back before the agent began leaves no such entry,
      and the text is back at the person's prompt: nothing is said either.

## The day, and the connections already written

The hold of a question is the timeout written in the hook entry of `PermissionRequest`, in
the account settings of Claude Code. volee does not change them by itself
([0022](0022-agents-hooks-at-account-level.md)): the entry of an earlier
version is outdated, and volee offers the update at its next start, as for any other
([0027](0027-question-through-its-dialog.md)). Until the person agrees:

- Claude Code stops the hook after the time it was given, an hour by default;
- the question becomes one whose hold ended (point 5): still counted and shown, and answered in
  the terminal while its dialog is open.

Agents that volee launches get the entry with `--settings`. Claude Code reads its
settings when a session starts: one that already runs keeps what it had.

**Measured** with `journeys/long_hold.py` on Claude Code 2.1.358: a question held for 65
minutes was still held by volee and open in its terminal, and the answer given in volee was the
result of the tool. Claude Code accepts such a timeout, then, and goes past the hour it gives by
default. **Not measured**: the whole day. Its documentation gives no maximum; if it cut the hook
before, point 5 is what remains, with nothing lost.

**When the daemon stops**, a held question loses its hook, and its dialog stays in the
terminal. The new daemon finds in the hook events that it was asked and not answered,
and shows it as one that only the terminal can answer. A hold is not taken up again:
nothing lets volee answer a hook that has ended.

## Consequences

- A guess can be wrong, both ways. A wrong one costs a red line and a sound, and a key to
  dismiss it; a missed one is as before.
- An agent the person talks to in its terminal, and that ends its turn with a question,
  rings too: volee cannot see that the person reads that terminal.
- volee does not list Codex, OpenCode and the others: they give it no last message, and it
  refuses their `volee waits`, saying why. Only `ask_human` says that they wait. Their
  question is not held either.
- A question whose hold ended is shown on its agent. One opened by hand, killed before volee
  ever listed it (within seconds of its start), is not known, nor is its question.
- A session that starts again while no daemon runs is told from the time Claude Code gives for
  its start. When it gives none, its question shows again only once that session ends.
- A turn the person cuts with `esc` has no `Stop`, and no hook tells it later:
  measured on 2.1.358, none came in three minutes, whether it ran a command, wrote or
  asked. Point 12 reads it in the transcript: if that entry changes its words, the agent
  is said to be idle, as before. What another agent starts after that cut speaks to the person too (point 11): a call for
  nothing is possible, never a missed one.
- Without a terminal that reports its focus, an open volee counts as looked at, as before.
- Known limit: when the interface panics, the terminal is given back but goes on reporting its
  focus, and may print `^[[I` and `^[[O` until it is reset. Left to a later version: it
  takes a panic hook of volee's own.
- Known limit, left to a later version: a message of the person that has no proof of its
  arrival counts as an answer on its way, and holds the next action of that agent up to a day.
- The answer sent as a message starts a new turn; the model reads it as words, not as the
  result of its tool.
- A model can still ignore the instructions. That is what point 2 is for.

## Alternatives considered

- **Ask a model whether the message waits for the person.** Better ears, but a call for each
  end of a turn of each agent, and an answer that changes from one time to the next.
- **Refuse the end of the turn** (a `Stop` hook that sends the agent back to ask with its
  tool). It would act in the agent's place on a guess, and loop when it is wrong.
- **Hold without a limit.** `ask_human` does. Claude Code asks for a number, and a
  hook process stays alive for each question.
- **Repeat the sound until somebody comes.** It gets turned off, and then nothing is heard.
- **Type the answer in the dialog.** Refused by
  [0015](0015-launching-and-proposing.md) and
  [0017](0017-live-view.md).
