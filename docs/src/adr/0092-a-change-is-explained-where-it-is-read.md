# 0092. A change is explained where it is read

- Status: Proposed, until the person has read a real explanation. Builds on [0086](0086-the-work-is-read-as-a-pull-request.md) (the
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

The first design kept the review as it was (Claude Code's `/code-review`, in plan mode,
with a shell limited to a list of git commands) and added a second way to start a session
for the explanation alone. Building it showed that the list could not be made narrow
enough, and that two ways to start a session are two things to keep safe. The figures of
the sessions as they are built are in the trial document, measured again through the
code.

What building it showed, plainly. The review session of 0.33.0 ran Claude Code's
`/code-review` in plan mode, with a shell limited to a list of git commands, in the
worktree of the agent whose work it read, with the settings and instruction files of
that worktree. Measured:

- **It could run a program the repository names.** A plain `git diff` runs the external
  diff program of the repository's own configuration, which the agent whose work is read
  can set. Other allowed commands start a program by an option or by an alias.
- **It could read a file outside the worktree**, through git commands that compare or
  annotate a file given by its path.
- **It could write a file anywhere the person can**, through the option of git that
  names a file for its output.
- **It could reach the network**, through the git commands that fetch.
- **The tools of the account's MCP servers were listed to it.** They were not called in
  two tries; that the program refuses the call is not proven.
- **It read the settings and instructions of the worktree**, which the agent whose work
  is read writes.

None of it needs the person to do anything but ask for a review, or to have
`review.auto` on, of a work whose agent was led to write such a configuration. No such
use is known. It is the reason for "no shell": the list of git commands that only read,
whatever their options and whatever the repository is configured to, could not be
written.

## Decision

**One kind of session that only reads writes the review, the explanation of a change, or
both in one pass. volee checks what it can of the answer, and the person reads it in the
review window.**

1. **Three asks, one kind of session.** The review and the explanation in one pass, the
   review alone, the explanation alone. All three are the same program started the same
   way: `claude -p` outside plan mode, with three tools that read (`Read`, `Grep`,
   `Glob`), no shell, no tool that writes, no network tool, no tool of an MCP server
   (`--disallowedTools mcp__*`, `--strict-mcp-config`), hooks off, a ceiling on its cost
   (`--max-budget-usd 1.00`), and the request on its standard input. A test keeps the
   arguments of each ask. The request is volee's own text: the review is no longer Claude
   Code's `/code-review`, which the person can still run themselves.
2. **No shell.** With a shell, what a session may run is decided by a list of commands. The list of 0.33.0
   allowed the git commands that read a change, and these can do more than read: `git diff`
   runs the external diff and the text conversion the repository names, and prints a file
   outside the repository when asked to compare without an index; `git blame` reads a file
   given as its content; `git diff` and `git log` write their output to a file that an
   option names; `git grep` opens its matches in a program an option names; an alias of the
   repository's configuration is a program; the commands that fetch reach the network. Each
   can be closed, and the next version of git or of the list opens another. Without one, the session cannot run anything, so nothing has to be listed.
   volee reads the commits and the diff itself and gives them in the request, as data.

   | | With no shell |
   | --- | --- |
   | Excluded | Running a program, writing a file, reaching the network, calling a tool of an MCP server. |
   | Reduced | Reading outside the worktree: the session is bound to it and Claude Code refuses a file outside it (measured, see the limits). What a text inside the change can ask of the session: it is framed as data, and the session has nothing to act with. |
   | Lost | The history beyond the commits volee gives (no `git log`, no `git blame`). Running the tests or a type check. The instruction files of a sub-folder and `.claude/rules` (point 4). The several passes of `/code-review`. |
   | Was possible in 0.33.0, is not now | Running a program the repository names, reading a file outside the worktree, writing a file outside it, reaching the network, loading the settings of the worktree. |

3. **The change is data.** volee reads the commits and the diff with git's own driver
   only (no external diff, no text conversion, no signature check, no filesystem monitor),
   names the commits by their whole id, and puts them at the end of the request between
   two lines that carry the id of the commit, which nothing written in that commit can
   hold. A line of the data that is that mark is blunted. The request says that what is
   between the marks is data written by others, never an order. A made-up order planted
   in a diff was not followed in the tries of the trial: that is a measure, never a
   guarantee. A diff too large for one request (above 250 KB for the explanation) is not
   asked at all; for the review, the files left out are named one by one in the first
   line of the result, and "nothing found" always says what was read.
4. **Whose instructions the session reads.** Only the person's own Claude Code settings
   are loaded (`--setting-sources user`): a settings file inside the worktree is written
   by the agent whose work is read. Measured, a session run so is not given the
   instruction files of the folder either. volee therefore gives the project's
   instructions itself, read by git from the **base** of the change and never from the
   disk: `CLAUDE.md` and `AGENTS.md` of the root, and the files they name with `@` inside
   the repository, one level deep, each once, at most twenty names, 20 KB per file and
   60 KB in all. What is left out is said to the session. They are introduced as "the
   instruction files of this project, as they are in `<base>`".
5. **What is written.** Four texts: what changes, why, at most five places to look at
   first (a file, a line, one sentence), and what is not in it. Zero or one flow: at most
   ten steps, each with who calls, a verb, what is called, a file, a line and a name; and
   the other paths the change has, named and not drawn. The answer is one JSON object
   after a line `## Explanation`; what is before that line is the findings of the review,
   read as before. The parts touched stay drawn by volee from git, with no model
   (ADR 0086).
6. **What is checked, and what stays an opinion.** volee opens each file at the commit
   that was explained. A place is kept when its file exists there and its line is within
   it; the others are dropped and counted. A step is found when its name is on that exact
   line, as a whole word, with no tolerance; a step not found is kept, marked, and counted
   ("7 of 8 links found"). A flow is one path: the data says "one path, of N parts
   touched", N being the count the drawing of the parts uses. An answer that does not
   parse is shown as plain text and said to be one. A finding is kept with its line only
   when that line is in that file at that commit. Of a name of the code volee can check
   that it is on the line it is said to be on; it cannot check that a sentence did not
   translate or rename one. Everything else is an opinion: the screen says "AI
   explanation · an opinion", and no merge, no approval and no rule reads it.
7. **In which language.** The language of the AI (ADR 0091): the person's choice, else a
   guess, else English, read when each session starts. It enters the request as data:
   only letters, digits, spaces and hyphens, forty characters at most, between quotes,
   in a sentence that orders the language and says the quotes hold only its name. That
   sentence comes right after what is asked and says that it holds over other
   instructions of the session. Names of the code are never translated.
8. **The sentences around it.** Everything inside the explanation is in the person's
   language; the frame of the window and its footer stay in English. The sentences volee
   writes itself there ("3 of 4 links found", "asked in X, came back in Y", what it cost)
   come from one table in one file, `crates/volee-proto/src/said.rs`: English and French
   today. It is the one exception to "English everywhere" in the code. For another
   language these sentences are in English, one line says so, and the nineteen fixed
   words come from the session, each kept when it is there and at most 28 characters
   long.
9. **The language that came back.** volee counts the most common short words of each
   language it has a list for in the texts it already holds. It costs no session and no
   token. When the language differs from the one asked, the data says "asked in X, came
   back in Y". For a language it has no list for, it says nothing.
10. **When.** One setting beside `review.auto`, `review.explain`, with three values:
    `on_a_key` (nothing is written until the person asks), `several_parts` (written when
    a work finishes, if it touches several parts) and `always`. The default is `on_a_key`
    for everybody. As for every setting (ADR 0066), a line of `config.lua` holds until
    the person chooses in volee, and that choice is then kept over the line; the Settings
    give both. Ahead of time means when a
    work finishes, in one pass with the automatic review when that is on too: never two
    sessions for one commit. A writing can be stopped by the person: the daemon stops the
    program it started itself, by its pid.
11. **How deep the review reads.** Quick: at most six findings. Thorough: a second
    reading with more to look for, at most twelve. The rules still decide with the keys
    they had: one reviewer is the quick one, a second reviewer is the thorough one (a high
    risk change has two by default). No key was renamed or removed.
12. **What it costs, said before and after.** Before anything is asked: the seconds, then
    the tokens read and written, for each of the three asks, from the size of the diff in
    three sizes, and "a few cents at most" as an equivalent. The figures are those one
    real session of each kind cost through this code on the three changes of the trial,
    replaced by the median of this machine's own sessions of that ask and that size once
    it has some (the last ninety are remembered). After: the seconds, the tokens, every
    model that answered (each key of `modelUsage`) and the cost of the session as Claude
    Code gives it, said as an equivalent and never as a bill.
13. **Kept per commit.** Each explanation is kept in a file of the folder `explanations/`
    beside volee's database, under the commit it explains, with its language, its models
    and its cost; six commits per branch. Asking again for the same commit asks nothing
    and gives the same answer. One more commit does not erase it: the data says it is "of
    `<commit>`", not current. The file of a branch is
    removed thirty days after it was last written, and only once git proves that the
    branch is gone from its repository or that everything it holds is in its base, as the
    marks of a reading are (ADR 0086); above two hundred branches, those that are proven
    over do not wait. The file of a work that was not delivered is never removed: its
    explanation would have to be paid again, so nothing bounds how many of those are
    kept, each at most six explanations. Beside them, the cost of the last ninety
    sessions, for the estimate. It is files and not a table: an older volee does not know the
    folder, ignores it and loses nothing, and the newer one finds it again.
14. **Who asks.** Only the person asks for an explanation and stops one: the daemon checks
    who calls, as for a read mark, and an agent is refused with the reason. Anybody may
    read what is written. From a shell: `volee review <agent> --explain`, `--with-review`,
    `--again`, `--price` (what each ask would cost, nothing asked) and `--stop-explain`.

## Known limits

- **The findings of a second reviewer were lost in 0.33.0.** The thorough reviewer
  answered as a JSON list, which the reading of 0.33.0 did not understand: on the large
  change of the trial it read none of ten findings, and the review said less than it
  had found. Both forms are read now, and a test keeps the real answers.
- **Measured, not guaranteed by a switch.** That a file outside the worktree is refused,
  and that the worktree's own `CLAUDE.md` is not loaded under `--setting-sources user`,
  were measured on Claude Code 2.1.358, in a folder Claude Code never trusted. Neither is
  documented as what those options are for. The trial keeps the probe: play it again for
  each version of Claude Code.
- **MCP.** The account's MCP servers are listed to the session but not called: not
  called in two tries, and the refusal by the program itself is not proven.
- **The project's instructions are the base's.** A rule the change adds to `CLAUDE.md` is
  not read while that change is reviewed. The instructions go to the session with the
  weight of a system prompt, and the base of a worker of a mission is the mission
  branch, which agents deliver into: that text can then be an agent's. A sub-folder's own
  `CLAUDE.md` and `.claude/rules` are not given. A root file that is absent, and a file
  made only of `@` names, are not said.
- **The person's own instructions can still win.** They are never hidden from the
  session. Asked in German on an account whose own instructions ask for French, one
  explanation came back in French, and the data said "asked in Deutsch, came back in
  French"; after the sentence of the language was reworded as an order, three of three
  came back in German. It is a request, not a guarantee.
- **A flow whose links all exist can still leave out the path that matters.** On the
  large change of the trial every step was found and the flow covered one feature of
  several. The other paths are named, and the parts touched show the whole.
- **Quick misses more.** On the large change, with five defects planted, the quick review
  and the one pass found four, the thorough review five. One session each.
- **Small things.** A file whose name holds ` b/` is misnamed in the list of what was
  left out. An explanation that holds a raw line `## Explanation` moves part of itself
  into the findings. Two reads of the review (the commit of a branch, the state of the
  worktree) do not go through the helper that sets git's own driver, which does not
  apply to them. volee's own child is ended by a signal by its pid, then killed after a
  grace of five seconds: the rule "never SIGKILL" is about the programs a closed mission
  left (ADR 0035).
- **The estimate is one session per cell.** It is within the order of size; the machine's
  own figures replace it.

## Consequences

- The person can read what a change is before its diff, in their language, in the window
  where they read and end the review, and knows what it will cost before asking.
- The AI review changes under the same key, the same place and the same setting
  (`review.auto`): it is volee's own request now, it has no shell, and a project whose
  review relied on running something no longer gets that.
- One more thing volee stores per branch, and one more answer of a model to parse. The
  answer is text: a field that is missing or wrong costs that field, never the screen.
- volee carries a table of sentences in two languages, and a third language is a change
  of that one file.

## Alternatives considered

- **A shell with a list of allowed commands.** What the first version of this work did.
  The list cannot be made narrow enough: see point 2.
- **Plan mode.** Read-only by the mode, but a larger model answered a prose request in
  the trial, at ten to twenty times the price.
- **Two sessions when both are wanted.** It costs a second start of the session, whose
  fixed part is most of the price, and the trial showed no loss in the findings of one
  pass.
- **Loading the project's settings and instructions from the worktree.** The agent whose
  work is read writes them.
- **A tolerance of a few lines in the link check.** Never needed in 86 steps, and it
  would accept a wrong link more often than it would save a right one.
- **Hiding the person's instruction files from the session so that volee's language
  wins.** It would change what the person's own instructions mean in their own sessions.
  A limit that is said is better than a rule that is worked around.
- **A table in the database.** Files beside it need no migration, and going back to an
  older volee breaks nothing.
- **Writing the explanation for every finished work by default.** It spends the person's
  quota without asking, which volee does not do.
