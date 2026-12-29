---
title: First steps
description: Install volee, answer an agent, give it something to do, and merge its work.
---

## What you need

- Claude Code, already signed in.
- A project in git. **You have none?** Make one to practice on:

  ```sh
  git init -b main ~/practice && cd ~/practice
  echo "# Practice" > README.md
  git add README.md && git commit -m "First commit"
  ```

  If git asks who you are, run the two lines it shows, with your name and address, then the last line
  again.

You need no volee account, no key, and no tool such as tmux.

## Install volee

[One command](installation.md) does it. Then open a new terminal, and check:

```sh
volee --version
```

**You will see** `volee` and a number.

## Look around first

```sh
volee demo
```

This is the real interface, on invented agents. Answer them, open them, merge their work:
none of it exists. The demo starts no agent and costs nothing.

<!-- re-read with the next release: the tree is drawn around a trunk at every width: the lead on top, a branch for
each mission on one side of the trunk, and a card for each agent that keeps its place whatever the agent does. Under a
card, what the agent runs. A narrow terminal no longer shows an indented list. The films that show the tree are made
again. -->

The films of this guide are taken in a narrow terminal, so that you can read them on a phone. In a wider one, the
same screens show more at once: your agents on the left, and a card for each of them in the tree.

Three keys are enough for now: `M` gathers what the agents want from you, `?` lists the keys of
the screen you are on, `q` closes. A capital letter means `shift`: `M` is `shift` and `m`.

![volee opens on invented agents, shown as a tree. The selection goes down to docs-fix, which has finished. Messages opens on it and offers what to do next, then closes, and the tree is back.](../../../../public/films/look-around.webp)
*`M` opens on the agent you selected, when it wants something from you. `esc` always comes back.*

**You will see** your own terminal again after `q`, and nothing has changed on your machine.

## Open volee for the first time

<!-- remove with the next release: where to type volee the first time. The session of the AI starts in an empty
folder of volee's own. -->

