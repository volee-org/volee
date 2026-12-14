# Stage 4 replayed on the installed build (2026-12-14)

The launching flows of [stage 4](tui-stage4-trial.md), which the
[final trial](tui-final-trial.md) did not replay, run again on the installed
binary (`~/.local/volee-v2/bin`, built from `f0f690c`). macOS, Claude Code
2.1.346, Rex, tmux 3.8, herdr 0.8.2.

## Setup

- `VOLEE_V2_HOME` in a temporary directory with its own hook port; the real
  `~/.local/volee-v2/home` was never created.
- Real agents (Haiku) in `cockpit-sandbox/volee-journeys`, launched from the
  interface.
- Every trial process started without the caller's `REX_*`, `TMUX*` or
  `HERDR_*`; inside a Rex or herdr pane, only that pane's own variables were
  kept.
- tmux: a private server (`tmux -L volee-replay`). Rex: a session made for the
  trial (`volee-test-replay`). herdr: a session of the trial with its own
  `XDG_CONFIG_HOME`, its client started with `env -u TMUX -u TMUX_PANE`.

## Results: 4 of 4, no code change

| # | What was checked | Result and proof |
| --- | --- | --- |
| 1 | tmux: a lead, then a mission under it, from the dialog; its coordinator launches a worker | pass: one window each, `claude agents --json` lists the three, the tree shows lead, mission, worker. `↵` moved the attached client to the mission's window, then to the worker's |
| 2 | Rex: the same launch, then `↵` | pass: one tab each; after `↵` the active window is the worker's and its block is the focused one |
| 3 | herdr: a worker from the dialog, a command it proposes, `↵` | pass: a new tab; the command typed in a split and not run; the focus stayed on the interface; `↵` focused the agent's pane and the client showed it |
| 4 | tmux: a command proposed by the lead | pass: floating pane, the file it would make does not exist, the client kept the lead's pane |

## Captures

### 1. tmux

