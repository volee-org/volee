"""Copying with the mouse when volee runs in tmux, tuios or herdr.

Each multiplexer runs on a private server, its client shown in the journey's own tmux: that one
stands for the person's terminal, and what the terminal is asked to put in the clipboard
(OSC 52) ends in its buffer, never in the person's clipboard. `volee demo` is enough: no agent.

    python3 journeys/mouse_multiplexers.py
"""
import os
import shlex
import time

import journey as J
import mousekit as M
import muxkit

WORD = "invented"


def asked(j):
    """What the terminal was last asked to put in the clipboard."""
    done = j.tmux("show-buffer")
    return done.stdout if done.returncode == 0 else None


def forget(j):
    while j.tmux("delete-buffer").returncode == 0:
        pass
    if os.path.exists(j.copied):
        os.remove(j.copied)


def copies(j, ui, there, what):
    j.require("volee is there, " + what, ui.sees(WORD, timeout=20))
    time.sleep(0.5)
    forget(j)
    x, y = M.find(ui, WORD)
    M.drag(ui, (x, y), (x + len(WORD) - 1, y))
    j.check("a drag copies, " + what, j.wait(lambda: there() == WORD, 5, 0.1), repr(there()))
    j.check("and volee says it, " + what, ui.sees("copied", timeout=3))


def volee(j, *env):
    return ["/usr/bin/env", *env, "/bin/sh", "-c", shlex.quote(j.command) + " demo; exec sleep 600"]


def run(j):
    # The terminal around: a tmux that takes OSC 52, as a terminal does.
    osc52 = '  mouse = { copy = "terminal" },\n'
    file = lambda: J.read_text(j.copied) if os.path.exists(j.copied) else None
    j.config(osc52)
    bare = j.window(volee(j), name="bare", cols=100, rows=30)
    j.tmux("set-option", "-g", "set-clipboard", "on")
    copies(j, bare, lambda: asked(j), "by the terminal's clipboard, in no multiplexer")

    for kind in (muxkit.Tmux, muxkit.Tuios, muxkit.Herdr):
        mux = kind(j)
        try:
            mux.start()
            for what, extra, env, there in (
                    ("by a program", "", (), file),
                    # As over SSH: volee finds the way by itself.
                    ("from another machine", '  mouse = {},\n', ("SSH_TTY=/dev/ttys999",
                                                              "SSH_CONNECTION=a 1 b 2"), lambda: asked(j)),
            ):
                j.config(extra)
                if kind is muxkit.Tmux and env:
                    mux.ask("set-environment", "-t", "work", "SSH_CONNECTION", "a 1 b 2")
                pane = mux.open("volee", volee(j, *env), j.workdir)
                mux.focus(pane)
                copies(j, mux.screen, there, "{}, in {}".format(what, mux.name))
        finally:
            mux.stop()
            os.rename(mux.root, mux.root + "-" + mux.name)


if __name__ == "__main__":
    J.main("mouse-multiplexers", run, description=__doc__)
