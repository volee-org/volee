# 0094. volee protects the person's subscription

- Status: Proposed. Would extend [0079](0079-volee-looks-after-good-practice.md) (5.1, 5.2, 5.3 and 5.9),
  amend section 6 of [0080](0080-a-heavy-lead-is-replaced-by-a-fresh-one.md) (a worker), and add a preview
  to what a mission holds ([0061](0061-all-work-is-a-mission.md)). That one subject is one mission is a
  record of its own, [0093](0093-one-subject-is-one-mission.md).
- Date: 2027-01-02

## Context

A subscription has a limit, and agents reach it while nobody looks. One person's transcripts over 24
hours, weighed by list prices, give an estimate: about 94 % of the use on the most expensive model, 60 %
for conversations read again from the cache, conversations up to 366k tokens, and two agents at effort
`max` for about 42 %. [How we measured](../content/docs/project/how-we-measured.md) says what such figures
cannot say: one person, and nobody publishes how a quota weighs a token.

By the [price list](https://platform.claude.com/docs/en/about-claude/pricing) read on 2 January 2027,
Fable 5.2 and Opus 5.6 read the cache at the same price (0.20 dollars a million); writing and output cost
twice as much on the first. So a lighter model saves nothing on what is read again, unless it is Sonnet
(half) or Haiku. Only a shorter conversation or fewer requests does. Points 1, 3 and 4 need each other.

## Decision

The positions, and what is never automatic, are those of ADR 0079. A new practice arrives as `propose`.

| | Refused | Proposed | Automatic (`look_after`) | By default |
| --- | --- | --- | --- | --- |
| 1. Model by difficulty (`model_by_task`) | an agent's `max` with no yes, in every position | the strongest model an agent names for ordinary work | the model and effort of the table | the table is used, as today; the question is `propose` |
| 2. One subject, one mission | see [0093](0093-one-subject-is-one-mission.md) | | | no setting |
| 3. A fresh agent (`heavy_session`) | replacing one in the middle of work, or one that holds something | the next action to a fresh agent | the same, done | `propose` |
| 4. Fewer wakes (`quiet_reports`) | holding a report that needs the parent | "always", after a wake for nothing | hold and group | `propose` |
| 5. Use, shown | a number with no source | | | shown to all: a fact has no position |
| 6. The limit (`quota_stop`) | stopping an agent that works | what to pause | next actions wait | `propose` |
| 7. The measure | publishing a version that uses more, unseen | | | part of the release, not a setting |
| 8. Previews (`mission_preview`) | a server started by a lead, through volee | | kept, and stopped with the mission | `propose` |

### 1. Model by difficulty

**Kept.** `choose` (`crates/volee-core/src/choice.rs`) reads the words with a fixed table and prints its
reason; `never` leaves the person's own default (`follows_the_words`,
`crates/volee-tui/src/launch/advice.rs`).

**Missing.** It has two levels, `Best` and `Light`, which are `opus` and `haiku` (`claude.best` and
`claude.light`, `crates/volee-config/src/lib.rs`). An in-depth analysis gives `max` with no question. And
`launch::choose` (`crates/volee-tui/src/launch/mod.rs`), called by `crates/volee-cli/src/cmd/launch.rs`,
returns at once when a model and an effort are both named: they pass without a word.

**Three levels**, as the person decided; each name is a default, changed in the settings:

| Level | Rows of the table | Model | Effort |
| --- | --- | --- | --- |
| hard | said to be hard or risky; a review before a release; an analysis in depth | `claude.hard`, `fable` | `high` |
| ordinary | writes code; investigates, reviews; coordinates; **any doubt** | `claude.best`, `opus` | `medium` |
| light | tidies, renames; only reads, lists, checks (`best` today) | `claude.light`, `haiku` | `low` |

`best` keeps its name and its place, so a file written before means the same. Who updates has no `hard`
until they choose one: it is then `best`, since an update changes nobody's behaviour. Where the account
does not have the model, `best` takes its place, once, and it is said.

