"""The levels of the Tree, by keyboard: the whole tree on lines, cards, one mission larger.

Seven real Claude Code sessions run in the sandbox: a lead, the coordinator of a mission and
its five workers (roles given with `volee link`), more than a terminal of 145 columns shows
as cards. volee shows the overview by itself; `+` shows the cards, and that choice is still
there after a restart; `0` gives it back. One worker runs five subagents: the overview
counts those that run, and its zoom, under its mission, lists only what still runs. The zoom of
the mission shows its five workers. Nothing goes sideways. Proved by the screen, the transcript and `view.json`.

    python3 journeys/tree_zoom.py
"""
import json
import os
import re
import time

import common as C
import journey as J
from all_tree import team

TASK = ("In one single message, call the Agent tool five times (subagent_type Explore, "
        "description exactly 'probe 1' to 'probe 5'), each with the prompt 'Reply ok. Use no "
        "tool.'. When all are done, reply ok.")


def view(ui):
    """What the frame of the tree holds, without the rail and the panel."""
    return "\n".join(C.view(ui))


# The keys on the lower edge of the tree say what it shows: `+ cards` on the overview,
# `- overview` on the cards, `esc back` around one agent.
OVERVIEW, CARDS, ZOOM = "+ cards", "- overview", "esc back"


def row_of(ui, agent):
    """The line of the view that names `agent`."""
    return next((at for at, line in enumerate(view(ui).splitlines()) if agent.name in line), -1)


def launches(agent):
    """How many subagents the transcript of `agent` says it launched."""
    return len(agent.tool_calls("Agent"))


def first_size(j, ui):
    j.tmux("resize-window", "-t", ui.window, "-x", "145", "-y", "45")


def opens(j):
    """volee, in 145 columns: a new window has the size of those of the agents."""
    ui = j.interface()
    first_size(j, ui)
    return ui


def run(j):
    j.require("the journey's daemon starts", j.start_daemon())
    people = team(j, ("one", "two", "three", "four", "five"))
    coord, one = people["coord"], people["one"]
    kept = os.path.join(j.state_dir, "view.json")
    probes = ["probe {}".format(n) for n in range(1, 6)]

    def detail():
        try:
            return json.loads(J.read_text(kept) or "{}").get("detail")
        except json.JSONDecodeError:
            return None

    def pick(agent):
        ui.keys("/")
        ui.type(agent.name)
        ui.keys("Enter", "Escape", "Escape")

    # ---- what does not fit --------------------------------------------------------------
    ui = opens(j)
    j.require("the seven do not fit as cards: volee shows the overview by itself",
              ui.sees(OVERVIEW, *[a.name for a in people.values()], timeout=60),
              ui.screen())
    ui.show("the overview")
    j.check("it is a tree: the coordinator under the lead, a worker under it",
            any("└─ " in line or "├─ " in line for line in ui.screen().splitlines()
                if one.name in line) and row_of(ui, people["boss"]) < row_of(ui, coord) < row_of(ui, one),
            ui.screen())
    why = "7 agents, too wide as cards here: + shows the cards"
    j.check("its first line says why, and the key", ui.sees(why, timeout=5), ui.screen())
    for cols, rows in ((80, 24), (100, 30), (190, 50)):
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        time.sleep(1)
        ui.show("the Tree, {}x{}".format(cols, rows))
        screen = ui.screen()
        if OVERVIEW in screen:
            j.check("it says why at {}x{} too".format(cols, rows), "too tall" in screen or "too wide" in screen, screen)
    first_size(j, ui)
    j.require("back at the first size", ui.sees(why, timeout=10), ui.screen())
    j.check("nothing is kept: volee chose", detail() is None, detail())
    time.sleep(1)  # A level key waits half a second after volee chose the level.
    ui.keys("+")
    j.check("+ shows the cards", ui.sees(CARDS, timeout=5), ui.screen())
    j.check("the line is gone", "too wide" not in ui.screen(), ui.screen())
    ui.show("the cards")
    j.check("the choice is written", j.wait(lambda: detail() == "cards", 5), detail())
    j.require("volee quits", C.quits(ui), ui.screen()[-600:])
    ui = opens(j)
    j.require("volee opens again", C.up(ui, timeout=30) and ui.sees(CARDS), ui.screen())
    j.check("on the cards, as chosen", OVERVIEW not in ui.screen())
    ui.keys("0")
    j.check("0 lets volee choose: the overview is back", ui.sees(OVERVIEW, why, timeout=5))

    # ---- one worker, whole --------------------------------------------------------------
    one.pane.type(TASK)
    one.pane.keys("Enter")
    j.check("the overview counts what runs, beside the worker", j.wait(
        lambda: any(one.name in line and "▷" in line for line in ui.screen().splitlines()), 90, 0.2),
        ui.screen())
    ui.show("the overview, with what runs")
    launched = j.wait(lambda: all(p in json.dumps(one.transcript()) for p in probes), 120, 2)
    j.require("the worker ran the five (its transcript)", launched)
    ui.keys("+")
    pick(one)
    ui.keys("+")
    j.require("+ on the worker shows it larger", ui.sees(ZOOM, timeout=10) and one.name in view(ui), ui.screen())
    # The card quotes the worker, which may say « probe 3 » or « done »: look for what
    # volee draws of a subagent, its mark, and the count it had before.
    j.check("what ended is not there, and is not counted as a result",
            j.wait(lambda: launches(one) >= 5 and "◇" not in view(ui), 90)
            and not re.search(r"✓ \d+ done", view(ui)), (launches(one), ui.screen()))
    written = [b.get("id") for e in one.transcript() for b in ((e.get("message") or {}).get("content") or [])
               if isinstance(b, dict) and b.get("type") == "tool_use" and b.get("name") == "Agent"]
    j.say("Agent calls written in the transcript: {}, distinct: {}".format(len(written), len(set(written))))
    j.check("it still hangs from its mission", coord.name in view(ui), ui.screen())
    ui.show("the zoom of the worker")
    ui.keys("Escape")
    j.check("esc comes back to the cards", ui.lacks(ZOOM, timeout=5) and ui.sees(CARDS))

    # ---- its mission, scrolled ----------------------------------------------------------
    pick(coord)
    ui.keys("+")
    j.require("+ on the coordinator shows the mission", ui.sees(ZOOM, timeout=10) and coord.name in view(ui),
              ui.screen())
    ui.show("the zoom of the mission")
    seen = set()
    for _ in range(80):
        screen = view(ui)
        seen |= {a.name for a in people.values() if a.name in screen}
        ui.keys("Down", pause=0.05)
    wanted = {a.name for label, a in people.items() if label != "boss"}
    j.check("going down shows its five workers", wanted <= seen, wanted - seen)
    for cols, rows in ((80, 24), (100, 30), (190, 50)):
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        time.sleep(1)
        ui.show("the zoom of the mission, {}x{}".format(cols, rows))
        j.check("nothing goes sideways at {}x{}".format(cols, rows), "◂" not in ui.screen(), ui.screen())
    first_size(j, ui)
    time.sleep(1)
    ui.keys("-")
    j.check("- goes back out", ui.lacks(ZOOM, timeout=5))
    ui.keys("-")
    j.check("then to the overview", ui.sees(OVERVIEW, timeout=5))
    j.check("with no reason given: it was chosen", "too wide" not in ui.screen(), ui.screen())
    j.check("which is kept", j.wait(lambda: detail() == "overview", 5), detail())


if __name__ == "__main__":
    J.main("tree-zoom", run, sandbox="gamma", description=__doc__)
