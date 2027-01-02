# 0080. A lead that has grown heavy is replaced by a fresh one

- Status: Accepted on 2026-12-30: the person accepted its content, and it ships in 0.32.0. In this
  version volee always asks first (section 8). Adds a third case to "the daemon never starts an agent"
  ([0015](0015-launching-and-proposing.md), corrected with this record, as is
  `AGENTS.md`), beside [0030](0030-reports-to-the-parent.md) and
  [0067](0067-the-settings-of-one-agent.md). Uses
  [0063](0063-an-agent-keeps-its-role-in-a-new-session.md) to move the role, and is one
  practice of [0079](0079-volee-looks-after-good-practice.md) (5.1, a heavy session).
  [0094](0094-volee-protects-the-subscription.md) point 3, amends section 6: the next action of a heavy
  worker goes to a fresh one, and who directs it is told when it grows heavy during one.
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
a copy got another, empty folder. Found since, by reading the code and the pages: it was
volee, through `claude rm` (see "What is carried", and ADR 0067).

## Decision

### 1. When: seven conditions, each a fact that is read

| Condition | The fact | Where it is read today |
| --- | --- | --- |
| It is heavy | the size of its last request against `heavy_session` (ADR 0079, from study c): 250k or 300k by the model, two thirds of the auto-compact window, and any size above 120k once its cache is cold | `crates/volee-daemon/src/transcript.rs:468-492` |
| It rests | its state is idle or done; no turn, no subagent | `Busy::of`, `crates/volee-proto/src/tune.rs:468-483` |
| Nothing runs with it | no entry in `background_tasks` of its last `Stop`, none in `session_crons`, no program proven to be its own | `crates/volee-daemon/src/digest.rs:741`, `ends_with` in `crates/volee-daemon/src/tune.rs:303-317`; `session_crons` is not read yet |
| No question waits | no card of its own, no question of an agent under it that it was told of and has not answered, no change of settings that waits for a yes | the decisions of the snapshot, same function |
| The person is not writing to it | no terminal shows it (`is_open`, `crates/volee-daemon/src/tune.rs:319-328`), volee's own view of it is closed, no draft is kept for it (`crates/volee-tui/src/write.rs:28`), no message of the person to it is waiting or handed over and not proven, and its last `UserPromptSubmit` is older than `quiet_before_replace` | each exists; the draft file is the interface's and the daemon does not read it yet |

**Its notes are up to date**, a sixth condition, and the one the rest leans on. A decision
the person said in conversation is in none of volee's stores: it is in the notes of the
lead or it is nowhere. So the lead is replaced only when its notes file exists and was
written after the last word of the person to it. That last word is the later of two
times volee has: the last `UserPromptSubmit` of the lead that is the person's, and the
last message they sent it from volee (`letters`). A prompt that volee cannot prove to be
its own report, its own message or the words of another agent counts as the person's. The
date of the notes is read without their content, from two places that must both be later
than that word: the time at which the daemon took the last note from the lead itself
(`volee note`, section 2), and the modification time the file system gives for the notes
file. A file
that is missing, older than that word, or whose date cannot be read: the lead is not
replaced, and section 4 says the sentence.

A seventh is about volee itself: nothing of volee's is in flight to it. No report or message
is `sent` and not proven (ADR 0051), and nobody holds the session (the claim of
`crates/volee-daemon/src/actions/mod.rs:308-327`).

A fact that cannot be read is not taken as true. A Claude Code that does not give
`session_crons`, a list of programs that does not answer: the lead is not replaced.

The last words of the lead count for nothing here, and a wait read in them (ADR 0065)
holds the replacement as a question does.

**The cheapest moment is heavy and cold.** By study c, once a session has rested past
the lifetime of its cache (55 minutes where it lives one hour, 4 where it lives five),
going on writes the whole context again at its next request, and a fresh start costs
less from the first request for any size above 120k. Nothing is thrown away either: no
warm cache is left behind. So under `look_after` volee waits for that moment when it
can, and replaces a warm lead only on the person's yes to the advice. The lifetime is
read, never assumed (ADR 0079, named values). One measure stands behind the lead itself,
and it is one session: the study says so.

