"""Duplicates: a second worker on the same branch of the same repository, and a second
mission with the same name, are refused with a reason.

The docs say nothing about duplicates; this journey asserts the behaviour a person needs:
launching the same worker name in the same repository again (it would put two sessions in
one worktree on one branch), or the same mission name again, starts nothing and says why.
What was started is read from the process table, never from what an agent says.

    python3 journeys/duplicates.py
"""
import time

import journey as J
import nomux as N
from common import REST, launch, listed, new_mission, new_worker, state


def sessions(j, name):
    """The live sessions of this name, in Claude Code's own list."""
    return [s for s in j.claude_sessions(unfiltered=True) if s.get("name") == name and s.get("pid")]


def run(j):
    sandbox = j.sandbox.path
    worker, mission = j.prefix + "-dw", j.prefix + "-dm"
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", ui.sees("1 Tree"))

    # ---- a worker, then the same worker again --------------------------------------
    task = "Reply with the single word ok. Use no tool."
    new_worker(j, ui, sandbox, worker, task)
    launch(j, ui, worker)
    j.require("it rests", j.wait(lambda: state(listed(j).get(worker)) in REST, 90))

    new_worker(j, ui, sandbox, worker, task)
    ui.keys("Enter")
    time.sleep(10)
    ui.show("the same worker, launched again")
    screen = ui.screen()
    for found in sessions(j, worker):
        sid = found["sessionId"]
        if sid not in j.ids:
            j.ids.append(sid)
    j._write_allowed()
    j.check("the second launch started no second session in the same worktree",
            len(sessions(j, worker)) == 1, [s["sessionId"] for s in sessions(j, worker)])
    j.check("the screen says why it was refused",
            "already" in screen or "same" in screen or "exists" in screen
            or "taken" in screen, "no reason on the screen")
    j.check("and offers a free name that Tab takes", "Tab uses" in screen and "-2" in screen)
    j.check("the screen does not say it started", N.mode(ui) is None)
    ui.keys("Escape")
    ui.keys("Escape")

    # ---- a mission, then the same title again --------------------------------------
    goal = "Reply with the single word ok. Launch no worker and use no tool."
    new_mission(j, ui, mission, goal, sandbox, under_steps=0)
    launch(j, ui, mission)
    j.require("volee lists the mission",
              j.wait(lambda: listed(j).get(mission, {}).get("place") == "mission", 60))
    new_mission(j, ui, mission, goal, sandbox, under_steps=0)
    ui.keys("Enter")
    time.sleep(10)
    ui.show("the same mission, launched again")
    screen = ui.screen()
    for found in sessions(j, mission):
        sid = found["sessionId"]
        if sid not in j.ids:
            j.ids.append(sid)
    j._write_allowed()
    j.check("the second launch started no second coordinator for the same mission",
            len(sessions(j, mission)) == 1, [s["sessionId"] for s in sessions(j, mission)])
    j.check("the screen says why it was refused",
            "already" in screen or "same" in screen or "exists" in screen
            or "taken" in screen, "no reason on the screen")
    j.check("and offers a free name that Tab takes", "Tab uses" in screen and "-2" in screen)
    j.check("the screen does not say it started", N.mode(ui) is None)
    ui.keys("Escape")
    ui.keys("Escape")
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("duplicates", run, sandbox="beta", description=__doc__)
