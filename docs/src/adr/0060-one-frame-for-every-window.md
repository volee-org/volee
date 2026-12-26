# 0060. Every window has one frame, over a screen that fades

- Status: Accepted
- Date: 2026-12-26

## Context

The windows that open over a screen (the keys, a permission, a launch, a merge,
the themes) were drawn in several places, each with a frame close to that of the
active panel. Over a busy screen, and more so over an agent's own screen, it was
not plain at a glance where the window ended, nor that the keys now went to it.

## Decision

- **One frame, that no panel has**: a double line in mauve, the title on it as a
  label. Every window comes from `draw/windows.rs`; none draws its own.
- **Red for a loss only**: the frame and the label are red when the window asks
  to confirm something that cannot be had back, such as ending an agent whose
  work is nowhere else. A permission, a question or the removal of a worktree
  proven delivered stay mauve: red everywhere would say nothing.
- **Air, when there is room**: an empty line around the text, and one above the
  keys. The keys are on the last line, always. On a small screen the air goes
  first, before any line of text; at 80x24 nothing is cut that was not already.
- **The screen behind fades**: each of its colors goes most of the way to the
  ground, and loses its bold. It holds over an agent's live view, whose colors
  are its own, and over the birds. The last line of the screen does not fade: it
  says where the keys go. With a window over a window, only the one on top is lit.
- **The theme picker does not fade the screen**: the screen is what it shows.
- **Without color** (`NO_COLOR`), the frame, the bold keys and a reversed label
  are enough, and the screen behind is written in the terminal's faint style.

## Consequences

A new window has nothing to choose but its title, its text and its keys.

volee cannot read what the terminal's own colors are. An agent's screen in those
colors fades toward volee's dark or light colors, whichever the terminal is, and
not toward the theme's.

Fading touches every cell while a window is open, and costs nothing that shows:
over an agent's screen that changes at each frame, a frame with a window took
0.08 ms at 80x24 (0.09 before) and 0.37 ms at 190x50 (0.38 before), on an Apple
M1 Max. `drawing_costs`, an ignored test of `volee-tui`, measures it again.

## Alternatives considered

- **The terminal's faint style everywhere.** One attribute to set, but some
  terminals ignore it, and an agent's bold or bright text stays as loud.
- **A blank screen behind.** The clearest window, but a permission is often
  judged with what is around it.
- **A color per kind of window.** One more code to learn, for what the title
  already says.
