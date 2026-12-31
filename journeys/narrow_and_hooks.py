"""Narrow terminal and silent hooks: the rail is a panel under 100 columns, and a session whose
hooks go to a port no daemon listens on is told why.

volee runs in 90 columns. The rail is not on screen: `tab` opens it as a panel, `tab` and
`esc` close it. A real haiku session whose project settings send their hooks
to a port nobody listens on asks for a permission in its own terminal: volee cannot hold it,
and says why on its card (`o`), with the port the hooks use, the port of the daemon and the command to run
(`volee agents setup`). Proved by the process table, the transcript and the
settings file, never by what the agent says.

    python3 journeys/narrow_and_hooks.py
"""
import json
import os
import re

import common as C
import journey as J
import nomux as N

PROMPT = ("Use the Bash tool to run exactly this command, once: touch trials/{} . "
          "Do nothing else, whatever the result.")


def run(j):
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.config()
    j.require("the journey's daemon starts", j.start_daemon())
    name = j.prefix + "-silent.txt"
    dead = J.free_port()
    while dead == j.port:
        dead = J.free_port()

    # The project's hooks are of the earlier format: `http` hooks to a port nobody
    # listens on (a command hook finds the daemon by itself and has no port). The
    # harness gives the file back as it was.
    J.write_text(j.sandbox.hooks_file, json.dumps({"hooks": {"PermissionRequest": [{"hooks": [
        {"type": "http", "url": "http://127.0.0.1:{}/hooks/PermissionRequest".format(dead),
         "headers": {"Authorization": "Bearer none"}, "timeout": 5}]}]}}))
    j.check("the project's settings name a dead port, and the daemon's is not among them",
            ":{}/".format(dead) in J.read_text(j.sandbox.hooks_file)
            and ":{}/".format(j.port) not in J.read_text(j.sandbox.hooks_file))

    ui = j.interface(cols=90, rows=30)
    j.require("volee is up", C.up(ui) and C.joined(ui) and ui.sees("no agent yet"))
    ui.show("90 columns, nobody yet")
    j.check("under 100 columns the rail is not drawn: no RAIL frame", ui.lacks("RAIL", timeout=2))

    # No hooks of its own: only what the project's settings say.
    agent = j.agent("silent", PROMPT.format(name), hooks=False)
    j.require("volee lists the session", ui.sees(agent.name[:14], timeout=60))
    # Claude Code 2.1.348 writes the tool call to the transcript only once it is answered:
    # what a person sees, the question in the terminal, is what proves the wait.
    j.check("the session waits for a permission in its own terminal: the command has not run",
            j.wait(lambda: "Do you want to proceed?" in agent.pane.screen(), 90, 1)
            and not os.path.exists(os.path.join(j.sandbox.trials, name)))
    j.check("the daemon stored no hook event for it", j.events(agent.session_id) == [])

    # The rail panel: `tab` opens it, and the status line names `esc` to close it.
    j.require("the agent is on the list", C.find(ui, agent.name), ui.screen())
    ui.keys("Escape", "Escape")
    j.check("esc opens nothing", ui.lacks("RAIL", timeout=2))
    ui.keys("Tab")
    j.check("tab opens the rail panel (under 100 columns)", ui.sees("RAIL", timeout=5))
    j.check("the status line names esc to close it, tab opened it", ui.sees("esc close"))
    ui.show("the rail panel opened by tab")
    ui.keys("Escape")
    j.check("the key it names, esc, closes the panel", ui.lacks("RAIL", timeout=5))
    ui.keys("Tab")
    j.check("tab opens it again", ui.sees("RAIL", timeout=5))
    ui.keys("Tab")
    j.check("tab closes it", ui.lacks("RAIL", timeout=5))
    ui.keys("Tab")
    j.check("and opens it once more", ui.sees("RAIL", timeout=5))
    ui.keys("Enter")
    j.check("↵ closes it with the agent chosen", ui.lacks("RAIL", timeout=5))
    j.check("and does not open the live view", N.mode(ui) is None)

    # The lead. Under 100 columns there is no panel: its card says it.
    ui.keys("o")
    j.check("its card says the session waits in its terminal",
            ui.sees("Waits for", "in its terminal", timeout=60))
    j.check("it says its hooks do not reach volee, with both ports",
            j.wait(lambda: "hooks do not reach volee: they post to port {}, the daemon listens on {}."
                   .format(dead, j.port) in " ".join(re.sub("[║┃]", " ", ui.screen()).split()), 30),
            ui.screen())
    shown = ui.screen()
    j.check("and the command to run",
            "volee agents setup" in shown)
    j.check("and what to do next, whole: it joins at its next turn, no restart",
            "at its next turn" in shown and "restart" not in shown,
            [l for l in shown.splitlines() if "doctor" in l])
    ui.show("the lead")
    # The card may count the context of the session, in tokens (`ctx  29k tokens`): that line is not
    # the header of the settings file, and comes or not with the first turn of the model.
    shown = re.sub(r"\bctx\s+\S+ tokens\b", "", ui.screen().lower())
    j.check("the token in the settings file is not shown",
            "bearer" not in shown and "token" not in shown.replace("token-", ""),
            [line for line in shown.splitlines() if "token" in line or "bearer" in line])
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("narrow-and-hooks", run, sandbox="alpha", description=__doc__)