**What is asked when an agent names more than the table.**

- *The strongest model for work the table calls ordinary or light.* `propose`: one question to the person,
  with the words, the table's reason and the one the agent gives: the table's model (first), the named one
  this time, always in this mission. `look_after`: the table's model is used, and the launch prints it.
  `never`: it passes, and the launch prints it.
- *Effort `max`*, from an agent, or from the table: always one question, in every position. It says what
  is known: the price of a token on that model, and what agents at `max` used here per request against the
  others (point 5). With nothing measured it says "nobody can tell before". The choices are `high`
  (first), `max`, drop it.
- The launch waits as a next action, and starts nothing meanwhile. Launched again within the table, it
  starts at once and the question goes. Only the person answers, as in ADR 0093, section 5.
- *The person* who names a model or `max` is not asked: the launch prints what it means.

The same table goes in the briefs of a lead and a coordinator (`choice_of`,
`crates/volee-tui/src/launch/briefs.rs`), which today lets them name a model "when the choice volee
printed is wrong". A subagent's model is its agent's choice: volee cannot refuse it.

### 3. A fresh agent when the conversation is too heavy

**Kept.** For a lead: the sizes (`Values::heavy_from`, `crates/volee-daemon/src/fresh/values.rs`), the
conditions (`when.rs`), the steps, the way back, and `ONLY_ON_A_YES`. For a worker nothing exists: ADR
0080 says that it is never replaced, and no code reads the size of a worker before its next action.

**A worker is still never replaced during an action.** What changes is who gets the next one.

- *Heavy*: the same `heavy_from`, by model, window and cache (200k, 250k or 300k; 120k when cold). One
  table for all, so that a trial corrects one place.
- *When*: its action is done or said stuck, and another waits. With none waiting, it is released.
- *It holds nothing*, each a fact that is read, and one that cannot be read refuses:

| What could be lost | The proof | Read today in |
| --- | --- | --- |
| commits | all of them in the branch of the mission | `crates/volee-daemon/src/release.rs` |
| files | a clean tree, new files included, and no merge or rebase under way | the same |
| something that runs | no turn, no subagent; `background_tasks` and `session_crons` empty in its last `Stop`, no program of its own | the same for the first two; `fresh/when.rs`, for a lead only, for the others |
| a question | none, none read in its last words, no opinion asked, no change of settings that waits | the same, and `fresh/when.rs` |
| words on their way | no message, report or draft for it, no open view | `fresh/when.rs` |
| temporary files | counted; the old session is stopped, never removed, and the fresh agent reads the path | `tune/temporary.rs` |

- *How*: the old agent is released (ADR 0050), then the client that starts the action launches the fresh
  one in the worktree of the mission, with the result of the action before, as ADR 0061 (point 5) does for
  another model. The daemon starts nobody (it would be a fourth exception to ADR 0015): with no client
  open, the action goes to the agent there, and the Journal says why. What the worker knew and did not
  write is lost, so its brief asks for a result that the next one can start from.
- Unlike for a lead, `look_after` waits for no trial of quality: a new agent per action is ordinary since
  0061, and the old conversation can be resumed. A coordinator stays an advice (ADR 0080).

### 4. Fewer wakes between agents

**Kept: what `quiet_reports` already does** (`crates/volee-daemon/src/reports/quiet.rs`). A report that
asks nothing never wakes a cold parent, or one of 120k or more whose cache is unknown. To a warm one,
those of 5 minutes go together, and leave before the cache ends. One that needs the parent is never
delayed.

**Left to do.** The closed list of reports that ask nothing (ADR 0079, 5.3) is short: a question only the
person answers, a turn that ended on a wait for them, a stop by the quota. The end of every turn wakes.
One kind joins it:

- *an action done that leaves the parent nothing to decide*: it has a result, it is not stuck, its check
  did not fail, it proposes nothing, and another asked action of the mission is in progress or starts by
  itself. The last one always wakes: somebody must say what comes of the whole.

