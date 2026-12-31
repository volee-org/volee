"""A lead is given another name, and nothing else of it moves.

Three real Claude Code sessions run in the sandbox: two leads and one worker under the first
(roles given with `volee link`). The person renames the first lead in the interface with
`space a n`, then from the line `name` of its settings (`S`), then with `volee rename`.
- The new name is on screen in both interfaces at once: on its tab, in the rail, on its card.
- Its session, its role and the worker under it are the same, and its tab keeps its place.
- A name with a space goes nowhere. The name of the other lead is refused, with the reason, and
  what was typed is kept until the person closes it.
- The name it was launched with still finds it, in the filter and in a command.
- The name holds after the daemon was stopped and started again.
Proved by `volee ls --json` and by the screen, never by an agent's words.

    python3 journeys/rename_lead.py
"""
import common as C
import journey as J
from common import listed

TITLE = "another name for"


def link(j, agent, *role):
    done = j.volee("link", agent.name, *role)
    j.require("volee link {} {}".format(agent.name, " ".join(role)), done.returncode == 0,
              done.stdout + done.stderr)


def row(ui):
    """The row of tabs: the first line inside the frame of the tree, or ''."""
    lines = C.view(ui)
    return lines[0] if lines else ""


def called(j, agent):
    """The name the person gave the session of `agent` since, as `volee ls --json` says it."""
    found = [a for a in listed(j).values() if a.get("session_id") == agent.session_id]
    return found[0].get("shown") if found else None


def under(j, agent):
    """The sessions right under `agent`, as `volee ls --json` says them."""
    return sorted(a["session_id"] for a in listed(j).values()
                  if a.get("parent") == agent.session_id)


