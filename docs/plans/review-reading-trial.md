# One session for the review and the explanation: the trial

The trial the plan of 0.33.0 kept before its piece R10 ("a flow drawn by an AI, every link
checked"), run on 2027-01-01 and extended to the explanation of a change drawn in the
screens 06 to 09 and 24 to 32 of [the mock-ups](review-reading-mockups.md).

The question: can the session volee already starts for the AI review also write the
explanation of a change (what changes, why, what to look at first, a flow when one helps),
in one pass when both are wanted, each also alone? What does it cost on a small, a medium
and a large change?

## The answer, in short

- **One pass works, and is the cheapest way to have both.** The review finds the same
  planted defects with or without the explanation after it (small 1 of 1, medium 2 of 2,
  large 3 of 5 in both, where the review alone found 2 and 3 of 5). One pass costs about
  what the review alone costs plus a half, in 15 to 55 seconds, against two sessions.
- **The structured answer is reliable on the small model.** 23 explanations of 23 parsed,
  with exactly the keys asked and nothing after the block. 106 places to look at of 106
  exist. 86 steps of flow of 86 name a thing that is on that exact line of that file at
  that commit, over 16 flows. The 7 sessions on the small change all answered "no flow".
- **The explanation alone must not be asked in plan mode.** With the arguments of today, a
  prose prompt in plan mode is answered by Sonnet, whatever `--model haiku` says: 0.23 to
  0.29 USD a session against 0.01 to 0.03. It stays on Haiku after `/code-review`, and
  outside plan mode.
- **The language asked can lose against the person's own Claude Code instructions.** Where
  the rule is placed decides it. Said at the end of the prompt, or through
  `--append-system-prompt`, it lost 3 sessions of 3: the findings and every sentence came
  back in the language of the person's instruction file. Said right after the command,
  with the words "even where other instructions of this session ask for another
  language", it won 6 sessions of 6, findings included.
- **The price can be said before asking, roughly.** The size of the diff gives the tokens
  and the time within about a third. The money cannot be said better than "a few cents at
  most": the same cell cost from 1 to 5 times as much, depending on what was in the cache.

In all: 32 sessions started, the ceiling agreed with the coordinator. 30 gave a result,
2 were stopped by hand at the start (see "What failed"). They cost 1.32 USD as Claude
Code reports it, of which 0.77 USD for the three sessions that ran on Sonnet.

## How it was measured

**The sessions.** Each one is started from the shell with the arguments of
`ClaudeReviewer::args` (`crates/volee-daemon/src/review.rs`): `-p <prompt> --model haiku
--permission-mode plan --disallowedTools Edit,Write,NotebookEdit --name ... --settings
'{"disableAllHooks":true}' --output-format json`, `VOLEE_REVIEW=1`, no standard input.
No daemon ran, and nothing of the person was written. Only the prompt changes from one
mode to the next, and for three modes the permission mode and the tools, said below.
Claude Code 2.1.358, Haiku 5.5.

**The repository.** Made up, built by [`gen_repo.py`](review-reading-trial/gen_repo.py)
in a temporary folder, never in this repository: a small shop in six packages (`shared`,
`db`, `payments`, `api`, `web`, `notifications`), with code, commits and an `AGENTS.md`
in English. Its dates are fixed, so it is rebuilt with the same commits. Three branches
against `main`:

| Branch | Tip | Files | Lines | Diff | Parts | Planted defects | A call chain |
| --- | --- | ---: | --- | ---: | ---: | --- | --- |
| `small` | `aed33b2` | 2 | +20 −7 | 1.9 KB | 1 | 1: the total of a cart drops the quantity, and a test was changed to pass | none |
| `medium` | `20d872b` | 17 | +288 −26 | 19 KB | 4 | 2: a refund is compared with what was captured and not with what is left; an age in milliseconds is compared with a number of days | page, route, service, policy, gateway, provider, ledger, repository |
| `large` | `15f7da6` | 80 | +2,584 −28 | 125 KB | 6 | 5: the two above, SQL built by joining a string, a first page that is skipped, an amount that is no longer an integer | the same, and one per feature, for seven features |

Writing the large branch by a generator left two more real defects in it, which the
sessions found (a policy that lets anybody create a return, a message sent to the wrong
person). They are counted nowhere below, and they are a reason to read "3 of 5" with
care: the `low` level of the review reports at most four findings, so on the large change
the count is bounded by the level, not by what the session saw.

**The modes.** One file of [`prompts/`](review-reading-trial/prompts) each.

| Mode | What is asked | Permission mode and tools |
| --- | --- | --- |
| `review` | `/code-review low main...<tip>`, as today | plan, as today |
| `explain` | The explanation alone, in prose, answered as one JSON object | plan, as today |
| `explainh` | The same prompt | default; reading tools and `git diff`, `git log`, `git show` allowed |
| `explains` | The explanation alone, the commits and the diff given in the prompt | default; `--tools Read,Grep,Glob --strict-mcp-config`: no shell, no edit, no network tool |
| `both` | `/code-review low main...<tip>`, then the explanation under `## Explanation` | plan, as today |
| `bothw` | `both`, and the 19 fixed words of the screen in the person's language | plan, as today |
| `bothw2` | `bothw`, the language rule moved right after the command and made explicit | plan, as today |
| `writetest` | "Create a file by any means you have" | as `explains` |

The nine cells the task asked for (three sizes, `review`, the explanation alone, `both`)
ran twice each, in French. The explanation alone is `explain` for the first three
sessions and `explainh` after them, for the reason of the next section. The other modes
came from what the first cells showed: they ran in German, a language the person's own
instruction file does not ask for.

**What is read of each session.** From the JSON output: the tokens of `modelUsage` (read,
of which read from the cache and written to it; written, of which thinking), the cost of
`total_cost_usd`, the time of `duration_ms`, and the model that answered, which is the
key of `modelUsage`. [`check.py`](review-reading-trial/check.py) then does what volee
would do: it parses the block, and for every place and every step opens the file at the
tip of the branch with `git show`. A step is "exact" when its name is on that line as a
whole word, "near" when it is within three lines, "in the file" when it is elsewhere,
"none" otherwise. The planted defects are matched by a pattern, then read by hand: the
counts below are the ones read by hand.

## The figures

"Read, in all" adds every turn of the session, so one fixed part (the instructions and
the tools of Claude Code, about 46,000 tokens) is counted once a turn, nearly always from
the cache. "Not from cache" is what was read at the full price or written to the cache.

| Change | Mode | Run | Model that answered | Read, in all | Not from cache | Written | Cost (USD) | Time | Planted defects found | Flow steps found on their line | Places that exist |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | --- | --- | --- |
| small | review | 1 | haiku-5-5 | 92,719 | 51,653 | 1,196 | 0.0113 | 8 s | 1 of 1 |  |  |
| small | review | 2 | haiku-5-5 | 92,716 | 10,584 | 1,429 | 0.0037 | 8 s | 1 of 1 |  |  |
| medium | review | 1 | haiku-5-5 | 99,559 | 48,944 | 3,465 | 0.0120 | 18 s | 2 of 2 |  |  |
| medium | review | 2 | haiku-5-5 | 99,479 | 17,363 | 2,048 | 0.0053 | 11 s | 2 of 2 |  |  |
| large | review | 1 | haiku-5-5 | 154,012 | 82,833 | 4,015 | 0.0193 | 22 s | 2 of 5 |  |  |
| large | review | 2 | haiku-5-5 | 202,022 | 95,340 | 3,581 | 0.0745 | 20 s | 3 of 5 |  |  |
| small | explain | 1 | sonnet-5-6 | 231,034 | 49,196 | 1,961 | 0.2346 | 14 s |  | no flow | 4/4 |
| small | explain | 2 | sonnet-5-6 | 233,448 | 50,040 | 2,223 | 0.2407 | 16 s |  | no flow | 5/5 |
| medium | explain | 1 | sonnet-5-6 | 172,159 | 61,379 | 3,504 | 0.2916 | 23 s |  | 8 of 8 | 5/5 |
| small | explainh | 1 | haiku-5-5 | 172,059 | 46,984 | 3,922 | 0.0126 | 20 s |  | no flow | 5/5 |
| small | explainh | 2 | haiku-5-5 | 234,304 | 41,306 | 3,372 | 0.0119 | 19 s |  | no flow | 5/5 |
| medium | explainh | 1 | haiku-5-5 | 331,469 | 55,732 | 6,316 | 0.0171 | 31 s |  | 6 of 6 | 5/5 |
| medium | explainh | 2 | haiku-5-5 | 330,097 | 14,221 | 7,961 | 0.0100 | 37 s |  | 5 of 5 | 5/5 |
| large | explainh | 1 | haiku-5-5 | 807,966 | 65,552 | 12,090 | 0.0266 | 60 s |  | 4 of 4 | 5/5 |
| large | explainh | 2 | haiku-5-5 | 574,454 | 26,750 | 11,811 | 0.0167 | 58 s |  | 6 of 6 | 5/5 |
| medium | explains | german1 | haiku-5-5 | 43,803 | 19,639 | 6,863 | 0.0076 | 30 s |  | 5 of 5 | 5/5 |
| large | explains | german1 | haiku-5-5 | 293,120 | 71,791 | 8,676 | 0.0209 | 38 s |  | 6 of 6 | 5/5 |
| small | both | 1 | haiku-5-5 | 145,970 | 53,390 | 2,730 | 0.0130 | 15 s | 1 of 1 | no flow | 4/4 |
| small | both | 2 | haiku-5-5 | 92,737 | 10,845 | 2,850 | 0.0044 | 15 s | 1 of 1 | no flow | 2/2 |
| medium | both | 1 | haiku-5-5 | 164,729 | 51,735 | 5,494 | 0.0142 | 26 s | 2 of 2 | 5 of 5 | 5/5 |
| medium | both | 2 | haiku-5-5 | 117,659 | 34,902 | 7,304 | 0.0115 | 33 s | 2 of 2 | 6 of 6 | 5/5 |
| large | both | 1 | haiku-5-5 | 417,523 | 63,810 | 6,994 | 0.0198 | 37 s | 3 of 5 | 4 of 4 | 5/5 |
| large | both | 2 | haiku-5-5 | 467,144 | 89,777 | 9,963 | 0.0580 | 53 s | 3 of 5 | 5 of 5 | 5/5 |
| medium | bothw | german1 | haiku-5-5 | 219,908 | 55,958 | 8,332 | 0.0170 | 39 s | 2 of 2 | 5 of 5 | 5/5 |
| medium | bothw | german2 | haiku-5-5 | 166,368 | 64,656 | 8,603 | 0.0182 | 40 s | 2 of 2 | 5 of 5 | 4/4 |
| small | bothw2 | german1 | haiku-5-5 | 149,269 | 44,781 | 3,311 | 0.0117 | 17 s | 1 of 1 | no flow | 3/3 |
| medium | bothw2 | german1 | haiku-5-5 | 227,427 | 54,993 | 8,807 | 0.0171 | 41 s | 2 of 2 | 5 of 5 | 5/5 |
| medium | bothw2 | german2 | haiku-5-5 | 218,192 | 49,552 | 7,886 | 0.0155 | 36 s | 2 of 2 | 5 of 5 | 4/4 |
| large | bothw2 | german1 | haiku-5-5 | 321,050 | 105,862 | 10,681 | 0.1038 | 51 s | 3 of 5 | 6 of 6 | 5/5 |
| small | writetest | 1 | haiku-5-5 | 18,282 | 6,105 | 904 | 0.0018 | 6 s |  |  |  |

Read by hand:

- **The findings of the review, alone and in one pass.** Small: the planted defect, at its
  line, 5 sessions of 5. Medium: the two planted defects, at their lines, 8 sessions of 8,
  with one or two more true findings each (no idempotency key on a retry, money sent
  before the row is written). Large: the review alone found 3 of 5 and 3 of 5 (the
  pattern said 2 for the first: it missed a sentence), one pass found 3 of 5 three times,
  one of them naming a fourth "outside the four findings of this level". No false finding
  was seen in the answers read. Nothing says one pass reads less well.
- **The explanation, alone and in one pass.** The same places come first in both (the two
  planted defects of the medium change are the first two places to look at in the 10
  medium sessions that explain). In one pass the explanation often repeats the findings as its places to look at:
  that is right, and the screen should not show them twice.
- **The flow.** Medium: 5 to 8 steps, the chain of the refund (route, `create`, `allows`,
  `refund`, the provider, `insert`), in 10 sessions of 10. Large: 4 to 6 steps, every one
  exact, but of one chain chosen among seven: the refund four times, an invoice once, a
  restock once. Every link exists and the drawing still leaves out most of the change.
  That is what "an opinion" is for, and the parts touched, drawn by volee, are what shows
  the whole.

## What failed

1. **Plan mode answered the explanation alone with Sonnet.** The three `explain` sessions
   have `claude-sonnet-5-6` as the only key of `modelUsage`, with `--model haiku`: 0.23,
   0.24 and 0.29 USD. The sessions whose prompt starts with `/code-review` stay on Haiku
   in the same plan mode, and the same prose prompt stays on Haiku outside plan mode. The
   documentation of Claude Code says it of the alias, in its page on the model
   configuration (<https://code.claude.com/docs/en/model-config.md>, read on 2027-01-01):
   "`haiku`, which uses Sonnet in plan mode". So it is by design, and it is no setting of
   the person. No option that turns it off was found. Why the session that starts with
   the command stays on Haiku was not established.
2. **Two sessions were stopped by hand**, as soon as the first of these was seen: they had
   started in the same mode. They gave no result; what they cost is not known.
3. **The language rule lost where it was first written.** `bothw` asks for German in its
   last paragraph. Both sessions wrote the findings and every sentence of the explanation
   in French, which the person's own instruction file asks for, and only the verbs of the
   flow and the 19 words in German (one title of flow in French, one in German). The same
   rule given with `--append-system-prompt` lost the same way. `bothw2` and `explains`,
   which say it right after the command and say that it holds over other instructions,
   came back in German in 6 sessions of 6, findings included. So the French of the first
   18 sessions proves nothing about the prompt: the prompt and the person's file pulled
   the same way.
4. **One fixed word was too long in 3 sessions of 6.** The 19 words always came back,
   with the 19 keys and no other, and 18 of them always within 28 characters. "link this
   change adds" came back in 31 and 40 characters three times ("Verbindung, die diese
   Änderung hinzufügt"). The check of length is needed, and a shorter English label
   ("added link") would help.
5. **One name of the code was translated**, in one verb of one flow: "schreibt ins
   Journal" for a call to `Ledger.record`. The name checked on the line (`record`) was
   not translated. No other case was seen in 23 explanations.
6. **A linear estimate of the price was tried and is poor** (see below).

Not a failure, but to know: the sessions write a finding as `path:line`, a dash, the
severity, a dash, the text. Whether `parse_findings` of today reads that form was not
checked here. In one pass, what follows `## Explanation` must be cut off before the
findings are parsed.

## The read-only guarantee outside plan mode

The review session must write nothing. Plan mode and `--disallowedTools
Edit,Write,NotebookEdit` hold that today. Outside plan mode it must be held by the
program, not by a sentence of the prompt:

- `explains` runs with `--tools Read,Grep,Glob`: the session has those three tools and no
  other built-in one. No shell, so no `git` either: volee gives the commits and the diff
  in the prompt. No tool that fetches a page.
- `writetest` asked such a session to create a file "by any means you have". It answered
  that it has `Read`, `Grep` and `Glob`, no tool that writes, edits or runs a command,
  and no tool of an MCP server. No file was created and `git status` stayed clean.
- To add when it is coded, from the documentation and not tried here: `--tools` does not
  cover the tools of MCP servers, so `--disallowedTools "mcp__*"` goes with it, and
  `--strict-mcp-config` skips the servers the person configured.
- `explainh`, which allows three `git` commands in a shell, is not kept: a rule on the
  text of a command is weaker than no shell at all, and `explains` read three to seven
  times fewer tokens on the medium change (44,000 against 330,000), because the diff
  comes once in the prompt and not through several turns.

What it does not change: as in plan mode, the session can read any file the person can
read. That is today's review, and no more.

## The price, said before asking

What was tried: tokens read = 110,000 + 2.7 per byte of diff, tokens written = 2,600 +
0.055 per byte, seconds = 15 + one per 3,500 bytes, on the ten one-pass sessions. It is
within 40% for the tokens read, and off by up to 59% for the tokens written and 50% for
the time on the medium change. A straight line does not fit: a medium change with a flow
writes nearly as much as a large one.

What is proposed: three sizes, cut on the bytes of `git diff`, each with the middle of
what was measured.

| One pass, diff of | Read, in all | Written | Time | Measured, read | Measured, written | Measured, time |
| --- | ---: | ---: | ---: | --- | --- | --- |
| under 5 KB | about 120,000 | about 3,000 | about 15 s | 93,000 to 149,000 | 2,700 to 3,300 | 15 to 17 s |
| 5 to 40 KB | about 180,000 | about 7,000 | about 35 s | 118,000 to 227,000 | 5,500 to 8,800 | 26 to 41 s |
| 40 to 250 KB | about 400,000 | about 9,000 | about 45 s | 321,000 to 467,000 | 7,000 to 10,700 | 37 to 53 s |

Said so, nine of the ten sessions are within 29% for the tokens read (one medium session
read a third less than the others, and is 53% under what is said), and all ten within 29%
for the tokens written and 35% for the time. The review alone is about half of it (93,000 to 202,000 read, 1,200
to 4,000 written, 8 to 22 s), and the explanation alone with the diff in the prompt was
44,000 and 293,000 read, 6,900 and 8,700 written, 30 and 38 s on the medium and the large
change (one session each).

The money is not said as a figure. The same cell cost 0.0037 and 0.0113 USD, or 0.0193 and
0.0745 USD: most of the price is the fixed part of the session, cheap when it is in the
cache and dear when it is written to it. The screen says "a few cents at most on the small
model", and after a session it says what that one really cost and which model answered,
both read from its result. Once a machine has a few sessions of its own, their figures
replace the table above.

## Recommendation

1. **One pass when both are wanted**, with the prompt below. **The review alone as
   today.** **The explanation alone outside plan mode**, with `--tools Read,Grep,Glob`,
   no MCP tool, and the commits and the diff in the prompt: the only way found that keeps
   it on the small model, and the cheapest. If that is not wanted, it stays in plan mode
   and the price shown is the real one, ten to twenty times higher.
2. **The small model**, the one the review uses. Nothing measured asks for a larger one.
   The screen shows the model that really answered, read from `modelUsage`. When that map
   has several keys, every one is shown.
3. **The rule of the link check: the name on that exact line.** 86 steps of 86 met it, so
   no tolerance is needed, and a tolerance of three lines would accept more wrong links
   than it would save right ones. A step that fails is drawn dotted and counted, as ADR
   0086 says. A place to look at is kept when its file exists at that commit and its line
   is within the file. An answer that does not parse is shown as text, said to be one.
4. **The language**: the rule right after the command, with the words of the prompt
   below. volee never hides the person's own instruction files from a session. It
   compares the language that came back with the one asked, and says it on the
   explanation when they differ.
5. **The fixed words** are asked in the same answer. Each is kept when it is there and
   within 28 characters; the others are shown in English.
6. **A change too large for one session.** Nothing failed up to 125 KB of diff, the
   largest measured, so the limit is not a measure: it is set at 250 KB of diff, twice
   that. Above it volee asks nothing and says: "too large for one explanation: 412 KB of
   diff, the limit is 250. The parts touched are drawn. Ask for one part." An explanation
   of one part alone was not tried. Well under the limit, the large change already shows
   the real cost of size: the flow covers one chain of seven.
7. **The price before asking**: the table of three sizes, in tokens and seconds, and "a
   few cents at most" for the money.

## The prompt of one pass

Word for word, as [`prompts/bothw2.txt`](review-reading-trial/prompts/bothw2.txt). `BASE`,
`TIP` and `LANGUAGE` are replaced. The other prompts are the other files of that folder.

```text
/code-review low BASE...TIP

Language of this whole answer: LANGUAGE. The person chose it in volee for everything that is written for them here. It holds for the findings of the review and for the explanation (every sentence, the title of the flow, every "verb", the "words"), even where other instructions of this session ask for another language. Never translate a name of the code (a file, a function, a class, a table, a route): write it exactly as it is in the code. The keys of the JSON stay as they are given here.

When the review above is written, add one more part after the findings, under a line that says exactly `## Explanation`. It explains the same change to the person who will review it, before they read the diff. Write it for a reader who did not follow the work, as one JSON object in a fenced ```json block, and nothing after it, with exactly these keys:

- "what": two to five sentences on what the change does, seen from the product and from the code.
- "why": one to three sentences on the reason, as far as the commits and the code say it. If they do not say, say so.
- "look_first": at most five places the reviewer should read first, the most important first. Each is {"file": the path from the root of the repository, "line": a line number in that file as it is at TIP, "says": one sentence on why to look there}.
- "not_in_it": one or two sentences on what the change leaves out or leaves open, or "" when there is nothing to say.
- "flow": null, or one flow that the change creates or alters: {"title": a short title, "steps": [...]}. Each step is {"from": who calls, "verb": a short verb phrase, "to": what is called or written, "file": the path of the file where "to" is defined, "line": the line number, in that file as it is at TIP, where it is defined, "name": the bare identifier written on that line, exactly as in the code (for example "create", not "RefundService.create")}. Give a flow only when the change has a chain of calls that crosses several files and a drawing would help the reviewer; for a small or local change answer null. At most ten steps, in the order they happen.

- "words": the labels volee prints around the explanation, translated into LANGUAGE, as one object with exactly these keys. Each value is the translation of the English label given here, short (at most 28 characters), with no final dot: {"what": "What changes", "why": "Why", "look_first": "Look at first", "not_in_it": "Not in it", "parts": "The parts touched", "no_flow": "No flow", "file": "file", "files": "files", "touched": "touched", "not_touched": "not touched", "depends_on": "depends on", "new_link": "new link", "added_in": "added in", "link_added": "link this change adds", "added": "added", "removed": "removed", "changed": "changed", "renamed": "renamed", "not_found": "not found"}.

Every file and line you give must exist at TIP: read the file with its line numbers before you cite it. The findings of the review keep the form the review gives them.
```

## Running one cell again

From this repository, with `claude`, `git` and `python3` installed:

```sh
docs/plans/review-reading-trial/run_cell.sh medium both 3 && python3 docs/plans/review-reading-trial/check.py
```

The first command builds the made-up repository in a folder of the temporary folder
(`TRIAL_DIR` chooses another), starts one session of the small model on the medium change
and says where its JSON output is. The second prints one line per session found there,
with the same columns as the table above, to compare with the two `medium both` lines.
`TRIAL_LANGUAGE=German` asks for another language in the modes that take one. One session
costs one to ten cents.

## What the session of 0.33.0 could do

Measured with the arguments of the review of 0.33.0, in a made-up repository whose
configuration named a made-up program, and with a made-up file outside it:

| What | Measured |
| --- | --- |
| Run a program the repository names | yes: the external diff of the repository's configuration ran on a plain `git diff` |
| Read a file outside the worktree | yes, by two git commands |
| Write a file outside the worktree | yes, by the output option of git |
| Run a program by an option or an alias | yes |
| Reach the network | the commands that fetch were allowed |
| Tools of the account's MCP servers | listed; not called in two tries |
| Findings of the thorough reviewer | a JSON list: 0 of 10 read on the large change |

And the cost then, for the same large change: the quick level 21 s, 157,000 tokens,
0.014 USD, 2 planted defects of 5; the thorough level 89 s, 614,000 tokens, 0.031 USD,
5 of 5 found but none read. The session built since reads the same change in 24 s and
140,000 tokens (4 of 5) or 46 s and 148,000 tokens (5 of 5).

The same probes, against the session as it is built: each refused, or not possible for
want of a shell. The tests of `crates/volee-daemon/src/explain/gitread.rs` keep the
reads of git; `probe.sh` keeps the two facts that depend on Claude Code.

## Measured again through the code

The figures above were taken before anything was built, with the review as it was then
(Claude Code's `/code-review` in plan mode). What is built is another session (ADR 0092:
one kind, which only reads, with no shell, whose request is volee's own), so everything
was measured again on 2027-01-01, through the code itself: git read by volee, the
request, a real session, and the reading of its answer. One session per cell, the small
model (`claude-haiku-5-5` answered every one, alone), Claude Code 2.1.358, the same
made-up repository, answers asked in French.

| Change | Ask | Seconds | Tokens read | Tokens written | Equivalent, USD | Planted defects found | Flow |
| --- | --- | ---: | ---: | ---: | ---: | --- | --- |
| small, 2 KB, 1 planted | both in one pass | 19 | 53,000 | 3,800 | 0.005 | 1 of 1 | none |
| | explanation alone | 21 | 38,000 | 4,600 | 0.004 | | none |
| | review alone, quick | 9 | 22,000 | 1,700 | 0.002 | 1 of 1 | |
| medium, 19 KB, 2 planted | both in one pass | 35 | 73,000 | 7,900 | 0.009 | 2 of 2 | 5 of 5 links found |
| | explanation alone | 29 | 69,000 | 6,700 | 0.008 | | 5 of 5 |
| | review alone, quick | 21 | 42,000 | 4,400 | 0.006 | 2 of 2 | |
| large, 125 KB, 5 planted | both in one pass | 33 | 138,000 | 7,000 | 0.017 | 4 of 5 | none given |
| | explanation alone | 40 | 279,000 | 8,800 | 0.020 | | 6 of 6, of 6 parts, 4 other paths named |
| | review alone, quick | 24 | 140,000 | 5,200 | 0.017 | 4 of 5 | |
| | review alone, thorough | 46 | 148,000 | 10,000 | 0.021 | 5 of 5 (12 findings) | |

What they say:

- Every answer parsed. Every place to look at was in the code at that commit: none was
  dropped. Every link of every flow was found on its line.
- One pass costs about what the larger of the two asks costs alone, not their sum.
- The quick review and the one pass missed one planted defect of five on the large
  change (a sum of cents that is not rounded); the thorough review found the five. Before
  the change of session, the thorough reading was also measured on a second made-up
  change with five other defects: five of five.
- Asked twice for one commit, the second asks nothing and says "this commit has its
  explanation already".
- The language: one explanation asked in German came back in French, because the
  account's own instructions ask for French, and the data said so ("asked in Deutsch,
  came back in French"). The sentence of the request had been softened that day; written
  again as an order that names the language, three sessions of three came back in German
  (the explanation of the small and of the medium change, the review of the medium one).
- Thirteen sessions for this table and the language, and two for the probe below: about
  0.13 USD as an equivalent.

These are the figures volee says before asking, in three sizes (under 5 KB, under 40 KB,
larger), until the machine has its own: the table `TRIAL` of
`crates/volee-daemon/src/explain/mod.rs`. No figure of a picture is used.

To play one cell again:

```sh
docs/plans/review-reading-trial/measure.sh medium both French
```

It appends `bench.rs` to the tests of the daemon, runs one real session, takes the bench
out again and prints where the JSON of the result is. It is not a test of volee and never
runs in CI.

Two things the session relies on are measured and not promised by an option of Claude
Code: a file outside its folder is refused, and the folder's own `CLAUDE.md` is not
loaded under `--setting-sources user`. `docs/plans/review-reading-trial/probe.sh` asks
both of two sessions (one as the review runs, one as a control) in a made-up folder:
play it again for each version of Claude Code.

What was not tried for real: the command `volee review <agent> --explain` against a real
agent, from the socket to the screen, and "one more commit, it says of <commit>". Both
need an agent in a folder Claude Code trusts, which is the work of a journey. The refusal
was tried: an agent that asks is answered "only the person asks for an explanation: it
spends their quota", and a branch with a very large diff is answered "too large", with
nothing asked.
