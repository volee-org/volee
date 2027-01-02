---
title: The promises in detail
description: Each promise of volee about your agents, your files and your branches, with its exact limits.
---

[Is it safe?](../start/security.md) says what volee never does. Here is each promise with its
limits, for when you want to know exactly.

## Preparing a project

volee shows you the exact commands, and runs none before you agree. What the agent does meanwhile
depends on what you said before:

- you never agreed: the agent starts without the preparation;
- you agreed, and something changed since: the agent does not start. It waits for your new yes, or for
  you to start it without.

volee sees a change in the commands, and in the files it knows to change what they do, such as the
list of packages. It cannot know them all: agree only for a project you trust.

## Changing an agent's settings

Claude Code takes a model, an effort or a permission mode when a session starts. So volee waits
until the agent rests, stops it, and starts it again on its conversation. What it left running ends
too, such as a server: volee names it first, and asks for a new yes if something else came. Words
typed at its prompt and not sent are lost. If it does not come back, volee puts its old settings
back, once, and says why. When it cannot tell whether the agent runs, it starts nothing and tells
you.

## Removing a copy

Beyond the cases in [Tidy up](../guides/tidy-up.md#when-a-copy-stays), a program still in a copy keeps
it, and so does a folder volee cannot read, or another repository
inside. For a few folders that only a tool writes, such as `__pycache__`, the name is enough. Work
that is not merged can be set aside: the copy goes, the branch stays.

## Deleting a branch

When you close a mission, volee deletes a branch it made if its work is in the base, and writes down
the command that brings it back. When an agent of a mission is ended, its own branch goes too, if its work
is in the branch of the mission. If another agent took that work over, its copy and its branch stay. And volee takes back a branch it had just made, if the agent never
started.

## Stopping an agent

volee asks an agent to quit:

- when you confirm it;
- when its mission is closed, by you or by a [lead](../guides/roles.md);
- when the agent above it says that its work is delivered;
- when its settings change, for a few seconds.

When Claude Code starts a copy of a session instead of resuming it, volee stops that copy at once.
When a mission is closed, or an agent is ended because its work is delivered, the programs left running are
asked to stop too, one by one, and only those proven to come from these agents.

## A project's own rules

Unless you say that you trust that project, they can raise a risk, never lower it, and never allow a
merge. Two things stay in their hands: they can turn the AI review off for that project, and decide
what counts as finished work.

## Inside a mission

What a [worker](../guides/roles.md) delivers joins the mission's own branch without asking. volee moves your base branch
only by a merge.

## What an agent shows you

With a request for your opinion, it can give the address of a page, or a file. volee opens it only
when you press `e`, and refuses an address made to look like another.

## The help at the first start

Only if you accept it, a Claude Code session looks for your projects. Since 0.32.0 it has four tools and no MCP
server, and a hook of volee judges each of its tool calls before your own settings are read. It lists folders, reads
the files that describe a project under your home, and runs two volee commands. Anything else is refused, and a hook
that fails refuses.

- It does see the names of your files and folders, and it reads those files whole. What it reads goes to Anthropic.
- Settings imposed by an organisation can turn hooks off.
- It has no tool to edit a file.
- `m` does this step by hand, without an AI.

[What the AI sessions of volee may do](../start/security.md#what-the-ai-sessions-of-volee-may-do)

## The AI review and the explanation

volee starts them when you ask, or by themselves each time a work finishes, if you turned that on. On a new
installation, neither starts by itself. Since 0.34.0 the session only reads: three tools, no shell, no tool that
writes, no network tool, no tool of an MCP server, no hook, and a ceiling on its cost. It loads your own Claude
Code settings and never those of the copy it reads.

- That it cannot read outside the copy it reviews, and does not load the `CLAUDE.md` of that copy, is measured on
  Claude Code 2.1.358. No option of Claude Code promises it.
- The MCP servers of your account are listed to the session. They were not called in two tries.

[What the session is, and what it reads](settings.md#the-ai-review)

## What git runs

When the git configuration of a project itself names a program (a filesystem monitor, a filter, an ssh command, a
hook), git runs it when volee reads the state of that project, as any git does there. volee does not switch them
off yet, except for what the review reads: it is a known limit of 0.34.0.

## A program built to deceive

It can open a terminal that looks like yours, or change volee's files, your settings included. volee
stops an agent that oversteps, not one made to cheat.

## The network

volee listens on `127.0.0.1`, and asks for a secret kept in a file only you can read. With volee
running, `lsof -nP -iTCP -sTCP:LISTEN | grep volee` shows it.

## What it keeps, and for how long

Events are erased after 14 days. A summary of each session stays longer, with the first request you
made in it (8,000 characters at most). It goes once the session is gone, unless volee started that
session. The record of decisions stays, and what agents asked you.

The first time, volee looks for your projects: it goes through your home folder, four levels deep,
for the names of folders and the marks of a project. `volee setup --detect` prints what it finds and
writes nothing.

volee starts with your computer only if you run `volee daemon install`.

To choose what volee may do: the [settings](settings.md) and the [rules](rules.md).
