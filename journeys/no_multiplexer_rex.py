"""With a multiplexer nothing changes: the same trip as `no_multiplexer`, volee in Rex.

A worker started with `+` opens in a new tab of volee's Rex session, as before (a window more
in the session, a claude process under its name, nothing of it in volee's frame). A background
session that has no pane (`claude --bg`) opens in volee by Enter, shown by `claude attach` in
the terminal volee holds, and `ctrl+q` gives the list back with the session still alive.

    python3 journeys/no_multiplexer_rex.py
"""
import json
import os

import journey as J
import livekit as K
import nomux as N
from common import new_worker

IDLE = "Reply with exactly one word: ok. Do not use any tool."


def windows(j, session):
    done = j.run(["rex", "window", "ls", "-s", session, "--json"], env=j.person)
    try:
        return json.loads(done.stdout)["windows"]
    except (ValueError, KeyError):
        return []


def run(j):
    sandbox = j.sandbox.path
    j.require("the journey's daemon starts", j.start_daemon())
    ui = K.start_ui(j, rex=True)
    session = j.rex_sessions[-1]
    j.require("volee is up in Rex", ui.sees("1 Tree", timeout=40))

    # ---- a worker: a tab of the Rex session, as before ---------------------------------------
    before = len(windows(j, session))
    worker = j.prefix + "-w"
    new_worker(j, ui, sandbox, worker, "Reply with the single word ok. Use no tool.")
    ui.keys("Enter")
    found = j.wait(lambda: N.find_session(j, worker, sandbox), 90, 1)
    j.require("Claude Code lists the worker", found)
    N.adopt_id(j, found)
    j.check("it opened in a new tab of the Rex session",
            j.wait(lambda: len(windows(j, session)) > before, 30),
            "{} window(s) before, {} now".format(before, len(windows(j, session))))
    j.check("and not in volee: no agent screen in volee's frame, no `claude attach` under it",
            "keys go to " + worker not in ui.screen() and not N.held_by_volee(j, found), ui.screen()[-300:])
    j.check("the old refusal is not on the screen", N.OLD_REFUSAL not in ui.screen())

    # ---- a session with no pane: it opens in volee --------------------------------------------------
    name = j.prefix + "-bg"
    made = j.run([os.path.join(j.workdir, "bin", "claude"), "--bg", "--model", j.model,
                  "--name", name, "--permission-mode", "acceptEdits", "--setting-sources",
                  "project,local", "--settings", j.hook_settings(), "--", IDLE],
                 cwd=sandbox)
    j.require("claude --bg backgrounds the session", made.returncode == 0
              and "backgrounded" in made.stdout, made.stdout + made.stderr)
    session_bg = j.wait(lambda: N.find_session(j, name, sandbox), 90, 1)
    j.require("Claude Code lists it as a background session", session_bg)
    N.adopt_id(j, session_bg)
    N.check_run_daemon(j)
    j.require("it finishes its turn", N.resting(j, name))
    K.clear_filter(ui)
    ui.keys("/")
    ui.type(name)
    ui.keys("Enter")
    j.require("volee lists it", ui.sees(name, timeout=40))
    ui.keys("Enter")
    j.check("Enter opens it in volee: Claude Code's screen is in its frame",
            N.opened(ui, name, 60))
    j.check("a `claude attach` runs under volee's process: volee holds the terminal",
            j.wait(lambda: N.held_by_volee(j, session_bg), 30),
            N.attach_report(j, session_bg))
    ui.show("the background session in volee, in Rex")
    ui.keys(N.BACK)
    j.check("ctrl+q gives the list back", N.closed(ui, name))
    j.check("the session lives", N.session_alive(j, name))
    j.check("and the `claude attach` is gone", j.wait(lambda: not N.attach_processes(session_bg), 20))
    ui.keys("Escape")
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("no-multiplexer-rex", run, sandbox="gamma", description=__doc__, rex=True)
