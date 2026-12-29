# 0079. volee looks after good practice, and has no opinion on how somebody works

- Status: Proposed. Builds on [0015](0015-launching-and-proposing.md) (volee types
  nothing into a session), [0066](0066-settings-volee-writes.md) (the person's choices go
  in a file volee writes) and [0070](0070-agents-share-the-work.md) (agents share the
  work), and gives [0006](0006-delivery-evidence.md) and
  [0036](0036-the-lead-merges-and-tidies-on-request.md) a place in a wider rule.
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
  three positions in plain words, one example for each, and the first one preselected. It
  is never asked again; it is changed in the settings window.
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
- Class: the fresh agent is **advised**. The two hook answers are **on by default**.
- Not said when Claude Code is about to do it: an idle session on the one-hour cache
  compacts by itself.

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
- Class: **on by default**. Off, reports leave as they do in 0.31.

**5.4 A check that passes or fails, in each brief (`check_in_brief`).**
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
- Page: "On `auto` at 400K, compaction runs at about 367K tokens."
  (<https://code.claude.com/docs/en/model-config>)
- Fact: `context_window.context_window_size` in the hook input, and the auto-compact
  window of the settings in force. The percentage is of the auto-compact window when
  auto-compact is on.
- Lever: none is needed, it is a display. When the window is not known, the card shows
  tokens and no percentage.
- Class: none. It is a fact, shown to everybody.

**5.9 Quota stops (`quota_stop`).**
- Page: "After a claude.ai usage limit stops your session, wait in the open session and
  continue the task automatically after the reset"
  (<https://code.claude.com/docs/en/settings-reference>, `autoContinueAtUsageLimit`).
- Fact: `StopFailure` with the error `rate_limit`; the `Notification` types
  `quota_auto_resume_fired`, `quota_auto_resume_stale` and `quota_auto_resume_disabled`.
  Where a status line reports it, `rate_limits.five_hour.used_percentage`,
  `rate_limits.seven_day.used_percentage` and their `resets_at`.
- Lever: volee's own display and wake rule. Such an agent is shown as waiting for the
  quota, not as failed, and its parent is not woken to be told that there is no quota.
- Class: the display is a fact. Holding the report is **on by default**. "The quota is
  near, and N agents work" (`quota_near`, from study c) is **advised**, and exists only
  where the percentage is known.

**5.10 A command that only waits (`long_wait`).**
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
| 5.4 check in brief | yes | volee's own, and an exit code |
| 5.5 number of agents | yes | volee's own |
| 5.6 same file | yes | git everywhere; hooks for Claude Code |
| 5.7 short instructions | yes | hook for Claude Code; file names elsewhere (ADR 0023) |
| 5.8 right window | no | Claude Code only |
| 5.9 quota stops | no | Claude Code and its plans only |
| 5.10 a command that only waits | yes | hooks for Claude Code; nothing elsewhere yet |

Each agent module (ADR 0022) says which facts it can give. A program that gives no measure
gets no advice: volee does not guess a size from a word count, nor a quota from a clock.

### 8. One agent, no mission

Somebody with one agent and no mission meets the question of section 1 once, and then:
5.1 (the heavy session, said when the agent rests), 5.7 (their instructions), 5.8 (the
right percentage), 5.9 (a stop by the quota shown for what it is) and 5.10 (a command
that only waits); 5.2 and 5.4 when they start the agent from volee. Lines 5.3, 5.5 and
5.6 need a second agent and are never
seen. No word of this decision supposes a lead, a mission, a release or work in parallel,
and with `never` volee is a viewer that shows right numbers.

### Named values

All from study c. The names are provisional.

| Name | What it bounds |
| --- | --- |
| `heavy_session` | the size, or the share of the auto-compact window, from which a session is called heavy |
| `wake_worth` | the size of a parent and the state of its cache from which a report that asks nothing is held |
| `report_group_window` | how long reports for one parent are gathered |
| `report_hold_max` | the longest a held report waits |
| `agents_at_once` | the count beyond which a launch asks |
| `brief_max_lines` | the length a brief of volee must not pass, and the length from which a person's file is advised on |
| `quota_near` | the share of a quota window from which the number of agents is advised on |
| `advice_gap` | the least time between two pieces of advice |
| `wait_too_long` | how long a command that only waits may run before the notice |

## Consequences

- Somebody who presses Enter at the first start has reports that wake less, a model chosen
  per task, a count of agents the daemon keeps, and a Journal that says each time what was
  done and how to undo it. Somebody who chooses `never` has none of it and loses nothing
  they had.
- volee needs facts it does not read today: the `PostCompact` and `InstructionsLoaded`
  hooks are to be registered, and the `SessionStart`, `Stop` and `PreCompact` inputs it
  already receives are to be read.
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
- Open, to be settled by a trial and not by this text: whether a status line runs in a
  session with no terminal; whether the hook answers at a compaction reach the agent with
  volee's hooks as installed; what `crossSessionInbound` set to `hold` does to a wake by
  volee.

## Alternatives considered

- **One setting per practice, asked one by one.** Ten questions at the first start is a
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
  It may come for the agents volee starts, after the trial named above.
