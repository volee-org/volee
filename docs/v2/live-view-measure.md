# The live view: measurements before building

2026-12-14. Jeff decided that `Enter` must be able to show an agent **inside**
volee2: its screen live, the keys going to it, one key back to the tree. The
agent stays in its Rex or tmux pane; nothing is stopped or moved. He asked for
measurements and a mockup first. No production code was written.

Mockups: [`tui-mockups/`](tui-mockups/README.md) 39 to 48. Probe scripts:
[`live-view-measure/`](live-view-measure/).

## Summary

- **It works on Rex and on tmux** with a real Claude Code (fullscreen): screen
  in colour with the cursor, every key tried, multi-line paste.
- **Do not poll, do not spawn.** Both have a stream that stays silent while the
  agent does. Keep one connection open, take the stream as "something changed"
  and read the screen then: key to visible change p50 7 to 9 ms, p95 about
  20 ms, nothing consumed while idle.
- **Emulator: `alacritty_terminal`.** 0.27 ms per 200x50 frame, the same cells
  as Ghostty on the capture, no Zig. `vt100` misplaces the end of a line after
  `⚠️`.
- **Rex screen reads include the whole scrollback** for a program that is not
  on the alternate screen. This is the main trap.
- **Not measured: Jeff's keyboard through volee to the agent**, a Rex app
  drawing the pane at the same time, and herdr.

## Setup

macOS 27.2.1, Apple M1 Max, Rex `0.1.0-preview.23` (API revision 19), tmux 3.8,
herdr 0.8.2, Claude Code 2.1.347, `claude --model haiku` in
`cockpit-sandbox/beta`, `"tui": "fullscreen"`, vim editor mode on (the
person's own settings).

- Rex: a session of its own, `rc-test-volee-live`, pane resized to 200x50. No
  client was attached to it. The probes refuse any session whose label does not
  start with `rc-test-`. The Rex server is the shared one, with real sessions
  running in it.
- tmux: private server `tmux -L volee-live-test -f /dev/null`, clean
  environment, 200x50, killed at the end.
- The machine was busy: load average 4.7 to 9.4 during the CPU runs.
- The probes are Python. Times include Python's own overhead, which is small
  next to the figures but not to the sub-millisecond ones.

## Rex

### Reading the screen (`rex_cost.py`, 200 calls each)

| How | p50 | p95 | max | bytes |
| --- | --- | --- | --- | --- |
| `rex capture --format=vt` (a process per call) | 28.8 ms | 31.2 ms | 89 ms | 5283 |
| `rex capture` (text) | 28.5 ms | 39.8 ms | 140 ms | 3302 |
| `terminal.format` vt and cursor, kept connection | **0.26 ms** | 0.31 ms | 8.4 ms | 5290 |
| `terminal.format` text, kept connection | 0.19 ms | 0.23 ms | 0.6 ms | 3301 |
| `terminal.size`, kept connection | 0.15 ms | 0.19 ms | 0.5 ms | 100 |

"Kept connection" is the control API: a WebSocket on Rex's Unix socket
(`/api/control`), documented by the server itself at `/llms.txt`.

What `format=vt` holds:

- SGR colours, true colour (`38;2`) and 256 (`38;5`), backgrounds; rows ending
  in `\r\n`, gaps as cursor moves (`CSI C`); wide characters.
- The cursor **position** only with `extra_cursor`, which `rex capture` does
  not ask for: the CLI cannot place the cursor. The cursor's **shape** is not
  in it at all. Its visibility probably comes with `extra_modes` (not checked).
- On the **alternate screen** (fullscreen Claude Code): the screen only.
- On the **primary screen**: screen **and scrollback**, with no option to
  limit it. A pane that printed 100 000 lines answered 96 448 lines, 669 KB,
  in 29 to 56 ms. `max_bytes` returns the **oldest** part first, so the screen
  is at the end of the whole thing. Rex keeps up to 64 MiB of it, and one
  message holds 1 MiB (the rest is read with `blob_read`).

### Something better than polling

No control event says "the screen changed": a terminal block only sends
`bell`, `child_exited`, `clipboard_written`, `desktop_notification`,
`ports_changed`, `process_changed`, `program_status_changed`,
`program_status_removed`, `progress_report`, `pwd_changed`,
`selection_copied`, `size_changed`, `title_changed`, `url_clicked`.

But there is a **data connection** (`data.connect`, then a second WebSocket on
`/api/data`, subprotocol `rex.data.terminal.v1`): a snapshot of the terminal,
then every byte the program writes (`rex_stream.py`):

- idle agent, 20 s: **0 bytes**;
- answering: 99 messages, 61 KB in 9.6 s (10 a second, median gap 107 ms),
  88 synchronized-output frames;
- the snapshot is in Ghostty's own binary format (`GHOSTSNP`, 8.4 KB here,
  772 KB for the 100 000 lines, received in 10 ms). Only a Ghostty-based
  emulator can read it, and none was tried.

