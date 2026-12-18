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

import journey as J
from common import claude_line, listed, new_lead, new_mission, session_id, state


def run(j):
    sandbox = j.sandbox.path
    lead, mission, worker = j.prefix + "-boss", j.prefix + "-m", j.prefix + "-mw"
    done = os.path.join(sandbox, ".claude", "worktrees", worker, "trials", worker + ".txt")
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", ui.sees("1 Tree"))

    # ---- a lead to put the mission under -----------------------------------------
    new_lead(j, ui, lead, "")
    ui.keys("Enter")
    line = j.wait(lambda: claude_line(lead), 60)
    j.require("the lead's claude process runs", line)
    j.ids.append(session_id(line))
    j._write_allowed()
    j.check("volee says it started in a new tab", ui.sees("started in a new"))
    ui.keys("Escape")
    j.require("volee follows it as a lead",
              j.wait(lambda: listed(j).get(lead, {}).get("place") == "lead", 60))

    # ---- the mission, from the dialog ----------------------------------------------
    goal = ("Launch exactly one worker named {} in the repository {} and nothing else. "
            "Its task: create the file trials/{}.txt containing ok, then stop."
            ).format(worker, sandbox, worker)
    new_mission(j, ui, mission, goal, sandbox, under_steps=1)
    ui.show("the mission's dialog")
    j.check("the coordinator is haiku and its effort low",
            ui.sees("coordinator  ‹ haiku ›", "effort       ‹ low ›"))
    j.check("its workers are haiku and low",
            ui.sees("its workers  ‹ haiku ›", "their effort ‹ low ›"))
    j.check("it is under the lead", ui.sees("under        ‹ " + lead + " ›"))
    j.check("the dialog shows the command it will run",
            ui.sees("WILL RUN", "claude --name " + mission, "--model", "haiku"))
    ui.keys("Enter")

    j.check("volee says it started in a new tab", ui.sees("started in a new"))
    ui.keys("Escape")
    line = j.wait(lambda: claude_line(mission), 60)
    j.require("a claude process runs under the coordinator's name", line)
    j.ids.append(session_id(line))
    j._write_allowed()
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
    ui.keys("1")
    j.check("the Tree shows the three, the header counting them",
            ui.sees("leads 1", "missions 1", "workers 1")
            and ui.sees("TREE", lead, mission, worker, timeout=30))
    ui.show("lead > mission > worker")

    # ---- what the worker was started with ---------------------------------------------
    wline = j.wait(lambda: claude_line(worker), 120)
    j.require("a claude process runs under the worker's name", wline)
    j.check("the worker got the model and the effort the dialog chose for workers",
            "--model haiku" in wline and "--effort low" in wline, wline[:300])
    j.check("it works in a worktree of its own named after it",
            " -w " + worker + " " in wline and working["branch"] == "worktree-" + worker,
            working["branch"])
    j.check("the worker made its file in its worktree",
            j.wait(lambda: os.path.exists(done), 240, 2))
    j.check("which says ok", (J.read_text(done) or "").strip() == "ok")
    j.check("the daemon stored the worker's hook events",
            j.wait(lambda: len(j.events(working["session_id"])) > 0, 30))
    j.wait(lambda: all(state(listed(j).get(n)) == "idle" for n in (lead, mission, worker)),
           240, 2)
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("mission-dialog", run, sandbox="beta", description=__doc__)
