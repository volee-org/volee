"""The birds that come by themselves, as a screen saver does.

One haiku session, and a wait of a few seconds instead of minutes (`VOLEE_BIRDS_AFTER_MS`, which
every other journey sets to `0`: never). Left alone, volee shows the birds. The key that brings the
screen back does nothing else, even `q`, nor does what is typed with it; the same for a key held
down, the wheel, a click on List, two on a card, and, while a permission waits, `space a` at the
pace of a hand and a paste of several lines. They do not come over a
text being written. A request that arrives keeps them there, its bird calls, and `n` opens it: `1`
then Enter runs the command. `space u b` keeps "never", still kept after a restart, and what `config.lua` says
holds until one is chosen over it.

    python3 journeys/birds_by_themselves.py
"""
import json
import os
import time

import common as C
import journey as J
import livekit as K
import mousekit as M

WAIT = 5
BIRDS = " BIRDS "


def quiet(j, seconds):
    j.wait(lambda: False, seconds)


def bottom(ui):
    lines = [line for line in ui.screen().splitlines() if line.strip()]
    return lines[-1] if lines else ""


def paste(j, pane, text):
    """What a terminal sends when a person pastes: one bracketed paste."""
    j.tmux("set-buffer", "-b", "saver", text)
    j.tmux("paste-buffer", "-p", "-d", "-b", "saver", "-t", pane.window)


def first(j, ui, what, gesture):
    """The birds come, `gesture` is made: the tree is back, and nothing more happened."""
    j.require("the birds come before " + what,
              ui.sees("any key brings volee back", timeout=WAIT + 15), ui.screen())
    gesture()
    quiet(j, 0.6)
    screen = ui.screen()
    j.check(what + " only brings the screen back",
            "RAIL" in screen and C.shape(ui) == "tree" and "MENU" not in bottom(ui)
            and "esc close" not in screen and "volee-ended" not in screen, screen)


def leave(j, ui, times=4):
    """Quits, whatever is on screen: a key may only wake it."""
    for _ in range(times):
        ui.keys("Escape", pause=0.6)
        ui.keys("q", pause=1)
        if ui.sees("volee-ended 0", timeout=2):
            return True
    return False


