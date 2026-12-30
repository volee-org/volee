# 0084. A mission that grows gets a fresh coordinator above its agents

- Status: Proposed. Adds no case to "the daemon never starts an agent"
  ([0015](0015-launching-and-proposing.md)): the client starts it. Completes
  [0061](0061-missions-are-lists-of-actions.md) ("a coordinator ... that the person, or
  the lead above the mission, links to it later") and is the second half of one practice
  of [0079](0079-volee-looks-after-good-practice.md) (5.11, `coordinator_worth`,
  corrected with this record). Rests on [0030](0030-reports-to-the-parent.md),
  [0050](0050-a-mission-has-one-branch.md) and
  [0080](0080-a-heavy-lead-is-replaced-by-a-fresh-one.md) for the handover.
- Date: 2026-12-30

## Context

ADR 0079 (5.11) advises one worker and no coordinator: with one worker a coordinator
adds about seven tenths to what the worker costs. So a mission often starts as one agent
under a lead, or under the person, and nobody coordinates it.

Then it grows. A second agent is asked for it, then a third. A coordinator adds about a
third to what two workers cost and a quarter from three (ADR 0079, 5.11), and what it brings is what a lead
with several missions cannot give: somebody who knows who touches what, reads each report
and gives the next step. Nothing proposed it, and the only way to get one was to close
the mission and open another.

The person decided the shape, and this record holds it:

- nothing is converted. The mission exists, with its branch, its actions and its agents;
- the worker is not turned into a coordinator, and is never stopped nor started again;
- volee proposes a **fresh** coordinator above, which starts from what volee knows;
- the worker learns whom it reports to once, at its next step, with no wake;
- two independent tasks under a lead may go without: the advice comes when the works
  depend on each other, or from three agents;
- it is a practice of ADR 0079, with its three positions.

## Decision

### 1. When it is proposed: a fact, never a guess

The daemon looks at each open mission that nobody coordinates (its launch has no session
of its own, and nobody was linked as its coordinator). It counts the agents that live in
it or are being started, and reads what each was asked: the task of its launch and the
words of the action it does. It reads nothing an agent said.

| What is read | What it says |
| --- | --- |
| a file or a folder named in two tasks (a folder holds its files; a part of a name is no name) | "the tasks of A and B both name `src/cart.rs`" |
| a task that names the action another agent does (`action 3`, `<mission>/3`) | "the task of B names action 3, which A does" |
| neither, and three agents or more | "3 agents work in it" |
| neither, and two agents | nothing: they are independent, and the lead goes without |

Two agents in the same repository is **not** a fact. The advice says which fact was read,
in one line, and is taken back when the fact is gone (an agent ended, a coordinator
came). It is `coordinator_worth`, about the mission, in the class "advised": never a
refusal, and the launch that made the mission grow is never held for it.

### 2. Who starts the coordinator

The client that reads the yes: the interface, on `y` in the window of the advice, or a
terminal, with `volee mission coordinate <mission>`, for the person or the lead above the
mission. It is a launch like any other (ADR 0015): `claude --bg`, the brief of a
coordinator, the model `launch` chooses for a coordinator. **The daemon starts nothing**,
and this record adds no case to that rule.

As every practice that is only advised, a general "volee looks after it" proposes it and
does nothing (ADR 0079, section 3). Where this very practice is set to "volee looks
after it" by its name, which is what "always" answers, the client that launches the agent which makes the mission
grow asks right after, and starts the coordinator in the same go when the daemon reads a
fact and that position. With no client open, nothing starts: an agent that comes by
itself (the next action of a mission, started by the daemon's own message to an agent
that exists) starts no coordinator, and the advice stays a proposal. The settings row
says so. Nothing is hidden behind the word "itself".

### 3. What the daemon writes

One call, `mission.grow`, under the lock of the places of a mission. It checks who asks
(the person, or the lead above the mission; never an agent of it) and refuses, with
nothing changed and one sentence, when: the mission is being closed, it has a
coordinator, one is being started, somebody was linked as its coordinator, nobody works
in it, the name asked is taken, or, asked "by the setting", no fact is read or the
person's position is not "volee looks after it".

Then it turns the launch of the mission into the launch of its coordinator: the same
record, which stops saying "no session", takes the name of the session, its options, and
a mark (`grew`: when, who asked, the name before). A mission that an agent coordinates
**is** such a record (ADR 0061): nothing else moves. The launches of the agents, their
actions, the branch of the mission and its worktree are not touched (ADR 0050). No
migration: the mark is one field of the record.

The session is proven by its hook, as any launch (ADR 0059). From then on the agents are
under it by the rule of every mission, so their reports go to it (ADR 0030), and its own
go to whoever asked for the mission. A report on its way is not lost and not said twice. One that waits for the lead when the
coordinator comes stays the lead's, which is still above the agent. One that waits for
the coordinator when it is taken back is taken back too, and said again, once, to who is
above then.

### 4. What the coordinator starts from

The answer to `mission.grow` is a text the daemon writes from its records, and no model:
the objective, each action with its state, its agent and its result, each agent with its
state, its folder, what it was asked and its last report, the branches, the questions
that wait (which are the person's), and what the Journal says of the mission. It goes
**whole inside the brief**, before "what always holds": a fresh agent does not open a
file it is told to read (ADR 0080). Its first message is fixed and asks for nothing but
to read it and take stock.

The first agent of a mission has the name of the mission (ADR 0061), so the session of
the coordinator gets a name no agent has: `<mission>-coordinator`.

### 5. What the agents are told

Once the coordinator is seen, each agent of the mission is given one line at its next
hook: the name of the coordinator, that reports and technical questions go to it from
now on, and that nothing changes for its work, its branch and its action. Once, with no
wake, and nothing is typed.

### 6. The way back

`volee mission coordinate <mission> --back`, for the person or the lead above. The record
is put back as it was opened. The agents are told once, the same way, that they report
to whoever is above again. The coordinator is told that it coordinates nothing any more;
**volee stops nobody**: the person ends that session. The Journal line of the coordinator
names this command.

The same call, by the client, undoes a start that failed. A coordinator that never came
(a client that died in between) is put back by the daemon after the two minutes a launch
is given, when no program of it can still come.

## Consequences

- A mission can start small and cheap, as 5.11 advises, and get a coordinator the day it
  needs one, without closing anything.
- The fact is narrow on purpose: two tasks that depend on each other without a common
  path or a named action get no advice before a third agent. `volee mission coordinate`
  is always there for the person who knows better.
- With "volee looks after it" set for it and no interface open, nothing is started. This is the
  price of adding no case where the daemon starts an agent.
- The coordinator that was taken back still runs until the person ends it. It was told,
  and nothing reports to it; what it does after that is a model's.
- The costs named are those of ADR 0079 (5.11): few missions, wide ranges.

## What was tried

`journeys/mission_grows.py`, with an isolated daemon, the binary of the branch and real
agents: a lead, a mission of one worker at work, a second agent whose task names the
same file, the advice with the fact, the yes in the interface, the coordinator started
with the handover in its brief, the first worker in the same session and the same
process, its report at the coordinator, and the way back.
