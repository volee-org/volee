# volee v2: the terminal interface (framing note)

Status: 2026-12-14. Stages 2 to 4 are to be built from this note right away,
without Jeff validating it first (his decision, same day). Stage 5 and every
removal wait for him. Screens are drawn in
[`tui-mockups/`](tui-mockups/README.md).

**Decided by Jeff on 2026-12-14:**

- The TUI is in Rust with ratatui: same language as the daemon, shared types,
  one binary, instant start, little memory, and the cockpit-style rendering of
  0.18 can be reused.
- "UI-wise it must roughly match rex-cockpit."
- The v2 web page stays untouched for now; its removal is stage 5, after his go.
- The new volee installs apart, as `volee2` in `~/.local/volee-v2`; 0.18 is
  not touched.

This note replaces what [`framing.md`](framing.md) says about the interface
(its web UI, the scope of its "v1 inbox", its staged plan). What it says
about observing Claude Code, the checks T1 to T3 and the Lua rules still
holds.

## 1. Why

After seeing the v2 web page, Jeff said (2026-12-14):

> I want to keep an ultra light and fast TUI interface. rex-cockpit is
> roughly the prototype; I want volee to be the equivalent tool, independent
> of Rex, but compatible with any multiplexer: e.g. a "see" button that takes
> you to the right tab in Rex, but not only Rex: any multiplexer, Zellij,
> herdr...

Validated the same day: the v2 Rust daemon stays; `volee` becomes a TUI
client of it, with no embedded terminal; decisions are taken in the TUI;
`Enter` takes you to the agent's real terminal; the web page and the 0.18
embedded terminal go. rex-cockpit stays the lab until volee covers Jeff's use.

## 2. Goals and targets

**Goal.** One screen that says which agent needs you, lets you decide in a
few keys, and takes you to its terminal when you want more.

**Not goals.** volee is not a multiplexer, not an editor, not a diff viewer
and not a terminal emulator. It never reads a terminal's screen.

| What | Target | How it is measured |
| --- | --- | --- |
| Start to first full screen, daemon running | under 50 ms | pty harness: spawn to last byte of the first frame |
| Start with the daemon stopped (volee starts it) | under 500 ms | same |
| CPU of an idle TUI | under 0.1 s of CPU time over 10 idle minutes | `ps -o time` before and after |
| Redraw | zero bytes written while nothing changes | count the bytes of the pty |
| Memory of the TUI, 50 agents | under 20 MB resident | `ps -o rss` |
| Hook event to screen | under 1 s | timestamps of the daemon and of the pty |
| Key on a permission to the agent resuming | under 200 ms | timestamps of the key and of the next hook event |

A change is: an event from the daemon, a key, a resize, or a visible time
that moves. Ages are shown in minutes; the only per-second redraw is the
countdown of a held question while it is on screen. There is no spinner and
no animation.

For scale, measured on Jeff's machine on 2026-12-14: the lab's cockpit (Bun),
running for 30 hours, had used 253 minutes of CPU (about 14 % of a core on
average, with many agents) and held 392 MB. One demo render of it takes
40 ms and 68 MB.

## 3. Architecture

```mermaid
flowchart LR
  CC[Claude Code sessions] -- http hooks --> D
  subgraph D[volee daemon: observes, owns no terminal]
    H[hook server, loopback HTTP]
    P[claude agents --json]
    T[transcript reader]
    G[git and gh]
    R[Lua rules]
    DB[(SQLite)]
  end
  D <-- JSON-RPC, Unix socket --> TUI[volee: TUI and CLI]
  TUI -- adapter --> MX[Rex, tmux, herdr, Zellij]
  TUI -- runs --> ED[editor, diff tool]
```

The daemon stays needed when the TUI is closed: it receives the hooks and
holds a permission until the answer (ADR 0038).

### Who does what

The split changes in one place: **the adapters and every program the person
sees move from the daemon to the client.** The daemon is long-lived and has
the environment of whatever started it. The TUI has the person's own: which
multiplexer it sits in, which client to move, the `PATH`. So the client runs
the adapter, the editor and the diff tool; the daemon only says where an
agent is (process id, directory, pane variables) and expands the command.

### Transport: JSON-RPC on the daemon's Unix socket

The daemon already has both: a JSON-RPC socket with a client crate and event
subscription (`volee-proto`), and the HTTP API with server-sent events that
feeds the web page.

