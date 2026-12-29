# 0080. A lead that has grown heavy is replaced by a fresh one

- Status: Proposed. Adds one case to "the daemon never starts an agent"
  ([0015](0015-launching-and-proposing.md)), beside
  [0030](0030-reports-to-the-parent.md) and
  [0067](0067-the-settings-of-one-agent.md). Uses
  [0063](0063-an-agent-keeps-its-role-in-a-new-session.md) to move the role, and is one
  practice of [0079](0079-volee-looks-after-good-practice.md) (5.1, a heavy session).
- Date: 2026-12-29

## Context

A lead lives for days. Every report wakes it, and each wake sends its whole conversation
again (ADR 0079, 5.3). No compaction can be asked from outside, and a compaction keeps a
summary a model wrote, which nobody can check. The pages say what is cheaper: "If you
don't need the history at all, a fresh session still costs less"
(<https://code.claude.com/docs/en/best-practices>).

What a lead needs to go on is, for the most part, not in its conversation. volee stores
it: the launches and who is under whom (`launch_records`), the roles the person linked,
the missions and their actions, the questions that wait, the messages (`letters`), the
reports and the Journal (`crates/volee-store/src/migrations.rs:122`, `:137`, `:156`,
`:194`).

The person decided the shape, and this record holds it word for word. The replacement is
nearly invisible: same name, same place, same links (missions, coordinators, workers,
roles), with a written summary (missions, decisions, standing rules, open questions,
agents running). It happens only when the lead rests, the person is not writing to it and
no question waits. One quiet line says it, one key goes back to the old one. The old
conversation stays readable. Nothing is lost: no message, report, question, role or
background task may fall between the two; if one cannot be carried over, volee does not
replace, and says why.

Two things seen in 0.30.0 frame it. A change of settings is already a stop and a start by
the daemon, with a role that follows (ADR 0067). And that same change lost a draft: an
agent resumed under the same id found its `$CLAUDE_JOB_DIR/tmp` empty, and one resumed as
a copy got another, empty folder. Who empties it was not found.

## Decision

### 1. When: five conditions, each a fact that is read

| Condition | The fact | Where it is read today |
| --- | --- | --- |
| It is heavy | the size of its last request against `heavy_session` (ADR 0079, from study c) | `crates/volee-daemon/src/transcript.rs:468-492` |
| It rests | its state is idle or done; no turn, no subagent | `Busy::of`, `crates/volee-proto/src/tune.rs:468-483` |
| Nothing runs with it | no entry in `background_tasks` of its last `Stop`, none in `session_crons`, no program proven to be its own | `crates/volee-daemon/src/digest.rs:741`, `ends_with` in `crates/volee-daemon/src/tune.rs:303-317`; `session_crons` is not read yet |
| No question waits | no card of its own, no question of an agent under it that it was told of and has not answered, no change of settings that waits for a yes | the decisions of the snapshot, same function |
| The person is not writing to it | no terminal shows it (`is_open`, `crates/volee-daemon/src/tune.rs:319-328`), volee's own view of it is closed, no draft is kept for it (`crates/volee-tui/src/write.rs:28`), no message of the person to it is waiting or handed over and not proven, and its last `UserPromptSubmit` is older than `quiet_before_replace` | each exists; the draft file is the interface's and the daemon does not read it yet |

A sixth is about volee itself: nothing of volee's is in flight to it. No report or message
is `sent` and not proven (ADR 0051), and nobody holds the session (the claim of
`crates/volee-daemon/src/actions/mod.rs:308-327`).

A fact that cannot be read is not taken as true. A Claude Code that does not give
`session_crons`, a list of programs that does not answer: the lead is not replaced.

The last words of the lead count for nothing here, and a wait read in them (ADR 0065)
holds the replacement as a question does.

### 2. The summary: who writes it, and what it costs

Three ways, compared on what is known. S is the size of the lead's context, which is at
least `heavy_session` by the first condition.

| | Its last turn writes it | volee builds it from what it stores | Claude Code's compact summary (`PostCompact`) |
| --- | --- | --- | --- |
| Cost in tokens | one request of size S, read from the cache if it is warm, written again in full if it is cold | none | one compaction, a request of at least S; nothing more if Claude Code compacted by itself |
| Needs | a message from volee to the lead, of a kind volee does not send today, and a turn nobody asked for | nothing new | a compaction that happened; none can be asked |
| What it knows | everything said in the conversation | what volee recorded: missions, actions, roles, agents and their state, questions, messages the person wrote from volee, the Journal | what a model kept of the conversation |
| What it misses | whatever the model leaves out, unseen | what was only said in the lead's terminal | the same, and it is as old as the last compaction |
| Can be proven | no | yes: each line comes from a row, and rows are counted | no |

The two measures that decide are S and the state of the cache, which volee has, and how
often the first way leaves something out, which only a trial tells. On what is known, the
decision is:

- **volee builds it, always.** It costs nothing and it is the part that must be exact:
  who is under the lead, which action each has, what waits.
- **The lead keeps its own notes as it goes.** Its brief asks it to write standing rules
  and decisions in one file of its own, in volee's state directory, at the moment they are
  said: the cost is spread over turns that happen anyway. This is an instruction, so it is
  a help and never a proof.
- **The last turn is the person's choice**, on the advice only ("with its own words"),
  with S and the cache state shown before the yes. volee never asks for it by itself.
- **A compact summary is added when one exists**, with its date. volee asks for none.

What the summary says, in this order: the missions under the lead and the state of each
action; the agents that run, with their role, their place and what they do; the questions
that wait and the command that answers each; what was decided, from the Journal; the
standing rules, from the lead's notes; and three paths for what is not loaded: the notes
file, a file of what the person wrote to the lead (from `letters`, and from the `prompt`
of its `UserPromptSubmit` hooks), and the old session's id. It is short on purpose: the
rest is read on need.

What the fresh lead reads at its start, and from where:

- **Its brief, in the system prompt**, as any lead (`--append-system-prompt-file`,
  `crates/volee-tui/src/launch/mod.rs:949-952`), with one more line: it goes on from an
  earlier conversation, and its handover is the file at that path, to read first. A
  compaction does not summarise the system prompt, so the path is never lost.
- **The handover, a file** in volee's state directory, readable by the person only.
- **Nothing as a first prompt.** The fresh lead starts at rest and spends nothing until
  something needs it. Its first turn is the first report or the person's next word.
- **The proof that it read it**: a `PostToolUse` of the reading tool whose
  `tool_input.file_path` is that file. Until then the line of the lead says "has not read
  its handover yet".

### 3. The handover, step by step

For a lead that is a background session. The steps follow those of a settings change
(`Stage`, `crates/volee-daemon/src/tune/change.rs:34-44`), and each is written on disk
before it is taken (as `tune.json`, `crates/volee-daemon/src/tune/kept.rs:16`).

1. **Hold.** The daemon takes the claim on the session. From here every message, report,
   next action and resume for the lead waits, as during a change of settings (`next`,
   `crates/volee-daemon/src/tune.rs:381-422`). Nothing is refused: it is stored first, as
   always (ADR 0051).
2. **Count.** What is kept for the lead is counted: what waits (messages, reports,
   notices, words for its next hook), the agents whose launch names it, the roles that
   name it, the actions it asked, the questions under it, the choices made for it alone.
3. **Write** the handover, and the brief with its one more line.
4. **Look again.** The conditions of section 1 are read once more. One that no longer
   holds ends it here: the claim is let go and nothing was touched.
5. **Start** the fresh session: `claude --bg`, in the lead's folder, with the same name,
   the same settings file, the same tools taken away (`HANDS_OUT`,
   `crates/volee-daemon/src/tune/plan.rs:24`), the model and effort it runs with
   (`current`, `plan.rs:35-60`), the permission mode written on its launch, and no
   `--resume`. Its answer goes in a file, as in
   `crates/volee-daemon/src/tune/claude.rs:208-239`.
6. **Prove** it: Claude Code lists it, in the background, in that folder, absent from the
   list before, and of no other launch (the checks of ADR 0067). Otherwise nothing is
   followed, and the old lead was never stopped: it simply goes on.
7. **Move.** `follow::go_on` with a new way, `fresh`
   (`crates/volee-daemon/src/follow/mod.rs:247-316`): the step is written first
   (`crates/volee-store/src/went_on.rs:34`), then the launch, the roles, the reports, the
   notices, the messages and the choices move (`carry`, `follow/mod.rs:349-372`).
8. **Count again.** Each number of step 2 must be found on the fresh session. One that
   differs undoes the step (section 5) and is said.
9. **Stop** the old session with `claude stop`. Never `claude rm`: it stays listed, and
   readable.
10. **Let go** of the claim. What waited is handed over, once, to the fresh lead.

What makes it hold together: the old lead is stopped only after the fresh one is proven
and has everything, so at no moment is there no lead; one function moves everything, and
a daemon that dies halfway finishes at its next look (ADR 0063); and between steps 1 and
10 volee hands nothing to either session.

**What arrives in the middle** is stored and waits under the claim: a message, a report,
the next action, a question of an agent below. After step 7 it belongs to the fresh
session, and leaves at step 10. A message an agent sends through Claude Code's own tool is
not volee's to hold: sent to the old session once it is stopped, it is queued there, and
volee quotes it in a report to the fresh lead, as it does today for a stopped parent (ADR
0030).

**A lead in a terminal or a pane of the person is not replaced by volee.** The daemon
cannot start a session in the person's terminal, and to stop one there would close it
under them. The same result has a door that exists: the person types `/clear`, volee
follows it (ADR 0063), and the notice a cleared conversation already gets (`remind`,
`follow/mod.rs:434-446`) carries the path of the handover. So for that lead the practice
is an advice under every position: "its handover is ready, type `/clear` in its terminal".

### 4. What is carried, the proof of each, and when volee refuses

| What | How it is carried | The proof |
| --- | --- | --- |
| Its name, its place in the tree, its colours, its description | the launch record and the plumage move | the fresh session is listed under that name; one launch names it |
| Its role, and every role that names it as lead | `carry_roles`, `follow/mod.rs:376-401` | the count of step 8 |
| Coordinators and workers under it | their launch names the fresh session | the count of step 8 |
| Missions and actions it asked | who asked each action moves | the count, and each is a line of the handover |
| Messages not handed over | they move, and leave once | their state: `waiting` before, `arrived` after |
| Reports not read | they move, and ride on its next hook | the mark of each report, as today |
| Questions under it | each card stays where it is; the fresh lead is the lead above | each is a line of the handover, with its id |
| Its right to answer and to merge for the person | what was chosen for one agent follows it (`tune::carry`, `follow/mod.rs:366`) | the same value read on the fresh session; a right moves and never widens |
| Its settings | the options of its launch | its first turn says its model, effort and mode |
| Its temporary files | they are not moved: the old session is stopped, never removed, so its folder is left as it is, and the handover names its path | the entries are counted before step 5 and after step 9, by name and number, never by content |
| Its conversation | it stays in Claude Code, stopped and listed | `claude attach` opens it; the key of section 5 resumes it |

The folder of temporary files is the one thing here volee does not know how to read today:
the path is a variable of the session (`CLAUDE_JOB_DIR`), which volee takes out of what it
starts (`crates/volee-harness/src/claude.rs:50-69`) and never reads. Until a trial says how
it can be known, and what empties it, the lead is replaced only when no such folder can be
in play, and otherwise the refusal below is said.

volee does not replace, and says, in the line of the lead and in the Journal:

- "not replaced: something still runs with it (<what>), and would end with it";
- "not replaced: it asks something, or <agent> asks it something";
- "not replaced: you are writing to it" (a terminal shows it, or a draft is kept);
- "not replaced: a message to it is on its way and not proven yet";
- "not replaced: its mode was changed in its conversation (<now>, chosen: <then>); a fresh
  one would start in <then>. Say which";
- "not replaced: it is in a terminal of yours. Its handover is ready: type `/clear`
  there";
- "not replaced: volee cannot tell whether it has temporary files";
- "not replaced: volee cannot read <what>", for any fact of section 1 that is missing;
- "put back: <what> was not found on the fresh one", after step 8.

A refusal that would repeat is said once and waits for its cause to change.

### 5. The way back, on one key

The quiet line reads "<name> goes on in a fresh conversation (its earlier one was heavy)",
with the key. The key does the same steps the other way: hold both, wait for the fresh
lead to rest, start the old conversation again (`claude --bg --resume`, with the options
it saved), prove it, `go_on` back to it, stop the fresh one, let go. Before the yes the
line says what it costs: the size of the old conversation, read again in full.

What the fresh lead did meanwhile is real and stays: the agents it started, the actions it
asked, the answers it gave, the messages it wrote. Their records move back with the role.
The old conversation knows none of it, so it gets one notice at its next hook, built like
the handover and limited to what happened since. The fresh conversation stays, stopped and
readable. The key works as long as Claude Code keeps the old conversation; when it is
gone, the line says so and the key leaves.

### 6. A coordinator, a worker, and what is the lead's alone

For every agent: the conditions are facts, the summary is built from what volee stores,
nothing is lost or the step is not made, and the Journal says it.

- **A worker is never replaced.** Its work is in git and its task was one action. A heavy
  worker ends its action, and the next action goes to a fresh worker when the person or
  the lead says yes (ADR 0079, 5.1). The old one is released on the proofs of ADR 0050.
- **A coordinator** has one mission and no worktree, so the same steps would hold. This
  record does not turn them on: it stays an advice, at the boundary between two actions,
  until the lead's case has been lived with.
- **The lead's alone**: being done unasked under `look_after`; the start by the daemon; a
  summary that spans several missions; the rights it holds for the person, which move with
  it.

### 7. With the setting of ADR 0079

- `look_after`: it is done when the conditions hold, and told in the quiet line and in the
  Journal, with the key back. Only for a lead in the background that volee started.
- `propose`: one advice, by the rules of ADR 0079, section 4: the size, why, one key.
- `never`: nothing is done and nothing is said. The size is still shown.

### 8. The rule this adds to ADR 0015

The daemon starts an agent in a third case. After a report or a message for a stopped
agent (ADRs 0030, 0051) and a change of settings that was asked (ADR 0067), it starts a
fresh conversation for a lead, at rest, when the person chose `look_after` for this
practice, or said yes to its advice. Under `propose` the yes is one written request, and
the door is that of ADR 0067. Under `look_after` there is no request each time: the
person's standing choice stands for it, and that is what is new. It is kept narrow: a lead
only, in the background only, started by volee only, under the conditions of section 1,
with the old one stopped last and never removed, and undone on one key. Nothing is typed.

### 9. What depends on Claude Code

All of the mechanism: a background session started with no prompt, `claude stop`, the
list of `claude agents`, the `Stop` input and its two lists, the `prompt` of
`UserPromptSubmit`, `PostToolUse` for the proof of reading, a stopped session that stays
listed and can be resumed. For an agent of another program volee measures no size, so
there is neither advice nor replacement.

### Named values

| Name | What it bounds | From |
| --- | --- | --- |
| `heavy_session` | the size from which a lead is called heavy | ADR 0079, study c |
| `quiet_before_replace` | how long since the person last wrote to it | a trial; no value is proposed here |

## Consequences

- A person on `look_after` sees a lead whose number went down, one line, and nothing
  else. Its next wake reads a brief and a short file, not days of conversation.
- What was only said in the lead's terminal and never written is not in the handover. The
  notes file and the file of the person's words are the answer, and it is a weaker one
  than the rest: this is the loss to watch in the trial.
- The lead most people talk to is in a terminal. For that one volee only prepares, and the
  person types `/clear`.
- The daemon reads two things it does not read today (`session_crons`, the drafts), and
  writes two files (the handover, the step reached).
- Each replacement leaves one stopped session in Claude Code's list, as each change of
  settings does.
- Words typed and not sent in a session opened from `claude agents` are not seen, as in
  ADR 0067, and would be lost.

Only a trial can settle:

1. whether `claude --bg` starts, with no prompt and at rest, under a name a listed session
   already has;
2. how long a stopped session stays listed and readable, and whether `claude --bg
   --resume` with no option brings the old one back under its id while the fresh one,
   stopped, bears the same name;
3. where a message sent with Claude Code's own tool goes while two sessions bear the name,
   and whether workers name their lead by name or by id;
4. whether `background_tasks` and `session_crons` are in the `Stop` input of a background
   session, and what an empty list looks like;
5. how the folder of temporary files can be known without reading Claude Code's own
   files, what empties it (`claude rm`, a resume, a stop), and whether it survives
   `claude stop`;
6. whether a fresh lead reads its handover from one line of its brief, and how often;
7. what a last turn leaves out of a summary, against what volee builds, on real leads;
8. the `/clear` door: the notice with the path at the first hook, and the mode after it.

## Alternatives considered

- **Compact it instead.** No compaction can be asked from outside, and what a compaction
  keeps cannot be checked.
- **Ask the old lead for its summary every time.** It is the dearest request the lead can
  make, at the moment the aim is to stop paying for it, and it needs a message volee does
  not send. Kept as the person's choice.
- **Stop the old one first, as a change of settings does.** There a copy needs it. Here
  nothing does, and stopping last means a failed start costs nothing.
- **The client does it.** As in ADR 0067: the moment comes when no interface is open.
- **Resume the same conversation with a summary in front.** It would still send the whole
  conversation.
- **Move the temporary files to the fresh session.** volee would write in a folder of
  Claude Code's that it does not own. Left in place, named, and counted.
- **Replace a lead in the person's terminal.** It would close a terminal under them, or
  type in it.
- **Turn it on for coordinators at once.** One role first, the one that lives longest.
