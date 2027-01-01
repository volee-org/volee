# 0015. The client launches agents and proposes commands

- Status: Accepted; amended by [0030](0030-reports-to-the-parent.md) (reports to the
  parent wake it), [0051](0051-writing-to-an-agent.md) (the person writes to an
  agent from volee) and [0037](0037-an-agent-opens-inside-volee.md) (a launch from the
  interface opens inside volee). For a mission with one branch, the daemon makes that
  branch and its worktree ([0050](0050-one-branch-per-mission.md)). Every launch
  in a repository opens a mission or joins one ([0061](0061-all-work-is-a-mission.md)).
  The daemon stops and starts an agent again to change its settings, when that was
  asked ([0067](0067-the-settings-of-one-agent.md)). It starts a fresh conversation for
  a lead that has grown heavy, and stops the old one, under the limits written there
  ([0080](0080-a-heavy-lead-is-replaced-by-a-fresh-one.md))
- Date: 2026-12-14

## Context

The person wants to hand out work from where they decide: a worker, a
mission, a lead. A lead must be able to do the same from its own pane. A
command an agent must not run by itself (a push, a deploy) has to be put in
front of the person, ready.

## Decision

- **The daemon never starts an agent nor types into one. The client starts one
  only when the person asks, or a lead the person started**: `+` in the
  interface, `volee launch` in a lead's or a coordinator's pane. The daemon refuses
  a lead launched by anyone but the person or a lead; a worker or a mission is
  taken from any session ([0059](0059-in-doubt-it-is-not-the-person.md)).
  The daemon starts one itself in three cases only, each in a record of its own: a
  report or a message for a stopped agent (0030, 0051); a change of its settings that
  was asked (0067); and a fresh conversation for a lead that has grown heavy (0080). The
  third is the only one with no request written for that time: it holds for a lead volee
  started, in the background, at rest, with no question waiting, nothing running with it
  and the person not writing to it, while the person's own setting says that volee looks
  after it. The old conversation is stopped last and never removed, one key goes back to
  it, and when something cannot be carried over nothing is replaced.
- A launch opens a new tab of the multiplexer the client runs in, running
  `claude` with its task as the first prompt, or a background session
  (`claude --bg`) without one. A worker gets a worktree and a branch of its
  name (`claude -w`). Nothing is typed into a session once it runs, but what
  the person types in the live view ([0017](0017-live-view.md)). An agent that comes
  once its action is somebody else's is told so by its own hook, and not stopped
  ([0061](0061-all-work-is-a-mission.md)).
- volee's hooks go with it through `--settings`, in a file of volee's state
  directory, since a new worktree has not got the repository's local
  settings. No file of the person is edited.
- A coordinator and a lead get their instructions from a file appended to the
  system prompt, and no editing tools.
- The client tells the daemon what it launched, and takes the record back when
  the launch failed. The records say who works for whom. For what volee did
  not launch, an external agent registry can be named
  ([`VOLEE_AGENT_REGISTRY`](../content/docs/reference/environment.md#external-agent-registry)),
  read only; there is none by default.
- A record is of one session, known by its id. A background session chooses its own:
  `claude --bg` says the start of it, which is written down at once, and the whole id when
  Claude Code lists the session. Until 0.28.0 a record without an id was given to a session
  of its name in its folder, which could be the person's. Now that session gets no role, no
  mission and no lead: it is shown as one that may be the agent, and the person says so by
  linking it. A record an older volee left without an id is in that case: its agent leaves
  the tree at the update, until it is linked.
  The start of an id is written at once, and gives a role only when the session is proven
  to be born of that launch: one session alone has it, and its conversation, what volee
  heard of it or Claude Code's own list says that it began since. Until then, and in
  doubt, the session stays apart, and the person can say what it is with `L`. A
  conversation began when its file was made.
  Once its session is known, an agent keeps the name of its launch in volee, even when Claude
  Code gives another one to the session, or the person renames it there. Its card and the window
  of its settings then say what it is called there. `volee tell`, `volee tune` and
  `volee release` take both: the name of the launch first, then the one of the session when it
  is the one of a single agent. Two are a refusal that names them.
- A proposed command (`volee propose`) is typed at the prompt of a shell in a
  floating pane (a split in herdr) and **not** run. That pane never takes the
  keyboard: it opens at a moment the person does not choose, and an Enter
  meant for something else would run it. A line break or a control character
  is refused.
- An adapter closes only the panes it opened, after checking the pane still
  holds the same shell.

## Consequences

volee acts in the person's terminal, so each adapter is something that can be
wrong there. A record outlives its session: an ended agent keeps its role. A
repository Claude Code was never trusted in asks in the new tab, and only the
person answers. The person has to go to a proposal to press Enter: one step
more, in exchange for never running it by accident.

## Alternatives considered

- **The daemon launches.** It does not know which multiplexer and session the
  person is in, and it would own agents.
- **Always background sessions.** No terminal to look at, and nothing lands
  where the person works.
- **Give a proposal the keyboard.** Tried: keys meant for the interface ran
  the command.