| | Unix socket | HTTP and SSE on loopback |
| --- | --- | --- |
| Access control | file permissions, nothing to carry | token, `Host` check against DNS rebinding |
| Client code | exists, blocking, no new dependency | an HTTP client and an SSE parser |
| Requests and pushed updates | one connection, both ways | a stream plus one request per action |
| Several installs side by side (`volee2`) | one path per state directory | one port and one token each |
| From another machine or a phone | no | possible |

**Choice: the socket.** Nothing in the goals needs a remote client. HTTP
stays only where Claude Code requires it: the hooks.

### The API the TUI uses

JSON-RPC on the existing socket (`volee-proto`, its blocking client). Types
move from `volee-daemon/src/web/` into `volee-proto`, so both ends share them.
The web routes stay as they are until stage 5: both doors call the same code.

| Method | Params | Result | Web route it mirrors | Stage |
| --- | --- | --- | --- | --- |
| `ui.subscribe` | none | the current `Snapshot`, then a `ui.snapshot` notification at each new revision | `GET /api/inbox` and `/api/events` | 2 |
| `agents.panes` | `session_id` | pane variables, parent pid, pid, cwd | new | 2 |
| `work.get` | `agent` | the finished work, its layers | `GET .../work` | 3 |
| `work.set_risk` | `agent`, level | new risk | `POST .../risk` | 3 |
| `decisions.decide` | `id`, `Decision` | accepted or "already answered" | `POST /api/decisions/{id}` | 3 |
| `decisions.extend` | `id` | new expiry, while a free answer is typed | new | 3 |
| `review.get`, `review.request` | `agent` | the opinion | `.../review` | 3 |
| `work.merge` | `agent`, `tip` | the proof, or why not | `POST .../merge` | 3 |
| `work.fix` | `agent`, text | sent, or why not | `POST .../fix` | 3 |
| `editor.command` | `agent`, editor name, file, line | the words to run, and `pane` or `app` | `POST .../editor` | 3 |
| `journal.list` | `before`, `limit` | entries | `GET /api/journal` | 3 |
| `worktrees.list`, `agents.tidy` | repository | rows; tidy with evidence | `agents.tidy` exists | 3 |
| `records.put`, `records.close` | lead, mission or worker | the record | new | 4 |

`Snapshot` = `{ revision, agents: [AgentCard + role, parent, mission, model,
context_percent, subagents], decisions: [DecisionCard], finished: [..],
threads: [..], journal_tail: [..], error }`. One full snapshot per change,
never a diff: it is small (tens of agents) and cannot drift. The revision
watch that feeds the web's event stream drives it.

`ask_human` questions, today answered only with `volee msg answer`, appear
among the decisions and are answered by `decisions.decide`.

### What the daemon does not know yet

| Screen needs | Source | Stage |
| --- | --- | --- |
| Model and context used | the transcript, through the one tolerant reader (ADR 0040). The window size is not written there, so the percentage is an estimate: 1 M for Claude 5 models, else 200 k, as the lab does | 2 |
| Subagents | `SubagentStart` and `SubagentStop` hooks, already received; their task from the `PreToolUse` of the Agent tool | 2 |
| Where its terminal is | process id, and pane variables sent at `SessionStart` (section 8) | 2 |
| Messages between agents | `PostToolUse` of `SendMessage` (**to verify**) | 3 |
| Worktrees, PR, checks | `volee-git`, `gh` | 3 |
| Lead, mission, worker | a record written when volee launches them (stage 4); before that, open question 1 | 2 and 4 |

## 4. TUI technology (decided)

**Rust with ratatui and crossterm, without an async runtime**: one thread
reads the keyboard, one reads the socket, one channel feeds the loop, which
draws only when it received something. A new crate, `volee-tui`, depending on
`volee-proto` (and on the adapter crate of section 8), started by `volee` with
no subcommand.

Reasons (Jeff): same language as the daemon, shared types, one binary, instant
start, little memory, and the 0.18 rendering is there to reuse:
`crates/volee-tui` on `main` (`theme.rs`, `themes.rs`, `widgets/`, `tiles/`,
`layout.rs`, `keymap.rs`, snapshot tests). Copy what fits, not the program:
0.18 is built around terminals volee holds and reads another protocol.

Set aside: Go (a second toolchain, every type written twice), TypeScript (a
runtime to ship, memory and start above the targets), Python (slow start).

## 5. Screens and navigation