### 2. The summary: who writes it, and what it costs

Three ways, compared on what is known. S is the size of the lead's context, which is at
least `heavy_session` by the first condition.

| | Its last turn writes it | volee builds it from what it stores | Claude Code's compact summary (`PostCompact`) |
| --- | --- | --- | --- |
| Cost in tokens, cache warm | one request that reads S | none | one compaction, a request of at least S; nothing more if Claude Code compacted by itself |
| Cost in tokens, cache cold (the cheapest moment to replace) | S written again in full, at the cache-write price: 40 to 80 times the warm request, which is the whole saving of the replacement | none | the same rewrite |
| Needs | a message from volee to the lead, of a kind volee does not send today, and a turn nobody asked for | nothing new | a compaction that happened; none can be asked |
| What it knows | everything said in the conversation | what volee recorded: missions, actions, roles, agents and their state, questions, messages the person wrote from volee, the Journal | what a model kept of the conversation |
| What it misses | whatever the model leaves out, unseen | what was only said in the lead's terminal | the same, and it is as old as the last compaction |
| Can be proven | no | yes: each line comes from a row, and rows are counted | no |

The two measures that decide are S and the state of the cache, which volee has, and how
often the first way leaves something out, which only a trial tells. On what is known, the
decision is:

- **volee builds it, always.** It costs nothing and it is the part that must be exact:
  who is under the lead, which action each has, what waits.
- **The lead writes its notes when volee asks, and they are the key.** A decision the
  person said in conversation is in the notes or it is nowhere, so the guard of section 1
  stays whole: no replacement without a note newer than the person's last word. What
  changed while building is *when* the note is written. Asked at the end of every turn the
  person began, it was one more request on the whole context at each of those turns, for
  the whole life of every lead: the opposite of the aim, and the person refused it. So:
  - *Under the size where a replacement may be offered, nothing is asked.* The brief of a
    lead keeps two lines: the command exists, and it is used only when volee asks.
  - *On the person's yes*, when the note is older than their last word and the cache of the
    lead is warm, volee asks for it, then replaces once it is written. The advice and the
    line say before the yes that one turn comes first.
  - *By itself, late in a rest*, only where the person chose that volee looks after this
    practice: when the lead is above the cold size (120k), has rested for two thirds of the
    lifetime of its cache as it was read (`note_late_in_rest`: about 40 minutes of an
    hour), is still warm with a minute to spare, something was said by the person since its
    last note, and no other refusal of section 1 holds. So at most one note per long rest,
    and none in a run of work where turns follow each other. A look that comes after that
    window (the daemon was down, the machine slept) asks nothing.
  - *Never when the cache is cold*, by itself or on a yes: the wake would write the whole
    conversation again, which is what the replacement is there to avoid. The lead is then
    not offered; its line says why and what the note would cost, and the replacement is
    offered again after the person's next message to it, which warms it anyway.
  - *Under `never`, and under `propose` before the yes, nothing is asked.*
  - *How it is asked.* One message of volee to the lead, through the door of the next
    action (stored first, handed over once, proven: ADRs 0051, 0061). It is one more kind
    of message the daemon sends, and it makes a resting lead work for one turn: `AGENTS.md`
    names it with its bounds. It is asked once: by itself, again only after a new word of
    the person; on a yes, once for that yes. A lead that writes none in five minutes is not
    replaced, and its line says that it was asked and when.
  - *How it is written.* A lead has no writing tool (they are taken away at its launch), so
    it writes through a command, `volee note "<words>"`, and volee adds the dated line to
    one file per lead in its state directory (`notes/`, readable by the person only). That
    it writes is an instruction, so what the notes say is never proven; that it wrote, and
    when, is a fact volee reads.
  - *Whose words they are, and who reads them.* The notes are the lead's own words, kept
    by volee. Only the lead itself can add one: the daemon checks who calls, and refuses
    the person's own terminal, a worker and a coordinator. Two readers: the fresh lead,
    which gets them in its brief with the path, and the person, who can open the file. volee
    copies them nowhere else, shows them on no screen and writes them in no log: the Journal says
    "wrote a note of N bytes" and nothing more.
  - *Its limits.* 4,000 bytes a note, 256 KiB a file. Reached, the command says so and
    keeps nothing: a note too long is to be said in fewer words, and a file that is full
    is the person's to shorten.
  - *What the kept rule costs.* One request that reads the conversation from a warm cache,
    at the size of the lead: at the cold size, 120k tokens read at a tenth of the input
    price, so the price of about 12k tokens of input, plus a few lines written. The same
    turn on a cold cache writes those 120k again at 1.25 times the input price (a cache
    of five minutes) or twice (one hour): 150k to 240k, twelve to twenty times more.
    That is why it is asked late but warm, and never cold. Paid once per replacement on a
    yes, and at most once per long rest under `look_after`, where a note may also be
    written for a replacement the person then does not want.
