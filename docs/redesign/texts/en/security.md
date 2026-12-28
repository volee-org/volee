<!-- Page 6 of plan.md. Written for 0.30.0: do not publish before it. Proofs in
     ../../home-texts/proofs.md, "Is it safe?", then facts.md for what did not change
     since 0.27.0. Checks to run before publishing: ../to-try.md. About 1,550 words
     outside the <details>. An exception to a promise is never only inside one. -->

# Is it safe?

In a hurry? Read the table. And you can always [remove everything](#remove-everything).
This page is about volee with Claude Code, the agent it supports today.

## In short

| Your question | The answer |
| --- | --- |
| Can it allow a command without me? | **No.** Silence is never a yes, and volee refuses an agent that tries |
| Does it send my code somewhere? | **Yes, to Anthropic, through your own Claude account.** Without being asked: the beginning of each agent's task. The changes themselves, if the automatic review is on. Never to us: volee has no server |
| Can it merge without me? | **Not unless you turn it on**, project by project. Then low risk changes, or more if your own rules say so; never one rated high. It does not wait for the checks of your [code host](code-hosts.md): before you turn it on, make them required there, for the base branch |
| Can an agent merge? | **Only a lead**, an agent you put in charge of others, and only their work |
| Can someone on the network reach it? | **No.** It listens on your machine only |
| Does it stop an agent that goes wrong? | **No.** volee is not a sandbox. See [what it cannot prevent](#what-volee-cannot-prevent) |

**If you do not answer, nothing is decided**, unless you let a lead answer questions for
you: that is off, and never covers a permission. The agent asks in its own terminal too,
and goes on asking there if volee stops or breaks down.

*How to check: with an agent waiting for a permission, run `volee daemon stop`. The
request is still in the agent's own terminal.*

## What leaves your machine

volee has no account, no usage statistics and no update check. But it runs three
programs that use the network, with your sign-ins: `claude`, `gh` and `git`.

| What goes | When | To stop it |
| --- | --- | --- |
| **To Anthropic:** the beginning of an agent's task, to write the line that says what it is for | **On.** Once per agent, again if its task changes | `descriptions` below |
| **To Anthropic:** the changes of a finished work, for a review by an AI | When you ask. By itself if you ticked it the first time, **or if you skipped that question**: it is on until you choose | *automatic review*, in the settings |
| **To Anthropic:** a report, a message, your opinion or the next task, to an agent at rest | When an agent under it ends or asks, when somebody writes to it, when you answer | *reports*, in the settings, for the reports only |
| **To Anthropic:** the names and places of your projects, and files such as their README | Only if you accept help the first time | Say no: you do the same by hand |
| **To GitHub:** questions about your pull requests, and the merge of one | While agents work on branches; when you merge | Without `gh`, nothing goes there, and volee cannot merge a project that is on GitHub. [On another host](code-hosts.md), it never merges |
| **To where your project is hosted:** a `git fetch`, and the list of its tags | Before volee starts an agent; while a mission prepares a version | No setting |

All that goes to Anthropic uses your Claude quota. A description is one short call to a
small model; a review reads the whole change. An agent that gets another model reads its
whole conversation again, once.

The review and the reports are in volee's settings: press `,`. It holds at once. The
descriptions are turned off in `~/.config/volee/config.lua`, then with `volee daemon
stop`. What this file says always wins, so all three can be written there:

```lua
return {
  descriptions = { model = false },
  review = { auto = false },
  reports = { wake = false },
}
```

volee never runs `git push`. Your agents can, as they could without volee.

## What it reads and writes

**It reads** what your agents tell it (your prompts, their commands and the files
they touch), Claude Code's record of each session, your projects through
`git`, and the list of running programs. It reads an agent's screen only while you
have it open.

**It writes:**

| Where | What |
| --- | --- |
| `~/.claude/settings.json` | Its own lines, when you say so. The rest is kept. It makes no backup; to have one: `cp ~/.claude/settings.json ~/.claude/settings.json.bak` |
| `~/.config/volee` | What you choose in volee, and a `config.lua` for you to fill, if there is none. It never changes yours |
| `~/.local/state/volee/daemon` | Its memory. **It holds your prompts and your agents' commands, not encrypted**. Only your user can open it |
| `.claude/worktrees`, in your projects | The copies agents work in, each with its branch |

**Your local secrets can end up in an agent's copy.** It receives files that git
ignores: those your project lists in `.worktreeinclude`, without a question, and
those you tick, such as `.env.local`. The agent can read them. volee refuses the ones
whose **name** says production, key or certificate; it does not look inside.

<details><summary>How long its memory lasts, and what the first start reads</summary>

Events are erased after 14 days. A summary of each session stays longer, with the
first request you made in it (8,000 characters at most). It goes once the session
is gone, unless volee started that session. The record of decisions stays, and what
agents asked you.

The first time, volee looks for your projects: it goes through your home folder,
four levels deep, for the names of folders and the marks of a project.
`volee setup --detect` prints what it finds and writes nothing.

volee starts with your computer only if you run `volee daemon install`.

</details>

*How to check: `volee agents setup --dry-run` says what would be written.*

## What volee cannot prevent

- **An agent doing harm with what it is allowed.** Its own permissions decide
  that. In a [mode](agents.md#permission-modes) that grants them without asking, such as
  Claude Code's `auto`, volee sees no request.
- **An agent starting others.** Any agent can start one through volee, and that
  spends your quota. No setting prevents it today. Those that hand out work are told not
  to go over three at once without your yes; volee does not check it.
- **An agent working around a refusal.** A no stops that request. It may try
  something else.
- **A program built to deceive.** If it runs as you, it can pass for you.
- **A review that misses something.** It is an opinion. So is the risk level, which
  follows simple rules: the size of a change, the files it touches.
- **A forged release.** The installer checks that the file arrived whole, if your machine has
  `sha256sum`. Releases are not signed.

volee is young, before 1.0, and only its latest version gets security fixes. Found
a problem? [Report it privately](https://github.com/volee-org/volee/security/advisories/new).

## What it never does, and the exceptions

- **It starts no new agent on its own.** It can wake one that exists. It stops one and
  starts it again to change its settings, when you ask, or its lead for the model and the
  effort. And it runs `claude` for a moment, without its editing tools, to write a
  description or a review.
- **It never types into an agent.** Except your own keys, once you have chosen to
  write in its conversation. Opening it only reads.
- **It never runs a command it suggests.** It writes it; you press Enter.
- **It never prepares a project without your yes**, to install its packages for
  example. You agree to exact commands, not to all they may do.
- **It never forces the removal of a copy.** What is not committed keeps it there.
  Files that git ignores do too, unless you accept to lose them, or a build makes them
  again: volee looks for the file that shows it, such as `Cargo.toml` beside `target`.
  **What you put yourself in such a folder goes with it**, so keep nothing of yours there.
- **It never deletes a branch on your code host.** On your machine it deletes its own: once the
  work is proven to be in the base, the branch you merge into, or when nobody used it.
- **It never kills an agent.** It asks it to stop. Without asking you, in three cases:
  a copy that Claude Code started by mistake; an agent whose work is delivered, when the one
  above it says so; and one whose model or effort its lead changes, which comes back on the
  same conversation. Closing a mission, which a lead may do too, also asks the programs its
  agents left to stop.

<details><summary>The details of these promises</summary>

**Preparing a project.** volee shows you the exact commands. Until you agree, they
do not run, and the agent starts without them. If one of the files it knows to
change what they do is modified, such as the list of packages, it asks again. That
list cannot be complete: agree only for a project you trust.

**Changing an agent's settings.** Claude Code takes a model, an effort or a permission mode
when a session starts. So volee waits until the agent rests, stops it, and starts it again
on its conversation. What it left running ends too, such as a server: volee names it
first, and asks for a new yes if something else came. Words typed at its prompt and not
sent are lost. If it does not come back, volee puts its old settings back, once, and says
why. When it cannot tell whether the agent runs, it starts nothing and tells you.

**Removing a copy.** A program still in it keeps it too, and so does a folder volee cannot
read, or another repository inside. For a few folders that only a tool writes, such as
`__pycache__`, the name is enough. Work that is not merged can be set aside: the copy goes,
the branch stays.

**Deleting a branch.** When you close a mission, volee deletes a branch it made if its
work is in the base, and writes down the command that brings it back. It also takes
back a branch it had just made, if the agent never started.

**Stopping an agent.** When you confirm it, when its mission is closed, or when the agent
above it says that its work is delivered. When its settings change, for a few seconds. When
Claude Code starts a copy of a session instead of resuming it, volee stops that copy at
once. The programs left by a mission are asked one by one, only those proven to come from
its agents.

**A project's own rules.** Unless you say that you trust that project, they can raise a
risk, never lower it, and never allow a merge. They can still skip the AI review, or
decide what counts as finished work.

**Inside a mission.** What a worker delivers joins the mission's own branch without
asking. volee moves your base branch only by a merge.

**What an agent shows you.** With a request for your opinion, it can give the address of a
page, or a file. volee opens it only when you press `e`, and refuses an address made to
look like another.

**A program built to deceive.** It can open a terminal that looks like yours, or change
volee's files, your settings included. volee stops an agent that oversteps, not one made to
cheat.

**The network.** volee listens on `127.0.0.1`, and asks for a secret kept in a file
only you can read. With volee running, `lsof -nP -iTCP -sTCP:LISTEN | grep volee`
shows it.

</details>

## Who can say yes

volee looks at which program is asking. In doubt, it does not take it for you.

- **Allow a command:** you alone.
- **Change the permissions of an agent:** you alone. Its model and its effort: you, or the
  lead above it.
- **Answer a question:** you, or the lead above the agent, if you turned that on in the
  settings. Its yes then counts as yours, even to publish.
- **Give an opinion:** you alone. The agent is told that it is not a permission.
- **Merge:** you, or a lead for the work under it. It is told to do so only when you ask;
  volee cannot check that you did.
- **Start an agent:** you, and any agent.

You need no lead. The whole table: [Work with a lead](work-with-a-lead.md).

## Remove everything

In this order: the first command needs volee to still be there.

```sh
volee agents remove          # its lines in your agent's settings
volee daemon uninstall       # only if you had it start with your computer
volee daemon stop
rm ~/.local/bin/volee
rm -r ~/.config/volee ~/.local/state/volee/daemon
```

If you connected a single project, run first
`volee agents remove --project <its folder>`. The installer also leaves a line in
your shell files, and a few small files:

<details><summary>Remove what the installer left</summary>

In `.profile`, `.bashrc`, `.bash_profile`, `.bash_login`, `.zshrc` or `.zshenv`,
delete the line that mentions `volee-cli`. Then:

```sh
rm -r ~/.config/volee-cli
rm -f ~/.config/fish/conf.d/volee-cli.env.fish
```

</details>

**What stays, because it is yours:** your projects, the copies agents worked in and
their branches, your agents' sessions, and agents still running.

*How to check, before `rm`: `volee agents status` says `claude: found, missing`.*