The layout is rex-cockpit's. Its demo, captured on 2026-12-14 with invented
names, is in `tui-mockups/reference-rex-cockpit-*`; the mockups follow it.

```text
 VOLEE  [1 Tree]  2 All  3 Messages  4 Journal  5 Worktrees      daemon ok · rex
 ◉ 2 wait for you    leads · missions · workers · subagents · on their own · PR
 RAIL (32)  | VIEW, thick border                    | MESSAGES (40, Tree only)
 side panel |                                       |
 action panel of the selection (what it does or waits for, and its keys)
 session journal (Tree only, the last lines)
 status line: view or mode, what is selected, keys, ? keys
```

| Columns | What shows |
| --- | --- |
| 150 and more | rail 32, side panel under it, view, Messages column beside the Tree, action panel, session journal |
| 100 to 149 | rail 26, view, action panel |
| under 100 | view and action panel; `Esc` opens the rail over the view |

- **Rail:** `LEADS`, `MISSIONS`, `ON THEIR OWN` (in a multiplexer or a
  terminal), `BACKGROUND`; one line each with a state glyph. A section folds.
- **Tree:** cards for lead, missions and workers (name, model, state, branch,
  context gauge, changes, what it is doing), dotted links, subagents as small
  dots under their worker. Under 130 columns of view, the same tree as an
  indented outline (mockup 02). `.` shows what is hidden (finished, closed).
- **Colors:** the lab's Catppuccin Mocha, foreground on the terminal's own
  background: lavender selection, red waits, green done, blue works, mauve
  sections.
- **Where it differs from the lab, on purpose:** English; no spinner (a
  static `●`, open question 2); decisions answered in the action panel; no
  embedded menus of pane actions.

| Key | View | Shows | Mockups |
| --- | --- | --- | --- |
| `1` | Tree | lead, missions, workers, subagents; sessions of their own apart | 01, 02 |
| `2` | All | one line per agent, most urgent first | 03, 04 |
| `3` | Messages | waiting for you, to read, threads between agents, to tidy | 05, 06 |
| `4` | Journal | launches, messages, decisions, merges | 07, 08 |
| `5` | Worktrees | every worktree, its changes, its PR, its agent | 09, 10 |

volee opens on the most urgent item. **The selection never moves by itself**,
even when something more urgent arrives: the counters and the Messages column
say it. A mission is a card like an agent: `o` opens it (objective, workers,
report; done or abandon after your approval).

## 6. Key map

The complaint about 0.18 was too many shortcuts: no leader key, no chord.

