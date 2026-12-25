# 0029. A window older than the installed volee says so

- Status: Accepted
- Date: 2026-12-20

## Context

A terminal interface can stay open for days. When volee is updated meanwhile,
the window keeps the code it started with, and the daemon it talks to may be
newer or older than it. After two updates a window kept a bug that was already
fixed, and nothing told the person.

## Decision

The window compares three versions, each as `--version` prints it (the number,
then the commit when the build knew it): its own, the running daemon's
(`daemon.status`), and the installed program's. The installed program is the
file the typed command would run: the command itself when it is a path, else
the first executable of that name on `PATH`, else this very program. It is
asked with `--version`, with a time limit. Nothing in Claude Code's files is
read.

It looks when it starts and every 30 seconds after. When the daemon's or the
installed program's version differs from the window's, the second line shows a
`STALE` badge and one line naming both versions and saying to quit (`q`) and
run `volee` again; it takes the place of the counters, never of an offline
notice. A version that cannot be read is never a difference.

When the window is what is installed and only the daemon differs, a new window
would say the same: the line gives the command that restarts the daemon
instead, `volee daemon stop && volee daemon start`. When the installed version
cannot be read, a daemon with a lower number than the window's is the old one.
The same command answers every method the daemon does not know, in the commands
as in the interface, and a list only a newer daemon fills (the agents to
resume) is never read as empty from an older one. The daemon holds no agent,
so none stops with it; a permission or a question it holds goes back to the
terminal of its agent, a review it runs is cut.

The window never closes, restarts or re-executes itself: that would lose what
the person is typing or reading, and the person decides when.

## Consequences

- A dev build rebuilt from another commit counts as another version, by its
  commit: the warning is as accurate for developers as for users.
- One `--version` process and one socket call every 30 seconds per window.
- The live view (a full-screen agent) does not draw the line; it shows again
  when the person comes back to the list.
- `journeys/stale_window.py` proves it with two real builds, and
  `journeys/older_daemon.py` with the daemon of the version before and a real
  agent, which keeps its process.
