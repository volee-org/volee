---
title: The AI review and the explanation
description: What the AI review and the explanation of a change are for, when each starts, what each may do, what leaves your machine, and how to turn them off.
---

When an agent has finished work, you read its change before you merge it. volee can ask a second AI for two kinds
of help with that reading. **The AI review** looks for defects in the change. **The explanation** says what the
change does and where to look first. Both are opinions of a model, and are said to be: neither decides, merges or
blocks anything, and you still read the change.

Each starts when you ask, or by itself each time an agent finishes a work, if you turn that on. On a new
installation, neither starts by itself.

Both are asked of one kind of session, which this page calls the review session: a session of Claude Code that
volee starts by itself, apart from the agent that wrote the code.

## In short

| What | The AI review | The explanation |
| --- | --- | --- |
| When it starts | When you press `r`. By itself on each finished work only if you turned *automatic review* on | When you press `a`. Ahead of time only if you set *explanation of a change* to more than *only on a key* |
| On a new installation | Only when you ask | Only when you ask |
| What it may do | Read the change and the files of the agent's folder. No shell, no tool that writes | The same |
| What leaves your machine | The change, and the files the session opens, go to Anthropic through your Claude account | The same |
| What it uses | Your Claude quota | Your Claude quota. The time and the tokens are said before you ask, not when it is written ahead of time |
| How to turn it off | `review = { enabled = false }` in `config.lua`: no review at all, not even with `r` | Leave the setting on *only on a key*, and do not press `a` |

<!-- film: the explanation with its drawings, then the AI review, in the review window -->

## The AI review

### What it is for

It is a second pair of eyes on a finished change, before yours. It looks for defects of correctness that the
change adds: code that does the wrong thing for some input, a check that is missing, a rule of your project's own
instructions that the change breaks. It is asked not to report style, naming or taste, nor what was there before.

It may miss something, and it may be wrong. What it finds is shown as `an opinion, never a gate`.

### Who the reviewer is

Not the agent that wrote the code, and not a session you see in your list of agents. For each review volee runs
Claude Code once, without a screen (`claude -p`), in the folder where the agent worked, on your own Claude
account. That session gets a request that volee writes, and ends when it has answered.

