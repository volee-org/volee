# 0083. A project is checked by facts, and prepared for agents only on a yes

- Status: Proposed. Builds on [0079](0079-volee-looks-after-good-practice.md) (three
  positions, the rules of an advice), [0061](0061-all-work-is-a-mission.md) (every
  launch is a mission, a proposed action starts only when chosen),
  [0023](0023-neutral-detection-of-ais.md) (each agent program says which files it
  reads) and [0053](0053-preparing-a-worktree.md) (the content of a settings or local
  file is never shown).
- Date: 2026-12-29

## Context

An agent works as well as the project lets it: instructions it loads, a command that
says pass or fail, a structure that is written down, permissions that do not stop it at
every command. Most projects have part of it, and nobody looks.

Read in the pages of Claude Code on 2026-12-29:

- "target under 200 lines per CLAUDE.md file. Longer files consume more context and
  reduce adherence." (<https://code.claude.com/docs/en/memory>)
- "Claude treats CLAUDE.md files and auto memory as context. They aren't enforced
  configuration." (same page); a hook, a deny rule or a managed setting is what "Claude
  Code (the harness) *has* to execute" (<https://code.claude.com/docs/en/best-practices>).
- `/doctor` counts as a defect "checked-in CLAUDE.md content Claude could derive from
  the codebase", "such as directory layouts, dependency lists, and architecture
  overviews" (<https://code.claude.com/docs/en/skills>, memory page).
