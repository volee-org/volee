# New user trial of volee v2

2026-12-15, `v2` at e9f6853, the installed `volee2`, Claude Code 2.1.347, Rex.

One agent played a person who has volee v2 and its documentation, and has never
used rex-cockpit: first launch, configuration, a lead, a mission over two
repositories, a worker, reading and merging the work, tidying the worktrees.
Nothing was fixed. Each defect below says what was seen and how to see it again.

## Verdict

The main path works end to end: `+` launched a lead, its mission and a worker in
tabs of the same Rex session, the Tree showed them as cards, and the finished
work could be read, reviewed, merged and tidied from the interface.

A new user is stopped twice:

1. **Finding out how to add repositories.** The interface never says it.
2. **The third merge.** After two merges, the last branch of a repository was
   compared with an unrelated old branch and could not be merged. The `base`
   setting that should settle it is not read for these sessions.

And one thing has no way to be done at all: closing a mission.

## Setup, and where it differs from a real first run

- Own home (`VOLEE_V2_HOME` in a temporary directory), so own socket, database
  and token. Jeff's daemon stayed on port 47835 with `~/.local/volee-v2/home`;
  the trial's daemon listened on 47999.
- `VOLEE_LAB_REGISTRY` and `VOLEE_LAB_REPOS` empty: nothing read from
  rex-cockpit.
- Repositories: `cockpit-sandbox/alpha` and `beta` (no remote). Agents: haiku.
- A `config.lua` existed **before** the first launch, with three settings a new
  user would not write: `hooks.port = 47999`, notifications off,
  `review.auto = false` (the trial daemon sees every session of the machine).
- `volee2` was added to the `PATH` of one shell, not with `fish_add_path`.
- The interface ran in a 190x50 pane. No Rex client was attached, so the
  agents' tabs stayed at 80x24.
- No permission and no question came up (auto mode), so those decisions were not
  tried.

Captures (text and `vt`) are in `.lead/newuser/` of the main checkout, numbered
in the order of the trial. They are not committed: they show the other sessions
of the machine.

## Steps

| # | Check | Result | Captures |
| --- | --- | --- | --- |
| 1 | `volee2` on an empty home starts the daemon and the interface | pass | 02, 03 |
| 1 | The interface says how to add a repository or hook one | **fail** | 02, 04, 05 |
| 1 | `volee2 config init`, then `repos`, then `config check` | pass, see D5 | 06, 08 |
| 1 | `volee2 doctor --project` on both repositories | pass, see D4 | 08 |
| 1 | The documents agree and lead a new user to `+` | **fail** | |
| 2 | Lead from `+`, haiku chosen in the dialog, new tab of the same session | pass | 11 to 14 |
| 2 | Mission over `beta` and `alpha`, launched by the lead | pass | 14, 15 |
| 2 | Worker on `beta` from `+`, under the lead | pass | 28, 29 |
| 3 | Tree: lead, mission, its two workers and the lead's worker as cards | pass | 22, 30 |
| 3 | All: one line per agent with role, branch, changes | pass | 23 |
| 3 | Worktrees: each worktree and its branch | pass | 27 |
| 3 | Worktrees: each worktree's base | **fail** (not shown) | 27 |
| 4 | Read a finished work, diff in a floating pane, review on request | pass | 33 to 37 |
| 4 | Merge `alpha-notes`, then `todo`, into `main` | pass | 38, 39, 45 |
| 4 | Merge `beta-notes` into `main` | **fail** (D1, D2) | 46 to 53 |
| 4 | Ask for a fix (`f`): delivered, the agent rebased, the merge then passed | pass | 55 to 60 |
| 4 | Close the mission | **fail** (D3) | 79 |
| 4 | Remove a worktree whose agent still runs: refused, with the reason | pass | 63 |
| 4 | Remove the three worktrees once the agents had ended | pass | 68 to 75 |
| 4 | Branches kept by volee | pass | 77 |

The first merges ran only with both main checkouts clean and on `main`.

## Defects

### D1. After a merge, a sibling branch gets the wrong base (high)

