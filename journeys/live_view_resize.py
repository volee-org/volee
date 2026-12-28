"""Live view of a Rex pane: the pane is made as big as the view, and given back (ADR 0026).

A real haiku session runs in a Rex session no client displays (80x24, no owner), and volee in
another one, which the journey sets to 100x30 and then 190x50 (Rex applies a size to a
pane nobody owns). Enter opens the view: Rex reports the agent's pane at the size of the inside
of the window, then, after `f`, of the whole screen, owned by volee; a key reaches the agent. `ctrl+q`
gives the pane back at 80x24 with no owner, and the agent is still there. The pane is read
from Rex (`terminal.size`), never from volee.

    python3 journeys/live_view_resize.py
    VOLEE_R4_TAG=before VOLEE_R4_CAPTURES=<folder> python3 journeys/live_view_resize.py --volee <old binary>

With `VOLEE_R4_CAPTURES` the screen of volee is written to `<folder>/R4-<tag>-<WxH>.txt`.
With the tag `before` (a volee older than ADR 0026) the sizes are recorded, not asserted.
"""
import json
import os

import journey as J
import livekit as K
import nomux as N

TAG = os.environ.get("VOLEE_R4_TAG", "after")
CAPTURES = os.environ.get("VOLEE_R4_CAPTURES")
SIZES = ((100, 30), (190, 50))


def terminal(j, pane, method, args=None):
    """A terminal method of a pane, asked of Rex; the reply as a dictionary."""
    payload = json.dumps({"session_id": pane.session, "block_id": pane.block, "args": args or {}})
    done = j.run(["rex", "api", "call", "-s", pane.session,
                  "com.superlogical.terminal." + method, payload], env=j.person)
    try:
        return json.loads(done.stdout or "{}")
    except json.JSONDecodeError:
        return {}


def size_of(j, pane):
    """(columns, rows, owner) of a pane, as Rex says."""
    now = terminal(j, pane, "size")
    return now.get("columns"), now.get("rows"), now.get("owner")


def inside(columns, rows):
    """The room of the agent's screen in its window: 95 % of the screen over the bottom line,
    without the frame."""
    return columns * 95 // 100 - 2, (rows - 1) * 95 // 100 - 2


def save(name, text):
    if CAPTURES:
        os.makedirs(CAPTURES, exist_ok=True)
        with open(os.path.join(CAPTURES, "R4-{}-{}.txt".format(TAG, name)), "w", encoding="utf-8") as file:
            file.write(text)


def run(j):
    strict = TAG != "before"
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.require("the journey's daemon starts", j.start_daemon())
    agent = K.start_agent(j, "resize", rex=True)
    j.require("the session rests at its prompt", K.rest(j, agent))
    ui = K.start_ui(j, True)
    j.require("volee lists the agent", ui.sees(agent.name, timeout=40))

    start = size_of(j, agent.pane)
    j.check("the agent's pane starts at 80x24 with no owner (Rex)", start == (80, 24, None), start)

    for columns, rows in SIZES:
        name = "{}x{}".format(columns, rows)
        terminal(j, ui, "resize", {"columns": columns, "rows": rows})
        j.require("volee's window is " + name,
                  j.wait(lambda: size_of(j, ui)[:2] == (columns, rows), 10))
        j.require("volee lists the agent at " + name, ui.sees(agent.name, timeout=20))
        j.require("Enter opens its live view", K.open_view(j, ui, agent))
        # An older volee has no window: its view is the whole screen from the start.
        wanted = inside(columns, rows) if strict else (columns, rows - 2)
        j.wait(lambda: size_of(j, agent.pane)[:2] == wanted, 10)
        during = size_of(j, agent.pane)
        j.say("pane during the view at {}: {}".format(name, during))
        save(name, ui.screen())
        if strict:
            j.check("while the view is open Rex has the pane at the size of the inside of the "
                    "window, " + name, during[:2] == wanted, (during, wanted))
            j.check("and volee owns the block", during[2] is not None, during)
            j.check("the view shows no frame note", not ui.sees("its pane is smaller", timeout=1)
                    and "part of its screen" not in ui.screen())
            ui.keys("f")
            j.check("f gives it the whole screen, and the pane follows, " + name,
                    j.wait(lambda: size_of(j, agent.pane)[:2] == (columns, rows - 2), 10),
                    size_of(j, agent.pane))
            ui.keys("f")
            j.check("f again gives the window back, and the pane follows, " + name,
                    j.wait(lambda: size_of(j, agent.pane)[:2] == wanted, 10),
                    size_of(j, agent.pane))
            j.require("i writes to the agent", N.write(ui, agent.name))
            text = "Reply OK only, no tools. Tag size" + str(columns)
            ui.type(text)
            ui.keys("Enter")
            j.check("a key still reaches the agent at " + name, K.submitted(j, agent, text))
            j.require("the agent answers", K.rest(j, agent))
        if strict:
            N.leave(ui, agent.name)
        else:
            ui.keys("ctrl+q")
        j.wait(lambda: size_of(j, agent.pane)[:2] == (80, 24), 10)
        after = size_of(j, agent.pane)
        j.say("pane after ctrl+q at {}: {}".format(name, after))
        if strict:
            j.check("ctrl+q gives the pane back at 80x24 with no owner ({})".format(name),
                    after == (80, 24, None), after)
            j.check("and the agent is still there", agent.listed() is not None)


if __name__ == "__main__":
    J.main("live-view-resize", run, sandbox="gamma", description=__doc__, rex=True)
