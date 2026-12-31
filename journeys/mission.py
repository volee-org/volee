"""Mission: a lead starts a mission, the Tree shows it, and only the person closes it.

A lead (haiku) is started from `+` and told to run one `volee launch mission`. Its
coordinator starts one worker in the sandbox, whose task takes a minute. While the
worker works, `x` on the mission is refused with the reason; once every agent rests
it is accepted, the mission leaves the rail and History has it. Ended agents stay
listed as ended while the mission is open. Everything is proved from `volee ls`,
`volee mission ls --all`, the disk and the screen, never from what an agent says.

    python3 journeys/mission.py
"""
import json
import os
import time

import common as C
import journey as J
from common import REST, launch, listed, new_lead, rest_for_good, say_done, state


def rail(ui):
    """The text of the rail, the left column of the screen down to the end of its frame: the
    card under it is of the agent under the cursor, and may quote a question that names anything."""
    lines = [line[:34] for line in ui.screen().splitlines()]
    end = next((at for at, line in enumerate(lines) if line.startswith("╰")), len(lines) - 1)
    return "\n".join(lines[:end + 1])


def run(j):
    sandbox = j.sandbox.path
    lead, mission, worker = j.prefix + "-boss", j.prefix + "-m", j.prefix + "-mw"
    done = os.path.join(sandbox, ".claude", "worktrees", mission, "trials", worker + ".txt")
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", C.up(ui))

    task = ('Run exactly this one shell command, then stop and do nothing else: {} launch mission '
            '{} "Never release a worker. Launch exactly one worker named {} in the repository {} with this task: run '
            'this Bash command: python3 -c \'import time; time.sleep(100)\' , then create the file trials/{}.txt containing ok, run git add trials/{}.txt and git commit -m \'feat: add ok\'. Nothing else." '
            '--repo {} --model haiku --effort low --worker-model haiku --worker-effort low'
            ).format(j.binary, mission, worker, sandbox, worker, worker, sandbox)
    new_lead(j, ui, lead, task)
    launch(j, ui, lead)

    # ---- the mission appears: lead > mission > worker -------------------------
    def tree():
        agents = listed(j)
        return agents if all(n in agents for n in (lead, mission, worker)) else None
    agents = j.wait(tree, 240, 2)
    j.require("volee lists the lead, the coordinator and the worker", agents,
              (sorted(listed(j)), [e for e in j.events() if "PostToolUseFailure" in str(e)]))
    boss, coordinator, working = agents[lead], agents[mission], agents[worker]
    j.check("the places are lead, mission and worker",
            (boss["place"], coordinator["place"], working["place"]) == ("lead", "mission", "worker"),
            (boss["place"], coordinator["place"], working["place"]))
    j.check("the coordinator reports to the lead, the worker to the coordinator",
            coordinator["parent"] == boss["session_id"]
            and working["parent"] == coordinator["session_id"]
            and working["mission"] == mission and coordinator["mission"] == mission)
    for name in (mission, worker):
        j.ids.append(agents[name]["session_id"])
    j._write_allowed()
    j.check("the worker works on the branch of the mission",
            j.wait(lambda: (listed(j).get(worker) or {}).get("branch") == "mission/" + mission, 60),
            listed(j).get(worker))
    j.require("the worker is selected", C.find(ui, worker), ui.screen())
    C.to_tree(ui)
    ui.keys("Escape")  # The filter on its name leaves nobody in the rail.
    j.check("the tree shows the three, one under the other", j.wait(lambda: all(
        any(name in line for line in C.view(ui)) for name in (lead, mission, worker)), 30), ui.screen())
    j.check("the rail has a lead and a mission", ui.sees("LEADS", "MISSIONS"), ui.screen())
    ui.show("lead > mission > worker")

    # ---- x is refused while the worker works ----------------------------------
    j.require("the worker is working",
              j.wait(lambda: state(listed(j).get(worker)) == "working", 120))
    ui.keys("Space", "a", "c")
    j.check("x is refused with the reason: the worker is working",
            ui.sees("Not closed, nothing changed", worker + " is working"))
    ui.show("x refused")
    ui.keys("Escape")
    j.check("the mission is still open",
            mission in (j.volee("mission", "ls").stdout))

    # ---- all rest: the worker made its file ------------------------------------
    j.check("the worker made its file in its worktree", j.wait(lambda: os.path.exists(done), 200, 2))

    def resting():
        by = listed(j)
        return all(state(by.get(n)) in REST for n in (lead, mission, worker))
    finished = time.time()
    j.require("the three agents rest", j.wait(resting, 240, 2),
              {n: state(a) for n, a in listed(j).items()})
    # The coordinator finishes its turn and rests; it does not stay "working" by polling.
    j.say("the coordinator rested {:.0f} s after the worker's file was seen".format(time.time() - finished))
    boss_agent = J.Agent(j, mission, agents[mission]["session_id"], None)
    calls = [c for c in boss_agent.tool_calls("Bash")
             if " launch " not in c["input"].get("command", "")]  # the worker's task is in it
    polls = [c for c in calls if " ls" in c["input"].get("command", "")
             and "volee" in c["input"].get("command", "")]
    sleeps = [c for c in calls if "sleep" in c["input"].get("command", "")]
    j.check("the coordinator's transcript has no loop: at most 3 `volee ls`, no sleep",
            len(polls) <= 3 and not sleeps,
            [c["input"].get("command", "")[:80] for c in polls + sleeps])
    j.check("and it is idle, listed as such, a while after the worker finished",
            state(listed(j).get(mission)) in REST)

    # ---- the person merges the finished work of the mission, shown on its coordinator ----
    branch = "mission/" + mission
    git = j.sandbox.git
    j.require("the worker committed on its branch", j.wait(
        lambda: git("rev-list", "--count", "main.." + branch).stdout.strip() == "1", 60, 2),
        git("log", "--oneline", "-3", branch).stdout)
    tip = git("rev-parse", branch).stdout.strip()
    # The last report wakes the coordinator: its work is read once that turn ended too.
    rest_for_good(j, "the coordinator rests", [mission], [worker])
    say_done(j, mission)
    ui.keys("Escape")
    j.require("the mission is selected", C.find(ui, mission), ui.screen())
    time.sleep(2)
    ui.keys("o")
    j.require("o opens the finished work of the mission on its coordinator", ui.sees("SUMMARY", "feat: add ok", timeout=60))
    ui.keys("m")
    j.require("m asks for a confirmation", ui.sees("merge " + branch + " into main?"))
    time.sleep(1)
    ui.keys("y")
    j.check("its finished work reads merged", ui.sees("merged · " + mission, timeout=90))
    j.check("git says the tip of the mission is in main",
            git("merge-base", "--is-ancestor", tip, "main").returncode == 0)
    j.check("the coordinator was not asked for a report: it is still idle",
            state(listed(j).get(mission)) in REST)
    ui.show("merged from the screen")
    # The window, then the work.
    ui.keys("Escape", "Escape")
    C.to_list(ui)
    j.check("the list reads merged into main", ui.sees("merged → main", timeout=20))

    # ---- a worker that delivered everything ends: it leaves the list -----------
    j.require("the worker is selected again", C.find(ui, worker), ui.screen())
    time.sleep(1)
    ui.keys("Space", "a", "k")
    j.check("X asks before it ends the worker", ui.sees("end " + worker + "?", "y yes"))
    time.sleep(1)  # A decision key is ignored for half a second after a window opens.
    ui.keys("y")
    j.check("the worker's session ends, and it leaves the list: it left nothing to deliver",
            j.wait(lambda: worker not in listed(j), 60), listed(j).get(worker))
    j.check("the worktree of the mission stays", os.path.isdir(os.path.dirname(os.path.dirname(done))))
    j.check("the mission is still open", mission in j.volee("mission", "ls").stdout)
    ui.keys("Escape")
    j.require("the mission is selected again", C.find(ui, mission), ui.screen())
    ui.show("the worker ended")

    # ---- x is accepted when nothing works --------------------------------------
    # volee tells the coordinator that its worker ended, which wakes it for a moment.
    rest_for_good(j, "the coordinator rests again", [mission], [])
    ui.keys("Escape")
    ui.keys("Space", "a", "c")
    j.check("x opens the close window", ui.sees("close mission " + mission))
    j.check("the window says what closing does, once the machine was looked at",
            ui.sees("The mission is marked closed", timeout=20))
    ui.show("close window")
    time.sleep(1)  # Closing removes things: Enter waits for half a second after the window says what.
    ui.keys("Enter")
    # What the close did is said when it is over: how long that took is in the output of each run.
    C.clock(ui, "the yes to the close of the mission")
    j.check("the mission is closed: `volee mission ls` no longer lists it",
            j.wait(lambda: mission not in j.volee("mission", "ls").stdout, 20))
    every = j.volee("mission", "ls", "--all")
    j.check("`volee mission ls --all` lists it, closed",
            mission in every.stdout and "CLOSED" in every.stdout, every.stdout[:300])
    data = json.loads(j.volee("mission", "ls", "--all", "--json").stdout or "[]")
    j.check("and so does its JSON", any(m.get("name") == mission and m.get("closed_on")
                                        for m in data), data)
    # Since 0.21.0 closing stops the mission's agents that are not at work: its idle coordinator
    # ends (and leaves the list a minute later), so `volee ls` no longer shows it at work.
    j.check("closing stopped the idle coordinator: it is gone or ended",
            j.wait(lambda: not listed(j).get(mission, {}).get("alive", False), 60),
            j.volee("ls").stdout[:400])
    ui.keys("Escape", "Escape")
    C.to_tree(ui)
    day = time.strftime("%Y-%m-%d")
    j.check("the rail has nothing of the closed mission",
            ui.lacks("closed (1)") and mission not in rail(ui), rail(ui))
    ui.show("closed")
    ui.keys("H")
    j.check("History has it: its name and the day it closed",
            j.wait(lambda: any(day in line and mission in line for line in ui.screen().splitlines()),
                   20), ui.screen())
    ui.show("history")
    ui.keys("Enter")
    j.check("enter opens its whole result", ui.sees(mission + ", closed " + day, timeout=20), ui.screen())
    ui.keys("Escape", "Escape")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("mission", run, sandbox="beta", description=__doc__)
