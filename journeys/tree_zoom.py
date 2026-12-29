"""The levels of the tree, by keyboard: the cards on their trunk, every agent on a line, one mission larger.

Nine real Claude Code sessions run in the sandbox: a lead, the coordinators of three missions and the
five workers of the last one (roles given with `volee link`, while volee is open). The cards are there
by themselves, the lead on top in the middle, each mission on one side of the trunk, under those that
came before it. `-` gives every agent on a line. volee is closed and opened: it is on that level, and `+`
gives back each mission on its side, in the same order. One worker runs five subagents: its card
says so, and nobody moves. `+` shows its mission larger, `+` again that worker alone, still under its
mission, with nothing of what ended. Nothing goes sideways, and who has no room is counted on the frame.
Proved by the screen, the transcript, `view.json` and `sides.json`.

    python3 journeys/tree_zoom.py
"""
import json
import os
import re
import time

import common as C
import journey as J
from all_tree import link

TASK = ("In one single message, call the Agent tool five times (subagent_type Explore, "
        "description exactly 'probe 1' to 'probe 5'), each with the prompt 'Reply ok. Use no "
        "tool.'. When all are done, reply ok.")


# The keys on the lower edge of the tree say what it shows: `+ cards` on the overview,
# `- overview` on the cards, `esc back` around one agent.
OVERVIEW, CARDS, ZOOM = "+ cards", "- overview", "esc back"

# The missions in the order they come, and who coordinates each. Seated all at once, the largest
# one, which is the last, would be the first of its side.
MISSIONS = (("zoo", "zed"), ("ant", "ace"), ("goal", "coord"))
WORKERS = ("one", "two", "three", "four", "five")


def view(ui):
    """What the frame of the tree holds, without the rail and the panel."""
    return "\n".join(C.view(ui))


def row_of(ui, agent):
    """The line of the view that names `agent`."""
    return next((at for at, line in enumerate(view(ui).splitlines()) if agent.name in line), -1)


def launches(agent):
    """How many subagents the transcript of `agent` says it launched."""
    return len(agent.tool_calls("Agent"))


def card(ui, agent):
    """Where the card of `agent` is: how far its middle is from that of the tree, and its row.
    Or None."""
    # The frame says what it is: double for a lead, square for a mission, light for a worker,
    # dashes for a session on its own, thick when selected. The word gives way to the name.
    top = re.compile(r"[╭┏╔┌][─━═╌╍] (?:[◆▣] (?:LEAD |MISSION )?)?" + re.escape(agent.name)
                     + r" [^╮┓╗┐]*[╮┓╗┐]")
    for row, line in enumerate(C.view(ui)):
        found = top.search(line)
        if found:
            return (found.start() + found.end() - len(line)) // 2, row
    return None


def cards(ui, people):
    return {label: card(ui, agent) for label, agent in people.items()}


def sides(ui, people):
    """The missions on the left of the trunk, then on its right, each from the top."""
    found = [(card(ui, people[chief]), name) for name, chief in MISSIONS]
    if any(at is None for at, _ in found):
        return None
    found.sort(key=lambda one: one[0][1])
    return ([name for at, name in found if at[0] < 0], [name for at, name in found if at[0] > 0])


def hidden(ui):
    """How many agents the frame says are above and below."""
    return sum(int(n) for n in re.findall(r"[▴▾] (\d+)", ui.screen()))


def size(j, ui, cols=145, rows=45):
    j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
    time.sleep(1)


def opens(j):
    """volee, in 145 columns: a new window has the size of those of the agents."""
    ui = j.interface()
    size(j, ui)
    return ui


