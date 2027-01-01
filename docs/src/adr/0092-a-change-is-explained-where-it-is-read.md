# 0092. A change is explained where it is read

- Status: Proposed. Builds on [0086](0086-the-work-is-read-as-a-pull-request.md) (the
  review window, the two diagrams, the link check) and on the AI review of
  [0013](0013-merge-and-fix-requests.md). Its figures come from one trial,
  `docs/plans/review-reading-trial.md`.
- Date: 2027-01-01

## Context

The person reads a finished work in the review window. After a first day with 0.33.0 they
asked for what a pull request gives before its diff: what the change does, why, and where
to look first, with a diagram when the change needs one. They asked that it be written in
their language, whatever the language of the code, and that it be worth its price: not
written for every small change without being asked.

volee already starts one read-only session for the AI review. ADR 0086 kept a trial before
drawing a flow with a model: whether a small model gives steps with a file, a line and a
name that can be checked. That trial ran on 2027-01-01, on a made-up repository, with 32
sessions of the small model:

- 23 explanations of 23 parsed as asked. 106 places to look at of 106 exist. 86 steps of
  86 name a thing that is on that exact line, over 16 flows. On a change of two files, 7
  sessions of 7 drew no flow.
- The review found the same planted defects with or without the explanation after it.
- With the arguments of the review, a prose prompt in plan mode is answered by a larger
  model than the one asked, at ten to twenty times the price. It is not after the review
  command, and not outside plan mode.
- The session reads the person's own Claude Code instructions, and they can win over the
  language volee asks for.

## Decision

**The review session also writes the explanation of a change, as an answer volee can
check, and the person reads it in the review window.**

1. **What is written.** Four texts: what changes, why, at most five places to look at
   first (a file, a line, one sentence), and what is not in it. Zero or one flow: at most
   ten steps, each with who calls, a verb, what is called, a file, a line and a name. And
   the few fixed words of the screen (its titles, the legend of the parts touched) in the
   person's language. The answer is one object of text with those keys. The parts touched
   stay drawn by volee from git, with no model (ADR 0086).
2. **By whom.** The session of the AI review: the same model, read-only, hooks off, and
   nothing typed into it. When the review and the explanation are both wanted it is one
   session, which writes the findings and then the explanation. Each can be asked alone.
   The explanation alone is asked outside plan mode, with reading tools only: no shell, no
   edit, no network tool, no tool of an MCP server, and the commits and the diff given in
   the request. A test keeps that such a session is refused a write.
3. **When.** One setting, `explanation`, with three values: `on_a_key` (nothing is written
   until the person asks in the review window), `several_parts` (written when a work
   finishes, if it touches several parts; on a key otherwise) and `always` (written when
   every work finishes). An install that exists starts at `on_a_key`, and the review
   window says once, on one line, that the choice exists. A new install is asked in the
   guided start, with the cursor on `on_a_key`. volee spends nothing it was not asked.
4. **In which language.** The language of the AI, which the person chose (ADR 0091,
   written by another piece of this work and not in the index yet). The request says it right
   after the review command and says that it holds over other instructions of the
   session: placed elsewhere, it lost in the trial. Names of the code are never
   translated. volee's own screens stay in English.
5. **A limit that is said.** The person's own instruction files are never hidden from the
   session, and they can still win. volee compares the language that came back with the
   one asked: it counts the most common short words of each language it has a list for,
   in the texts it already holds, which costs no session and no token. When they differ,
   the explanation says it on one line ("asked in German, came back in French: your own
   Claude Code instructions ask for it"), and the line of the Settings says that these
   instructions can win. For a language volee has no list for, it says nothing.
6. **What is checked, and what stays an opinion.** volee opens each file at the commit
   that was explained. A step is found when its name is on that exact line, as a whole
   word; no tolerance. A step not found is drawn dotted and counted ("7 of 8 links
   found"). A place is kept when its file exists and its line is within it. A fixed word
   is kept when it is there and at most 28 characters long, and is English otherwise. An
   answer that does not parse is shown as plain text, and said to be one. Everything else
   (the four texts, which chain the flow draws, what it leaves out) is an opinion: the
   screen says "AI explanation · an opinion", and it gates nothing. No merge, no approval
   and no rule reads it.
7. **What it costs, said before.** Before anything is asked the screen says what it will
   read and write and how long it takes, from the size of the diff in three sizes, and
   "a few cents at most" for the money. After, it says what the session really cost and
   which model really answered, both read from the result of the session (`total_cost_usd`
   and the keys of `modelUsage`). Nothing leaves before the person's key, except under
   the two settings that say so.
8. **A change too large.** Above 250 KB of diff volee asks nothing and says why, with the
   figure. The parts touched are still drawn. The limit is twice the largest change
   measured, and is not itself a measure.
9. **Kept per commit.** What was written is kept with the file of the branch
   (`reviews/`, ADR 0086), under the commit it explains, with the language it was written
   in, the model and the cost. Opening it again costs nothing. One more commit does not
   erase it: the screen says "of 4f1c2ab", and the person asks again if they want to. A
   change of the language applies to what is written afterwards.

## Consequences

- The person can read what a change is before its diff, in their language, in the window
  where they read and end the review.
- One more thing volee stores per branch, and one more answer of a model to parse. The
  answer is text: a field that is missing or wrong costs that field, never the screen.
- The review session gets a second way to be started, outside plan mode, for the
  explanation alone. Read-only is then held by the list of tools, and a test keeps it.
- A flow whose links all exist can still leave out the chain that matters. On the large
  change of the trial every step was found and the flow covered one feature of seven.
  The screen says it is an opinion, and the parts touched show the whole.
- volee's setting for the language is a request, not a guarantee. It says so when it
  sees the difference, and cannot see it for every language.
- The price said before is within about a third for the tokens and the time, and the
  money only by its order of size.

## Alternatives considered

- **Two sessions when both are wanted.** It costs a second start of the session, whose
  fixed part is most of the price, and the trial showed no loss in the findings of one
  pass.
- **The explanation alone in plan mode, as the review.** The same guarantee with no new
  way to start a session, but a larger model answers and the price is ten to twenty times
  higher. Kept as the fallback if the tools cannot be restricted.
- **A tolerance of a few lines in the link check.** Never needed in 86 steps, and it
  would accept a wrong link more often than it would save a right one.
- **Hiding the person's instruction files from the session so that volee's language
  wins.** It would change what the person's own instructions mean in their own sessions.
  A limit that is said is better than a rule that is worked around.
- **A table of translations kept in volee for the fixed words.** Exact, but one table per
  language for ever. The session gives nineteen words at no added session, and volee
  falls back to English.
- **Writing the explanation for every finished work by default.** It spends the person's
  quota without asking, which volee does not do.