The tree (middle of the screen, filtered on the trial's agents):

```text
╭─ TREE · rp-lead ────────────────────────────────────────────────────────────────────────────────────────────────────────────
│                                         ┏━ rp-lead · Haiku 5.5 ━━━━━━━━━━━━━━━━━━━━┓
│                                         ┃ ○ idle · <1 m                            ┃
│                                         ┃ missions 1  workers 1                    ┃
│                                         ┃ ctx ▰▱▱▱▱▱▱▱▱▱▱▱ 8%                      ┃
│                                         ┃ volee-journeys                           ┃
│                                         ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
│                                                               ┊
│                                                               •
│                                                               ┊
│                                               ╭─ rp-miss · Haiku 5.5 ────────╮
│                                               │ ○ idle · <1 m                │
│                                               │ volee-journeys               │
│                                               │ ctx ▰▱▱▱▱▱▱▱▱▱▱▱ 11%         │
│                                               ╰──────────────────────────────╯
│                                                               ┊
│                                                              ••
│                                                              ┊
│                                                  ╭─ rp-work1 ────────────╮
│                                                  │ ○ idle · <1 m         │
│                                                  │ worktree-rp-work1     │
│                                                  │ Haiku 5.5             │
│                                                  │ ctx ▰▱▱▱▱▱▱▱ 8%       │
│                                                  │ no commit             │
│                                                  │                       │
│                                                  │                       │
```

`↵`, with a client attached:

```text
client before Enter: volee %1
client after Enter on rp-miss:
/dev/ttys016 win=mission rp-miss pane=%3
Enter on rp-work1 (All view):
 ┃▸ ○ rp-work1                        worker     idle         <1 m    volee-journeys  worktree-rp-work1   Haiku 5.5  8%    no commit      rp-miss
/dev/ttys016 win=rp-work1 pane=%4
```

### 2. Rex

```text
  VOLEE   [1 Tree]  2 All   3 Messages   4 Journal   5 Worktrees           rex
 ✓ nothing waits for you     leads 2  ·  missions 4  ·  workers 2
────────────────────────────────────────────────────────────────────────────────
┏━ TREE · rp-lead2 ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃                                                                              ┃
┃ ▸ ◆ rp-lead2                                lead        ○ idle          8%   ┃
┃   ╰─ ◆ rp-miss2                             mission     ○ idle          11%  ┃
┃      ╰─ ● rp-work2                          worker      ○ idle          8%   ┃
┃                                                                              ┃
┃                                                                              ┃
┃                                                                              ┃
┃                                                                              ┃
┃                                                                              ┃
┃                                                                              ┃
┃                                                                              ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 14 hidden · . show ━━┛
#  LABEL             ID      BLOCKS  ACTIVE
1  Window c7942e5d   942e5d  1       *
2  rp-lead2          48e7db  1
3  mission rp-miss2  f15f16  1
4  rp-work2          6fb629  1
```

```text
before:
active window: Window c7942e5d | focused block: block:01a27352-5409-7f03-9550-4c98bed69893
┃ ▸    ╰─ ● rp-work2                          worker      ○ idle          8%   ┃
after Enter:
active window: rp-work2 | focused block: block:01a27353-9a3f-7196-8fa0-52052e6248a1
#  LABEL             ID      BLOCKS  ACTIVE
1  Window c7942e5d   942e5d  1
2  rp-lead2          48e7db  1
3  mission rp-miss2  f15f16  1
4  rp-work2          6fb629  1       *
┃   ◆ rp-lead2                                lead        ○ idle          8%   ┃
┃   ╰─ ◆ rp-miss2                             mission     ○ idle          11%  ┃
content of the focused block:
 ▝▝   ▝▝   ~/…/volee-journeys/.claude/worktrees/rp-work2 · /rc
❯ Reply with the single word ready. Change nothing.
⏺ ready
───────────────────────────────────────────────────────────────────── rp-work2 ─
❯
  [Haiku 5.5.medium] rp-work2 (wt:rp-work2) on worktree-rp-work2
```

### 3. herdr

```text
tabs after launching the worker:
{"id":"cli:tab:list","result":{"tabs":[{"agent_status":"unknown","focused":true,"label":"1","number":1,"pane_count":1,"tab_id":"w1:t1","workspace_id":"w1"},{"agent_status":"idle","focused":false,"label":"rp-work3","number":2,"pane_count":2,"tab_id":"w1:t2","workspace_id":"w1"}],"type":"tab_list"}}

panes:
w1:p1 w1:t1 focused=True ~/Developer/Labs/cockpit-sandbox/volee-journeys
w1:p2 w1:t2 focused=False ~/Developer/Labs/cockpit-sandbox/volee-journeys
w1:p3 w1:t2 focused=False ~/Developer/Labs/cockpit-sandbox/volee-journeys/.claude/worktrees/rp-work3
--- pane w1:p3
touch /tmp/trial/marker-herdr%
user@host rp-work3 % touch /tmp/trial/marker-herdr
foreground: [['-zsh']]
marker, 35 s after the launch:
ls: /tmp/trial/marker-herdr: No such file or directory
[('1', True), ('rp-work3', False)]
```

```text
before Enter on rp-work3:
focused tab: ['1']
focused pane: ['w1:p1']
after Enter:
focused tab: ['rp-work3']
focused pane: ['w1:p2']
```

### 4. A proposal in tmux

```text
panes:
volee %1 active=10 floating=0 cmd=volee
rp-lead %2 active=11 floating=0 cmd=2.1.346
rp-lead %5 active=01 floating=1 cmd=zsh
mission rp-miss %3 active=10 floating=0 cmd=2.1.346
rp-work1 %4 active=10 floating=0 cmd=2.1.346
client:
/dev/ttys016 win=rp-lead pane=%2
floating %5:
touch /tmp/trial/marker-tmux%
user@host volee-journeys % touch /tmp/trial/ma
rker-tmux
marker after 10 s:
ls: /tmp/trial/marker-tmux: No such file or directory
```

## Seen on the way

- **Not tried, read in the code**: `volee_mux::detect` lists tmux before herdr,
  whatever is nested in what. A herdr started inside tmux gives its panes both
  `TMUX` and `HERDR_PANE_ID`, so volee would take tmux and open a tmux window.
  The trial removed `TMUX` before starting herdr. Nested multiplexers were
  already listed as not verified.
- The dialog starts on the selected card's repository, ticked for a mission: a
  mission meant for another repository needs that tick removed.
- An isolated `XDG_CONFIG_HOME` does not isolate herdr's state: its server
  refreshed the agent detection cache in `~/.local/state/herdr`.

## Left behind

Nothing: the daemon, the tmux servers, the Rex session and the herdr session
stopped, the trial's worktrees and branches removed, `volee-journeys` on
`main`, no session added to `claude agents --json --all`.
