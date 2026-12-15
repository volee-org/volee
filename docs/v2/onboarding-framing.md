# volee v2: the guided start (framing note)

Status: 2026-12-15. Accepted: Jeff answered the questions of section 9 and said
to build. Nothing of it is built yet. Screens are mockups
[49 to 61](tui-mockups/README.md).

**Decided by Jeff on 2026-12-15, on this note** (every recommendation):

- Repositories added later go in `repos.json`; `config.lua` is written only when
  there is none, and wins on the same name (question 1, A).
- The setup opens by itself once, `esc` skips it, `S` reopens it (question 2, A).
- Nothing is hidden: only the opening view and the hints change (question 3, A).
- The AI session types each command, the person runs it (question 4, A).
- Closing a mission is done, as its own task
  ([ADR 0047](../src/adr/0047-a-mission-of-the-terminal-interface-is-closed-by-the-person.md))
  (question 5).
- The demo is a still scene that answers keys (question 6, A).
- The AI review of every finished work is left unticked in the setup
  (question 7, B).

**Decided by Jeff on 2026-12-15, before this note:**

- volee gets a guided start for new users: it teaches what a lead, a mission, a
  coordinator and a worker are, and offers a starting setup that detects the
  configuration, a bit like Rex does.
- The starting setup is **detection plus an AI option**: volee detects by itself,
  without AI, proposes `config.lua` and the hooks, and writes nothing without
  agreement. `volee2 setup` can also open a Claude session with a setup prompt.
- A note and mockups come first.
- The second lot of fixes from the [new user trial](new-user-trial.md) is part of
  this work: a screen that says how to add a repository, a path to type in `+`,
  and the getting started, command line and configuration pages brought up to
  date.

## 1. Goal and non goals

**Goal.** A person who installs volee and knows nothing about it sees their own
sessions within a minute, answers a request from volee within five, and meets
leads and missions when they need them.

**Not goals.** No wizard that must be finished before volee works. No tour that
blocks keys. No setting of Claude Code, of a shell or of a multiplexer is
changed. No new view.

## 2. The first run, step by step

| Step | What the person sees | What is written |
| --- | --- | --- |
| 1. `volee2` | the daemon starts; with no `config.lua`, the **setup** opens once on what it found (49) | a `setup-seen` marker in volee's state directory |
| 2. `↵` | the **colors**, previewed on the whole screen: `↵` keeps one, `esc` skips (added with the themes) | nothing |
| 2b. `↵` or `esc` | the **proposal**, line by line, each one taken or left (50) | nothing |
| 3. `↵` then `y` | what was written, what to restart, how to undo (51) | only the ticked lines, `tui.json` among them when a theme was chosen |
| 4. | their sessions, and the request that waits (53), or the empty tree that teaches (52) | nothing |

`esc` at steps 1 to 3 writes nothing and lands on step 4 (on the colors it
only skips them). The setup never opens
by itself again; `S` reopens it at any time.

### 2.1 What is detected, and how

Everything here is read only, needs no AI and no network, and runs only when the
setup is opened or `c` (check again) is pressed.

| What | How | Note |
| --- | --- | --- |
| Claude Code | `claude --version` | below 2.1.330: said, and nothing else is proposed |
| Permission mode | `permissions.defaultMode` in `~/.claude/settings.json`, that key only | in `auto` mode volee says that permission requests are rare |
| Hooks already there | the hook URLs in the user's, project's and local settings files | volee's are recognised, others are only counted |
| Multiplexer | `REX_BLOCK`, `TMUX`, `HERDR_PANE_ID`, `ZELLIJ` (where volee runs); `rex`, `tmux`, `herdr`, `zellij` on the `PATH` (what exists) | |
| Sessions open | `claude agents --json`: name, directory, status | |
| Repositories | (a) the main checkout of each session's directory; (b) the directory volee was started in; (c) the repositories beside those, one level; (d) a path typed by the person | never a scan of the home directory, never Claude Code's internal files (ADR 0004) |
| Default branch | the branch `origin/HEAD` names, else the branch of the main checkout | shown, not written (below) |
| Hooks file kept out of git | `git check-ignore` | not ignored: the line is left unticked, with a warning, because the file holds a token |
| `git`, `gh`, `delta`, editors | on the `PATH` | as `doctor` does today |

