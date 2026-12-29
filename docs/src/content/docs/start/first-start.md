---
title: The first start
description: How volee finds your projects the first time, what the AI that helps it can read, and what is written.
---

The first time you type `volee`, it looks for your projects, then asks you which ones to follow.
An AI can make that list for you. **It proposes, and you decide**: a project is added only when
you validate the list.

You only want to begin? The [First steps](first-steps.md#open-volee-for-the-first-time) are enough. This page
says what happens behind each screen.

## 1. volee looks, without an AI

The first screen, *what it found*, comes from volee alone. It only looks, and asks no AI.

| It looks for | How |
| --- | --- |
| Your tools: Claude Code, git, `gh`, your editors, tmux and the like | Whether the program is there, and its version for some |
| The projects where an AI has worked | A git project that holds a file such as `CLAUDE.md` or `AGENTS.md`, or a folder such as `.claude` or `.codex` |
| The places where Claude Code has worked | The **names** of the folders in `~/.claude/projects`. Never what they contain |
| The folder where you typed `volee` | It is proposed too, if it is a git project |
| Your open sessions | The list Claude Code gives: their name, their folder, their state |
| Your permission mode, and whether volee is connected | `~/.claude/settings.json` ([what it takes from it](#what-volee-takes-from-your-settings)) |

**It does not go through your whole disk.** To find the projects, it starts from your home folder, goes down
four folders at most, and stops at each project it meets. It leaves out hidden folders, `Downloads`, `Library`, your
pictures, your music, and what tools install or build, such as `node_modules`.

It opens none of your code to make this list. And your home folder itself is never proposed.

### What volee takes from your settings

`~/.claude/settings.json` can hold secrets. volee has to read the whole file, and takes four things from it: its own
lines, how many other hooks there are, your permission mode and your language. The rest is not kept, not shown and not
sent. The AI of step 3 is told your permission mode. volee asks it to stay out of this file, and [nothing prevents
it](#what-it-can-read) from opening it with a command.

## 2. You choose the colors, then the connection

Two short screens: a theme, then your choices. [What each choice does](first-steps.md#open-volee-for-the-first-time)
is in the First steps. No AI has been used yet.

<!-- re-read with the next release: the review that is on when the choices were not written. The automatic review is off until you choose it on a new installation, and an installation that already runs keeps it on. When config.lua sets it, the guided start will say
"config.lua says review.auto = false, line 3: kept. The settings (,) change it later". -->

:::caution
**Go as far as `↵` then `y` on *your choices* before you leave.** The *automatic review*, a second AI that reads each
finished work, is not ticked, and this is what keeps it off. If you leave with `esc` before that, it is on: the changes of each finished work
go to Anthropic, and use your quota. Left too early? `,` then *automatic review* turns it off.
:::

## 3. An AI completes the list, if you want

The screen *choose your AI* shows those of your machine. **Only Claude Code can do this today.** volee
also names Codex, Gemini CLI, Cursor, OpenCode and Aider when it sees them, but cannot ask them.

`↵` opens a Claude Code session, on the Sonnet model, and shows it to you. It gets what volee found,
looks for the projects volee missed, and sets apart what looks like a test or a copy. When it is not sure,
it asks you, three questions at most. Or it decides alone, and gives its reason. At the end, it hands over one list, and
`ctrl+q` brings you back to volee, where you read it: once if you wrote nothing, twice if you wrote. Either way, nothing
is written before your `↵` on that list.

![On the screen choose your AI, Claude Code is selected, and Enter opens its session. The session has finished: it proposes shop-api, shop-web and shop-docs, and sets old-test aside, because its README says it is an unused copy. Ctrl+q twice brings back volee, on the screen your projects: three are ticked, old-test has a cross. Enter validates, and the screen your sessions follows.](../../../../public/films/first-start.webp)
*You choose the AI, it proposes three projects and sets one aside, and you validate the list. The wait is cut: the AI looked for about twenty seconds. It says why it sets `old-test` aside in its session, before the list. A real session, in a trial home folder: the paths in `/private/tmp` are its own, and yours would be your folders.*

**The session opens for reading**: the bottom line says *NORMAL*, and your keys stay with volee. To answer one of its
questions, press `i` first, then answer. `↵` alone does nothing there.

**It may ask to run a command**, for example `ps`, which lists the programs that run, to find your other sessions. It is
a question of Claude Code, and yours to answer: *Yes* allows this command once, *No* refuses it. **Do not choose *Yes, and
switch to auto mode*:** Claude Code would then stop asking.

<!-- to try: what the session does after a no to that command. -->

**You would rather not?** `m` does this step by hand, without an AI: you tick the projects yourself.

### What it can read

**volee asks it to read little. Nothing prevents it from reading more.**

- **What volee asks of it:** to open only what describes a project (`README`, `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`,
  `package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod`, and the name of the current branch), and to stay out of keys,
  credentials, `.env` files and `~/.config`. It is an instruction, not a wall.
- **What it can do all the same:** list the names of your files and folders in your home folder, without asking. And
  read, with a command, any file you can read yourself: it has your rights, and your Claude Code settings.
- **What Claude Code asks you:** your yes before a command, unless your settings already allow it. Do not count on that
  question everywhere: according to [Claude Code's rules](https://code.claude.com/docs/en/permissions), a command that
  only reads, such as `grep`, can run without it in the folder where you typed `volee`. **When it asks for a file that
  describes no project, say no.**

One tool is closed for good: the one Claude Code opens a file with. It refuses `.env` files, SSH keys, other key files
(`.pem`, `.key`), `~/.ssh`, `~/.aws`, `~/.gnupg`, `~/.config`, `~/.netrc`, `~/Library` and `~/.claude`, even if you say
yes. **This protects little:** a command does not go through that tool.

<!-- re-read with the next release: the screen of the AI changes its words. At 100x30, in this order:
"↵ opens a session here, in volee. volee asks it to read only the marks of projects. Nothing prevents it from reading
more, with your rights and settings. m does this step by hand, with no AI."
"The marks are README, CLAUDE.md and the like; it is asked to stay out of keys, credentials, .env files and ~/.config.
It has no tool to edit files; Claude Code asks before a command, unless your settings allow it. volee follows the
session here. It uses your account's quota."
"m  no AI: tick the projects yourself"
At 80x24: the first three lines, then "↓ 5 more below".
The session starts in an empty folder of volee's own, wherever volee was typed: "It starts in an empty folder of
volee's own: Claude Code asks once if you trust it." When Claude Code does not start it, the screen says "Not started
yet. Claude Code says: <the whole reason of Claude Code> · It often asks you to trust volee's empty folder first: t
opens Claude Code there, in volee. Answer, close it, and the session starts. m goes on without an AI." The reason seen
for real: "Workspace not trusted. Run `claude` in <folder>/first-start once and accept the trust prompt, then retry."
The keys: "↵ start it again   t open Claude Code there   m by hand   c check again   esc skip". t opens "Trust this
folder?" in volee, with "No, exit" chosen already; after the answer, a window says "the program ended · … esc closes".
Seen for real: No brings back to that screen, Yes starts the session. Not seen: that screen at 80x24. The page will
say: press t once, and volee never answers in your place. -->

<!-- remove with the next release: where to type volee the first time. The session of the AI starts in an empty
folder of volee's own. -->

**So the first time, type `volee` in an empty folder**: there is nothing in it to read. You lose nothing, since the search
for your projects starts from your home folder wherever you type it.

```sh
mkdir -p ~/volee-start && cd ~/volee-start
# Choose "Yes, I trust this folder" with ↓, then ↵. Then leave with /exit:
claude
volee
```

**It says *Workspace not trusted*?** Claude Code starts this session only in a folder you have told it you trust: type
`claude` there once, and choose *Yes, I trust this folder*: `↵` alone can answer *No, exit*. In your home folder, that is not enough, because Claude Code trusts it for one session
at a time.

What it reads goes to Anthropic, through your Claude account, as with any session.

### What it can change

**It has no tool to edit a file.** A command could still change one. It runs two commands of volee without asking: one looks at your machine
again, the other hands over its list. A command that could change something is asked of you first.

One exception, and it is yours: a command that your own Claude Code settings already allow runs without a
question here too.

### What it costs

It uses your Claude quota for as long as it looks: the more folders there are, the more it uses. volee gives no
figure. What volee looks for by itself costs nothing.

**`esc` closes the screen of volee, and the session goes on.** To stop it, select `volee setup` on the main screen, then
press `space`, `a`, `k`, and `y`.

## 4. You validate each project

The screen *your projects* has one line per project, with the reason it is there. In a narrow window that reason is cut:
read it in the session, before you leave it. What the AI proposes is ticked already: **read the list before you press
`↵`**.

| Key | What it does |
| --- | --- |
| `space` | Takes the project, or leaves it. It takes back one marked `✗` too |
| `Z` (`shift` and `z`) | Ignores it, or takes it back. A `✗` marks it: volee will hide its sessions, and their requests stay in their own terminals |
| `↵` | Validates the whole list |
| `esc` | Leaves without adding a project |

An AI may propose to ignore a project: look at the `✗` too.

## 5. volee proposes a role for each session, and a lead

If sessions are open, or if you have no lead, the screen *your sessions* follows.

- **For each open session**, under *PROPOSED BY THE AI*, the AI proposes a [role](../guides/roles.md), with the reason: lead, coordinator,
  worker, or *on its own*. `←` and `→` change it, `space` leaves the session without a role. The session goes on: only
  its place in volee changes.
- ***Create your lead***, under *YOU HAVE NO LEAD YET*, is ticked, but **a lead is optional**: `space` unticks it, volee works as well without one,
  and you can start one any day. A
  [lead](../guides/work-with-a-lead.md) is an agent you talk to, and that hands out work to others. It starts at once and
  uses your quota. It looks for what is left lying around: sessions with no role or that are over, copies and
  branches whose work is already merged. Then it asks you what to do with them. It is told to delete nothing without your yes.

`↵` applies what is ticked. `esc` goes on without any of it.

## What is written, and when

| When | What | Where |
| --- | --- | --- |
| As soon as volee starts | Its own memory and its logs | `~/.local/state/volee/daemon` |
| You open the session of the AI | The instructions volee gives it, then the list it proposes | The same folder |
| `↵` then `y` on your choices | The connection, if it is ticked | `~/.claude/settings.json`: only [volee's lines](../reference/agents.md#what-volee-writes-in-its-settings) are added |
| The same | Your theme, the automatic review, and a `config.lua` for you to fill if there is none | `~/.config/volee` |
| `↵` on your projects | The name and the place of each one you took | `~/.config/volee/repos.json` |
| The same, and `↵` on your sessions | The projects you ignore, and the roles | volee's memory |

**Nothing is written in your projects**, and your code and your branches stay as they are.

## Do it without an AI

On *choose your AI*, press `m`. You get the same list, made only of what volee saw by itself, and you tick
the projects. The projects where Claude Code has worked are ticked already.

From a terminal, one project at a time, with its folder:

```sh
volee repos add ~/practice
```

## Do it again, or undo it

- **Again**: `space`, `u`, `s`. It shows your projects, then those it sees and that you have not
  added. `space` adds one, `x` takes one out, `s` asks the AI again.
- **From a terminal**: `volee setup` does the same search, and `--model` chooses the model of the AI.
  `volee setup --detect` only prints what volee sees.
- **Take out a project**: `volee repos rm <name>`. The project itself is not touched.
- **Stop ignoring one**: `P` (`shift` and `p`), then `z` on its line.
- **Change the role of a session**: `L` (`shift` and `l`).

**To undo everything**, three commands. Your agents go on, and your projects are not touched:

```sh
# Takes volee's lines out of Claude Code's settings:
volee agents remove
# Stops volee:
volee daemon stop
# Erases your choices and its memory:
rm -r ~/.config/volee ~/.local/state/volee/daemon
```

[To remove the program too](security.md#remove-everything).

## Next

[First steps](first-steps.md): answer an agent, give it something to do, and merge its work.
