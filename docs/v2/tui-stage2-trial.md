# Stage 2 trial: the terminal interface, read only (2026-12-14)

What stage 2 of [tui-framing.md](tui-framing.md) (section 12) builds, tried for real
on the machine of the design: macOS, Claude Code 2.1.346, Rex, tmux 3.8.

## Setting

- **An isolated daemon**: its own `VOLEE_CONFIG_DIR`, `VOLEE_STATE_DIR`,
  `VOLEE_DATA_DIR`, socket and hook port (47921), and a lab registry of its own.
- **Real agents**: `claude --model haiku` in `~/Developer/Labs/cockpit-sandbox/volee-journeys`,
  hooks passed with `--settings` (written by `volee doctor --project <trial directory>`);
  `~/.claude/settings.json` and `~/.claude.json` untouched.
- **Nothing inherited**: the daemon, the agents and the interface ran under `env -i`.
  Three agents and the interface in a tmux server of the trial (`tmux -L volee-test`);
  one agent in a Rex session made for it (`volee-test-s2`). Both were closed afterwards.
- The machine's other sessions are listed by the daemon too; the captures below are
  filtered (`/volee-journeys`) so that only the trial's agents are named.

## Results: 9 of 9

| # | What was checked | Result |
|---|---|---|
| 1 | The interface lists the same sessions, with the same names, as `claude agents --json` | pass: 8 of 8, none missing, none extra |
| 2 | `SessionStart` sends the pane variables | pass: `TMUX`, `TMUX_PANE`, `PPID` from tmux; `REX_BLOCK`, `REX_SERVER`, `PPID` from Rex |
| 3 | A subagent appears, with its task, and ends | pass: on screen about 3 s after the prompt was sent, then `✓` |
| 4 | A held permission shows with its command, and nothing runs | pass: the agent's own dialog stayed up too, the file was not created |
| 5 | Model and context | pass: `Haiku 5.5`, `9%`; `?` before a first reply |
| 6 | Lead, mission and workers from a registry | pass: with a trial registry, the tree and the rail linked them |
| 7 | `↵` on an agent in tmux (no adapter yet) | pass: says the pane, the command to go there and the directory |
| 8 | `↵` on an agent in Rex, focus on another pane of its session | pass: Rex reports the agent's block focused; the session is not switched (Rex's Remote Control is off) and the interface says so |
| 9 | The daemon stops, then starts again | pass: banner `daemon unreachable`, the last picture kept, then `daemon ok` with no key pressed |

## Targets of section 2

Measured with `scripts/tui-measure.py target/release/volee` (a pty; the daemon is a
stand-in serving 50 agents, except for the stopped-daemon start and the hook latency,
which use the real one).

| Target | Measured |
|---|---|
| Start to the first full screen, daemon running: < 50 ms | met: median 6.2 ms, max 18.2 ms over 10 runs |
| Start, daemon stopped: < 500 ms | met: median 366 ms, max 369 ms over 5 runs |
| CPU at rest over 10 minutes: < 0.1 s | met: 0.04 s of CPU |
| Bytes written while nothing changes: 0 | met: 0 bytes written |
| Memory of the interface with 50 agents: < 20 MB | met: 7.9 MB |
| A hook event on screen: < 1 s | met: median 115 ms, max 147 ms over 10 events (polled with `tmux capture-pane`) |
| Permission key to the agent resuming: < 200 ms | stage 3 (this stage answers nothing) |

"At rest" is the interface against a quiet daemon. With real agents working, the
screen changes, and ages move once a minute: each is a write. With the daemon
stopped, the first screen measured is the first one drawn, before Claude Code's
listing is read.

## What the trial changed

- A card showed only its oldest subagents and hid the running one behind `+N more`:
  running ones come first now, then the three that ended last (`.` lists all).
- The outline cut `on its own` in its role column.
- The interface woke every 10 s to move the ages and used 0.10 s of CPU in 10
  minutes, at the limit of the target: it wakes every 30 s now (0.04 s).
- Installed, the first run of `volee2` with an empty `VOLEE_V2_HOME` started its
  daemon and showed the machine's sessions with the lead and mission links of
  the real lab registry. It showed `idle · 14 d` for sessions without hooks,
  which was the age of the session: no age is shown when no hook says one.

## What does not hold, or is not tried

- **Rex does not switch sessions** unless its Remote Control is on: the pane is
  focused inside its session and the interface says which session to open.
