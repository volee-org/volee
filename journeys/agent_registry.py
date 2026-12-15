"""Agent registry: sessions started by hand take their place from a file another tool wrote.

Two plain Claude Code sessions are started outside volee. Without
`VOLEE_AGENT_REGISTRY` they are on their own. With it pointing to a JSON file the
journey writes, one is a lead and the other its worker, in a mission it names.
What is shown is checked on the screen and in `volee ls --json`; the sessions are
real (haiku), and nothing is asked of them.

    python3 journeys/agent_registry.py
"""
import json
import os

import journey as J


def listed(j):
    """`volee ls --json` as a dictionary by session name."""
    try:
        return {a.get("name"): a for a in json.loads(j.volee("ls", "--json").stdout or "[]")}
    except json.JSONDecodeError:
        return {}


def run(j):
    lead_name, worker_name = j.prefix + "-lead", j.prefix + "-worker"
    mission = j.prefix + "-checkout"
    j.require("the journey's daemon starts", j.start_daemon())
    lead, worker = j.agent("lead"), j.agent("worker")

    # ---- the variable is unset: nobody works for anybody -----------------------
    j.check("the variable is empty in this run", not j.env.get("VOLEE_AGENT_REGISTRY"))
    ui = j.interface()
    j.require("the header counts two sessions on their own", ui.sees("on their own 2"))
    ui.keys("2")
    j.check("the All view lists both with the role `on its own`",
            ui.sees(lead_name, worker_name) and ui.screen().count("on its own") >= 2)
    by_name = j.wait(lambda: len(listed(j)) >= 2 and listed(j), 20) or {}
    j.check("volee ls says both are on their own",
            all(by_name.get(n, {}).get("place") == "own" for n in (lead_name, worker_name)),
            {n: {k: v for k, v in a.items() if k in ("place", "role", "parent", "mission")}
             for n, a in by_name.items()})
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))
    j.stop_daemon()

    # ---- the variable names a file: a lead and its worker ----------------------
    registry = os.path.join(j.workdir, "registry.json")
    J.write_text(registry, json.dumps({
        "leads": {"pane-lead": {"claude_session": lead.session_id}},
        "missions": {"m": {"name": mission, "objective": "Sell things",
                           "lead_block": "pane-lead"}},
        "workers": {"pane-worker": {"claude_session": worker.session_id, "mission": mission,
                                    "lead_block": "pane-lead"}},
    }))
    j.env["VOLEE_AGENT_REGISTRY"] = registry
    j._write_wrapper()
    j.require("the daemon starts with the variable", j.start_daemon())
    ui = j.interface()
    j.require("the header now counts a lead and a worker", ui.sees("leads 1", "workers 1"))
    j.check("and no session on their own", ui.lacks("on their own"))
    ui.keys("2")
    screen = ui.screen()
    rows = {}
    for line in screen.splitlines():
        words = line.split("┃")[1].replace("▸", " ").split() if "┃" in line else []
        for name in (lead_name, worker_name):
            if name in words:
                rows[name] = words[words.index(name) + 1]
    j.check("the All view gives the roles lead and worker, and the mission of the worker",
            ui.sees(lead_name, worker_name) and rows.get(lead_name) == "lead"
            and rows.get(worker_name) == "worker" and mission in screen, rows)
    ui.show("with the registry")
    ui.keys("1")
    j.check("the Tree shows the worker's card under the lead",
            ui.sees(worker_name, "LEADS"))
    by_name = j.wait(lambda: len(listed(j)) >= 2 and listed(j), 20) or {}
    seen = by_name.get(worker_name, {})
    j.check("volee ls links the worker to the lead and to the mission",
            by_name.get(lead_name, {}).get("place") == "lead"
            and seen.get("place") == "worker" and seen.get("mission") == mission
            and seen.get("parent") == lead.session_id,
            json.dumps(by_name)[:400])
    ui.keys("q")

    # ---- a registry that is not JSON links nobody ------------------------------
    j.stop_daemon()
    J.write_text(registry, "this is not json")
    j.require("the daemon starts again", j.start_daemon())
    ui = j.interface()
    j.check("a file that is not JSON links nobody: both are on their own again",
            ui.sees("on their own 2"))
    ui.keys("q")


if __name__ == "__main__":
    J.main("agent-registry", run, sandbox="beta", description=__doc__)
