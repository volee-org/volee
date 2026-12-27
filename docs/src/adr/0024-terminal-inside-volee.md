# 0024. A terminal inside volee, where there is no pane to show

- Status: Accepted. Amended by [0037](0037-an-agent-opens-inside-volee.md): what
  volee starts opens inside volee in a multiplexer too; and by
  [0039](0039-a-popup-for-the-diff.md) for the diff. Amended by
  [0064](0064-a-conversation-has-two-modes.md): the way back goes to NORMAL first,
  and the terminal keeps a bounded history (10,000 lines, a million cells).
- Date: 2026-12-17

## Context

volee opens things in a terminal: the setup session, a lead, a worker, a
mission, a session of Claude Code's background. With Rex, tmux or herdr that
terminal is a tab, and the [live view](0017-live-view.md) shows a pane that
already exists. Without a multiplexer there was no tab to open and no pane to
read, so a person who ran volee in a plain terminal, as a new user does, was
stopped at the fourth step of the guided start ("No multiplexer here to open
a tab in") and was told a command to type elsewhere to see a session.

The multiplexers are an option. Without one, volee must open a terminal
**inside itself**, the way it would open a session of Claude Code from its own
screen. It must also never depend on one AI: Claude Code is the first user of
this, not its owner.

## Decision

- **A third backend of the live view**: a pseudo-terminal held by the process of
  the interface, only while the view is open (`volee-live`, next to Rex and
  tmux). It is generic: a program, its arguments, a directory and an
  environment. Nothing in it is specific to Claude Code.
- It uses the same emulator as the other two backends (`alacritty_terminal`,
  and its `tty` module for the pseudo-terminal: no `unsafe` of ours, no new
  dependency). The terminal is **exactly the size of the view** and follows
  its resizes, which the pane of a multiplexer never does (ADR 0017: a pane is
  somebody else's, this terminal is volee's own).
- Keys are encoded as bytes for the modes the program asked for: application
  cursor keys, bracketed paste, the kitty keyboard protocol when it is
  requested, and the wheel only when the program reads the mouse. What the
  program asks of its terminal (device attributes, cursor position, colours,
  the kitty keyboard query) is answered, since a program such as Claude Code
  may wait for it.
- **The way back is the key of the live view**: `view.back`, `ctrl+q` by
  default. It goes from INSERT to NORMAL
  ([0064](0064-a-conversation-has-two-modes.md)), and closes the view from there: the master side of the terminal is closed, the
  program gets a hangup, and a program still there two seconds later is killed
  with what it started. Leaving volee does the same. The view never waits for
  the program.
- **First use: `claude attach <id>`**, for a session of Claude Code's
  background. The session lives in Claude Code, not in volee: the program on
  our terminal is a *client* of it, so ending the client leaves the session
  running. This is why volee attaches rather than owns the agent. The daemon
  still holds no terminal; only the interface does, while a view is open.
- **What volee starts without a multiplexer** (the setup session, a lead, a
  worker, a mission) is started in Claude Code's background (`claude --bg`),
  with the same arguments as in a tab, then opened at once in this terminal, as
  a multiplexer switches to the new tab. With a multiplexer nothing changes: a
  tab. A session of Claude Code's background that is *not* started by volee
  opens the same way, **with or without a multiplexer**.
- **A session typed in a bare terminal tab cannot be taken**: volee says to press
  `←` on its empty prompt, in its terminal, and `↵` then opens it here
  (what Claude Code does; unchanged).
- **A tool takes the whole terminal** when there is no floating pane for it:
  the editor, the diff tool, the pager. volee leaves its screen (raw mode and
  alternate screen), runs the tool in the foreground until it ends, and comes
  back, as git does with its editor. A tool does not go in the terminal of
  this ADR, whose `ctrl+q` would end an editor that holds unsaved work.
- A **proposed command** (`volee propose`) stays text to copy: it is typed in
  a pane and not run, and without a pane there is nothing to type it in.
- **How a terminal is opened is decided in one place** (`terminal::Way` in
  `volee-tui`): a tab of the multiplexer, or inside volee. Today it follows
  whether volee runs in a multiplexer. A setting ("open terminals in volee" or
  "in a tab") will be plugged into that one function.

## How other AIs plug in

The backend does not change. A harness provides the command that reopens one of
its sessions as a client (for Claude Code, `claude attach <id>`; for OpenCode,
`opencode --session <id>`), and the live view runs it on this terminal. A harness
that has no way to reopen a session from outside can be opened only by the way it
was started (a `volee run` host or a multiplexer pane), as before.

## Consequences

- A person with no multiplexer gets a working guided start and can open, type in
  and leave any session without installing anything.
- volee now holds a pseudo-terminal, but only while a view is open, only for a
  program the person (or a lead they started) asked for, and never in the daemon.
  Observe, never own still holds for agents: the one we start is Claude Code's
  own background session.
- The terminal is as big as the inside of the window: a program sees the size change when the window does.
- Unix only (the pseudo-terminal comes from `alacritty_terminal::tty`).
