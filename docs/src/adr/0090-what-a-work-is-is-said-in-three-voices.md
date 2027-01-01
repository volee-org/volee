# 0090. What a work is, is said in three voices that are never mixed

- Status: Proposed. Builds on [0012](0012-finished-work.md) (the finished work),
  [0033](0033-agent-description.md) (the one-line description),
  [0079](0079-volee-looks-after-good-practice.md) (the proof of the check, 5.4),
  [0086](0086-the-work-is-read-as-a-pull-request.md) and
  [0089](0089-a-review-is-ended-where-it-is-read.md).
- Date: 2027-01-01

## Context

To review lists finished work by the name of its agent. The name does not say what the
work is, and the person opens each one to find out. What they need is already known to
volee, in several places and never together:

- **the request**: `LaunchRecord.task` (the task of a launch), the first prompts of a
  session (`Digest.first_request`, the `UserPromptSubmit` hook, 8000 characters kept),
  the action of a mission (`Action.goal` and its words), the objective of a mission;
- **the report**: what the agent said with `volee done` (`Action.result`) and the last
  words of its conversation (`Transcript.summary`);
- **the facts**: the proof of the check, the counts of git, the parts touched, the
  reading order, the marks and the approval of the person.

The first two are words. An agent that says "all tests pass" says so; volee saw a check
run on a commit, or did not. Put on one line without a label, the two read as one.

## Decision

**One answer of the daemon says what a work is, in three parts, and every line says
whose voice it is and where volee read it.** `change.summary`, and from a shell
`volee review <agent> --summary`.

1. **ASKED**: the request, as the agent received it (`Voice::Request`). The first found:
   for the result of a mission (its coordinator), the objective of the mission; the
   action of its mission the agent does, or did last; the task of its launch; the first
   request among the first prompts of its session.
2. **DONE**: what the agent said itself (`Voice::Agent`), labelled "its word, not a
   proof" on every screen: what it said when it ended its action, then the last words of
   its conversation when they say something else.
3. **TO KNOW**: what volee read or checked itself (`Voice::Volee`), one fact a line, each
   with its source: the proof of the check, the files, lines and commits (git), the parts
   touched when there are several (the manifests), the first file in reading order, how
   many files are read (the marks), what is approved.
4. **A text is carried as it was written**, with who wrote it as a type, never as a
   name: the person, an agent with its name, or not known (an agent called "person" is an
   agent). **It is the person's only when a fact says so**: an action whose asker the
   daemon checked (`volee mission ask`, an action the person wrote in volee). A mission
   with an agent above was asked by that agent.
   **A launch proves who launched, never who wrote.** When a launch is first written, the
   daemon keeps with it who called (the person, or the agent that called, as for a held
   question, ADR 0031), never what the call says of itself, nothing when it cannot tell,
   and nothing on a launch that had a row already, in any state. That fact travels apart
   from the writer (`Told.launched`): a screen says "launched by you", with the time, and
   never "your words" for it, because the person may launch a text an agent wrote (a
   command an agent proposed, a brief they pasted). The same holds for an action the
   person asked in volee: a screen says "asked by you", and keeps "your words" for a
   request proven typed in the session. One function says which it is for every screen
   (`Told::whose`). Who wrote the task of a launch is
   then: the agent whose words the daemon keeps itself and the task holds (an action an
   agent asked or proposed, what one said came of an action; 24 characters at least,
   spaces not counted): "<agent> wrote it, you launched it"; else the agent that launched
   it; else, for a launch of the person, not known. The action a launch makes for its own
   task is read the same way. A launch for an action that existed keeps nothing: the
   action says who asked. A launch written before volee kept that fact, or by a caller it
   could not tell, is as before: asked by the agent above when there is one, and with
   nobody above volee says "cannot tell who wrote it".
   A session started by hand has no launch: a
   prompt of a session says its text and not who typed it. The text that travels is 8000
   characters at most and says when it is cut; its first sentence is cut cleanly. A shell
   prints none of the characters that act on a terminal.
