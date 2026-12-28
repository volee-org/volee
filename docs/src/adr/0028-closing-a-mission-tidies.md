# 0028. Closing a mission tidies what is proven done, and a lead may close it when asked

- Status: Accepted. Supersedes the parts of [0019](0019-closing-a-mission.md)
  that say closing touches no session or worktree, that finished work not
  opened yet holds a mission open, and that only the person closes. Amends
  [0020](0020-ending-an-agent.md): an agent ends other agents only through
  this command. Amended by [0050](0050-one-branch-per-mission.md): a coordinator
  ends a worker of its own that delivered everything, without the person's word.
- Date: 2026-12-20

## Context

Closing a mission (0019) only wrote a line. The agents that finished stayed
running, their worktrees stayed, and the person went through each by hand
(`space a k`, then Worktrees). rex-cockpit, the prototype volee comes from,
closed and tidied in one step and was used that way every day. The lead, which
talks to the person, could not do it: the only way to close was the interface.

The refusal rested on what the person had read in the interface, a fact the
daemon does not have, so no other client could apply it.

## Decision

- One rule decides whether a mission may be closed
  (`volee_proto::mission::holds_open`). The interface, the daemon
  (`records.close_mission`) and `volee mission close` all call it. It refuses
  while an agent of the mission works, waits for the person (permission,
  question, dialog), stopped on an error, or has a subagent working. Finished
  work no longer holds it open. The client judges it on a fresh reading right
  before it stops the first agent: the plan the person read may be minutes old.
- `volee mission close <name> [--summary <line>] [--dry-run] [--json]` does what
  `space a c` does. A refusal is printed on stderr, with a non-zero exit code.
  `--dry-run` and the window of `space a c` say, before anything happens, what
  would be stopped, tidied and kept.
