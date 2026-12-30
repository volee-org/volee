"""The machine agents share: the count is shown, and only the next action of a mission waits.

"volee proposes" for everything, and `share_machine` set to "volee looks after it" by its
name (ADR 0079, 5.16). The person launches one worker (haiku), whose first action is done.
Two other agents then each run the whole tests of a project, a command that lasts: from two,
the top line says `at least 2 whole test runs at once`, and their commands are neither delayed
nor stopped. The person asks the mission for one more action: it stays a next action, the top
line says that it is held, why and until when, and the Journal says it. `U` lets it go, and the
same agent does it. A third action waits in turn, and goes on by itself when the runs end.
Proved by the transcripts (what reached the agent, and when), `volee mission show --json` and
the Journal in the database, never by what an agent says.

    python3 journeys/practice_share.py
"""
import os
import sqlite3
import time

import common as C
import journey as J
from common import REST, card, listed, state

# A whole run that lasts, under the longest a Bash call may take when asked.
LASTS = 330
RUN = ("Run exactly this, alone in one Bash call, in the foreground, with a timeout of 590000 "
       "milliseconds: `make test`. Wait for its end, whatever time it takes. Then reply with the "
       "single word: ran. Do nothing else.")


def task(name, line):
    return ("Create the file trials/{n}.txt if it is not there, add the line `{l}` at its end, and "
            "commit only that file with the message `feat: {l}`. Nothing else, and propose no next "
            "step.").format(n=name, l=line)


def steps(j, mission):
    """The state of each action somebody asked for: a step the agent proposes all the same
    is not one, and holds nothing."""
    return [a["state"] for a in card(j, mission).get("actions", []) if a["origin"] == "asked"]


def run(j):
    git, sandbox = j.sandbox.git, j.sandbox.path
    makefile = os.path.join(sandbox, "Makefile")
    J.write_text(makefile, "test:\n\t@sleep {}\n\t@echo all the tests passed\n".format(LASTS))
    try:
        played(j, git, sandbox)
    finally:
        # The sandbox is given back as it was found.
        os.remove(makefile)


