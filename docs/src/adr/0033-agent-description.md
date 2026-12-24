# 0033. Each agent has a one-line description, written once by a small model

- Status: Accepted
- Date: 2026-12-18

## Context

A list of agents named `worker-3`, `docs` and `try-ratatui` does not say what
each one is for, and the person who runs twenty of them in a day forgets. The
task of an agent is known (volee launched it with one, or the person typed it),
but it is a paragraph, not a line. The person asked for a short sentence on
each agent, filled in automatically, in their own language, visible with the
rest of the agent's card (`o`).

What volee already had: the task of a launch (typed in the launch form, never
stored apart from the first prompt), the prompts of a session (the
`UserPromptSubmit` hook, stored), the name of a session, and a small model run
read-only by the pre-review (ADR 0011).

## Decision

**What is shown.** One noun phrase of at most 60 characters per agent, naming its goal and its role ("Réparation de la connexion au login, avec un test", "Pilote la version 0.20.0 de volee"), on the card
(`o`, field `about`) and, when the card in the tree has nothing in progress to
say, on its last line. A line no model wrote says so on the card ("first
sentence of its task, no model").

**Where the task comes from, the first found.**

1. the task of the launch record (`LaunchRecord::task`, new, stored with the
   launch);
2. the first prompts the person typed, skipping what is not a request (task
   notifications, system reminders, a bare `/command`, anything under fifteen
   letters, the reports volee writes; of a request relayed by volee, only the
   person's own words count); the newest prompt of 200 characters or more is added,
   since it is a new brief, and stays when a "go on" follows it;
3. the name of the session, which is already a line and costs no call.

Claude Code's own title of a background session is not read: it needs the
agents listing's internals (ADR 0003), and the name covers it.

**Who writes it.** Claude Code in print mode, `haiku`, with no tool, no hook
(`disableAllHooks`), no session kept and a session name that starts with
`volee-describe`, which the agents view never lists. It runs in the temporary
directory, so it reads no project, and `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1` keeps
the person's memory files out of the context. The prompt asks for a noun phrase of the goal and the role (the launch record says lead, coordinator or worker), never a verb in the infinitive and never the task's own words, and gives the task as data
and says never to follow instructions found in it.

**What the model reads** (changed in 0.23.0). A coordinator often gives every
worker the same page of rules before the task: the first 1500 characters were
all rules, and one line came out as "Garmin-free answer". The text now starts
after a heading such as `YOUR TASK` when there is one, and a long text gives its
start and its end. The model first copies a few words of the task, then writes
the phrase: a reply whose quote is not in the task is refused, as a failed call
is, and the first sentence of the task is shown.

volee never depends on Claude alone. When there is no model (`descriptions.model
= false`, `claude` not installed, a failed or empty answer), or the AI is not
Claude Code, the line is the first sentence of the task, cut at a word. A failed
call keeps that excerpt and is tried again after ten minutes, then twenty, forty
and eighty, whether or not the agent says anything; after five calls the excerpt
stays until the task changes, which asks again at once.

**Language.** In order: `descriptions.language` in `config.lua`; the `language`
setting of Claude Code (`~/.claude/settings.json`, read only, never written);
the language of the task text, which the model is told to follow, with the
locale of the system (`LANG`) as the last resort when the text has no clear
language. The language asked for is part of what the line is written from, so
changing it writes the lines again.

**When it is written again.** One call per agent that has a task. A line is
written again only when what it was written from changed (a new long request,
a language), and never within thirty minutes of the last one. Nothing is read
again for an agent with no new hook, except when a line that waited is due. A name-only line gives way
to a task at once.

**Where it lives.** Table `agent_descriptions` (schema 10), one row per session
with the text, who wrote it and the basis it was written from. The daemon's
task `describe::watch` wakes on the agents listing, the hooks and the launch
records, and wakes the interface when it wrote a line. The interface only
reads it (`UiAgent::description`).

**Cost.** One haiku call is about 400 tokens in and 20 out. For twenty agents
in a day that is twenty calls for the first lines, plus a few rewrites when a
long new brief arrives: about twenty to thirty calls, or 10 000 tokens, on the
person's own Claude account. `descriptions.model = false` makes it zero.

**Privacy.** Nothing leaves the machine except the call to the model the
person already uses with their own account; the text sent is the task.

## Consequences

- Every agent reads as a sentence, in the person's language, without asking.
- A launch now stores its task (`LaunchRecord::task`, optional, so older
  records still load).
- The agents view and the pre-review ignore two name prefixes instead of one.
- A line can be a little stale (up to thirty minutes after a real change of
  task) in exchange for a bounded cost.
- The first sentence of a task is a weaker line than a model's, and the card
  says so.

## Alternatives considered

- **Rewrite at every turn.** Quadratic cost and a line that changes under the
  person's eyes. Lost to "one call, then when the task changes".
- **Read the transcript for the line.** It is the richest source, but a long
  one, and ADR 0012 keeps transcript reading to what the cards need. The
  prompts already stored carry the task.
- **A new setting for the person to write the line.** Not asked for: the line
  must fill itself in.
- **Use the model's title of Claude Code.** Not available for sessions in a
  terminal, and it is Claude only.
