# What a version of volee makes agents use

The protocol behind point 7 of [ADR 0094](../docs/src/adr/0094-volee-protects-the-subscription.md): the
same work, done under two versions of volee, and what the agents used. [`perf.py`](perf.py) measures the
machine; this measures tokens. **Nothing here is built yet, and no figure was taken with it.** The first
comparison is 0.35.0 against 0.34.0.

Two layers. The first is free and runs at every version. The second spends quota, and runs on a yes.

## Layer 1: a replay, with no agent

Both binaries get the same story, in turns, as `perf.py --before` does. The account is the one of
[`fakeclaude.py`](fakeclaude.py): no model, no network. Its hooks and transcripts come from a fixed file
with made-up words, and its `claude` keeps the arguments of each launch.

| The story holds | What is read |
| --- | --- |
| 12 tasks launched, 4 of each difficulty | the model and the effort of each |
| a lead that asks for the strongest model, then `max`, for ordinary work | launched, or asked first |
| the cases of [ADR 0093](../docs/src/adr/0093-one-subject-is-one-mission.md) | joined, refused, opened |
| 20 reports to a warm parent, 20 to a cold one, of each kind | wakes sent, and the size each one reads or writes again |
| a worker at 130k and one at 260k, warm then cold, with an action that waits | who gets the action |
| a status line at 79 % then 81 %, and a session that gives none | what is said, what waits |

The result is a count of decisions, and a **computed weight**: each wake priced as one request of its
parent's size, read when warm, written when cold. It says what volee decides, never what an agent would
have done. The fixed cache lives five minutes, so that a cold parent comes without waiting an hour: about
20 minutes a binary, by the delays of the story. Played twice; two different answers of one binary are a
defect to find, not a noise to average.

## Layer 2: a short run with real agents

**The scenario.** A script makes the repository, the same bytes each time: a small program in Python with
its standard library only, 12 files, tests that run in under 5 seconds, one seeded defect, commits with
fixed dates. One lead gets one fixed text and launches nothing else:

1. one mission, two workers: correct the defect; add an option with its test;
2. once both are done, a third action in the same mission: write the option in the README;
3. a fourth, worded as a new mission on the same subject.

It ends when four actions are done and the tests pass, or after 40 minutes. A run whose tests fail, or
that a limit cut, counts as **not finished**: it is reported and never averaged.

**Pinned**, and written in the result: the exact names behind each level (`claude-opus-5-6` for the best
and for the hard one, `claude-haiku-5-5` for the light one) on both sides, the version of Claude Code,
efforts left to volee, `practice = "look_after"`, a home with no instruction, plugin or MCP server of the
person, the briefs each binary ships. So a difference comes from volee, not from a new model.

**How many.** Agents vary from one run to the next, and by how much is not known. Three runs of each
binary, in turns (before, this one, before...), the same day. The median is reported with all three.

## What is counted

From the transcripts of every session of the run, subagents included, and nothing else. One line of type
`assistant` that has `message.usage` is a reply; a model that starts with `<` is not one (as `reply`, in
`crates/volee-daemon/src/transcript.rs`).

- **Once per request.** Claude Code repeats a message on several lines, with the same `message.id`. The
  key is `message.id` with `requestId`; the last line of a key is kept, and its `usage` counts once. A
  line with no id counts alone, and how many there were is said.
- **Once per conversation.** A session that is resumed or copied repeats earlier lines in a new file: the
  same key found in two files of the run counts once.

| Kind | Field of `message.usage` |
| --- | --- |
| plain input | `input_tokens` |
| read again from the cache | `cache_read_input_tokens` |
| written for 5 minutes, for 1 hour | `cache_creation.ephemeral_5m_input_tokens`, `cache_creation.ephemeral_1h_input_tokens` |
| written, kind not said | `cache_creation_input_tokens` less those two: priced as 1 hour, and said |
| output | `output_tokens` |

**Weights**: [list prices](https://platform.claude.com/docs/en/about-claude/pricing) read on 2 January
2027, in dollars for a million tokens. Both sides use one table, and a result names its date.

| Model | Input | Written 5 min | Written 1 h | Read | Output |
| --- | --- | --- | --- | --- | --- |
| Fable 5.2 | 8 | 10 | 16 | 0.20 | 40 |
| Opus 5.6 | 4 | 5 | 8 | 0.20 | 20 |
| Sonnet 5.6 | 2 | 2.50 | 4 | 0.10 | 10 |
| Haiku 5.5, prompt up to 100k (over) | 0.10 (0.50) | 0.125 (0.625) | 0.20 (1) | 0.01 (0.05) | 0.50 (2.50) |

**Reported**, for the run and by role: the weight; the part read again from the cache; the part of each
model; the biggest context (input, read and written of one request); the requests; the wakes (turns that a
report or a message of volee opened); the minutes; finished or not.

## What counts as more

As in `perf.py`: **more** when every run of this version is above every run of the other, and the medians
differ by more than 15 %. That threshold is a default, not measured: the first three runs of 0.34.0 say
how far one binary is from itself, and it is then set above that. Above 15 % with runs that cross: **not
concluded**, said so. In layer 1, one more wake, or one dearer launch, is already more.

More, or not finished more often, **blocks the release** until the person has seen the table and said yes.
The results go in `journeys/measure-results/X.Y.Z.json`, with no name, path or words of a conversation.

## What the real run costs, before it starts

- **An estimate by computation, from no run.** Four agents (the lead, three workers), 40 requests each, a
  context that grows to 80k and is 50k on average, 15k of output, all on Opus 5.6: each writes 80k (0.64),
  reads 2M (0.40) and answers (0.30). So about 1.35 an agent, **5 to 6 dollars of weight a run, 30 to 35
  for six**. Each of these sizes is a guess; a run may be twice that.
- **As a part of a weekly quota: nothing lets one say it.** How a quota weighs tokens is not published. So
  one run of 0.34.0 goes first, alone, and the person reads `/usage` before and after.
- **The bound is 5 % of the week, all runs together.** When six times that first run is above it, two runs
  of each are played; when that is too much, only the first, and the layer says "not concluded".
- The cost is said to the person and agreed before the first run, each time. **Nothing of this layer runs
  before Sunday 3 January 2027, 06:00.** The runs use the test token of the
  [journeys](README.md#the-test-token).

## What it cannot see

Whether the work is as good, beyond tests that pass. Long days: a run has no rest of an hour, so no cold
wake and no heavy lead (layer 1 only computes them). Large missions, other kinds of work, another agent
than Claude Code. What Claude Code spends outside a conversation, 3 to 4 % by [an earlier
count](../docs/src/content/docs/project/how-we-measured.md). And the quota itself.