`beta` held three branches forked from the same `main`: `beta-notes`, `todo`
(both made by `claude -w`) and an old, unrelated `worktree-t1-permission-http`.
`beta-notes` showed `main` as its base. After `todo` was merged, its base became
`worktree-t1-permission-http`, and `m` then `y` answered "Not merged, nothing
changed: ... it has `main` checked out, not `worktree-t1-permission-http`: check
`worktree-t1-permission-http` out there first" (captures 46, 51).

Following that advice would merge the work into the old branch.

Why: the reflog of a `claude -w` branch says `Created from <commit>`, not a
branch name, so `base_of` (`crates/volee-git/src/cli.rs`) falls back to
`nearest_branch`. `main` was then 2 commits ahead of the fork (the merge of
`todo`), each sibling only 1 (capture 50). By that rule, with no old branch the
already merged `worktree-todo` would have been picked (read in the code, not
tried).

To see it again, in a repository without a remote:

1. Two `claude -w` workers from the same `main`, each committing a new file, and
   a third branch with one commit of its own on that same `main`.
2. Merge the first worker in volee.
3. Open the second: the header reads `→ <third branch>` instead of `→ main`.

Fixed afterwards: one rule for the base
([ADR 0046](../src/adr/0046-the-base-of-a-branch-follows-one-rule.md)), replayed
in `crates/volee-git/tests/git_cli/base.rs`. This also settles D2.

### D2. `repos.<name>.base` is ignored for the sessions volee observes (high)

`beta = { path = "...", base = "main" }`, `config check` valid, daemon
restarted: `beta-notes` kept `"base": "worktree-t1-permission-http",
"base_source": "nearest"` (captures 52, 53, 54).
`git_facts` (`crates/volee-daemon/src/agents_view.rs`) calls `base_of` and never
looks at the configuration, while the Worktrees screen does use it. The
configuration guide says `base` is "the branch work is compared with, and merged
into".

The interface offers no way to choose the base. The way out found was `f`,
asking the agent to rebase onto `main`.

### D3. A mission cannot be closed (medium)