So the stream is a perfect **change signal**, and `terminal.format` stays the
source of what is drawn. Feeding the raw bytes to an emulator instead would
need that snapshot, or a `format` call that races the stream.

The connection must `session.attach` first, which makes volee a client of the
session. Attaching changed neither the pane's size nor its owner here (no other
client was there).

### CPU (`rex_cpu.py`, 60 s each, % of one core)

| Loop | reads/s | client | Rex server |
| --- | --- | --- | --- |
| nothing (background load of the server) | 0 | 0.0 | 8.9, then 9.3 |
| kept connection, 5 Hz | 5 | 0.3 | 9.6 |
| kept connection, 10 Hz | 10 | 0.5 | 10.6 |
| kept connection, 30 Hz | 30 | 1.1 | 12.8 |
| process per call, 5 Hz | 5 | **24.9** | 13.0 |
| process per call, 10 Hz | 10 | **32.6** | 15.8 |
| process per call, 30 Hz | 30 | **86.8** | 29.9 |
| data connection open, idle agent, never polling | 0 | 0.0 | 9.1 |

The server's figure includes everything else it was doing: read the increase.

### Key to screen (`rex_latency.py`, 60 keys each, idle input box)

| Path | p50 | p95 | max |
| --- | --- | --- | --- |
| `rex send` then `rex capture`, a process each | 59.7 ms | 133.6 ms | 134.9 ms |
| `terminal.write`, reading in a tight loop | 5.4 ms | 19.4 ms | 21.3 ms |
| **`terminal.write`, reading when the stream speaks** | **7.9 ms** | **20.2 ms** | 28.4 ms |
| **`block.event` key, reading when the stream speaks** | **9.1 ms** | **20.7 ms** | 22.9 ms |
| `terminal.write`, polling at 5 Hz | 206 ms | 212 ms | 213 ms |
| `terminal.write`, polling at 10 Hz | 106 ms | 110 ms | 116 ms |
| `terminal.write`, polling at 30 Hz | 39.4 ms | 42.2 ms | 50.3 ms |

volee's own drawing is not in these figures.

### Keys (`rex_keys.py`, `rex_keyevents.py`, `rex_escape.py`)

Claude Code turns on the Kitty keyboard protocol, `modifyOtherKeys`, mouse
reporting, focus events and bracketed paste in this pane.

| Key | `rex send-key` / `send` | `block.event` key |
| --- | --- | --- |
| text, Backspace, arrows, Tab (completes a slash command), Shift+Tab (cycles modes), Ctrl+C (clears, then offers to quit) | as expected | as expected |
| Shift+Enter (a new line) | yes | yes |
| Enter | `send-key enter`, or a raw CR: submits | submits |
| Escape | leaves vim's insert mode | the same; during a turn, a first one leaves insert mode and a second interrupts |
| 3 lines pasted | `send` with raw LF keeps them in the box; a raw **CR submits** | a `paste` event keeps them in the box |
| wheel | SGR mouse bytes written to the terminal scroll Claude's history and back | not tried |

`block.event` lets Rex encode each key for the modes the pane is in, and does
not run the person's Lua key bindings (`client.key` does). That is the path to
use. `rex send-key` reads keys as a US layout; `send` types exact text.

### Failures (`rex_edges.py`)

| Case | What comes back |
| --- | --- |
| the pane closes | the data connection closes with `4000 block closed`; `format` and `write` answer `not_found` |
| the session is gone | `session_not_found` |
| the server is stopped, the socket missing | a connection error (not tried: the server is in use). The CLI starts a server by default: `--autostart=false` |

None of the calls used is a client action, so **Remote Control is not needed**
for the view (it is for `session.select`, that is for "go to its pane").

## tmux 3.8 (`tmux_probe.py`, `tmux_shift_enter.py`)

| What | p50 | p95 |
| --- | --- | --- |
| `capture-pane -p -e`, a process per call (200) | 5.8 to 6.8 ms | 9.1 to 11.2 ms |
| the same plus the cursor, one process | 5.8 to 6.6 ms | 6.6 to 10.8 ms |
| `capture-pane` over one `tmux -C` client (200) | **0.24 ms** | 0.29 ms |
| key to screen, `send-keys` and `capture-pane` processes (60) | 23.0 to 25.2 ms | 29.9 to 33.1 ms |
| **key to screen, control mode, capture on `%output`** | **6.7 to 8.4 ms** | **17.9 to 19.4 ms** |
| key to screen, control mode, polling at 10 / 30 Hz | 105 / 38 ms | 110 / 42 ms |