The same facts are printed by `volee2 setup --detect` (and `--json`), which is
also what the AI option reads.

### 2.2 What is proposed

| Item | Ticked at first | Written where |
| --- | --- | --- |
| `config.lua` with the repositories found | yes, when there is none | `~/.config/volee/config.lua` (for `volee2`, under its own home) |
| AI review of every finished work | **no**: it spends quota, so it waits for a yes (question 7) | unticked, that `config.lua` gets `review = { auto = false }` |
| Hooks of a repository | yes where a session runs, no elsewhere | `.claude/settings.local.json`, by the code of `doctor --project` |

Rules:

- **`base` is not written.** `base` in `config.lua` wins over every other source
  ([ADR 0046](../src/adr/0046-the-base-of-a-branch-follows-one-rule.md)), so
  writing the detected default branch would change what a branch started from
  another one is merged into. The screen shows it; you set it when volee says
  "(guess)".
- **An existing `config.lua` is never rewritten.** It is Lua, written by a
  person, possibly computed. Repositories added later go in `repos.json`, a list
  volee owns beside it; `config.lua` wins on the same name (question 1).
- Hooks only in git repositories. `doctor` run elsewhere no longer writes
  without asking: defect D4 of the trial, fixed apart from this work (lot 4).
- The daemon rereads the repositories without a restart, so that a held
  permission is not lost.
- Sessions already open are listed with what to do to give them the hooks.

### 2.3 The AI option: `volee2 setup`

The screens above are the setup without AI. From a shell, `volee2 setup` prints
what was found, says what the session may do and asks (60). On the screen, `s`
in the setup does the same. `y` opens an interactive Claude Code session in a new
tab of the multiplexer (this terminal without one), named `volee setup`.

What Rex does, for comparison: its CLI has `rex skill setup --dry-run` and
`rex skill status`, and its app has an onboarding it draws itself, reopened with
the command "Open Onboarding Session", that includes an agent setup step and the
migration of another terminal's configuration. The two last points come from the
text found in the app's binary; the walkthrough was not run. volee takes the
same three habits: show before writing, say the state at any time, reopen at
will.

The session is started with:

| Flag | Why |
| --- | --- |
| `--permission-mode manual` | every command asks you first |
| `--disallowedTools=Edit,Write,NotebookEdit` | it cannot edit a file |
| `--allowedTools=Bash(volee2 setup --detect --json)`, `--allowedTools=Bash(volee2 propose:*)` | its two commands run without asking, in this session only: one reads, the other types (decided on 2026-12-15, without Jeff) |
| `--model sonnet` | enough for this, and cheaper |
| `--append-system-prompt` (a brief file, as for a lead) | the instructions below |

It **writes nothing itself**: each change is a command it types in a pane beside
with `volee2 propose`, not run, and your `↵` is the agreement (61). Without a
multiplexer it prints the command for you to run, so `↵` or running it yourself
is the one agreement a change needs. The limit, said plainly: your
own `allow` rules in Claude Code could let a command through without asking.

The prompt asks, in this order:

1. Run `volee2 setup --detect --json` and summarise it in five lines. Read
   nothing else of the machine without saying why.
2. Ask at most three questions, one at a time: which repositories matter; whether
   work is usually one task or goals across repositories; whether finished work
   should be reviewed by Claude (it costs quota).
3. Say which of worker, mission and lead fits, using the definitions of section
   3.1, and that all can wait.
4. Propose each change with `volee2 propose -- <command>`:
   `volee2 config init --repo <path> ... [--no-auto-review]`, or
   `volee2 repos add <path>` when a `config.lua` exists, then
   `volee2 doctor --project <path>`. Wait for the person, check with
   `volee2 setup --detect --json`, then go on.
5. Never edit a file, never write `rules.lua`, never touch `~/.claude`. Answer in
   the person's language. End by saying how to undo and that `volee2` opens the
   interface.