- **Its model** is the one of your [rules](../reference/rules.md#review): `haiku` unless you change it.
- **One reviewer reads quickly**: one pass over the change, six findings at most.
- **A second reviewer reads thoroughly** when the risk of the change is high: it reads every changed file whole,
  and gives twelve findings at most. How many reviewers there are is in the same rules: `reviewers` and
  `high_reviewers`. [What makes a change high risk](../reference/rules.md).
- **Its limits:** one review at a time, five minutes for each reviewer, and a ceiling of one dollar on what one
  session may use, far above what a session of the small model uses. They are
  [`review.concurrency` and `review.timeout`](../reference/settings.md#review); the ceiling is not a setting.

This is not `/code-review` of Claude Code, which you can still run yourself in a session of your own.

### When it starts

- **When you ask.** `r` on a finished work, in the tree, in To review (`R`) or on the open work. In the review
  window (`d`), `r` first shows what it would use, and nothing leaves before `↵`.
- **By itself, only if you turned it on.** With *automatic review* on, a review starts, and the change is sent, as
  soon as an agent has finished work, that is, as soon as its branch has commits that its base does not have. It is
  the line *automatic review* of the settings (`,`), or `review = { auto = true }` in `config.lua`.
- **On a new installation it is off.** An installation from before 0.31.0 keeps it on until you change it.
- **Once for a commit.** A commit that was reviewed is not reviewed again: what was found is kept for it. When the
  agent commits again, it is a new change to review.

### What it can do, and what it cannot

It reads. That is held by what the session is given, not by what it is asked:

| It cannot | Because |
| --- | --- |
| Run a command, or your tests | It has three tools, `Read`, `Grep` and `Glob`, and no shell |
| Change, create or remove a file | It has no tool that writes |
| Reach the network, or call a tool of an MCP server | It has no network tool, and the tools of MCP servers are refused |
| Merge, approve or decide | volee only stores its answer as findings. Nothing reads them to decide |
| Load a settings file written by the agent it reviews | Only your own Claude Code settings are loaded, and every hook is off in that session |

volee reads the commits and the diff with git itself, and gives them to the session as data. So the session reads
no more history than the commits of the change.

It has been so since 0.34.0. From 0.19.0 to 0.33.0 the review session had a shell limited to git commands:
[if you use an older version, update](../start/security.md#from-0190-to-0330-update-if-you-use-the-ai-review).

Two things are measured and not promised. That the session cannot read outside the folder it runs in was measured
on Claude Code 2.1.358, and no option of Claude Code promises it. The MCP servers of your account are listed to the
session, and were not called in two tries.

### What leaves your machine, and what it uses

The session runs on your Claude account, so what it reads goes to Anthropic, as for any session of Claude Code.
Nothing goes to us: volee has no server.

- **The request of volee**, with the commits of the change and its diff.
- **The instructions of your project**: the root `CLAUDE.md` and `AGENTS.md` of the base branch, and the files they
  name with `@`.
- **Every file the session opens** in the folder of the agent, to read around what changed.
- **Your own Claude Code settings and instructions**, which every session of yours loads.

It uses your Claude quota. A change too large for one request is not sent whole: the answer names the files that
were left out.

### Where its findings are

Each finding is one line: a file and a line number, `important` or `nit`, what is wrong and the fix in a few
words. volee checks every place against the commit.

- **On the open work** (`o` on a finished work), under `AI REVIEW · an opinion, never a gate`, with the model that
  answered. Where you merge, one line says how many things the review found.
- **In the review window**, on `r`.
- **From a shell**, `volee review <agent> --explain --with-review` asks for the review in the same session as the explanation.

The line of the review says where it is: `not asked yet (r asks)`, `running…`, `found nothing`,
`skipped by the rules`, `failed (r asks again)`, or `switched off (review.enabled in config.lua)`. When nothing is
found, it says what was read.

What you do with a finding is yours: read the line it names, write a remark there (`c` in the review window) and
send your remarks as [a fix request](read-and-merge.md#ask-for-a-fix), or leave it. volee does not send the AI
review to the agent, and nothing waits for an answer to a finding.

### Turn it off

| You want | Do this |
| --- | --- |
| No review unless you press `r` | Nothing on a new installation. Else turn *automatic review* off in the settings (`,`), or `review = { auto = false }` |
| No review at all, not even with `r` | `review = { enabled = false }` in [`config.lua`](../reference/settings.md#review) |
| No review for one project | `reviewers = 0` in [its rules](../reference/rules.md#review). The line then says `skipped by the rules` |

## The explanation of a change

It says a change before you read its diff: what changes, why, at most five places to look at first, what is not in
it. When it helps, it adds one path through the code.

### What volee draws, and what the AI writes

The explanation has three parts, and `h` `l` go from one to the next.

| Part | Who makes it | From what |
| --- | --- | --- |
| The text: `WHAT CHANGES`, `WHY`, `LOOK AT FIRST`, `NOT IN IT` | The AI | The change, and the files it opens |
| The parts touched: one box for each part of your project the change touches, and the links between them | volee, with no model | git, and the files that describe your project, such as a `package.json` |
| The flow: one path through the code, step by step | The AI | The same as the text |

volee checks what it can of what the AI wrote. Each place to look at must be a file and a line of that commit. Each
step of the path must have its name on that exact line: a step that is not found is kept, drawn dotted and counted,
as in `7 of 8 links found`. A path whose steps all exist can still forget the one that matters.

In the parts touched, no file of the change is left out: those that are in no part have a box of their own.

### When it is written

- **When you ask.** `a` in To review or in the review window. The first screen lists three asks: the explanation
  and the review in one pass, the explanation alone, the review alone. Each says the seconds to wait, then the
  tokens it reads and writes, measured on your own machine once it has run some. Nothing leaves before `↵`. `ctrl+x`
  stops a writing.
- **Ahead of time, only if you chose it.** The line *explanation of a change* of the settings has three values:
  *only on a key*, when the work touches several parts, or always. In the last two, the change is sent when the
  work finishes, and nothing is asked of you then. It is [`review.explain`](../reference/settings.md#review) in
  `config.lua`, and `on_a_key` unless you change it. Ahead of time it shares one session with the automatic review:
  never two sessions for one commit.
- **From a shell.** `volee review <agent> --explain`; `--price` says what it would use, and asks nothing.
- **Not above 250 KB of diff.** Nothing is asked then, and volee says so.

Only you ask or change that setting, and only you stop a writing. An agent can read an explanation that is written.

### Its language

It is written in the language of the AI: the one you chose at the first start, or a guess, said to be one. The line
*language of the AI* of the settings (`,`) changes it, and so does
[`volee language`](../reference/commands.md#the-language-of-the-ai). Names of the code are never translated.

When the answer came back in another language, the explanation says so: your own Claude Code instructions can win
over the request of volee. volee's own screens stay in English.

### What it sends, what is kept

It is the same session as the review, with the same tools and the same limits: what leaves your machine is
[the same](#what-leaves-your-machine-and-what-it-uses).

An explanation is kept for the commit it was written for, in a file beside volee's database. Opening it again
asks nothing and uses nothing. After one more commit it is still shown, said to be of the older commit, until you
ask again. Once written, it says what it really used and which model answered.

### It explains, it proves nothing

The text is the opinion of a model. It did not run the code or the tests. Use it to know where to start, then
[read the change](read-and-merge.md).

## Known limits of 0.34.0

volee is [in beta](../start/what-volee-is.md#volee-is-in-beta), and these are known:

- In the drawing of the parts, the word of an arrow may be cut, and a part that is not touched but depends on a
  touched one is not drawn.
- In French, a line of an explanation may begin with `:`, and names of the code keep their backticks in the text a
  session wrote.
- `u` takes the last answer back in To review, and chooses one or two columns in the review window.
- That the review session reads nothing outside its folder is measured, not promised: see
  [above](#what-it-can-do-and-what-it-cannot).