def run(j):
    j.tmux("set-environment", "-g", "COLORTERM", "truecolor")
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.env["VOLEE_BIRDS_AFTER_MS"] = str(WAIT * 1000)
    j._write_wrapper()
    j.config("agents = { poll_interval = 2 },")
    j.require("the journey's daemon starts", j.start_daemon())
    agent = K.start_agent(j, "wren")
    j.require("the session rests at its prompt", K.rest(j, agent))

    ui = j.interface(cols=150, rows=44)
    j.require("volee lists it", ui.sees(agent.name[:18], "RAIL", timeout=60))
    C.to_tree(ui)
    j.require("left alone, the birds come", ui.sees(BIRDS, "any key brings volee back",
                                                    timeout=WAIT + 10), ui.screen())
    ui.show("nobody here")
    ui.keys("Escape", pause=1)
    # A session on its own has a frame of dashes, thick when it is selected.
    corner = C.on_view(ui, "┏╍ " + agent.name[:12])
    tab = M.find(ui, "List  v")
    j.require("the card, and List on the frame, are there", corner and tab, ui.screen())
    card = corner[0] + 4, corner[1] + 1

    def held():
        ui.keys("v", pause=0.45)
        for _ in range(25):
            ui.keys("v", pause=0.03)

    def wheel():
        for _ in range(6):
            M.send(ui, M.report(65, card))
            time.sleep(0.05)
    first(j, ui, "a key held down", held)
    first(j, ui, "the wheel", wheel)
    first(j, ui, "a click on List", lambda: M.click(ui, tab))
    first(j, ui, "a double click on a card", lambda: M.click(ui, card, times=2))
    j.require("the birds again", ui.sees(BIRDS, timeout=WAIT + 15), ui.screen())
    ui.type("qqv", pause=0.6)
    j.check("what is typed only brings the screen back: volee did not quit, the tree is still a tree",
            C.up(ui, timeout=5) and C.shape(ui) == "tree", ui.screen())
    quiet(j, 1)
    ui.keys("v")
    j.check("the next key does what it does", j.wait(lambda: C.shape(ui) == "list", 5), ui.screen())

    ui.keys("/")
    ui.type("wren")
    quiet(j, WAIT + 3)
    j.check("they do not come over a text", BIRDS not in ui.screen() and "wren" in ui.screen(),
            ui.screen())
    ui.keys("Escape")
    C.to_tree(ui)

    # ---- a request while nobody is there -------------------------------------------------------
    name = j.prefix + "-saver.txt"
    agent.pane.type("Use the Bash tool to run exactly this command, once: touch trials/{} . "
                    "Do nothing else, whatever the result.".format(name), pause=1)
    agent.pane.keys("Enter")
    j.require("the request is counted over the birds, and they stay",
              ui.sees(BIRDS, "1 FOR YOU", timeout=90), ui.screen())
    quiet(j, 3)
    j.check("they are still there", BIRDS in ui.screen(), ui.screen())
    ui.show("a request while nobody is there")
    file = os.path.join(j.sandbox.trials, name)

    def sequence():
        ui.keys("Space", pause=0.4)
        ui.keys("a", pause=0.4)
    first(j, ui, "space then a, at the pace of a hand", sequence)
    first(j, ui, "a paste of several lines", lambda: paste(j, ui, "1\ny\nq\nv\n"))
    quiet(j, 2)
    j.check("the permission still waits: nothing allowed it",
            not os.path.exists(file) and C.waiting(ui) == 1, ui.screen())
    j.require("the birds come back, with the request counted",
              ui.sees(BIRDS, "1 FOR YOU", timeout=WAIT + 15), ui.screen())
    ui.keys("n")
    j.require("n opens it", ui.sees("touch trials/" + name, timeout=10), ui.screen())
    quiet(j, WAIT + 2)
    j.check("nothing comes over it", ui.sees("touch trials/" + name, "1 Allow", timeout=2)
            and "any key brings" not in ui.screen(), ui.screen())
    j.require("1 then enter allows it", C.answer(ui, "1"), ui.screen())
    j.check("the command ran",
            j.wait(lambda: os.path.exists(os.path.join(j.sandbox.trials, name)), 40))
    if "╔═" in ui.screen():
        ui.keys("Escape")  # The window stays, on what became of the answer.
    j.check("esc: the screen that was there is back",
            ui.sees("RAIL", timeout=8) and C.shape(ui) == "tree", ui.screen())
    j.require("the agent rests", K.rest(j, agent))
    j.require("left alone again, they come", ui.sees(BIRDS, timeout=WAIT + 15), ui.screen())
    ui.keys("Escape", pause=1)

    # ---- never ---------------------------------------------------------------------------------
    ui.keys("Space", "u", "b")
    j.require("space u b offers the waits", ui.sees("birds by themselves", "after 30 minutes",
                                                    "never", timeout=5), ui.screen())
    ui.show("the waits")
    ui.keys("Down", "Down", "Down", "Enter")
    kept = os.path.join(j.config_dir, "tui.json")

    def written():
        try:
            with open(kept) as file:
                return json.load(file).get("birds_after")
        except (OSError, ValueError):
            return None
    j.check("tui.json keeps it", j.wait(lambda: written() == "never", 5), str(written()))
    quiet(j, WAIT + 3)
    j.check("never is never", BIRDS not in ui.screen(), ui.screen())
    j.require("q quits", leave(j, ui))
    ui = j.interface(cols=150, rows=44)
    j.require("volee again", ui.sees("RAIL", timeout=30), ui.screen())
    quiet(j, WAIT + 3)
    j.check("still never after a restart", BIRDS not in ui.screen(), ui.screen())
    j.require("q quits again", leave(j, ui))

    j.config("agents = { poll_interval = 2 }, birds_after = 1,")
    ui = j.interface(cols=150, rows=44)
    j.require("with birds_after in config.lua, they come",
              ui.sees("any key brings volee back", timeout=WAIT + 30), ui.screen())
    ui.keys("Escape", pause=1)
    ui.keys("Space", "u", "b")
    j.check("and the window says who decides", ui.sees("config.lua sets birds_after = 1",
                                                       timeout=5), ui.screen())
    ui.keys("Escape")
    j.check("q quits at the end", leave(j, ui), bottom(ui))


if __name__ == "__main__":
    J.main("birds-by-themselves", run, sandbox="gamma", description=__doc__)
