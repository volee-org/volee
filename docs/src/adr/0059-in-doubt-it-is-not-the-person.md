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
- **An unknown caller still launches**, since an agent just started may: not a
  lead, which has rights of its own. It takes back only a launch asked for by a
  session volee does not list.
- **Whoever launches names the session that came,** by its name and where it was
  launched, never one that was there already.
- **Two calls had no check and have it now:** the risk of a work, since a rule may
  merge what is of low risk by itself, and the projects volee ignores.
- **Roles are read as they are recorded now,** also where a message is carried, a
  fix request sent and an end announced.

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
  the person until volee lists it.
- A person who works in a pane whose server was started by an agent, and which
  kept its session in the environment, is refused by the commands that name it:
  `env -u CLAUDE_CODE_SESSION_ID` runs them. The interface is not concerned.
- Telling who calls takes three `ps` instead of one: about a tenth of a second
  more on a busy Mac, for the acts that need it only. Lists and hooks do not.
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
