# Stage 4 trial: adapters and launching (2026-12-14)

What stage 4 of [tui-framing.md](tui-framing.md) (section 12) builds, tried for
real on the machine of the design: macOS, Claude Code 2.1.346, Rex, tmux 3.8,
herdr 0.8.2. Decision: [ADR 0043](../src/adr/0043-the-client-launches-agents-and-proposes-commands.md).

## Setting

- The harness of [stage 2](tui-stage2-trial.md): an isolated daemon (own
  `VOLEE_*_DIR`, socket and hook port), every process under `env -i`, real
  agents (`claude --model haiku`) in
  `~/Developer/Labs/cockpit-sandbox/volee-journeys`, hooks through
  `--settings`. Two repositories in the trial's `config.lua`.
- tmux: a server of the trial (`tmux -L volee-test4`). Rex: a session made for
  it (`volee-test-s4`). herdr: a session of the trial with its own
  `XDG_CONFIG_HOME`; the user's `~/.config/herdr` and
  `~/.local/state/herdr` listings were identical before and after.
- Everything launched was closed, its worktrees and branches removed, the
  daemon and the servers stopped.

## Results: 20 of 20, one after a fix

| # | What was checked | Result |
|---|---|---|
| 1 | tmux: a worker from the dialog | pass: new window, worktree, task received and answered, record linked (`worker`) |
| 2 | tmux: a mission from the dialog; its coordinator launches a worker | pass: the worker is under the mission in the tree |
| 3 | tmux: a proposed command, typed and not run | pass: floating pane, the file it would make does not exist |
| 4 | tmux: `↵` with a client attached | pass: the client switched to the agent's window |
| 5 | Rex: a worker from the dialog | pass |
| 6 | Rex: a mission from the dialog and its worker | pass: one tab each |
| 7 | Rex: a proposed command | pass: floating layer, focused pane and active window unchanged, not run |
| 8 | Rex: `↵` on an agent in Rex | pass: its pane focused; no session switch (Remote Control off), said so |
| 9 | Rex: `↵` on an agent in a tmux session no terminal showed | pass: `tmux attach` in a floating Rex pane, a tmux client appeared on that window |
| 10 | herdr: a worker from the dialog | pass |
| 11 | herdr: a mission and its worker | pass |
| 12 | herdr: a proposed command | pass **after a fix** (below): focus unchanged, not run |
| 13 | herdr: `↵` on an agent in herdr | pass: focus moved in under 0.1 s (4 of 4 measured; see below) |
| 14 | herdr: `↵` on an agent in the hidden tmux session | pass: a split running `tmux attach` |
| 15 | No multiplexer: a worker | pass: `claude --bg -w`, the dialog said so, the record took the session's id |
| 16 | No multiplexer: a proposed command | pass: refused, the line printed to run by hand |
| 17 | `volee launch lead` from a tmux pane | pass: new window, record `lead` |
| 18 | A bad name, an unknown repository | pass: refused with one sentence, nothing opened |
| 19 | A permission asked with no terminal interface open | pass: one notification, naming the agent |
| 20 | The same with the interface open | pass: no notification, the request on screen |

## What the trial changed

- **A proposed command took the keyboard, and an Enter ran it.** In herdr,
  `pane split --focus` moved the view to the agent's tab while the trial was
  still sending keys to the interface: they landed on the typed line, and its
  Enter created a file. Rex and tmux gave the pane the focus too. A typed
  command now never takes the keyboard in any of the three
  (`new-pane -d`, `--no-focus`, `"focus": false` and no session switch); a
  pane the person asked for (attach, editor) still does.