The mission launched with `+` is shown under MISSIONS. No key closes it.
`volee2 mission ls` answers "No open missions. Start one with `volee mission
new ...`" and `volee2 ls` "No mission agents" (capture 79): these commands read
the 0.x registry. Once its sessions ended, the mission, the lead and the three
workers left the interface altogether, also with `.` (captures 80 to 83); only
the Journal keeps a trace of the merges.

Fixed afterwards: `x` closes a mission, its agents stay listed until then, and
both commands read what the interface shows
([ADR 0047](../src/adr/0047-a-mission-of-the-terminal-interface-is-closed-by-the-person.md),
[trial](close-mission-trial.md)).

### D4. `volee2 doctor` writes hooks wherever it is run (medium)

Run without `--project` from a directory that is not a repository (the folder
that holds the repositories), it created `.claude/settings.local.json` there,
with the token, without asking (capture 06). Seen by accident during the trial;
`doctor --remove` took the entries out but left the file as `{}` (capture 07).
The file and its folder, both created by that run, were then deleted by hand.

Fixed afterwards: hooks go only into a git repository, at its root or
named with `--project`, and `--remove` deletes a file `doctor` created that
holds nothing else ([trial](small-defects-trial.md)).

### D5. The example `config.lua` has two `notifications` blocks (medium)

`volee2 config init` writes `notifications = { ... }` twice (also two comments
each for `diff` and `editors`). The second table replaces the first, so a
setting uncommented in the first block does nothing and nothing says so. Proof:
an unknown key in the first block passes `config check`, the same key in the
second is an error (capture 84). Source: `crates/volee-config/src/example.lua`.

Fixed afterwards: one block of each, with a test. `config check` does not
warn about a key assigned twice: Lua drops the first value while it builds the
table, so seeing it would take a Lua parser of our own.

### D6. `daemon status` says "agents 0, events none" (low)

While `volee2 events` listed 71 stored hook events of five agents (capture 84).

Fixed afterwards: the line counts what `ls` lists and the stored hook events.

### D7. Lists that do not follow (low)

- After a merge in Messages, the cursor stays on the line that left: no line is
  highlighted and `m` does nothing until an arrow is pressed (41, 42).
- Worktrees does not reread by itself: 20 s after its agents ended, a row still
  said "is in it" (72, 73). After `y`, about 10 s pass with nothing saying that
  volee works, and the removed row can still be listed afterwards (76, 78).

Fixed afterwards: the cursor follows, Worktrees is read on the changes of
agents, and a removal says it works ([trial](small-defects-trial.md)).

### D8. It says it is `volee` 0.18.0 (low)

`volee2 --version` and `daemon status` print 0.18.0, the version of the tool v2
replaces. Help and some messages say `volee` where the person must type
`volee2`; on this machine `volee` is the old tool.

Fixed afterwards, without changing the version number: `--version` and
`daemon status` add the commit, and help and messages name the typed command.

## Friction for a new user

First launch and configuration:

- The first screen lists every Claude Code session of the machine under "on
  their own", and says nothing about hooks, `doctor`, `config.lua` or
  repositories. `?` lists keys only.
- With no repository configured, `+` still offers one, guessed from where agents
  already run (here `volee`), with no way to type a path and no word about
  `config.lua`. The first `↵` could launch in a repository the user never chose.
- `doctor` and `config check` do not say that no repository is configured
  (`config check` does say "none", `doctor` says nothing).

Documents:

- Getting started goes daemon, `doctor`, `volee ui` (the web page). It never
  mentions the terminal interface, `repos` or `+`.
- The interface guide says `+` offers the repositories of `config.lua`; the
  day-of-use guide adds rex-cockpit's list; neither says what happens with none.
- The CLI and configuration guides still say "v2 does not launch agents".
- The day-of-use guide, not the guide of the site, is where a user learns to
  type `volee2`.

Launching and following:

- The lead said it had no way to follow the mission it launched (in French: "I have no
  channel to follow"): its instructions give the launch commands, not
  `volee agents`. The coordinator found that command by itself.
- The lead's instructions give no model for what it launches: without being
  told, its missions run on Claude Code's default model, and the lead's dialog
  has no worker model field.
- The Tree shows the tree of the selected agent. After launching from a
  selection outside it, the new cards are only in the rail until the lead is
  selected.

Finished work and tidying:

- `m` on a line of Messages opens the work; a second `m` asks to merge.
- The summary shows the agent's Markdown as raw text.
- A merged work reads "no commit" on its card, as if nothing had been done.
- Removing a worktree needs its agent ended, and volee has no action for that:
  go to each tab (or `↵`) and type `/exit`, then answer Claude Code's "Keep or
  Remove worktree". "Remove" there deletes the branch too, which volee never
  does.
- Worktrees lists the repositories of every running agent, not only the
  configured ones, and the cursor starts at the top, here on a repository the
  trial had nothing to do with. `c` asks to confirm and needs proof, which limits
  the risk.

What needed no rex-cockpit knowledge: everything above was reached from the
interface, the documents and `--help`, except D1 and D2, where the code had to
be read to understand the refusal.

## What worked well

- The `+` dialog shows the command before running it, and offers the model and
  the effort.
- The launch report names the tab and the directory.
- The live view (`↵`) says which agent gets the keys, how to leave, and that the
  pane is gone when it closes.
- The merge confirmation and its result say what happens, the tip, the merge
  commit and the proof. A refusal changes nothing.
- A fix request reached a running agent in a few seconds, and it did what was
  asked.
- Tidying refused what it should and kept every branch.

## State left behind

- `alpha` `main`: 93795ee to fd6a77c (`NOTES.md`).
- `beta` `main`: 1d8497d to 3bd0684 (`NOTES.md`, `TODO.md`).
- Both clean. The branches `worktree-alpha-notes`, `worktree-beta-notes` and
  `worktree-todo`, created by the trial and merged, were deleted by hand after
  volee had removed their worktrees. What was there before (`feat/square` and
  its locked worktree in `alpha`, `worktree-t1-permission-http` in `beta`) is
  untouched.
- Hooks removed; `beta`'s settings file, which did not exist before, deleted.
- Trial daemon stopped, Rex session `rc-test-volee-newuser` closed, every agent
  of the trial ended.
- The other volee2 daemon of the machine saw the trial's sessions like any
  session. Whether it reviewed their work was not checked.
