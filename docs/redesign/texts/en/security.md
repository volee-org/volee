<!-- Page 6 of plan.md. Facts: sections 1 to 8. True of 0.26.0; section 9 of facts.md
     says what to change for the later versions. Checks to run before publishing:
     ../to-try.md -->

# Is it safe?

volee watches programs that change your code. You should know what it does to
your machine before you install it. This page says it, with its limits. After
each part, a way to check it yourself.

## In short

| Your question | What answers it | As installed |
| --- | --- | --- |
| Can it allow a command without me? | volee refuses an agent that tries to answer a permission, and silence is never a yes | Always |
| Can it merge without me? | By rules you write, for low risk changes, in the projects you name | Off |
| Can an agent merge? | Only a lead, a session you made the head of others, and only the work done under it | [If you have a lead](#who-can-say-yes) |
| Can a project loosen my rules? | A project's own rules can only make volee stricter, unless you say that you trust it | Not trusted |
| Can someone on the network reach it? | It listens on your machine only | Always |
| Does it send my code somewhere? | Not by itself. It runs `claude`, `git` and `gh`, which do | [See the list](#what-leaves-your-machine) |
| Does it contain an agent that goes wrong? | **No.** volee is not a sandbox | [See the limits](#what-volee-cannot-prevent) |

## What it reads

- **What Claude Code tells it**: your prompts, the commands and files your agents
  use, when they start, ask and stop. This covers every session of your account
  once you have connected Claude Code.
- **Claude Code's record of a session**, to sum up finished work.
- **Your projects**, through your own `git`: branches, commits, changes.
- **Pull requests**, through your own `gh`. volee never sees your GitHub token.
- **The list of running programs**, to know which terminal an agent is in and who
  is calling volee.
- **An agent's screen**, only while you have it open in volee.

The first time, volee also looks for your projects: it goes through your home
folder, four levels deep, for the names of folders and the marks of a project.

*How to check: `volee setup --detect` prints what this first look finds, and
writes nothing.*

## What it writes

| Where | What | When |
| --- | --- | --- |
| `~/.claude/settings.json` | Its own lines, which let Claude Code tell volee what happens. The rest of the file is kept. No backup copy is made | When you run `volee agents setup`, or say yes the first time |
| `~/.config/volee` | Your settings | When you choose them |
| `~/.local/state/volee/daemon` | Its memory: events, decisions, messages | While it runs |
| Your projects | Copies of a project for agents to work in (git worktrees, in `.claude/worktrees`) and their branches | When you, or one of your agents, start one through volee |

**Its memory holds your prompts and your agents' commands, not encrypted.** Only
your user can open that folder. The events are erased after 14 days; a summary of
each session and the record of decisions stay.

volee starts with your computer only if you ask: `volee daemon install`.

*How to check: `volee agents setup --dry-run` says what would be written.
`ls -la ~/.local/state/volee/daemon` shows the folder and who can open it.*

## What leaves your machine

volee has no server, no account, no usage statistics, and does not look for
updates. But it runs three programs that do talk to the network, with your
sign-ins: `claude`, `gh` and `git`. Here is when it runs them by itself.

| What goes | To whom | When | To stop it |
| --- | --- | --- | --- |
| The beginning of an agent's task (1,500 characters at most), to write the line that says what the agent is for | Anthropic, through `claude` | **On.** Once per agent, and again if its task changes | `descriptions = { model = false }` |
| The changes of a finished work, for a review by an AI | Anthropic, through `claude` | When you ask. By itself too, unless you left that choice unticked the first time or turned it off | `review = { auto = false }` |
| Names and places of your projects, and files such as their README | Anthropic, through `claude` | Only if you accept help the first time | Say no: you do the same by hand |
| A report, a message or the next task, to an agent at rest | Anthropic, through that agent | When an agent under it ends or asks, or when you write to it | `reports = { wake = false }` keeps reports for its next turn |
| Questions about your pull requests | GitHub, through `gh` | While agents work on branches | Without `gh`, there are none |
| A fetch from `origin`, and the list of its tags | Where your project is hosted, through `git` | Before volee starts an agent; and while a mission prepares a version | No setting |

The settings go in `~/.config/volee/config.lua`; run `volee daemon stop`
afterwards.

volee never runs `git push`. An agent can, like in any Claude Code session.
Merging a pull request changes it on GitHub, of course.

volee listens on `127.0.0.1`, which other machines cannot reach, and asks for a
secret kept in a file only you can read.

*How to check: with volee running, `lsof -nP -iTCP -sTCP:LISTEN | grep volee`
shows the address it listens on.*

## What it never does, and the exceptions

- **It never starts a new agent on its own.** You do, or one of your
  agents does, with volee's command. Exception: it can wake an existing agent, to give it a message, a
  report or its next task.
- **It never types into an agent.** Exception: your own keys, in an agent's
  screen you opened.
- **It never runs a command it suggests.** It writes it in a terminal; you press
  Enter.
- **It never runs a project's preparation commands without your yes.** A new copy
  of a project often needs one, to install its packages for example. volee shows
  you the exact commands; until you agree, they do not run and the agent starts
  without them. Your yes is for those commands, and for the files volee knows can
  change what they do, such as the list of packages. If one of them changes, it
  asks again. That list of files cannot be complete, so agree only for a project
  you trust.
- **It never removes an agent's copy of a project by force.** A change that is not
  committed, a file git does not know, a program still in it: it stays. You alone
  can accept to lose files that git ignores.
- **It never deletes a branch on GitHub.** On your machine, it deletes one in two
  cases: when you close a mission, a branch it made and whose work it has proven
  is in the base; or a branch it had just made and nobody used. For the first,
  its record gives the command that brings it back.
- **It never kills an agent.** It asks it to stop: when you confirm it, when a mission
  is closed, or when the agent above it says that its work is delivered.
- **It never merges a high risk change by itself**, whatever your rules say.

## Who can say yes

volee looks at which program is asking. An agent that uses volee's commands is
recognised as an agent, and in doubt it is not taken for you.

| | You | A lead, the session you let hand out work | Any other agent |
| --- | --- | --- | --- |
| Allow a command | Yes | No | No |
| Answer another agent's question | Yes | Only if you turn it on, and only for agents under it | No |
| Merge | Yes | Work under it, if its last tests and checks did not fail | No |
| End an agent whose work is delivered, and put its copy away | Yes | One under it | Only the coordinator of its mission |
| Close a mission | Yes | One under it, or that no other lead has | No |
| Start an agent | Yes | Yes | **Yes** |

A lead is told to merge, or to close, only when you ask it to. volee cannot check
that you did: it writes down who merged. If you do not want this, have no lead:
volee works without one.

You are not held to the lead's rules: volee shows you a failing check, and lets
you merge.

**If you do not answer**, nothing is decided. volee keeps a permission for one
hour and a question for a day. Claude Code shows its own window all that time, and
keeps it afterwards. If volee stops or breaks down, it is the same: Claude Code
asks in its terminal, as if volee were not there.

*How to check: with an agent waiting for a permission, run `volee daemon stop`.
The request is still in Claude Code's terminal.*

## What volee cannot prevent

- **An agent doing harm with what it is allowed.** Claude Code's permissions
  decide that. In its `auto` mode, volee sees no permission at all.
- **A program built to deceive.** volee refuses an agent what is not its role. A program
  that runs as you can open a terminal that looks like yours, or change volee's
  files.
- **An agent working around a refusal.** A no stops that request. The agent may
  try something else.
- **A review that misses something.** The AI review is an opinion. So is the risk
  level: it follows rules, it does not understand your code.
- **A forged release.** The installer checks that the file arrived whole, against
  a sum from the same place. Releases are not signed.

volee is young, before 1.0, and only its latest version gets security fixes.
Found a problem? [Report it privately](https://github.com/volee-org/volee/security/advisories/new).

## What it costs

volee is free and open source. It uses **your Claude account** for the
descriptions, the reviews and the help of the first start, listed above. A
description is one short call to a small model. A review costs more: it reads the
whole change. To have none of them run by itself:

```lua
-- ~/.config/volee/config.lua
return {
  descriptions = { model = false },
  review = { auto = false },
}
```

If the file already exists, add these two lines to it. Waking an agent also makes
it work, on your account.

## Remove everything

In this order: the first command needs volee to still be there.

```sh
volee agents remove          # its lines in Claude Code's settings
volee daemon uninstall       # only if you had it start with your computer
volee daemon stop
rm ~/.local/bin/volee
rm -r ~/.config/volee ~/.local/state/volee/daemon
```

If you connected a single project with `--project`, run
`volee agents remove --project <its folder>` as well, first.

The installer leaves a little more. In your shell files (`.profile`, `.bashrc`,
`.bash_profile`, `.bash_login`, `.zshrc` or `.zshenv`), delete the line that
mentions `volee-cli`. Then:

```sh
rm -r ~/.config/volee-cli
rm -f ~/.config/fish/conf.d/volee-cli.env.fish
```

**What stays, because it is yours:** your projects, the copies agents worked in
(`.claude/worktrees`) and their branches, Claude Code's sessions, and agents still
running.

*How to check: before removing the program, `volee agents status` should say
`claude: found, missing`.*
