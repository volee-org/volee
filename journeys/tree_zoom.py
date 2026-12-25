"""The levels of the Tree, by keyboard: the whole on lines, cards, one agent with all it did.

Seven real Claude Code sessions run in the sandbox: a lead, the coordinator of a mission and
its five workers (roles given with `volee link`), more than a terminal of 145 columns shows
as cards. volee shows the overview by itself; `+` shows the cards, and that choice is still
there after a restart; `0` gives it back. One worker runs five subagents, more than a card
shows once they ended: its zoom lists the five, and so does the zoom of the mission after
scrolling down. Proved by the screen, the transcript and `view.json`.

    python3 journeys/tree_zoom.py
"""
import json
import os
import time

import journey as J
from all_tree import team

TASK = ("In one single message, call the Agent tool five times (subagent_type Explore, "
        "description exactly 'probe 1' to 'probe 5'), each with the prompt 'Reply ok. Use no "
        "tool.'. When all are done, reply ok.")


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
        ui.keys(*(["BSpace"] * 5), pause=0.05)
        ui.type(agent.name)
        ui.keys("Enter", "Escape")

    # ---- what does not fit --------------------------------------------------------------
    ui = j.interface(cols=145, rows=45)
    j.require("the seven do not fit as cards: volee shows the overview by itself",
              ui.sees("· overview", "LAUNCHED", *[a.name for a in people.values()], timeout=60),
              ui.screen())
    ui.show("the overview")
    why = "7 agents, too wide as cards here: + shows the cards"
    j.check("its first line says why, and the key", ui.sees(why, timeout=5), ui.screen())
    for cols, rows in ((80, 24), (100, 30), (190, 50)):
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        time.sleep(1)
        ui.show("the Tree, {}x{}".format(cols, rows))
        screen = ui.screen()
        if "· overview" in screen:
            j.check("it says why at {}x{} too".format(cols, rows), "too tall" in screen or "too wide" in screen, screen)
    j.tmux("resize-window", "-t", ui.window, "-x", "145", "-y", "45")
    j.require("back at the first size", ui.sees(why, timeout=10), ui.screen())
    j.check("nothing is kept: volee chose", detail() is None, detail())
    time.sleep(1)  # A level key waits half a second after volee chose the level.
    ui.keys("+")
    j.check("+ shows the cards", ui.lacks("· overview", timeout=5), ui.screen())
    j.check("the line is gone", "too wide" not in ui.screen(), ui.screen())
    ui.show("the cards")
    j.check("the choice is written", j.wait(lambda: detail() == "cards", 5), detail())
    ui.keys("q")
    j.require("volee quits", ui.sees("volee-ended 0", timeout=10), ui.screen()[-600:])
    ui = j.interface(cols=145, rows=45)
    j.require("volee opens again", ui.sees("1 Tree", "- overview", timeout=30), ui.screen())
    j.check("on the cards, as chosen", "· overview" not in ui.screen())
    ui.keys("0")
    j.check("0 lets volee choose: the overview is back", ui.sees("· overview", why, timeout=5))

    # ---- one worker, whole --------------------------------------------------------------
    one.pane.type(TASK)
    one.pane.keys("Enter")
    launched = j.wait(lambda: all(p in json.dumps(one.transcript()) for p in probes), 120, 2)
    j.require("the worker ran the five (its transcript)", launched)
    j.check("the overview counts them", ui.sees("5", timeout=5) and j.wait(
        lambda: any(one.name in line and " 5 " in line for line in ui.screen().splitlines()), 60),
        ui.screen())
    ui.keys("+")
    pick(one)
    ui.keys("+")
    j.require("+ on the worker shows it alone", ui.sees(one.name + " · zoom", timeout=10), ui.screen())
    j.check("with all it launched, ended too", ui.sees("LAUNCHED · 0 running · 5 ended", *probes, timeout=90),
            ui.screen())
    ui.show("the zoom of the worker")
    ui.keys("Escape")
    j.check("esc comes back to the cards", ui.lacks("· zoom", timeout=5) and "· overview" not in ui.screen())

    # ---- its mission, scrolled ----------------------------------------------------------
    pick(coord)
    ui.keys("+")
    j.require("+ on the coordinator shows the mission", ui.sees(coord.name + " · zoom", timeout=10),
              ui.screen())
    ui.show("the zoom of the mission")
    seen = set()
    for _ in range(80):
        screen = ui.screen()
        seen |= {p for p in probes if p in screen}
        seen |= {a.name for a in people.values() if a.name in screen}
        ui.keys("Down", pause=0.05)
    wanted = set(probes) | {a.name for label, a in people.items() if label != "boss"}
    j.check("going down shows its five workers and the five probes", wanted <= seen, wanted - seen)
    ui.keys("-")
    j.check("- goes back out", ui.lacks("· zoom", timeout=5))
    ui.keys("-")
    j.check("then to the overview", ui.sees("· overview", timeout=5))
    j.check("with no reason given: it was chosen", "too wide" not in ui.screen(), ui.screen())
    j.check("which is kept", j.wait(lambda: detail() == "overview", 5), detail())


if __name__ == "__main__":
    J.main("tree-zoom", run, sandbox="gamma", description=__doc__)