| Loop, 30 s | client | tmux server |
| --- | --- | --- |
| nothing | 0.0 | 0.0 |
| control mode, 10 Hz / 30 Hz | 0.4 / 1.2 | 0.5 / 1.3 |
| process per call, 10 Hz / 30 Hz | 15.0 / 28.2 | 0.4 / 0.8 |

- **Stream: yes.** `tmux -C attach -f ignore-size` pushes `%output`: 1 line in
  20 idle seconds, 56 lines (57 KB, escaped) in 12 s of an answer.
  `ignore-size` leaves the pane at 200x50.
- The cursor comes from `display-message`: `cursor_x`, `cursor_y`,
  `cursor_flag`, `cursor_shape`.
- `capture-pane -p -e` gives the visible screen. Inside tmux, Claude Code used
  256 colours, no true colour (default tmux configuration).
- Keys: `send-keys -l` for text; `Enter`, `Escape`, `C-c`, arrows, `Tab`,
  `BTab`, `BSpace` all as expected; `load-buffer` and `paste-buffer -p` keep 3
  lines in the box.
- **Shift+Enter:** `send-keys S-Enter` **submits** when `extended-keys` is off
  (the default), or turned on after Claude started. It works when on before.
  Two ways work whatever the setting: the bytes `CSI 13;2u` with
  `send-keys -H`, and a literal LF.
- Pane gone: `capture-pane` exits 1.

The pitfalls of [mux-verification.md](mux-verification.md) still apply (a
trailing `;`, ids reused after a restart).

## herdr 0.8.2 (documentation and `--help` only, nothing run)

- Read: `pane read --source visible --format ansi`. Keys: `pane send-keys`,
  `pane send-text`, socket method `pane.send_input`.
- Change signal: socket `events.subscribe` has `pane.output_matched` and
  `pane.scroll_changed`; whether the first can serve as "anything changed" is
  not verified.
- **No cursor position** in the API schema, and no rows and columns in a read
  (the layout gives a rectangle). Claude Code uses the real cursor, so a herdr
  view would not show where one types.

## The emulator (`live-view-measure/emubench`)

A real capture of the test agent (200x50, 5.6 KB: table, box drawing, CJK,
emoji, colours, a typed draft), parsed into a new emulator and every cell read
back, 2000 times.

