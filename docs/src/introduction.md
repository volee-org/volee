# Introduction

volee is a **control tower for your coding agents**, in your terminal. You run
several Claude Code agents at once, across repositories. The scarce resource is
no longer typing, it is attention: every agent produces work to read, questions
to answer and permissions to grant, at moments you do not choose.

volee watches them all, shows who works for whom, and puts what needs you one
key away:

- **Every agent on one screen.** Leads, missions, workers and subagents as a
  tree, or one line each with the most urgent first.
- **Decisions in place.** A permission (allow, deny, with a reason), a question
  (the proposed answers, or your own words), finished work (what was done, its
  risk, an AI review, then merge or ask for a fix).
- **The agent's own screen** when you need it, inside volee or in its pane.
- **Work handed out** from the same interface: a worker, a mission, a lead.
- **Your rules**, in Lua: what is risky, how it is reviewed, what may merge by
  itself.

## How it works

A small daemon observes Claude Code through its hooks,
`claude agents --json`, git and `gh`. The terminal interface is a client of
that daemon. A decision goes back to Claude Code through the response of the
hook that asked for it.

The daemon never starts an agent, never holds a terminal and never types into
one. An agent starts only when you ask, and the only keys volee ever relays are
the ones you type in the [live view](guide/interface.md#the-live-view), while
it is open. Nothing leaves your machine but what Claude Code, git and `gh`
send themselves.

## Where to go next

- [Installation](guide/installation.md), then
  [Getting started](guide/getting-started.md).
- [Concepts](guide/concepts.md): the words used on screen.
- [The interface](guide/interface.md) and
  [decisions and finished work](guide/decisions.md).
- [Configuration](guide/configuration.md) and [rules](reference/rules.md).
- [Architecture](architecture/overview.md) and the
  [design decisions](adr/index.html).

volee is open source, MIT OR Apache-2.0, at
[github.com/volee-org/volee](https://github.com/volee-org/volee).
