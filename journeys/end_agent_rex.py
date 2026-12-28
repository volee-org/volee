"""End an agent in Rex (X): n changes nothing, y ends that agent's process and only that one.

Two real haiku sessions run in Rex sessions of the journey, one of them in a worktree of its
own (`claude -w`), and volee runs in a Rex pane. X opens the window that names the process;
`n` answers nothing, `esc` closes it and the process lives; X then `y` ends it with a signal, nothing typed, and
the worktree and the branch stay. The other agent is not touched. Proved by process ids,
`claude agents`, git and the transcript.

    python3 journeys/end_agent_rex.py
"""
import os
import re
import time

import common as C
import journey as J
import livekit as K


def run(j):
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.require("the journey's daemon starts", j.start_daemon())
    name = j.prefix + "-wt"
    worktree = os.path.join(j.sandbox.path, ".claude", "worktrees", name)
    branch = "worktree-" + name

    def pid_of(agent):
        listed = agent.listed()
        return listed.get("pid") if listed else None

    a = K.start_agent(j, "a", rex=True, worktree=name)
    b = K.start_agent(j, "b", rex=True)
    j.require("both rest", j.wait(lambda: a.resting() and b.resting(), 120, 1))
    pid_a, pid_b = pid_of(a), pid_of(b)
    j.require("Claude Code lists a process for each", pid_a and pid_b and pid_a != pid_b,
              (pid_a, pid_b))
    j.require("a works in its own worktree, on its own branch",
              os.path.isdir(worktree) and branch in j.sandbox.read_branches())

    ui = K.start_ui(j, rex=True)
    j.require("volee lists both", ui.sees(a.name[:12], timeout=40))

    def select(agent):
        return C.find(ui, agent.name)

    def dialog():
        """Presses X; returns the pid the window names, or None."""
        ui.keys("Space", "a", "k")
        if not ui.sees("pid", timeout=20):
            return None
        found = re.search(r"pid (\d+)", ui.screen())
        return int(found.group(1)) if found else None

    j.require("a is selected", select(a))
    named = dialog()
    j.check("X opens a window that names a's Claude Code process", named == pid_a, (named, pid_a))
    # 80 columns wrap the window's lines: compare without spaces and borders.
    squashed = "".join(ch for ch in ui.screen() if ch.isalnum())
    j.check("it says what happens and that nothing is typed",
            "toldtoquit" in squashed and "Nothingistyped" in squashed, ui.screen())
    time.sleep(1.2)  # a window ignores its keys for a moment
    ui.keys("n")
    j.check("n answers nothing: the window stays, and says which keys do",
            ui.sees("y confirms, esc cancels", "pid"), ui.screen())
    time.sleep(2)
    j.check("n: the process is alive and listed", J.alive(pid_a) and pid_of(a) == pid_a)
    j.check("n: the pane is still there", a.pane.runs())
    ui.keys("Escape")
    j.check("esc closes the window", ui.lacks("pid"), ui.screen())
    time.sleep(1)
    j.check("esc: the process is alive and listed", J.alive(pid_a) and pid_of(a) == pid_a)

    named = dialog()
    j.require("the window opens again for a", named == pid_a, (named, pid_a))
    time.sleep(1.2)
    ui.keys("y")
    j.check("y: the process of a ends", j.wait(lambda: not J.alive(pid_a), 30))
    j.check("a's Rex session goes with its only pane", j.wait(lambda: not a.pane.runs(), 15))
    j.check("b is untouched: process alive and listed", J.alive(pid_b) and pid_of(b) == pid_b)
    j.check("b's pane is still there", b.pane.runs())
    j.check("the worktree of a stays", os.path.isdir(worktree))
    j.check("the branch of a stays", branch in j.sandbox.read_branches())
    j.check("nothing was typed into a: its transcript has no turn of the person",
            not [text for text in a.prompts() if text.strip()], a.prompts())
    ui.keys("Escape")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("end-agent-rex", run, sandbox="gamma", description=__doc__, rex=True)
