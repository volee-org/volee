# Texts to correct without waiting for the site

Exact replacements, ready for a small pull request. Nothing here is applied. The
facts and their proofs are in [facts.md](facts.md), section 1: "F1" is its line 1.

- **Written against** `main` at `9f2923fa7` (0.26.0).
- **What for**: a reader who trusts these three files today is wrong on a few
  points, some of them about safety. Nobody found a security defect: the code is
  not at fault, the sentences are.
- **Title for the pull request**: `docs: say what volee does on its own, and its
  exceptions`

| File | Can go now? |
| --- | --- |
| SECURITY.md | Yes: none of the versions 0.27.0 to 0.30.0 changes it. **The one that matters most** |
| README.md | Yes: 0.27.0 to 0.29.0 change the file, but not these lines |
| introduction.md | Better after 0.28.0, which rewrites the same paragraph. The text to use then is given |

## SECURITY.md

### 1. The daemon and Claude Code (F3)

Old:

```text
- The daemon starts no agent and types into no terminal. The client starts an
  agent when you, or a lead you started, ask. A command volee proposes is typed
  at a prompt and not run. In the live view, your keys go to the agent's pane
  while the view is open.
```

New:

```text
- The daemon starts no new agent and types into no terminal. The client starts
  an agent when you, or one of your agents, ask. A command volee proposes is
  typed at a prompt and not run. In the live view, your keys go to the agent's
  pane while the view is open.
- The daemon does run Claude Code on its own, with your account: it resumes a
  resting agent to hand it a message, a report or the next action of its mission;
  it writes the one-line description of an agent; and it reviews finished work.
  `reports = { wake = false }`, `descriptions = { model = false }` and
  `review = { auto = false }` in `config.lua` turn off the reports that wake, the
  descriptions and the reviews nobody asked for.
```

### 2. Who decides (F16, and the right of a lead to answer)

Old:

```text
- A permission or a question is decided by you. When volee cannot answer,
  Claude Code asks in its own terminal.
- volee merges when you confirm it, or by an automatic merge you turned on for
  that repository, which never applies to a high risk change.
```

New:

```text
- A permission is decided by you, never by an agent. A question is answered by
  you, or by the lead above the agent that asks if you set
  `lead = { answers = true }`. With no answer, nothing is decided. When volee
  cannot answer, Claude Code asks in its own terminal.
- volee merges when you confirm it, or by an automatic merge you turned on for
  that repository, which never applies to a high risk change. A lead can merge
  the work of agents under it. It is told to do so only when you ask, and volee
  cannot prove that you did: the Journal says who merged.
```

### 3. Branches and worktrees (F1, F11)

Old:

```text
- volee never deletes branches, and removes a worktree only when you ask and
  there is evidence that nothing in it would be lost.
```

New:

```text
- volee never deletes a branch on a remote. It deletes a local one in two cases:
  when a mission is closed, a branch volee recorded creating and whose work is
  proven to be in its base (the Journal keeps the command that brings it back);
  and a mission branch it had just made, when the agent of that mission never
  started.
- volee removes a worktree when you ask, when a lead asks for one where an agent
  under it worked, when a mission is closed, and when a coordinator or a lead
  releases a worker whose work is delivered. In every case a change that is not
  committed, a file git does not know, a lock or a program still inside keeps it.
```

### 4. The hook token (F2)

Old:

```text
- **The hook token** sits in the settings file that holds the hooks, readable
  by you. Whoever reads it can post events and show false requests.
```

New:

```text
- **The hook token** is in the file `hook-token` of volee's state directory,
  readable by you only. Claude Code's settings hold a command, neither the token
  nor the port. Whoever reads the token can post events and show false requests.
```

### 5. The multiplexer (F9)

Old:

```text
- **The multiplexer.** Showing a pane and relaying keys goes through Rex or
  tmux, which any process of yours can drive too.
```

New:

```text
- **The multiplexer.** Showing a pane and relaying keys goes through Rex, tmux,
  tuios or herdr, the one you use, which any process of yours can drive too.
```

## README.md

### 6. What volee does on its own (F3)

Old:

```text
volee **observes** Claude Code through its hooks, `claude agents --json`, git
and `gh`. The daemon never starts an agent and never holds a terminal. Rules
(what is risky, what may merge by itself) are Lua.
```

New:

```text
volee **observes** Claude Code through its hooks, `claude agents --json`, git
and `gh`. The daemon never starts a new agent and never holds a terminal. It does
run Claude Code, with your account, to wake a resting agent with a message or a
report, to describe an agent in one line and to review finished work: each can be
[turned off](https://volee-org.github.io/volee/guide/configuration.html), except
the messages. Rules (what is risky, what may merge by itself) are Lua.
```

## docs/src/introduction.md

### 7. The paragraph on what volee sends (F3, F4, F5)

Old, on `main` today:

```text
The daemon never starts an agent, never holds a terminal and never types into
one. An agent starts only when you ask, and the only keys volee ever relays are
the ones you type in the [live view](guide/interface.md#the-live-view), while
it is open. The only messages it sends are those you write, a fix request included, and a
short report to the agent above a worker that ends, fails or asks, which wakes
it ([ADR 0030](adr/0030-reports-to-the-parent.md)). Nothing leaves your machine but what Claude Code, git and `gh`
send themselves.
```

New:

```text
The daemon never starts a new agent, never holds a terminal and never types into
one. An agent starts when you, or one of your agents, ask, and the only keys volee
ever relays are the ones you type in the [live
view](guide/interface.md#the-live-view), while it is open.

It does write to agents, and that may wake a resting one: what you write, a fix
request included; what an agent writes to one under it; a short report to the
agent above one that ends, fails or asks ([ADR
0030](adr/0030-reports-to-the-parent.md)); the next action of a mission, with one
reminder; and short notices, such as the role you gave it or a file that two
workers change.

volee has no server and sends nothing itself. But it runs `claude`, git and `gh`,
which do, with your accounts, and sometimes without being asked each time: to
describe an agent in one line, to review finished work, to look up pull requests.
[Configuration](guide/configuration.md) says how to turn the first two off.
```

With 0.28.0, the first paragraph of the new text becomes:

```text
The daemon never starts a new agent, never holds a terminal and never types into
one. It starts again an agent it stopped to [change its
settings](guide/interface.md#the-settings-of-an-agent), or to hand it a message or
a report. An agent starts when you, or one of your agents, ask, and the only keys
volee ever relays are the ones you type in the [live
view](guide/interface.md#the-live-view), while it is open.
```

## Not in this pull request

- **Lines F6, F7, F8, F10, F12, F13, F14 and F15** are in other pages (git,
  environment, overview, claude-code, installation, configuration, getting
  started). Only two could cost a reader something: F14, the uninstall steps leave
  the installer's traces; and F15, automatic reviews are **on** when there is no
  `config.lua`. The new pages say both. If the site waits, a second small pull
  request can take them.
- **AGENTS.md** still says "hooks over `http`" and "The daemon never starts an
  agent": no reader is misled, the agents that work here are.

## Check before opening it

1. Each "Old" text is still in its file, word for word.
2. `typos` and `mdbook build docs` pass: a link in the introduction has moved.
3. Someone reads the new SECURITY.md in one go: it must stay a list of facts.
