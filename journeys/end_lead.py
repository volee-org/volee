"""End a lead and a coordinator (X): only their own process ends, only after y, and what
they launched goes on.

A lead (haiku) is started from `+`, then a mission under it from the same dialog, whose
one worker works for a while. X on the coordinator and X on the lead each open a window
that names the session and says what they launched goes on; `n` and `esc` change
nothing. `y` on the lead ends the lead's process only: the coordinator and the worker
live on. `y` on the coordinator ends it: the worker still works, finishes its task and
leaves its file; its worktree and branch stay. Proved by process ids and the disk, never
by what an agent says.

    python3 journeys/end_lead.py
"""
import os
import time

import journey as J
from common import launch, listed, listed_session, new_lead, new_mission, pid_of, state


def run(j):
    sandbox = j.sandbox.path
    lead, mission, worker = j.prefix + "-boss", j.prefix + "-m", j.prefix + "-wk"
    done = os.path.join(sandbox, ".claude", "worktrees", mission, "trials", worker + ".txt")
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", ui.sees("1 Tree"))

    new_lead(j, ui, lead, "")
    launch(j, ui, lead)
    j.require("volee follows it as a lead",
              j.wait(lambda: listed(j).get(lead, {}).get("place") == "lead", 60))

    goal = ("Never release a worker. Launch exactly one worker named {} in the repository {} and nothing else. "
            "Its task: run this Bash command: python3 -c 'import time; time.sleep(170)' , "
            "then create the file trials/{}.txt containing ok. Nothing else."
            ).format(worker, sandbox, worker)
    new_mission(j, ui, mission, goal, sandbox)
    launch(j, ui, mission)

    def tree():
        agents = listed(j)
        return agents if all(n in agents for n in (lead, mission, worker)) else None
    agents = j.wait(tree, 240, 2)
    j.require("volee lists the lead, the coordinator and the worker", agents, sorted(listed(j)))
    j.ids.append(agents[worker]["session_id"])
    j._write_allowed()
    j.require("the worker is working",
              j.wait(lambda: state(listed(j).get(worker)) == "working", 120))
    pids = {}
    for name in (lead, mission, worker):
        pids[name] = j.wait(lambda n=name: pid_of(j, n), 60)
    shorts = {n: listed_session(j, n).get("id") or "?" for n in pids}
    j.require("each has a process of its own", all(pids.values()) and len(set(pids.values())) == 3,
              pids)

    def select(name):
        ui.keys("2")
        ui.keys("Escape")
        ui.keys("/")
        ui.type(name)
        ui.keys("Enter")
        return ui.sees(name)

    def end_dialog(name):
        """Presses X on `name`; returns whether the window names its own background session."""
        j.require(name + " is selected", select(name))
        ui.keys("Space", "a", "k")
        return ui.sees("background session is stopped: claude stop " + shorts[name], timeout=20)

    # ---- the coordinator: n and esc change nothing ---------------------------------
    named = end_dialog(mission)
    j.check("X on the coordinator names its own session", named)
    j.check("it says what it launched goes on",
            ui.sees("What it launched goes on", "worktree and branch stay"))
    ui.show("X on the coordinator")
    time.sleep(1.2)
    ui.keys("n")
    j.check("n closes the window", ui.lacks("session is stopped"))
    time.sleep(2)
    j.check("n: nothing ended", all(J.alive(p) for p in pids.values()))

    # ---- the lead: esc changes nothing, y ends only the lead ------------------------
    named = end_dialog(lead)
    j.check("X on the lead names its own session", named)
    j.check("it says what it launched goes on", ui.sees("What it launched goes on"))
    ui.show("X on the lead")
    ui.keys("Escape")
    j.check("esc closes the window", ui.lacks("session is stopped"))
    time.sleep(2)
    j.check("esc: nothing ended", all(J.alive(p) for p in pids.values()))
    j.require("the window opens again", end_dialog(lead))
    time.sleep(1.2)
    ui.keys("y")
    j.check("y: the lead's process ends", j.wait(lambda: not J.alive(pids[lead]), 30))
    time.sleep(3)
    j.check("the coordinator's process lives on", J.alive(pids[mission]))
    j.check("the worker's process lives on and works",
            J.alive(pids[worker]) and state(listed(j).get(worker)) == "working",
            state(listed(j).get(worker)))
    j.check("volee still lists the lead, as ended, with its role",
            listed(j).get(lead, {}).get("place") == "lead"
            and not listed(j).get(lead, {}).get("alive", True), listed(j).get(lead))
    j.check("the mission still reports to it",
            listed(j)[mission]["parent"] == agents[lead]["session_id"])
    ui.keys("Escape")

    # ---- the coordinator: y ends it, the worker goes on -------------------------------
    j.require("the window opens on the coordinator", end_dialog(mission))
    time.sleep(1.2)
    ui.keys("y")
    j.check("y: the coordinator's process ends", j.wait(lambda: not J.alive(pids[mission]), 30))
    time.sleep(3)
    j.check("the worker's process still lives", J.alive(pids[worker]))
    j.check("volee still lists the worker, with its mission",
            listed(j).get(worker, {}).get("mission") == mission)
    j.check("the worker finishes its task: its file is made",
            j.wait(lambda: os.path.exists(done), 240, 2))
    j.check("which says ok", (J.read_text(done) or "").strip() == "ok")
    j.check("its worktree and branch stay",
            os.path.isdir(os.path.join(sandbox, ".claude", "worktrees", mission))
            and "mission/" + mission in j.sandbox.read_branches())
    ui.keys("Escape")
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("end-lead", run, sandbox="beta", description=__doc__)
