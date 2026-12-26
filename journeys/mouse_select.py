"""Selecting text with the mouse: in volee's screens and over an agent.

The mouse is a person's: reports written to the terminal volee runs in. What is copied goes to
a file of the run, by `mouse.copy`, and what is opened to another, by `mouse.open`: the
person's clipboard and browser are never touched.

    python3 journeys/mouse_select.py
"""
import os
import time

import journey as J
import livekit as K
import mousekit as M

ADDRESS = "https://example.com/a?b=1&c=$(id)"
WIDE = "deux 漢字 é"


def got(path):
    return J.read_text(path) if os.path.exists(path) else None


def copied(j, expected, act):
    """Whether `act` puts exactly `expected` in the clipboard of the run."""
    J.write_text(j.copied, "(nothing)")
    act()
    j.wait(lambda: got(j.copied) == expected, 5, 0.1)
    return got(j.copied) == expected, repr(got(j.copied))


def lit(pane):
    """Whether some cells are shown reversed."""
    return "\x1b[7m" in pane.ansi() or ";7m" in pane.ansi() or "\x1b[7;" in pane.ansi()


def run(j):
    j.require("the journey's daemon starts", j.start_daemon())
    agent = K.start_agent(j, "one")
    j.require("the agent rests", K.rest(j, agent))
    ui = j.interface(cols=100, rows=30)
    name = agent.name
    j.require("volee lists the agent", ui.sees(name[:12], timeout=40))

    # ---- volee's own screens --------------------------------------------------------------
    ui.keys("2")
    j.require("All shows it", j.wait(lambda: M.find(ui, name), 10))
    x, y = M.find(ui, name)
    j.check("a drag copies the letters it covers",
            *copied(j, name[:6], lambda: M.drag(ui, (x, y), (x + 5, y))))
    j.check("volee says so in one word", ui.sees("copied", timeout=3))
    ui.keys("Escape")
    j.check("a double click copies the word, whole",
            *copied(j, name, lambda: M.click(ui, (x + 2, y), times=2)))
    time.sleep(0.6)
    J.write_text(j.copied, "(nothing)")
    M.click(ui, (x + 2, y))
    j.check("a click still selects the agent, and copies nothing",
            got(j.copied) == "(nothing)" and ui.sees(name), repr(got(j.copied)))
    J.write_text(j.copied, "")
    M.drag(ui, (x, y), (99, 29))
    text = got(j.copied) or ""
    j.check("a drag out of the panel stays in it, without its frame",
            name in text and not any(c in text for c in "┃│║╮╯┓┛╗╝"), repr(text[:200]))

    ui.keys("Escape")
    M.press(ui, (x, y))
    M.move(ui, (x + 5, y))
    j.check("the text is lit while the button is down", j.wait(lambda: lit(ui), 3, 0.1))
    before = ui.screen()
    ui.keys("4")
    j.check("a key pressed meanwhile only lets go of it",
            j.wait(lambda: not lit(ui), 3, 0.1) and M.find(ui, name) is not None, before[-200:])
    M.release(ui, (x + 5, y))
    ui.keys("Escape")

    # ---- over the agent -------------------------------------------------------------------
    j.require("Enter opens the agent in volee", K.open_view(j, ui, agent))
    typed = WIDE + " " + ADDRESS + " fin"
    ui.type(typed)
    j.require("the agent shows what is typed", j.wait(lambda: M.find(ui, ADDRESS), 10))
    ui.show("what is typed, in the agent's prompt")
    # The screen of the agent may move between two gestures: a place is read before each.
    place = lambda right=0, of=WIDE: (M.find(ui, of)[0] + right, M.find(ui, of)[1])
    j.check("a drag over the agent copies its text, wide characters whole",
            *copied(j, WIDE, lambda: M.drag(ui, place(), place(M.width(WIDE) - 1))))
    j.check("a double click copies the address, whole",
            *copied(j, ADDRESS, lambda: M.click(ui, place(9, ADDRESS), times=2)))
    time.sleep(0.6)
    ok, seen = copied(j, None, lambda: M.click(ui, place(), times=3))
    j.check("a triple click copies the line", typed in seen, seen)
    time.sleep(0.6)

    M.click(ui, place(3, ADDRESS))
    j.check("a click alone opens nothing", got(j.opened) is None, got(j.opened))
    M.click(ui, place(3, ADDRESS), modifier=M.CTRL)
    j.check("ctrl+click opens the address, as one argument that no shell read",
            j.wait(lambda: got(j.opened) == ADDRESS + "\n", 5, 0.1), repr(got(j.opened)))
    j.check("volee says which", ui.sees("opened " + ADDRESS, timeout=3))
    M.click(ui, place(), modifier=M.CTRL)
    j.check("ctrl+click on another word opens nothing", ui.sees("no web address here", timeout=3)
            and got(j.opened) == ADDRESS + "\n", repr(got(j.opened)))

    # ---- a program of the agent that reads the mouse itself ---------------------------------
    for _ in range(3):
        ui.keys("ctrl+u")
    ui.keys("ctrl+q")
    j.check("ctrl+q gives the list back", ui.lacks("keys go to " + name))
    j.check("nothing of the mouse reached the agent",
            not [p for p in agent.prompts() if "[<" in p], agent.prompts())


if __name__ == "__main__":
    J.main("mouse-select", run, sandbox="alpha", description=__doc__)
