"""A report that asks nothing is held, shown as held, and one command sends it.

The person chose that volee looks after good practice. They start a mission (haiku) whose
coordinator makes one tool call and ends its turn: `volee ls --json` then gives the right
numbers of its conversation, read live (the window Claude Code stated in a hook, the share of
it, a warm cache with its lifetime). A session started by hand, linked as a worker of the
mission, asks a question only the person answers: the report on it asks the coordinator
nothing, so volee does not wake it. `volee ls --json` says the report is held and why, the
coordinator's transcript has no report, and the Journal says the hold with how to undo it.
`volee report now <coordinator>` sends it: the coordinator is woken once with the question.
Proved by transcripts and `volee ls --json`, never by what an agent says.

    python3 journeys/quiet_reports.py
"""
import os

import common as C
import journey as J
from child_report import REPORT, report_of, turns_with
from common import listed, state


def run(j):
    sandbox = j.sandbox.path
    mission = j.prefix + "-qr"
    marks = os.path.join(j.workdir, "marks")
    os.makedirs(marks)
    j.config("agents = { poll_interval = 2 },\n  reports = { wake = true },\n"
             "  practice = \"look_after\",\n")
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", C.up(ui))

    objective = (
        "Launch no worker and release none. Run exactly this one Bash command: touch {marks}/start "
        "Then end your turn. Each time volee gives you a report, run exactly this one Bash "
        "command before anything else: touch {marks}/report-$(date +%s) and end your turn. "
        "Never answer a question in the person's place."
    ).format(marks=marks)
    launched = j.volee("launch", "mission", mission, objective, "--repo", sandbox,
                       "--model", "haiku", "--effort", "low",
                       "--worker-model", "haiku", "--worker-effort", "low")
    j.require("the person launches the mission: it starts in the background",
              launched.returncode == 0, (launched.stdout[:300], launched.stderr[:300]))
    found = j.wait(lambda: listed(j).get(mission), 240, 2)
    j.require("volee lists the coordinator", found, sorted(listed(j)))
    coordinator = J.Agent(j, mission, found["session_id"], None)
    j.ids.append(coordinator.session_id)
    j._write_allowed()
    j.require("the coordinator made its tool call", j.wait(
        lambda: os.path.exists(os.path.join(marks, "start")), 240, 2))
    j.require("the coordinator rests", j.wait(
        lambda: state(listed(j).get(mission)) in ("idle", "done"), 240, 2),
        state(listed(j).get(mission)))

    # ---- 1. the right numbers, read live ----------------------------------------------------
    def weighed():
        agent = listed(j).get(mission) or {}
        return agent if agent.get("context_window") and agent.get("cache") else None
    agent = j.wait(weighed, 60, 2) or listed(j).get(mission) or {}
    window = agent.get("context_window") or {}
    cache = agent.get("cache") or {}
    j.say("the coordinator's numbers: tokens {} percent {} window {} cache {}".format(
        agent.get("context_tokens"), agent.get("context_percent"), window, cache))
    j.check("a live hook stated the window of its conversation",
            (window.get("tokens") or 0) > 0 and window.get("source") in (
                "hook", "settings", "default"), window)
    j.check("its card has the share of that window, from its tokens",
            (agent.get("context_tokens") or 0) > 0
            and agent.get("context_percent") is not None, agent.get("context_percent"))
    j.check("its cache is warm after its turn, with a lifetime read in its transcript",
            cache.get("state") == "warm" and cache.get("lifetime_secs") in (300, 3600), cache)

    # ---- 2. a report that asks nothing is held ----------------------------------------------
    asker = j.agent("asker", "Use the AskUserQuestion tool to ask exactly one question, "
                             "'Which color?', with the two options red and blue. When it is "
                             "answered, reply with the answer in one word and stop.")
    link = lambda: j.volee("link", asker.session_id, "worker", "--mission", mission)
    j.require("the person links the session as a worker of the mission",
              j.wait(lambda: link().returncode == 0, 30, 2), listed(j).get(asker.name))

    def held():
        report = report_of(j, mission)
        return report if report.get("held") else None
    report = j.wait(held, 240, 2)
    j.require("volee ls says the report on the question is held", report, report_of(j, mission))
    j.check("held because it asks nothing, and still waiting",
            report.get("state") == "waiting"
            and report["held"].get("why") in ("grouped", "cold", "unknown"), report)
    j.wait(lambda: False, 45)
    j.check("the coordinator was not woken for it: its transcript has no report",
            not turns_with(coordinator, REPORT) and report_of(j, mission).get("held"),
            report_of(j, mission))
    C.show(ui, "Journal")
    j.check("the Journal says the hold", ui.sees("held:", timeout=30))
    j.check("and how to send it now", ui.sees("report now", timeout=10))
    ui.show("the Journal")

    # ---- 3. one command sends it ------------------------------------------------------------
    sent = j.volee("report", "now", mission)
    j.check("`volee report now` frees it", sent.returncode == 0 and "1 report" in sent.stdout,
            (sent.stdout[:200], sent.stderr[:300]))
    j.check("the coordinator is woken with the question", j.wait(
        lambda: turns_with(coordinator, REPORT) and turns_with(coordinator, "Which color?"),
        240, 2))
    delivered = j.wait(lambda: report_of(j, mission).get("state") == "delivered", 60, 2)
    j.check("volee ls says it was delivered, and holds nothing",
            bool(delivered) and not report_of(j, mission).get("held"), report_of(j, mission))
    again = j.volee("report", "now", mission)
    j.check("sent once: nothing is left to send", "No report" in again.stdout, again.stdout[:200])
    j.check("it left once: one report turn in the transcript",
            len(turns_with(coordinator, "Which color?")) == 1,
            len(turns_with(coordinator, "Which color?")))

    done = j.volee("answer", asker.name, "blue")
    j.check("the person answers the question", done.returncode == 0,
            (done.stdout[:200], done.stderr[:300]))
    j.check("the asker ends its turn once answered", j.wait(asker.resting, 180, 2))
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("quiet-reports", run, sandbox="gamma", description=__doc__)
