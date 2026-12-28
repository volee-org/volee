# 0048. volee selects text itself, panel by panel

- Status: Accepted. Amended on 2026-12-27 for the addresses a program breaks (below).
- Date: 2026-12-24

## Context

volee captures the mouse, for the click and the wheel. A terminal then stops
selecting text, and volee offered nothing in exchange: an error message, a path
or an address on the screen could not be copied without knowing the key that
gives the terminal its selection back. That key differs between terminals, one
has none, and what it selects runs across the panels and takes their frames.

What is on the screen is partly written by agents, so it is not trusted.

## Decision

**A drag selects, a release copies.** A layer between the terminal and the
interface holds each press until its release. With no move in between, the click
goes on as it always did. With one, it is a selection, and the interface never
hears of it. Two clicks take the word, three the line.

**The drawing says what it drew.** While a screen is drawn, each panel notes its
place and its frame, each folded line that it goes on under itself, and volee's
marks over an agent's screen are noted as such. A selection belongs to the panel
of its press, reads the cells of the last picture, and leaves out frames, marks
and the blanks at the end of a row.

**The panel is held still while the button is down.** The rest of the screen goes
on. A key meanwhile ends the selection and does nothing else, as in
[ADR 0041](0041-keys-follow-what-is-seen.md). There is no scrolling
during a drag.

**Over an agent, a drag is volee's.** volee relays the wheel to an agent and
never a click, so nothing is taken away. The bottom line says `drag selects` when the
agent reads the mouse.

**The system's clipboard first, the terminal's when far.** A local program gets
the text on its standard input. Over SSH, or with no program, volee writes OSC 52,
or gives the text to tmux, whose default ignores OSC 52 from a pane.
`mouse.copy` replaces this, and keeps the trials away from the person's clipboard.

**An address opens with `ctrl` or `alt` and a click, and only if it is plain.**
`http` or `https`, an ASCII host, no user part, whole on the screen, at most 4096
characters; anything unusual in the path is percent-encoded. It is one argument
of a program, with no shell. The visible text is what opens: the target
of an OSC 8 link is not followed, because it can differ from what is read.

**An address that may be broken is not opened** (2026-12-27). A program that wraps its
own text, as Claude Code does, breaks a long address inside its margin, and nothing
on the screen says so: volee opened the first row alone, which leads elsewhere.
An address is now taken for whole only when the program had room to go on after
it. The rows of a broken one are joined on one proof: the program names the target
of the link, and the rows read together as that target, a missing scheme apart. The target is a proof there,
never a destination of its own: when a text reads anything else than where it leads,
nothing opens and volee says where.

What the programs do, read and tried on 2026-12-27: Claude Code 2.1.358 names the whole
target on each row of an address it breaks, in a terminal it does not know too (its
changelog says so since 2.1.326), unless `FORCE_HYPERLINK` is `0`. For a session of its
background, the environment of `claude attach` decides, not that of the session: volee's
own terminal sets `FORCE_HYPERLINK=1` there, when the person set nothing. tmux keeps the
targets and `capture-pane -e` gives them since 3.4. The engine inside Rex writes them in
the format volee reads; that was read in its source, not tried.

**What nothing proves takes two clicks.** When the program says nothing and the rows
read together in one way only, the first click lights them and says the address, and
opens nothing. The same click again, at the same place, from half a second to five
seconds later, opens exactly what was said, after the checks any address goes through.
What opens is still what is seen, and the person is who joined it. A button that
bounces and a double click are not that second click, and anything that changes under
the light, a key or another click cancels the first. Rows that could read together in two
ways are not offered: a rest under the address and another at the start of the row, a
row that may or may not end it, two addresses for one rest.

## Consequences

- Text can be copied everywhere, with the gestures of any other program.
- A click acts at the release of the button, no longer at the press.
- A selection cannot reach what is out of sight.
- A line broken by the agent's program itself is copied broken.
- volee cannot know whether a terminal obeyed OSC 52. It says `copied (by the
  terminal)`, and the guide says which terminals refuse.
- A new panel must note itself (`map::framed` or `map::bare`), or it counts as a
  part of the panel under it. `boxed` does it for all that use it.

## Alternatives considered

- **Give up the mouse.** The terminal selects again, but the click and the wheel
  are lost, and a selection still runs across the panels.
- **Only document the terminal's key.** It is in the guide, but it is not found by
  the person who drags, and it takes the frames.
- **A copy mode, opened by a key.** One more mode to learn for a gesture
  everybody knows.
- **Relay clicks and drags to an agent that asks for the mouse.** The same
  drag would then do two things depending on the agent. Relaying clicks alone
  stays possible later.
- **OSC 52 everywhere.** Several terminals refuse it by default, without a word.
