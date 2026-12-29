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

import common as C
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
    j.require("volee opens on both", C.up(ui) and ui.sees(lead_name, worker_name, timeout=60))
    C.to_list(ui)
    for name in (lead_name, worker_name):
        j.check("volee says of each that it is on its own", C.find(ui, name)
                and j.wait(lambda: C.panel(ui, "role").startswith("on its own"), 5), ui.screen())
    ui.keys("Escape")
    j.check("and has both under that heading", ui.sees("ON THEIR OWN") and ui.lacks("LEADS", timeout=1),
            ui.screen())
    by_name = j.wait(lambda: len(listed(j)) >= 2 and listed(j), 20) or {}
    j.check("volee ls says both are on their own",
            all(by_name.get(n, {}).get("place") == "own" for n in (lead_name, worker_name)),
            {n: {k: v for k, v in a.items() if k in ("place", "role", "parent", "mission")}
             for n, a in by_name.items()})
    j.check("q quits", C.quits(ui))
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
    j.require("volee opens on both again", C.up(ui) and ui.sees(lead_name, worker_name, timeout=60))
    C.to_list(ui)
    j.check("no session is on its own", ui.lacks("ON THEIR OWN") and ui.lacks("on its own"),
            ui.screen())
    said = {}
    for name in (lead_name, worker_name):
        C.find(ui, name)
        j.wait(lambda: C.about(ui) == name, 5)
        said[name] = (C.panel(ui, "role"), C.panel(ui, "mission"))
    ui.keys("Escape")
    j.check("volee gives the roles lead and worker, and the mission of the worker",
            said[lead_name][0].startswith("lead") and said[worker_name][0].startswith("worker")
            and said[worker_name][1].rstrip("…") and mission.startswith(said[worker_name][1].rstrip("…")), said)
    ui.show("with the registry")
    C.to_tree(ui)
    j.check("the tree shows the worker with its lead, and the rail has a lead", j.wait(
        lambda: all(any(name in line for line in C.view(ui)) for name in (lead_name, worker_name)), 15)
            and "LEADS" in ui.screen(), ui.screen())
    by_name = j.wait(lambda: len(listed(j)) >= 2 and listed(j), 20) or {}
    seen = by_name.get(worker_name, {})
    j.check("volee ls links the worker to the lead and to the mission",
            by_name.get(lead_name, {}).get("place") == "lead"
            and seen.get("place") == "worker" and seen.get("mission") == mission
            and seen.get("parent") == lead.session_id,
            json.dumps(by_name)[:400])
    j.check("q quits again", C.quits(ui))

    # ---- a registry that is not JSON links nobody ------------------------------
    j.stop_daemon()
    J.write_text(registry, "this is not json")
    j.require("the daemon starts again", j.start_daemon())
    ui = j.interface()
    j.check("a file that is not JSON links nobody: both are on their own again",
            C.up(ui) and ui.sees("ON THEIR OWN", lead_name, worker_name, timeout=60)
            and "LEADS" not in ui.screen(), ui.screen())
    j.check("q quits at the end", C.quits(ui))


if __name__ == "__main__":
    J.main("agent-registry", run, sandbox="beta", description=__doc__)
