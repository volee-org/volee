"""What arrives by itself never takes the keyboard: a second launch form is typed while the
first agent starts.

volee runs in no multiplexer, where an agent that starts opens its screen inside volee. The
person launches one worker, opens the dialog again at once and goes on typing: when the
first worker starts, the form, its text and the keyboard are still theirs. Proved by the
form on the screen and by the transcript of the first worker, which got nothing of it.

    python3 journeys/typing_first.py
"""
import os

import journey as J
import nomux as N
from common import new_worker


def run(j):
    sandbox = j.sandbox.path
    j.env["CLAUDE_CONFIG_DIR"] = os.path.join(j.home, ".claude")
    j._write_wrapper()
    N.log_claude(j)
    j.require("the journey's daemon starts", j.start_daemon())
    ui = N.interface(j, cwd=sandbox)
    j.require("volee opens on its list", ui.sees("1 Tree", timeout=30))
    first = j.prefix + "-one"
    new_worker(j, ui, sandbox, first, "Reply with the single word ok. Use no tool.")
    ui.keys("Enter")
    j.require("it says that it starts", ui.sees("Starting " + first, timeout=5, every=0.1))

    # ---- the person does not wait -------------------------------------------------------
    ui.keys("Space", "a", "w")
    j.require("the dialog opens again", ui.sees("new", "● worker"))
    if ui.sees("▸ path", timeout=1):
        ui.type(sandbox)
        ui.keys("Tab")
    ui.keys("Tab")
    ui.type("typed-before")
    said = ui.sees(first + " started", timeout=60, every=0.2)
    ui.show("the first worker started while the form is typed")
    j.check("the bottom line says that it started", said)
    ui.type("-and-after")
    j.check("the form is still there, with all of what was typed",
            ui.sees("typed-before-and-after", "● worker"), ui.screen()[-900:])
    found = j.wait(lambda: N.find_session(j, first, sandbox), 60, 1)
    j.require("Claude Code lists the first worker", found)
    N.adopt_id(j, found)
    j.check("the first worker's screen did not open", not N.live_words(first)[0] in ui.screen())

    # ---- it opens when asked --------------------------------------------------------------
    ui.keys("Escape")
    j.check("esc closes the form", ui.lacks("● worker"))
    agent = J.Agent(j, first, found["sessionId"], None)
    j.require("the first worker answered", N.resting(j, first))
    j.check("and got nothing of what was typed in the form",
            not any("typed-before" in p or "and-after" in p for p in agent.prompts()),
            agent.prompts())
    ui.keys("/")
    ui.type(first)
    ui.keys("Enter")
    ui.keys("Enter")
    j.check("Enter opens it", N.opened(ui, first, 30))
    ui.keys(N.BACK)
    j.check("ctrl+q gives the list back", N.closed(ui, first))


if __name__ == "__main__":
    J.main("typing-first", run, sandbox="beta", description=__doc__)
