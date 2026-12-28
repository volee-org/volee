---
title: How volee is tested
description: What is tried before a version comes out, why, and what is not covered.
---

A tool that merges and removes must be tried before you trust it. volee is tried in five ways, because each one sees
what the others miss.

| The trial | When | What it finds |
| --- | --- | --- |
| **Small tests** | At each change, on Linux and macOS | A piece of the program that does not do what it should |
| **Checks of the code** | At each change | A known weakness in a package volee uses, a program that an older Rust can no longer build |
| **Checks of this site** | At each change of the program or of these pages | A command, a key or a setting that does not exist, a dead link, a page that breaks on a phone |
| **Journeys** | Before a version | What breaks when a person really uses volee, with real agents |
| **Measures** | Before a version | A version slower, or heavier, than the one before |

## Small tests

Each tries one thing, in a moment: a rule, a key, a screen, a merge that must be refused. The agents and
GitHub are played by stand-ins, and git is the real one, in folders made for the test. No test uses the network, nor an account.

They run by themselves on GitHub, on each change proposed. **Without them, the change does not go in.**

*Why they are not enough:* a stand-in only does what we thought of. The real agent may do something else.

## Checks of this site

A page can be wrong too. The commands, keys and settings named here are compared with the program itself, and
each French page with its English one. The site is then opened in Chromium, Firefox and WebKit, at the size of a computer
and of a phone, and used with the keyboard alone.

*Why they are not enough:* they see a name that does not exist, not a sentence that is false. Somebody has to read.

## Journeys

A journey is a script that does what you do. It opens volee, presses the keys, and has real Claude Code agents
work in trial projects. For example:

1. An agent asks for a permission.
2. The script opens Messages, presses `1`, then `↵`.
3. It reads, in the agent's own record and on the disk, what the agent was answered.

Others answer a question, merge a work, have two workers change the same file, cut an agent and resume it, close a
mission and look at what is left on the disk.

**The proof never comes from what an agent says.** It comes from git, the files, the agent's record and what volee wrote down.

**They touch nothing of the person who runs them**: a separate test account, a volee of their own, and on macOS a barrier that
refuses to write in that person's settings.

A version with small fixes plays the main journeys, and those of what it changes. Any other plays the whole
list. The ones that need Rex, a terminal multiplexer, are left out unless a person asks for them.

### When a journey fails

- **If something that worked no longer does,** the version does not come out before it is fixed.
- **If the previous version fails too, or the cause is only how the model phrased something,** we play the journey again to
  prove it. The version can then come out, and the defect is written down for the next one.
- **If nobody can explain it,** the version waits.

## Measures

The new version and the one before get the same load in turns, with up to 40 invented agents. We compare the processor and the
memory they use, and the time a request takes to reach the screen. What got worse is corrected, or
written in the report of the version, and a person decides.

## What is not covered

- **A real merge on GitHub.** The journeys merge in projects that are only on the machine. GitHub is played by a stand-in.
- **Other code hosts, and GitHub Enterprise.** No journey uses one.
- **The journeys on Linux.** They are made for a Mac. On Linux, the small tests run at each change.
- **Agents other than Claude Code.** No journey has one work.
- **The next Claude Code.** It changes often. A version of volee is tried with the one of that day.
- **The quality of your agents' work.** The journeys show that volee does its part, not that an agent writes good code.

Tests show defects, never that there are none. The known limits of each version are in the [list of
versions](../../../../../CHANGELOG.md).

## See for yourself

- [The journeys](../../../../../journeys/README.md), one by one, with what each covers.
- [What a version must pass](../../../../../RELEASING.md) before it comes out.
- [The checks of each change](https://github.com/volee-org/volee/actions), with their results.