New in the command line: `volee2 setup` (and `--detect`, `--json`),
`volee2 repos add|rm|ls`, `volee2 config init --repo <path> --no-auto-review`,
`volee2 demo`.

## 3. Teaching

### 3.1 Glossary, one line each

| Word | Line |
| --- | --- |
| **worker** | One Claude session, one task, one repository, on its own branch. |
| **mission** | One goal that needs more than one task, usually over several repositories. |
| **coordinator** | The Claude session that runs a mission: it splits the goal, launches the workers and reports. |
| **lead** | A Claude session you talk to: it starts workers and missions for you and edits no file. |

The same lines are used on the screens, in the briefs and in the documentation.

### 3.2 The `+` dialog

The three choices are always visible, one line each (54 to 56):

| Choice | Line in the dialog |
| --- | --- |
| worker | one task in one repository, on its own branch. Say it in one sentence. |
| mission | one goal over several repositories. A coordinator splits it. |
| lead | a session you talk to. It starts the others and edits nothing. |

The chosen kind adds two lines at most under its fields: what it costs (a mission
runs several sessions) and when to take it.

The repository field (57) becomes a list **plus "a path"**: typed, completed with
`tab`, checked (a git repository, its main checkout), remembered in `repos.json`
when the box is ticked. Nothing is preselected from a guess: a repository is
preselected only when the selected card is in it, and with none picked `↵`
launches nothing.

### 3.3 The empty tree

With no session, the Tree draws the hierarchy (you, lead, mission, workers) with
one line in each box, then says where to start: run `claude` as usual (52). It is
a static text and replaces today's "no agent yet" box, whose hooks instruction
moves to the setup.

### 3.4 Demo mode

`D` on the empty tree and the first screen, or `volee2 demo` (59): the interface
on an invented machine (repositories `api`, `web`, `docs`), with a lead, a
mission, workers, a permission, a question and a finished work.

- The same screens and keys as the real thing; an answer changes the invented
  state in memory. Nothing else happens.
- No daemon, no Claude Code, no file, no quota. The top and bottom lines say
  `DEMO` at all times; `q` leaves.
- A still scene that moves only on your keys (question 6).

It reuses the snapshot types of the interface; the data of the screen tests
(`crates/volee-tui/src/fixture.rs`) is the starting point.

### 3.5 Progressive discovery

Nothing is locked, hidden or counted. What a person sees follows from what
exists, so there is no stored level:

| While | Opens on | Says |
| --- | --- | --- |
| no session | the empty Tree (52) | run `claude`; `+`, `S`, `D` |
| sessions, no lead and no mission | **All**, with three lines under the list (53) | answer here; `↵` to view; `+` starts a worker |
| a first finished work | the same | the panel shows `d r f m` when it is selected, as today |
| a lead or a mission exists | **Tree**, as today | the three lines are gone |

The status line of a new user carries four keys at most; `?` keeps the whole
map. The five views stay in the header from the start.

## 4. A screen for repositories

`S` opens the setup again (58). With a configuration it shows the repositories:
name, path, where the name comes from (`config.lua` or added here), hooks,
sessions; then those seen and not listed; then the three ways to add one. `+`
adds a path, `space` turns the hooks of a line on or off after showing the
change, `x` forgets a repository added here (never one of `config.lua`).

## 5. Documentation changes, made with the build

| Page | Change |
| --- | --- |
| `guide/getting-started.md` | rewritten around the terminal interface: start, setup, answer a request, a first worker, then leads and missions. The web page becomes a short note until stage 5 decides it |
| `guide/concepts.md` | the four lines of 3.1, and what "on their own" means |
| `guide/cli.md` | `setup`, `repos`, `demo`, `config init --repo`; remove "v2 does not launch agents" |
| `guide/configuration.md` | `repos.json`, what the setup writes; remove the same sentence |
| `guide/interface.md` | `S`, `D`, the path field, what `+` offers with no repository |
| `v2/day-of-use.md` | point to `volee2 setup` |
| an ADR | the setup writes only on agreement, never rewrites `config.lua`, and may open a Claude session |