- **The last turn is the person's choice**, on the advice only ("with its own words"),
  with S and the cache state shown before the yes. volee never asks for it by itself.
  Once the lead is cold it is not offered as the default: the summary cannot be asked of
  the old lead without paying the rewrite that the replacement is there to avoid, so it
  comes from what volee already has, and from the notes. *Not built in 0.32.0*: the
  person who wants it writes to the lead themselves before the yes.
- **A compact summary is added when one exists**, with its date. volee asks for none.
  *Not built in 0.32.0.*

What the summary says, in this order: the missions under the lead and the state of each
action; the agents that run, with their role, their place and what they do; the questions
that wait and the command that answers each; what was decided, from the Journal; the
standing rules, from the lead's notes; and three paths for what is not loaded: the notes
file, a file of what the person wrote to the lead (from `letters`, and from the `prompt`
of its `UserPromptSubmit` hooks), and the old session's id. It is short on purpose: the
rest is read on need.

What the fresh lead reads at its start, and from where:

- **Its brief, in the system prompt**, as any lead (`--append-system-prompt-file`), with
  one more part at its end: it goes on from an earlier conversation, then the handover
  itself, whole, and its own latest notes (8,000 bytes at most; the file is named for the
  rest). A compaction does not summarise the system prompt, so neither is ever lost. First
  written as one line with the path, "to read first": in the trial a fresh lead answered
  its first message without opening the file, so what it must know is put where it cannot
  be missed. Its limits: 24,000 bytes of the handover, whose end is cut first (what was
  decided, from the Journal, and the paths: who is under the lead and what waits come
  first and stay), and 8,000 bytes of the notes, whose oldest lines are cut first; what is
  cut is said in the brief, with the file that has the whole. The brief is one more file
  of `handovers/`, and the one place where the notes are copied: words of the person and
  of the lead, kept in volee's state directory, readable by the person only (0600). volee
  removes none of these files in 0.32.0, neither the notes nor the handovers nor the
  briefs: they stay until the person removes them, as the Journal does. When they should
  go (with the launch of the lead, when its mission is closed) is not decided.
- **The handover, a file** in volee's state directory, readable by the person only, with
  the paths of what is not loaded: the whole notes, what the person wrote, the old id.
- **Nothing as a first prompt.** The fresh lead starts at rest and spends nothing until
  something needs it. Its first turn is the first report or the person's next word.
- **No proof of reading is needed**: the handover is in the prompt it starts with. What it
  makes of it is not proven, here as for any brief. (A lead in a terminal, which gets only
  the path after `/clear`, is the case left where the file must be opened.)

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
| Its temporary files | they are not moved: the old session is stopped, never removed (`claude rm` is what removes the folder, and the fresh lead never runs it), so its folder is left as it is, and the handover names its path | the entries are counted before step 5 and after step 9, by number only: no name and no content is read (`crates/volee-daemon/src/tune/temporary.rs`, ADR 0067) |
| Its conversation | it stays in Claude Code, stopped and listed | `claude attach` opens it; the key of section 5 resumes it |

