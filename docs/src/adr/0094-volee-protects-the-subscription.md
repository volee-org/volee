# 0094. volee protects the person's subscription

- Status: Accepted on 2027-01-02, with two changes of the person: Haiku stays for tidying (point 1), and who
  directs an agent that grows heavy during an action is told (point 3). Extends
  [0079](0079-volee-looks-after-good-practice.md) (5.1, 5.2, 5.3 and 5.9), amends section 6 of
  [0080](0080-a-heavy-lead-is-replaced-by-a-fresh-one.md) (a worker), and adds a preview to what a mission holds
  ([0061](0061-all-work-is-a-mission.md)). Beside [0093](0093-one-subject-is-one-mission.md).
- Date: 2027-01-02

## Context

A subscription has a limit, and agents reach it while nobody looks. One person's transcripts over 24 hours,
each message counted once and weighed by the [price
list](https://platform.claude.com/docs/en/about-claude/pricing) of 2 January 2027, give an estimate: about 91
% of the use on the most expensive model; 44 % writing the cache, 29 % reading it again, 27 % output;
conversations up to 366k tokens. Effort `max` was used by a few agents for a large part, not counted again.
[How we measured](../content/docs/project/how-we-measured.md) says what such figures cannot say: one person,
and nobody publishes how a quota weighs a token. Two things follow. **The model matters for 71 %**, writes and output, which cost half as much on Opus 5.6 as
on Fable 5.2; the 29 % that is read again costs the same on both, and half on Sonnet 5.6. **Writing the cache
is the first cost**: a cold wake, which writes a whole conversation again, and a new session nobody needed,
which writes its start, weigh more than a warm long conversation that goes on.

## Decision

The positions, and what is never automatic, are those of ADR 0079. A new practice arrives as `propose`.

| | Refused | Proposed | Automatic (`look_after`) | By default |
| --- | --- | --- | --- | --- |
| 1. Model by difficulty (`model_by_task`) | an agent's `max` with no yes, in every position | the strongest model an agent names for ordinary work | the model and effort of the table | the table is used, as today; the question is `propose` |
| 2. One subject, one mission | see [0093](0093-one-subject-is-one-mission.md) | | | no setting |
| 3. A fresh agent (`heavy_session`) | replacing one in the middle of work, or one that holds something | the next action to a fresh agent; during one, told above | the same, done | `propose` |
| 4. Fewer wakes (`quiet_reports`) | holding a report that needs the parent | "always", after a wake for nothing | hold and group | `propose` |
| 5. Use, shown | a number with no source | | | shown to all: a fact has no position |
| 6. The limit (`quota_stop`) | stopping an agent that works | what to pause | next actions wait | `propose` |
| 7. [The measure](../../../journeys/MEASURE.md) at each version | publishing a version that uses more, unseen | | | part of the release, not a setting |
| 8. Previews (`mission_preview`) | a server started by a lead, through volee | | kept, and stopped with the mission | `propose` |

### 1. Model by difficulty

**Kept.** `choose` (`crates/volee-core/src/choice.rs`) reads the words with a fixed table and prints its
reason; `never` leaves the person's own default (`follows_the_words`,
`crates/volee-tui/src/launch/advice.rs`).

**Missing.** Two levels only (`claude.best`, `claude.light`). An in-depth analysis gives `max` with no question.
A model and an effort that are both named pass without a word.

**Three levels**, the light one with two rows, each name a default to change in the settings:

| Level | Rows of the table | Model | Effort |
| --- | --- | --- | --- |
| hard | said to be hard or risky; a review before a release; an analysis in depth | `claude.hard`, `fable` | `high` |
| ordinary | writes code; investigates, reviews; coordinates; **any doubt** | `claude.best`, `opus` | `medium` |
| light, reads | only reads, lists, checks (`best` before) | `claude.reads`, `sonnet` | `low` |
| light, tidies | tidies, renames | `claude.light`, `haiku` | `low` |

`best` and `light` keep their names, their meaning and their defaults: an old file says the same. The table
never answers `max`. What an agent that leads nothing asks gets `best` at most, with the effort of its row.

**Who is new.** `claude.hard` holds when it is written. Else it is `fable` for who answered the question of
good practice in the guided start with this list or a later one (`known` of 2 or more, no `asked`), and `best`
for everybody else, in doubt too: nothing changes silently. Any first answer given elsewhere writes `asked`.
Who updates is offered the strongest model by an advice, at the first task the table calls hard.

