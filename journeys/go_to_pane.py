"""Go to the pane (`p`): it switches only inside the multiplexer volee runs in.

Real haiku sessions run in tmux windows and in Rex sessions of the journey. With volee in
tmux and the agent in tmux (same server), `p` switches the tmux client to the agent's
window. With volee in tmux and the agent in Rex, `p` says in one line why it does not
apply. With volee in Rex: in the same session `p` focuses the agent's pane; in another
session Rex is asked to show it, which needs Remote Control, off here, and volee says so
and names the session to open. Proved by what the multiplexers say (the window a client
shows, the block that has the focus), never by an agent's words.

    python3 journeys/go_to_pane.py
"""
import os

import journey as J
import livekit as K


def select(ui, agent, rex=False):
    """Selects the agent in the list by filter, and leaves the filter."""
    K.clear_filter(ui)
    ui.keys("/")
    ui.type(agent.name)
    ui.keys("Enter")
    return ui.sees(agent.name[:12])


def lists(ui, agent):
    """Whether the list shows the agent, once the filter of an earlier look is cleared."""
    K.clear_filter(ui)
    return ui.sees(agent.name[:12], timeout=40)


def run(j):
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.require("the journey's daemon starts", j.start_daemon())

    # ---- volee in tmux, the agent in tmux ---------------------------------------------
    there = K.start_agent(j, "tmux")
    j.require("the tmux agent rests", K.rest(j, there))
    ui = K.start_ui(j)
    j.require("volee lists it", ui.sees(there.name, timeout=40))
    client = K.Client(j)
    client.show(ui)
    j.require("the tmux client shows volee's window", j.wait(lambda: client.window() == ui.window, 10))
    j.require("it is selected", select(ui, there))
    j.check("the bottom line offers `p view in tmux`", ui.sees("p view in tmux"))
    ui.keys("p")
    j.check("p says it is on screen", ui.sees("is on screen", "tmux · session j"))
    j.check("and the tmux client now shows the agent's window, not volee's",
            j.wait(lambda: client.window() == there.pane.window, 10), client.window())
    ui.keys("Escape")
    client.close()

    # ---- volee in tmux, the agent in Rex ---------------------------------------------------
    elsewhere = K.start_agent(j, "rexone", rex=True)
    j.require("the Rex agent rests", K.rest(j, elsewhere))
    j.require("volee lists it", lists(ui, elsewhere))
    j.require("it is selected", select(ui, elsewhere))
    before = K.rex_focused(j, elsewhere.pane.session)
    ui.keys("p")
    j.check("p says why it does not apply, in one line: volee runs in tmux, the agent in Rex",
            ui.sees("Not in your multiplexer", "runs in tmux, the agent is in Rex."))
    lines = [line for line in ui.screen().splitlines() if "Not in your multiplexer" in line]
    j.check("one line", len(lines) == 1, lines)
    j.check("and it did not touch the Rex pane's focus",
            K.rex_focused(j, elsewhere.pane.session) == before)

    # ---- volee in Rex, the agent in another Rex session ----------------------------------------
    rex_ui = K.start_ui(j, rex=True)
    j.require("volee in Rex lists it", lists(rex_ui, elsewhere))
    j.require("it is selected", select(rex_ui, elsewhere, rex=True))
    shown_before = K.rex_app_shows(j, elsewhere.pane.session)
    rex_ui.keys("p")
    j.check("p focuses the pane but says Rex did not switch sessions",
            rex_ui.sees("Pane focused, but Rex did not switch sessions."))
    shown_after = K.rex_app_shows(j, elsewhere.pane.session)
    # Rex's reason depends on a fact outside volee, which this journey reads the way volee
    # does (a connected Rex app that lists the session): when the app shows the session, Rex
    # refuses because Remote Control is off; when no app lists it yet, volee says no app
    # shows it. Either way it names the session to open.
    said = "".join(ch for ch in rex_ui.screen() if ch.isalnum() or ch == "-")
    asked_rex = "remotecontrol" in said.lower()
    no_app = "norexappshowsthissession" in said.lower()
    if shown_before and shown_after:
        right = asked_rex
    elif not shown_before and not shown_after:
        right = no_app
    else:
        right = asked_rex or no_app  # the app's list changed meanwhile
    j.check("it gives the reason that fits what the Rex app lists (app lists the session: "
            "{}/{}), and which session to open".format(shown_before, shown_after),
            right and "Openthesession" in said, rex_ui.screen())
    j.check("the session to open is the agent's",
            "rc-test-journey-{}-agent-rexone".format(j.id) in said)
    rex_ui.keys("Escape")

    # ---- volee in Rex, the agent in the same session ------------------------------------------------
    near = K.start_agent(j, "rexsame", rex=True, into=rex_ui)
    j.require("the same-session agent rests", K.rest(j, near))
    j.require("volee lists it", lists(rex_ui, near))
    j.require("it is selected", select(rex_ui, near, rex=True))
    j.require("volee's pane has the focus first",
              j.wait(lambda: K.rex_focused(j, rex_ui.session) == rex_ui.block, 10),
              K.rex_focused(j, rex_ui.session))
    rex_ui.keys("p")
    j.check("p says it is on screen", rex_ui.sees("is on screen"))
    j.check("and the agent's pane has the focus now",
            j.wait(lambda: K.rex_focused(j, rex_ui.session) == near.pane.block, 10),
            K.rex_focused(j, rex_ui.session))
    rex_ui.keys("Escape")
    ui.keys("Escape")
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("go-to-pane", run, sandbox="gamma", description=__doc__, rex=True)
