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
   - *Said*: the agent runs `volee waits "<why>"`. Any AI can.
   - *Guessed*: the daemon reads the last words of the turn, in English and French, by
     a pure function with a table of sentences that match and of sentences that must
     not. It prefers to miss one than to call for nothing: a courtesy, a build, another
     agent are not the person. The screen says "seems to". "You" is the person only when
     the person started the turn; in an answer to an agent, only words that name the
     person count. A question that ends the report of an agent under another is for
     that one.
3. **What ends a wait** is the word of the person, from volee or in the terminal. A guess
   also ends when another agent speaks to it. A report or a reminder volee writes
   ends neither. `x` sets a guess aside, until a later turn says it again, and only a
   guess: what an agent says, a question and a permission are answered.
4. **A question is held for a day**, or for `hooks.permission_timeout` when that is
   longer. A permission keeps its hour: a night-old permission is about a state that
   may have changed.
5. **A question whose hold ended is not lost.** The hook events say that it was asked and
   not answered, so it stays in For you. When its session ended, the answer goes as a
   message of the person ([0051](0051-writing-to-an-agent.md)) that quotes the question.
   While its dialog is still open, no message can answer it: volee says that only
   the terminal can, and never types there.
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
7. **An open volee nobody looks at does not count.** The interface tells the daemon when its
   terminal gains or loses the focus, and the notification is sent when no open one has
   it (`sound.notify_unfocused`).
8. **Every instruction volee writes says the same**: what only the person can decide is
   asked with the question tool, by the agent that needs it; the person never types or
   copies a sentence from one session to another; a lead never forbids that tool to
   its agents. An agent with no such tool runs `volee waits`.
9. **`volee anomalies` lists** an agent that has waited in its words for 15 minutes
   (`not-asked`), and a question whose hold ended.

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

**Not proven yet**: that Claude Code accepts such a timeout and holds past an hour. Its
documentation gives no maximum. `journeys/long_hold.py` measures it (65 minutes). If
it did cut the hook before, point 5 is what remains, with nothing lost.

**When the daemon stops**, a held question loses its hook, and its dialog stays in the
terminal. The new daemon finds in the hook events that it was asked and not answered,
and shows it as one that only the terminal can answer. A hold is not taken up again:
nothing lets volee answer a hook that has ended.

## Consequences

- A guess can be wrong, both ways. A wrong one costs a red line and a sound, and a key to
  dismiss it; a missed one is as before.
- An agent the person talks to in its terminal, and that ends its turn with a question,
  rings too: volee cannot see that the person reads that terminal.
- Codex, OpenCode and the others give volee no last message: only `volee waits` and
  `ask_human` say that they wait. Their question is not held either.
- Without a terminal that reports its focus, an open volee counts as looked at, as before.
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
