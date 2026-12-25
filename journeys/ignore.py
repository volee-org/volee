"""Ignoring a project: Z on a session's card, the projects window (P), and z to take it back.

One real idle Claude Code session runs in the sandbox. A person puts the cursor on its
card and presses Z: volee names the project and says what will happen, and does nothing
until `y`. After the yes, the project is in the list volee keeps (`ignored-projects.json`
in its state) and the session is gone from the screen; the window of `P` lists it as
ignored, and `z` there takes it back. Nothing is written in a repository, and the
account's settings are never touched. Proved by the screen and the disk.

    python3 journeys/ignore.py
"""
import hashlib
import json
import os
import time

import journey as J


def digest(path):
    try:
        with open(path, "rb") as file:
            return hashlib.sha256(file.read()).hexdigest()
    except OSError:
        return None


def run(j):
    box = j.sandbox
    real = digest(J.ACCOUNT_SETTINGS)
    kept = os.path.join(j.state_dir, "ignored-projects.json")

    def ignored():
        try:
            return [p["path"] for p in json.loads(J.read_text(kept) or "{}").get("ignored", [])]
        except (json.JSONDecodeError, KeyError):
            return []

    j.require("the journey's daemon starts", j.start_daemon())
    agent = j.agent("seen", hooks=True)
    ui = j.interface(cwd=box.path)
    name = os.path.basename(box.path)
    j.require("the session is on the screen", ui.sees(name, timeout=30))
    ui.show("before")

    ui.keys("Z")
    j.require("Z names the project and says what happens",
              ui.sees("ignore the project " + name, "hidden", "y ignore"))
    ui.show("the confirmation")
    j.check("nothing is kept before the yes", not ignored())
    ui.keys("Escape")
    j.check("Escape changes nothing", not ignored() and ui.sees(name))

    ui.keys("Z")
    ui.keys("y")  # Not at once: the question is looked at first.
    j.require("after the yes the project is in volee's list",
              j.wait(lambda: any(os.path.realpath(p) == os.path.realpath(box.path)
                                 for p in ignored()), 15), str(ignored()))
    j.check("its session is gone from the screen",
            j.wait(lambda: "no session open" in ui.screen(), 15), ui.screen()[:600])
    time.sleep(2)  # The daemon's answer is a window that says it; a key closes it.
    ui.keys("Escape")
    ui.keys("P")
    j.require("P lists the ignored project", ui.sees("projects", name, "z take back"))
    ui.show("the projects window")
    ui.keys("z")
    j.require("z takes it back: the list is empty again",
              j.wait(lambda: not ignored(), 15), str(ignored()))
    ui.keys("Escape")
    j.require("the session comes back on the screen", ui.sees(name, timeout=30))
    j.check("the account's settings did not change", J.account_left_alone(real))
    j.check("no hooks were written in the sandbox",
            J.read_text(box.hooks_file) == box.hooks_before)


if __name__ == "__main__":
    J.main("ignore", run, sandbox="beta", description=__doc__)
