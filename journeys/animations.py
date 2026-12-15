"""Animations at rest: with nothing to show, volee writes nothing and uses almost no CPU.

One real haiku session rests at its prompt and none waits for you. volee runs in a tmux
window of the journey; everything it writes to its terminal for 30 seconds is counted by the
multiplexer (`pipe-pane`), and its CPU time is read from the process table before and after.
Then the agent works (a long command it is allowed to run) and volee must animate: bytes
keep coming. Proved by bytes and CPU seconds, not by what is on screen.

    python3 journeys/animations.py
"""
import os
import re

import journey as J
import livekit as K

REST = 30
BUSY = ("Use the Bash tool to run exactly this command, once: "
        "python3 -c 'import time; time.sleep(90)' . Then say done.")


def cpu_seconds(pid):
    """The CPU time a process has used, as `ps` says it (`[[h:]m:]s.cc`)."""
    done = J.subprocess.run(["ps", "-o", "time=", "-p", str(pid)], capture_output=True,
                            text=True, check=False)
    parts = done.stdout.strip().split(":")
    if not done.stdout.strip():
        return None
    seconds = 0.0
    for part in parts:
        seconds = seconds * 60 + float(part)
    return seconds


def volee_pid(j, ui):
    """The process of the volee interface in a window: the child of the window's shell."""
    shell = j.tmux("display-message", "-p", "-t", ui.window, "#{pane_pid}").stdout.strip()
    done = J.subprocess.run(["pgrep", "-P", shell], capture_output=True, text=True, check=False)
    pids = done.stdout.split()
    return int(pids[0]) if pids else None


def written(path):
    return os.path.getsize(path) if os.path.exists(path) else 0


def run(j):
    j.require("the journey's daemon starts", j.start_daemon())
    agent = K.start_agent(j, "rest", allow="Bash(python3:*)")
    j.require("the agent rests at its prompt", K.rest(j, agent))
    ui = K.start_ui(j)
    j.require("volee lists it, and nothing waits", ui.sees(agent.name, "nothing waits for you", timeout=40))
    pid = volee_pid(j, ui)
    j.require("the volee process is found", pid and cpu_seconds(pid) is not None, pid)
    # Let what volee does at start end before counting.
    j.wait(lambda: False, 8)
    out = os.path.join(j.workdir, "volee.out")
    j.tmux("pipe-pane", "-O", "-t", ui.window, "cat >> " + out)
    j.wait(lambda: False, 1)
    before, cpu = written(out), cpu_seconds(pid)
    j.wait(lambda: False, REST)
    after, cpu_after = written(out), cpu_seconds(pid)
    j.check("an agent rests and none waits: volee writes nothing to its terminal for {} s"
            .format(REST), after == before, "{} bytes".format(after - before))
    j.check("and uses almost no CPU: under 0.3 s of CPU in {} s".format(REST),
            cpu_after - cpu < 0.3, "{:.2f} s".format(cpu_after - cpu))
    j.check("the agent rested all along", agent.resting())

    # ---- an agent at work ---------------------------------------------------------------------
    agent.pane.type(BUSY)
    agent.pane.keys("Enter")
    j.require("the agent runs its long command",
              j.wait(lambda: any(call["result"] is None and "time.sleep(90)" in str(call["input"])
                                 for call in agent.tool_calls("Bash")), 60))
    j.require("volee shows it working", ui.sees("working", timeout=20))
    before, cpu = written(out), cpu_seconds(pid)
    j.wait(lambda: False, 10)
    moved = written(out) - before
    j.check("an agent works: volee animates, bytes keep coming (10 s)", moved > 200,
            "{} bytes".format(moved))
    j.check("and it is still light: under 25% of one CPU", (cpu_seconds(pid) - cpu) < 2.5,
            "{:.2f} s in 10 s".format(cpu_seconds(pid) - cpu))
    j.tmux("pipe-pane", "-t", ui.window)
    agent.pane.keys("Escape")
    agent.pane.keys("Escape")
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("animations", run, sandbox="gamma", description=__doc__)
