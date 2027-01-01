# Concepts

## Agent

A Claude Code session that volee sees through `claude agents --json`: in a
terminal or in the background. It has a name, a state, a repository, a branch,
the [base](#base) of that branch, its model and how full its conversation is
(see [the interface](interface.md#how-full-a-conversation-is)). volee recognises a session by
its id, not by the terminal or the process it is in. A `claude -p` run is not an
agent: Claude Code does not list it.

A **subagent** is what an agent starts inside its own session, to do part of
its work. It is shown under its agent, with everything else it launched that
runs: a command run in the background, a monitor, a program it started and left
running (a script detached from it too, when volee launched the agent). These
are the agent's **drones**. Each has its name (the description the agent gave,
else the program) and says how long it has run.

In the tree, one that ended goes away, but a failure stays for a while, in red
([the tree](interface.md#closer-or-the-whole-tree)). The agent's sheet (`o`)
also says what each one is (`◇` subagent, `▷` command, `◎` monitor, `▫` program),
how it ended (`✓` or `✗`) and the last line of a monitor. There the last few that
ended stay for five minutes, then fold into `N finished`.

## Who works for whom

| Role | What it is |
| --- | --- |
| **Mission** | Something you want done: a name, a goal, at most one branch in each repository, and a list of [actions](#actions) |
| **Agent** | A session that does the actions of a mission, in one repository. It is called a **worker** once it wrote code |
| **Coordinator** | An agent started to run a mission in your place (`space a m`): it splits the goal, launches the workers and follows them. It edits no file. A mission has none unless you ask for one |
| **Lead** | A session you talk to: it opens missions, and edits no file |
| **No mission** | Agents that volee launched before 0.25.0, when a task alone had no mission. In All they are under the lead that has them. One that you link to a mission is in that mission, everywhere. The section goes with the last of them |
| **On their own** | Sessions you started yourself. **Background** holds those in Claude Code's background |

Everything launched in a repository opens a mission or joins one, a single task
too: that is a mission with one agent, in one worktree, and no other session.
Whoever asked for it coordinates it, you or your lead. An agent launched by a
volee older than 0.25.0 with no mission stays where it is, and is said to be so.

When a worker ends its turn, fails or asks, the agent above it gets a short
report from volee, and is woken if it rests: a coordinator never waits on
nothing ([Reports to the agent above](interface.md#reports-to-the-agent-above)).
A worker launched by volee commits on its branch, ends its turn with a short
report, and asks the agent above it by message. When only your word unblocks an
agent, it asks you with the question tool, so that volee shows it to you. When it would like
to know what you think and can go on without, it asks for
[an opinion](decisions.md#an-opinion).

### How agents share the work

Say how you want the work done, and your agents do that. When you say nothing, a lead and a
coordinator are told to work this way
([ADR 0070](../adr/0070-agents-share-the-work.md)):

- **Parts that do not block each other start together.** A part that needs another one
  starts when that one is delivered, not when all are.
- **One part stays one part**: no agent is added to make up a number, and never more than
  three at once without your yes.
- **Small deliveries**, each as soon as it stands on its own.
- **One owner at a time** for a file that several need.
- **Checks run at the same time too**, unless they hinder each other.

A worker is told to deliver in small parts, and to say when a part of its task could go
to another agent. These are instructions, not a lock: volee does not count your agents. An agent
that runs already keeps the instructions it started with.

### Actions

An action is one thing asked of a mission: a goal in one line, who asked and
when, an agent, a state and, in the end, a result.

| State | Meaning |
| --- | --- |
| `next` | It waits. Either somebody **asked** for it, or an agent of the mission **proposed** it |
| `doing` | Its agent has it. An agent does one at a time |
| `done` | The agent said so with `volee done`, and what came of it |
| `stuck` | The agent said, with `volee done --stuck`, that two tries failed: it is not done, and its lines say what it tried and saw. The sheet of the mission marks it `!` |

- **What was asked starts when the agent is free**, by itself: it reaches the
  agent like [a message](interface.md#writing-to-an-agent).
- **What an agent proposed never starts by itself.** You choose it, or the lead
  above the mission does, or its coordinator. volee keeps who started it.
- An agent that rests without saying that its action is done, with nothing asked
  and nothing running behind it, is reminded once. After that the action says
  `no result yet`, and you or the lead above can say that it is done. One whose
  turn was cut (Esc, a machine that stopped) or failed says the same after a
  minute. What it committed is there to read all along, and the next action no
  longer waits for it.
- An action that did not reach its agent stays `next` and says why (`not
  received` in `volee mission show`). volee does not hand it over again by itself:
  look at the agent, then `volee mission start <name> <number>`.
- The same agent goes on from one action to the next, with what it knows. A new
  one takes over only when you name another model or effort than its own, or when
  the action cannot wait. It reads the last result in its task, and the agent
  before it is [released](cli.md#launching) first when it rests and delivered
  everything.
- When volee does not hear from the new agent asked for an action, the action says so and no
  other agent gets it by itself. `volee mission start <name> <number> --now` launches a new one,
  and the same without `--now` gives it to one that is free.
  [Messages](interface.md#an-agent-that-waits-in-its-words) lists it too, with the same answers.
- When an action needs a new agent and no volee is open to launch it, it waits
  and says so: the daemon starts none.

### Versions

In a repository whose latest tag is a version (`v1.2.3` or `1.2.3`), what is
wrong goes in the mission of its next version, whoever finds it and from
wherever: `volee fix <repository> "<what is wrong>"`. The first one opens the
mission, named after the version (`api-1.2.4`), with one agent. Each other one
adds an action. A repository without version tags, or with
[`versions = false`](configuration.md#repos), gets a mission named after the subject
instead.

- **The release is the last action, there from the start.** It never starts by
  itself: only you, or the lead above the mission, start it. That closes the list,
  and what is found later goes in the version after. Drop it, and the list opens
  again.
- **Ready** means that nothing asked waits, nothing is in progress, the work is
  committed on the branch of the mission, and volee saw the whole test suite pass at
  the root of its worktree since the last change. It believes a plain command only
  (`cargo test`, not `cargo test | tail`, which ends well whatever the tests do, nor
  `cargo test -p api`, which is a part). Otherwise it says that the tests are not
  known, and you may still release, once you read that. Tests that failed, even a
  part, hold the release back, and volee names the command that clears it; what
  agents proposed does not.
- The name you gave the mission is shown first, its number beside (`space a n`,
  [Another name](interface.md#another-name-for-a-mission)).
- A mission opened for something else can become the one of a version: `V` in its
  zoom, or `volee mission version <name> <x.y.z>`. What `volee fix` finds goes there
  from then on.
- The number may change until the release (`volee mission version`), to one that
  is not released yet. The name of the mission and its branch stay. When a tag has its
  number and its release did not start in volee before, volee does not say whose it is:
  close the mission, or take the next free number, which it names.
- Once the tag of a release started in volee is on `origin`, volee says that the
  mission can be closed. You close it.

### One branch for a mission

A mission has one branch in each of its repositories, `mission/<name>`, with its
worktree. Its first agent works there from the start; the branch is shown once
something is in it. It is the only one you read, review and merge: the finished work of a
mission shows once per repository, on its coordinator or else on its agent, when everybody rests and everything is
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
you named says who it works for. When you link the only agent of a mission to a
lead, its mission goes under that lead with it.

## States

| State | Meaning |
| --- | --- |
| `permission` | A tool waits for your permission |
| `question` | It asked you something |
| `waits for you` | It says that only your word unblocks it, or something else in its terminal waits for you |
| `seems to wait` | It ended its turn with words that wait for you and asked nothing: volee's guess ([more](interface.md#an-agent-that-waits-in-its-words)) |
| `asked <who>` | It ended its turn with a question that the agent above it has first; it waits for you when nobody answers in five minutes |
| `interrupted` | You stopped its turn after you told it something, and it did not go on ([more](interface.md#an-agent-that-waits-in-its-words)) |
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
commits its base does not, whether it said `volee done` or not. While something else you
asked of its mission did not start, its branch is not finished. volee gives the change a **risk** (`low`, `medium`,
`high`) with the reasons, from your [rules](../reference/rules.md): paths
touched, size, migrations, dependency files, code changed without a test. The
**pre-review** is a session of Claude Code that only reads, with a request volee
writes: an opinion, never a gate. The same session can write the **explanation** of the
change: what it does, why, where to look first and one path through the code, in your
language ([the AI review](configuration.md#review)).

## Delivery evidence

What can be proven about a piece of work: its branch is part of the base, its
pull request is merged, or volee merged it. A worktree is removed only with
that proof, and the absence of a session is never one.

## Journal

Each of these writes one line, saying whether it was you or a rule: a
permission you allowed, denied or left to the terminal, a question you
answered or your lead answered for you, a merge (done, refused, or held when it is one volee makes by itself), a fix request (delivered or not), a message to an agent (arrived or not, never its words), a
worktree removed, and a mission closed (by you, or by the agent you asked).
Ending an agent, opening an editor and line comments write no line. It is the only place an automatic merge is
visible.
