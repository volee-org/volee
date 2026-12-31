"""One tab per lead in the tree: who is shown, what the keys and the mouse do, what a filter says.

Five real Claude Code sessions run in the sandbox: two leads, one worker under each and one
session on its own (roles given with `volee link`). The tree has a row of tabs, one per lead and
one for those on their own, and shows the agents of one tab at a time. A person goes from a tab to
the next with `]`, back with `[`, straight to one with its number and with a click. A worker of
the lead that is not shown asks for a permission: its tab says that one waits, and who. A filter
that shows nobody under the tab shown says where they are, and never changes the tab. The list has
everybody. With one lead left, the row is gone. Proved by the screen.

    python3 journeys/tabs.py
"""
import common as C
import journey as J
import mousekit as M


def link(j, agent, *role):
    done = j.volee("link", agent.name, *role)
    j.require("volee link {} {}".format(agent.name, " ".join(role)), done.returncode == 0,
              done.stdout + done.stderr)


def row(ui):
    """The row of tabs: the first line inside the frame of the tree, or ''."""
    lines = C.view(ui)
    return lines[0] if lines else ""


def in_tree(ui, name):
    """Whether the tree shows `name` under its row of tabs: the rail names everybody."""
    return any(name in line for line in C.view(ui)[1:])


def shows(j, ui, here, away, timeout=10):
    """Whether the tree comes to show every agent of `here` and none of `away`."""
    return j.wait(lambda: all(in_tree(ui, a.name) for a in here)
                  and not any(in_tree(ui, a.name) for a in away), timeout)


