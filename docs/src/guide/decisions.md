# Decisions and finished work

## A permission or a question

What an agent asks is answered in **Messages**: `M` opens it, and `o` or `n` opens it
on a request from the tree. No letter answers a permission from the tree or from the
list: a request is read whole first.

**Choosing is not sending.** A digit or an arrow chooses, `↵` sends, and `↵` with
nothing chosen sends nothing and says so.

| Key | Effect |
| --- | --- |
| `↑` `↓`, `1` to `9`, a click | Choose an answer. Where several can be given, a digit, `space` or a click ticks one |
| `↵` | Send what is chosen. The last line of the request says what it does now |
| `u` | Take the last answer back, for five seconds, from any screen |
| `i` | Answer in your own words. On a permission they deny it, and are the reason. Beside what is ticked, they are one more answer. `esc` goes back to the answers, and your words stay |
| `h` `l` | The question before, the next one, when several are asked together |
| `n` | The next request. This one comes back as you left it |
| `ctrl+d` `ctrl+u`, the wheel | Scroll a long request |
| `c` | What the agent said last. It is beside the request on a wide screen |
| `o` | The conversation of the agent |
| `x` | The agent does not wait for you: only where volee guessed it from its text, or once its session ended |

- **The answer leaves after five seconds.** Until then the agent still waits, the
  screen counts, and `u` takes it back: your choice is there again. A refusal waits
  as long as a yes. Several answers can wait, each for its own time: `u` takes back
  the last one, and the screen says which. Leaving volee, or giving the terminal to
  an editor, sends what waits.
- **Closing Messages forgets a choice you did not send**, ticks included: when you
  come back, `↵` alone sends nothing. The birds do the same when they come, and so
  does the window over a conversation when it closes. What stays:
  - the request you were on: Messages opens on it again, unless you selected another
    agent in the tree since;
  - what you wrote, as a text that is no answer until you take it up again with `i`;
  - the answers you kept with `↵`, when several questions are asked together. If you
    were reading them again, you come back to the last question: one `↵` shows them
    all, a second one sends them.
- A request that would end within that time is answered at once, and the line of `↵`
  says so before.
- After it left, an answer cannot be taken back: `o` opens the conversation, to write
  to the agent.
- **What just came takes no key** for a moment (0.7 s): what you type as a request
  arrives, or as the next one takes its place, chooses and sends nothing.
- A request is answered only once it was on the screen to its end.
- A request answered elsewhere while you choose is said to be gone, and nothing is
  sent. Words you wrote for it are given back to you.
- A finished work or a wait that leaves the list while you are on it is said as volee
  sees it: `merged into main`, `working`, `its mission is closed`. When you did it
  yourself, only the window that says what came of it does.
- Several questions asked together are answered one by one: `↵` keeps an answer, then
  all of them are read again and leave together.

On a permission the answers are: allow this time only, deny, allow and do not ask again
(the first rule Claude Code suggests), and answer it in its own terminal. A question held for
a session of Claude Code has that last one too. Claude Code shows its own dialog in the
agent's terminal at the same time: answer where you see it first, and the other closes.

Only facts are said there: the agent's own words, the command as it is, and what volee
is certain that it does. What will happen next, volee does not guess. When the agent
wrote nothing about an answer, nothing is said.