- tmux, herdr and Zellij have no adapter yet (stage 4): `↵` says where the agent is.
  A tmux pane id is reused after a server restart, and herdr's too: the adapters of
  stage 4 must check the process ancestry before trusting one
  ([mux-verification.md](mux-verification.md)).
- A background session (`claude --bg`) was not started in this trial: the message
  for it is covered by a test only.
- Sessions whose hooks were written before this stage send no pane variables until
  `volee doctor` writes them again: `↵` then finds a Rex pane by process or directory.

## Captures

Text with colors in [tui-stage2-captures/](tui-stage2-captures/) (`tmux capture-pane -e -p`,
`cat` them). The home directory is written `~`.

The tree, with the links of a trial registry:

```text
  VOLEE   [1 Tree]  2 All   3 Messages   4 Journal   5 Worktrees                                                                                                                   daemon ok
 ◉ 1 waits for you     leads 1  ·  missions 1  ·  workers 2  ·  subagents 1  ·  on their own 5
──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
╭─ RAIL ───────────────────────╮ ┏━ TREE · vt-lead ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓╭─ FOR YOU ──────────────────────────╮
│ ▾ LEADS ──────────────────── │ ┃                                    ╭─ vt-lead · Haiku 5.5 ────────────────────╮                                     ┃│ ◉ WAITING FOR YOU · 1              │
│   ◆ vt-lead                ◉ │ ┃                                    │ ◉ 1 worker waits                         │                                     ┃│ vt-api         permission   18 min │
│                              │ ┃                                    │ missions 1  workers 2                    │                                     ┃│   Bash: touch vt-trial-marker.txt  │
│ ▾ MISSIONS ───────────────── │ ┃                                    │ ctx ▱▱▱▱▱▱▱▱▱▱▱▱ ?                       │                                     ┃│                                    │
│   ◆ vt-sub                 ◉ │ ┃                                    │ volee-journeys                           │                                     ┃│ ✓ TO READ · 0                      │
│                              │ ┃                                    ╰──────────────────────────────────────────╯                                     ┃│                                    │
│                              │ ┃                                      ╰─◇ probe-6z                      ● 3 min                                      ┃│                                    │
│                              │ ┃                                      ╰─◇ late-9z                       ✓ 1 min                                      ┃│                                    │
│                              │ ┃                                      ╰─◇ late-8z                       ✓ 1 min                                      ┃│                                    │
│                              │ ┃                                      ╰─◇ late-7z                       ✓ 1 min                                      ┃│                                    │
╰─ ? keys ─────────────────────╯ ┃                                                          ┊                                                          ┃│                                    │
╭─ worker · vt-api ────────────╮ ┃                                                          •                                                          ┃│                                    │
│ repo     volee-journeys      │ ┃                                                          ┊                                                          ┃│                                    │
│ branch   main                │ ┃                                          ╭─ vt-sub · Haiku 5.5 ─────────╮                                           ┃│                                    │
│ model    Haiku 5.5           │ ┃                                          │ ◉ 1 worker waits             │                                           ┃│                                    │
│ ctx      9%                  │ ┃                                          │ volee-journeys               │                                           ┃│                                    │
│ state    ◉ permission 18 min │ ┃                                          │ ctx ▰▱▱▱▱▱▱▱▱▱▱▱ 9%          │                                           ┃│                                    │
│ mission  vt-checkout         │ ┃                                          ╰──────────────────────────────╯                                           ┃│                                    │
│ changes  no commit           │ ┃                                                          ┊                                                          ┃│                                    │
│ where    a terminal          │ ┃                                            •┈┈┈┈┈┈┈┈┈┈┈┈┈•┈┈┈┈┈┈┈┈┈┈┈┈•                                             ┃│                                    │
│                              │ ┃                                            ┊                          ┊                                             ┃│                                    │
│                              │ ┃                                ┏━ vt-api ━━━━━━━━━━━━━━┓  ╭─ vt-rex ──────────────╮                                 ┃│                                    │
│                              │ ┃                                ┃ ◉ permission · 18 min ┃  │ ○ idle · 17 min       │                                 ┃│                                    │
│                              │ ┃                                ┃ main                  ┃  │ main                  │                                 ┃│                                    │
│                              │ ┃                                ┃ Haiku 5.5             ┃  │ Haiku 5.5             │                                 ┃│                                    │
│                              │ ┃                                ┃ ctx ▰▱▱▱▱▱▱▱ 9%       ┃  │ ctx ▱▱▱▱▱▱▱▱ ?        │                                 ┃│                                    │
│                              │ ┃                                ┃ no commit             ┃  │ no commit             │                                 ┃│                                    │
│                              │ ┃                                ┃ Bash: touch vt-trial… ┃  │                       │                                 ┃│                                    │
│                              │ ┃                                ┃                       ┃  │                       │                                 ┃│                                    │
│                              │ ┃                                ┗━━━━━━━━━━━━━━━━━━━━━━━┛  ╰───────────────────────╯                                 ┃│                                    │
│                              │ ┃                                                                                                                     ┃│                                    │
│                              │ ┃                                                                                                                     ┃│                                    │
│                              │ ┃                                                                                                                     ┃│                                    │
│                              │ ┃                                                                                                                     ┃│                                    │
│                              │ ┃                                                                                                                     ┃│                                    │
│                              │ ┃                                                                                                                     ┃│                                    │
╰──────────────────────────────╯ ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 28 hidden · . show ━━┛╰────────────────────────────────────╯
╭─ ▸ worker · vt-api · permission ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────── 18 min ─╮
│ Waits for a permission, in its terminal.                                                                                                                                                   │
│ Bash: touch vt-trial-marker.txt                                                                                                                                                            │
│                                                                                                                                                                                            │
│                                                                                                                                                                                            │
│ volee-journeys · main · worker of vt-checkout                                                                                                                                              │
│ ↵ See its terminal    o Open its card    / Filter                                                                                                                                          │
╰────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
  TREE   /volee-journeys                                                                                                           . 28 hidden   ↵ see   o open   / filter   ? help   q quit
```

