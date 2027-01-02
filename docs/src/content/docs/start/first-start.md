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

Before anything else, volee asks one thing: the language you want the AI to write to you in. The field holds a
guess, taken from the language setting of Claude Code, or else English. `↵` keeps what is written, and `esc`
passes: the guess then stays a guess. It is the language of your agents, of the review and of the explanations. The
screens of volee stay in English. [Change it later](../guides/make-it-yours.md#the-language-of-the-ai)

The next screen, *what it found*, comes from volee alone. It only looks, and asks no AI. If it says *claude is not
on the PATH*, `↵` goes no further: [install Claude Code, then press `c`](../guides/troubleshooting.md#the-first-start-stays-on-what-it-found).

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
sent. The AI of step 3 is told your permission mode, and [volee refuses it this file](#what-it-can-read).

## 2. You choose the colors, then the connection

Three short screens. No AI has been used yet.

- **A theme.**
- **Good practice**, asked once: what volee may do by itself with your agents. The cursor starts on *volee
  proposes*, so `↵` alone never lets volee act without you. [What each answer
  means](../guides/good-practice.md)
- **Your choices**: the connection to Claude Code, which is ticked, and the automatic review, which is not.
  [What each one does](first-steps.md#open-volee-for-the-first-time)

The *automatic review* is a second AI that reads each finished work, on your quota. **On a new installation it is
off until you tick it**, here or later with `,`. If you leave with `esc` before this screen, it stays off. An
installation that already ran it keeps it on.

If your `config.lua` already sets one of these, the screen says so and keeps it: `,` changes it later.

## 3. An AI completes the list, if you want

The screen *choose your AI* shows those of your machine. **Only Claude Code can do this today.** volee
also names Codex, Gemini CLI, Cursor, OpenCode and Aider when it sees them, but cannot ask them.

`↵` opens a Claude Code session, on the Sonnet model, and shows it to you. It gets what volee found,
looks for the projects volee missed, and sets apart what looks like a test or a copy. When it is not sure,
it asks you, three questions at most. Or it decides alone, and gives its reason. At the end, it hands over one list, and
`ctrl+q` brings you back to volee, where you read it: once if you wrote nothing, twice if you wrote. Either way, nothing
is written before your `↵` on that list.

![A film made with volee 0.30.0. On the screen choose your AI, Claude Code is selected, and Enter opens its session. The session has finished: it proposes shop-api, shop-web and shop-docs, and sets old-test aside, because its README says it is an unused copy. Ctrl+q twice brings back volee, on the screen your projects: three are ticked, old-test has a cross. Enter validates, and the screen your sessions follows.](../../../../public/films/first-start.webp)
*You choose the AI, it proposes three projects and sets one aside, and you validate the list. The wait is cut: the AI looked for about twenty seconds. It says why it sets `old-test` aside in its session, before the list. A real session, in a trial home folder: the paths in `/private/tmp` are its own, and yours would be your folders. The film was made with volee 0.30.0. Today the guided start asks two things more before this screen: the language of the AI, first of all, and what volee may do by itself. And the first time, Claude Code usually asks whether to trust volee's empty folder before the session opens: `t` opens it there, you say yes, and the session starts. The rest is as the film shows.*

**The session opens for reading**: the bottom line says *NORMAL*, and your keys stay with volee. To answer one of its
questions, press `i` first, then answer. `↵` alone does nothing there.

**It starts in an empty folder of volee's own**, wherever you typed `volee`. Claude Code may ask once whether you
trust that folder. The screen then says *Not started yet*, with the whole reason Claude Code gave. `t` opens the
question inside volee: answer it, close, and the session starts. **volee never answers in your place.**

**You would rather not?** `m` does this step by hand, without an AI: you tick the projects yourself.

### What it can read

**What this session does without you is a short list, and volee refuses the rest.** It does so with a hook given
to this session only, whatever your own Claude Code settings allow. Nothing is written in a settings file of yours.

What goes through:

- **The names of your files and folders**: a plain `ls`, and a search by name under your home folder.
- **The files that describe a project**, read whole: `README`, `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`,
  `package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod`, and the name of the current branch. Only under your home
  folder, and never in `~/.claude`, `~/.ssh`, `~/.aws`, `~/.gnupg`, `~/.config` or `~/Library`.
- **Two commands of volee**: one looks at your machine again, the other hands over its list.
- **A question to you.**

Anything else is refused, not asked: another command, a command with a pipe, another file. The session is told why,
and told to say it to you. It loads none of your MCP servers.

What stays open, and is worth knowing before you say yes:

- It sees the names of your files. A secret written in a file name is seen.
- A file that describes a project is read whole. A secret written in a `README` or a `package.json` is read.
- Settings imposed by an organisation can turn hooks off. volee cannot see that from outside the session.
- A project outside your home folder is not read: add it by hand.

What it reads goes to Anthropic, through your Claude account, as with any session.

### What it can change

**It has no tool to edit a file**, and the hook refuses every command but the two of volee and a plain `ls`. Those
two change nothing in your projects: nothing is written before your `↵` on the list.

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
  worker (each of the three is an agent: only its role changes), or *on its own*. `←` and `→` change it, `space` leaves the session without a role. The session goes on: only
  its place in volee changes.
- ***Create your lead***, under *YOU HAVE NO LEAD YET*, is ticked, but **a lead is optional**: `space` unticks it, volee works as well without one,
  and you can start one any day. A
  [lead](../guides/work-with-a-lead.md) is an agent that talks with you and follows everything: it hands out work to others. It starts at once and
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
| `↵` on the language, and on good practice | The language of the AI, and what volee may do by itself | volee's memory |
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
