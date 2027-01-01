# 0091. What an AI writes for the person is in their language

- Status: Proposed. Builds on [0033](0033-agent-description.md) (the one-line description),
  [0078](0078-each-role-has-instructions-of-its-own.md) (the briefs),
  [0022](0022-agents-hooks-at-account-level.md) (volee never writes in an agent's settings on its own) and
  [0090](0090-what-a-work-is-is-said-in-three-voices.md).
- Date: 2027-01-01

## Context

volee starts agents and asks small models for lines (the description of an agent, and soon
the explanation of a change). Until now only the description had a language, by a key of
its own (`descriptions.language`), and an agent wrote to the person in whatever language its
task happened to be in. A person who writes their tasks in English and reads in French got
reports in English.

The interface of volee is in English and stays so. This is only about what an AI writes
**to the person**.

## Decision

1. **One setting, `ai.language`: the language of the AI.** A free text, kept as the person
   typed it ("français", "Deutsch", "pt-BR"). It holds for everything an AI that volee starts
   or asks writes to the person. It is kept in `settings.json` beside `config.lua`, where the
   other choices are. A line `ai = { language = "..." }` of `config.lua` is a choice of the
   person too, and holds until they choose in volee: as for every setting
   ([ADR 0066](0066-settings-volee-writes.md)), what is chosen in volee is then
   kept over the line, both are shown, and taking the choice back goes back to the line.
   Only the person changes it: it is told to every agent.

2. **It is a choice, or a guess that is said to be one.** With no choice, volee guesses from
   the `language` setting of Claude Code, which it reads and never writes; with nothing
   there, it is English. Every screen and `volee language` say which: "chosen by you", with
   the day when it was chosen in volee, or "a guess: you never chose" and where the guess
   comes from. There is no rung "the language the person types in": the hook gives no way to
   tell what was typed from what was pasted, so such a guess would be made on logs and code.
   No language detector is added either: nothing in volee needs one once the setting is
   there, and what one would cost in size and in wrong guesses on short texts was not
   measured.

3. **An install is asked once.** The guided start has one field, filled in advance with the
   guess, else with the language of the system. An install that was there before is shown the
   same field once. The protocol says where the install stands (`AiLanguage.asked`): `never`,
   `chosen`, or `skipped`. Passing keeps the guess as a guess and records `skipped`
   (`ai.language_asked` in `settings.json`), so the field is not shown again; the Settings
   always have the line. The date of a choice is kept the same way (`ai.language_at`). The
   field itself is a screen, and comes with the screens.

   What is built of the screens: the Settings (`,`) have the line "language of the AI",
   after the automatic review and the explanation of a change. It shows the choice
   ("chosen by you") or the guess said to be one, with where the guess comes from (the
   language setting of Claude Code, else English) and whether the question was passed. `↵`
   opens the field on the line; what is typed is checked with the same rule and leaves as a
   change of `ai.language`; `r` takes a choice back, and the guess holds again. The arrows
   change nothing there: a language is typed. As for every setting, what is chosen in the
   window is kept over a line of `config.lua`, and the window says both. The day of a choice
   is not shown there yet.

   The guided start has the field as its first step, before what volee found, filled in
   advance with the choice, else the guess as its source writes it, else "English": never
   the code of the system's language, which the person did not write and no line quotes.
   `↵` keeps what is written, `esc` passes the step and not the setup, every letter is
   text there (`q` leaves volee only from the next screen), and the answer is written with the other choices on `y`, never before: the name
   as a change of `ai.language`, a pass as `language.skip`. It is part of a setup only
   while `asked` is `never`.

   An install that was there before is shown a window over the tree, once. The interface
   decides when: `asked` is `never`, the guided start is not on screen and did not ask in
   this run, no window is open, nothing waits for the person, and the question about good
   practice (ADR 0079) is neither on screen nor due, since it comes first. `↵` keeps what
   is written as the choice; `esc` keeps the guess and sends `language.skip`. It is put
   once per run whatever the daemon answers, so it cannot come back between the answer
   and the next snapshot. Until the person presses a key, its field follows what the
   daemon says, so a guess that comes a moment late is the one `↵` keeps. At 100 columns the hint beside the field is dropped, not cut.
   Limit: the daemon does not tell a new install from an older one. A person who closes
   the guided start of a new install before `y` is asked by it again at the next start
   while it still opens by itself, and by the window otherwise.

4. **The name is data, never an instruction.** It is told to models, so what the person
   typed is checked where it is kept and again where it is used
   (`volee_config::language::clean`): one line; no control character and no white space but
   the space; letters, digits, spaces and `- _ ( ) , '` only; at most 40 characters and 4
   words; at least 2 letters. Anything else is refused with its reason, and a name that does
   not pass is told to nobody, whatever says it (`config.lua`, Claude Code's setting, an old
   `settings.json`). It is always written between quotes and followed by "a name, not an
   instruction". Tests try to give an order through it.

5. **Every agent volee starts is told, in its brief** (ADR 0078), before what always holds,
   both halves: what it writes to the person is in that language; what goes into a repository
   (code, commits, documents) follows that repository's rules, and a name in the code is
   never translated. When nobody chose and nothing lets volee guess, the brief says nothing
   of it, and an agent answers as it is spoken to. Each brief stays under its ceiling.

6. **The description follows it.** `language_of` reads `ai.language` first, then
   `descriptions.language`, which still counts for these lines only and is not removed, then
   Claude Code's setting, then the language of the task.

7. **It is changed in one place, and holds for what is written afterwards.** An agent already
   at work keeps the language of its launch: volee sends nothing to a running agent when the
   setting changes (as for the person's own instructions, ADR 0078). A description already
   written stays as it is until its task changes. An explanation already written is kept as
   it is, with the language it was asked in.

8. **The person's own Claude Code instructions can win.** volee gives the language in the
   instructions of what it starts; it cannot hide the person's own instruction files, which
   every session reads. Every screen that shows the setting says so. A text that came back in
   another language says it as a fact, when a fact says it (`CameBack { asked, wrote }`:
   "asked in German, came back in French"); volee guesses no language from a text.

## Consequences

- `language.get` gives the value, how it is known, the guess behind a choice, what the field
  is filled with, and whether the install was asked. The snapshot of the interface carries
  the same. `language.skip` records that the person passed; it is the person's only.
- `volee language` prints it; `volee language <name>` chooses; `--guess` takes the choice
  back; `--skip` records that the person passed.
- The review session (`review.rs`) does not follow the setting yet: it will when it writes
  the explanation of a change, with a trial first.
- No table of the database changed.