At 80x24:

```text
  VOLEE   [1 Tree]  2 All   3 Messages   4 Journal   5 Worktrees
 ◉ 1 waits for you     subagents 1  ·  on their own 9
────────────────────────────────────────────────────────────────────────────────
┏━ TREE · on their own ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃                                                                              ┃
┃ ▸ ● vt-api                                     on its o…◉ permission    9%   ┃
┃   ● vt-lead                                    on its o…○ idle          ?    ┃
┃   ├─ ◇ probe-6z                                                    ● 1 min   ┃
┃   ├─ ◇ late-9z                                                     ✓ <1 m    ┃
┃   ├─ ◇ late-8z                                                     ✓ <1 m    ┃
┃   ├─ ◇ late-7z                                                     ✓ <1 m    ┃
┃   ├─ ◇ late-6z                                                     ✓ <1 m    ┃
┃   ├─ ◇ late-5z                                                     ✓ <1 m    ┃
┃   ├─ ◇ late-4z                                                     ✓ <1 m    ┃
┃   ├─ ◇ late-3z                                                     ✓ <1 m    ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 15 hidden · . show ━━┛
╭─ ▸ on its own · vt-api · permission ──────────────────────────────── 17 min ─╮
│ Waits for a permission, in its terminal.                                     │
│ Bash: touch vt-trial-marker.txt                                              │
│                                                                              │
│ volee-journeys · main · on its own                                           │
│ ↵ See its terminal    o Open its card    / Filter                            │
╰──────────────────────────────────────────────────────────────────────────────╯
  TREE   /volee-journeys  . 15 hidden   ↵ see   o open   / filter   ? help   q …
```

`↵` on the agent in tmux, then on the agent in Rex:

```text
┏━ see vt-sub ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃                                                                            ┃
┃  It runs in tmux, pane %2. volee cannot switch tmux yet.                   ┃
┃  To go there:                                                              ┃
┃  tmux -S /private/tmp/tmux-501/volee-test attach \; select-window -t %2    ┃
┃  \; select-pane -t %2                                                      ┃
┃  directory  ~/Developer/Labs/cockpit-sandbox/volee-journeys      ┃          
┃                                                                            ┃
┃  esc close                                                                 ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
┏━ see vt-rex ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃                                                                                        ┃
┃  Pane focused, but rex did not switch sessions.                                        ┃
┃  (rex do: Error: Rex.app is not accepting actions. Turn on Remote Control in its       ┃
┃  Settings under General.)                                                              ┃
┃  Open the session "volee-test-s2" to see it.                                           ┃
┃                                                                                        ┃
┃  esc close                                                                             ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
```

The daemon stopped:

```text
  VOLEE   [1 Tree]  2 All   3 Messages   4 Journal   5 Worktrees                                                                                                          daemon unreachable
 daemon unreachable since <1 m ago · shown: the last picture · reconnecting
  OFFLINE   /volee-journeys                                                                                                        . 15 hidden   ↵ see   o open   / filter   ? help   q quit
```