5. **One line in the person's language may stand beside a text** (`Told.line`: the line,
   its language, who wrote it and when), for a request written by an agent and for the
   report of an agent. **The person's own words are quoted as they wrote them, never said
   again**, in another language or in other words. Without such a line a screen shows the
   first sentence as written, and says that it is one.
6. **No model is called for this answer.** `line` is empty until a setting the person
   chose says who writes it (see below).

## What a line in the person's language would cost

What exists today, read in the code on 2027-01-01. None of it was measured in money for
this record: `claude -p` answers `total_cost_usd`, the review keeps it, and
`describe.rs` throws it away. Keeping that number is the first step, and costs nothing.

- **The description of an agent (ADR 0033)**: one run of `claude -p` with the small model
  (`descriptions.model_name`, `haiku` by default), no tool, no hook, in an empty folder.
  The prompt is about 1250 characters of instructions and at most 1500 characters of the
  task; the answer is two lines, 50 characters asked. Once per agent, again only when
  its task changes, never twice in 30 minutes, 5 calls at most for one task. It is on by
  default and is what the person already pays.
- **One more line in that same call** (the request said again in one sentence): the same
  input, about 200 characters more of answer. It covers ASKED for every agent at almost
  no new cost, and the run already exists. It does not cover DONE: the report does not
  exist when the description is written.
- **The review session (ADR 0011)**, when the explanation of a change is asked: it reads
  the diff anyway, so a line for DONE there is a few hundred characters more in a run
  that costs far more than the line. Only where a review runs: it is off by default.
- **The agent itself, at `volee done`**: its brief tells it to say what came of its
  action in a few lines; told the language of the person (ADR 0091), it writes its
  result in that language. No new call at all: the words are written in a context that
  is already paid. It stays its word, and covers only agents of a mission that say
  `volee done`.

**Recommendation**, for the person to decide: (a) the agent writes its result in the
person's language, by its brief, at no cost (ADR 0091 does this); (b) ASKED is said
again by the description call, one line more, only for a request an agent wrote, under
the setting that already switches the descriptions (`descriptions.model`); (c) a report
that is not in the person's language and that no agent of a mission wrote is said again
by the review session when one runs, never by a call of its own. Nothing is spent
without a setting the person chose, and the first sentence as written is always there.

## Limits

- Who calls is read from the processes above the call: the person is a call from a
  terminal with no agent above it, the same reading as every "only the person" gate. A
  program that runs a command in a terminal nobody of its own processes holds is read as
  the person there. This is why a launch says "launched by you" and nothing of who wrote,
  and the limit is the same as for those gates; it is not repaired here.
- volee keeps nothing of a command an agent proposes to the person in a pane: it cannot
  name that agent as the writer of what such a command launches. The text is then "not
  known", launched by the person.

- The first sentence is cut by rules, not understood: it is the first line that has
  letters, to its first full stop after twelve characters, 200 characters at most. A
  request that starts with a greeting gives a poor sentence; the whole text is one key
  away.
- The action an agent "did last" is the newest started action of its mission that names
  its launch. An agent used for several actions shows the last one.
- The last words are read from the transcript (ADR 0012): without one, DONE has only the
  result of the action, or nothing, and says so.
- The facts are of the commit the answer names (`tip`). The marks are the person's, and
  the answer counts them; it never carries a draft of a remark.
- Anybody who may read a change may read its summary: it carries nothing a tree and the
  work of an agent do not already give.

## Consequences

- One call on the socket, one flag of `volee review`. No new store, no schema change.
- To review can title a work by what was asked, and the review window can show the same
  three parts at its top: both read this one answer.
- `WorkView.summary` (the last words, or a commit subject) stays for the screens of
  today.

## Alternatives considered

- **One summary written by a model from everything.** It reads well and mixes the three
  voices for good: nobody can tell afterwards which half was checked.
- **Use the one-line description as ASKED.** It says what an agent is for, in 60
  characters, and is written by a model: it is given beside (`subject`), as what it is.
- **Put the three parts on the line of each agent in the list.** The list is built many
  times a minute; a transcript and several git commands per finished work do not belong
  there.
- **Translate the person's own request too, for a uniform screen.** Their words are the
  one thing on the screen nobody has to interpret.
