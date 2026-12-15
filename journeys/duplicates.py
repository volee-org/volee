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
from common import claude_line, listed, new_mission, new_worker, processes, session_id, state


def sessions(name):
    return [p for p in processes("--name " + name) if "/claude " in p and "--session-id" in p]


def run(j):
    sandbox = j.sandbox.path
    worker, mission = j.prefix + "-dw", j.prefix + "-dm"
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", ui.sees("1 Tree"))

    # ---- a worker, then the same worker again --------------------------------------
    task = "Reply with the single word ok. Use no tool."
    new_worker(j, ui, sandbox, worker, task)
    ui.keys("Enter")
    j.check("the first launch is accepted", ui.sees("started in a new"))
    ui.keys("Escape")
    line = j.wait(lambda: claude_line(worker), 60)
    j.require("the first worker runs", line)
    j.ids.append(session_id(line))
    j._write_allowed()
    j.require("it rests", j.wait(lambda: state(listed(j).get(worker)) == "idle", 90))

    new_worker(j, ui, sandbox, worker, task)
    ui.keys("Enter")
    time.sleep(10)
    ui.show("the same worker, launched again")
    screen = ui.screen()
    for found in sessions(worker):
        sid = session_id(found)
        if sid not in j.ids:
            j.ids.append(sid)
    j._write_allowed()
    j.check("the second launch started no second session in the same worktree",
            len(sessions(worker)) == 1, [p[:120] for p in sessions(worker)])
    j.check("the screen says why it was refused",
            "already" in screen or "same" in screen or "exists" in screen
            or "taken" in screen, "no reason on the screen")
    j.check("and offers a free name that Tab takes", "Tab uses" in screen and "-2" in screen)
    j.check("the screen does not say it started", "started in a new" not in screen)
    ui.keys("Escape")
    ui.keys("Escape")

    # ---- a mission, then the same title again --------------------------------------
    goal = "Reply with the single word ok. Launch no worker and use no tool."
    new_mission(j, ui, mission, goal, sandbox, under_steps=0)
    ui.keys("Enter")
    j.check("the first mission is accepted", ui.sees("started in a new"))
    ui.keys("Escape")
    line = j.wait(lambda: claude_line(mission), 60)
    j.require("the coordinator runs", line)
    j.ids.append(session_id(line))
    j._write_allowed()
    j.require("volee lists the mission",
              j.wait(lambda: listed(j).get(mission, {}).get("place") == "mission", 60))
    new_mission(j, ui, mission, goal, sandbox, under_steps=0)
    ui.keys("Enter")
    time.sleep(10)
    ui.show("the same mission, launched again")
    screen = ui.screen()
    for found in sessions(mission):
        sid = session_id(found)
        if sid not in j.ids:
            j.ids.append(sid)
    j._write_allowed()
    j.check("the second launch started no second coordinator for the same mission",
            len(sessions(mission)) == 1, [p[:120] for p in sessions(mission)])
    j.check("the screen says why it was refused",
            "already" in screen or "same" in screen or "exists" in screen
            or "taken" in screen, "no reason on the screen")
    j.check("and offers a free name that Tab takes", "Tab uses" in screen and "-2" in screen)
    j.check("the screen does not say it started", "started in a new" not in screen)
    ui.keys("Escape")
    ui.keys("Escape")
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("duplicates", run, sandbox="beta", description=__doc__)
