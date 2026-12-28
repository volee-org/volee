# 0039. The diff opens in a popup over volee

- Status: Accepted
- Date: 2026-12-24
- Amends: [0024](0024-terminal-inside-volee.md)

## Context

A tool took the whole terminal, or a floating pane when a multiplexer could
make one ([0024](0024-terminal-inside-volee.md)). Reading a diff is something a
person does many times a day: volee disappeared each time, and the same key
gave two different screens depending on where volee ran.

lazygit is what many people read changes with. It was only used by those who
had found the `diff` setting.

## Decision

- **The diff opens in a popup**, a window over volee that holds a terminal of
  volee's own, with or without a multiplexer. It takes about nine tenths of the
  screen, and all of it under 100 columns or 30 lines. The live view of an
  agent is not concerned.
- **The tool's own way out is the way back.** Every key goes to the tool, and
  volee is as it was when the tool ends. This answers what ADR 0024 feared, a
  `ctrl+q` that ends an editor with unsaved work: in a popup, the key that
  leaves the live view only warns, and closes the popup when it is pressed
  twice in a row. It is there for a tool that hangs.
- A key typed just after the tool ended (three tenths of a second) is dropped:
  it was meant for the tool, and a second `q` would leave volee.
- A tool that ends before anything was typed in it failed to open: volee says
  the last lines it wrote.
- **With lazygit installed, `d` asks which one**, every time. The choice opened
  last comes first, kept in `tui.json`, so `d` then `↵` is enough. Each line
  says what it shows: volee, the whole change against the base; lazygit, only
  what is not committed.
- **lazygit with nothing to show is not opened.** Finished work is committed, and
  its screen would say nothing of it: volee opens its own diff instead, and says
  why for as long as it is open. The same holds with `diff = "lazygit"`; a
  command line of the person's runs as it is written. When git does not answer
  within half a second, lazygit opens.
- **lazygit is not opened on the comparison with the base**, because it cannot
  be. It has a mode for it (`W`), but none of its arguments, variables or
  settings starts it there (read in its sources and tried with 0.66). volee
  neither types that key for the person nor touches lazygit's configuration.
- **A tool set in `diff` is respected**: it opens with no question, in the popup.
- The guided start says when lazygit is there and offers to put it first. The
  line is not ticked: volee's diff is the one that shows the whole change.
- The popup is one piece, a frame and a rule for keys, for whatever else must
  open over volee.

An editor does not change: a floating pane, the whole terminal, or its own
window.

## Consequences

- volee stays visible around the diff, and the same key does the same thing
  everywhere.
- What a tool shows goes through volee's emulator: images and mouse clicks do
  not, the wheel does.
- A program that asks for the colors of its terminal is told the text and the
  ground it is really drawn with, in every terminal of volee's own: those the
  terminal gave volee at the start, or colors close to them when it gave none.
- volee's own diff has the colors of the theme, with delta (added and removed
  lines, the words that changed, file names, frames, `--dark` or `--light`) and
  with git alone. When the theme paints its ground, it paints it there too.
- **Colors the person chose stay theirs.** volee asks git for the names of the
  `delta.*` and `color.diff.*` settings of the repository, and looks at
  `DELTA_FEATURES`: when one of them chooses a color, volee adds none, because
  half of each may not be readable. A setting that is not about colors
  (`delta.side-by-side`) changes nothing to this. volee writes no setting.