def run(j):
    j.require("the journey's daemon starts", j.start_daemon())
    # By name: `volee link` launches nobody, and leads that volee did not launch are in the
    # order of their names.
    first, second = j.agent("a-lead"), j.agent("b-lead")
    one, two, solo = j.agent("one"), j.agent("two"), j.agent("solo")
    link(j, first, "lead")
    link(j, second, "lead")
    link(j, one, "worker", "--lead", first.name)
    link(j, two, "worker", "--lead", second.name)

    ui = j.interface(cols=190, rows=45)
    j.require("the Tree is up", C.up(ui, timeout=30))
    C.to_tree(ui)
    j.require("the row has a tab per lead, in their order, then those on their own",
              j.wait(lambda: "1  " + first.name in row(ui) and "2  " + second.name in row(ui)
                     and "3  on their own" in row(ui), 60), ui.screen())
    ui.show("the tree with its tabs")
    j.check("the bottom line says the key", ui.sees("] lead"), ui.screen()[-400:])

    # ---- the keys -----------------------------------------------------------------------
    ui.keys("1")
    j.require("1 shows the first lead and its worker, and nobody else",
              shows(j, ui, (first, one), (second, two, solo)), ui.screen())
    ui.keys("]")
    j.check("] shows the next lead", shows(j, ui, (second, two), (first, one, solo)), ui.screen())
    ui.show("the second tab")
    ui.keys("]")
    j.check("] again shows those on their own", shows(j, ui, (solo,), (first, one, second, two)),
            ui.screen())
    ui.keys("]")
    j.check("and turns around to the first", shows(j, ui, (first, one), (second, two, solo)),
            ui.screen())
    ui.keys("[")
    j.check("[ goes back, around the other end", shows(j, ui, (solo,), (first, second)),
            ui.screen())
    ui.keys("2")
    j.check("a digit goes straight to its tab", shows(j, ui, (second, two), (first, one, solo)),
            ui.screen())
    ui.keys("7")
    j.check("a digit with no tab says how many there are, and changes nothing",
            ui.sees("There are 3 tabs") and in_tree(ui, two.name), ui.screen())

    # ---- the mouse ----------------------------------------------------------------------
    at = C.on_view(ui, "1  " + first.name)
    j.require("the first tab is on the row", at is not None, ui.screen())
    M.click(ui, (at[0] + 4, at[1]))
    j.check("a click on a tab shows it", shows(j, ui, (first, one), (second, two, solo)),
            ui.screen())

    # ---- the list has no tabs -----------------------------------------------------------
    C.to_list(ui)
    j.check("the list has everybody", ui.sees(first.name, second.name, one.name, two.name,
                                             solo.name, "all 5"), ui.screen())
    C.to_tree(ui)
    j.check("back on the tree, the tab is the one it was",
            shows(j, ui, (first, one), (second, two, solo)), ui.screen())

    # ---- somebody waits under the lead that is not shown ----------------------------------
    two.pane.type("Run with Bash exactly: touch asked.txt")
    two.pane.keys("Enter")
    j.require("its tab says that one waits, and who",
              j.wait(lambda: "2  " + second.name in row(ui) and "◉ 1 waits" in row(ui)
                     and two.name in row(ui), 90), ui.screen())
    j.check("the tab shown did not change", in_tree(ui, one.name) and not in_tree(ui, two.name),
            ui.screen())
    ui.show("the other tab waits")
    ui.keys("n")
    j.require("n opens what it asks in Messages",
              ui.sees("touch asked.txt", "Deny", timeout=10) and C.window(ui) == "Messages",
              ui.screen())
    j.require("2 then enter denies it", C.answer(ui, "2"), ui.screen())
    j.check("it does not wait any more", C.nobody_waits(ui, timeout=30), ui.screen())
    C.to_tree(ui)
    j.check("the tree is on the tab of the one that asked",
            shows(j, ui, (second, two), (first, one, solo)), ui.screen())
    j.check("and its tab waits no more", j.wait(lambda: "◉" not in row(ui), 30), row(ui))

    # ---- a filter never changes the tab ---------------------------------------------------
    ui.keys("1", "/")
    ui.type(two.name)
    ui.keys("Enter")
    j.check("a filter that shows nobody under the tab says where they are",
            ui.sees("The filter shows nobody under " + first.name, "1 under " + second.name),
            ui.screen())
    j.check("and the tab is still the first", "1  " + first.name in row(ui), row(ui))
    ui.show("a filter under the wrong tab")
    ui.keys("2")
    j.check("its tab has the agent", j.wait(lambda: in_tree(ui, two.name), 10), ui.screen())
    ui.keys("Escape")

    # ---- the smallest screen ---------------------------------------------------------------
    j.require("volee quits", C.quits(ui), ui.screen()[-600:])
    ui = j.interface(cols=100, rows=30)
    j.tmux("resize-window", "-t", ui.window, "-x", "100", "-y", "30")
    j.require("volee opens again at 100x30", C.up(ui, timeout=30))
    C.to_tree(ui)
    j.require("the screen is 100 columns wide",
              j.wait(lambda: 0 < max(len(line) for line in ui.screen().splitlines() or [""]) <= 100,
                     15), ui.screen())
    j.check("the row is there, with the three tabs, and the frame counts one tab",
            j.wait(lambda: "1  " in row(ui) and "2  " in row(ui) and "3  " in row(ui)
                   and "all 5" not in ui.screen(), 30), ui.screen())
    j.check("with less room it says a sign in the place of the words",
            j.wait(lambda: "○" in row(ui) and "at rest" not in row(ui), 15), row(ui))
    ui.show("at 100x30")

    # ---- one lead: no row -------------------------------------------------------------------
    link(j, second, "alone")
    # The frame counts who the tree has: the five of them, where a tab had fewer.
    j.check("with one lead the row is gone, and the tree has everybody again",
            j.wait(lambda: not row(ui).lstrip().startswith("1  ") and "all 5" in ui.screen(), 30),
            ui.screen())
    ui.keys("]")
    j.check("] says why it does nothing", ui.sees("from two leads on"), ui.screen()[-300:])


if __name__ == "__main__":
    J.main("tabs", run, sandbox="gamma", description=__doc__)
