# 0059. In doubt, it is not the person

- Status: Accepted
- Date: 2026-12-26

## Context

Merging, answering a permission, writing in the person's name, removing a
worktree: the daemon asks who calls ([0031](0031-the-lead-answers-for-the-person.md),
[0036](0036-the-lead-merges-and-tidies-on-request.md),
[0051](0051-writing-to-an-agent.md)). It looked for an agent among the ancestors
of the process at the other end of the socket. When it found none it listed, and
the command said nothing of itself, it took the caller for the person.

Measured with real sessions, 24 calls of agents volee did not list yet, 15 passed
for the person (`journeys/who_calls.py`). It is not only a race at the start: a
command left in the background by an agent volee lists, without its session in
its environment, passed at any time.

What the machine shows of them, with Claude Code 2.1.358:

| Who calls | Terminal | An AI above | Above it |
| --- | --- | --- | --- |
| a command of Claude Code's tool, in a session typed, in the background or of a subagent | no | yes | `claude`, then a multiplexer or its own service |
| the same, detached (`nohup`, a session of its own) | no | no | nothing |
| an AI that gives its commands a terminal | yes | yes | the AI |
| the person's shell or interface | yes | no | a shell, a terminal or a multiplexer (tmux, tuios, herdr, Rex) |
| `ssh machine volee ...` | no | no | `sshd` |

## Decision

The first of these that holds says who calls:

1. The nearest ancestor that is a running agent volee lists: that agent.
2. An ancestor is the program of an AI that runs commands, and volee does not
   list it: unknown. So it is when it names a session whose agent runs
   elsewhere.
3. It names a session: that agent, or unknown when volee does not list it, or
   when it is a lead. The id of a session is no secret, and a lead has rights of
   the person's: its own process proves it, a word does not.
4. It has a terminal, or came by `ssh`: the person.
5. Anything else is unknown: no terminal, a process that ended before it was
   looked at, `ps` that does not answer.

- **Unknown is refused** all that is the person's or a lead's, and told which of
  these it was, and what to do.
- **An unknown caller still launches** a worker or a mission, since an agent just
  started may, and so does an agent with no role. A lead has rights of its own:
  only the person or a lead launches one, as [0015](0015-launching-and-proposing.md)
  says. An unknown caller takes back only a launch asked for by a session volee
  does not list.
- **A launch is written once.** A resume runs what it says. Then the daemon reads
  one thing from a client, the session that came, and only when it has none: a
  field added later is protected without a line of code. Below, who writes what.
- **Whoever launches names the session that came,** never one that was there
  already, nor that of another launch. A worker whose worktree was prepared is
  started by a program with nothing above it: an unknown caller may name its
  session.
- **One reading of the programs at a time.** Who comes meanwhile waits for the
  next one, which serves all of them. Many `ps` at once starved each other: of 30
  calls together, 30 were refused. A reading begun before a call never serves it.
- **Two calls had no check and have it now:** the risk of a work, since a rule may
  merge what is of low risk by itself, and the projects volee ignores.
- **Roles are read as they are recorded now,** also where a message is carried, a
  fix request sent and an end announced.

What a launch holds, and what a resume does with it:

| Field | Used by a resume | Written |
| --- | --- | --- |
| directory, options (model, effort, permission mode, file of instructions), name, role, mission | runs them | by who launches, once |
| task, objective, who asked, the branch it makes | not run | by who launches, once |
| session | the conversation taken up | with the launch when volee chose it (the id of the launch itself), else once, by who launched it or by the person; never a conversation begun before the launch |
| place, branches of the mission, ended on purpose, who has the work now, the mission that left it | the directory, and whether it is proposed | by the daemon only |

The variables are those of whoever resumes, never of the record, and the settings
are volee's own file of the moment.

## Consequences

- What the person runs with no terminal (a scheduled job, the hot key of a
  launcher, `:!volee` in an editor that gives none) is refused what only they do.
  It reads as before.
- This guards against an agent that oversteps, not against a program built to
  deceive, under the same user. It can still open a terminal of its own (a
  detached `tmux`, `script`), or come back by `ssh`, and is then the person. Once
  detached, it can name a worker or a coordinator and have what those may do:
  deliver, or write to those under it.
- A command the person types with `!` in Claude Code is the agent's: it runs
  under it. It is refused, with the command to type in a terminal.
- A lead that was just resumed waits a few seconds, until volee lists its new
  process. The refusal says so.
- What was written is not lost by a refusal: the interface gives the text back,
  and so does `volee tell` when it read it on its standard input.
- Claude Code was tried for real, another AI only by a stand-in with its name. One
  volee does not know by name, that gives its commands a terminal, is taken for
  the person until volee lists it. So is what one volee knows left behind, with
  nothing above it any more, when it kept the terminal that AI had given it.
- An AI started by an agent, under it and not listed, passes for that agent: the
  nearest one volee lists.
- What a resume reads outside the database is as open as the database itself, to
  any program of the same user: the file of instructions the options name, the
  settings of the launch, the launch that waits for its worktree, `roles.json`,
  `config.lua`. Refusing on the socket does not protect them.
- What prepares a worktree has nothing above it once it is ready, so the session
  of a worker that waits is taken from a caller volee cannot tell. A process left
  behind can thus attach to it a session of its choice, begun since the launch.
- A client that had no answer in time takes its launch back. When that is read
  first, the launch is not written after it. Only the process that took it back
  is refused, so nobody stops the launch of another.
- Three calls still do not ask who calls: a question asked under a joined name
  (`ask_human`), which another agent can take, stopping the daemon, and giving a
  decision more time.
- A person who works in a pane whose server was started by an agent, and which
  kept its session in the environment, is refused by the commands that name it.
  The refusal gives the command to type, with `env -u CLAUDE_CODE_SESSION_ID`
  before it. The interface names no session, so it is not concerned.
- Telling who calls takes three `ps` instead of one, two of them at the same time:
  0.2 to 0.4 s on a busy Mac, for the acts that need it only. Lists and hooks do
  not.
- The journeys act for the person: each takes a terminal of its own, with none of
  the ancestors of whoever runs it.

## Alternatives considered

- **Believe what the client says of itself:** an agent hides it with one word.
- **Read the environment of the caller for the marks of an agent:** a server of a
  multiplexer started by an agent hands them to every shell of the person, who
  would lose their own interface.
- **Ask for a secret only the person has:** a process of the same user reads the
  same files and the same screen.
- **Refuse whoever has no known terminal above:** a list of terminals is never
  whole, and the person would pay for each one missing.
