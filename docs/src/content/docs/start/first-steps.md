---
title: First steps
description: Install volee, answer an agent, give it something to do, and merge its work.
---

## What you need

- macOS or Linux.
- Claude Code, the agent volee supports today, 2.1.330 or later: `claude --version`.
- git 2.40 or later.

You need no volee account, no key, and no tool such as tmux. The exact versions, and what is
optional, are in [Installation](installation.md#what-you-need).

## Install volee

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

It puts one program in `~/.local/bin`, and adds that folder to your `PATH` if it is not there. It
starts nothing and does not touch your agent. To read it first, replace `sh` at the end with `less`.
[Other ways to install](installation.md#other-ways-to-install)

**You will see** `Type volee to start`. Open a new terminal, and check:

```sh
volee --version
```

## Look around first

```sh
volee demo
```

This is the real interface, on invented agents. Answer them, open them, merge their work:
none of it exists. The demo starts no agent and costs nothing.

Three keys are enough for now: `M` gathers what the agents want from you, `?` lists the keys of
the screen you are on, `q` closes. A capital letter means `shift`: `M` is `shift` and `m`.

## Open volee for the first time

```sh
volee
```

The first time, four short screens open. Nothing is written until you agree.

1. **What it found.** Your agent, git, and how many projects an AI has worked in.
2. **The colors.** Pick a theme; the screen changes as you move.
3. **Your choices.** *connect volee to Claude Code* is ticked: volee adds its own lines to
   `~/.claude/settings.json`, so that your agents tell it when they wait for you. The
   automatic review is not ticked: it uses your Claude quota. `space` ticks or unticks, `o`
   shows the files, `↵` then `y` writes.
4. **Your projects.** An AI can list them for you: it reads, it cannot edit files, and it uses
   your Claude quota. Or press `m` and tick them yourself.

If sessions are running, or if you have no lead yet, one more screen follows: **your
sessions**. The line *Create your lead* is ticked. A lead is an agent that hands out work to
others, and starting one uses your quota. You do not need it today: `space` unticks it.

`esc` leaves at any step. `space`, `u`, `s` brings these screens back. If you leave before
**Your choices** are written, the automatic review is on: `,` opens the settings, where you
turn it off.

**Prefer the command line, or a single project?** `volee agents setup --dry-run` says what
would be written, `volee agents setup` writes it, and with `--project .` it does so for the
project you are in only.

## Read the screen

- **The top line** names who waits for you, and since when. When nobody does, no agent is
  held up.
- **On the left**, your agents, each with its state.
- **In the middle**, who works for whom. `v` turns it into a list, and back.
- **The bottom line** gives the keys: `M` Messages (all that waits for you), `J` Journal (what was decided), `W`
  Worktrees (the copies agents work in).

Three signs to know: a red `◉` waits for you, a yellow `◐` would like your opinion and goes
on, a green `✓` has finished.

**You can talk to an agent whenever you like**, whether it waits for you or not. `↵` opens the
conversation of the selected one. You read it, and nothing you type reaches
the agent. `i` lets you write to it, `ctrl+q` stops writing, and once more closes it. The
bottom edge of the window lists its keys, and the last line of the screen says in words who
receives what you type: volee, or the agent.

## Answer your first request

In some [modes](../reference/agents.md#permission-modes), an agent grants permissions by itself, and volee
has none to show. So start one that asks, in one of your projects:

```sh
claude --permission-mode default
```

Then ask it to run a command, such as: "create an empty file with touch".

1. In volee, the top line names that agent.
2. `M` opens Messages, where all that waits for you is gathered. Its request is there, with the
   command as it is.
3. `1` chooses *Allow, this time only*, `2` chooses *Deny*. Nothing leaves yet.
4. `↵` sends. For five seconds, `u` takes your answer back.

Messages is a shortcut, not the only way. The agent asks in its conversation at the same time:
here, in the terminal where you started it. Answer where you like: the first answer wins. With an
agent started from volee, `↵` opens that conversation, and `i` lets you answer there.

## Give an agent something to do

Press `space`, `a`, `w`, one after the other. Say what you want, in your own words, and check the project. volee
finds a name, and shows the command under **WILL RUN**. `↵` runs it.

The agent works on a separate copy of your project: your own files do not move. It opens
inside volee. If it asks whether you trust the folder, answer there. Come back to talk to it when
you like, with `↵` then `i`.

Start small: "add a line about installation to the README, and commit it".

One agent is enough to start. For the day you want several: [Roles](../guides/roles.md).

## Read its work, then merge

When the agent has committed and stops, the top line says `1 to read`. `M` lists it under
**TO READ**. `1`, *Merge it*, then `↵` opens its work first: nothing is merged yet. You see:

- The summary, how risky the change looks, the files.
- **What was left open**: a step not done, tests that failed or that nobody ran.
- `d` shows the changes. `f` asks for a fix, in your own words.

**Is the project on GitHub?** Its work goes in through a pull request, and volee needs `gh`, GitHub's
command, signed in. An agent that volee started is told not to push. Press `w` and ask it: "push your
branch and open a pull request". On another code host, such as GitLab, [you merge it
there](../reference/code-hosts.md#hosted-elsewhere).

**Is it only on your machine?** It needs nothing more.

When you are happy with it, `m`, then `y`. volee merges exactly what you read, and deletes no
branch.

## If you stop here

`q` closes the screen. Your agents go on, and `volee` brings it back.

To take volee's lines out of your agent's settings: `volee agents remove`. To remove the
rest too: [Remove everything](security.md#remove-everything).

**Next:** [Is it safe?](security.md) says what volee reads, writes and sends.
