---
title: When something is wrong
description: Find what you see, and do what is beside it.
---

Find what you see, and do what is beside it. **Your agents do not stop because volee has a
problem**: they go on without it, and ask you in their own terminal.

## Start here

```sh
volee doctor
```

It says what is missing, and which command puts it right. It changes nothing.

`volee daemon status` says whether the part of volee that runs in the background is there.

## I do not see my agent

- **Has it ended?** `.` shows the agents that ended.
- **Was it started with `claude -p`?** Those runs are not shown.
- **Does Claude Code know it?** volee shows what `claude agents --json` lists. If it is not
  there, volee cannot see it.

## Its questions stay in its terminal

Run this. The agent follows at its next turn, and you do not have to restart it.

```sh
volee agents setup
```

It writes [volee's lines in your agent's settings](../start/security.md#what-it-reads-and-writes), and
`volee agents status` says whether they are there.

## volee says "too late", but the question is still there

Answer in the agent's conversation. This happens when a message, and not an answer, reaches the
agent in its terminal while it is asking something: volee takes the question for answered. Your
message is not lost.

## The second line says `STALE`

volee was updated while this window stayed open. Press `q`, then run `volee` again.

If the line gives a command instead, run it in another terminal. Your agents keep running, and
the window comes back by itself:

```sh
volee daemon stop && volee daemon start
```

<!-- PICTURE: the second line with STALE.
     Recorded screen: screen_tests__stale_window_100x30. -->

## `↵` does not show the conversation

The agent runs in a plain terminal window, where volee cannot show it. Go to that terminal and
press `←` on its empty prompt: Claude Code moves it to the background, and `↵` then opens it.

While it asks you something, its prompt is not empty: answer first, in that terminal or in Messages
(`M`, that is `shift` and `m`). Without moving it, you can still write to it from volee, with `w`.

A known limit: after `←` in a session that has no role in volee, a command it left running in the background
goes on, and volee no longer shows it.

## An agent stopped, and nothing moves

- **Its card says `interrupted`.** You pressed `esc` while it worked, and it did not go on. In Messages, `1` tells
  it to go on. [Answer an agent](answer-an-agent.md)
- **Messages says `NOBODY DOES IT`.** A step of a mission has no agent. You launch one, or drop the step, there.
- **It failed twice on the same thing.** It is told to stop and say so. volee can [tell you as
  well](good-practice.md#an-agent-that-is-stuck).

## A merge is refused

The message says why, and [Read and merge its work](read-and-merge.md#when-volee-refuses-to-merge)
says what to do. Most often, no pull request is open, or the project is on a [code host where volee
cannot merge](../reference/code-hosts.md#on-gitlab-or-another-host).

## A copy cannot be removed

`W` (`shift` and `w`) says what keeps it. [What you can do](tidy-up.md#when-a-copy-stays) for each reason.

You merged its work on your [code host](../reference/code-hosts.md#on-gitlab-or-another-host)? Run `git fetch` in the
project: volee reads the merge there.

## There is no sound

```sh
volee sound test
```

Nothing? `volee doctor` names the player it found: on Linux, install `paplay`, `pw-play` or
`canberra-gtk-play`. Look at *sounds* and *volume* in the settings (`,`) too. Only a question
rings at first, and one you answer at once does not.

## My `config.lua` changes nothing

```sh
volee config check
```

It shows the file and the line that is wrong. Until you correct it, volee keeps what
the file said before, or its defaults if it has just started. Then run `volee daemon stop && volee daemon start`.

**The file is right, and one line still does nothing?** You may have chosen that setting in volee, with `,`: what
is chosen there wins over the line of the file. This lists those settings, and says what the file holds:

```sh
volee config ls
```

In the settings, `r` on that line goes back to the file.

A broken `rules.lua` shows in `volee doctor`. Meanwhile every change is rated high, and nothing
is merged by itself.

## The first start stays on *what it found*

The line of Claude Code has a cross and says *claude is not on the PATH*. The bar at the bottom says `↵ next`, but
`↵` only adds *volee needs Claude Code 2.1.330 or later: nothing is proposed*, and the screen stays. volee can do
nothing without Claude Code.

Leave the screen open. In another terminal, [install Claude Code](https://code.claude.com) and check that
`claude --version` answers. Then press `c` on the screen, *check again*: the cross becomes a tick, and `↵` goes on.
`D`, on the same screen, opens the demo, which needs nothing.

`esc` skips the guided start, and it does not come back by itself the next time. If you already left that way,
install Claude Code, then run `volee agents setup` to connect it, and [find your projects](../start/first-start.md#do-it-again-or-undo-it).

## volee does not start

The end of this file says why:

```sh
tail ~/.local/state/volee/daemon/logs/daemon.log
```

| It says | What to do |
| --- | --- |
| *the database schema is version …, newer than …* | A newer volee has already run on this machine. [Install the latest version](../start/installation.md) |
| *cannot listen for hooks on 127.0.0.1:…* | Another program uses the port you chose. Change `hooks.port` in `config.lua` |
| *another volee daemon is already running* | The one before still finishes something. `volee daemon stop` waits for it, two minutes at most |

<details><summary>volee takes me for an agent</summary>

When it is not sure that a command comes from you, volee refuses it, and the message says why.

- You typed it with `!` in Claude Code: there, it is the agent's. Run it in a terminal.
- A program ran it, such as a scheduled job: run it in a terminal yourself.
- An agent just started: wait a few seconds, then try again.
- Your terminal was opened by an agent, and kept its name. Put this before the command:
  `env -u CLAUDE_CODE_SESSION_ID`.

The volee window is not concerned.

</details>

<details><summary>A worker of a mission does not deliver</summary>

A [worker](roles.md) is an agent that does one task in one project. To deliver, it runs `git rebase` on the branch of the mission, then `volee deliver`. In the auto mode of Claude Code,
it happens that Claude Code refuses the first one. The agent then asks you a question: look in Messages.
[One branch for each project](run-a-mission.md#one-branch-for-each-project)

</details>

<details><summary>An agent says “not proven”</summary>

*may be the worker of …, not proven* means that volee started an agent, and cannot tell whether this
session is that one, after a `/clear` for example. Until you say so, it hands it no message from another
agent. Press `L` (`shift` and `l`) and choose its place: worker of that mission, or *on its own* if it is
something else.

</details>

<details><summary>I copied, and there is nothing to paste</summary>

*copied (by the terminal)* means that volee asked your terminal to copy. Some refuse, and none
answers. `mouse.copy` in `config.lua` names another program to copy with.

*not copied* names the program that failed.

</details>

<details><summary>The terminal only says “running PreToolUse hooks”</summary>

The connection was written by volee 0.19.1 or before. Run `volee agents setup`.

</details>

## Still wrong?

[Open an issue](https://github.com/volee-org/volee/issues) with what `volee doctor` says and what
you did. **Read it before you paste it**: it can name your folders and your projects.

A way to get around a safety rule is not for a public issue: [report it in
private](https://github.com/volee-org/volee/security/advisories/new).