Screens and help print the name the program was run as (`volee2` here), so that a
new user is never told to type the old tool (D8).

## 6. Cost at rest

Nothing runs when nothing happens.

- Detection runs when the setup opens and on `c`; never on a timer, never from
  the daemon.
- The empty tree, the hints and the glossary are static text.
- The demo has no daemon and no timer.
- The repository list is read when the daemon starts and when volee changes it.
- The AI option is a session you opened; it costs what you say to it, and nothing
  once closed.

## 7. Plan

Defects D4 (`doctor` outside a repository) and D5 (duplicated blocks of
`example.lua`) of the trial are being fixed by lot 4, not by stage 1.

| Step | Content | Proof |
| --- | --- | --- |
| 1 | detection (`setup --detect`), `repos`, `config init --repo` | unit tests on fake homes and temporary repositories |
| 2 | setup screens, repositories screen, path field, `+` texts | screen snapshots; a trial on an empty home in a sandbox |
| 3 | empty tree, progressive discovery, demo | screen snapshots |
| 4 | `volee2 setup` with Claude | a real trial with a small model: what was proposed, typed, not run |
| 5 | documentation, ADR, and a new user trial again | the trial written in `docs/v2/` |

## 8. Risks

| Risk | Answer |
| --- | --- |
| The token of a hooks file committed | `git check-ignore` before writing; unticked and warned when not ignored |
| A person presses `↵` twice and writes everything | the write asks `y`; each file and its content is on screen before; `doctor --remove` undoes |
| Detection lists repositories that are private or irrelevant | one level beside known ones, all unticked but those with a session; nothing leaves the machine without the AI option |
| The AI session runs a command by itself | manual permission mode, no edit tools, only `setup --detect` and `propose` allowed for that session; your own `allow` rules remain the hole |
| Reading `~/.claude/settings.json` breaks with a new Claude Code | two keys only, tolerant reader, an unreadable file is said and skipped |
| Two places for repositories confuse | the screen says which, and `config check` lists both |
| Teaching promises what does not exist | closing a mission (D3) now exists (ADR 0047) |

## 9. Questions for Jeff

Answered on 2026-12-15: the answers are at the top of this note.

1. **Where do repositories added after the first run go?** A: in `repos.json`,
   a list volee owns; `config.lua` is written only when there is none. B: volee
   edits `config.lua`. C: volee prints the lines and you paste them.
   Recommendation: **A**, the only one that never breaks a hand written Lua file.
2. **Does the setup open by itself?** A: once, when there is no `config.lua`,
   `esc` skips. B: never; the empty screen offers `S`. Recommendation: **A**:
   in the trial, nothing led a new user to it.
3. **Progressive discovery.** A: nothing hidden, only the opening view and the
   hints change. B: views and `+` choices appear once used. C: a guided tour in
   steps. Recommendation: **A**.
4. **The AI session: who runs the commands?** A: it types them, you press `↵`.
   B: it runs them after Claude Code's permission dialog. Recommendation: **A**.
5. **Done by lot 3, [ADR 0047](../src/adr/0047-a-mission-of-the-terminal-interface-is-closed-by-the-person.md).**
   **Closing a mission (D3)** was impossible. A: fix it as its own task
   before the teaching ships. B: ship and say in the glossary that a mission ends
   when its sessions do. Recommendation: **A**.
6. **The demo.** A: a still scene that answers your keys. B: a scripted story
   that plays by itself. Recommendation: **A**, no timer, nothing to maintain
   beyond the data.
7. **AI review of finished work** in the proposal. A: ticked, as today's default,
   with its cost said. B: unticked, to spend no quota without a yes.
   Recommendation: **B** for a new user: the setup is where a yes can be asked.
   Mockup 50 draws B; an existing `config.lua` keeps what it says.

## Not covered

From the same trial, and not in this work: the lead cannot follow what it
launched, its instructions give no model for what it launches, worktrees cannot
be tidied while their agent runs, and the lists that do not refresh (D7).
