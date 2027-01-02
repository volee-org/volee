---
title: Read and merge its work
description: Read what an agent did as you would read a pull request, send it back, and merge it.
---

## Open finished work

The top line says `✓ 1 to review`. Finished work holds nobody up, so it has a window of its own, apart from
Messages, where agents wait for your answer.

- `R` (that is `shift` and `r`) opens **To review**, from the tree, the list or another window. One line for
  each finished work, `↑` and `↓` go from one to the next.
- On the tree, select the card whose frame says `✓ finished` and press `o`. If it does a mission alone, its
  result comes first, with [what could come next](give-work.md#give-the-next-step).

There is something to merge once the agent has committed and finished its turn. That work stays there until
you merge it, approve it or say that you saw it, even once the session of the agent is over. A result with no
commit, such as an answer to your question, is there to read only.

![To review opens with R. It lists three finished works and shows the first one, docs-fix, in three parts: what was asked, what the agent says it did, and what volee checked itself. Escape goes back to the tree.](../../../../public/films/to-review.webp)
*One window for finished work. `DONE` is the word of the agent, `TO KNOW` is what volee checked itself.*

## Know what the work is

Beside the list, To review says what the work under the cursor is, in three parts. Each says whose word it is:

| Part | What it holds | Whose word |
| --- | --- | --- |
| **Asked** | The first sentence of the request, as it was written. `v` shows it whole | Whoever wrote it: *you, your words* only when volee can prove that you typed it. Otherwise it names the agent, or says *volee cannot tell who wrote it* |
| **Done** | What the agent said in its last report | The agent. It is *its word, not a proof* |
| **To know** | Whether the check of the project passed on this very result, the size of the change, how much of it you have read, the file to start with | volee, which checked it itself. No AI writes this part |

Under them, one line of keys says what you can do: `↵` reads the change, `m` merges, `f` asks for a fix, `z`
keeps it for later, `x` says that you saw it, `o` opens the conversation of the agent.

**Seen** (`x`) puts the work away: it leaves the list and the counts, and nothing is sent to anybody. Its
folder stays in Worktrees, and one more commit brings the work back.

**The check** is a command of your project that says whether the work passes, such as your tests. Tell volee
once which one it is, and To review says one of five things:

| It says | When |
| --- | --- |
| `tested on this result` | The check passed on exactly the files that are delivered |
| `changed since the test` | It passed, and files changed since. How many is said |
| `the check failed` | Its last run failed |
| `never tested` | volee saw no run of it |
| `unknown` | volee cannot tell, and says why |

volee never runs the check: it sees an agent run it. It forbids nothing, and you merge what you want. How to
declare it is at the end of this page.

## Read the change

`↵` in To review, or `d` on a finished work, opens the **review window**. It shows what the branch of the
agent changes, as a code host shows a pull request: the files on the left, the changes of one file beside them.

![From To review, d opens the review window on docs-fix: a file and its change, with the lines removed and added. Tab goes to the next file, space marks it read, and the top says 1 of 14 read. Then d opens End the review, with three choices. Enter takes the first, and the window says that the commit is approved.](../../../../public/films/review.webp)
*The review is ended where it is read: `d`, then a choice. The film is too narrow for the two columns of `u`.*

- **The files come in the order they are best read in**: the tests first, then the interfaces and the data,
  the code, the documentation and the configuration. Lock files and generated files are folded at the end.
- `tab` goes to the next file, `]` and `[` to the next change and the one before.
- `space` marks a file as read. The first line counts them: `3 of 12 files read`. The mark falls by itself when
  the agent changes that file again. It is yours: an agent cannot set one.
- `u` shows the old and the new side by side, in a terminal of 160 columns or more. In To review, the same key
  takes your last answer back, as it does in Messages.
- **Added lines are green and removed lines are red**, each with its sign, `+` or `−`, so the change reads on
  a screen with no color too. The code itself is in the colors of your [theme](../reference/themes.md). A very
  large file stays plain, and one word says why.

A line longer than its column ends with `…`. `u` shows one column, twice as wide, and `D` opens your own diff
tool.

The same counts are green and red everywhere a work gives its size, as in `+212 −18` on a card. That red is
quieter than the red of an agent that waits for you.

Files that are edited and not committed are not in the change. The line above the files says how many there
are.

[Every key of the review window](../reference/keys.md)

## Read a change and comment the code

![Reading a change and commenting its code, in eight steps. d opens the change of a finished work: four files on the left, one file beside them. tab goes to cart.js, and the closing square bracket to its next change. space marks that file as read: 1 of 4 files read. In discount.js, the cursor goes down to line 7, c opens a box, and a remark is typed: round this to a whole cent, 10% of 199 is 19.9. A pencil stays on the line and beside the file. A second remark is written on a line of page.js, then c opens it again and more words are added. d opens End the review, with Send my 2 remarks chosen. Enter shows the two remarks as the agent will read them. Enter sends them, and the agent goes back to work.](../../../../public/films/diff-en.webp)
*A change is read and commented, in volee 0.34.0. The agent is played from a script: no AI model ran. The band above the screen is not part of volee: it says the step and its keys.*

1. **Open the change**: `R` opens To review, then `d`.
2. **Go through it**: `tab` to the next file, `]` to the next change.
3. **Mark a file as read**: `space`.
4. **Comment on a line**: `j` down to the line, `c`, your remark, `↵`.
5. **Comment on another file**: `tab`, then the same.
6. **Change a remark**: `c` on the same line, your words, `↵`. To remove it, erase it all, then `↵`.
7. **End the review**: `d`, then `↵` on *Send my 2 remarks*. You read the request word for word.
8. **Send it**: `↵`. The agent goes back to work on it.

The review window and its parts:

![The review window, with six marks. At the top, what was asked, what the agent says it did and what volee checked. Under them, 1 of 4 files read. On the left, the files: one test, then three files of code, and cart.js has a check mark. On the right, the change of cart.js, file 2 of 4, change 3 of 3, with the cursor on a removed line. At the bottom, the keys.](../../../../public/review/window.webp)

1. What was asked, what the agent says it did, and what volee checked. `v` shows the whole request.
2. How many files you marked as read.
3. The files, in the order they are best read in. `✓` is a file you marked as read.
4. Where you are: the file, and the change in that file.
5. The cursor, a bar at the left of the line. `c` writes on this line.
6. The keys of the moment. `?` shows them all.

A line that has your remark:

![Part of the review window after a remark. A pencil is at the left of line 7 of discount.js, and another one beside discount.js in the list of files. The first line says 1 remark to send.](../../../../public/review/remark.webp)

1. The line has a `✎` at its left. With the cursor on it, the bottom line says your remark again.
2. The file has one too. The first line counts the remarks: *1 remark to send*.

| Key | What it does |
| --- | --- |
| `tab` `shift+tab` | The next file, the one before |
| `]` `[` | The next change, the one before |
| `j` `k`, or `↓` `↑` | One line down, one line up |
| `space` | Marks the file as read. Again takes the mark away |
| `c` | A remark on this line, or your remark again if it has one |
| `C` | A remark on the whole change |
| `s` | Shows what would leave, then sends it on `↵` |
| `d` | Ends the review |
| `esc` | Closes. Your remarks stay drafts |

## Ask an AI to explain it, or to read it too

Both are opinions of an AI, and are said to be. Neither blocks anything. Each starts **when you ask**, or **by
itself** each time an agent finishes a work, if you turn that on. [What each is for, what it may do and what it
sends](ai-review.md).

**The explanation** (`a`, in To review or in the review window) says what the change does, why, where to look
first, and what is not in it. When it helps, it draws the parts of your project that the change touches, and
one path through the code.

![In the review window, a opens the explanation. Nothing is written yet: three asks are listed, each with its time and its tokens. Enter asks for the first. The text comes: what changes, why, and what to look at first. The l key shows the parts touched, drawn by volee from git, then the path of a refund, drawn by the AI, with the links found in the code.](../../../../public/films/explain.webp)
*The price is said before anything leaves. This is `volee demo`: its explanation is invented and comes at once. For real, count about half a minute.*

- **The price is said before.** The first screen says that nothing was asked and nothing spent. Then it
  offers the explanation, the review, or both in one pass, each with the seconds to wait and the tokens it
  uses, which count in your Claude quota. Nothing leaves before `↵`. `ctrl+x` stops a writing.
- **It is kept for the commit you read.** Opening it again costs nothing.
- **volee checks what it can.** It opens each file the path names and looks for the name on that line. A link
  is marked found or not found, and the count is said: `7 of 8 links found`. A drawing whose links all exist
  can still forget the one that matters.
- **It is written in your language**, the one you chose [for the AI](make-it-yours.md). Names of the code
  stay as they are.

In a drawing of the parts, the word of an arrow may be cut. In French, a line of an explanation may begin
with `:`.

**The AI review** (`r`) asks a second AI to read the change. What it finds is listed under **AI review** on
the work, each remark at its line. It may miss something.

That AI can only read. It has no shell, so it cannot run your tests, and it has no tool that writes. It reads
the change that volee gives it, and the files of the folder of the agent.

Both send the change to Anthropic and use your Claude quota: when you ask, or each time a work finishes if you
turned that on. [The settings](../start/security.md#what-leaves-your-machine) are *automatic review* and
*explanation of a change*. On a new installation, neither starts by itself; an installation from before 0.31.0
keeps the review on until you change it.

## Ask for a fix

You can write what is wrong as you read, line by line:

- `c` writes a remark on the line under the cursor, `C` on the whole change. A remark is a **draft**: volee
  keeps it, and nothing reaches the agent yet.
- `s` shows what would leave, word for word: one request with every remark, numbered, each with its file and
  its line. You send it, add a word first, or press `esc`.

Or write one request at once: `f`, on the work or in To review, then your text, then `↵`.

volee does not send the AI review to the agent: if you agree with a point of it, write it. The agent takes up
your text in the same conversation, even if it was stopped. Its work comes back in To review once it has
committed again.

![In To review, on the finished work docs-fix, f opens a text field. A sentence asks to say which page the link is on. Once it is sent, volee says so.](../../../../public/films/fix.webp)
*You write on the work itself, without looking for the agent.*

If the screen says *not delivered*, nothing was sent, and your text is there to copy. Your drafts stay drafts.

## End the review

`d` in the review window ends your reading, where you read. It offers three things:

1. **Nothing to report.** volee keeps that you approved this commit, and the work leaves To review. Nothing is
   merged.
2. **Nothing to report, and merge.** The same, then volee asks the question of `m`. `y` is still yours to
   press.
3. **Send my remarks.** The same as `s`.

Files that you did not read are named, and hold nothing. volee approves the commit you read, and only that one:
when the agent commits again, the work comes back in To review, and its line says why, as in
`↺ back: 1 commit since you approved`. The window then opens on what changed since.

Only you approve. An agent that asks is refused.

## Merge

**Is your project on a code host?** It takes an open pull request first. An agent started from volee is
told not to push: press `w` and ask it "push your branch and open a pull request". Without one, volee
refuses to merge, even if the window says *a merge commit on this machine*.

`m` shows where the work goes and the exact commit. `y` merges. `esc` changes nothing. From a line of To
review, the first `m` opens the work, for you to read it, and the next one asks.

![In To review, on the finished work docs-fix, m opens the work, and the bottom line says to press m again to merge. The second m opens a window that asks whether to merge it into main. After y, it says that the work is merged into main.](../../../../public/films/merge.webp)
*The first `m` shows the work, the second asks, and only `y` merges. Here, the project is on this machine only.*

What happens then depends on your project:

| Your project | What `y` does | What it needs |
| --- | --- | --- |
| **On a code host** | Merges the pull request, if volee can merge on [that host](../reference/code-hosts.md). Today, that is GitHub; elsewhere it refuses, and [you merge there](../reference/code-hosts.md#on-gitlab-or-another-host) | An open pull request that holds this commit |
| **On your machine only** | Makes a merge commit in your main folder | That folder is on the base branch, and no file that git follows has a change to commit |

A merge you ask for does not wait for the [checks of your code host](../reference/code-hosts.md), and volee
does not show their state: look at them there before you merge.

No branch is deleted, and nothing is ever forced. The Journal (`J`, that is `shift` and `j`) keeps the trace. [What volee does, step by
step](who-does-what.md#what-happens-when-you-merge)

If you let a lead (an agent that talks with you and follows everything) answer for you, Claude Code may still
ask you before a merge: its permissions are its own. The settings and `volee doctor` say so.

## When volee refuses to merge

It says why, and has changed nothing. The usual reasons:

| It says | What to do |
| --- | --- |
| The branch moved since you read it | The agent committed again: read it, then `m` |
| No open pull request at its tip | The last commit is not pushed: ask the agent for it |
| No "known GitHub host" | Your project is on another code host: [merge it there](../reference/code-hosts.md#on-gitlab-or-another-host) |
| An action of the mission did not start | `+` on the mission, then `s` starts it, or `volee mission drop` takes it off: a mission is merged once, whole |
| This is a version | Its release merges it: `V` [on the mission](run-a-mission.md#prepare-a-version) |
| A conflict | [Ask the agent to settle it](when-changes-conflict.md#when-you-merge-into-your-main-branch) |
| Nothing says which branch it goes into | [Set `base`](../reference/settings.md) for this project |

If a merge started and volee cannot prove that it worked, it says *not confirmed*, never
*merged*: look at the repository, or at the pull request.

<details><summary>The whole work on one screen</summary>

`o` on a finished agent, or the first `m` in To review, opens the work as one page: the summary in the words
of the agent, the risk with its reasons, the AI review, what was left open, the files, the commits and the
plan. From there `d` reads the change, `r` asks for the AI review, `f` asks for a fix, `m` merges, and `e`
opens a file in your editor.

**The risk follows simple rules**, not an AI: a database migration or a path you called sensitive
is high; a dependency, a large change, or fifty lines with no test, is at least medium. *Low* means that no
rule matched, not that the change is right. You think it is higher? `K` raises it, until the next commit.

</details>

<details><summary>Your own diff tool</summary>

`D` in the review window opens it. On an agent that still works, `d` opens it at once: nothing is committed
yet, so there is no change to review.

Nothing to install: it is git's own diff, against the base branch, in the colors of your theme. Two
tools add to it if you have them:

- With [delta](https://github.com/dandavison/delta), the code is colored too, and the words that
  changed stand out.
- With [lazygit](https://github.com/jesseduffield/lazygit), volee asks which one to open. lazygit
  shows only what is not committed; volee's shows the whole change.

If you chose colors for delta or for git's diff in your git settings, yours are kept.

</details>

<details><summary>Declare the check of a project</summary>

```sh
volee repos check shop "cargo test --workspace"
```

`shop` is the name of your project in volee. The same command with no text prints the check, and `--none`
takes it back.

Only a plain run counts: these exact words, from the root of the folder of the agent. A run through a pipe,
in another folder, cut short or sent to the background says `unknown`, never `tested`. So do files that
changed while it ran.

</details>

<details><summary>Let volee merge by itself</summary>

Off, for every project. You turn it on project by project, in [good
practice](good-practice.md#the-automatic-merge) or in a [rules file](../reference/rules.md). With the usual
rules, only a low risk change is merged; your own rules can allow more, never one rated high.

Right before it merges, volee reads the work again. It waits while an agent of that work still works or waits
for your answer, and while a file of its folder is not committed. The Journal says why.

It also needs the checks of the pull request:

- while they run, volee waits;
- when one fails, or cannot be read, it does not merge, and the merge is yours;
- checks that pass are read a second time, a minute later.

In a project that declares a check, it merges only what is `tested on this result`.

A check that your code host lists for the first time more than a minute after the others passed is not waited
for. If you have one, make it required on [your code host](../reference/code-hosts.md#state-of-the-checks),
for the base branch: volee never passes over a required check.

</details>

## Next

Merged? [Tidy up](tidy-up.md) what is left. More to do? [Give work to an agent](give-work.md).