def played(j, git, sandbox):
    j.config('  agents = { poll_interval = 2 },\n'
             '  practice = { position = "propose", apart = { share_machine = "look_after" } },\n')
    j.require("the journey's daemon starts", j.start_daemon())
    name = j.prefix + "-w"

    def journal(like):
        store = sqlite3.connect("file:" + os.path.join(j.state_dir, "volee.db") + "?mode=ro",
                                uri=True, timeout=5)
        try:
            return [m for (m,) in store.execute(
                "SELECT message FROM journal WHERE branch = ? AND message LIKE ? ORDER BY id",
                (name, "%" + like + "%"))]
        finally:
            store.close()

    def rests():
        return j.wait(lambda: state(listed(j).get(name)) in REST, 240, 1)

    # ---- one worker, its first action done -----------------------------------------------
    done = j.volee("launch", "worker", sandbox, name, task(name, "one"),
                   "--model", "haiku", "--effort", "low")
    j.require("the person launches a worker", done.returncode == 0, done.stdout + done.stderr)
    found = j.wait(lambda: listed(j).get(name), 90, 1)
    j.require("volee lists it", found, sorted(listed(j)))
    j.ids.append(found["session_id"])
    j._write_allowed()
    worker = J.Agent(j, name, found["session_id"], None)
    j.require("its first action is done", j.wait(lambda: steps(j, name) == ["done"], 300, 2),
              card(j, name))
    j.require("and it rests", rests(), listed(j).get(name))
    ui = j.interface()
    j.require("the Tree is up", C.up(ui))
    j.check("one agent alone: the top line says nothing of runs",
            "whole test runs" not in ui.screen(), ui.screen()[:400])

    # ---- two whole runs at once ----------------------------------------------------------
    began = time.time()
    runners = [j.agent(label, RUN, mode="acceptEdits", extra=["--allowedTools", "Bash"])
               for label in ("r1", "r2")]

    def running(agent):
        calls = [c for c in agent.tool_calls("Bash") if "make test" in str(c["input"])]
        return bool(calls) and calls[-1]["result"] is None

    j.require("both run the whole tests", j.wait(lambda: all(map(running, runners)), 120, 1),
              [a.tool_calls("Bash") for a in runners])
    j.check("the top line counts them, as a floor",
            ui.sees("at least 2 whole test runs at once", timeout=40), ui.screen()[:500])
    ui.show("two whole runs at once")
    j.check("nothing is held while nothing is asked", "next action held" not in ui.screen(),
            ui.screen()[:500])

    # ---- the next action waits, and U lets it go -----------------------------------------
    before = len(worker.prompts())
    asked = j.volee("mission", "ask", name, task(name, "two"))
    j.require("the person asks for one more action", asked.returncode == 0,
              asked.stdout + asked.stderr)
    j.check("the top line says that it is held, until when, and the key",
            ui.sees(name + ": next action held", "more at most", "U lets it go", timeout=60),
            ui.screen()[:600])
    ui.show("the next action held")
    said = journal("waits: at least 2 whole test runs at once")
    j.check("the Journal says why, the bound and that no command is touched",
            said and "15 min at most" in said[-1] and "No command is delayed or stopped" in said[-1],
            said)
    j.say("Journal: {}".format(said))
    time.sleep(15)
    j.check("it is still a next action, and nothing reached the agent",
            steps(j, name) == ["done", "next"] and len(worker.prompts()) == before
            and state(listed(j).get(name)) in REST, (card(j, name), worker.prompts()))
    j.check("it is neither stuck nor failed nor missed",
            not any(a.get("missed") or a.get("stuck") for a in card(j, name)["actions"]),
            card(j, name))
    j.require("the mission is selected", C.find(ui, name), ui.screen())
    ui.keys("Escape")
    C.to_tree(ui)
    j.check("its panel says it in full",
            ui.sees("Its next action (#", "whole test", "It goes on when one ends",
                    timeout=20), ui.screen())
    ui.show("the panel of the held mission")
    j.check("the runs still go on", all(map(running, runners)))
    ui.keys("U")
    j.require("U: the same agent gets it", j.wait(
        lambda: len(worker.prompts()) == before + 1, 60, 1), (worker.prompts(), ui.screen()))
    j.check("the Journal says who let it go", journal("you let it go"), journal("goes on"))
    j.require("and does it", j.wait(lambda: steps(j, name) == ["done", "done"], 300, 2),
              card(j, name))
    j.require("it rests again", rests(), listed(j).get(name))

    # ---- a third one goes on by itself when the runs end ---------------------------------
    j.require("the runs still go on, for the third action", all(map(running, runners)),
              time.time() - began)
    before = len(worker.prompts())
    asked = j.volee("mission", "ask", name, task(name, "three"))
    j.require("the person asks for a third action", asked.returncode == 0,
              asked.stdout + asked.stderr)
    j.check("it is held too", ui.sees(name + ": next action held", timeout=60), ui.screen()[:600])
    time.sleep(10)
    j.check("and nothing reached the agent", len(worker.prompts()) == before, worker.prompts())
    j.require("the runs end by themselves", j.wait(
        lambda: not any(map(running, runners)), LASTS + 60, 2),
        [a.tool_calls("Bash")[-1:] for a in runners])
    for agent in runners:
        call = [c for c in agent.tool_calls("Bash") if "make test" in str(c["input"])][-1]
        j.check(agent.name + ": its command ran to its end, untouched",
                not call["error"] and "all the tests passed" in str(call["result"]), call)
    lasted = time.time() - began
    j.check("in the time it takes alone, not delayed", lasted < LASTS + 150, lasted)
    j.require("the third action goes on by itself", j.wait(
        lambda: len(worker.prompts()) == before + 1, 150, 2), (worker.prompts(), ui.screen()))
    # The keeper gives the action at once; the line is written by the next look of the
    # daemon, a minute later at most when the screen does not change: waited for.
    j.check("the Journal says why", j.wait(lambda: journal("a whole test run ended"), 150, 2),
            journal("goes on"))
    j.say("Journal: {}".format(journal("goes on")))
    j.check("the top line no longer says anything of it",
            j.wait(lambda: "next action held" not in ui.screen()
                   and "whole test runs" not in ui.screen(), 40, 1), ui.screen()[:500])
    j.require("and it is done", j.wait(
        lambda: steps(j, name) == ["done", "done", "done"], 300, 2), card(j, name))
    where = os.path.join(sandbox, ".claude", "worktrees", name)
    text = git("-C", where, "show", "HEAD:trials/{}.txt".format(name)).stdout
    j.check("the three lines are there", text.split() == ["one", "two", "three"], text)
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("practice-share", run, sandbox="beta", description=__doc__)
