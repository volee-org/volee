"""The list as a tree: who works for whom, folded and unfolded by keyboard, and remembered.

Five real Claude Code sessions run in the sandbox: a lead, the coordinator of a mission, its
two workers and one on its own (roles given with `volee link`). In the list, each is under the one
that leads it. A person folds the mission with the left arrow while a worker asks for a
permission: the folded row says how many agents it hides and that one waits. The fold is
still there after volee is closed and opened again, `/` finds a worker inside it, and the
right arrow opens it. Proved by the screen and by `view.json`.

    python3 journeys/all_tree.py
"""
import json
import os
import re
import time

import common as C
import journey as J


def link(j, agent, *role):
    done = j.volee("link", agent.name, *role)
    j.require("volee link {} {}".format(agent.label, role[0]), done.returncode == 0,
              done.stdout + done.stderr)


def team(j, workers):
    """A lead, a mission under it with `workers`, whose sessions are started here."""
    people = {}
    for label in ("boss", "coord", *workers):
        people[label] = j.agent(label)
        people[label].label = label
    link(j, people["boss"], "lead")
    link(j, people["coord"], "mission", j.prefix + "-goal", "--lead", people["boss"].name)
    for label in workers:
        link(j, people[label], "worker", "--mission", j.prefix + "-goal")
    return people


def column(ui, name):
    """How deep the row of `name` is in the list, which is the tree in lines, or None: where it
    starts, and half a step more when a branch leads to it."""
    for line in ui.screen().splitlines():
        row = line.partition("┃")[2][1:]  # After the mark of the chosen one.
        if re.search(r"(?<!\S)" + re.escape(name) + r"(?!\S)", row):
            return len(row) - len(row.lstrip()) + (0.5 if row.lstrip()[0] in "╰├" else 0)
    return None


def run(j):
    j.require("the journey's daemon starts", j.start_daemon())
    people = team(j, ("one", "two"))
    solo = j.agent("solo")
    boss, coord, one, two = (people[label] for label in ("boss", "coord", "one", "two"))
    kept = os.path.join(j.state_dir, "view.json")

    def folded():
        try:
            return json.loads(J.read_text(kept) or "{}").get("folded", [])
        except json.JSONDecodeError:
            return []

    ui = j.interface(cols=190, rows=45)
    j.require("the Tree is up", C.up(ui, timeout=30))
    C.to_list(ui)
    j.require("the list has the five", ui.sees("all 5", boss.name, coord.name, one.name, two.name,
                                               solo.name, "ON THEIR OWN", timeout=60), ui.screen())
    ui.show("the list")
    at = [column(ui, a.name) for a in (boss, coord, one, two)]
    j.require("the mission is under the lead, its workers under it",
              None not in at and at[0] < at[1] < at[2] == at[3], at)

    # ---- fold, while someone waits ------------------------------------------------------
    ui.keys("g", "Down", "Left")
    j.check("the left arrow folds the mission, which says what it hides",
            ui.sees(coord.name + " +2"), ui.screen())
    j.check("its workers are not listed", column(ui, one.name) is None)
    j.check("the fold is written", j.wait(lambda: folded() == [coord.session_id], 5), folded())
    one.pane.type("Run with Bash exactly: touch asked.txt")
    one.pane.keys("Enter")
    j.require("the folded row says that one waits",
              ui.sees(coord.name + " +2 ◉1", "1 under it waits for you", timeout=90), ui.screen())
    ui.show("folded, one waits")

    # ---- closed and opened again --------------------------------------------------------
    j.require("volee quits", C.quits(ui), ui.screen()[-600:])
    ui = j.interface(cols=190, rows=45)
    j.require("volee opens again", C.up(ui) and ui.sees(coord.name, timeout=30))
    C.to_list(ui)
    # It opens on what waits, which a fold never hides.
    j.check("the worker that waits is selected, so it is shown",
            j.wait(lambda: column(ui, one.name), 10), ui.screen())
    ui.keys("g", "Down")
    j.check("once elsewhere, the fold of before is there",
            ui.sees(coord.name + " +2 ◉1", "1 under it waits for you"), ui.screen())

    # ---- the filter, then open ----------------------------------------------------------
    ui.keys("/")
    ui.type(two.name)
    j.check("the filter shows a worker inside the fold, under its mission",
            j.wait(lambda: column(ui, two.name), 5) and column(ui, coord.name), ui.screen())
    j.check("and not the other one", column(ui, one.name) is None)
    ui.show("filtered")
    ui.keys("Escape")
    time.sleep(0.5)
    if column(ui, solo.name) is None:
        ui.keys("Escape")
    ui.keys("g", "Down", "Right")
    j.check("the right arrow opens it", j.wait(lambda: column(ui, one.name), 5), ui.screen())
    j.check("and it is forgotten", j.wait(lambda: folded() == [], 5), folded())

    # ---- the keys still act on the agent selected ----------------------------------------
    ui.keys("Down")
    j.check("what waits comes first among its neighbours, and is selected next",
            j.wait(lambda: C.selected(ui) == one.name, 5), ui.screen())
    ui.keys("n")
    j.require("n opens what it asks in Messages, and answers nothing",
              ui.sees("touch asked.txt", "Deny", timeout=10) and C.window(ui) == "Messages", ui.screen())
    j.require("2 then enter denies it", C.answer(ui, "2"), ui.screen())
    j.check("it does not wait any more", C.nobody_waits(ui, timeout=30), ui.screen())
    C.to_list(ui)
    j.check("and the list is where it was, on it", C.selected(ui) == one.name, ui.screen())
    j.check("the command did not run",
            not os.path.exists(os.path.join(j.sandbox.path, "asked.txt")))


if __name__ == "__main__":
    J.main("all-tree", run, sandbox="gamma", description=__doc__)