What empties that folder was found for 0.32.0. Claude Code removes it "when the session
is deleted" (<https://code.claude.com/docs/en/agent-view>), that is by `claude rm`; a
change of settings in the same session ran `claude rm`, and that is how a draft was lost
on 0.30.0. A copy never emptied anything: it simply gets another folder. A fresh lead is
in the case of the copy: the old session is stopped and never removed, so its folder
stays, and the fresh session gets a new, empty one.

The path is known the same way as for a change of settings: the `SessionStart` hook of the
old lead runs with its `CLAUDE_JOB_DIR`, the hook relays it, and the daemon keeps it with
the session (ADR 0067, with the limits of that narrow exception). So the handover can
name the folder and count what it holds. For a lead whose last start said no folder (one
started by 0.31.0 or earlier, or by a Claude Code that gives none), volee cannot tell:
the refusal below is said, until its next start says one.

volee does not replace, and says, in the line of the lead and in the Journal:

- "not replaced: something still runs with it (<what>), and would end with it";
- "not replaced: it asks something, or <agent> asks it something";
- "not replaced: it seems to wait for you (read in its last words, a guess). Answer it, or
  write to it";
- "not replaced: you are writing to it" (a terminal shows it, or a draft is kept);
- "not replaced: a message to it is on its way and not proven yet";
- "not replaced: its notes are older than your last word to it (<when>), or it has none.
  What you decided since would be lost", followed by what holds the note: "And its cache is
  cold: to ask it for them now would make it write its whole conversation again (<size>).
  Write to it, and volee offers again after that turn", or "volee asked it for them
  (<when>), and it wrote none since";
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

Both conversations are listed with the name of the lead from then on. Since 0.33.0 that
name means the one that has the role, the earlier conversation after the way back and the
fresh one before it: a message to the lead by its name reaches it, and is no longer
refused as a name of two sessions
([0063](0063-an-agent-keeps-its-role-in-a-new-session.md), point 8).

### 6. A coordinator, a worker, and what is the lead's alone

For every agent: the conditions are facts, the summary is built from what volee stores,
nothing is lost or the step is not made, and the Journal says it.

- **A worker is never replaced during an action.** Its work is in git and its task was one
  action. It ends it, and since ADR 0094 (point 3) the next one goes to a fresh worker: done
  under `look_after`, on a yes under `propose`. The old one is released on the proofs of ADR
  0050 and those of `fresh/worker.rs`. Who directs it is told when it grows heavy before.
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

The person decided it: under the automatic position, volee replaces the lead at rest and
says so. Said plainly, **the daemon starts an agent, and stops one, without a request
written for that time.** It is the third case in which the daemon starts an agent, after a
report or a message for a stopped agent (ADRs 0030, 0051) and a change of settings that
was asked (ADR 0067), and the first that rests on a standing choice. Under `propose` the
yes to the advice is one written request, and the door is that of ADR 0067.

Its limits, all of them:

- a lead only, never a coordinator nor a worker;
- one that volee started, in the background; never a session in a terminal or a pane;
- only while the person's setting says `look_after` for this practice, in the scope the
  lead is in, read again right before the start;
- only under the seven conditions of section 1, each read and none guessed;
- a fresh conversation only: the daemon gives it nothing but the options of the launch,
  and no right is widened;
- the old one is stopped last, with `claude stop`, never removed, and comes back on one
  key;
- nothing is typed, and the Journal says the start, the stop and the way back;
- one message is sent to the lead before: the request for its notes, bounded as section 2
  says (once, only warm, never while the person writes to it or a question waits, and
  before the yes only under `look_after`).

ADR 0015 and `AGENTS.md` name this case with these limits, in the same change as this
record.

**Until a trial of quality has passed, only on a yes.** This is what ships: in 0.32.0
volee always asks before it replaces a lead. Nobody has proven yet that a fresh lead
works as well as the one it replaces: no trial of quality was run on a lead of a real
size. The proof that lifts the limit is that trial, passed. So in 0.32.0 one constant
(`volee_proto::fresh::ONLY_ON_A_YES`) holds the automatic case back: under `look_after`
the practice stays an advice, the lead is replaced only on the person's yes, and the
settings window says why in one sentence (`WHY_ONLY_ON_A_YES`). The day the trial passes,
that one line changes and the rule above is the whole of it.