| Where | Key | Action | Stage |
| --- | --- | --- | --- |
| Everywhere | arrows, `hjkl` | move (in the Tree: by the links) | 2 |
| | `g` `G` | first, last | 2 |
| | `Enter` | see: go to the agent's terminal | 2 |
| | `o` | open the card of the selection | 2 |
| | `1` to `5` | views | 2 |
| | `Tab`, `Shift+Tab` | next zone: rail, view, column | 2 |
| | `Esc` | close; else back to the rail | 2 |
| | `.` | show or hide finished and closed | 2 |
| | `/` | filter by name, repository, branch | 2 |
| | `?` | keys of the screen | 2 |
| | `q`, `Ctrl+C` | quit (the daemon keeps running) | 2 |
| Permission | `y` `a` `n` | allow once, allow always (Claude Code's suggestion), deny | 3 |
| | `r`, `t` | deny with a reason, answer in the terminal | 3 |
| Question | `1`-`9`, arrows, `Space`, `Enter` | choose, tick, send | 3 |
| Finished work | `d` `r` `f` `m` | diff, review, ask for a fix, merge (confirm with `y`) | 3 |
| | `e`, `E` | editor at the line, editor on the worktree | 3 |
| Worktree | `d`, `c` | diff, tidy (confirm with `y`) | 3 |
| Everywhere | `+` | new worker, mission or lead | 4 |
| | `m` | write a message to the agent (open question 4) | 4 |

`n` denies, so "new" is `+` and not the lab's `n`. Mouse: a click selects, the
wheel scrolls; nothing needs it.

**One status line** says the view or the mode (`DECIDE`, `REVIEW`, `INSERT`,
`CONFIRM`, `OFFLINE`), what the keys act on, and the few keys that work now.

## 7. Decision flows

### Permission (mockups 11, 12)

1. The `PermissionRequest` hook arrives; the daemon holds it (ADR 0038).
2. The agent turns red everywhere. Selected, its whole request is in the
   panel below, and `y`, `a`, `n` answer it from there: one key.
3. The terminal shows its own dialog too; the first answer wins and the card
   goes.

The daemon answers the held hook with what `Decision` already is today
(`Allow { suggestion }`, `Deny { message }`, `Answer { answers }`,
`Terminal`). Nothing new on the Claude Code side.

Guards against a key meant for something else: `y`, `a` and `n` act only when
the whole command is on screen (otherwise they open the card), and are
ignored for 500 ms after a request appears or changes under the cursor.

### Question (mockups 13 to 15)

Same hold, shorter (2 minutes by default, then the terminal asks). Several
questions are steps of one card. "Other answer" opens a line of text; the
countdown pauses on screen but **the hook's timeout does not**, so the daemon
must extend its hold while the person types (a small change to ADR 0038).
`ask_human` questions look the same and have no countdown.

### Finished work (mockups 16 to 19)

Summary, risk and its reasons, the review as an opinion, what was left open,
then files, plan and commits, scrolled.

- `d` runs the diff tool on `base...branch`: in a floating pane, or, without
  a multiplexer, in this terminal while volee steps aside. Default: `delta`
  when installed, else git's pager; configurable (`lazygit` included).
- `r` asks for the `/code-review` opinion (ADR 0039).
- `f` sends a fix request as your own message to the session (ADR 0041).
- `m` asks once, then the daemon merges by the rules, proves it, and writes
  the journal. Automatic merges stay as today (opt-in per repository).

### When the daemon is unreachable (mockup 30)

The last picture stays, marked old, and decisions are disabled. Agents keep
asking in their own terminal.

## 8. Multiplexer adapters

A crate of its own, `volee-mux`, used by the TUI and the CLI, never by the
daemon.

```rust
trait Multiplexer {
    fn name(&self) -> &'static str;
    fn current(&self, env: &Env) -> bool;                     // volee runs inside it
    fn locate(&self, w: &Whereabouts) -> Result<Option<Found>>;
    fn show(&self, pane: &Pane) -> Result<Shown>;
    fn float(&self, near: &Pane, cwd: &Path, argv: &[String], run: Run) -> Result<Pane>;
    fn open_tab(&self, group: &str, name: &str, cwd: &Path, argv: &[String]) -> Result<Pane>;
}
struct Whereabouts { pid: Option<u32>, parent_pid: Option<u32>, cwd: PathBuf, env: PaneVars }
struct Found { pane: Pane, how: How }         // Variable, Process, Directory (a guess)
enum Shown { OnScreen, PaneOnly(String), AttachWith(String) }  // what to tell the person
enum Run { Typed, Now }
```

Rules: programs are run with an argument list, never through a shell; every
call has a 3 s timeout; a failure is shown in one sentence and changes nothing;
volee closes only panes and tabs it opened itself. The `Terminal` trait of
`crates/volee-daemon/src/web/terminal.rs` (Rex only) is the base of the Rex
adapter.

**Finding the pane**, in this order:

1. Variables sent by the `SessionStart` hook, which is already a silent
   `curl` written by `volee doctor`: `TMUX`, `TMUX_PANE`, `REX_BLOCK`,
   `REX_SERVER`, `ZELLIJ_SESSION_NAME`, `ZELLIJ_PANE_ID`, `HERDR_PANE_ID`,
   and `$PPID`. Checked before use (the pane still exists).
2. The agent's process id, walked up to a pane's shell process.
3. A directory that exactly one pane has: a guess, and said as one.

Nested multiplexers: the pane whose process is the nearest ancestor wins;
`show` then focuses outwards.

### The commands, and what is verified

"Run today" means executed on 2026-12-14 on a throwaway tmux server.

| | Rex | tmux 3.8 | herdr 0.8.2 | Zellij (not installed) |
| --- | --- | --- | --- | --- |
| List panes | `rex ls --format json`, `block.process.get` | `list-panes -a -F '#{pane_id} #{pane_pid} #{pane_current_path} #{session_name}:#{window_index}'` | `herdr pane list`, `pane process-info` | `zellij --session S action list-panes --json` |
| By process id | **verified** (lab, daemon) | **run today** | **not run** | **no process id** (docs) |
| By variable | `REX_BLOCK`, **verified** (no `REX_SESSION` since build 2181) | `TMUX_PANE`, **run today** | `HERDR_PANE_ID` (its skill), **not run** | `ZELLIJ_PANE_ID` (docs); `ZELLIJ_SESSION_NAME` not in the pages read |
| Show | `rex focus <block>`; `session.select` through the app, needs Remote Control (**verified**) | `switch-client -c <client> -t <pane>` then `select-window`, `select-pane`: **run today** from outside, a real attached client moved | `agent focus`, `tab focus`; `pane focus` is directional only. **Not run**; whether an attached client follows is unknown | `action focus-pane-id` (name to verify), `switch-session` moves only the calling client |
| Floating, typed | `session.new_layer` with `initial_input` (**verified**, lab) | `new-pane -d -P -F '#{pane_id}'` then `send-keys -l`, **run today**. Older tmux has no `new-pane`: `split-window` (first version **unverified**) | no floating pane in `--help`: `pane split` then `pane send-text` (no Enter). **Not run** | `action new-pane --floating`, `write-chars --pane-id` (docs) |
| Floating, run | same with the command as the block's | `new-pane ... -- argv` | `pane run` (**not run**) | `new-pane --floating -- argv` |
| Tab | `rex` window in the project's session (**verified**, lab) | `new-window -d -P -F '#{pane_id}' -t <session> -n <name> -c <cwd>`, **run today** | `tab create --cwd --label` (**not run**) | `action new-tab --cwd --name -- cmd` (docs) |

With several tmux clients, `show` moves the one volee runs in; outside tmux,
the most recently active one; with none, it answers `AttachWith("tmux attach
-t ...")`.

### Launching (mockups 25 to 27)

`+` offers a worker, a mission or a lead. As validated, it opens a tab in the
current multiplexer, and a Claude background session without one. The
**client** launches, never the daemon: in a new tab of the current multiplexer, as the lab does in Rex, or
as a Claude background session (`claude --bg`) without one. The form shows
the command before it runs. volee passes its hooks with `--settings`, since a
new worktree does not have the repository's local settings. Combining
`--bg` with a new worktree is **to verify** at stage 4. A lead launches its
workers with the `volee` command, from its own pane, so they land in the same
multiplexer.

Proposed commands (a push, a deploy) arrive in a floating pane, typed and not
run. That pane is a shell of yours, not an agent's terminal.

**This changes a recorded rule.** v2 today "never starts an agent"
(`AGENTS.md`). With launching, the rule becomes: the daemon never starts one
nor types into one; the client starts one only when you, or a lead you
started, ask. It needs an ADR at stage 4.

### Without a multiplexer (mockups 23, 24)

| The agent | `Enter` does |
| --- | --- |
| runs in Claude's background | offers `claude attach <id>` here: volee steps aside and comes back |
| runs in a terminal of no multiplexer | says where: terminal device, application when known, directory, process id. Hint: `←` at its empty prompt moves it to the background, where volee can attach (ADR 0034) |
| is in multiplexer A while volee is in B | says where, and gives the command to attach |

## 9. Settings: the AIs volee follows, and your editors

### Where

In `config.lua`, not in `rules.lua`. Which programs exist on the machine and
which editor you use are facts about you and your machine, not decisions
about a change, and a repository must have no say in them.

> **A problem found while reading the code, in v2 as it is.** `editors` lives
> in the rules today, and a repository's `.volee/rules.lua` contributes to it.
> The trust floor of ADR 0037 covers `risk` and `auto_merge` only, so a cloned
> repository can define an editor whose command is anything, which runs when
> you press its button in the web page. Read in `engine.rs`, not exercised.
> Moving `editors` to `config.lua` closes it; until then the repository's
> `editors` should be ignored.

```lua
return {
  -- The AIs volee follows. Absent: Claude Code only.
  ai = {
    claude   = { command = "/Users/me/.local/bin/claude" },
    opencode = { command = "opencode" },
    codex    = { command = "codex" },
    gemini   = false,
  },

  -- Your editors, first one first. `open` takes a file at a line,
  -- `open_dir` a whole worktree.
  editors = {
    { name = "nvim", where = "pane",
      open = "nvim +{line} {file}", open_dir = "nvim {dir}" },
    { name = "vscode", where = "app",
      open = "code -g {file}:{line}", open_dir = "code {dir}" },
    { name = "webstorm", where = "app",
      open = "webstorm --line {line} {file}", open_dir = "webstorm {dir}" },
  },

  diff = "git diff {base}...{branch} | delta",
}
```

Placeholders: `{file}` `{line}` `{dir}` `{repo}` as today, plus `{base}` and
`{branch}`. The command is split into words before they are filled, so a
path is never read by a shell; `diff` is the one line that needs a pipe and
takes no value from a repository but branch names, which are passed as
separate words. `volee doctor` proposes entries for what it finds in `PATH`.

- `where = "pane"`: a floating pane through the adapter; without one, this
  terminal, while volee steps aside.
- `where = "app"`: run and forget. On macOS an application without a command
  line can be given as `open -a "WebStorm" {dir}`.
- `e` opens the selected file of the change (or a review finding) at its
  line, `E` the worktree. With several editors volee asks (mockup 31).

Checked here: `nvim` 0.11.6 is installed; `code` and `webstorm` are not on
the `PATH`, so their arguments come from their documentation, **not run**.

### Per AI: what volee can see and do

Versions: Claude Code 2.1.346 and OpenCode 2.2.5 are installed. Codex CLI
0.177.4 and Gemini CLI 0.73.0 are **from their documentation, not installed,
not run**; part of the Codex pages was read through summaries.

| | Claude Code | OpenCode | Codex CLI | Gemini CLI |
| --- | --- | --- | --- | --- |
| List running sessions | `claude agents --json` (run today) | `GET /api/session/active` of its background service (docs; the service was stopped here) | none for the CLI: process table and hooks | `--list-sessions` lists saved ones only: process table and hooks |
| Working, waiting, done | hooks (the project's trials) | server events, or a plugin; 2.x names for permission not documented | hooks `SessionStart`, `PermissionRequest`, `Stop` and others | hooks `BeforeAgent`, `AfterAgent`, `Notification` |
| Answer a permission from volee | yes (verified, 2.1.330) | yes, a reply route (docs) | yes, `PermissionRequest` hook: allow or deny (docs) | deny only (`BeforeTool`); allow is not documented |
| Answer a question from volee | yes (verified, 2.1.330) | a "form" route; whether the question tool uses it is not documented | not documented | not documented |
| Conversation | JSONL, internal format, tolerant reader | SQLite, internal; use the API | rollout format not documented; hooks give the path | JSON under `~/.gemini/tmp/`; hooks give the path |
| Model and context | transcript, estimated | a context usage route (docs) | model on every hook; window not documented | telemetry only; no percentage |
| Send or resume | session socket, `--bg --resume` (verified, 2.1.330) | prompt route, `run --session` (flag seen today) | `codex exec resume <id>`, a new process | `--resume`, a new process |
| Hooks per repository | `.claude/settings.local.json` | `.opencode/` plugin | `.codex/hooks.json`, trusted project and reviewed hooks | `.gemini/settings.json`, fingerprinted |
| Find its pane | process id and variables | the TUI is a client of a shared server: **no documented way from a session to its pane** | process id; hook environment not documented | process id through the hook's parent; hook environment is "sanitized" |

So: if the settings list Claude Code and Codex, `volee` shows both, but not
with the same depth. Without its hooks in the repository, a Codex or Gemini
process shows as present and nothing more: state `?`, never a guess
(mockup 33).

Also worth a look: **Antigravity CLI**. Gemini CLI's own documentation says it
replaced Gemini CLI for unpaid and Google One users on 2026-06-18. It was not
studied here. Aider and others: no case yet.

Code on `v2` today: the `Harness` trait is complete for Claude Code only. The
OpenCode profile is partial (processes; its state was read from a screen that
v2 no longer has). Nothing for Codex or Gemini.

None of this is in the stages below (open question 7).

## 10. Messages between agents of different AIs (open question, not staged)

Jeff's wish: "codex and claude agents can talk to each other through volee".

### What exists

- `crates/volee-mcp` offers `list_agents`, `send_message`, `read_messages`
  and `ask_human`; any MCP client joins with `volee mcp --join <name>`.
  [`reference/mcp.md`](../src/reference/mcp.md) marks it optional and to be
  reworked: its directory is the 0.x registry, not the observed sessions, so
  a joined name is not linked to the session that runs it.
- Between two Claude Code sessions, the native `SendMessage` does it. volee
  only needs to show it.

### Receiving, and waking an agent at rest

| | MCP client | Text injected at the end of a turn | Waking it at rest |
| --- | --- | --- | --- |
| Claude Code 2.1.346 | yes | `Stop` hook | **yes**: its session socket (ADR 0041), `--bg --resume` if stopped |
| OpenCode 2.2.5 | yes (`opencode mcp add`, seen today) | plugin | a prompt route on its server (docs, **not run**) |
| Codex CLI (docs, not run) | yes (`[mcp_servers]`, `codex mcp add`) | `Stop` hook: `decision: "block"` turns the reason into a new prompt | **nothing documented** for a terminal session |
| Gemini CLI (docs, not run) | yes (`mcpServers`, `gemini mcp add`) | `AfterAgent` hook: `decision: "deny"` sends the reason as a new prompt | **nothing documented** (ACP is a separate mode) |

An MCP server can be read by the agent but cannot start a turn.

### Options for an agent at rest

| Option | For | Against |
| --- | --- | --- |
| A. Deliver at the end of its next turn, through its hook | no typing; works for all four | an agent at rest never gets it |
| B. Each AI's own channel (Claude socket, OpenCode route) | wakes it, supported | two AIs of four |
| C. A hook that stays open while idle | works inside the AI | Claude only (`asyncRewake`); elsewhere it blocks the person's prompt until a timeout |
| D. Resume it headless (`exec resume`, `--resume`) | documented | a second process on a session open in a terminal: histories diverge |
| E. Type at its prompt through the multiplexer | works for any AI | **contradicts the validated adapter contract** (find, show, floating pane); needs reading the screen to know the prompt is empty; 0.18's defects (a draft overwritten, a dialog answered, double sends) come from exactly this |
| F. Tell the person: the message waits in volee, `Enter` goes to the agent | simple, nothing can go wrong | you are the courier |

### Recommendation, for Jeff to decide

If it is wanted: **A and B, with F for what is left.** A message is delivered
at the next end of turn, at once where the AI has a channel, and otherwise
shows in Messages as "waiting for codex", one key to copy it and go there.
No typing. Measure Codex first: a documented hook is not a delivered message.

## 11. What is removed, and when

Each line needs Jeff's explicit go. Nothing is removed by this note.

| What | When | Note |
| --- | --- | --- |
| `ui/` (Svelte), Node in CI and in the release job | stage 5 | untouched until then (decided) |
| Daemon HTTP API and event stream, `web/assets.rs`, the stub page, the embedding in `build.rs`, `volee ui`, `VOLEE_REQUIRE_UI` | stage 5 | the hook server stays |
| `web/inbox.rs` and `web/terminal.rs` | stages 2 to 4 | moved, not lost |
| Playwright journeys | stage 5 | each replaced by a TUI journey as its stage lands |
| `work/diagram.rs` and the Mermaid layer | stage 5 | a terminal cannot draw it |
| ADR 0036 | stage 5 | marked superseded, kept |
| Web pages and screenshots of the documentation | stage 5 | rewritten around the TUI |
| `volee-host`, `volee-term`, the 0.x TUI, the wall, typing into agents | with the merge of `v2` into `main` | already absent from `v2`; still on `main` and installed as 0.18 |

## 12. Stages and test plan

Stages 2 to 4 are built in one go, each committed on its own with its proof,
so Jeff can see them one after the other.

| Stage | Content | Demo |
| --- | --- | --- |
| 1 | This note and the mockups | `show.sh` |
| 2 | `volee-tui` read-only (Tree, All), `ui.subscribe`, model, context, subagents, `volee-mux` with Rex | your real agents on screen, `Enter` lands on the pane |
| 3 | Decisions: permission, question, finished work; Messages, Journal, Worktrees; editors and diff | a day where nothing is decided in a browser |
| 4 | Launch agents and missions, floating panes, tmux and herdr adapters | a mission started from volee in Rex and in tmux |
| 5 | Zellij, web page removed, parity with the lab, a day of use. **After Jeff's go** | a day without rex-cockpit |

### Where trials run

- **An isolated daemon**: its own `VOLEE_CONFIG_DIR`, `VOLEE_STATE_DIR`,
  `VOLEE_DATA_DIR` and hook port, so neither 0.18 nor an installed `volee2`
  is touched.
- **A sandbox repository**, never a real project. Hooks passed with
  `--settings`; `~/.claude` is never edited.
- **Real agents on a small model**, started in a tmux server of the trial
  (`tmux -L volee-test`) or in a Rex session named `volee-test-*`. **Never in
  Jeff's sessions.** Trials and their agents run without inherited `REX_*` and
  `TMUX*` variables (`env -u REX_BLOCK -u REX_SERVER -u REX_SESSION -u TMUX
  -u TMUX_PANE`).
- A trial closes only what it started. Proof comes from the transcript, git or
  the multiplexer, never from words the agent says.

### Per stage

| Stage | Automated tests (CI) | Real trials (local, written in `docs/v2/`) |
| --- | --- | --- |
| 2 | snapshot tests of every state with ratatui's `TestBackend` at 190x50, 100x30, 80x24; `ui.subscribe` against a daemon with fake sources; adapters against recorded outputs | TUI in a pty: the names match `claude agents --json`; a subagent appears and ends; `Enter` in `volee-test-*`: Rex reports the agent's block focused; the targets of section 2 measured and written down |
| 3 | key map and guards (a key in the first 500 ms does nothing); decision round trips against fake hooks; merge against temporary repositories | allow and deny proven by the transcript and the file the command makes; an answer proven by the tool result; an expired hold falls back to the terminal; merge proven by `git log`; editor and diff opened in a `volee-test` pane |
| 4 | launch commands as values (words, directory, environment); "close only what you opened" | a worker and a mission launched in tmux and in `volee-test-*`, checked with `claude agents` and the pane list; herdr run for the first time on a server of the trial, each command of section 8 marked verified or not; a proposed command typed and **not** run; without a multiplexer, a background session |
| 5 | parity table | Zellij (needs its installation, Jeff's go); removal; the day of use |

**Parity with the lab** by stage 5: the five views, mission lifecycle (done,
abandon, only after your approval), "close only what you launched", adopting a
session, resuming after a restart, writing to an agent (open question 4),
notifications (open question 9), tidying worktrees.

**Install**: `scripts/install-local.sh` already writes `volee` and `volee2`
into `~/.local/volee-v2/bin`, with directories under `~/.local/volee-v2/home`
for `volee2`. `volee2` with no subcommand opens the TUI. `~/.local/bin/volee`
(0.18) is not touched.

## 13. Risks

| Risk | Answer |
| --- | --- |
| A key meant for something else approves a command | the two guards of section 7; the journal |
| herdr and Zellij behave unlike their help | each adapter is proven by a journey before it is called done; `Enter` falls back to saying where |
| Zellij gives no process id | variables only; a session started without the hooks is not found |
| A Claude Code update changes hooks or transcripts | tolerant reader, degrade to hooks and git, journeys before a release |
| Repositories without hooks show agents but no decision | `volee doctor`, and the first-run screen (29) |
| The lab keeps moving while volee catches up | parity is a list fixed at stage 4; new ideas wait in the lab |
| Stages 2 to 4 built without a review of this note | one commit per stage with its proof; the web page keeps working beside; open questions take the reversible answer |

## 14. Open questions for Jeff

For the build of stages 2 to 4, questions 1 to 5 and 9 take the recommendation
(each is easy to reverse). The others install, add or change something beyond
those stages, and wait for Jeff.

1. **Lead and mission links before volee launches anything (stage 2).**
   Recommendation: stage 2 reads the lab's registry, read-only, so your real
   tree shows from the first demo; the code goes away at stage 4.
2. **No animation at all** (the lab has spinners)? Recommendation: none; it is
   the price of zero work at rest.
3. **Diff tool**: `delta` by default, `lazygit` if you prefer?
   Recommendation: `delta`, which shows exactly `base...branch`.
4. **Writing to an agent from volee** (the lab's `m` and `f`).
   Recommendation: yes at stage 4, through the channel of fix requests, never
   by typing; it amends ADR 0041.
5. **Line comments and the change diagram.** Recommendation: no screen for
   them in the TUI; keep what is stored. The fix request and your editor
   replace them.
6. **Install Zellij** at stage 5 to verify its adapter? Recommendation: yes,
   then.
7. **Other AIs.** When, and which first? Recommendation: after stage 5,
   OpenCode first (installed, has a server), then Codex.
8. **Install Codex CLI and Gemini CLI to measure them** (nothing was
   installed for this note)? Recommendation: Codex yes, once question 7 is
   decided. For Gemini, first say which Google account you use: it may be
   Antigravity CLI that matters.
9. **Notifications when the TUI is closed**: from the daemon, as the lab
   does? Recommendation: yes, at stage 4.
10. **Messages between AIs** (section 10): wanted? Recommendation: A, B and F,
    after question 7.
11. **The repository `editors` problem** (section 9): fix it on `v2` now?
    Recommendation: yes, at stage 3 at the latest: ignore `editors` from a
    repository file.