Questions asked with [`ask_human`](../reference/mcp.md) are among them and wait without
limit. What becomes of a question volee can no longer hold, and of an agent that waits
without asking one, is in [the interface](interface.md#a-question-volee-no-longer-holds).

## For you

`M` opens Messages on what is for you, in two groups: what **waits for you** (`◉`) and
those that ask **your opinion** (`◐`). What is **finished** (`✓`), where nobody waits
for an answer, is in [To review](#finished-work) (`R`). A third group,
**another agent answers**, shows the questions an agent wrote to the one above it:
nothing is asked of you, and one of them joins what waits for you when nobody answers
it in five minutes, or as soon as the one above has stopped. The chosen one is
on the right, with the bird of its agent; on a small screen the list is one line over it.
`tab` goes to [what the agents wrote to one another](interface.md#between-agents), and
`esc` closes the window.

The same request opens over the conversation of another agent, with the same keys:
see [what waits for you while you are in an agent](interface.md#what-waits-for-you-while-you-are-in-an-agent).

### An opinion

An agent may ask what you think, and go on without waiting. It is never counted among
what waits for you. It is answered like a question; `e` opens what it shows (a page, an
image, a file), and `x` sets it aside: nothing is sent, and the agent goes on.

Your answer goes to it as a message, and starts it again when it rests. What you write to that
agent, from volee or in its terminal, counts as your answer to the last one it asked for: it is
told so, and asks again if you spoke of something else. An answer that did not arrive comes back
here with the reason, ready to send again. An opinion is never a permission, whatever you answer.

## Finished work

Finished work has a window of its own, **To review** (`R`, from the tree, the list, a
window and an open work): a question
holds an agent up, finished work holds nobody. So there are two windows and two counts. The
top line says who waits for you, in red, and how much is to review, quietly; the bottom line
names `M Messages` and `R To review` with their counts, and the frame of each window names
the key of the other. Messages says on its first line how much To review has. `n` and `N`
go to what waits and never to finished work: in To review, `↑` and `↓` go from one work to
the next, one line of keys says what you can do with it, and `↵` opens
[its change](#reading-the-change). `o` on a finished agent, in the tree or the list, opens
its work over To review: `esc` comes back to its line there.

Its heading is **Finished · nobody waits for an answer**. Each line is titled by what the
work is about, with the name of its agent, the size of its change and the proof of its check
under it, with its sign (`cart-totals · +32 −5 · ✓ tested on this result`; `≠` when the
branch moved since the check, `✗` when it failed, `○` otherwise); where the list is narrow
the files leave first, then the long words (`+32 −5 · ✓ tested`), and the proof is said only
when volee knows it. A work you approved says so on a line of its own, and one that came back
after an approval says why (`↺ back: 1 commit since you approved`). Work that
only said what came of an action says that instead.

Beside the list, the work under the cursor is in three parts, and each says whose word it is:

- **Asked**: the first sentence of the request, in the words and the language it was written
  in. `you · your words` only for what volee can prove you typed in the session, `asked by
  you` for an action you asked in volee, `launched by you` for a task you launched an agent
  with (and `<agent> wrote it, you launched it` when an agent wrote it), the name of the
  agent that wrote it otherwise, and `volee cannot tell who wrote it` when nothing proves
  any of these. Both windows say it in the same words. `v` shows the whole request, and `y`
  copies it there.
- **Done**: what the agent said in its last report. It is its word, not a proof, and the
  line says so.
- **To know**: what volee checked itself. Whether the check ran on this very result, the
  size of the change, how much of it you have read, the file to start with, and your
  approval when there is one. On a narrow screen a fact that is too long goes on under
  itself: nothing of it is cut.

Under them one line of keys: `↵` reads the change, `m` merges (the first `m` opens the work,
the next one asks, then merges), `f` asks for a fix, `z` keeps it for later, `x` says you
saw it, `i` writes to the agent, `o` opens its conversation, `v` shows the request and `a`
the explanation. Where the line is too narrow for these words, shorter ones stand for the
same letters (`↵ read`, `f fix`, `o talk`, `v request`, `a explain`). There is one place to
read a change: `↵`, `d` and `a` open the same
[review window](#reading-the-change), and a review is ended there.

**Seen** (`x`) puts it away: it leaves this list and every count (the top line, the tree, the list,
the birds), and nothing is sent to anybody. Its worktree stays in
[Worktrees](interface.md#the-windows) as long as nothing proves that its work is in its base,
and work that changes afterwards (one more commit) is new again. volee keeps the mark with
how you arranged the views, on this machine. **Later** (`z`) leaves it where it is,
and goes to the next work.
The count of the top line is therefore what you did not see yet.

Until you merge it, tidy its worktree or say you saw it, finished work stays there whether
its agent still runs or not: ending the agent (`space a k`) does not make it disappear. Work of an ended agent that reached its base through
another branch, such as a release, leaves the list within a few minutes, once
volee can prove it. An agent that ended with nothing finished is hidden, and
`.` lists it as `ended`.

Some released work cannot be proven, for example when a file it added was
renamed before the release. Its line stays. Once you have checked it, remove its
worktree yourself, from the main checkout:

```sh
git -C <worktree> status --ignored   # ignored files would be lost: look at them
git worktree remove <worktree>       # the branch and its commits stay
```

`git worktree remove` refuses while something is not committed, but it deletes
the files git ignores without a word: build output, and also local settings or a
`.env`. Look at them first.

`o` on a finished agent opens the work:

| Section | Holds |
| --- | --- |
| Summary | The agent's closing words, and one line of the change |
| Risk | The level and its reasons |
| Proof | Whether this very result is what the project's check passed on: see below |
| AI review | The findings of a session that only reads, an opinion |
| Left open | What the agent says it did not do, and what volee noticed: unfinished plan steps, a failed last test run, code changed with no test run, uncommitted changes |
| Files | Each file, lines added and removed, and whether tests were touched |
| Commits | The commits of the branch |
| Plan | The agent's task list or plan, or else the steps you asked for, labelled as such |

Git is the truth for what changed. The transcript only adds why and how; when
it cannot be read, the screen shows what git and the hooks know.

| Key | Effect |
| --- | --- |
| `d` | [Read the change](#reading-the-change), as a pull request is read |
| `r` | Ask for the AI review |
| `f` | Write a fix request |
| `m`, then `y` | Merge: on the open work `m` asks at once; from a line of To review the first `m` opens the work (and says so), the next one asks |
| `K` | Raise the risk by hand one level (low, medium, high), then back to the rules' own; kept until the next commit |
| `e`, `E` | Open the selected file, or the whole worktree, in your editor |
| `↵` | View the agent |
| `j` `k`, `esc` | Move, scroll; close |

### Reading the change

`d` on finished work opens the **review**: the files of the change on the left, the
diff of one file beside them, drawn by volee. It opens at once and says what it waits
for; the daemon reads the commits of the branch against its base, and nothing else.
Files that are edited and not committed are not in the change, and the line above
the files says how many there are.

Its first lines say what the work is, in three parts that are never mixed, each with
whose word it is:

```text
║ ASKED    “Let a customer be refunded from the order page, with the reason kept.”   you, 2 h ago · your words      v the whole request ║
║ DONE     refunds-api says: Endpoint, policy and gateway written, migration 0042 added. Left open: gift cards.                       ║
║ TO KNOW  volee checked: ✓ tested on this result: bun test, 212 passed, at 4f1c2ab   ·   12 files · +363 −74 · 5 commits             ║
```

- **ASKED** is the request as it was written, its first sentence, with who wrote it and
  when. "volee cannot tell who wrote it" stands there when no fact says who did: a
  prompt of a session says its text, not who typed it. `v` opens the whole request;
  `y` copies it.
- **DONE** is what the agent said when it ended: its word, not a proof.
- **TO KNOW** is what volee checked itself: whether the check passed on this very
  result, the size of the change, the parts it touches and the file to start with.

On a narrow screen the three are one line (the check, the files, the start of what the
agent says), and `v` opens them whole with the request. Under the request, `v` also has
the whole report of the agent, what it left open, its commits and your remarks.

### The explanation, on a

`a` in the window shows the explanation of the change in place of the diff. It is an
opinion of the AI, said to be one, and it is never asked without you: the first screen
says that nothing was asked and nothing spent, then the three things to ask, each with
what it costs (the seconds to wait first, then the tokens, which are your quota):

```text
║ No explanation of this change yet. Nothing was asked, nothing was spent.                ║
║                                                                                         ║
║ ASK THE REVIEW SESSION   the price is said before, nothing leaves before ↵              ║
║                                                                                         ║
║ ▸ 1 The explanation and the review, in one pass                                         ║
║     about 35 s · about 180,000 tokens read, 7,000 written                               ║
║   2 The explanation alone                                                               ║
║   3 The review alone                                                                    ║
```

`↵` asks what is chosen. While the session writes, the first line says for how long;
`esc` goes back to the diff and the writing goes on (the review says when it is there),
`ctrl+x` stops it. What it wrote is kept for that commit: opening it again costs nothing,
and one more commit makes it say of which commit it is.

Once written, it has three parts:

- **the text**: what changes, why, what to look at first and what is not in it. `j` `k`
  choose a place, `↵` opens that line in the diff;
- **the parts touched**, drawn by volee from git and the manifests, with no model: a
  heavy frame for a part the change touches.
  Each link is one row, drawn as a step of the flow is: two boxes and the arrow between
  them with its word. A link this change adds comes first, dotted, with the file that
  declares it; the parts no link names come last, alone, then one box for the files of
  the change that are in no part, so that nothing of the change is left out. Each box has the counts of its
  part, and its first three files when the drawings still fit in the window. Six links
  are drawn, and the rest is counted;
- **the flow**, one path drawn by the AI. volee opens each file at that commit and looks
  for the name on that line: a link is `✓` found or `✗` not found, drawn dotted, and the
  count is said ("7 of 8 links found"). A drawing whose links all exist can still forget
  the one that matters: it stays an opinion, and holds nothing.

On a wide screen the text and the drawings are side by side; on a narrow one `h` `l` go
from one to the next. `y` copies the drawings as Mermaid text; `a` asks again, after the
same three choices and their cost. A small change (one part, no link changed) has no
drawing of the parts, and the session draws a flow only when one helps.

Everything volee says inside the explanation is in your language when volee has its
sentences (English and French today); the frame of the window and the bottom line stay
English. Names of the code, paths and commits stay as they are.

### Ending the review

A review is ended where it is read. `d` in the window opens three choices:

```text
╔═ End the review of refunds-api ═════════════════════════════════════════════════════════╗
║ You read 3 of 12 files. 9 are not read, and that holds nothing:                         ║
║ ledger.ts, stripe_client.ts, routes.ts, legacy_refund.ts, openapi.yaml, …               ║
║ 2 remarks are drafts.                                                                   ║
║                                                                                         ║
║   1 Nothing to report                                                                   ║
║     The work leaves To review. volee keeps that you approved 4f1c2ab, and brings the    ║
║     work back if the branch moves. Your 2 drafts are kept, not sent.                    ║
║                                                                                         ║
║   2 Nothing to report, and merge                                                        ║
║     The same, then the merge of mission/refunds into main is asked once more, as m asks ║
║     today.                                                                              ║
║                                                                                         ║
║ ▸ 3 Send my 2 remarks                                                                   ║
║     As one fix request, which you read word for word first. The work stays in To review ║
║     until refunds-api answers.                                                          ║
╚═ ↵ does what is chosen   1-3 choose   esc not yet ══════════════════════════════════════╝
```

- **Nothing to report** approves the commit you read, and only that one: it is what
  `volee review <agent> --approve` does. The daemon refuses while the agent is still at
  work, or when the branch moved since the window read it, and the window says why in
  one line.
- **Nothing to report, and merge** approves, then closes the window on the confirmation
  of `m`: there is one way to merge, and `y` is still yours to press.
- **Send my remarks** is `s`: the fix request is shown word for word first.

Files that are not read are named, and hold nothing. Neither does a file edited and not
committed, which the window names before you choose: you approve the work as it is,
volee keeps which files they were and a name of their content, and the work comes back
when one of them changes, when another appears or when the branch moves. Where volee
cannot keep that (more than 50 such files, more than 8 MiB, or git does not answer), it
says beforehand that the work will stay in To review. Nothing opens by itself: when every
file is read, one line at the top says that `d` ends the review.

Once approved, the first line says `✓ approved at 4f1c2ab by you, 12 min ago`, and `d`
offers to merge or to take the approval back. When the branch moves afterwards, the work
is back in To review and the line says why (`↺ back: 3 commits since you approved
4f1c2ab, app.py changed since you approved`). The window then opens on what changed since
your approval when the approved commit is still in the branch; `w` shows the whole change,
and `w` again what changed since.

The picture below is of an earlier version, without these lines.

```text
╔═ Review ══ refunds · shop · feat/refunds → main · 1 commit · +2673 −62 ══════════════════════════════════ esc close ═╗
║ 10 files to read · 1 folded · 1 file edited and not committed: not in this change                                    ║
║───────────────────────────────────────┬──────────────────────────────────────────────────────────────────────────────║
║ FILES  in reading order · T plain tree│ M packages/payments/src/gateway.ts   +14 −4     file 8 of 10 · change 1 of 4 ║
║                                       │                                                                              ║
║    A create_refund.test.ts        +84 │ @@ -3,7 +3,17 @@ export class PaymentGateway {                               ║
║                                       │   3   3                                                                      ║
║ INTERFACES AND DATA · 2               │   4   4     async capture(orderId: string, amount: Money): Promise<Capture> {║
║  ▾ packages/api/                      │   5   5       const order = await this.orders.find(orderId);                 ║
║    M openapi.yaml            +2401 −1 │▌  6     −     return this.client.capture(order.paymentId, amount);           ║
║  ▾ packages/db/migrations/            │       6 +     const capture = await this.client.capture(order.paymentId, amo…║
║    A 0042_refunds.sql             +31 │       7 +     await this.ledger.record("capture", order.id, amount);         ║
║                                       │       8 +     return capture;                                                ║
║ CODE · 6                              │       9 +   }                                                                ║
║  ▾ packages/api/src/orders/           │      10 +                                                                    ║
║    D legacy_refund.ts             −57 │      11 +   async refund(orderId: string, amount: Money): Promise<Refund> {  ║
║  ▾ packages/api/src/refunds/          │      12 +     const order = await this.orders.find(orderId);                 ║
║    A policy.ts                    +41 │      13 +     if (amount.cents > order.captured.cents) {                     ║
║    A service.ts                   +96 │      14 +       throw new RefundTooLarge(order.id, amount);                  ║
║  ▾ packages/api/src/                  │      15 +     }                                                              ║
║    M routes.ts                     +1 │      16 +     return this.client.refund(order.paymentId, amount);            ║
║  ▾ packages/payments/src/             │   7  17     }                                                                ║
║▌   M gateway.ts                +14 −4 │   8  18                                                                      ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW   tab next file   ] [ next, previous change   t tree   T plain tree   ? keys   esc close
```

The files come in the order a change is best read in: the tests first, then the
interfaces and the data, the code, the documentation and the configuration. Lock files
and generated files are folded at the end, one line each, and are not on the way of
`tab`; `↵` on one shows its diff all the same. `T` gives every file by its path instead,
and comes back. The decision is
[ADR 0086](../adr/0086-the-work-is-read-as-a-pull-request.md).

| Key | Effect |
| --- | --- |
| `tab`, `shift+tab` | The next file that is read, the one before |
| `]` `[` | The next change, the one before; at the end of a file it goes on in the next |
| `j` `k`, the arrows, page up and down, `g` `G`, `home` `end` | Move in the diff |
| `t` | The tree: `j` `k` choose a file, `↵` opens it, `←` `→` (or `h` `l`) fold and unfold a folder, `t` comes back |
| `T` | Every file by its path, or the reading order |
| `u` | The old and the new side by side, the words that changed marked; `u` again for one column |
| `space` | Mark the file read, or take the mark away: the file under the cursor in the tree, else the one whose diff is shown |
| `c` | Write a remark: on the line under the cursor of the diff, or on the file when the cursor is on no line or in the tree. On a line that has a draft, it opens that draft |
| `C` | Write a remark on the whole change |
| `s` | Send every draft as one fix request. It shows what leaves and asks first |
| `↵` | Show a folded file, load the rest of a long diff, ask again for what was not read |
| `D` | Your own [diff tool](interface.md#the-diff), in its popup; the review is there again when you quit it. Not shown when none is installed |
| `?` | The keys |
| `esc`, `q` | Close |

The wheel moves the column it is over. A click on a file shows it, a click on a line
puts the cursor there, and a click on `esc close` closes.

A file you marked read has a `✓` in the tree, the others a `○`, and the first line
counts them: "3 of 12 files read". The mark is about the two contents you read, so it
stays when you close the window, when volee restarts and when the agent goes on in
another conversation, and it falls by itself when the agent commits something else in
that file, or edits it without committing. Folded files can be marked too and are not in
the count. The marks are yours: an agent cannot set one. They are kept on this machine,
one small file per branch in `reviews` of volee's [state directory](installation.md).
volee removes that file thirty days after it last wrote it, once git proves that the
branch is gone or merged, and never while a remark in it was not sent.

A remark is written in a box: every key is a letter of it, `↵` keeps it and so does
`esc`. It is a **draft**: volee keeps it with your marks and nothing reaches the agent.
A line that has one shows `✎`, and so does its file in the tree; the first line counts
them ("2 remarks to send"), the bottom line says the remark under the cursor, and from
160 columns they are listed beside the diff. `c` on that line opens the draft again;
`↵` on an emptied one removes it.

`s` sends nothing by itself. It opens what would leave: one fix request with every
draft, numbered, each with its file, its line and the line quoted, word for word as the
agent will read it under the line by which volee says it comes from you. Then you
choose: send, add a word for the whole change first, or not yet (`esc`). On your yes it
leaves as a [fix request](#asking-for-a-fix) does, once, and only when it was delivered do
the drafts become sent. When it could not be delivered they stay drafts and the bottom
line says why. The agent is asked to answer each remark by its number. Remarks are
yours as marks are: an agent can neither read your drafts, write one nor send them.

The window follows the width of the screen. From 120 columns the tree stays beside the
diff; under it the diff is alone, and `t` shows the tree in its place. Side by side
needs 160 columns: under that `u` changes nothing and says `too narrow for two columns`,
with both numbers. From 160 columns the closing words of the agent, what it left open
and its commits are written at the right, and they give their place to the second
column.

Added and removed lines have their sign, `+` and `−`, as well as their color, and the
words that changed are bold: the diff reads the same on a screen with no color.

Code is in colors, in one column and side by side: keywords, strings, numbers,
functions, types and comments each take a color of your [theme](../reference/themes.md),
made lighter or darker where it would not read well on the green or the red of a line.
The diff is shown at once, plain, and its colors come a moment later: a large file never
makes the window wait. volee knows some 220 languages, those of `bat` and `delta`. When
it does not color a file, one word after the counts of the file says why:

| The word | Why |
| --- | --- |
| `plain: unknown language` | volee has no grammar for this file |
| `plain: large file` | the change reaches past line 5,000 |
| `plain: long line` | a line of more than 1,000 bytes |
| `plain: slow to color` | coloring it took more than two seconds |
| `plain: file not at hand` | the file is no longer in the worktree, or is not the one the diff was made from |
| `plain: not understood` | the grammar failed on a line |

To know where a comment or a string of several lines starts, volee reads the file in the
worktree of the agent, up to the last line shown; it keeps nothing of it. With a theme
that follows the colors of your terminal, added and removed lines keep their green and
their red, and only the lines around them are colored. The decision is
[ADR 0088](../adr/0088-code-is-coloured-after-the-first-paint.md).

On an agent still at work, `d` opens your diff tool as before: what it did is not
committed yet, so there is no change to read.

### The proof

A check that passed says nothing of files that changed after it. Declare the check of
a project once, and volee says, in the finished work and above the merge key, one of:

| It says | When |
| --- | --- |
| `tested on this result` | The check passed on exactly the files that are delivered |
| `changed since the test` | It passed, and files differ since: how many is said |
| `the check failed` | Its last run failed |
| `never tested` | No run of it was seen |
| `unknown` | volee cannot tell, and says why |

```sh
volee repos check shop "cargo test --workspace"   # declare it
volee repos check shop                            # print it
volee repos check shop --none                     # take it back
```

or `repos.shop.check` in `config.lua`. volee never runs the check: it sees an agent run
it, through the hooks, and keeps how it ended with a fingerprint of the files then (a
git tree, uncommitted changes included; the agent's index and files are not touched).
Only a plain run counts: the declared words, from the root of the worktree, with at
most a `cd` before and `&&` between commands. A pipe, `;`, a redirection, another
folder, a run cut or sent to the background, files that changed while it ran: all of
them say `unknown`, never `tested`. It forbids nothing, and you merge what you want.
The automatic merge is stricter: in a project that declares a check it only merges, or
proposes, what is `tested on this result`.

The same word is in the detail of the agent, in `volee ls`, and in the report its
coordinator or its lead gets.

## Merge

A repository whose `origin` is on GitHub gets its pull request merged through
`gh` (a draft is marked ready; the method is
[`repos.<name>.merge`](configuration.md#repos), else the first one the
repository allows). Any other gets a merge commit into the base in the main
checkout, which must have the base checked out and be clean.

The merge is of the commit you read: it is refused if the branch moved since. A
[guessed base](configuration.md#the-base-branch) is said in the confirmation.
Nothing is forced, no branch is deleted, and a merge that git or GitHub cannot
show afterwards is reported as failed.

**Automatic merge** happens only when your [rules](../reference/rules.md) say
so for a low risk change, in a repository you listed in `auto_merge_repos`, and never
while something asked of its mission has no result (`volee done`). The Journal says it was
a rule. Right before it goes, volee reads the work again: it holds the merge while an agent of
that work is working or waits for your answer, while a file is neither committed nor ignored in its worktree, or when
git does not answer. The Journal and the screen of the work say why, and volee looks again every
five seconds. The setting of
[good practice](configuration.md#practice) says, per project, whether volee merges such a work by
itself, proposes it as an advice or never does.

It also needs the checks of the pull request. While they run, volee waits and looks
again every minute. When they fail, or cannot be read, it does not merge and the Journal
says why: the merge is then yours. Right after a push the host may not list any check
yet, so volee says that there are none only after two minutes. For the same reason,
checks that pass are read a second time, a minute later, before the merge: the Journal
says so once. If a check
may start long after the others, make it a required one on GitHub: volee never passes
over those. A merge you ask for
yourself is not held by the checks.

## Asking for a fix

`f` opens an empty request: write it, then send it. The findings of the review stay
in the panel of the work, to read before. A live session receives it on its messaging socket; a
stopped one is resumed in the background with it. volee says **delivered** only
when the agent took it, and otherwise **not delivered**, with the text to copy.

Claude Code shows a live session the message as coming from another session,
which volee cannot change: a model may hesitate over a request that contradicts
its task. Nothing is ever typed into the agent's terminal.
