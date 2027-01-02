# 0079. volee looks after good practice, and has no opinion on how somebody works

- Status: Accepted on 2026-12-30: the person accepted its content, and it ships in 0.32.0. The
  thresholds stay defaults that only a trial can confirm (Consequences). Builds on [0015](0015-launching-and-proposing.md) (volee types
  nothing into a session), [0066](0066-settings-volee-writes.md) (the person's choices go
  in a file volee writes) and [0070](0070-agents-share-the-work.md) (agents share the
  work), and gives [0006](0006-delivery-evidence.md) and
  [0036](0036-the-lead-merges-and-tidies-on-request.md) a place in a wider rule.
  [0094](0094-volee-protects-the-subscription.md) extends 5.1, 5.2, 5.3 and
  5.9 to protect the person's subscription.
- Date: 2026-12-29

## Context

The pages of Claude Code describe how to work well with an agent: a fresh session for an
unrelated task, a model that matches the job, a check that can fail, few agents, short
instructions. Most of it is about cost, and most of the cost is invisible: "Each time you
send a message in Claude Code, it makes a new API request. The model doesn't remember
anything between requests, so Claude Code re-sends the full context"
(<https://code.claude.com/docs/en/prompt-caching>).

volee already follows part of it (one worktree per agent, a model chosen from the task, a
merge the person approves) and works against part of it: the same agent goes on from one
action of a mission to the next, a report wakes a parent whatever that parent weighs, and
the card of an agent shows a percentage of a window that is not the one that matters.

Two things were asked for at once. volee should look after good practice by itself,
because nobody should have to think of it. And volee must not impose a way of working:
it is a public tool, and what suits one person (missions, a lead, many agents at once) is
a habit, not a rule.

The same pages give the frame that holds both. An instruction is either written, and then
"there's no *guarantee*" that it is followed, or configured, and then the program "*has*
to execute" it; and "Whatever the scope, keep the enforced set small"
(<https://code.claude.com/docs/en/best-practices>). So: a small set that always holds
because it protects the work, a larger set that is on unless the person turns it off, and
advice for the rest.

What follows rests on a reading of those pages, quote by quote, against the code of
volee 0.30.0 (study a of the 0.32.0 mission). Every number that decides when volee acts or
speaks is left as a named value: the measures of study c give them, and none is chosen by
feeling here.

## Decision

### 1. One setting, three positions

`practice` has three positions:

| Position | What volee does with a practice that is on by default | What volee says |
| --- | --- | --- |
| `look_after` (volee looks after it) | does it, and writes it in the Journal with how to undo it | advice for what it cannot do itself |
| `propose` (volee proposes) | does nothing by itself: the same act becomes an advice, done on one key | advice |
| `never` | nothing | nothing |

- **Asked once.** A new person is asked at the first start, in the guided start, with the
  three positions in plain words, one example for each, and the cursor on `propose`:
  pressing Enter is not a choice made on purpose, so volee never looks after anything for
  somebody who did not move to that line. It is never asked again; it is changed in the
  settings window.
- **An update changes nobody's behaviour.** Somebody who updates is asked the same
  question once, at a calm moment, with the cursor on `propose`. Until they answer, volee
  behaves as the version before did: nothing new is done, nothing new is said. A practice
  that a later version adds arrives as `propose` for everybody who already answered,
  whatever their position, and its advice offers "always".
- **Three scopes.** The setting is set for all, for a project, for a mission. The narrowest
  wins. The window says which position applies here and where it comes from.
- **One practice can be set apart.** Each practice of section 5 has a name, and a scope may
  give one of them another position. This is how one automatism is undone without giving
  up the others. The question asked stays one.
- The choice is the person's: it lives in the file volee writes (ADR 0066), under
  `config.lua` for who wants it in Lua, and no agent changes it.
- **Set apart wins over a scope.** A practice set apart by its name wins over the
  position of a scope, even of a narrower one: "never merge by itself", said for
  everything, is not undone by a project set to `look_after`. Between two of the same
  kind the narrowest wins. The position of a scope does what is on by default and only
  proposes what is advised; a practice set to `look_after` by its name is done, which is
  what "always" writes.
- **How the files say it.** Both say it under `practice`: one word for everything, or
  `position`, `apart` (practices by name), `projects` and `missions` (scopes by name,
  each a word or a table of its own). Each position follows the order of ADR 0066 by
  itself: chosen in volee over the line of `config.lua`, then that line, then chosen
  while there was none. `settings.json` also keeps `known`, the list of practices that
  was there when the question was answered, and `asked`, once the question was put to
  somebody who updated. A position written in `config.lua` answers the question and
  covers every later list. A word that is not understood is said in the window and costs
  no other line. When `config.lua` does not load or `settings.json` cannot be read,
  nothing can be told: volee does nothing new and says which file.
- **One function decides** (`volee_core::practice`): for a practice, its side (what volee
  does by itself, or its advice) and a place (project, mission), it answers do, propose
  or nothing, and why. What section 2 lists is not behind it at all: no answer of that
  function is a yes for one of those acts.

### 2. What is never automatic

Whatever the position, volee does none of these without the person's yes, given for that
act:

- deleting work that is not proven to be elsewhere (ADR 0006);
- merging while a check is red or unknown;
- publishing: a tag, a release, a package, a push to the base branch, and any forced push;
- stopping an agent that works, changing a permission mode, answering in the person's
  place (ADRs 0020, 0031, 0067);
- anything that cannot be undone.

`look_after` widens none of them. A lead does such an act only where an earlier decision
lets it, through the same daemon call (ADR 0036). In doubt volee does nothing and says why.

### 3. Three classes

1. **Forced, because it protects the work.** No setting turns it off. It is the list of
   section 2 and the checks that go with it, and one notice: two agents on the same file.
2. **On by default, can be turned off.** What costs the person nothing and takes nothing
   from them: it is done under `look_after`, proposed under `propose`, absent under
   `never`. Each one is undone from the Journal line that reports it.
3. **Advised at a calm moment.** What changes how the person works, or needs a choice only
   they can make. It is never done unasked, under any position.

Showing a measured fact is in no class. The setting governs what volee does and says
unasked, never what it shows: a number that is right is shown to everybody.

### 4. The rules of an advice

- **One line**: what was seen, with its number; why it matters; the action on one key.
- **Three answers**: yes; not now; always (which sets that practice to `look_after` in
  the scope shown).
- **Never during work.** An advice about an agent is said when that agent is at rest
  (`Stop` received, with no `background_tasks` and no `session_crons` in its input) or
  between two actions, never while it waits for the person (ADR 0065), and never while a
  permission or a question is in front of the person.
- **Never two at once.** One advice is shown. The others wait, in a fixed order: what
  protects the work, then the largest measured cost. An advice whose fact is no longer
  true is withdrawn without a word. `advice_gap` (from study c) separates two of them.
- **Refused twice, not said again.** Two "not now" for the same practice and the same
  subject (an agent, a project, a mission) end it. The settings window lists what was
  silenced, and gives it back.
- **Measured facts only.** An advice names the fact it rests on, and section 5 names the
  hook field or the transcript field of each. A fact that is missing gives no advice. The
  last words of an agent are never a fact (ADR 0065).
- **Fixed rules, no AI.** A comparison of a measure with a named value decides. No model is
  asked whether to advise, and no hook of the `prompt` kind is used.
- **Written in the Journal**: what was seen, the rule and its value, what was done or
  answered, and how to undo it.
- **One place.** Whatever sees the fact of a practice offers it to one function of the
  daemon, with the practice, the subject, the fact and its number, and what yes would do.
  That function alone decides whether and when it is shown, by the rules above, and
  withdraws it when the fact is taken back. There is no clock in it: an advice is tied to
  the event that was measured, the same event is never said twice, and the one that is
  shown stays until it is answered or withdrawn. So `advice_gap` is not a delay between
  two of them; what separates them is the answer of the person.
- **Where it is read.** One part of the notice row of the main screen: what was seen with
  its number and, where the width allows, why. One key (`!`) opens it from any agent, and
  the window says whom it is about and what each answer does. "yes" acts at once, with no
  second confirmation: an advice only ever offers what the practice would do by itself,
  never an act of section 2. When nothing is left to do for the event, only "always" and
  "not now" are offered. It is in no list of Messages, of the rail or of History.

### 5. The practices

For each: the page, the fact, the lever that needs no typing (ADR 0015), the class.

**5.1 A heavy session (`heavy_session`).**
- Page: "`/clear` between unrelated tasks, so the next task doesn't keep paying for the
  previous one's history." and "If you don't need the history at all, a fresh session
  still costs less." (<https://code.claude.com/docs/en/best-practices>)
- Fact: the size of the last request, from the transcript (`input_tokens`,
  `cache_read_input_tokens`, `cache_creation_input_tokens` of the last `usage`); whether
  its cache is still warm, from the time of the last `Stop` and the lifetime in force; on
  a resume, the `SessionStart` fields `context_tokens`, `prompt_cache_likely_expired` and
  `estimated_cache_write_usd`; `PostCompact`, and `SessionStart` with the source
  `compact`, to know that Claude Code compacted by itself.
- Lever: no compaction can be asked from outside ("Command hooks communicate through
  stdout, stderr, and exit codes only. They can't trigger `/` commands or tool calls.",
  <https://code.claude.com/docs/en/hooks-guide>). Two levers exist. Between two actions,
  the next action goes to a fresh agent, started by the client with a written handover,
  the old conversation kept. And at a compaction Claude Code decides, volee's `PreCompact`
  answer names what the summary must keep, and its `SessionStart` answer gives back the
  role, the mission and the action in hand ("Use a `SessionStart` hook with a `compact`
  matcher to re-inject critical context after every compaction.", same page).
- A heavy worker that no action waits for (`by_itself/spare.rs`, ADR 0094, point 3) is not
  released before the agent above read its result and rested for the time an advice waits:
  5 minutes, or until one before a warm cache ends. With nobody above it, it is an advice
  whatever the setting: only the person knows whether they go on with it. The daemon runs
  `volee release`, which proves everything again, and the Journal has the command that
  takes the conversation up.
- When a fresh worker does not pay (ADR 0094, point 3): warm and under the threshold, the
  agent goes on. A fresh one writes its start, `F` tokens, at 40 times the price of reading
  them (80 on Fable), to read `C - F` less at each request: it takes `40 F / (C - F)`
  requests to win. With `F` at 50k, a guess: 10 at 250k, 40 at 100k. Cold, it wins at once:
  going on writes `C`, not `F`.
- Class: the fresh agent is **advised**. The two hook answers are **on by default**.
- What is kept: numbers and states. The size comes with the time of the last answer;
  the lifetime of the cache is the kind of the newest cache write of the main thread in
  the transcript (`usage.cache_creation`: a one-hour or a five-minute write; when a reply
  wrote both, the shorter). The state of the cache is `warm` until that lifetime has
  passed since the last answer, `cold` after, and `unknown` when no write or no time
  could be read: nothing is assumed from the kind of account. A resume that says
  `prompt_cache_likely_expired` says `cold` until the next answer. The interface names
  the source beside the state. `PostCompact` carries the summary of the conversation
  (`compact_summary`) and `PreCompact` the words given to `/compact`
  (`custom_instructions`): the daemon drops both before the event is stored, and keeps
  only that a compaction happened, when, and who decided it. So nothing in volee holds
  that summary, and what a fresh agent needs is written by volee, not taken from it.
- Not said when Claude Code is about to do it: an idle session on the one-hour cache
  compacts by itself.

- A second count, by another hand on the same transcripts, includes what the first left
  out: the rests of a day, each of which writes the whole context again. It finds lower
  sizes. A fresh start wins above about 110K to 150K over a day with three cold wakes
  ahead, above about 180K to 245K for one run of work with no rest ahead (the case the
  first study counted, where the two agree), and at once above about 110K at a cold
  wake, when the notes were written before the rest. The two studies agree on the strong
  case: heavy and cold. The first figures stay the value (named values); the trials
  decide between them.

**5.2 Model and effort by kind of task, at launch (`model_by_task`).**
- Page: "Pick your model and effort level at the top of a session... The fewer changes you
  make mid-task, the higher your cache hit rate."
  (<https://code.claude.com/docs/en/prompt-caching>) and "The highest-impact habits to
  share are clearing between unrelated tasks and matching the model to the job"
  (<https://code.claude.com/docs/en/costs>).
- Fact: the kind of task, read from its words by a fixed table (`volee-core`, `choice`),
  and the reason, which is printed. In doubt, the person's default.
- Lever: `--model` and `--effort` at launch. A change later is ADR 0067, and the request
  is answered with its price first (`estimated_cache_write_usd` when Claude Code gives it).
- What a change later costs, in the page's words
  (<https://code.claude.com/docs/en/prompt-caching>). The model: "each model has its own
  cache. Switching models recomputes the entire request even when the content is
  identical." The effort: "on most models, each effort level has its own cache, so
  changing effort mid-session recomputes the entire request." The exception: "On Fable
  5.1 and later, Opus 5.5 and later, Sonnet 5.5 and later, and Haiku 5.5, your setup
  decides whether an effort change keeps the cache", and then "An API key or a Claude
  subscription: by default, the cache stays intact"; "Amazon Bedrock, Google Cloud's
  Agent Platform, or a Claude apps gateway: keeping the cache requires Claude Code
  v2.1.347 or later"; "You set `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS`, or your
  organization has a HIPAA configuration: the next request has no cache hits".
- What the page does not say: which setting "by default" stands for; Microsoft Foundry,
  Claude Platform on AWS and a gateway set with `ANTHROPIC_BASE_URL`; whether usage
  credits past a plan's limit change the answer; and the models that lose the cache are
  not listed, they are every model the exception does not name.
- What a change of model costs, as a formula: the whole context, written again at the
  cache-write price of the new model. In the 15 changes study c found, all 15 were
  written again, and one cost what 38 ordinary requests cost. So volee says the price
  (the size of the context times that write price, or `estimated_cache_write_usd`)
  before any change of model that is asked, and never changes one to save.
- So volee treats a change of effort as costly, like a change of model: it is never done
  to save, and its price is said first. It says "the cache is kept" only when it has read
  both the model, as one the exception names, and the setup, as one of the first two; it
  cannot read a HIPAA configuration, so even then the sentence says "by the page".
- Class: **on by default**. Off, every launch uses the person's own default.

**5.3 Wakes for nothing, and grouped reports (`quiet_reports`).**
- Page: "Claude Code delivers a message from another of your sessions as a new turn when
  this session sits idle, sending your full context each time."
  (<https://code.claude.com/docs/en/costs>)
- Fact: the kind of report (volee's own: does it ask the parent anything); the size of the
  parent's last request (5.1); whether its cache is warm. A wake is priced by these two,
  never by a fixed delay.
- Lever: volee's own wake rule. A report that asks nothing waits for the parent's next
  turn, where it rides on a hook as today; reports of `report_group_window` go together; a
  report that needs the parent wakes it. A held report is shown as held, with one key to
  send it now, and none is held longer than `report_hold_max`. Which size and which cache
  state make a wake dear is `wake_worth`. All three from study c.
- Which reports ask nothing, a fixed list and no model: a question only the person
  answers (held, or asked in the agent's terminal), a turn that ended on a wait for the
  person with no action done and nothing asked above, and the report of a stop by the
  quota (5.9), and, since ADR 0094, point 4, an action done that leaves the parent nothing to
  decide while another one goes on. Any other end of a turn, a failure, a message to a stopped parent, a
  coordinator that rests, a question the lead may answer and a report nobody could hear
  need the parent. A permission and a question the lead answers already woke nobody.
- A report that needs the parent is never delayed: it leaves as in 0.31 and takes along
  what waits. Only the reports that ask nothing are grouped or held.
- A held report is never given up while its parent exists, and is not passed to the lead
  above after a day: that would wake a second session for news that asks nothing. The
  Journal says once, after 24 hours, that it still waits. With its parent gone, it
  follows the rule of any report (ADR 0030).
- Nothing is lost: the hold is written in the file of the reports, so a held report
  survives the daemon, and it leaves once, with the proof ADR 0030 asks. The key that
  sends it now only frees it: the same wake carries it.
- Under `propose` nothing is held. The wake leaves as in 0.31, and it is offered as an
  advice of section 4: what the wake asked (nothing), the state of the cache and the size
  that was written again. Once a day per parent at most, and not at all once the advice
  was refused twice for that agent. The wake already left when the advice is said, so
  nothing is left to do for that one: the advice offers "always" and "not now", not "yes".
- That action done, as the code judges it (`crates/volee-daemon/src/reports/goes_on.rs`):
  - The other action counts only when its agent is under the same parent, which will hear how it ends: a coordinator
    and the lead above it are judged each for itself. An action that waits for somebody to start an agent, or that the
    coordinator has to give, does not start by itself.
  - Looked at again at each round: once that other action stops, fails, waits for the quota or is dropped, the held
    report asks again and leaves. When it is done, its own report, on its way, takes the held one along: 30 seconds are
    left for it.
  - The check is the one of 5.4, asked when the report is made. Failed, cut, or not readable: it wakes. A
    project that declares no check has none that failed.
  - The turn an agent ended and the action it did in it are one report, never two. An agent that gets its next action as
    soon as it rests works again before that report is made: the next one says what came of both.
  - The letter says which of its reports volee held, and why.
- Class: **on by default**. Off, reports leave as they do in 0.31.

**5.4 A check that passes or fails, in each brief (`check_in_brief`).**
- **Not in this version, and not shown.** In volee 0.32.0 nothing reads this practice
  yet: it is in no window, not in `volee practice`, counted nowhere, and volee refuses
  to set it by its name. A position stored or written in `config.lua` for it is kept
  and ignored (`volee_core::practice::NOT_IN_THIS_VERSION`). It leaves that list in the
  change that gives it a reader.
- Page: "Give Claude something it can run that comes back pass or fail. Once it has that,
  it can keep going on its own and you don't have to watch."
  (<https://code.claude.com/docs/en/best-practices>)
- Fact: whether the task names a command; later, its exit code, read from the hook as
  today (`PostToolUse` of a plain test command).
- Lever: a field for the check in the task form and in the launch command, written in the
  brief before the work. A task without one is launched all the same, and the launch says
  so once.
- Class: **on by default** (the field and the line in the brief). The missing check is
  **advised**, at launch, which is a calm moment.
- **The proof is tied to what is delivered.** A check that passed says nothing of files
  that changed after it. So, for a finished work and before the merge key, volee says one
  of: `tested on this result`, `changed since the test`, `the check failed`,
  `never tested`, and `unknown` when it cannot tell. No model is asked anything.
  - *The check is declared, never guessed.* One command per project, the person's choice:
    `volee repos check <name> "<command>"` (kept in `repos.json`, which volee writes) or
    `repos.<name>.check` in `config.lua`; the one chosen in volee wins (ADR 0066). The list
    of test launchers volee knows is not used for the proof. With no check declared the
    word is `unknown`, and the line says how to declare one.
  - *volee runs nothing.* It sees the `PreToolUse`, `PostToolUse` and
    `PostToolUseFailure` hooks of a Bash call of an agent. The call is the check when its
    line is the declared words, plainly: only `cd` and a short list of harmless variables
    before it, `&&` between commands, in the root of the worktree. Exit code 0 is a pass.
    Another exit code is a failure only when nothing else of the line can fail.
  - *The fingerprint is a git tree.* When the call starts and when it ends, volee writes
    the tree of every file of the worktree that is not ignored, uncommitted changes
    included: a copy of the index, given to git as `GIT_INDEX_FILE`, `git add --all` into
    that copy, `git write-tree`. The agent's index and files are not touched. What stays
    in the repository is loose objects nothing refers to, which git prunes by itself
    (`gc.pruneExpire`, two weeks by default). Measured on the repository of volee (1,547
    files): 30 to 40 ms for one tree. It runs off the hook's answer, which leaves at once,
    with a limit of ten seconds, one at a time.
  - *At delivery* the tree of the commit that is delivered is compared with those. A pass
    on that very tree, by any agent in any worktree of the repository: `tested on this
    result`. A pass on another tree: `changed since the test`, with how many files differ
    when the tested tree is still there. A failure on it, or as the last run of the
    agents of this work: `the check failed`. No run of those agents: `never tested`.
  - *In doubt, the weaker word.* `unknown`, never `tested`, for: a pipe, `;`, a
    redirection, a subshell, another program that launches the check, options added to
    it, a variable or a command before it that may change what runs; a run in another
    folder; a run sent to the background, cut, or that the shell could not launch; a
    start with no end seen; a tree that moved between the start and the end, or while
    another call of the same session was open; a tree git could not give in time; a
    merge, a rebase, a cherry-pick, a revert or a bisect under way; a delivered commit
    whose tree cannot be read. A check that writes into files git tracks (a formatter in
    the check) therefore always says `unknown`: that is a limit, and it is the weaker word.
  - *What is kept* (table `check_runs`): the repository, the session, the call, the root
    of the worktree, the declared command, two times, the exit code, the trees. Never what
    a run printed, never another command line.
  - *Where it is said.* The window of finished work, the merge window above its key, the
    detail of the agent (one word), `volee ls` (and `--json`), and the report to the agent
    above. It forbids nothing: the person merges what they want.
  - *What it does not say.* That the check is a good one; that the merge result passes
    when the base moved since (the tree compared is the tip of the branch, not the merge);
    anything of a check run outside an agent volee hears, in CI or by hand.

**5.5 The number of agents (`agents_at_once`).**
- Page: "Start with 3-5 teammates for most workflows" and "Three focused teammates often
  outperform five scattered ones." (<https://code.claude.com/docs/en/agent-teams>);
  "running ten agents in parallel uses quota roughly ten times as fast as running one"
  (<https://code.claude.com/docs/en/agent-view>).
- Fact: the count of agents at work, which the daemon has (a turn opened by
  `UserPromptSubmit` and not closed by `Stop`).
- Lever: at launch. Beyond `agents_at_once` the client asks for the person's yes before it
  starts one more, and the daemon keeps the count that ADR 0070 left to a sentence.
- Class: **on by default**. The value is the person's to change; its default is from
  study c.

**5.6 Files in common (`same_file`).**
- Page: "Two teammates editing the same file leads to overwrites. Break the work so each
  teammate owns a different set of files."
  (<https://code.claude.com/docs/en/agent-teams>)
- Fact: `tool_input.file_path` of `PostToolUse` for an edit; git for a command, and
  `tool_response.bashEditDiff.changedFiles` when Claude Code gives it.
- Lever: the notice both agents read on their next hook, once per file, without a wake
  (as today).
- Class: **forced**. It is a notice, it decides nothing, and it is the one line of this
  list that protects the work.

**5.7 Instructions too long, volee's own included (`short_instructions`).**
- **Not in this version, and not shown.** In volee 0.32.0 nothing reads this practice
  yet: it is in no window, not in `volee practice`, counted nowhere, and volee refuses
  to set it by its name. A position stored or written in `config.lua` for it is kept
  and ignored (`volee_core::practice::NOT_IN_THIS_VERSION`). It leaves that list in the
  change that gives it a reader.
- Page: "target under 200 lines per CLAUDE.md file. Longer files consume more context and
  reduce adherence." (<https://code.claude.com/docs/en/memory>) and "a skill's body loads
  only when it's used" (<https://code.claude.com/docs/en/skills>).
- Fact: the files a session loaded, from the `InstructionsLoaded` hook (`file_path`,
  `memory_type`, `load_reason`), and the length of each, counted and never shown; how many
  agents load the same one.
- Lever: for the person's files, an advice, with one key that opens the file in their
  editor. For volee's own briefs, a test of the repository that fails above
  `brief_max_lines`, and procedures used once moved out of what every turn pays.
- Class: **advised** for the person's files. For volee's own, it is a rule volee keeps on
  itself, before it advises anybody.

**5.8 The right window for the percentage (`right_window`).**
- **Not in this version, and not shown.** In volee 0.32.0 nothing reads this practice
  yet: it is in no window, not in `volee practice`, counted nowhere, and volee refuses
  to set it by its name. A position stored or written in `config.lua` for it is kept
  and ignored (`volee_core::practice::NOT_IN_THIS_VERSION`). It leaves that list in the
  change that gives it a reader.
- Page: "On `auto` at 400K, compaction runs at about 367K tokens."
  (<https://code.claude.com/docs/en/model-config>)
- Fact: `context_window.context_window_size` in the hook input, and the auto-compact
  window of the settings in force. The percentage is of the auto-compact window when
  auto-compact is on.
- Lever: none is needed, it is a display. When the window is not known, the card shows
  tokens and no percentage.
- The order of trust, and the source is shown each time in the detail of the agent.
  First what Claude Code states in a hook input: the context window of the model
  (`PreToolUse`, `PostToolUse`, `PermissionRequest`, `Stop` from 2.1.345). Without it
  nothing is said, since every other window is capped at that one. Then a settings file
  in force: the auto-compact window (`CLAUDE_CODE_AUTO_COMPACT_WINDOW` in its `env`, a
  window saved for the model under `modelSettings`, `autoCompactWindow`), the whole
  window when `CLAUDE_AUTOCOMPACT_PCT_OVERRIDE` is set without one, or auto-compaction
  turned off (`DISABLE_AUTO_COMPACT`, `DISABLE_COMPACT`, `autoCompactEnabled`), and then
  the share is of the whole window. Then Claude Code's default, by the page, for a model
  of one million tokens only: 400k. Any other case, and a value volee does not
  understand: tokens, and no percentage.
- The settings files are the person's, and this reading is narrow: the project's
  `.claude/settings.local.json` and `.claude/settings.json`, then the account's, the first
  that names a key wins; only those keys are read, nothing else of a file is kept, shown
  or logged, and a file that cannot be read says nothing. Two things are out of reach and
  are said here: managed settings, and a variable set in the shell that started the
  session. Where one of them names a window, the share shown is of the wrong one.
- Class: none. It is a fact, shown to everybody.

**5.9 Quota stops (`quota_stop`).**
- **Not in this version, and not shown.** In volee 0.32.0 nothing reads this practice
  yet: it is in no window, not in `volee practice`, counted nowhere, and volee refuses
  to set it by its name. A position stored or written in `config.lua` for it is kept
  and ignored (`volee_core::practice::NOT_IN_THIS_VERSION`). It leaves that list in the
  change that gives it a reader.
- Page: "After a claude.ai usage limit stops your session, wait in the open session and
  continue the task automatically after the reset"
  (<https://code.claude.com/docs/en/settings-reference>, `autoContinueAtUsageLimit`).
- Fact: `StopFailure` with the error `rate_limit`; the `Notification` types
  `quota_auto_resume_fired`, `quota_auto_resume_stale` and `quota_auto_resume_disabled`.
  Where a status line reports it, `rate_limits.five_hour.used_percentage`,
  `rate_limits.seven_day.used_percentage` and their `resets_at`.
- **Where a status line runs.** Tried on 2 January 2027 with Claude Code 2.1.358, a home and
  a configuration of its own, a made-up subscription token, and a local server that played
  the model and sent the `anthropic-ratelimit-unified-*` headers. The command was given with
  `--settings`:

  | Session | The command runs | `rate_limits` |
  | --- | --- | --- |
  | `claude --bg`, nobody attached | at the start, then after each answer, those between two tools included | absent at the start, both windows after the first answer |
  | the same, then `claude attach` | once more on attaching, then after each answer; not on leaving | both windows, those of the last answer until the next one |
  | in a pane (tmux) | as in `--bg` | the same as `--bg` |
  | `claude -p` | never | its `stream-json` has a `rate_limit_event` with both windows, whose fields the page does not list |

  With a made-up gateway token (`ANTHROPIC_AUTH_TOKEN`) it ran the same, and the field never
  came. At rest nothing ran, unless `refreshInterval` was set: it then ran on time in `--bg` too.
  By the page (<https://code.claude.com/docs/en/statusline>), a window that resets runs it
  once more. No hook seen carried a share (`SessionStart`, `Stop`, `SessionEnd`).
- **Not proven: the field on a real account.** The names of the headers after `unified-` are
  not documented, and the server sent the ones we knew. The trial that remains, on the
  person's yes and not before Sunday 3 January 2027, 06:00: one `claude --bg --model haiku
  --settings <file> "Say hello"`, with their login, where the file has only a `statusLine`
  that writes its input to a file. Expected: two runs, the second with both windows, equal to
  what `/usage` shows. Then `claude attach`, one more run with the field, and `claude stop`.
- **Other sources, by the pages.** `claude agents --json` lists no share
  (<https://code.claude.com/docs/en/agent-view>), nor do the hooks
  (<https://code.claude.com/docs/en/hooks>): `StopFailure` says `rate_limit` once it is too
  late. `/usage` sent as a prompt may attach a `usage_report` with `rate_limits.limits`, each
  with `percent` and `resets_at`, but "The type is experimental: its shape may change"
  (<https://code.claude.com/docs/en/agent-sdk/typescript>). Tried with `claude -p`, it asked
  the model nothing and, with the made-up token, gave no share.
- **So: the status line is the source, `StopFailure` the fallback.** A reading is as old as
  the last answer of its session: volee keeps the newest of all, with its time, and drops a
  window once it has reset. To settle before it is built: `--settings` wins over the person's
  own file, so their status line would vanish from the agents volee starts, unless volee's
  command shows it.
- Lever: volee's own display and wake rule. Such an agent is shown as waiting for the
  quota, not as failed, and its parent is not woken to be told that there is no quota.
- Three states, each from one hook: the turn stopped at a limit (`StopFailure`,
  `rate_limit`); the limit was reset while the machine slept and Claude Code waits for a
  key in its terminal (`quota_auto_resume_stale`); Claude Code will not go on by itself
  (`quota_auto_resume_disabled`). `quota_auto_resume_fired`, a prompt, a tool call or a
  new start ends the wait. No hook says when the limit resets, so no time is shown.
- Class: the display is a fact. Holding the report is **on by default**. "The quota is
  near, and N agents work" (`quota_near`, from study c) is **advised**, and exists only
  where the percentage is known.

**5.10 A command that only waits (`long_wait`).**
- **Not in this version, and not shown.** In volee 0.32.0 nothing reads this practice
  yet: it is in no window, not in `volee practice`, counted nowhere, and volee refuses
  to set it by its name. A position stored or written in `config.lua` for it is kept
  and ignored (`volee_core::practice::NOT_IN_THIS_VERSION`). It leaves that list in the
  change that gives it a reader.
- Page: none states it as a practice. It was seen in the mission that wrote this record:
  one agent stayed ten hours in a loop that slept and looked again, its turn never ended,
  and nothing could reach it.
- Fact, two parts. A `PreToolUse` of an agent with no `PostToolUse` nor
  `PostToolUseFailure` for the same call for longer than `wait_too_long`; or calls of
  the same waiting kind that follow each other, with nothing else between them, for
  longer than that in all. And the kind of the command, read from `tool_input.command`
  by a fixed table, never by a model: a `sleep`, a loop whose body sleeps and reads
  again, a `watch`, a `tail -f`, a wait on a process. A command the table does not know
  (a build, a test run) is not called a wait: volee shows since when it runs, which is a
  fact and in no class.
- What volee says, and to whom. To the person, on the agent's card and once in the
  Journal: "<agent> has only waited for <duration>: `<first words of the command>`. Its
  turn has not ended, so no message reaches it." To the agent above it, one line in its
  next report, and never a wake of its own. To the agent itself, nothing: its turn is
  open, and volee types into no session (ADR 0015).
- What volee never does: stop the command, end the turn, or stop the agent. The person
  does, or the agent above through what it may already do.
- Class: **forced, as a notice**, like 5.6. It rests on a measured fact, it changes
  nothing, and the harm it shows is one the person cannot see otherwise: an agent that
  looks at work and does nothing, while what waits for it waits too. The cost of being
  wrong is one line.
- The cause is treated where it starts: every brief volee writes says, at every position
  of the setting, "never wait in a loop (no sleep, no polling): when something holds you,
  say what and end your turn; volee wakes you". It is volee's own text, and it is what
  makes a wake possible: a turn that has not ended cannot be woken.

**5.11 A coordinator for a single worker (`coordinator_worth`).**
- Page: none. It is in the two studies, and the two figures are not the same kind.
  With one worker (6 missions, first study) the coordinator is 43 % of the whole mission,
  a share (from 32 to 89 %): that is about 70 to 75 % on top of what its worker costs. An
  earlier wording of this record said "43 % on top", which was wrong; the measure was
  not. With two workers and more (13 missions, second count) a coordinator adds about
  27 % to what its workers cost: 35 % with two, 23 % with three and more; as a share of
  the mission, about a quarter (8 missions, first study, 13 to 52 %). Its price does not
  follow the number of workers.
  A wake costs the same at a coordinator and at a lead of the same weight, so tokens
  give it back only under a lead much heavier than itself.
- Fact: the number of agents the launch plans for the mission, known before it starts.
- What volee says, at launch only: "one worker: a coordinator adds about seven tenths to
  what the worker costs, by what was measured on few missions. Start the worker under
  the lead instead?" What a coordinator brings beyond tokens (a lead that stays free,
  decisions taken, checks done) is in no figure, and the line says so.
- Class: **advised**, and never a refusal: the launch goes on as asked on any answer but
  yes. Six and eight missions are few; the ranges are wide.
- Its second half ([0084](0084-a-fresh-coordinator-when-a-mission-grows.md)): a mission
  that started with one worker and no coordinator, as advised here, and then grows.
  Fact: a file or a folder named in the tasks of two of its agents, or a task that names
  the action another agent does; with neither, three agents. Two agents with nothing in
  common are independent, and nothing is said. What volee says names the fact: "2 agents
  and no coordinator: the tasks of A and B both name `src/cart.rs`", and the yes starts a
  fresh coordinator above them, which stops nobody. Set to "volee looks after it" by its
  name, the client that launches the agent which makes the mission grow is meant to start
  it in the same go; in this version one named value holds that back (ADR 0084, section
  2): it stays a proposal, and the launch says why.

**5.12 The automatic merge (`auto_merge`).**
- Page: none. It is volee's own, and it existed before this decision: `auto_merge` and
  `auto_merge_repos` of `rules.lua`.
- Fact: a finished work whose rules allow the merge (a low risk, nothing a rule refuses),
  on a base that was said and not guessed, said to be done by its agent, with checks that
  pass, read twice.
- The setting decides per project. `never`: nothing, and nothing is said. `propose`: once
  that work would pass, an advice whose yes merges it, and whose "always" sets the
  practice apart for that project. `look_after`, set apart by its name for the project:
  the merge, as before. A general position never merges: under it, the merge is proposed.
- `auto_merge_repos` keeps working as it did: a repository it lists is a project where
  the practice is set apart, until the person chooses something for that practice there,
  which then wins. The window says where the position comes from.
- The limit holds under every position (section 2): never on checks that fail, still run
  or cannot be read, never on a high risk, never on a guessed base, never what a rule
  refuses. The advice is offered only for a merge that would pass, and yes asks for the
  checks again.
- In a project that declares a check (5.4), nothing is merged or proposed by itself but
  a work that is `tested on this result`. Any other word leaves the merge to the person,
  and the Journal says why once per tip; the same tree, checked later, is merged. A
  project that declares no check keeps the automatic merge it had, since an update
  changes nobody's behaviour, and the first merge of a daemon's life says, in its own
  line of the Journal, how to declare one.
- Class: **advised**.

**5.13 Old guessed waits (`old_guessed_waits`).**
- Page: none. It is volee's own: a wait read in the last words of an agent is a guess
  (ADR 0065), it counts among what waits for the person, and nothing ever takes it away
  but their answer or `x`. Old ones pile up in front of them.
- Fact: an agent whose card says that it seems to wait (`waits_for_person` with
  `declared` false, and no doubt on where its work went on), since longer than
  `guessed_wait_old`.
- Lever: what `x` does, and nothing more: that wait is set aside. Nothing is sent to the
  agent and nobody is stopped.
- The setting decides. `never`: as before. `propose`: an advice per agent, whose yes sets
  that wait aside. `look_after`: volee sets it aside, and the Journal says whose wait,
  its words, since when, and the way back.
- **Only a guess.** A question volee holds, one whose hold ended, a permission, what an
  agent said itself with `volee waits`, a question an agent asked the agent above it and
  that became the person's with no answer (ADR 0065), and the doubt of ADR 0063 are never
  set aside by this practice, whatever their age. Such a question to the agent above is a
  real question, though it was read at the end of a turn: it stays, the row of the agent
  says that it is one and not a guess, and that it has waited too long once it is older
  than `guessed_wait_old`. Only `x`, the person's own key, sets it aside. Each has a refusal with its sentence, or is never
  seen by the function that judges.
- **Nothing is lost.** The words stay in the conversation of the agent. The wait comes
  back by itself when a later turn says it again: that is another wait, and it is old
  only after `guessed_wait_old` again. `volee waits --back <agent>` (the daemon call
  `waits.bring_back`) shows again what was set aside, by volee or by `x`; the person
  brings back any, an agent only its own. A wait that was brought back is never set
  aside by volee again. What volee remembers of a wait (set aside, brought back, said by
  the agent) names it by when it began, and stays while its agent is shown, however old
  the wait is: a mark that expired with the age of the wait would bring it back, and volee
  would set it aside again at every look. What was set aside is forgotten only once its
  agent has left the picture and the wait began more than 30 days ago; what was brought
  back and what an agent said are never forgotten that way. No window lists the waits set aside: the Journal does, under
  `waits`.
- What it changes for the mission of that agent (ADR 0065, point 10): a guess holds the
  next action of its agent, so setting it aside frees that action, as `x` does. This is
  the one effect beyond the screen, and the line of the Journal is its trace.
- Class: **on by default**.

**5.14 A finished mission is closed (`close_finished`).**
- Page: none. It is volee's own: a mission that is over stays in every list until the
  person closes it (ADR 0028), and closing is always the same gesture.
- Fact, in two looks. The first is the screen, by a pure function: every action that was
  asked or started in the mission is done, as the person's close counts them (ADR 0061),
  and at least one is; a step an agent only proposed holds nothing there, but volee never
  closes past one by itself: the Journal says that it was not started; no action is one
  its agent was stuck on (`volee done --stuck`, the practice `stuck_agent`) that nobody
  took over, whatever ended after it: it is not done until the fresh action proposed for
  it is done or the person says it is, and the close by hand names it among what is left;
  the version it prepares, when it prepares
  one, is published, which means that its tag is on `origin` and says nothing of what
  the release workflow did after; no agent of it works, asks, holds a permission, seems to wait (a
  guess counts here: closing would answer it for the person), was interrupted, has a
  message on its way or a report on its agents it did not read; it was not given a
  coordinator that nobody sees yet (ADR 0084), which also counts as a change of it (one that
  came and is gone keeps it open too, and the person is told how to take it back); and nothing changed in it for `close_after`, counted from the last
  change of anything: an action, the state of an agent, a message of the person. The
  second is the plan of the close itself, with its proofs (ADRs 0006 and 0035), read by
  the close right before it acts (ADR 0083).
- Lever: the person's own close, and no other path. The daemon runs its own program,
  `volee mission close <name> --finished`, as a child of its own: the same plan, the same
  refusal, the same daemon calls (`worktrees.tidy`, `records.close_mission`). The session
  variable of an agent is taken out of its environment.
- `--finished` is "entirely over, or nothing at all". It refuses, and then no agent is
  stopped and no worktree is removed, as soon as the plan would keep a worktree (work not
  proven in its base, a change that is not committed, files git ignores: a build is one,
  and only the person removes one, ADR 0053), leave an agent it cannot place or stop,
  close past an action that is not done or an opinion not given, close past a coordinator
  that seems frozen, or leave a program in a terminal. The options that give a consent
  (`--remove`, `--frozen`, `--undone`) cannot be given with it. Each refusal is a sentence.
- The setting decides. `never`: nothing. `propose`: an advice, once the mission looks
  finished; its yes runs that close, which stops the agents of the mission that rest, as
  the close by hand does: the yes is the confirmation ADR 0020 asks for. When the close
  would refuse, the advice says why and offers nothing to do. `look_after`, set apart by
  its name: after `close_after` the close is run, and the Journal says what was removed,
  that the mission is in History (ADR 0082), who was stopped and what finds each
  conversation again (the agent, its session, its folder), and how to stop this. A
  refusal is written once in the Journal, also across a restart of volee, as something
  that was not done, and nothing changes. The close is asked again every `close_after`
  for the first 12 times, then every 36 `close_after` (6 hours by default), and at once
  when the mission moves. A general position never closes: under it, the close is
  proposed.
- A wait that volee set aside by itself (5.13) is not one the person looked at. While an
  agent of the mission still seems to wait for that, volee does not close it by itself:
  the Journal says which agent and how to see the wait again (`volee waits --back`). A
  wait the person set aside, brought back or answered holds nothing, and neither does
  their own close.
- A close that only says what it would do is given up after 300 seconds. One that
  changes things is never cut: it may be between the stop of an agent and the record of
  the mission. Late, it is left to end, the Journal says so, and volee asks nothing more
  of that mission while it runs.
- A mission may be in several projects, and its agents may all be gone. Its projects are
  those of every agent that was listed in it, alive or ended, and of each repository it
  has a branch in. The setting is asked for all of them and the most careful answer
  holds: never, then propose, then look after. A project set to never is undone neither
  by what is said for everything nor by its neighbour. When volee cannot name every
  project of the mission, or knows none, it never closes by itself: it proposes at most.
  This is a rule of the setting itself (`Project` in `volee-core`), where whoever asks
  must say whether it is about everything, one project, several, or one it does not
  know; "always", in the advice, is offered for the project when there is exactly one,
  and else for that mission, never for everything.
- **By itself, only agents at rest are stopped, and the person said so** (their yes of
  2026-12-29, given again through the question of the worker that built this; ADR 0020
  is amended). Only where the person set `close_finished` apart to `look_after`, never by
  default. The close stops an agent only when it is of that mission and of no other, is
  not a lead, rests, runs nothing, has no prompt scheduled, no question, no wait (a guess
  counts), no interruption and no message it did not read. One agent that does not fit,
  and the whole close is refused: nobody is stopped. The means are those of the person's
  close: `claude stop` or `SIGTERM`, never `claude rm`, never a force option; its
  conversation stays, and the Journal says how to take it up again. The proofs are read
  again by the close right before it stops anybody. `--remove` is never given. One
  constant of the daemon turns this off; the close is then run with `--stop-nobody`, and
  a mission one of whose agents is still there stays open.
- In any doubt nothing is stopped or removed: the Journal says why, once, and the
  mission stays in the lists as finished, the person's to close (`space a c`). An advice
  cannot be shown there today: advice is said only under `propose`.
- What the daemon cannot know: whether the person has that mission open in an interface,
  or reads one of its agents. `close_after` is the only guard, and a message to one of
  its agents starts it again.
- A late refusal is possible: between the plan and the act, a worktree may be judged
  again and kept. The close then says what it kept, as it does for the person, and the
  Journal has it.
- A neighbouring case is only ever proposed, never done alone (decided, not built yet): a
  mission whose work is delivered and pushed but waits for another version to be merged.
  volee proposes to close it as soon as it ends, and that close keeps its branch and its
  folder.
- Class: **advised**.

**5.12 Two settings for the agents volee starts (proposed, not decided).**

Both are documented settings of Claude Code, both would be passed only to the agents
volee starts, in the settings volee already gives them, never written in the person's
own files, and each is a choice of the person, off until they choose. Neither is decided
by this record: they are named so that the trial can try them.

- **A lower auto-compact window.** `autoCompactWindow`: "Set how full the context window
  gets before Claude Code compacts automatically", a "number of tokens, at least
  `100000`" (<https://code.claude.com/docs/en/settings-reference>), with `--autocompact`
  for one session and `CLAUDE_CODE_AUTO_COMPACT_WINDOW` over both. It keeps every
  request smaller without replacing anybody. Its price is known: each compaction writes
  the kept context again, and a smaller window compacts more often; what the summary
  loses is in no figure.
- **The five-minute cache for subagents.** `subagentPromptCacheTtl`, `"5m"` or `"1h"`:
  it "applies to subagents, workflows, and Claude Code's own background and helper
  requests, such as compaction and session titles" (same page). Five minutes is
  already their default; the one-hour write, which "the API bills ... at a higher rate",
  reaches them only where the person's setup asks for one hour on every request
  (`ENABLE_PROMPT_CACHING_1H`). There, in the second count, 5,290 of 5,318 gaps between
  two requests of a subagent were under five minutes: the longer lifetime was paid and
  not used. The main conversation keeps its own lifetime.
- Class: neither forced nor on by default. **Advised**, once, with the measure that
  stands behind it, and only where the fact is read: the window in force for the first,
  one-hour writes in a subagent's transcript for the second.

**5.15 An agent that is stuck (`stuck_agent`).**
- Page: "If you've corrected Claude more than twice on the same issue in one session, the
  context is cluttered with failed approaches", and a fresh session "almost always
  outperforms a long session with accumulated corrections"
  (<https://code.claude.com/docs/en/best-practices>).
- Fact: the agent says it, and nothing else does. The brief of a worker tells it, at
  every position of the setting, to stop after two failed tries on the same problem and
  to say `volee done --stuck "<what you tried, what you saw>"`. Its last words are never
  read for this (ADR 0065), and volee counts no tries. Only the agent that does the action
  says it of that action; its words are kept with the action, six lines at most, and the
  answer says when they were cut.
- What it changes: the action is marked stuck, not done, where an action is shown, and
  the report to the agent above says so and carries the lines. While it is the last thing
  that came of a mission, the line of that mission says stuck, in one word and with a
  colour the states already have: it is neither finished, nor counted as finished work,
  nor ready to merge, nor closed as a finished mission.
- Lever: a proposed action (ADR 0061) added to the mission, whose words are the action
  that was not done and the lines of the agent, each with who wrote it. It is marked for a
  fresh agent: none that was already in the mission takes it. It starts as any proposed
  action, when the person or the lead above starts it, and the client then launches the
  new worker (ADR 0015 is unchanged). The daemon starts nobody, and the agent that was
  stuck is never stopped: it is free for another action. Any other new agent of a mission
  has the one it takes over from released first, so that it works in the worktree of the
  mission; this one does not, and gets a worktree of its own.
- The setting decides. `never`: the action is marked, and nothing is proposed. `propose`:
  an advice of section 4, said when that agent rests, whose yes adds the proposed action.
  That advice is read from the mark on the action, at each look: a daemon that starts
  again offers it again, it goes without a word once a fresh agent was proposed for that
  action or its mission is closed, and it is shown when the agent that was stuck left the
  picture (an agent the person ended rests for good).
  `look_after`, set apart by its name: the proposed action is added without the advice,
  and the Journal says it with how to undo it (drop that action). A general `look_after`
  proposes, as for every advised practice.
- Class: **advised**.

**5.16 The machine agents share (`share_machine`).**
- Page: none. It is volee's own, and it was measured before anything was promised, on
  one machine of ten cores and 64 GB while two whole test runs of this repository ran.
  The processors were full (2 % idle). Memory was not a limit (13 GB unused, no swap).
  The load average said 57 to 71 while one plain computation took 1.0 to 2.3 times its
  time alone, and eight at once 2.9 times: a load average says little there, and volee
  reads none. A whole run alone kept 9.6 of the 10 cores busy for its 402 seconds, and
  100 of its 4,013 tests made 56 % of that. So two runs cannot both go at full speed, and
  queueing them gains nothing on the total: it only changes who ends first. Whether a
  run among others really takes longer than alone was not settled: no whole run was
  launched to compare, and an earlier count on the same machine found about the same
  time alone and among others. The disk is the resource whose end stops everybody:
  several builds of 30 to 60 GB filled it once.
- Fact: the whole test runs the hooks of the agents volee knows say are running now, in
  any repository: a command an agent waits for (`PreToolUse` of `Bash` with no end yet)
  whose line launches every test, by the fixed table of launchers volee already has, a
  pipe or a redirection after it included. It is a floor, and is always written "at
  least N": a wrapper (`just check`), a command in the background, another terminal and
  a session without volee's hooks are not counted. The free disk is the fact of ADR 0053.
- What is shown to everybody, in no class: from two runs, the top line says "at least N
  whole test runs at once" and for how long. One agent alone sees nothing new.
- Lever: only what is volee's own, the moment the daemon gives the next action of a
  mission to an agent that rests (ADR 0061). While the runs seen are `heavy_at_once` or
  more, that action stays where it is. The agent rests with its turn ended, so nothing is
  lost and a message still reaches it. The top line and the panel of that mission say
  what waits, why, since when and until when; `U` lets it go (the daemon call
  `share.let_go`, the person's only); the Journal says the hold and its end.
- A hold ends by itself: when the runs are fewer than the value, when they cannot be
  counted, when the daemon starts again (a hold lives in memory, and no store keeps
  it), when the setting no longer asks for it, and after `hold_max` whatever runs. An
  action that went on is not held a second time. All of it is judged where a hold is
  read, by the daemon as it gives the next action and each time it builds what the
  interfaces show, not by the round that writes the Journal, which may come minutes
  later: the Journal line can be late, the action and the top line are not.
- A run whose end volee never saw (a call cut short, a hook lost while the daemon was
  down) stays counted. No value says how long the tests of a project may take, so none
  is given to forget a run. What is bounded is its cost: a mission one action of which
  waited to `hold_max` is not held again until the runs seen go under the value or can
  no longer be counted. Such a run costs a mission one wait, not one for each action;
  the top line still counts it, and says since when.
- Never touched: an action the person started themselves, an agent that waits for the
  person, a question or a permission (the hold only ever applies to an action that would
  go to an agent that rests, ADR 0065), and any command. A held action is not said
  stuck, failed or missed: it is a next action, as before.
- Who goes first, the person's choice (`share.first` in `config.lua`): `nobody`, the
  default, lets every held action go on together when a run ends; `by_hand` lets none go
  by itself before `hold_max`, and the person says who with `U`; `nearest` lets the
  mission with the fewest actions left go first, then one more a minute. "Nearest to
  the end" is a rule of thumb, counted in actions, not a measure of what is left.
  `share.at_once` and `share.first` are read again whenever the file changes, as the
  position is: no restart of the daemon.
- The setting decides. `never`: nothing is held or advised. `propose`: when a mission
  starts its next action among that many runs, an advice whose yes holds the next
  actions of that mission while the runs are that many: that yes ends with them, when
  they are fewer or can no longer be counted. `look_after`, set apart by its
  name: the hold, as above. A general position never holds: under it, it is proposed.
  The setting is asked for the projects the mission holds, as its close reads them
  (5.14): among several the most careful holds, and where one is not known nothing is
  held by itself, it is proposed at most. "Always" on the advice is for the project when
  there is exactly one and it is sure, else for the mission, never for everything.
- The brief of a worker says, at every position: test only what you touch as you work,
  and run all the tests once, when all is committed. It treats the cause, since the
  whole runs are where the wait is.
- **No hook is held and no command is refused.** A `PreToolUse` answer that comes late
  keeps the turn of the agent open (the harm of 5.10: no message reaches it), and by the
  hooks page the call goes on at the timeout or when the daemon is gone, so the hold
  would end in a rush of commands. A refusal decides in the place of the agent, which
  may try again in a loop. And either would hold what is not volee's own.
- What is not promised: that anything goes faster. This spares the disk and sets an
  order. The minutes are in the tests themselves and in running fewer whole runs.

**5.17 The work that is left is handed over (`hand_over`).**
- Page: none of Claude Code's: it is volee's own, as missions are. The practice is that
  work which is not delivered is never left behind a mission that ends, and never moved
  without its author.
- Fact: git, and what volee stores. A mission is finished (5.14) and a worker of it, at
  rest, holds commits that its mission did not get; another open mission of the same
  repository can take them. That mission is sure by a fact (its branch already has part
  of the work that is left itself, or an action the person asked there, still open, names
  an action of the first mission as `<mission>/<number>`), or only a candidate (a word of
  the person, an action that is over or that an agent asked names it, or it is the only
  other one).
- Lever ([ADR 0085](0085-the-work-that-is-left-is-handed-over.md)): the agent becomes a
  worker of the other mission, with one action there to deliver what it holds, and reads
  that once at its next step. No commit moves: it merges the other branch into its own
  and delivers with `volee deliver`. Nobody is woken, stopped or started, nothing is
  deleted, and `volee mission handover <agent> --back` takes it back.
  In 0.32.0 it is only by the command: volee neither advises nor does a hand over by
  itself, whatever is chosen, and `volee mission handover`, its `--dry-run` and
  `--back` work as written ([ADR 0085](0085-the-work-that-is-left-is-handed-over.md),
  "Only by the command, in 0.32.0").
- The setting decides, and its three positions are the three choices: `never` keeps the
  mission open with that work; `propose` asks, with an advice of section 4 that names
  the agent, the commits, the mission and why that one; `look_after`, set apart by its
  name, hands over by itself only the clean case (one sure mission, everything committed
  and pushed, a merge that conflicts nowhere) and writes any other in the Journal with
  the reason and the command. A general `look_after` proposes. In the version that
  brings it, `look_after` set apart proposes too (ADR 0085, "Only on a yes, for now"):
  the trial where the agent delivers by itself passed once in three.
- Class: **advised**.

### 6. What is left to Claude Code, and what only volee sees

Claude Code already advises inside one session, with a key to apply it: `/usage` lists
what costs most (trim an instruction file, "Compact before you step away", "Switch from
max to high effort"), `/doctor` and `/skill-doctor` list unused tools and skills, an idle session
compacts by itself, a session stopped by the quota goes on by itself, and a resume states
its price before it happens. volee repeats none of it for the inside of one session, and
points to `/usage` when that is the right place.

What one session cannot see is volee's: who wakes whom, and what that wake weighs; how
many agents work at once on one quota; the same file in two worktrees; the same
instructions paid by every agent; whether the next action goes to an agent that is free or
to a fresh one; the briefs volee itself adds; and every session nobody is looking at.

### 7. What depends on Claude Code

| Practice | Rule holds for any agent program | The measure today |
| --- | --- | --- |
| 5.1 heavy session | yes | Claude Code only (transcript, hooks) |
| 5.2 model by task | yes, with each program's names | volee's own |
| 5.3 quiet reports | yes | the rule is volee's; the price needs 5.1 |
| 5.4 check in brief, and its proof | yes | volee's own, an exit code from the hooks of Claude Code, and git |
| 5.5 number of agents | yes | volee's own |
| 5.6 same file | yes | git everywhere; hooks for Claude Code |
| 5.7 short instructions | yes | hook for Claude Code; file names elsewhere (ADR 0023) |
| 5.8 right window | no | Claude Code only |
| 5.9 quota stops | no | Claude Code and its plans only |
| 5.10 a command that only waits | yes | hooks for Claude Code; nothing elsewhere yet |
| 5.11 a coordinator when needed | yes | volee's own |
| 5.13 old guessed waits | yes | the guess is read from hooks of Claude Code (ADR 0065) |
| 5.14 a finished mission is closed | yes | volee's own, git and the forge |
| 5.12 two settings (proposed) | no | Claude Code only: its setting names |
| 5.15 an agent that is stuck | yes | volee's own: the agent says it with a command |
| 5.16 the machine agents share | yes | hooks for Claude Code (a `Bash` call with no end yet); the hold is volee's own |
| 5.17 the work that is left | yes | volee's own and git |

Each agent module (ADR 0022) says which facts it can give. A program that gives no measure
gets no advice: volee does not guess a size from a word count, nor a quota from a clock.

### 8. One agent, no mission

Somebody with one agent and no mission meets the question of section 1 once, and then:
5.1 (the heavy session, said when the agent rests), 5.7 (their instructions), 5.8 (the
right percentage), 5.9 (a stop by the quota shown for what it is), 5.10 (a command
that only waits) and 5.13 (an old guess that leaves what waits for them); 5.2 and 5.4 when they start the agent from volee. Lines 5.3, 5.5 and
5.6 need a second agent and are never
seen. No word of this decision supposes a lead, a mission, a release or work in parallel,
and with `never` volee is a viewer that shows right numbers.

### Named values

Filled from study c, which measured the transcripts of one repository: 183 main sessions
and 432 subagents, 44,623 requests, one person, mostly one model, an auto-compact window
of 367k, every cache write a one-hour write. Each value is a measured price put into a
formula and set against a measured distribution. **None was checked by doing the thing.**
The names are provisional, and every value is a default the person can change.

One ratio carries most of them: what writing a token to the cache costs against reading
it, on the public price list. It was 20, 40 and 80 for the small, the middle and large,
and the largest model when the study was written. A rule counted in requests depends on
that ratio and not on the price.

**`heavy_session` is a rule, not one number.** It uses four things volee knows: the model,
the auto-compact window, whether the next action is of the same mission, and the rest
since the last answer.

| What volee reads | A session is called heavy from |
| --- | --- |
| the next action is of the same mission; ratio 40 (the current large and middle models) | 250k |
| the same; ratio 80 | 300k |
| the same; ratio 20 | 200k |
| the next action is unrelated to the last (another mission, or none) | 150k (200k at ratio 80) |
| the cache is cold: the rest since the last answer is past its lifetime | any size above 120k |
| the auto-compact window is not the one measured | the same as a share: two thirds of the window (four fifths at ratio 80) |

A second count that includes the rests of a day finds lower sizes (5.1): about 110K to
150K over a day with three cold wakes, about 180K to 245K for one run with no rest ahead,
about 110K at once at a cold wake. The table above is kept as it is, one value read from
one place, so that a trial can prove it wrong; the two counts agree on heavy and cold,
and the trials decide the rest.

How solid: medium, in the study's words. The prices and the formula are firm; the value
moves from 150k to 300k with what must be read again, "which nothing measures
beforehand". It rests on 129 to 169 sessions for the requests a session still makes once
it reaches a size, 67 and 94 starts of a session, and 498 compactions. The threshold is
the size at which a fresh start costs less for three sessions out of four. It says when
the fresh start is cheaper in tokens, never whether it is as good.

**`wake_worth` is the state of the cache, not a size.** A report that asks nothing never
wakes a parent whose cache is cold, at any size above 120k: the first request of a cold
wake cost 28 times that of a warm one (234 cold wakes against 5,018 warm ones; 40 and 80
by the price list). How solid: firm for cold against warm. When the cache is warm the
figures give no threshold of size: the price of a wake rises in a straight line with the
context. So a warm parent is not spared for its size; its reports are only grouped.

A cache that could not be read is taken as cold only under a conversation of 120k
tokens or more; under a lighter one, or when the size is unknown too, there is no fact
and the report leaves as in 0.31.

**`report_group_window`: 5 minutes.** Replayed on 5,252 wakes, a hold of 5 minutes merges
52 % of them, 10 minutes adds 10 %, and 2 minutes merges 36 % for somebody who wants less
delay. How solid: medium. The curve is firm; what it saves is not, because the transcripts
do not say which messages could wait, and what a delay costs the work is not in them.

**`report_hold_max` is not a duration.** A held report leaves at the latest before its
parent has rested 55 minutes, when its cache was warm as the report arrived: past the
lifetime the wake is the cold one. How solid: firm for the 55 minutes (37,000 requests:
0.7 % written again up to 55 minutes of rest, 78 % at 60 to 65, all of them after). For a
parent that is already cold the figures give no bound: the price no longer grows with the
wait, so the report rides on its next turn.

**The lifetime must be read, not assumed.** Every "55 minutes" here, and the cold line of
`heavy_session`, come from a cache that lives one hour. Where it lives five minutes (an
API key, a cloud provider, usage credits past a plan's limit:
<https://code.claude.com/docs/en/prompt-caching>), each becomes 4 minutes:
grouping over 5 minutes would then make every wake a cold
one, so the window shrinks under the lifetime too. volee reads the lifetime from what
Claude Code states (`prompt_cache` of the status line, `cache_ttl` and
`prompt_cache_likely_expired` of the hooks that carry them, the kind of the cache writes
in the transcript). When it cannot, it holds nothing and calls nothing cold.

**Four values the figures do not give.**

| Name | What the figures say | Where the default comes from |
| --- | --- | --- |
| `agents_at_once` | no cliff: the price per agent and per hour rises up to 4 or 5 agents at once and stays flat after (887 slots of 10 minutes) | the pages' "3-5" (neither contradicted nor confirmed), then the person's choice; no value is claimed as measured |
| `brief_max_lines` | none in lines: usage counts tokens and cannot split the start of a session into its files. Only the price of a line that every request carries | the pages' 200 lines for a file of the person; for volee's own briefs, a count of them as they are |
| `quota_near` | none: no transcript carries a quota | the `rate_limits` of a status line (5.9), and the person's choice of a share; without that number, no advice |
| `advice_gap` | none as a duration. Most turns start above the sizes of `heavy_session`, so an advice tied to size and repeated on a clock would be true at most rests of most agents | not a clock: an advice is tied to an event, said once per agent and per crossing of a threshold, and again only after a compaction and a new crossing |

**`guessed_wait_old`** (5.13): 24 hours. Not measured: it is the value the person who
asked for it gave for themselves, a constant in the code today, and a default that is to
become the person's own.

**`close_after`** (5.14): 10 minutes without a change in the mission. Not measured: a
constant in the code today, and a default that is to become the person's own. A trial
may lower it, never under 10 seconds: no mission is closed the moment it ends.

**`heavy_at_once`** (5.16): 2 whole test runs seen at once. Not a threshold found in
figures: one run alone already fills the processors of the machine it was measured on,
so 2 is the first number at which something is shared. It is the person's
(`share.at_once`; 0 holds nothing).

**`hold_max`** (5.16): 15 minutes, a constant. Not measured: about twice a whole run of
this repository, so that a hold never outlasts the run it waits for by much. A trial
lowers it through the environment of the daemon, and nothing raises it.

**`wait_too_long`** (5.10): study c did not measure it. The default is the person's
choice, and the first trial says where a build stops looking like a wait.

## Consequences

- Somebody who presses Enter at the first start has reports that wake less, a model chosen
  per task, a count of agents the daemon keeps, and a Journal that says each time what was
  done and how to undo it. Somebody who chooses `never` has none of it and loses nothing
  they had.
- volee needs facts it does not read today: the `PostCompact` and `InstructionsLoaded`
  hooks are to be registered, and the `SessionStart`, `Stop` and `PreCompact` inputs it
  already receives are to be read. A connection written before has sixteen events and not
  eighteen: until `volee agents setup` is run again, such a session says its compactions
  by `SessionStart` alone and loads its instructions unseen.
- Reusing a free agent for the next action stops being the only way. The fresh agent is an
  advice, so a mission keeps one agent unless the person says yes.
- A held report is a new way to be late. It is shown, bounded, and one key sends it.
- The Journal grows by one line per act. That is the price of "done, and told".
- Some advice will not exist on some machines: no quota number without a status line that
  reports it, no measure for another agent program. That is accepted over a guess.
- Nothing here may be claimed as a gain before it is measured, before and after.
- The order of the code. First what is a fact and can only be right or wrong: the right
  window for the percentage (5.8), since every other size is read against it. With it,
  "an unrelated action goes to a fresh worker" (5.1), which needs no new measure and
  stops the growth where it starts, and the sentence in every brief about waiting
  (5.10). Then the notice of 5.10 and the hooks that are not read yet. Then the held
  reports (5.3), which need the sizes of 5.1. The fresh lead (ADR 0080) comes last.
- This record is accepted with its thresholds as defaults. Only a trial can confirm, since no threshold was checked
  by doing the thing: that a fresh agent at `heavy_session` does the next action as
  well, and what it must read again; that a report held 5 minutes leaves no worker
  waiting for an answer it needed; that the lifetime of the cache can be read on every
  kind of account, and that a subagent's is what the page says; that a mission of one
  worker under the lead goes as well as under a coordinator; that the quota weighs a
  cache write against a read as the price list does, on which every ratio here rests;
  and where `wait_too_long` and `agents_at_once` should sit.
- Open, to be settled by a trial and not by this text: whether a real account gets
  `rate_limits` in a session with no terminal, as a made-up one did (5.9); whether the
  hook answers at a compaction reach the agent with volee's hooks as installed; what
  `crossSessionInbound` set to `hold` does to a wake by volee.

## Alternatives considered

- **One setting per practice, asked one by one.** Eleven questions at the first start is a
  way of working imposed by a form. One question, with an exception per practice for who
  looks for it.
- **A new person starts on `propose` or `never`, never on `look_after`.** It was the first
  line of the notes. It lost because a practice nobody turns on protects nobody, and
  because what `look_after` does is bounded by section 2 and undone from the Journal. It
  is the choice most worth a second look.
- **Force good practice.** The enforced set must stay small, by the pages' own word, and a
  public tool cannot decide that three agents are enough for everybody.
- **Only advise, do nothing.** Then the person does by hand, every day, what they already
  said yes to.
- **Let a model judge when to advise.** It costs what the advice is meant to save, and it
  cannot be checked. A comparison with a named value can.
- **Ask for a compaction by typing `/compact` into the session.** ADR 0015 forbids it, and
  no documented way exists from outside.
- **Rest the advice on telemetry.** "OpenTelemetry export to your backend is opt-in and
  requires explicit configuration"
  (<https://code.claude.com/docs/en/monitoring-usage>): it needs a collector the person
  did not ask for.
- **Put a command of volee in every status line.** It is where Claude Code states the
  quota and the cache, and there is one such setting per session, which is the person's.
  It may come for the agents volee starts only (5.9).