def run(j):
    j.require("the journey's daemon starts", j.start_daemon())
    people = {label: j.agent(label) for label in ("boss", *(c for _, c in MISSIONS), *WORKERS)}
    for label, agent in people.items():
        agent.label = label
    boss, coord, one = people["boss"], people["coord"], people["one"]
    kept = os.path.join(j.state_dir, "view.json")
    probes = ["probe {}".format(n) for n in range(1, 6)]

    def read(path):
        try:
            return json.loads(J.read_text(path) or "{}")
        except json.JSONDecodeError:
            return {}

    def detail():
        return read(kept).get("detail")

    def written():
        """The missions of the file, as `sides` gives those of the screen."""
        found = read(os.path.join(j.state_dir, "sides.json"))
        ours = {"{}-{}".format(j.prefix, name): name for name, _ in MISSIONS}
        return tuple([ours[key] for key in found.get(side, []) if key in ours] for side in ("left", "right"))

    def pick(agent):
        """Selects `agent` by the filter, and takes the filter away."""
        ui.keys("/")
        ui.type(agent.name)
        ui.keys("Enter", "Escape")

    # ---- the cards, as the missions come --------------------------------------------------
    link(j, boss, "lead")
    # volee opens on the tree once a lead exists, and chooses on the first state it is given.
    j.require("the daemon says who leads", j.wait(lambda: C.listed(j).get(boss.name, {}).get("place") == "lead", 15),
              C.listed(j).get(boss.name))
    ui = opens(j)
    j.require("volee opens on the cards by itself",
              C.joined(ui) and C.shape(ui) == "tree" and ui.sees(CARDS, timeout=30), ui.screen())
    for name, chief in MISSIONS:
        link(j, people[chief], "mission", "{}-{}".format(j.prefix, name), "--lead", boss.name)
        j.require("the mission {} comes to the tree".format(name),
                  j.wait(lambda: re.search("▣ (?:MISSION )?" + re.escape(people[chief].name), view(ui)), 30), ui.screen())
    for label in WORKERS:
        link(j, people[label], "worker", "--mission", j.prefix + "-goal")
    j.require("the nine have a card", j.wait(lambda: None not in cards(ui, people).values(), 60), ui.screen())
    ui.show("the cards")
    j.check("nothing is kept: volee chose", detail() is None, detail())
    at = cards(ui, people)
    j.check("the lead is on top, in the middle",
            abs(at["boss"][0]) <= 2
            and all(at["boss"][1] < row for label, (_, row) in at.items() if label != "boss"), at)
    j.check("the workers are on the side of their mission, not above it",
            all((at[w][0] > 0) == (at["coord"][0] > 0) and at[w][1] >= at["coord"][1] for w in WORKERS), at)
    first = sides(ui, people)
    came = [name for name, _ in MISSIONS]
    j.require("each mission is on one side, under those that came before it",
              first and sorted(first[0] + first[1]) == sorted(came)
              and all(side == sorted(side, key=came.index) for side in first), first)
    j.check("which is written", j.wait(lambda: written() == first, 15), (first, written()))
    for cols, rows in ((80, 24), (120, 40), (200, 56)):
        size(j, ui, cols, rows)
        ui.show("the cards, {}x{}".format(cols, rows))
        there = [label for label, found in cards(ui, people).items() if found]
        j.check("at {}x{} who has no room is counted on the frame".format(cols, rows),
                there and len(there) + hidden(ui) >= len(people), (there, hidden(ui)))
        j.check("and nothing goes sideways", "◂" not in ui.screen(), ui.screen())
    size(j, ui)

    # ---- every agent on a line, then volee again ----------------------------------------
    ui.keys("-")
    j.require("- shows every agent on a line", ui.sees(OVERVIEW, *[a.name for a in people.values()], timeout=10),
              ui.screen())
    ui.show("the overview")
    j.check("it is a tree: the coordinator under the lead, a worker under it",
            any("└─ " in line or "├─ " in line for line in view(ui).splitlines() if one.name in line)
            and row_of(ui, boss) < row_of(ui, coord) < row_of(ui, one), ui.screen())
    j.check("the choice is written", j.wait(lambda: detail() == "overview", 5), detail())
    j.require("volee quits", C.quits(ui), ui.screen()[-600:])
    ui = opens(j)
    j.require("volee opens again, on the overview, as chosen", C.joined(ui) and ui.sees(OVERVIEW), ui.screen())
    ui.keys("+")
    j.require("+ shows the cards", ui.sees(CARDS, timeout=5)
              and j.wait(lambda: None not in cards(ui, people).values(), 15), ui.screen())
    ui.show("the cards, after a restart")
    j.check("each mission is on the side it had, in the same order", sides(ui, people) == first,
            (first, sides(ui, people)))
    j.check("the file says the same", written() == first, written())
    j.check("the choice is written", j.wait(lambda: detail() == "cards", 5), detail())

    # ---- what a worker runs -------------------------------------------------------------
    size(j, ui, 200, 56)
    before = cards(ui, people)
    one.pane.type(TASK)
    one.pane.keys("Enter")
    # A mark blinks: `◇`, then `◆`. The card quotes the worker, which may say « probe 3 » or
    # « done »: look for what volee draws of a subagent, its mark.
    runs = re.compile(r"[◇◆] (?:subagent: )?probe")
    counted = re.compile(re.escape(one.name) + r" [^╮┓]*▷\d")  # On the frame, in a low place.
    seen = {}

    def shown():
        screen = view(ui)
        if not runs.search(screen) and not counted.search(screen):
            return False
        seen.update(cards(ui, people))
        return True
    j.check("the card of who launched them says what runs", j.wait(shown, 90, 0.2), ui.screen())
    ui.show("the cards, with what runs")
    j.check("and moved nobody", seen == before, (before, seen))
    launched = j.wait(lambda: all(p in json.dumps(one.transcript()) for p in probes), 120, 2)
    j.require("the worker ran the five (its transcript)", launched)
    size(j, ui)

    # ---- its mission larger, then itself ------------------------------------------------
    pick(one)
    ui.keys("+")
    j.require("+ on the worker shows its mission larger",
              ui.sees(ZOOM, timeout=10) and coord.name in view(ui) and one.name in view(ui), ui.screen())
    ui.keys("+")
    j.require("+ again shows the worker alone, still under its mission",
              j.wait(lambda: people["two"].name not in view(ui), 10)
              and coord.name in view(ui) and one.name in view(ui), ui.screen())
    j.check("what ended is not there, and is not counted as a result",
            j.wait(lambda: launches(one) >= 5 and not runs.search(view(ui)), 90)
            and not re.search(r"✓ \d+ done", view(ui)), (launches(one), ui.screen()))
    ui.show("the zoom of the worker")
    ui.keys("Escape")
    j.check("esc comes back to its mission", ui.sees(ZOOM, people["two"].name, timeout=5), ui.screen())
    ui.keys("Escape")
    j.check("then to the cards", ui.lacks(ZOOM, timeout=5) and ui.sees(CARDS), ui.screen())

    # ---- a mission, scrolled ------------------------------------------------------------
    pick(coord)
    ui.keys("+")
    j.require("+ on the coordinator shows the mission", ui.sees(ZOOM, timeout=10) and coord.name in view(ui),
              ui.screen())
    ui.show("the zoom of the mission")
    met = set()
    for _ in range(80):
        screen = view(ui)
        met |= {label for label, a in people.items() if a.name in screen}
        ui.keys("Down", pause=0.05)
    j.check("going down shows its five workers", {"coord", *WORKERS} <= met, met)
    for cols, rows in ((80, 24), (100, 30), (190, 50)):
        size(j, ui, cols, rows)
        ui.show("the zoom of the mission, {}x{}".format(cols, rows))
        j.check("nothing goes sideways at {}x{}".format(cols, rows), "◂" not in ui.screen(), ui.screen())
    size(j, ui)
    ui.keys("-")
    j.check("- goes back out", ui.lacks(ZOOM, timeout=5) and ui.sees(CARDS), ui.screen())
    ui.keys("-")
    j.check("then to the overview", ui.sees(OVERVIEW, timeout=5), ui.screen())
    j.check("which is kept", j.wait(lambda: detail() == "overview", 5), detail())


if __name__ == "__main__":
    J.main("tree-zoom", run, sandbox="gamma", description=__doc__)