def run(j):
    j.require("the journey's daemon starts", j.start_daemon())
    first, second, worker = j.agent("a-lead"), j.agent("b-lead"), j.agent("hand")
    link(j, first, "lead")
    link(j, second, "lead")
    link(j, worker, "worker", "--lead", first.name)
    new, newer, last = (j.prefix + end for end in ("-shop", "-store", "-market"))
    j.require("the worker is under the first lead",
              j.wait(lambda: under(j, first) == [worker.session_id], 30), under(j, first))
    was = under(j, first)

    one = j.interface(cols=190, rows=45)
    two = j.interface(cols=100, rows=30)
    j.tmux("resize-window", "-t", one.window, "-x", "190", "-y", "45")
    j.tmux("resize-window", "-t", two.window, "-x", "100", "-y", "30")
    j.require("the Tree is up", C.up(one, timeout=30) and C.up(two, timeout=30))
    C.to_tree(one)
    C.to_tree(two)
    j.require("each lead has its tab, in their order",
              j.wait(lambda: "1  " + first.name in row(one) and "2  " + second.name in row(one), 60),
              one.screen())

    # ---- space a n ---------------------------------------------------------------------------
    one.keys("1", "g")
    j.require("the first lead is selected", j.wait(lambda: C.about(one) == first.name, 10),
              one.screen())
    one.keys("Space", "a", "n")
    j.require("space a n asks for its name", one.sees(TITLE, first.name), one.screen())
    one.show("the window")
    j.check("it says what stays", one.sees("Its session, its role, its missions and its messages",
                                           "The old name still finds it."), one.screen())
    one.keys("C-u")
    one.type("a name")
    one.keys("Enter")
    j.check("a name with a space goes nowhere", one.sees("a name is up to")
            and called(j, first) is None, one.screen())
    one.keys("C-u")
    one.type(second.name)
    one.keys("Enter")
    # The first esc is pressed at once, on purpose: no look between the refusal and the key. An esc
    # that comes within half a second of that window is not taken (it may have been meant for what
    # was there before, and volee does not throw a text away on it), and nothing says so. Who sees
    # the window still there presses again: so does the journey, on what the screen shows.
    seen = []

    def refused():
        seen.append(one.screen())
        return "a lead is called {} already".format(second.name) in seen[-1]
    said = j.wait(refused, 20, 0.05)
    one.keys("Escape")
    j.require("the name of the other lead is refused, with the reason", said, seen[-1])
    j.check("and what was typed is kept until it is closed",
            "What you wrote is kept here until you close it." in seen[-1]
            and second.name in seen[-1], seen[-1])
    j.say("----- refused")
    j.say("\n".join(line.rstrip() for line in seen[-1].splitlines()))
    j.say("-----")
    kept = "What you wrote is kept here"
    held = not one.lacks(kept, timeout=0.6)
    presses = [1]

    def closed():
        if kept not in one.screen():
            return True
        one.keys("Escape")
        presses.append(1)
        return False
    gone = j.wait(closed, 15, 0.7)
    j.say("the esc pressed at once was {}; the window of the kept text closed after {} press(es) "
          "in all".format("not taken, inside the half second" if held else "taken", len(presses)))
    j.require("esc closes the window of the kept text", gone, one.screen())
    j.check("nothing was named", called(j, first) is None, called(j, first))
    one.keys("Space", "a", "n")
    j.require("the field opens again", one.sees(TITLE, first.name), one.screen())
    one.keys("C-u")
    one.type(new)
    one.keys("Enter")
    j.require("it has the new name", j.wait(lambda: called(j, first) == new, 20), called(j, first))
    j.check("on its tab, at the same place", j.wait(lambda: "1  " + new in row(one), 15), row(one))
    j.check("in the rail and on its card", one.sees("◆ " + new, "LEAD " + new, timeout=15),
            one.screen())
    j.check("and in the other interface", j.wait(lambda: new in row(two), 15), two.screen())
    one.show("renamed, 190x45")
    two.show("renamed, 100x30")

    # ---- nothing else moved --------------------------------------------------------------------
    now = listed(j).get(first.name) or {}
    j.check("its session keeps the name of its launch", now.get("session_id") == first.session_id,
            sorted(listed(j)))
    j.check("it is still a lead", now.get("place") == "lead", now.get("place"))
    j.check("its worker is still under it", under(j, first) == was, under(j, first))
    j.check("the other lead was not touched", called(j, second) is None, called(j, second))

    # ---- the line name of its settings -----------------------------------------------------------
    one.keys("S")
    j.require("S opens its settings, under its new name", one.sees(new + " · settings"),
              one.screen())
    one.keys("Up")
    j.check("the line above the settings is its name", one.sees("▸ name", "↵ another name"),
            one.screen())
    one.show("the line name")
    one.keys("Enter")
    j.require("enter opens the same field", one.sees(TITLE, new), one.screen())
    one.keys("C-u")
    one.type(newer)
    one.keys("Enter")
    j.require("it has the next name", j.wait(lambda: called(j, first) == newer, 20),
              called(j, first))

    # ---- every name it had finds it --------------------------------------------------------------
    for name in (first.name, new, newer):
        one.keys("Escape", "/")
        one.type(name)
        one.keys("Enter")
        j.check("the filter finds it by " + name,
                j.wait(lambda: "« {} »".format(name) in one.screen()
                       and "LEAD " + newer in one.screen()
                       and "The filter shows nobody" not in one.screen(), 10), one.screen())
    one.keys("Escape")

    # ---- by a command, and across a restart -------------------------------------------------------
    done = j.volee("rename", newer, second.name)
    j.check("the command refuses the name of the other lead", done.returncode != 0
            and "already" in done.stdout + done.stderr, done.stdout + done.stderr)
    done = j.volee("rename", first.name, last)
    j.require("volee rename does the same, by the first name", done.returncode == 0,
              done.stdout + done.stderr)
    j.check("the screen follows", j.wait(lambda: "1  " + last in row(one), 15), row(one))
    j.require("the daemon stops", j.stop_daemon())
    j.require("and starts again", j.start_daemon())
    j.check("the name held", j.wait(lambda: called(j, first) == last, 30), called(j, first))
    j.check("its worker is still under it", under(j, first) == was, under(j, first))
    done = j.volee("rename", last, first.name)
    j.check("its first name, given again, takes the other one away",
            done.returncode == 0 and j.wait(lambda: called(j, first) is None, 20),
            done.stdout + done.stderr)


if __name__ == "__main__":
    J.main("rename-lead", run, sandbox="gamma", description=__doc__)
