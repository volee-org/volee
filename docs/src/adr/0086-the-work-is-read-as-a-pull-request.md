# 0086. The work is read in volee as a pull request is read

- Status: Proposed. Replaces one point of [0012](0012-finished-work.md) ("The diff is
  read in the person's own tool; volee draws none"), amends
  [0039](0039-a-popup-for-the-diff.md) (the popup stays, as the way to the person's own
  tool) and [0011](0011-pre-review.md) (a finding is placed at its line when the line
  is proven). Builds on [0013](0013-merge-and-fix-requests.md) and
  [0051](0051-writing-to-an-agent.md) (a fix request) and on
  [0060](0060-one-frame-for-every-window.md).
- Date: 2026-12-29

## Context

Agents write more than a person can read. The person still has to read it, and volee
gives them a flat list of files and a diff tool in a popup. The tool draws well, but
volee does not know which line is under the eyes: it cannot keep what was read, put a
remark on a line, show a finding where it applies, nor say what changed since.

What others do well, read in their pages on 2026-12-29:

- **GitHub and GitLab**: a tree of the files, a "Viewed" mark that a later change takes
  off, comments held until they are sent together, generated files folded. GitHub
  loads 400 lines of a file by itself and stops at 300 files and 20,000 lines
  (<https://docs.github.com/en/repositories/creating-and-managing-repositories/repository-limits>).
- **delta**: the best drawing of a diff in a terminal (side by side, words that
  changed, syntax). No tree, no state.
- **lazygit, diffview.nvim**: a tree and a diff, staging, history. No remark, no mark.
- **tuicr**: the closest. Marks files read, remarks on lines, numbered text copied for
  an agent. It does not know the agent, its answer to each remark, the AI review, the
  proof of the check, nor what changed since the last reading.
- **difftastic**: a diff that follows the syntax.

## Decision

**volee draws the change itself, in one window, and knows what is on each line.**

1. **A tree beside the diff.** Added, changed, deleted, renamed, lines added and
   removed. The daemon reads the tree in one git command and each file's diff when it
   is opened.
2. **An order that helps**, by fixed tables of names that the person can change: tests,
   then interfaces and data (schemas, migrations, API descriptions), then code, then
   configuration. Generated and lock files are folded on one line and counted apart;
   they are known by `linguist-generated` or `gitlab-generated` in `.gitattributes`
   and by the lock file names volee already knows. One key gives the plain tree.
3. **Moving**: file by file, change by change, by keyboard and by mouse.
4. **A file is marked read**, and stays so until it changes: the mark is the pair of
   its contents before and after (two git object names), kept on this machine. "3 of
   12 files read".
5. **A remark** on a line, a file or the whole change, kept as a draft. All of them
   leave together as one fix request, numbered, each with its file, line and the line
   quoted. The agent answers each with `volee remark <number> fixed|refused "<why>"`,
   typed in its own session like `volee done`. volee shows what the agent said, and one
   fact beside it: whether those lines changed since. The person closes a remark or
   sends it again. A remark the agent did not answer says so.
6. **Since my last reading.** volee keeps the commit that was read when remarks were
   sent or the window closed. After a fix, the window opens on what changed since, and
   one key gives the whole change again. When that commit is gone (history rewritten),
   volee says so, and compares file by file with the contents that were read.
7. **A finding of the AI review is shown at its line** when the file has not changed
   since the review and the line is in the change; otherwise at its file, or in the
   list. It is always labelled an opinion, and one key turns it into a remark.
8. **The proof of the check** of 0.32.0 is in the first line of the window (tested on
   this result, changed since the test, never tested), on the files that changed since
   the test, and in the confirmation of the merge.
9. **A diagram only when it helps**, on one key, never by itself:
   - *The parts touched*, drawn by volee from git and from the manifests of a
     workspace: which parts, how much, the links they declare, the link this change
     adds. No model, no cost, exact. Not offered when one part is touched.
   - *A drawing of a flow*, asked by the person, drawn by the same read-only session
     as the review (ADR 0011). The model answers a list of steps, each with a file, a
     line and a name. **volee checks every one**: the file is there at that commit and
     the name is on that line. A link that is not found is drawn dotted and counted:
     "AI drawing, an opinion: 7 of 8 links found in the code". Its price is said before
     it is asked, and it is kept per commit.
   - **Drawn in characters.** An image depends on the terminal application and on what
     the multiplexer lets through; a page in a browser leaves the terminal and does not
     follow over ssh. One key writes the diagram as Mermaid text, to open where the
     person wants.
10. **Two sizes.** Wide: the tree, the diff, and the work beside them; one key shows
    the old and the new side by side, the work hidden meanwhile. Under 120 columns: the
    diff alone, in one column, the tree on one key, the same keys; side by side is then
    refused with its reason.
11. **Large changes stay fast.** Only the visible lines are drawn. A file's diff is
    read when it is opened, and cut after a named number of lines with "load the rest".
    Above a named number of files the folders start folded. The values are measured
    before they are set.
12. **A file opens in the person's editor.** The Settings list the editors found on
    the machine; the person ticks those they use and prefers one. `e` opens the file at
    the line under the cursor in the preferred one, at once; `E` is a small menu of the
    others, and nothing else is in it. An application opens its window; a terminal
    program opens in a tab of the multiplexer, or inside volee with none (ADR 0039), and
    closing it comes back to the same line. The person's diff tool and the pull request
    each keep one key. Which terminal a conversation opens in is another choice, made in
    the same place and never offered in the review.
13. **A file edited meanwhile is said.** The review reads commits. A file that differs
    in the worktree is marked "edited, not committed", its read mark falls, its diff
    shows the worktree, and the merge says that it is not in it.
14. **Finished work has a window of its own.** Messages keeps what waits for an answer;
    "To review" lists the finished work, one line each, with the proof of its check,
    how much of it was read and what came back from the remarks. The top line gives two
    counts, questions and work to review, never added together. Only a question is
    loud.

## Limits

- Syntax colours come after the first paint and never hold it: a file is plain when its
  language is not known, when it is too large, or when colouring is slow, and says so.
  They are computed in pure Rust, with the grammars delta and bat use.
- The order rests on names. A file in the wrong group is moved by a setting, not by a
  model.
- "Fixed" is what the agent said. The fact beside it proves that lines changed, not
  that the remark is answered.
- A checked drawing has links that exist. It can still leave out the one that matters.
- Marks and remarks live on one machine, for one person.
- They are kept outside the database, one file per branch:
  `reviews/<sixteen hexadecimal digits>.json` in volee's state directory, named by the
  main checkout of the repository and the branch (never by a session: an agent that goes
  on in another conversation finds the same reading). The daemon alone writes it, whole,
  beside itself and then over the old one; the folder and its files are for the person
  alone (modes 700 and 600). The database and its schema do not change with 0.33.0, so
  going back to 0.32.0 needs nothing: an older volee never opens that folder. What a
  newer volee wrote there and this one does not understand is kept and written back.
- One branch keeps at most 4096 marks, a megabyte at the very most; a file above four
  megabytes is not one volee wrote and is not read.
- A file that cannot be read is never written over. The window opens without marks and
  says where the file is; the first mark after that moves it beside itself, under a name
  that ends with `.unreadable-<time>`, and says where it went. volee never removes it.
- The file of a branch that is gone, or whose commits are all in its base, is removed
  thirty days after it was last written (`KEPT_FOR` in
  `crates/volee-daemon/src/work/kept.rs`), never while a remark in it was not sent, and
  only on that proof, read from git right before. When the proof cannot be read (the
  repository is not there, git does not answer) nothing is removed. volee looks for such
  files once a day at most, when a mark is written. This is the upkeep of volee's own
  state, and has no setting.
- Only the person marks a file read, as only they send a fix request: the daemon refuses
  an agent, and a caller it cannot tell from one.
- Remarks live in the same file. Only the person reads them, writes one and sends them:
  a draft is theirs until it leaves, so the calls that read a diff, which any caller may
  make, never carry one. A remark keeps its number for good, also once sent, and one that
  was sent is not changed. One branch keeps at most 500 remarks of 4000 characters, and
  400 characters of the line a remark is on.
- Sending is asked twice of the daemon, so that no single key and no single call sends:
  asked without a text it sends nothing and gives the one fix request the drafts make;
  it sends only when given that same text back, which is the person's yes to what they
  read, and refuses when the drafts changed meanwhile. The request leaves by the way of
  [0013](0013-merge-and-fix-requests.md), under its rules. Drafts become sent only once
  it is delivered; one that is not delivered leaves them drafts and says why. When the
  daemon does not answer, the window says that it does not know whether they left.
- Until `volee remark` exists, the request does not name it: it asks the agent to answer
  each remark by its number, in its own words, and volee shows no answer beside a remark.

## What volee leaves to others

Staging, commits and rebases (lazygit). Editing, going to a definition (the editor,
diffview). A diff that follows the syntax (difftastic). Discussion between several
people, suggestions applied in one click, the approvals of others (the person's own
is kept since [0089](0089-a-review-is-ended-where-it-is-read.md)), the checks of the forge (the forge;
tuicr posts remarks there). volee reads the work of an agent before a merge, and sends
remarks back to that agent.

## Consequences

- volee draws a diff: a new part to keep, and the point of ADR 0012 that refused it is
  replaced. What is gained cannot be had from outside a tool.
- One new command for agents (`volee remark`), one line in the fix request that names it.
- volee keeps marks, remarks and the commit last read, in a file per branch beside the
  database (see Limits).
- The person chose the screen with three columns on 2026-12-29, with side by side on a
  key, the diagram, and a file opened in their editor. This record stays Proposed until a change of a
  thousand files was read without a wait.

## Alternatives considered

- **Keep delta in the popup and add a tree around it.** volee would not know the line,
  so no remark, no finding in place, no mark that follows the file.
- **Drive tuicr or diffview.** One more program to install, and its state is not
  volee's: the answers of the agent and the proof of the check would live elsewhere.
- **Post remarks on the pull request.** Needs a forge. May come as an option.
- **Images for diagrams.** Three protocols, none everywhere, and volee's own terminals
  pass no image (ADR 0039).
- **Let the agent draw its own diagram in its report.** Not checked, and paid in the
  heaviest context there is.
- **A page in the browser for the whole review.** The person asked for a terminal tool.
