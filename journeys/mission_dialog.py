"""Mission from the dialog: a mission launched with `+`, under a lead, with haiku workers.

A lead (haiku) is started from `+`. A mission is then launched from the same dialog:
its name and goal, put under the lead, the repository box unticked and ticked again,
haiku and low for the coordinator and for its workers. What volee ran is read from the
process table (arguments of the coordinator and of its worker), from the brief it wrote, from `volee ls --json` (who works for
whom) and from the screen (the Tree), never from what an agent says.

    python3 journeys/mission_dialog.py
"""
import os
import re

import common as C
import journey as J
from common import REST, arguments, launch, listed, new_lead, new_mission, state


def run(j):
    sandbox = j.sandbox.path
    lead, mission, worker = j.prefix + "-boss", j.prefix + "-m", j.prefix + "-mw"
    done = os.path.join(sandbox, ".claude", "worktrees", mission, "trials", worker + ".txt")
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", C.up(ui))

    # ---- a lead to put the mission under -----------------------------------------
    new_lead(j, ui, lead, "")
    launch(j, ui, lead)
    j.require("volee follows it as a lead",
              j.wait(lambda: listed(j).get(lead, {}).get("place") == "lead", 60))

    # ---- the mission, from the dialog ----------------------------------------------
    goal = ("Never release a worker. Launch exactly one worker named {} in the repository {} and nothing else. "
            "Its task: create the file trials/{}.txt containing ok, then stop."
            ).format(worker, sandbox, worker)
    new_mission(j, ui, mission, goal, sandbox, under_steps=1)
    ui.show("the mission's dialog")
    j.check("the coordinator is haiku and its effort low",
            ui.sees("coordinator  ‹ haiku ›", "effort       ‹ low ›"))
    j.check("its workers are haiku and low",
            ui.sees("its agents   ‹ haiku ›", "their effort ‹ low ›"))
    j.check("it is under the lead", ui.sees("under        ‹ " + lead + " ›"))
    j.check("the dialog shows the command it will run",
            ui.sees("WILL RUN", "claude --bg --name " + mission, "haiku"))
    launch(j, ui, mission)
    line = arguments(j, mission)
    j.check("the coordinator is a plain session: no -w", " -w " not in line)
    j.check("with the model haiku and the effort low",
            "--model haiku" in line and "--effort low" in line, line[:300])
    j.check("with volee's hooks and no editing tools",
            "--settings" in line and "--disallowedTools=Edit,Write,NotebookEdit" in line,
            line[:400])
    found = re.search(r"--append-system-prompt-file (\S+)", line)
    brief = J.read_text(found.group(1).strip("'")) if found else None
    j.check("its brief gives its workers haiku and low, with this volee's commands",
            bool(brief) and "--mission " + mission + " --model haiku --effort low" in brief
            and j.binary in brief and sandbox in brief, (brief or "")[:300])

    # ---- it appears under its lead ---------------------------------------------------
    def tree():
        agents = listed(j)
        return agents if all(n in agents for n in (lead, mission, worker)) else None
    agents = j.wait(tree, 240, 2)
    j.require("volee lists the lead, the coordinator and the worker", agents,
              sorted(listed(j)))
    # Claude Code may list it a moment before volee knows who started it.
    agents = j.wait(lambda: listed(j).get(worker, {}).get("parent") and tree(), 15, 1) or agents
    boss, coordinator, working = agents[lead], agents[mission], agents[worker]
    j.ids.append(working["session_id"])
    j._write_allowed()
    j.check("the places are lead, mission and worker",
            (boss["place"], coordinator["place"], working["place"])
            == ("lead", "mission", "worker"),
            (boss["place"], coordinator["place"], working["place"]))
    j.check("the coordinator reports to the lead, the worker to the coordinator",
            coordinator["parent"] == boss["session_id"]
            and working["parent"] == coordinator["session_id"]
            and working["mission"] == mission and coordinator["mission"] == mission)
    j.require("the worker is selected", C.find(ui, worker), ui.screen())
    C.to_tree(ui)
    ui.keys("Escape")  # The filter on its name leaves nobody in the rail.
    j.check("the tree shows the three, one under the other", j.wait(lambda: all(
        any(name in line for line in C.view(ui)) for name in (lead, mission, worker)), 30), ui.screen())
    j.check("the rail has a lead and a mission", ui.sees("LEADS", "MISSIONS"), ui.screen())
    ui.show("lead > mission > worker")

    # ---- what the worker was started with ---------------------------------------------
    wline = arguments(j, worker)
    j.require("claude was called under the worker's name", wline)
    j.check("the worker got the model and the effort the dialog chose for workers",
            "--model haiku" in wline and "--effort low" in wline, wline[:300])
    j.check("it works in the worktree of the mission, on its branch",
            " -w " + mission + " " in wline and working["branch"] == "mission/" + mission,
            working["branch"])
    j.check("the worker made its file in its worktree",
            j.wait(lambda: os.path.exists(done), 240, 2))
    j.check("which says ok", (J.read_text(done) or "").strip() == "ok")
    j.check("the daemon stored the worker's hook events",
            j.wait(lambda: len(j.events(working["session_id"])) > 0, 30))
    j.wait(lambda: all(state(listed(j).get(n)) in REST for n in (lead, mission, worker)),
           240, 2)
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("mission-dialog", run, sandbox="beta", description=__doc__)
