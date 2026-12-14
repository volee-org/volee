# Terminal interface: animations

Date: 2026-12-14. Asked by Jeff the same day: "Only when it moves. Take
rex-cockpit's animations (cards that unfold, messages that travel, border that
pulses when an agent waits for you, a working agent that animates). Nothing is
redrawn when no agent works or waits for you. A setting to turn them off."

It amends the framing note ([tui-framing.md](tui-framing.md)), which had no
animation at all.

## The setting

In `config.lua`, next to `diff` and `editors`:

```lua
animations = false,  -- default: true
```

The daemon reads it when it starts (`volee2 daemon stop` after a change) and
tells the interface. With `false`, there is no frame clock and every screen is
the one of before. An interface out of reach of its daemon animates nothing
either: the picture it keeps is no longer live.

## What moves

| What | As in rex-cockpit | Where |
| --- | --- | --- |
| A new card unfolds | its link grows from the parent (900 ms, bright head), then its border draws itself clockwise (700 ms) | Tree drawn as cards. A session on its own has no link: its border draws at once |
| A message travels | a comet `●•·` crosses the links in 1.2 s, through the common ancestor | Tree drawn as cards |
| What waits for you pulses | the border of the card breathes in six shades, 1 s; the header count and the rail mark too | cards, header, rail, outline, All |
| Finished work to read pulses | green, 2 s, until the person opens it (`o`) | same |
| A working agent | braille spinner (12 steps a second), dots running down its link, an activity curve (one column a second), its running subagents blink | spinner everywhere, the rest on cards |

The colour of a comet says what is sent: red, an agent starts waiting for you
(to its parent); peach, it was answered (from its parent); green, it finished
with commits; red, it failed; grey, its turn ended; blue, it used
`SendMessage`.

Differences from rex-cockpit: the colours are volee's (red waits, green is
done, blue works); finished work pulses here, and stops once opened; there are
no toasts, counters easing to their value or key flashes.

To draw real messages, the daemon now adds to each agent of the snapshot the
last five `SendMessage` calls it saw in its hooks: to whom and when, never the
text.

## The frame clock

Nothing runs on a timer of its own. Each drawing says whether it painted
something that will look different, and how soon; the loop then sleeps until
that next step, or until an event as before. A screen with nothing moving asks
for nothing, so the loop wakes every 30 s for the ages, as before.

- **12 frames a second** while something works or calls: the spinner and the
  dots move 12 steps a second and the pulse has six shades, so more frames would
  draw the same picture twice.
- **24 frames a second** while a card unfolds or a message travels (under 2 s),
  rex-cockpit's rate.
- No idle clock (rex-cockpit keeps 4 frames a second).

Only what is on screen counts: an agent that works while the Journal of a narrow
terminal is shown moves nothing, and costs nothing.
So the live view of an agent (ADR 0045) stops the clock of the tree it hides:
the view redraws on its own events, and the animations resume when it closes.

Phases are computed from the time the interface already holds, so a frame at a
given instant is always the same; `crates/volee-tui/src/motion/tests.rs` keeps
snapshots of a few instants of each animation, and of the screen with the
setting off.

## Measured

Release build, macOS, the machine of the design (M1 Max). The interface ran
under a pseudo terminal of 190x50 for 10 minutes after 20 s of warm-up. CPU is
the difference of `ps -o time`; a redraw is counted by the cursor-hide sequence
ratatui writes once per draw; bytes are everything read from the terminal.

One isolated daemon per case (own config, state, data, socket and hook port),
with real `claude --model haiku` agents in `cockpit-sandbox/gamma`. Each daemon
listed only the trial's own sessions (a `claude` wrapper on its `PATH` filtered
`claude agents --json`). Cases a to d ran side by side.

| Case | CPU in 10 min | Share of one core | Redraws | Bytes written |
| --- | --- | --- | --- | --- |
| a. Nothing working or waiting, animations on | 0.00 s | 0.00 % | 10 (the ages, once a minute) | 752 |
| b. One agent working, on its own | 3.36 s | 0.56 % | 7201 (12 a second) | 627 kB |
| c. One agent waiting for a permission | 3.30 s | 0.55 % | 6515 (10.9 a second) | 1.95 MB |
| d. Five agents working (lead, mission, three workers) | 4.07 s | 0.68 % | 7205 (12 a second) | 4.98 MB |
| e. The five of d, animations off | 0.02 s | 0.00 % | 20 | 1 587 |

Resident memory stayed between 10 and 11 MB in every case. The framing note's
target for an idle interface (under 0.1 s of CPU over 10 minutes, nothing
written while nothing changes) holds in a and e. In c, fewer than 12 redraws a
second are written because two neighbouring steps of the pulse can share a
shade.

One point to weigh: finished work stays "to read" until it is opened in this
interface, so a branch left unread keeps the clock running (the cost of case c)
even when every agent is at rest. Opening it, or `animations = false`, stops it.

### With the live view open

Checked after the rebase on the live view, same kind of isolated daemon, one
haiku agent and the interface in a private tmux server, 190x50; the output of
the pane of the interface was counted.

| What is on screen | Duration | CPU | Redraws |
| --- | --- | --- | --- |
| Tree, the agent waits for a permission (pulse) | 10 s | 0.12 s | 108 |
| Live view of that agent | 60 s | 0.35 s | 98 |
| Live view of the agent, at rest | 60 s | 0.01 s | 0 |
| Back on the tree, the agent still waits | 10 s | 0.12 s | 109 |

The 98 redraws are the pane's own: Claude Code blinks the mark of the pending
tool call (32 screen changes counted in 20 s on the pane itself).

## Seen for real

A private tmux server (`tmux -L volee-anim-test`, clean environment), the
interface at 190x50, its screen captured every 50 ms while a lead, a mission
and two workers were launched with `volee launch` (1544 distinct screens).

- **Unfold:** the link grew from the mission with its bright head, the border of
  the new card drew itself clockwise, then the card appeared.
- **Messages:** a blue comet when a worker used `SendMessage` to the mission, a
  green one when the other worker committed and stopped, a red one when the
  first asked a question.
- **Pulse:** the border of the card with the question went through its six
  shades once a second.
- **Working:** the spinner turned, dots ran down the links to the working
  cards, their activity curves filled.

## Not done

- Nothing pauses the clock when the terminal pane is hidden: the interface does
  not ask to be told.
- A failed agent does not pulse (rex-cockpit's does): the request listed what
  waits for the person.
- The answered comet was not caught in the real trial (nobody answered); it is
  covered by a snapshot test.
