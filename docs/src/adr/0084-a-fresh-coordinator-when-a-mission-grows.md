# 0084. A mission that grows gets a fresh coordinator above its agents

- Status: Accepted on 2026-12-30: the person accepted its content, and it ships in 0.32.0. In this
  version volee always asks first (see "In this version it is held back"). Adds no case to "the daemon never starts an agent"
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

**In this version it is held back**, as the fresh lead of ADR 0080 is: one named value
(`volee_proto::grow::ONLY_ON_A_YES`) keeps "volee looks after it" an advice for this
practice. So what ships is this: volee always asks before it starts a coordinator.
Played with real agents, the start by itself worked, and once out of three, under load,
it did not start and said nothing; the cause was not found, and it was not seen whole
twice in a row. The proof that lifts the limit is that: the start by itself seen whole
twice in a row, and the cause of the missed one found. Until then, the
daemon refuses the start "by the setting" with one sentence (`WHY_ONLY_ON_A_YES`), the
launch that made the mission grow says that sentence, the advice stays, and a yes starts
the coordinator. Any other refusal of such a start is said by the launch too, in one
line; where the setting does not ask for a coordinator, nothing is said.

The setting is asked **in the project of the mission** (ADR 0079): the projects its
agents work in, and those of its branches. With several, the most careful position
holds; when one of them is not known, volee never looks after it; and "always" is for
that project when there is exactly one, for that mission otherwise, never for
everything. A project set to "never" gets no advice.

On a yes, the client **starts the coordinator first** and answers the advice only once
it started. A start that fails spends no advice and sets nothing, "always" included, and
the Journal says of no coordinator that it started. The advice stays while the
coordinator is awaited, and goes once it is seen.

### 3. What the daemon writes

One call, `mission.grow`, under the lock of the places of a mission. It checks who asks
(the person, or the lead above the mission; never an agent of it) and refuses, with
nothing changed and one sentence, when: the mission is being closed, it has a
coordinator, one is being started, somebody was linked as its coordinator, nobody works
in it, the name asked is taken, or, asked "by the setting", no fact is read or the
person's position is not "volee looks after it".

Then it turns the launch of the mission into the launch of its coordinator: the same
record, which stops saying "no session", takes the name of the session, its options, and
a mark (`grew`: when, who asked, what the launch said before, and which agents were
told). Who works in the mission, who was linked and which names are taken are read
again once the daemon serves the call, one at a time, and not before it waited for its
turn. A mission that an agent coordinates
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

Each agent is noted when it was told, one by one, the line first and the note after: a
daemon that stops in between says it again at worst, and never to nobody. An agent whose
session comes later, because its project was being prepared, is told when it is seen.
One that the coordinator launches is not: its brief says whom it reports to.

The handover names as well an agent whose launch is still under way and whose session is not seen yet,
with what it was asked: a coordinator may start right after the launch that made the
mission grow.

### 6. The way back

`volee mission coordinate <mission> --back`, for the person or the lead above. The record
is put back as it was opened: its name, its folder, its options, its model and what was
said of its session. The agents are told once, the same way, that they report
to whoever is above again. The coordinator is told that it coordinates nothing any more;
**volee stops nobody**: the person ends that session. The Journal line of the coordinator
names this command.

The same call, by the client, undoes a start that failed, and then nobody is told: no
coordinator was there. "It did not start" is the word of the caller: the daemon believes
it only while no session of the coordinator is proven or seen. Otherwise it is the way
back above, and everybody is told. A coordinator that never came (a client that died in
between) is put back by the daemon after the two minutes a launch is given, when no
program of it can still come. Its advice is then offered again.

### 7. The actions that wait, and closing

An action that was asked and that nobody started or named for an agent is the
coordinator's to start (ADR 0061). While the coordinator is awaited, two minutes at
most, the keeper of the mission hands such an action to nobody; one that was started or
named for an agent goes to that agent as before. The handover lists each of them as
"asked, not started: yours to start", apart from what was only proposed. Once the
coordinator is there it is told of each, once. When nobody comes and the mission is put
back, the keeper hands them out again.

A mission whose coordinator is awaited is not closed: a launch is under way in it, as
for any agent. Its card says when it grew (`grew_at`), so that what judges a mission
finished (ADR 0079, 5.14) does not read it as one where nothing moves.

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
