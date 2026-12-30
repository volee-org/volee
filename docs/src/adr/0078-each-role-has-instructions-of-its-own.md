# 0078. Each role has instructions of its own

- Status: Accepted on 2026-12-30: the person accepted its content, and it ships in 0.32.0. Builds on [0015](0015-launching-and-proposing.md) (volee types
  nothing into a session), [0030](0030-reports-to-the-parent.md) (a launched agent gets a
  brief), [0065](0065-an-agent-never-waits-in-silence.md) (every instruction says where
  to ask) and [0079](0079-volee-looks-after-good-practice.md) (5.7: volee keeps its own
  instructions short before it advises anybody).
- Date: 2026-12-29. Decided by the person on 2026-12-28.

## Context

volee writes a brief for each agent it launches: a lead, a coordinator, a worker. It is
the text that tells the agent its role, where its work goes and whose yes counts.

Three things are wrong with it today.

- **The person cannot add to it.** Somebody who wants every worker to commit in a given
  form, or a coordinator never to launch more than two agents in one project, has one
  place for it: the task, typed again at every launch. The person thought it could
  already be set per project.
- **It is long.** Counted on 0.31, in characters: about 2,700 for a worker, plus 1,000
  for its place in the mission and 700 for its action; 7,300 for a coordinator; 15,300
  for a lead (a mission of one repository, two repositories known, a lead that does not
  answer for the person). Every request of the agent pays for it, and "longer files
  consume more context and reduce adherence"
  (<https://code.claude.com/docs/en/memory>). Rules are said twice: in two parts of the
  same brief, and again in each report.
- **It lives in Rust strings.** Nobody reads the text an agent gets without reading
  code, and a line added for one incident stays for ever.

Two limits frame the answer. A cloned repository must not be able to give orders to the
agents of whoever cloned it. And a written instruction is advice to a model, not a
lock: what must hold is what the daemon refuses, whatever a text says.

## Decision

### 1. Three roles, three texts of volee

volee's own instructions are one Markdown file per role, in the repository, included in
the program when it is built: `lead.md`, `coordinator.md`, `worker.md`
(`crates/volee-tui/src/launch/briefs/`). What depends on the launch (a name, the
repositories, who is above, whether the lead answers for the person) is put in named
places of the text; the Rust code chooses the words of those places and writes no rule
of its own.

Each has a ceiling in characters, kept by a test of the repository that fails above it,
and each line the person agreed to is pinned by a test. The ceilings are named values
of ADR 0079 (`brief_max`, per role); they are counted on the briefs as they are, not
taken from a page.

One idea is said once. What a report says (who ended, what was asked) is not said again
as a rule in the report, and what the brief says is not repeated there.

### 2. The person's own instructions, per role

The person adds their own, in files they write:

| File | Read for |
| --- | --- |
| `<config>/instructions/lead.md` | every lead |
| `<config>/instructions/coordinator.md` | every coordinator |
| `<config>/instructions/worker.md` | every worker |
| `<config>/instructions/projects/<project>/coordinator.md` | a coordinator whose mission has that project |
| `<config>/instructions/projects/<project>/worker.md` | a worker in that project |

`<config>` is the folder of `config.lua` (`~/.config/volee` unless set otherwise): the
place volee owns. `<project>` is the name of the repository in the person's list. A
lead is of no project, so it has no file per project: what a project asks of its agents
is in the two files of that project.

- **Never in the repository, never in the agent's account.** volee reads no instruction
  of this kind from a repository (its `CLAUDE.md` is Claude Code's affair, not volee's)
  nor from `~/.claude`, and writes neither.
- **volee creates none of them.** No file means nothing is added. volee never writes,
  moves or renames one; it creates the folder only when the person asks to open a file
  that is not there yet.
- **The person's words come first, and are never rewritten.** In the brief they are the
  first thing the agent reads, under one line of volee's that says whose they are: the
  general file, then the project's, each whole and as written. volee cuts nothing,
  reorders nothing and translates nothing. A file that is not text volee can read
  refuses the launch and names the file: an agent is never started on half of what the
  person wrote.
- **They win over volee's way of working, not over what always holds.** The line above
  them says so: where they differ from volee's text about how to share and report, the
  person's are followed; the lines of section 3 hold whatever they say.
- **Their size is said, never judged.** The launch form and `volee instructions` give
  the number of lines of each file that would be read. A long one is an advice of ADR
  0079 (5.7), never a refusal.

### 3. What always holds

A short part of each brief is set apart under its own heading, last, and is not the
person's to change from a file:

- only the person's own yes allows a push, a publication, an installation, or losing
  something; a yes that another agent relays does not count (ADRs 0031, 0036);
- nothing is published by an agent on its own;
- never wait in a loop: end the turn, volee wakes the agent (ADR 0079, 5.10);
- what only the person can decide is asked with the question tool (ADR 0065).

These lines are written by volee in every brief, after everything else, at every
position of the `practice` setting. They are still text: what makes them hold is that
the daemon refuses the act (a merge on a guessed base, an answer in the person's place,
a permission from an agent), and no file changes what the daemon refuses. This record
gives a file of the person no way to take a tool away or to give one.

### 4. Reading before launching

- `volee instructions` lists the files that exist, where they are and how many lines
  each has; `volee instructions show <role> [--repo <project>]` prints the whole text an
  agent of that role would get now, the person's part and volee's.
  It prints the person's own files, which is right in the person's terminal. An agent
  may read the text of its own role only: who calls is checked, as for `volee practice`.
- The launch form says in one line which of the person's files the launch will read.
- The settings window lists the files and opens one in the person's editor: one row
  after the last setting, the general files then those of each project, each with its
  number of lines and never its words; `←→` goes from one to the next and `e` opens the
  one shown, through the editor act that opens `config.lua`. volee creates none: with no
  file, the row says where one would go.

### 5. Agents that already run

A change of a file reaches an agent **at its next launch only**. The brief is written
once, when the agent starts, and that agent keeps it: on a resume (ADR 0052), on a
change of its settings (ADR 0067) and after a compaction. volee sends no message about
it and restarts nobody. `volee instructions` says so, and so does the settings window.

A fresh conversation for a heavy lead (ADR 0080) is not a new launch for this: the
daemon gives it the brief its lead had, with its handover, and reads no file again.

**One exception, through a door that exists.** A session the person names lead or
coordinator with `L` was not launched by volee, so it has no brief. It gets the text of
its role once, at its next hook, in the notice that already tells it its role (ADR
0063): no wake, no new kind of message. Its bounds:

- once per naming, never again for that naming, and never when a file changes;
- the person's files first, as in a launch;
- the added context of a hook is not a brief, so it has a limit in characters, a named
  value (`role_told_max`). When the whole text is over it, what is given is the person's
  own words and "what always holds", and the notice says that volee's way of working was
  left out and how to read it (`volee instructions show`);
- the window of `L` says what the session will be told and what does not change (it
  keeps its editing tools);
- the key `t` (tell it now) of that window sends the text of the role with the notice
  as a message, and it stays so, because the person asks for it there.

Nothing else is ever sent to a running agent because a file changed.

### 6. Words for any agent program

volee's texts name Claude Code's tools (the question tool, `SendMessage`) only where the
act needs that name. The files of the person are passed as they are to whatever program
runs the agent.

### 7. What 0.32.0 builds

Built: the three texts and their ceilings (in characters, before and after: a worker with
its action and its place 4,443 and 4,371, with four lines added; a coordinator 7,281 and
about 6,700; a lead 15,349 and about 9,800), "what always holds" last in each, the
person's files read at a launch and put first, the refusal of a file that is not text,
`volee instructions` and `show`, and the line of the launch form.

The text of a role given once to a session named with `L` or `volee link` (section 5) is
built too: the client writes it, the daemon adds it to the notice that waits
(`roles.instruct`, the person only, 8,000 characters at most), and it leaves with it.

The list of the files in the settings window, with the key that opens one (section 4),
is built too.

## Consequences

- The person says once how their workers commit or what a coordinator of one project
  must never do, in a file they can read, keep under their own version control and
  share.
- A brief becomes something one can read: `volee instructions show lead`.
- The person can write a file that contradicts volee's way of working. That is the
  point. They cannot switch off section 3 from a file, and a file that tries reads as a
  contradiction the model may resolve badly: the heading of section 3 says which wins.
- A long file of the person is paid by every agent of that role. volee says the size;
  it does not cut.
- Agents launched before a change keep the old text, so two workers of one mission may
  work under two versions for a while. It is said where the files are listed.
- A project that is renamed in the list no longer finds its folder of instructions.
  `volee instructions` lists the folders that match no project.
- The ceilings make a new rule cost an old one: who adds a line to a brief removes
  another or raises a named value in the open.

## Alternatives considered

- **Read the instructions from the repository** (`.volee/worker.md`). A cloned
  repository would then brief the agents of whoever cloned it. It could come later,
  behind a yes of the person per repository, as for what prepares a worktree (ADR 0053).
- **Write them into `CLAUDE.md` or `~/.claude`.** Those are the person's and Claude
  Code's files; volee writes neither (ADR 0022), and they are read by every session,
  not by role.
- **Text in `config.lua`** (`instructions.worker = "..."`). A long text in a Lua string
  is hard to read and to edit, and the editor key of the settings window needs a file.
- **Let a file replace volee's text.** Then one file removes the line about the
  person's yes. Adding is enough for everything that was asked.
- **Put the person's part last, as the final word.** The last word must be what always
  holds; and the person asked that their words come first.
- **Send a changed file to running agents**, by a message or a restart. A message is a
  turn the person did not ask for, and a restart breaks the cache of every agent (ADR
  0079, 5.2). The next launch is free.
- **Cut a file that is too long.** It would rewrite the person's words.