An AI can help on one of the screens. Begin in an empty folder, where there is nothing for it to read
([why](first-start.md#what-it-can-read)):

```sh
mkdir -p ~/volee-start && cd ~/volee-start
claude
```

Claude Code asks whether you trust this folder. Choose *Yes, I trust this folder* with `↓`, then `↵`: the answer already
selected can be *No, exit*. Then leave with `/exit`. Without this yes, the AI cannot start. In the same folder:

```sh
volee
```

After this first time, type `volee` where you like.

The first time, four short screens open. Nothing changes in your settings or your projects until you agree.

1. **What it found.** Your agent, git, and how many projects an AI has worked in.
2. **The colors.** Pick a theme; the screen changes as you move.
3. **Your choices.** *connect volee to Claude Code* is ticked: volee adds its own lines to
   `~/.claude/settings.json`, so that your agents tell it when they wait for you. The
   *automatic review* is not ticked: a second AI that reads each finished work, on your Claude
   quota. `space` ticks or unticks, `o` shows the files, `↵` then `y` writes. **Go as far as this `y`**: if you
   leave before, the automatic review is on.
4. **Your projects.** An AI can list them for you: it reads, it has no tool to edit files, and it uses
   your Claude quota. volee asks it to open only what describes a project, and [nothing prevents it from reading
   more](first-start.md#what-it-can-read). You validate the list. Or press `m` and tick them yourself, without an AI.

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

**It says *No project seen*?** It lists only those where an AI has worked. `↵` goes on. Add yours
later from a terminal, with its folder: `volee repos add ~/practice`.

If sessions are running, or if you have no lead yet, another screen follows: **your
sessions**. The line *Create your lead* is ticked. A lead is an agent that hands out work to
others, and starting one uses your quota. You do not need it today: `space` unticks it. With nothing ticked, `esc` goes on, and `↵` does not.

The last screen says *you're set*. `↵` opens volee.

**You will see** the main screen, with your agents. If none is open, the screen says so, and how to
start one.

**Is Claude Code connected?** In another terminal, run `volee doctor`: the line `hooks` says `the
account's hooks cover every session`.

What does volee look at, and what can this AI read? [The first start](first-start.md), in detail.

<!-- re-read with the next release: the automatic review is off until you choose it on a new installation, and an installation that already runs keeps it on. -->

`esc` leaves at any step, and `space`, `u`, `s` lets you change the list later. **If you leave before Your
choices are written, the automatic review is on**: the changes of each finished work go to Anthropic,
through your Claude account, and use your quota. To turn it off, press `,` and go to *automatic
review*.

**Prefer the command line, or a single project?** `volee agents setup --dry-run` says what
would be written, `volee agents setup` writes it, and with `--project .` it does so for the
project you are in only.

## Read the screen

<!-- re-read with the next release: the list is the tree put in lines: a branch before each name, no column for the
role (it is read where the row is, and ◆ is before the name of what leads), and `s` changes its order. To check: "The
tree shows only the group of the agent you selected", and the list hidden under 100 columns. -->

- **The top line** names who waits for you, and since when. When nobody does, no agent is
  held up.
- **On the left**, your agents, each with its state. In a terminal under 100 columns, this list is hidden: `tab` opens it.
- **In the middle**, your agents again: as a tree, which shows who works for whom, or as a list. volee starts
  with the list when you opened them all yourself. `v` goes from one to the other.
  The tree shows only the group of the agent you selected, the list shows them all.
- **The bottom line** gives the keys: `M` Messages (all that waits for you), `J` Journal (what was decided), `W`
  Worktrees (the copies agents work in).

Three signs to know: a red `◉` waits for you, a yellow `◐` would like your opinion and goes
on, a green `✓` has finished. [All the others, and what to do](../reference/signs.md#the-state-of-an-agent).

**You can talk to an agent whenever you like**, whether it waits for you or not. `↵` opens the
conversation of the selected one. You read it, and nothing you type reaches
the agent. `i` lets you write to it, `ctrl+q` stops writing, and once more closes it. The
bottom edge of the window lists its keys, and the last line of the screen says in words who
receives what you type: volee, or the agent.

`w` writes to the selected agent without opening anything: one message, that volee hands over.
Take `i` for a conversation, `w` for a word in passing.

## Answer your first request

In some [modes](../reference/agents.md#permission-modes), an agent grants permissions by itself, and volee
has none to show. So start one that asks. Leave volee open, open a second terminal, and go to one of
your projects:

```sh
cd ~/practice
claude --permission-mode default
```

In a new folder, it first asks whether you trust it: choose *Yes, I trust this folder*, then `↵`. Then ask it: "create an empty file named try.txt with touch".

1. In volee, the top line names that agent.
2. `M` opens Messages, where all that waits for you is gathered. Its request is there, with the
   command as it is.
3. `1` chooses *Allow, this time only*, `2` chooses *Deny*. Nothing leaves yet.
4. `↵` sends. For five seconds, `u` takes your answer back.

**You will see** *It arrived* in Messages, then the agent go on. In the second terminal, it says that
the file is there. It was only a trial, so delete it: `rm ~/practice/try.txt`.

![Messages opens on an agent that asks to run make migrate. Allow, this time only is chosen, then sent. A bar counts five seconds, and volee says that the answer arrived.](../../../../public/films/answer-a-permission.webp)
*`1` only chooses. After `↵`, the answer waits five seconds before it leaves: `u` takes it back. The film cuts that wait, where the picture darkens.*

Messages is a shortcut, not the only way. The agent asks in its conversation at the same time:
here, in the terminal where you started it. Answer where you like: the first answer wins. With an
agent started from volee, `o` in Messages, or `↵` on the main screen, opens that conversation, and `i`
lets you answer there.

## Give an agent something to do

Press `space`, `a`, `w`, one after the other. Say what you want, in your own words. `tab` goes to the line
`repository`: check the project there, `←` `→` change it. Yours is not there? Press `→` until *a path*, then `tab`,
and type its folder, such as `~/practice`. volee finds a name, and shows the command under **WILL RUN**. `↵` runs it.

![The menu opens with space, then a and w. In the window of a new mission, a sentence is typed: Show the empty state. The name show-empty-state comes by itself. After Enter, a new agent is in the tree.](../../../../public/films/launch.webp)
*volee finds the name in your words. The demo starts nothing, and says so: for real, the conversation of the agent opens. The tree shows only its group, and `tab` lists everybody.*

Start small: "add a line about installation to the README, and commit it".

The agent works on a separate copy of your project: your own files do not move. That copy is in a new folder of
the project, `.claude/`, which `git status` then shows. The agent opens
inside volee. If it asks whether you trust the folder, choose *Yes, I trust this folder* there. Come back to talk to it when
you like, with `↵` then `i`.

**You will see** its name on the main screen. In the list on the left, it is under *MISSIONS*: that is what volee
calls work you hand out. `●` means that it works.

One agent is enough to start. For the day you want several: [Roles](../guides/roles.md).

## Read its work, then merge

To merge is to bring its work into your main branch. **Here, nothing is merged until you press
`m`, then `y`.** (Once you set one up, a [rule or a lead](security.md#who-can-say-yes) can merge too.) The
first choice below is called *Merge it*, and it only opens the work.

When the agent has committed and finished its turn, the top line says `1 to read`. `M` lists it under
**TO READ**, or as a `✓` in the row at the top if your terminal is narrow. `1`, then `↵`, opens it. **You will see:**

- The summary, how risky the change looks, the files.
- **What was left open**, if there is something: a step not done, tests that failed. *no test run seen*, beside
  the files, means that volee saw nobody run the tests.
- `d` shows the changes, and `q` closes them, not `esc`. If you have lazygit, volee first asks
  what to open them with, and `↵` takes its own view. `f` asks for a fix, in your own words.

![In Messages, the first choice of a finished work is sent. The work opens, with its summary, its risk, what it left open and its files.](../../../../public/films/read.webp)
*Nothing is merged yet: _Merge it_ only opens the work, for you to read. `m`, then `y`, merge it.*

**Is it only on your machine, like the practice one?** When you are happy with the work, `m`, then `y`.

**Is the project on GitHub?** Its work goes in through a pull request, and volee needs `gh`, GitHub's
command, signed in.

1. An agent that volee started is told not to push. Press `w` and ask it: "push your branch and open a
   pull request".
2. When it says that it is done, open its work again: `M`, `1`, `↵`.
3. `m`, then `y`.

**Is it on another code host**, such as GitLab? [You merge it
there](../reference/code-hosts.md#on-gitlab-or-another-host).

**You will see** `Merged`, with the name of the branch it went into. The top line may still say `1 to read`: it is
now what the agent reported. Open it with `M`, `1`, `↵`, and `✓ merged` comes beside the agent.
volee merges exactly what you read, and merging deletes no branch.

<!-- remove with the next release: the wrong words on the bottom line after a merge opened from Messages. -->

With 0.30.0, the bottom line may say *That request is gone... Nothing was sent.* **Your work is merged all the
same** if the window says `Merged`, or if the Journal (`J`) does.

Your own files:

- **Only on your machine:** they now hold the change. It is the first time they move.
- **On GitHub:** they have not moved. `git pull`, on your main branch, brings the change.

## If you stop here

`q` closes the screen. Your agents go on, and `volee` brings it back. The mission stays on the screen
until you [close it](../guides/tidy-up.md#close-a-mission).

To take volee's lines out of your agent's settings: `volee agents remove`. To remove the
rest too: [Remove everything](security.md#remove-everything).

**Next:** [your way of working](../guides/your-way.md) says what you can add, and what you can do without.
[Is it safe?](security.md) says what volee reads, writes and sends.
