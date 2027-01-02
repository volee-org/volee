---
title: Is it safe?
description: What volee reads, writes and sends, what it never does, and what it cannot prevent.
---

In a hurry? Read the table. And you can always [remove everything](#remove-everything).
This page is about volee with Claude Code.

An older version, from 0.19.0 to 0.33.0, with the AI review in use:
[update](#from-0190-to-0330-update-if-you-use-the-ai-review).

## In short

| Your question | The answer |
| --- | --- |
| Can it allow a command without me? | **No.** Silence is never a yes, and when an agent tries to answer for you, volee refuses |
| Does it send my code somewhere? | **Yes, to Anthropic, through your own Claude account.** Without being asked: the beginning of each agent's task. The changes themselves, when you ask for an AI review or an explanation, or each time a work finishes if you turned that on: on a new installation, neither starts by itself. Never to us: volee has no server |
| Can it merge without me? | **Not by itself, unless you turn it on**, project by project. Then low risk changes, or more if your own rules say so; never one rated high. It waits for the checks of the pull request on your [code host](../reference/code-hosts.md), and is refused when one fails or cannot be read. A check that appears more than a minute after the others passed is not waited for, unless it is required there: make the ones that count required, for the branch you merge into |
| Can an agent merge? | **Yes, a lead**: an agent that talks with you and follows everything, for the work under it only. It is told to do so only when you ask, and volee cannot check that you did |
| Can someone on the network reach it? | **No.** It listens on your machine only |
| Does it stop an agent that goes wrong? | **No.** volee is not a sandbox. See [what it cannot prevent](#what-volee-cannot-prevent) |

**If you do not answer, nothing is decided**, unless you let a lead answer questions for
you: that is off, and never covers a permission. The agent asks in its own terminal too,
and goes on asking there if volee stops or breaks down.

*How to check: with an agent waiting for a permission, run `volee daemon stop`. It stops the
daemon, the part of volee that listens in the background. The request is still in the agent's own
terminal.*

## What leaves your machine

volee has no account, no usage statistics and no update check. But it runs three
programs that use the network, with your sign-ins: `claude`, `gh` and `git`.

| What goes | When | To stop it |
| --- | --- | --- |
| **To Anthropic:** the beginning of an agent's task, to write the line that says what it is for | **On.** Once per agent, again if its task changes | `descriptions` below |
| **To Anthropic:** the changes of a finished work, for a review or an explanation by a second AI | When you ask. By itself only if you turned it on: on a new installation, neither starts by itself. An installation older than 0.31.0 keeps the review on | *automatic review* and *explanation of a change*, in the settings |
| **To Anthropic:** a report, a message, your opinion or the next task, to an agent at rest | When an agent it is in charge of ends or asks, when somebody writes to it, when you answer | *reports*, in the settings, for the reports only |
| **To Anthropic:** the names and places of your projects, and what the AI of the first start opens: the files that describe a project, such as its README. [A hook of volee refuses the rest](#what-the-ai-sessions-of-volee-may-do) | Only if you accept [help the first time](first-start.md#3-an-ai-completes-the-list-if-you-want) | Press `m` on that screen: you do the same by hand, without an AI |
| **To GitHub:** questions about your pull requests, and the merge of one | While agents work on branches; when you merge | Without `gh`, nothing goes there, and volee cannot merge a project that is on GitHub. [On another host](../reference/code-hosts.md), it never merges |
| **To where your project is hosted:** a `git fetch`, and the list of its tags | Before volee starts an agent; while a mission, a goal and its agents, prepares a version | No setting |

All that goes to Anthropic uses your Claude quota. A description is one short call to a small model; a review or an
explanation reads the whole change, and volee says what an explanation costs before you ask. Nothing is said before
those that start by themselves. When you change the model of an agent, its whole conversation is sent again, one
time: the longer it is, the more quota that uses.

The review and the reports are in volee's settings: press `,`. The change counts immediately. The
descriptions are turned off in `~/.config/volee/config.lua`, then with `volee daemon
stop`. All three can be written there. What you choose in volee wins over its line: both are shown, `r` goes back
to the file, and volee never writes that file.

```lua
return {
  descriptions = { model = false },
  review = { auto = false, explain = "on_a_key" },
  reports = { wake = false },
}
```

volee never runs `git push`. Your agents can, as they could without volee.

## What the AI sessions of volee may do

volee starts Claude Code sessions of its own for three things. What they read goes to Anthropic.

- **The review and the explanation of a change.** Since 0.34.0 it is one kind of session, and it only reads: three
  tools (`Read`, `Grep`, `Glob`), no shell, no tool that writes, no network tool, no tool of an MCP server, hooks
  off, and a ceiling on its cost. volee reads the commits and the diff itself and gives them in the request, as data
  written by others. Only your own Claude Code settings are loaded, never those of the copy it reads, and the
  instructions of the project are those of the branch you merge into. It does not run your tests.
  - That it cannot read outside the copy it reviews is measured on Claude Code 2.1.358. No option of Claude Code
    promises it.
  - The MCP servers of your account are listed to the session. They were not called in two tries.
  - An order planted in a diff was not followed in the trials. That is a measure, not a guarantee.
- **The AI of the first start, if you accept it.** Since 0.32.0 it has four tools and no MCP server, and a hook of
  volee judges each of its tool calls before your own settings are read. It lists folders, reads the files that
  describe a project under your home (`README*`, `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`, `.git/HEAD`, `package.json`,
  `Cargo.toml`, `pyproject.toml`, `go.mod`) and runs two volee commands. Anything else is refused, and a hook that
  fails refuses.
  - It does see the names of your files and folders, and it reads those files whole.
  - Settings imposed by an organisation can turn hooks off.
  - `m` on that screen does the step with no AI.
- **The line that says what an agent is for.** One short call to a small model, with no tool.

## What it reads and writes

**It reads** what your agents tell it (your prompts, their commands and the files
they touch), Claude Code's record of each session, your projects through
`git`, and the list of running programs. It reads an agent's screen only while you
have it open.

**It writes:**

- `~/.claude/settings.json`: its own lines, when you say so. The rest is kept. It makes no backup; to have one: `cp ~/.claude/settings.json ~/.claude/settings.json.bak`
- `~/.config/volee`: what you choose in volee, and a `config.lua` for you to fill, if there is none. It never changes yours.
- `~/.local/state/volee/daemon`: its memory. **It holds your prompts and your agents' commands, not encrypted**. Only your user can open it.
- `.claude/worktrees`, in your projects: the copies agents work in, each with its branch.

**Your local secrets can end up in an agent's copy**, where the agent can read them. Files that git
ignores come into it in two ways:

- **you tick them**, one by one, such as `.env.local`;
- **your project lists them** in a file named `.worktreeinclude`. Those are copied without a question:
  look at that file before you start an agent in a project you do not know.

volee refuses the ones whose **name** says production, key or certificate. It does not look inside.

Its detailed memory is erased after 14 days. [What it keeps, and for how
long](../reference/promises.md#what-it-keeps-and-for-how-long)

*How to check: `volee agents setup --dry-run` says what would be written.*

## What volee cannot prevent

- **An agent doing harm with what it is allowed.** Its own permissions decide
  that. In a [mode](../reference/agents.md#permission-modes) that grants them without asking, such as
  Claude Code's `auto`, volee sees no request. [What protects you then](../guides/who-does-what.md#what-volee-does-not-control)
- **An agent starting others.** Any agent can start one through volee, and that
  spends your quota. No setting prevents it today. Those that hand out work are told not
  to go over three at once without your yes; volee does not check it.
- **An agent working around a refusal.** A no stops that request. It may try
  something else.
- **A program built to deceive.** If it runs as you, it can pass for you.
- **A review that misses something.** It is an opinion. So is the risk level, which
  follows simple rules: the size of a change, the files it touches.
- **A program that the git configuration of a project names**: a filesystem monitor, a filter, an ssh command, a
  hook. git runs it when volee reads the state of that project, as any git does there. volee does not switch them
  off yet, except for what the review reads. It is a known limit of 0.34.0.
- **A forged release.** The installer checks that the file arrived whole, if your machine has
  `sha256sum`. Releases are not signed.

volee is [in beta](what-volee-is.md#volee-is-in-beta), and only its latest version gets security fixes. Found
a problem? [Report it privately](https://github.com/volee-org/volee/security/advisories/new).

## What it never does, and the exceptions

- **It starts no new agent on its own.** It can wake one that exists. To change the settings of an
  agent, it has to stop it, then start it again: it does so when you ask. A lead can ask for it too,
  for the model and the effort (how long the agent thinks). And it runs `claude` for a moment, without its editing tools, to write a
  description, a review or an explanation.
- **It never types into an agent.** Except your own keys, once you have chosen to
  write in its conversation. Opening it only reads. A message you send it, or the report of another agent,
  is not typed: volee hands it to Claude Code, and a text you had begun at the agent's prompt stays as it is.
- **It never runs a command it suggests.** It writes it; you press Enter.
- **It never prepares a project without your yes**, to install its packages for
  example. You agree to exact commands, not to all they may do.
- **It never forces the removal of a copy.** What is not committed keeps it there.
  Files that git ignores do too, unless you accept to lose them, or a build makes them
  again: volee looks for the file that shows it, such as `Cargo.toml` beside `target`.
  **What you put yourself in such a folder goes with it**, so keep nothing of yours there.
- **It never deletes a branch on your code host.** On your machine it deletes only
  branches it made, in three cases: their work is proven to be in the branch you merge into; an agent's
  work is proven to be in the branch of its mission; or nobody used them.
- **It never cuts an agent by force.** It asks the agent to quit, when you say so. In four cases it does
  so without asking you:
  - Claude Code started a copy of a session by mistake: volee stops the copy;
  - the work of an agent is delivered, and the agent in charge of it says so: it stops, with the programs it left;
  - a lead changes the model or the effort of an agent, which comes back on the same conversation;
  - a lead closes a mission: its agents stop, with the programs they left.

[Each promise in detail](../reference/promises.md)

## Who can say yes

volee looks at which program is asking. In doubt, it does not take it for you.

- **You alone** allow a command, change what an agent may do, and give an opinion.
- **A lead** may merge the work of the agents under it, and change their model or their effort. It may
  close a mission under it, or one with no running lead above it. It never allows a command. It may answer
  the questions of its agents only if you turned that on: its yes then counts as yours, even to publish.
- **Any agent** can start another one.

You need no lead. The whole table: [Work with a
lead](../guides/work-with-a-lead.md#what-a-lead-may-do-in-your-place).

## From 0.19.0 to 0.33.0, update if you use the AI review

From 0.19.0 to 0.33.0, the session that reviews a finished work had a shell limited to git commands, and it read
the settings of the copy it reviewed. A project whose own configuration names a program could make that session run
it, and the session could read or write a file outside the copy. It takes a project, or an agent working in it,
that sets such a configuration, and a review of that work: asked with `r`, or by the automatic review. No use of it
is known.

- **Who should update:** everybody who uses the AI review, by its key or by the automatic review.
- **How:** [update](../reference/update.md) to 0.34.0 or later, restart the daemon (`volee daemon stop && volee
  daemon start`), then quit and run volee again in every window. `volee --version` says which version you have.
- **What else it repairs:** in 0.33.0 the findings of a second reviewer, which a high risk change has, were not
  read, and the review showed fewer findings than were found.

Only the latest version gets security fixes.

## Remove everything

First, take volee's lines out of your agent's settings, while volee is still there, and check that they
are gone:

```sh
volee agents remove
volee agents status
```

The second command says `claude: found, missing`. *Found*: Claude Code is there. *Missing*: volee's lines
are no longer in its settings. If you had connected a single project, also run
`volee agents remove --project <its folder>`.

Then stop volee and delete it. If `command -v volee` shows another place than `~/.local/bin/volee`, put
that one after the first `rm`.

```sh
# Only if you had it start with your computer:
volee daemon uninstall

volee daemon stop
rm ~/.local/bin/volee
rm -r ~/.config/volee ~/.local/state/volee/daemon
```

The installer also leaves a line in your shell files, and a few small files, and you may have added the file that completes commands with
tab:

<details><summary>Remove what the installer and tab completion left</summary>

In `.profile`, `.bashrc`, `.bash_profile`, `.bash_login`, `.zshrc` or `.zshenv`,
delete the line that mentions `volee-cli`. Then:

```sh
rm -r ~/.config/volee-cli
rm -f ~/.config/fish/conf.d/volee-cli.env.fish
```

The completion file, if you made one, is where you wrote it. With [our
commands](installation.md#complete-the-commands-with-tab):

```sh
rm -f ~/.config/fish/completions/volee.fish
rm -f ~/.local/share/bash-completion/completions/volee
rm -f ~/.zfunc/_volee
```

With zsh, you can also take the two lines about `~/.zfunc` out of `~/.zshrc`, if nothing else uses them.

</details>

**What stays, because it is yours:** your projects, the copies agents worked in and
their branches, your agents' sessions, and agents still running.