- macOS limits a Unix socket path to about 104 bytes: herdr's server does not
  start with a long `XDG_CONFIG_HOME` (the trial's, not a normal one).

## Commands of section 8, herdr

| Command | Mark |
| --- | --- |
| Current pane from `HERDR_PANE_ID`, socket from `HERDR_SOCKET_PATH` | verified |
| `pane list`, `pane get`, `pane process-info` (find) | verified |
| Socket method `pane.focus` (show) | verified |
| `pane split` then `pane send-text` (typed) | verified |
| `pane split` then `pane run` (run at once) | verified |
| `tab create` then `pane run` (new tab) | verified |
| `pane close` | run by hand while cleaning up; no command of volee closes a pane yet |

The same stands for close in tmux and Rex: the adapters refuse what they did
not open (tests), and nothing in the interface asks them to close.

## What does not hold, or is not tried

- **A mission over a repository Claude Code never worked in asks to trust it**
  in the coordinator's tab (`--add-dir`). Nobody answers for the person: the
  trial relaunched with the trusted repository only.
- Seen once each and not reproduced: in herdr, `↵` whose focus had not moved
  4 s later, and `↵` answered by `the volee daemon did not answer in time`
  (5 s). `claude agents --json` takes 0.1 s here; the cause is not known.
- A record is closed only when the launch fails: an ended session keeps its
  role. A background session not yet listed when `claude --bg` returns is
  recorded without its id.
- Finding a pane by directory alone (a guess), and `split-window` for a tmux
  older than 3.7, are covered by tests only.
- Writing to an agent from volee (question 4) is not built: it goes through
  the fix request, which stage 3 was building at the same time.
- Notifications (question 9) were tried with a stand-in `osascript` first on
  the daemon's `PATH`, which wrote its arguments to a file: that macOS shows
  them was not looked at, nor `notify-send` on Linux.
- Zellij has no adapter (stage 5).

## Notifications

The arguments the stand-in got (the texts of an agent are arguments, never
part of the script):

```text
[-e][on run argv][-e][display notification (item 1 of argv) with title (item 2 of argv)][-e][end run][--][touch /tmp/trial/project/notify-one][volee: ntf1 waits for a permission]
```

## Captures

The dialog, in Rex at 80x24:

```text
 ┏━ new ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
 ┃    [worker]   mission    lead                                              ┃
 ┃                                                                            ┃
 ┃    repository   ‹ journeys ›                                               ┃
 ┃    name         rexw                                                       ┃
 ┃    task         Reply with the single word ready, change nothing.          ┃
 ┃    under        ‹ nobody ›                                                 ┃
 ┃  ▸ model        ‹ haiku ›                                                  ┃
 ┃    effort       ‹ medium ›                                                 ┃
 ┃                                                                            ┃
 ┃  WILL RUN  in a new Rex tab                                                ┃
 ┃    ~/.local/bin/claude -w rexw --name rexw --session-id '…' --m            ┃
 ┃    odel haiku --effort medium --settings '/tmp/trial/state/lau             ┃
 ┃    nch-settings.json' -- 'Reply with the single word ready, chan…'         ┃
 ┃                                                                            ┃
 ┃  tab next field   ←→ change   ↵ launch   esc cancel                        ┃
 ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
```

The panes of the tmux server after a mission (`%5` is the proposed command):

```text
volee %0 floating=0 cmd=volee
cart %1 floating=0 cmd=2.1.346
mission greet %3 floating=0 cmd=2.1.346
mission greet %5 floating=1 cmd=bash
hi %4 floating=0 cmd=2.1.346
```

A proposal in tmux after the fix: the keyboard stays where it was.

```text
Typed in a tmux pane, not run:
  touch /tmp/trial/project/tmux-marker2
Enter runs it there.
%10 active=1 floating=0 cmd=bash
%11 active=0 floating=1 cmd=bash
```

What the dialog answered without a multiplexer, and the command line's refusals:

```text
✓ started in Claude Code's background, 5534565c
directory  ~/Developer/Labs/cockpit-sandbox/volee-journeys
To attach:  claude attach 5534565c

$ volee propose -- touch nomux-marker
volee: There is no multiplexer pane to open beside.
Not run. To run it yourself:
  touch /tmp/trial/project/nomux-marker
$ volee launch worker nowhere x y
volee: no repository nowhere: it is neither a directory nor one of: journeys, second
```
