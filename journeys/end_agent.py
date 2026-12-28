"""End an agent (X): the process of the selected agent ends, only after y, and only that one.

Three real haiku sessions run in tmux windows of the journey. X then `n`, which answers
nothing, and X then `esc` change nothing. X then `y` ends the selected agent's Claude Code
process (a signal, nothing typed) and keeps its worktree and branch, whatever happens on the
screen between the two keys. An agent in the middle of a turn gets a warning and its turn
stops. When the agent's process is replaced between X and `y`, nothing is ended: the pid is
read again at `y`.
Proved by process ids, `claude agents`, git and the transcript.

    python3 journeys/end_agent.py
"""
import os
import re
import signal
import time

import common as C
import journey as J
import ours

IDLE = "Reply with exactly one word: ok. Do not use any tool."
BUSY = ("Use the Bash tool to run exactly this command: i=0; while [ $i -lt 300 ]; do sleep 1; "
        "i=$((i+1)); done. Then reply: done.")


def run(j):
    j.config()
    j.require("the journey's daemon starts", j.start_daemon())
    git = j.sandbox.git

    def pid_of(agent):
        listed = agent.listed()
        return listed.get("pid") if listed else None

    def alive(pid):
        return bool(pid) and J.alive(pid)

    a = j.agent("a", IDLE, mode="acceptEdits", extra=["-w", j.prefix + "-a"])
    b = j.agent("b", IDLE)
    ui = j.interface()
    j.require("both agents rest", j.wait(lambda: a.resting() and b.resting(), 120, 1))
    pid_a, pid_b = pid_of(a), pid_of(b)
    j.require("Claude Code lists a process for each", pid_a and pid_b and pid_a != pid_b,
              (pid_a, pid_b))
    branch = "worktree-" + j.prefix + "-a"

    def select(agent):
        ui.keys("Escape")
        return C.find(ui, agent.name)

    def end_dialog(agent):
        """Presses X on the selected agent; returns the pid the window names."""
        ui.keys("Space", "a", "k")
        if not ui.sees("is told to quit", timeout=20):
            return None
        found = re.search(r"pid (\d+)", ui.screen())
        return int(found.group(1)) if found else None

    time.sleep(2)
    j.require("a is selected", select(a))

    # n means nothing there any more, and esc cancels: nothing happens.
    named = end_dialog(a)
    j.check("X names the Claude Code process of the selected agent", named == pid_a,
            "window {} listed {}".format(named, pid_a))
    j.check("it says nothing is typed and the branch stays",
            ui.sees("Nothing is typed", "worktree and branch stay"))
    time.sleep(1.2)
    ui.keys("n")
    j.check("n answers nothing: the window stays, and says which keys do",
            ui.sees("y confirms, esc cancels", "is told to quit"), ui.screen())
    time.sleep(2)
    j.check("n: the process is alive", alive(pid_a) and pid_of(a) == pid_a)
    ui.keys("Escape")
    j.check("esc closes the window", ui.lacks("is told to quit"))
    time.sleep(2)
    j.check("esc: the process is alive", alive(pid_a) and pid_of(a) == pid_a)

    # y: only a, whatever the keys between X and y try to change.
    j.require("the window opens again", end_dialog(a) == pid_a)
    ui.keys("Down", "Tab", "j")
    j.check("moving keys do not retarget the window: still a's pid",
            ui.sees("is told to quit", "pid {}".format(pid_a)))
    time.sleep(1.2)
    ui.keys("y")
    j.check("y: the process of a ends", j.wait(lambda: not alive(pid_a), 30))
    j.check("the screen says it quit", ui.sees("quit", timeout=15))
    j.check("b is untouched: process alive and listed", alive(pid_b) and pid_of(b) == pid_b)
    j.check("the worktree of a stays", os.path.isdir(os.path.join(
        j.sandbox.path, ".claude", "worktrees", j.prefix + "-a")))
    j.check("the branch of a stays", branch in j.sandbox.read_branches())
    j.check("nothing was typed into a: its transcript has the one prompt",
            len([p for p in a.prompts() if p.strip()]) == 1, a.prompts())
    ui.keys("Escape")

    # An agent in the middle of a turn.
    c = j.agent("c", BUSY, mode="acceptEdits", extra=["--allowedTools", "Bash"])
    j.require("c is working: its command runs",
              j.wait(lambda: any(call["result"] is None for call in c.tool_calls("Bash")), 90, 1))
    pid_c = pid_of(c)
    j.require("c has a process", pid_c)
    j.require("c is selected", select(c))
    named = end_dialog(c)
    j.check("the window names c's process", named == pid_c, (named, pid_c))
    j.check("it warns that the turn stops", ui.sees("working: its turn stops here"))
    time.sleep(1.2)
    ui.keys("y")
    j.check("y ends c in the middle of its turn", j.wait(lambda: not alive(pid_c), 30))
    calls = c.tool_calls("Bash")
    j.check("its command was cut off by the shutdown, not completed",
            calls and all(call["result"] is None or "Exit code 137" in call["result"]
                          for call in calls), [call["result"] for call in calls][-1:])
    j.check("b is still alive", alive(pid_b) and pid_of(b) == pid_b)
    ui.keys("Escape")

    # The process is replaced between X and y.
    j.require("b is selected", select(b))
    named = end_dialog(b)
    j.require("the window names b's process", named == pid_b, (named, pid_b))
    j.require("and is ended from outside", ours.send(ours.known(pid_b, j.workdir), signal.SIGTERM))
    j.require("b's process ends", j.wait(lambda: not alive(pid_b), 20))
    hooks = j.hook_settings()
    j.window(["claude", "--resume", b.session_id, "--model", j.model, "--name", b.name,
              "--permission-mode", "manual", "--setting-sources", "project,local",
              "--settings", hooks], name="b2")
    new = j.wait(lambda: (pid_of(b) not in (None, pid_b)) and pid_of(b), 90, 1)
    j.require("the same session now runs in another process", new, (pid_b, new))
    time.sleep(1.2)
    ui.keys("y")
    j.check("volee says it changed since it was asked and that nothing was done",
            ui.sees("it changed since you were asked", "nothing was done", timeout=15))
    time.sleep(3)
    j.check("the new process is not ended: the pid is read again at y",
            alive(new) and pid_of(b) == new)
    ui.keys("Escape")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("end-agent", run, sandbox="alpha", description=__doc__)