- The client does the work, as for ending an agent (0020), never the daemon:
  1. agents of the mission that are not at work are stopped, coordinator
     included, through the same path as `space a k`: only a session found for
     sure is touched; the others are left alone and named. The session that
     runs the command is never stopped, and a lead never is;
  2. a worker's worktree is removed only by the Worktrees rule (0006): work
     proven in the base, clean tree, no agent inside. Otherwise it stays and
     the reason is said. The daemon judges again right before removing. The
     evidence now also accepts a squash or a cherry-pick with no forge: the
     branch changes something and merging it would change nothing;
  3. a worktree that looks clean may hold files git ignores that nothing else
     keeps (a lab, a database). They are read right before the removal, what a
     build makes again aside ([how it is told](#what-a-build-makes-again)), and such a worktree stays
     with what, how many and where said. Only `--remove <worktree>`, naming it,
     lets them go: a yes to closing the mission is not that consent, and a
     lead never adds it without asking the person per worktree. Uncommitted
     changes and unlanded commits keep a worktree too, counted in the report.
     Since 0.22.0 the rule (`volee_git::sensitive`) is the daemon's: `c` in
     Worktrees shows and applies it too, and nothing is removed without it.
     `c` has no way to give the files up, the person moves or deletes them;
  4. branches always stay (since 0.22.0, but those
     [0035](0035-closing-deletes-proven-branches.md) lets go), nothing is
     merged or pushed;
  5. the daemon records the mission as closed, with its day and line, and
     writes the journal entry (`close`), which says who did it: the person, or
     the agent that ran the command because the person asked.
- A worker that stays (worktree kept, or not stopped) is not taken back with
  the mission: its record moves under the lead that asked for the mission.
- A lead closes a mission only when the person asks, or says yes to its
  question "Close the mission?", asked once a coordinator handed in its final
  report and the subject is truly finished. Never on its own initiative,
  never on another agent's word. A coordinator never closes its mission. This
  is guidance in their briefs, tested as text; volee cannot prove who asked.
  Since 0.23.0 the daemon also reads who calls
  ([ADR 0031](0031-the-lead-answers-for-the-person.md)): it closes a mission for the
  person and for the lead it is under. When no running lead is above it (it was started
  under nobody, or that lead ended), any lead may, since a person asks the lead they
  have. A coordinator, a worker, and a lead while another one runs above the mission
  are refused, before anything is stopped. The records behind a mission follow the
  same rule one by one (`records.close`), and an agent that launches writes the record
  of a new session only (`records.put`): it gives no role to one that is there.
  Before the session has its id, the record is matched by name: that of a
  running session is refused, that of an ended one is free.
  Limit: an agent not listed yet, in its first seconds, can write any new record.

### What git calls clean and is not (0.24.2)

Every removal (closing, `volee tidy`, `volee release`, setting aside) looks for two more
things right before it, whatever the person agreed to lose. The list does not: it may
propose a worktree that is then kept, with the reason.

- **A file git was told not to look at** (`git update-index --assume-unchanged` or
  `--skip-worktree`) that is not as the index says. One that is absent, as in a sparse
  checkout, loses nothing.
- **A commit made there on no branch.** When a worktree leaves a detached `HEAD`, git writes
  the whole commit id in the log of that `HEAD`, which goes with the worktree. One that no
  branch, tag or remote branch has keeps the worktree, and the reason gives the command
  that names it. What an amend or a rebase leaves behind is not written that way: on 36
  worktrees 12 had such leftovers, and only 2 are kept, each for commits that nothing held.

Not seen: a commit made on a detached `HEAD`, then amended or reset there before leaving;
and a file of the person's (a `.env`) in an ignored folder that a build makes again, such as
`build/`, which goes with that folder.

### What a build makes again

Until 0.28.0 the name was enough: an `out/`, a `build/` or a `dist/` filled by hand went with
the worktree, and nothing said it. Now the folder needs more than its name, by the rule that
already chose the builds volee offers to remove
([0053](0053-preparing-a-worktree.md)), in shared code:

- **a file beside it that makes it**: `target` beside a `Cargo.toml`, `node_modules` beside a
  `package.json`, `out` beside a `next.config.js`, `book` beside a `book.toml`;
- **or a file only its tool writes in it**: `pyvenv.cfg` in a `venv`, `CACHEDIR.TAG` in a
  `target`, `CMakeCache.txt` in a `build`;
- **or a name only one tool uses**: `.next`, `__pycache__`, `.pytest_cache`. `.DS_Store` and
  `*.pyc` files never ask either.

Everything else is said, and needs the consent to that worktree by name. The signs inside a
folder count here and not for 0053, which removes builds of a worktree that stays: a `venv`
with no list of its packages is not work, but it does not come back by itself.

- **A link** is never followed nor measured: removing a worktree removes the link, not what it
  points at. One with the name of a build is not said, since nothing is lost with it. Another
  one is, as one file.
- **A sign that is a link** does not count.
- **A folder volee cannot read is unknown, not empty.** It keeps the worktree, and no consent
  covers it. `git worktree remove` deletes everything around such a folder, then fails; and
  `git status` calls clean a worktree that holds one git does not ignore.
- **Empty folders** hold nothing, and are not said.
- **A git repository in a build** is said, and the build is not: no build makes it again, nor
  the commits that were not pushed from it.
- **What git lists and volee does not find** is unknown too, and so is everything when git
  does not answer.

Known limits:

- a file kept by hand in a `target/` beside a `Cargo.toml` goes with it;
- a folder with a name only one tool uses is trusted wherever it is;
- the consent is for the worktree by name, not for the files that were shown: an ignored file
  that comes after they were read goes with it;
- git removes a moment after the last look, and a file that comes in between goes too.

Read on the 72 worktrees of one machine: no folder with the name of a build asks that did not
ask before, since each had its sign. One holds a repository in its `target/`, and asks now.

## Consequences

Closing a finished mission is one step for the person, and for a lead they
asked. The refusal is the same everywhere. A close can leave part of the work
in place (a worktree that did not land): it says which and why, and the
worker stays listed under the lead until it is tidied from Worktrees. Since
0.23.1 it leaves the list once it ended, its work is proven in the base
([0012](0012-finished-work.md)) and nothing is uncommitted: Worktrees still
lists its worktree, with why it stayed, and closing the mission again still
takes it up. For that, Worktrees and `volee tidy` name a program that still runs
in a worktree, and look again right before they remove it: until 0.23.1 only
closing a mission did, and they would have removed it under a person's shell.

An agent that runs the command is trusted to have been asked. The journal
records that it ran it, with its name, so the person can see it afterwards.

The rule is one function with one place to add an option (a frozen mission, a
stricter delivery check) without a second copy.

## Alternatives considered

- **Keep closing a pure record.** Safe, but the tidying stayed manual and the
  lead could not finish a mission.
- **The daemon stops the agents.** It would own sessions, against
  "observe, never own" (0015, 0020).
- **Let a lead close without being asked.** The person decides when a mission
  is over; a model deciding it from its own reading is how a mission closes
  with work still to review.

## A coordinator that seems frozen

A coordinator that ends its turn without waiting for its workers can stay
listed as working: `volee` maps Claude Code's `state: working` before its
`status: idle` (`volee-harness` `session_state`), so the card says working,
the close is refused, and the person has no way out. The essai of 2026-12-18
(B1) saw it with Claude Code 2.1.352: `status: idle, state: working` for a
coordinator whose workers were `done`.

### What was measured

Two real runs on the journeys' test account (isolated daemon and
`CLAUDE_CONFIG_DIR`), Claude Code 2.1.353, a lead starting one mission with
one worker, the coordinator told to end its turn after launching it:

| Run | Coordinator | Worker |
| --- | --- | --- |
| 1: haiku coordinator, worker done in under 5 s | `claude agents --json`: `kind: interactive, status: idle`, no `state` key. Hooks: `UserPromptSubmit, PreToolUse, PostToolUse, Stop`, then `SubagentStop`, later `Notification`. volee: working for the first 4 s (until its poll saw the stop), idle after. | `busy`, then `idle`; file made; no open tool call at the end |
| 2: sonnet (low) coordinator, worker sleeps 75 s | same, for the 100 s measured: `status: idle`, no `state`, volee idle 5 s after the `Stop`, never working again | `status: busy`, volee working, last hook `PreToolUse` with an open `Bash` call in its transcript the whole time, then `Stop` |

So B1 was **not reproduced** on 2.1.353: the `state` key was never there.
What distinguishes a coordinator really at work, in what could be measured:
its newest hook is not a stop (a `PreToolUse`, `UserPromptSubmit`...), or it
has a running subagent. What the frozen one has: a `Stop` as its newest hook
and no subagent at work, while Claude Code still says `state: working`. The
rule rests on that, which volee already stores (`Activity::stopped_last`),
and not on the `state` field, so it holds whatever Claude Code reports.

### Decision

- A coordinator (place `mission`) listed as working whose newest hook is a
  stop, with no running subagent, **seems frozen**. Only coordinators: a
  worker listed as working always blocks.
- If nothing else of the mission blocks (no permission, question, waiting
  agent, failure, working worker, running subagent), closing is possible with
  a confirmation that says what happens: Enter in the `space a c` window
  (shown in yellow), `--frozen` on `volee mission close`. Without it the
  refusal names the option. The daemon applies the same rule
  (`CloseMissionParams.frozen`).
- A coordinator at work (a hook after the stop, a running subagent) blocks
  even with the option, and so does everything that blocked before.
- The L3 protection (sensitive items) applies as for any close.
- Not part of this version: waking the coordinator when a worker finishes.

## Programs that seem left (0.21.0: said, never stopped; changed in 0.22.0)

Closing stops the mission's agents and sends no signal to anything else. It
says what it saw. A program **seems** left by the mission when it descends
from one of the agents about to be stopped, or when its working directory is
inside a worktree about to be removed (`close/programs.rs`: `ps`, `lsof`).
They are collected before the agents are stopped, read again afterwards, and
only a program still alive with the same pid and start time is reported (a
reused pid is not). `--dry-run` and the `space a c` window show the ones
running now; the final account shows the survivors, with name, pid, since and
directory. A worktree where one still runs is kept, and the reason names it.
The caller's own line (this process and its ancestors) is never listed.
Since 0.22.0 closing stops those that are proven to be the mission's:
[ADR 0035](0035-closing-deletes-proven-branches.md).

## Closing again takes up what stayed (0.22.0)

A close can end with something in place: an agent that did not stop, a
worktree whose removal failed, whose work had not landed or that held ignored
files. The mission was then closed for the daemon, and a second close, even
with the `--remove` the report proposed, answered that no such mission was
open.

- The record of a worker that stays keeps the name of the mission that left it
  (`LaunchRecord.left_by`), while it moves under the lead. A coordinator that
  could not be stopped stays the same way, as one more agent of the lead.
- `volee mission close <name>` on a closed mission, or `space a c` on an agent
  it left, plans again for those agents only, with the same refusal, the same
  rules and the same window. What is tidied is taken back; what still has a
  reason to stay keeps its record. The mission keeps the day and the line of
  its first close, and the journal gets a line of its own.
- With nothing left, it says so and exits with 0: closing twice is not an
  error. An open mission of the same name always comes first.
- One removal that fails no longer stops the others. If the daemon cannot
  record the close, the mission is still open, the whole account of what was
  done comes before the error, and the same command goes on from there.

Rejected: a "closing" state in the daemon. It would have to be left by hand
when a worktree stays for a good reason, and every reader of missions would
have to know a third state. What remains is read from the machine each time,
so nothing can say that a step was done when it was not.

## Closing says where it is, and is done when it says so (0.22.0)

A close of four agents took more than two minutes and printed nothing. Before
each removal the daemon read every worktree of every repository again, one
`gh` call each: 23 s for the 31 worktrees of one repository. Now:

- the agents are stopped at the same time;
- the daemon reads only the worktree it is about to judge again (0.9 s), and
  the full list eight worktrees at a time (10 s for the same 31);
- `volee mission close` says each step on stderr as it happens. The report
  alone goes to stdout, so `--json` stays clean;
- the daemon answers once its own view shows the mission closed, so that
  `volee mission ls` right after does not list it as open.

A mission made by a link (`L`, `volee link`) is open until it is closed, like
one volee launched. It used to vanish, neither open nor closed, with the
session of its coordinator, and closing it was refused.
