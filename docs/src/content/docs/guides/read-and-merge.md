---
title: Read and merge its work
description: Read what an agent did, send it back, and merge it.
---

## Open finished work

<!-- re-read with the next release: on the new tree, the state is on the frame of the card, and a mission is green
only once nobody works there. To check: "select the agent marked with a green ✓". -->

The top line says `1 to read`. Two ways in:

- In Messages (`M`, that is `shift` and `m`), it is under **TO READ**, or a `✓` in the row at the top of a narrow terminal. *Merge it* opens the work first: nothing is merged
  yet.
- On the tree, select the agent marked with a green `✓` and press `o`. If it does a mission alone,
  its result comes first, with [what could come next](give-work.md#give-the-next-step): `m` then
  opens the work.

There is something to merge once the agent has committed and finished its turn. That work stays there until
you merge it or put it away, even once the session of the agent is over. A result with no commit, such as an
answer to your question, is there to read only.

![In Messages, the first choice of a finished work is sent. The work opens, with its summary, its risk, what it left open and its files.](../../../../public/films/read.webp)
*Nothing is merged yet: _Merge it_ only opens the work, for you to read. `m`, then `y`, merge it.*

## Read it in one minute

In this order:

1. **Left open.** What the agent says it did not do, and what volee noticed: tests that failed
   or that nobody ran, changes with no commit.
2. **Risk**, with its reasons.
3. **Files**, then `d` for the changes themselves. `q` closes them.
4. **Summary**: the agent's own words. The changes come from git.

`e` opens a file in your editor, `↵` the conversation of the agent: you can talk to it about what
you read.

**The risk follows simple rules**, not an AI: a database migration or a path you called sensitive
is high; a dependency, a large change, or fifty lines with no test, is at least medium. *Low* means that no
rule matched, not that the change is right. You think it is higher? `R` changes it.

## Ask an AI to read it too

`r` asks. A second AI reads the change, and what it finds is listed under **AI review**, in the
same place. It is an opinion: it blocks nothing, and it may miss something.

<!-- re-read with the next release: the automatic review is off until you choose it on a new installation, and an installation that already runs keeps it on. -->

It sends the change to Anthropic and uses your Claude quota. **It also runs by itself on each finished
work, until you choose otherwise**: at the first start, or later with [the *automatic review* setting](../start/security.md#what-leaves-your-machine).

## Ask for a fix

`f`, write what is wrong, `↵`. volee does not send the AI review to the agent: if
you agree with a point of it, write it there. The agent takes up your text in the same conversation, even if it
was stopped. Its work comes back under **TO READ** once it has committed again.

![On a finished work, a text field opens. A sentence asks to say which page the link is on. Once it is sent, volee says so.](../../../../public/films/fix.webp)
*You write on the work itself, without looking for the agent.*

If the screen says *not delivered*, nothing was sent, and your text is there to copy.

## Merge

<!-- re-read with the next release: while your lead may answer for you, the settings will say that Claude Code may still ask you before a merge, and `volee doctor` says it too.
-->

**Is your project on a code host?** It takes an open pull request first. An agent started from volee is
told not to push: press `w` and ask it "push your branch and open a pull request". Without one, volee
refuses to merge, even if the window says *a merge commit on this machine*.

`m` shows where the work goes and the exact commit. `y` merges. `esc` changes nothing.

![On a finished work, a window asks whether to merge it into main. After y, it says that the work is merged into main.](../../../../public/films/merge.webp)
*`m` asks, and only `y` merges. Here, the project is on this machine only.*

What happens then depends on your project:

| Your project | What `y` does | What it needs |
| --- | --- | --- |
| **On a code host** | Merges the pull request, if volee can merge on [that host](../reference/code-hosts.md). Today, that is GitHub; elsewhere it refuses, and [you merge there](../reference/code-hosts.md#on-gitlab-or-another-host) | An open pull request that holds this commit |
| **On your machine only** | Makes a merge commit in your main folder | That folder is on the base branch, and no file that git follows has a change to commit |

volee does not show the state of the [checks of your code host](../reference/code-hosts.md): look at them there
before you merge.

No branch is deleted, and nothing is ever forced. The Journal (`J`, that is `shift` and `j`) keeps the trace. [What volee does, step by
step](who-does-what.md#what-happens-when-you-merge)

<!-- remove with the next release: the wrong words on the bottom line after a merge opened from Messages. -->

With 0.30.0, when you opened the work from Messages, the bottom line may say *That request is gone... Nothing was
sent.* after a merge. **It is merged all the same** if the window says `Merged`, or if the Journal does.

## When volee refuses to merge

It says why, and has changed nothing. The usual reasons:

| It says | What to do |
| --- | --- |
| The branch moved since you read it | The agent committed again: read it, then `m` |
| No open pull request at its tip | The last commit is not pushed: ask the agent for it |
| No "known GitHub host" | Your project is on another code host: [merge it there](../reference/code-hosts.md#on-gitlab-or-another-host) |
| An action of the mission did not start | `+` on the mission, then `s` starts it, or `volee mission drop` takes it off: a mission is merged once, whole |
| This is a version | Its release merges it: `V` [on the mission](run-a-mission.md#prepare-a-version) |
| A conflict | [Ask the agent to settle it](when-changes-conflict.md#when-you-merge-into-your-main-branch) |
| Nothing says which branch it goes into | [Set `base`](../reference/settings.md) for this project |

If a merge started and volee cannot prove that it worked, it says *not confirmed*, never
*merged*: look at the repository, or at the pull request.

<details><summary>What <code>d</code> shows</summary>

Nothing to install: it is git's own diff, against the base branch, in the colors of your theme. Two
tools add to it if you have them:

- With [delta](https://github.com/dandavison/delta), the code is colored too, and the words that
  changed stand out.
- With [lazygit](https://github.com/jesseduffield/lazygit), volee asks which one to open. lazygit
  shows only what is not committed; volee's shows the whole change.

If you chose colors for delta or for git's diff in your git settings, yours are kept.

</details>

<details><summary>Let volee merge by itself</summary>

<!-- re-read with the next release: an automatic merge will wait for the checks of the pull request: refused when a
check fails or cannot be read, done once those that run pass, after two readings a minute apart (the Journal says once
that it waits). Right after a push, volee waits two minutes before it says that a project has no checks. A lead is
held to the same, and a merge you ask for does not change. "It does not wait for the checks" becomes wrong, and the
advice to make them required is read again. Known limit: a check listed for the first time more than a minute after
the others passed is not waited for, unless the host requires it. -->

Off, for every project. You turn it on in a [rules file](../reference/rules.md), project by project. With the
usual rules, only a low risk change is merged; your own rules can allow more, never one rated
high. It does not wait for the checks of your code host, unless the host itself requires them.
**Before you turn it on**, make these checks required on [your code
host](../reference/code-hosts.md#state-of-the-checks), for the base branch.

</details>

## Next

Merged? [Tidy up](tidy-up.md) what is left. More to do? [Give work to an agent](give-work.md).