**An account without that model.** volee cannot know it before a launch: no list of an account's models is
documented. So a launch on `claude.hard` names `best` to fall back to (`--fallback-model`), and its line says
so. By [the page](https://code.claude.com/docs/en/model-config), some plans pay Fable with usage credits.

**A level alone never replaces an agent** that is free, warm and not heavy (ADR 0061, point 5): a new one
writes its start again. The screen that proposes one then (`crates/volee-tui/src/missions/doer.rs`) follows.

**What is asked when an agent names more than the table.**

- *The strongest model for work the table calls ordinary or light.* `propose`: one question to the person,
  with both reasons: the table's model (first), the named one this time, always in this mission. `look_after`:
  the table's model is used, and the launch prints it. `never`: it passes, and the launch prints it.
- *Effort `max`*, from an agent: always one question, in every position. It says the price of a token on that
  model, and what agents at `max` used here per request (point 5), or "nobody can tell before". The choices are
  `high` (first), `max`, drop it.
- The launch waits as a next action, and starts nothing meanwhile. Launched again within the table, it starts
  at once and the question goes. Only the person answers, as in ADR 0093, section 5.
- *The person* who names a model or `max` is not asked: the launch prints what it means.

The briefs of a lead and a coordinator say the same. A subagent's model is its agent's choice.

### 3. A fresh agent when the conversation is too heavy

**Kept.** For a lead: the sizes (`Values::heavy_from`, `crates/volee-daemon/src/fresh/values.rs`), the
conditions (`when.rs`), the steps, the way back, and `ONLY_ON_A_YES`. For a worker: `fresh/worker.rs`, `fresh/next.rs`.

**A worker is still never replaced during an action, and volee never writes to it.** When it grows heavy there,
the agent *above* it is told, once per action: its size, what is not committed, and the advice (commit, write
the state, rest: a fresh agent takes the rest). It goes with the next report, and is never a wake of its own
when that parent is not known to be warm. The parent decides. Under a person with no lead, it is an advice on
the screen. It follows the position of `heavy_session`. Then, who gets the next action:

- *Heavy*: the same `heavy_from`, by model, window and cache (200k, 250k or 300k; 120k when cold).
- *When*: its action is done or said stuck, and another waits.
- *When none waits* (`by_itself/spare.rs`): once its action is done, not stuck, it is released under `look_after`, and
  by an advice under `propose`. Not before the agent above read its result and rested for the time an advice waits:
  5 minutes, or until one before a warm cache ends. With nobody above it, it is an advice whatever the setting: only
  the person knows whether they go on with it. The daemon runs `volee release`, which proves everything again, and the
  Journal has the command that takes the conversation up.
- *It holds nothing*, each a fact that is read, and one that cannot be read refuses; it is in its worktree:

| What could be lost | The proof | Read today in |
| --- | --- | --- |
| commits | all of them in the branch of the mission | `crates/volee-daemon/src/release.rs` |
| files | a clean tree, new files included, and no merge or rebase under way | the same |
| something that runs | no turn, no subagent; `background_tasks` and `session_crons` empty in its last `Stop`, no program of its own | the same for the first two; `fresh/when.rs`, for a lead only, for the others |
| a question | none, none read in its last words, no opinion asked, no change of settings that waits | the same, and `fresh/when.rs` |
| words | no message, report or draft on its way, no open view; none of the person since its action began | `fresh/when.rs`, `fresh/worker.rs` |
| temporary files | counted; the old session is stopped, never removed, and the fresh agent reads the path | `tune/temporary.rs` |

- *How*: the old agent is released (ADR 0050), then the client that starts the action launches the fresh one
  in the worktree of the mission, with the result of the action before, as ADR 0061 (point 5) does for another
  model. The daemon starts nobody (it would be a fourth exception to ADR 0015): it asks an open client. With
  none, none in 20 seconds, or no answer to the advice in 5 minutes (one before a warm cache ends), the action
  goes to the agent there, and the Journal says why. If the fresh one does not start, the action waits and is
  said to. What the worker did not write is lost: its brief asks for a result to start from.
- Unlike for a lead, `look_after` waits for no trial of quality: a new agent per action is ordinary since
  0061, and the old conversation can be resumed. A coordinator stays an advice (ADR 0080).
- **When it does not pay**: warm and under the threshold, the agent goes on. A fresh one writes its start, `F`
  tokens, at 40 times the price of reading them (80 on Fable), to read `C - F` less at each request: it takes
  `40 F / (C - F)` requests to win. With `F` at 50k, a guess: 10 at 250k, 40 at 100k. Cold, it wins at once:
  going on writes `C`, not `F`.

### 4. Fewer wakes between agents

**Kept: what `quiet_reports` already does** (`crates/volee-daemon/src/reports/quiet.rs`). A report that asks
nothing never wakes a cold parent, or one of 120k or more whose cache is unknown. To a warm one, those of 5
minutes go together, and leave before the cache ends. One that needs the parent is never delayed.

**Added.** So the dearest wakes, the cold ones, are spared, but only for the reports of a closed list
(ADR 0079, 5.3): a question only the person answers, a turn that ended on a wait for them, a stop by the
quota. One kind joins it:

- *an action done that leaves the parent nothing to decide*: it has a result, it is not stuck, its check did
  not fail, it proposes nothing, and another asked action of the mission is in progress or starts by itself.
  The last one always wakes: somebody must say what comes of the whole.

What the code makes of it (`crates/volee-daemon/src/reports/goes_on.rs`):

- The other action counts only when its agent is under the same parent, which will hear how it ends: a coordinator
  and the lead above it are judged each for itself. An action that waits for somebody to start an agent, or that the
  coordinator has to give, does not start by itself.
- Looked at again at each round: once that other action stops, fails, waits for the quota or is dropped, the held
  report asks again and leaves. When it is done, its own report, on its way, takes the held one along: 30 seconds are
  left for it.
- The check is the one of ADR 0079, 5.4, asked when the report is made. Failed, cut, or not readable: it wakes. A
  project that declares no check has none that failed.
- The turn an agent ended and the action it did in it are one report, never two. An agent that gets its next action as
  soon as it rests works again before that report is made: the next one says what came of both.
- The letter says which of its reports volee held, and why.

What agents send each other by Claude Code's own tool is not volee's to hold; the briefs ask for less of it.

### 5. Use, visible for each agent and each mission

**Kept.** The size of the last request, the cache and its source (`meta_of`,
`crates/volee-daemon/src/transcript.rs`; `crates/volee-daemon/src/weight.rs`). Nothing is added up today: only
the last reply is read.

**Added.** The sum of every request, counted once, by model and by kind of token, in the way [the
measure](../../../journeys/MEASURE.md) fixes, for an agent with its subagents, and for a mission with the
agents that left it. Two voices, never mixed: **tokens** are read; the **weight** (by list prices, with their
date) is an estimate, and carries that word. It is never called a bill, nor a share of the quota. What was not
read is said: "3 of 4 agents".

### 6. An alert before the limit

**Kept.** An agent stopped by the limit is shown as waiting, and its parent is not woken (`note_quota`,
`crates/volee-daemon/src/digest/weight.rs`). No code reads a percentage, and `quota_stop` is in
`NOT_IN_THIS_VERSION` (`crates/volee-core/src/practice.rs`).

**Added.** The one source is the status line (`rate_limits.five_hour` and `seven_day`: `used_percentage`,
`resets_at`), which Claude Code gives to subscribers only, after a first answer. volee puts one on the agents
it starts, through their `--settings`, and never in the person's file. Whether it runs in a session with no
terminal is still open (ADR 0079): that trial comes first. At `quota_near`, one line: the share, when it
resets, and what to pause, the largest recent use first, without what the person writes to. **To pause is to
start nothing more**: next actions wait, as `crates/volee-daemon/src/share.rs` holds them already for the
machine, and new launches with them, until the limit resets or one key lets them go. An agent at work ends its
action. With no percentage, volee says that the limit is unknown, and offers the same pause at the first stop
by it.

### 8. Previews belong to the mission

Today a server is a background task of whoever started it. It ends with its agent, holds a fresh start (point
3), and closing a mission stops those it can prove (ADR 0035).

`volee mission preview <name> -- <command>`, by an agent of the mission: the client starts it in its worktree,
apart from the agent, and the daemon keeps its process, its start, its folder and its address. One per
worktree: asked twice, the answer is the address. It outlives the agent, and is stopped with the mission or by
`--stop` (`SIGTERM`, one process, known by its number and its start). A lead is refused and reads the address;
that it starts none with its shell is only a line of its brief.

### With an agent that is not Claude Code, which volee sees and does not launch

| Point | What it gets |
| --- | --- |
| 1 | no list of models: nothing is chosen or refused, its model is shown, or "unknown" |
| 3 | no size: never called heavy. A fresh agent stays a choice of the person |
| 4 | no cache read: under no known size, its reports leave as before |
| 5 | "use unknown", and its mission says that its sum leaves it out |
| 6 | no quota: no alert, and its own limit is never guessed from another's |

## Named values

| Name | Value | Where it comes from |
| --- | --- | --- |
| the sizes of `heavy_from` | 120k to 300k | ADR 0079: prices put in a formula, never tried |
| `report_group_window` | 5 minutes | ADR 0079: replayed on 5,252 wakes |
| `quota_near`; `recent_use` (what to pause first) | 80 %, either window; 1 hour | defaults, not measured |

## Consequences

- The table reads words. Hard work said in plain words gets the middle model, and may cost a second try.
- Nothing here is a gain until the measure says so. `KNOWN` goes to 2.
- Refused: always the strongest model; stopping agents at the limit, or replacing one during its action, for work
  cut there is paid twice.
