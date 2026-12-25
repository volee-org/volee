# Concepts

## Agent

A Claude Code session that volee sees through `claude agents --json`: in a
terminal or in the background. It has a name, a state, a repository, a branch,
the [base](#base) of that branch, its model and how much of its context it has
used (read from its transcript, so an estimate). volee recognises a session by
its id, not by the terminal or the process it is in. A `claude -p` run is not an
agent: Claude Code does not list it.

A **subagent** is what an agent starts inside its own session, to do part of
its work. It is shown under its agent, with everything else it launched that
runs or has just ended: a command run in the background, a monitor, a program
it started and left running (a script detached from it too, when volee
launched the agent). These are the agent's **drones**: each says what it is
(`◇` subagent, `▷` command, `◎` monitor, `▫` program), how long it has run, how
it ended (`✓` or `✗`) and, for a monitor, its last line. The last few that
ended stay listed for five minutes, then fold into `N finished`. Drones are
listed in the tree (`1`) and in the agent's sheet (`o`).

## Who works for whom

| Role | What it is |
| --- | --- |
| **Worker** | One session, one task, one repository, on its own branch and worktree |
| **Mission** | One goal that needs more than one task, usually over several repositories |
| **Coordinator** | The session that runs a mission: it splits the goal, launches the workers and follows them. It edits no file |
| **Lead** | A session you talk to: it starts workers and missions, and edits no file |
| **On their own** | Sessions you started yourself, and workers launched with nobody above them (`space a w` with no parent). **Background** holds those in Claude Code's background |

When a worker ends its turn, fails or asks, the agent above it gets a short
report from volee, and is woken if it rests: a coordinator never waits on
nothing ([Reports to the agent above](interface.md#reports-to-the-agent-above)).
A worker launched by volee commits on its branch, ends its turn with a short
report, and asks the agent above it by message, never with the question tool.

### One branch for a mission

A mission has one branch in each of its repositories, `mission/<name>`, with its
worktree. It is the only one you read, review and merge: the finished work of a
mission shows once per repository, on its coordinator, when everybody rests and everything is
delivered (`m`, then `y`, see [Decisions and finished work](decisions.md)).

- The first worker of a repository works right on that branch: each commit it
  makes is there at once.
- Each other worker gets a worktree beside it, on a branch that is only a means.
  It commits in small tested pieces, starts again from the newest state of the
  mission's branch, and types `volee deliver`. One delivery at a time, and never
  a merge commit: who delivers second settles the conflict.
- When two workers change the same file, volee tells both, once, at their next
  step, before the conflict. Nobody is woken for it. **Its limit**: what a
  shell command writes is seen when that command ends, and what you write there
  yourself at the next step of an agent.
- A worker that is done is released: its session ends, and its own worktree and
  branch go, once volee proved that everything is in the mission's branch
  ([`volee release`](cli.md#launching)). The coordinator does it; a worker that delivered and
  rests says `delivered, can end` until then.

A mission opened by a volee older than 0.24.0 goes on as it began, a branch per
worker, until you close it.

A coordinator merges nothing into your branches. You may also tell your lead to merge one, or to remove a
worktree: it does with [`volee merge` and `volee tidy`](cli.md#launching), and
volee refuses it what you would have to look at. A coordinator never closes its mission. You close it with
`space a c`, or your lead does with `volee mission close` when you ask it to or
say yes to its "Close the mission?": never on its own initiative, never on
another agent's word. Closing stops what finished and removes the worktrees
whose work landed ([Closing a mission](interface.md#closing-a-mission)).

volee knows these links for what it launched (from `space a w` or `volee launch`). A
session started by hand is on its own, unless an
[external agent registry](../reference/environment.md#external-agent-registry)
you named says who it works for.

## States

| State | Meaning |
| --- | --- |
| `permission` | A tool waits for your permission |
| `question` | It asked you something |
| `waits for you` | Something else in its terminal waits for you |
| `failed` | It stopped on an error, such as a rate limit, and needs you |
| `working` | Running a turn |
| `1 wait`, `2 wait` | Idle itself while agents under it wait for you |
| `finished` | It stopped and left commits to read |
| `idle` | Alive, nothing to do |
| `ended` | Its session ended. Hidden unless it belongs to an open mission, or `.` is on; finished work it left is still shown as `finished` |

Once its work is merged, an agent shows `merged → <base> <commit>`.

While its worktree is prepared, an agent has not started: its card says
`preparing`, `needs your yes` or `did not start`
([Preparing a project](interface.md#preparing-a-project)).

## Base

The branch an agent's work is compared with and merged into. volee finds it by
one rule, used on every screen: `repos.<name>.base` of `config.lua`, else what
git records (the branch tracked, the reflog, the main checkout), else the
default branch of `origin`, else a **guess**, shown as such and never merged
into by itself. See [the base branch](configuration.md#the-base-branch).

## Decision

A **permission** or a **question** that volee holds open: Claude Code's hook
waits for your answer. Claude Code shows its own dialog at the same time, for a
permission and for a question, and whoever answers first wins: the other one
closes. If the daemon
stops, Claude Code asks in the terminal: nothing is decided and nothing is
lost.

## Finished work, risk and review

An agent has **finished work** when it stopped, is not busy and its branch holds
commits its base does not. volee gives the change a **risk** (`low`, `medium`,
`high`) with the reasons, from your [rules](../reference/rules.md): paths
touched, size, migrations, dependency files, code changed without a test. The
**pre-review** is Claude Code's own `/code-review`, run read-only: an opinion,
never a gate.

## Delivery evidence

What can be proven about a piece of work: its branch is part of the base, its
pull request is merged, or volee merged it. A worktree is removed only with
that proof, and the absence of a session is never one.

## Journal

Each of these writes one line, saying whether it was you or a rule: a
permission you allowed, denied or left to the terminal, a question you
answered or your lead answered for you, a merge (done or refused), a fix request (delivered or not), a message to an agent (arrived or not, never its words), a
worktree removed, and a mission closed (by you, or by the agent you asked).
Ending an agent, opening an editor and line comments write no line. It is the only place an automatic merge is
visible.