- "`Bash(*)` is equivalent to `Bash` and matches all Bash commands."
  (<https://code.claude.com/docs/en/permissions>)
- "Claude Code can read AGENTS.md as your project instructions.", and to load both,
  "put an `@AGENTS.md` import in a `CLAUDE.md` next to it." (memory page)

Claude Code already does much inside one session, and volee redoes none of it:

| Claude Code | What it does | What volee does with it |
| --- | --- | --- |
| `/init`, and `CLAUDE_CODE_NEW_INIT=1` | writes a first `CLAUDE.md`; with the variable, asks, explores, and "presents a reviewable proposal before writing any files", skills and hooks included | the setup agent starts from the project as it is, and the brief names `/init` as the way for somebody who wants only that file |
| `/doctor`, `/doctor prompt-audit` | duplicate or derivable instructions, unused extensions, slow hooks, "outdated or conflicting instructions" | pointed to from the check; volee judges no wording |
| `/fewer-permission-prompts` | "common read-only Bash and MCP tool calls", added to the project's `.claude/settings.json` | pointed to from the permissions line; volee proposes no rule from a transcript |
| the `claude-code-setup` plugin | recommends hooks, skills, MCP servers and subagents for a codebase | pointed to; whether it only reads was not confirmed from an official page |

What none of them does: look at every project of the machine without a session, say the
same thing for another AI, fit what is expected to the size of the project, turn a rule
into a check, and notice a decision while the work is done.

## Decision

### 1. A check per project: facts, no AI

`volee project check [<name>] [--json]`, and a window of the interface. It reads names,
counts and a few known keys, runs a handful of git commands, and is kept per commit of
the default branch. No model is asked, nothing is written.

| Line | The fact |
| --- | --- |
| Instructions | which files are there for each AI volee knows (`AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `.github/copilot-instructions.md`), their length in lines against 200, whether `CLAUDE.md` imports `AGENTS.md` |
| Dead references | a path or an `@import` an instruction file names that is not in the tree; a script or a recipe it names that the project does not define |
| The command that proves the work | named in the instructions or in the project's settings of volee, and defined by the project |
| Architecture | a file with a known name (`ARCHITECTURE.md`, `docs/**/architecture*`), and the parts of the project it does not name (workspace members, else top-level folders) |
| Permissions | the project's `.claude/settings.json`: how many rules, and how many of a kind a fixed table calls wide (`Bash`, `Bash(*)`, a wildcard right after an interpreter or a tool that runs anything, a default mode that asks nothing) |
| Hooks | which events have one in the project's settings, and whether the script each names exists |
| Decisions | a folder with a known name (`docs/adr`, `docs/decisions`, `adr`), how many records, the date of the last |
| Automatic checks | a CI file, a pre-commit setup, and whether the proving command is named in the CI |
| Local files | whether `.env` and `.claude/settings.local.json` are ignored by git, by name |

- **Never the content of a settings or secret file.** A rule can hold a token. Of a
  settings file volee says kinds, counts and line numbers, and opens the file in the
  person's editor on one key. `settings.local.json` and `.env`: their name only.
- **Each line says a state, its fact with its number, and why in one line**, with the
  page it rests on. There is no score: a score is gamed, and it ranks projects nobody
  asked to rank.
- **Architecture belongs in a file of its own, not in the instructions.** The page
  above counts an overview inside `CLAUDE.md` as a defect. The check asks for the file
  and for one line of the instructions that names it.

### 2. Three sizes

What is expected depends on the project. The size is guessed from facts (tracked files,
workspace members, people who committed in ninety days), shown with its reason, changed
by the person, kept in `repos.json`.

| Size | Expected |
| --- | --- |
| small (a script, one part, one person) | short instructions with the proving command; local files ignored |
| medium (an application) | and: architecture written, exact project permissions, the check in CI |
| large (several parts or several people) | and: decisions recorded, rules scoped by path, a check of the structure |

A line beyond the size is shown as "not expected at this size", never as missing.

### 3. Setting it up, on a yes

- The person asks for it from the check (one key), or answers yes to an advice
  (`project_ready`, class **advised** of ADR 0079, once per project, never during work).
- It is a mission of one agent, on a branch, in a worktree. **volee writes nothing in
  the repository.** The agent does, and its work is read and merged like any other
  (ADR [0084](0084-the-work-is-read-as-a-pull-request.md)).
- The brief volee writes is short and says, in this order: read first; describe the
  structure that exists before proposing another; ask the person with the question
  tool, a recommended answer first, and few questions; say what looks weak as a
  question, never as a change; **never move or rewrite code**; keep the instructions
  under the target; one commit per topic, permissions and hooks in a commit of their
  own so that it can be dropped.
- **Rules that are checked.** For each rule it would write, the agent says which it is:
  checked by a tool the project has (then the instructions name the command, not the
  rule), checked by a small test or a lint it adds (dependency direction, a forbidden
  import), held by a hook, or only written. Only the last kind costs context at every
  launch, and the brief gives it a budget by size.
- **Permissions are the person's decision.** The agent proposes exact commands only,
  each with its reason, never a rule the table of section 1 calls wide. The check runs
  again on the branch, and the review says "1 wide rule proposed" before the merge. A
  tracked `.claude/settings.json` in a branch is code to read, and is shown in the diff.
- **Another AI.** `AGENTS.md` is the text, and `CLAUDE.md` is one import line. The
  permissions and hooks lines are Claude Code's own: for another AI they say "not read
  for this AI", not "missing". Each agent module (ADR 0022) lists its files.

### 4. Decisions as the work goes

- **Known because the agent declares it**, never read from its words:
  `volee done "<result>" --decision "<what was chosen, over what>"`. The brief asks for
  it in one line, only in a project that keeps decisions.
- **A fact beside it, no AI**: the change adds a part, a dependency in a manifest, a
  migration or a schema, or a CI file. With no decision declared, the review says so in
  one line ("adds a dependency, declares no decision"). It is a line, not an advice.
- **An ADR is proposed, never written unasked.** A declared decision shows in the review
  with two answers: ask the agent for a short record on the same branch (a proposed
  action of the mission, ADR 0061), or not worth a record. Refused twice for a project,
  it is not proposed again (ADR 0079).
- **Against an ADR for nothing**: nothing in a small project; nothing when the agent
  says which record it followed; and the brief gives the test: hard to undo, a real
  alternative was set aside, the next reader would be surprised. Two of three.

## Limits

- The check sees names and counts. It cannot say that instructions are good, that an
  architecture file is true, or that a rule is followed.
- The tables (wide rules, known names, parts) are fixed lists, and never complete.
- A size is a guess until the person confirms it.
- Whether a change contradicts a recorded decision is not known without a model. Not
  in this version.
- The setup agent is a model: what it proposes can be wrong, which is why it is a
  branch to read.

## Consequences

- Somebody with one project and no mission gets the check and nothing else.
- The first thing read in the new review screen may well be a setup branch.
- One more line in the briefs of projects that keep decisions, and one option on
  `volee done`.
- Decided on 2026-12-29: one advice per project, at a calm moment, under `look_after`
  and `propose`; nothing under `never`.
- This record stays Proposed until a real setup was read and merged on a small and on a
  large project.

## Alternatives considered

- **volee writes the files itself, from templates.** Long generated instructions are
  bad ones, and volee would be writing in a repository unasked.
- **A model does the check.** It costs at every look and cannot be verified. The facts
  are enough to say what is missing; a model is used once, on a yes, to propose.
- **A score out of 100.** Gamed, and it imposes one idea of a good project.
- **One list for every project.** A small project would receive the apparatus of a
  large one.
- **Read the agent's words to find a decision.** A guess (ADR 0065). The agent says it.
- **Run `/init` for the person.** volee types no command into a session (ADR 0015), and
  `/init` writes one file for one AI.