What agents send each other by Claude Code's own tool is not volee's to hold: the briefs ask for one
report per action, and no "received".

### 5. Use, visible for each agent and each mission

**Kept.** The size of the last request, the cache and its source (`meta_of`,
`crates/volee-daemon/src/transcript.rs`; `crates/volee-daemon/src/weight.rs`). Nothing is added up today:
only the last reply is read.

**Added.** The sum of every request, counted once, by model and by kind of token, in the way [the
measure](../../../journeys/MEASURE.md) fixes, for an agent with its subagents, and for a mission with the
agents that left it. Two voices, never mixed: **tokens** are read; the **weight** (by list prices, with
their date) is an estimate, and carries that word. It is never called a bill, nor a share of the quota.
Only numbers are kept. What was not read is said: "3 of 4 agents".

### 6. An alert before the limit

**Kept.** An agent stopped by the limit is shown as waiting, and its parent is not woken (`note_quota`,
`crates/volee-daemon/src/digest/weight.rs`). No code reads a percentage, and `quota_stop` is in
`NOT_IN_THIS_VERSION` (`crates/volee-core/src/practice.rs`).

**Added.** The one source is the status line (`rate_limits.five_hour` and `seven_day`: `used_percentage`,
`resets_at`), which Claude Code gives to subscribers only, after a first answer. volee puts one on the
agents it starts, through their `--settings`, and never in the person's file. Whether it runs in a session
with no terminal is still open (ADR 0079): that trial comes first.

At `quota_near`, one line: the share, when it resets, and what to pause, the largest recent use first,
without what the person writes to. **To pause is to start nothing more**: next actions wait, as
`crates/volee-daemon/src/share.rs` holds them already for the machine, and new launches with them, until
the limit resets or one key lets them go. An agent at work ends its action. With no percentage there is no
alert before: volee says that the limit is unknown, and at the first stop by the limit it offers the same
pause.

### 7. A measure at each version

[The protocol](../../../journeys/MEASURE.md): a version that uses more is not published unseen.

### 8. Previews belong to the mission

Today a server is a background task of whoever started it. It ends with its agent, holds a fresh start
(point 3), and closing a mission stops those it can prove (ADR 0035).

`volee mission preview <name> -- <command>`, by an agent of the mission: the client starts it in its
worktree, apart from the agent, and the daemon keeps its process, its start, its folder and its address.
One per worktree: asked twice, the answer is the address. It stays when the agent goes, and is stopped
with the mission or by `--stop`: `SIGTERM`, one process, known by its number and its start. A lead is
refused and reads the address. That a lead starts none with its shell is a line of its brief, not a guard.

### With an agent that is not Claude Code, which volee sees and does not launch

| Point | What it gets |
| --- | --- |
| 1 | no list of models: nothing is chosen or refused, its model is shown, or "unknown" |
| 3 | no size: never called heavy. A fresh agent stays a choice of the person |
| 4 | no cache read: under no known size, its reports leave as before |
| 5 | "use unknown", and its mission says that its sum leaves it out |
| 6 | no quota: no alert, and its own limit is never guessed from another's |
| 8 | the same: a preview is a program, not an agent |

## Named values

| Name | Value | Where it comes from |
| --- | --- | --- |
| the sizes of `heavy_from` | 120k to 300k | ADR 0079: prices put in a formula, never tried |
| `report_group_window` | 5 minutes | ADR 0079: replayed on 5,252 wakes |
| `quota_near` | 80 %, either window | a default, not measured |
| `recent_use` (what to pause first) | 1 hour | a default, not measured |

## Consequences

- The table reads words. Hard work said in plain words gets the middle model, and may cost a second try.
- Nothing here is a gain until the measure says so.
- `KNOWN` goes to 2. The guide, its French page, and the briefs change with the code.

## Alternatives considered

- **Always the strongest model:** what the 24 hours above show.
- **Stop agents at the limit, or replace a worker during its action:** work cut in the middle is paid twice.