| Crate | p50 | p95 | Against Ghostty | Build |
| --- | --- | --- | --- | --- |
| `vt100` 0.18 | 321 µs | 333 µs | **92 characters out of place, on the two lines with `⚠️`**: it counts it one column wide | 18 crates |
| `alacritty_terminal` 0.26 | **272 µs** | 291 µs | **0 cells differ** (characters, colours, attributes, cursor) | 39 crates |
| `libghostty-vt` 0.2.2 (0.18's `volee-term`) | 511 µs | 569 µs | the reference: Rex's own engine | needs Zig 0.15, fetches Ghostty from GitHub |

All three gave the text of each row as Rex's own text read did, and the same
cursor. A cold release build took 9.5 s with `vt100`, `alacritty_terminal` and
`ratatui`, and 45 s with `libghostty-vt` added. 0.18's records
(ADR 0020) hold no parse timing.

One capture is a small sample. Drawing into ratatui and to the terminal was not
measured.

## Recommendation

1. **Events, not polling.** Rex: a data connection as the signal, then
   `terminal.format` on the control connection, at most 30 times a second. Keep
   reading the data connection (the server drops a client that lets it pile
   up). tmux: one `tmux -C attach -f ignore-size`, `%output` as the signal,
   `capture-pane` on the same connection. Polling at 5 Hz only as a fallback.
2. **Sockets, not processes.** A process per read costs 29 ms and a quarter of
   a core at 5 Hz on Rex. For volee this means a small WebSocket client over a
   Unix socket, with `api_revision` 19 sent in the hello so that shapes stay
   stable.
3. **`alacritty_terminal`**, behind a small crate of volee's own, so that
   `libghostty-vt` can replace it if widths ever differ.
4. **Keys as events**: Rex `block.event` (`key`, `paste`, `wheel`); tmux
   `send-keys`, `-H` for the keys its settings would flatten, `paste-buffer -p`.
5. **Never resize the pane.** View smaller: cut, keeping the bottom (where the
   input is) and following the cursor sideways, with `›` on cut lines and the
   sizes in the header. View larger: the pane framed in the middle.
6. **Type only into a pane that is certainly the agent's.** A pane found by its
   directory alone is a guess: show nothing, or read only. And keep checking
   that the agent's process is still in it: if Claude exits, the same keys
   would reach a shell.

### The key into the view, and back

- **In:** `Enter`, and typing starts at once. See the questions below for how
  it shares `Enter` with "go to its pane".
- **Back:** `Ctrl+Space`, one press. Claude Code has no use for it, while it
  does use `Esc` (twice in vim mode, and to rewind), `Ctrl+C`, `Ctrl+D`,
  `Ctrl+R`, `Ctrl+O`, `Ctrl+B`, `Shift+Tab` and more, which must all reach it.
  macOS can bind `Ctrl+Space` to switching input sources; the key is then taken
  before any terminal sees it, hence a setting.

### What Enter can tell about "can I go there"

`volee-mux` answers two things: which multiplexers volee2 itself runs in
(`current`: `REX_BLOCK`, `TMUX` with `TMUX_PANE`, herdr's variables), and where
the agent's pane is (`locate`: by the variables of its session, its process,
or its directory). "Go" should be proposed only when **the innermost
multiplexer volee2 runs in holds the agent's pane, on the same server**, and
the pane was found by variable or process.

It cannot tell:

- whether Rex will switch **sessions**: that needs Remote Control and is only
  known by trying (today it then says "pane focused, open the session");
- whether anyone is looking at the other session;
- that a variable is stale: a tmux server started from a Rex pane keeps that
  `REX_BLOCK` even when attached from Ghostty. Taking the innermost one avoids
  the wrong proposal;
- in nested cases (volee2 in tmux inside Rex, agent in a Rex pane) it proposes
  the view, although going there would be possible.

## Risks and unknowns

- **Not measured: the outer half.** Keys from Jeff's terminal through
  `crossterm` were not tried. Without the keyboard enhancement protocol
  `Shift+Enter` cannot be told from `Enter`, and under tmux that needs
  `extended-keys`. Bracketed paste and the wheel must be turned on in volee2.
- **A Rex app drawing the same pane** was not there: cost and behaviour with
  one attached, and whether volee's attach shows anywhere, need one real try.
- **Primary-screen agents** (no fullscreen, other AIs): each Rex read carries
  the whole scrollback. First version: read it all, keep the last rows, and
  slow the rate as it grows; later, seed an emulator once and follow the bytes.
- **What the screen shows while volee holds a permission** (ADR 0038) was not
  checked.
- **Width disagreements** between the emulator, ratatui and the outer terminal
  can shift a line.
- **Rex's API is a preview.** The revision in the hello protects the shapes,
  not the existence of a method.
- **A recorded rule changes.** The framing says volee "never reads a terminal's
  screen", and ADR 0043 that it types nothing into a running session. This
  needs a new ADR before any code.

## Questions for Jeff

*Decided since (2026-12-14): `↵` always views inside volee, `p` goes to the
pane where that applies, `ctrl+space` comes back ([ADR 0045](../src/adr/0045-a-live-view-of-an-agents-pane-in-the-terminal-interface.md),
[trial](live-view-trial.md)). Mockups 45 to 48 now draw the decision; the
versions this section refers to are in git history.*

*Changed (2026-12-15): the way back is `ctrl+q`. On the machine of the design
macOS keeps `ctrl+space` to select the previous input source, so it never
reached volee. Mockups 39 to 44 and 47 draw the new key.*

1. **How is the choice offered when the agent is in your multiplexer?**
   - a. Two keys: `Enter` goes to its pane, `v` views it here; both written in
     the panel before pressing (mockup 45). Elsewhere `Enter` views it (48).
     No extra keystroke. **Recommended.**
   - b. A small prompt on each `Enter` (mockup 46): impossible to get wrong,
     one more key every time.
   - c. A setting, `see.enter = "go" | "view" | "ask"` (mockup 47): no prompt,
     but the other way is hidden. Worth adding to (a) if you want to flip the
     default.
2. **Does typing start as soon as the view opens?**
   - a. Yes: what you asked for, one key. A stray key reaches a real agent; the
     bottom line says where keys go. **Recommended.**
   - b. View first, `i` to type (as in 0.18): safer, one key more.
3. **Which key comes back to the tree?**
   - a. `Ctrl+Space`, one press. **Recommended.**
   - b. `Ctrl+Space` opening a small menu (back, changes, next agent), which
     you chose in 0.18: richer, two presses to leave.
   - c. `Ctrl+Q`: no macOS conflict, but you replaced it in 0.18.
4. **The pane is bigger than the view.**
   - a. Cut and follow the cursor, never touch the pane. **Recommended.**
   - b. Resize the pane while viewing: everything fits, but your Rex or tmux
     window shows the small size, and the agent redraws twice.
5. **What does the first version cover?**
   - a. Rex and tmux. **Recommended:** both measured here.
   - b. Rex only: less work, and what you use today.
   - c. Also herdr: no cursor in its API, to try before promising.
6. **Accept the new ADR**: volee reads a pane's screen and relays your keys
   while its view is open, and only then?
   - a. Yes. **Recommended:** it is what the decision requires.
   - b. No: keep "go to its pane" only.