### 9. As built in 0.32.0

- **The module** is `crates/volee-daemon/src/fresh/`: `values` (the sizes, read from one
  place), `when` (the conditions, pure, each with its sentence), `handover` (the document
  and the paths), `count`, `steps` (the ten steps over a trait, tested with no IO), `kept`
  and `service` (the look, every five seconds and on each change of the snapshot).
- **What is kept**: `fresh.json` in the state directory, written before each step as
  `tune.json` is, with the step reached, what was asked, and where the lead went. No table
  was added to the store. The files: `notes/<launch>.md`, and in `handovers/` the handover,
  what the person wrote, and the brief of the fresh lead. All for the person only (0600).
- **The yes**: the key `f` of the agents menu (`space a f`) in the interface, which says
  the size and what is carried before `y`, or `volee fresh <lead>`. A yes is kept and
  served at the first look where every condition holds, for thirty minutes; after that it
  is forgotten, and the line says the refusal that held it. `volee fresh <lead> --back`, or the same key on a
  fresh lead, is the way back. Only the person can ask either: the daemon refuses an agent.
- **The advice and the line.** Under the position `propose` (and under `look_after` while
  the constant above holds) a heavy lead that can be replaced is one advice, withdrawn when
  it stops being true. Under every position the line of the lead (`UiAgent.fresh`) says
  where it stands: ready, with the size and whether it is cold; not replaced, with the
  sentence of section 4; being replaced; fresh; or failed, with why. It is shown at rest
  too, in the panel of the lead.
- **On a yes, the quiet asked** since the person's last word to the lead is two minutes
  (`quiet_on_a_yes`), not the lifetime of the cache: the person just said that they are
  done writing to it.
- **A lead in a terminal**: the handover is written when it grows heavy (again at most
  every ten minutes), the line says "its handover is ready, type `/clear` in its
  terminal", and once volee has followed the `/clear` (ADR 0063) the session that follows
  gets the path at its next hook, as a word of volee's (the same sentence as the line of
  the brief).
- **The way back** gives the earlier conversation one notice at its next hook, with the
  path of a handover built then: what is under the lead now.
- **For a trial only**, two variables of the daemon's environment move the sizes:
  `VOLEE_FRESH_HEAVY_TOKENS` (the size from which a lead is heavy) and
  `VOLEE_FRESH_QUIET_SECS` (the quiet asked). Nothing in `config.lua` does, on purpose,
  until the figures of ADR 0079 are settled.
- **The notes are asked** as section 2 says: on the yes, or late in a rest under
  `look_after`, by one message of volee, kept in `fresh.json` with its time.
- **Not built**: the last turn "with its own words", the compact summary, and a report
  that quotes a message an agent sent to the old session through Claude Code's own tool.

### 10. What depends on Claude Code

All of the mechanism: a background session started with no prompt, `claude stop`, the
list of `claude agents`, the `Stop` input and its two lists, the `prompt` of
`UserPromptSubmit`, a stopped session that stays
listed and can be resumed. For an agent of another program volee measures no size, so
there is neither advice nor replacement.

### Named values

| Name | What it bounds | From |
| --- | --- | --- |
| `heavy_session` | the size from which a lead is called heavy: 250k (300k where writing costs 80 times reading), two thirds of the auto-compact window, any size above 120k once the cache is cold | ADR 0079, study c. Medium for the size; firm for cold against warm (37,000 requests). For a lead it rests on one session with 1,976 requests: "one session is not a distribution", and what a lead must read again may be far above what was assumed |
| `note_late_in_rest` | how long a lead must have rested before volee asks for its notes by itself: two thirds of the lifetime of its cache, as read, and no later than one minute before it turns cold | no figure: chosen so that turns that follow each other are never reached and the cache is still warm. A trial |
| `quiet_before_replace` | how long since the person last wrote to it | under `look_after`, the lifetime of the cache as read (55 minutes of rest where it lives one hour): the quiet and the cheapest moment are then the same fact. On a yes to the advice, no value from the figures: a trial |

## Consequences

- A person on `look_after` sees a lead whose number went down, one line, and nothing
  else. Its next wake reads a brief and a short file, not days of conversation.
- What was only said in the lead's terminal is in the handover only through the notes.
  volee proves that they were written after the person's last word, never that they say
  what was decided: this is the loss to watch in the trial. A lead that does not keep its
  notes is never replaced, and its line says why.
- The lead most people talk to is in a terminal. For that one volee only prepares, and the
  person types `/clear`.
- The daemon reads two things it did not read (`session_crons`, the drafts of the
  interface), and writes the files of section 9.
- A lead pays for its notes once per replacement, warm, and nothing at its other turns
  (section 2). The price of that: a cold lead whose notes are old is not replaced until the
  person writes to it again.
- The daemon sends one more kind of message: the request for notes.
- Each replacement leaves one stopped session in Claude Code's list, as each change of
  settings does.
- Words typed and not sent in a session opened from `claude agents` are not seen, as in
  ADR 0067, and would be lost.

This record is accepted with the limit of section 8. A lead was replaced for real, five times, by the journey
`journeys/fresh_lead.py` (2026-12-29: an isolated daemon and account, a background lead on
the smallest model with one mission, one worker and an agent linked by hand, sizes lowered
by the two variables of section 9). What it proves is the mechanism, not the quality: a
lead of 36k tokens on a small model says nothing of a lead of 250k after days of work.
The list of what only a trial can settle, with what was seen:

1. *Whether `claude --bg` starts, with no prompt and at rest, under a name a listed session
   already has.* Yes: Claude Code lists both under the same name, the new one in the
   background, in the lead's folder, at rest.
2. *How long a stopped session stays listed and readable, and whether `claude --bg
   --resume` brings the old one back under its id.* Stopped with `claude stop`, the old one
   stayed listed with its transcript for the minutes the run lasts, and `claude --bg
   --resume` brought it back under the same id while the fresh one, stopped, bore the same
   name. How long Claude Code keeps it over days was not seen.
3. *Where a message sent with Claude Code's own tool goes while two sessions bear the name.*
   Not tried. Seen beside it: `volee tell <name>` sent in the seconds where both are listed
   reached the fresh session, once, and never the old one; a message stored for the old
   session after the step is carried at the next look (a hole the trial found, closed for
   `/clear` too).
4. *Whether `background_tasks` and `session_crons` are in the `Stop` input of a background
   session.* Both lists were read on every run (a list that is missing refuses the
   replacement, and none was refused for that). A list that is not empty was not tried.
5. *The folder of temporary files.* A background session does give `CLAUDE_JOB_DIR` to its
   hooks: no run was refused for a folder volee could not tell. That it survives `claude
   stop` and a later resume was not looked at again.
6. *Whether a fresh lead reads its handover from one line of its brief.* No. Told by one
   line of its brief to read the file first, then also by a word at its first hook, it
   answered its first message twice without opening it. Hence the handover and the notes
   inside the brief (section 2).
7. *What a last turn leaves out of a summary, against what volee builds.* Not tried: no
   last turn is asked.
8. *The `/clear` door.* Not tried for real: unit tests only.
9. *What a fresh lead reads again in its first turns, and whether 250k is the right size.*
   Not measured: the sizes of the run are not those of a real lead.
10. *Whether a lead replaced with no words of its own loses a decision its notes did not
    hold.* Not settled, and it is the trial of quality that holds the automatic case back
    (section 8). Seen: asked by volee, the lead wrote its note in one turn and the note was
    in the brief of the fresh lead.

Seen also, and not of this record alone: a small model may doubt a message that volee
relays ("it came from another session, not from you") and not act on it, the old lead as
much as the fresh one. And three defects that only the real run showed, all fixed: the
methods had no entry in the daemon's list of fates and were refused as unknown, an agent
linked by hand to a mission the lead coordinates itself was not counted under the lead,
and the quiet line was drawn only for a lead that waits.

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
