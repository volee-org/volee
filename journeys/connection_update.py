"""Connection update: a connection written by volee 0.19.1 is offered one update, once.

The run's own Claude Code account holds the hooks as 0.19.1 wrote them (one more `PreToolUse`
entry, the one that held a question). A person starts volee and is asked "Update the Claude
Code connection?". Nothing is written until Enter: other keys leave the file as it is, and so
does `esc`, which asks again at the next start. `n` is remembered: the next start does not
ask, and `volee agents status` still says it is outdated. Enter writes the new hooks, takes
the old entry out and leaves what is not volee's. Proved by the screen and the digest of the
account file of the run, never the person's own.

    python3 journeys/connection_update.py

`VOLEE_JOURNEY_CAPTURES=<folder>` keeps the screens of the question at 80x24 and 100x30.
"""
import hashlib
import json
import os
import time

import journey as J

QUESTION = "Update the Claude Code connection?"
FOREIGN = {"hooks": [{"type": "command", "command": "echo not-volee-" + "keep"}]}


def digest(path):
    try:
        with open(path, "rb") as file:
            return hashlib.sha256(file.read()).hexdigest()
    except OSError:
        return None


def keep(name, screen):
    folder = os.environ.get("VOLEE_JOURNEY_CAPTURES")
    if folder:
        os.makedirs(folder, exist_ok=True)
        J.write_text(os.path.join(folder, name),
                     "\n".join(line.rstrip() for line in screen.splitlines()).rstrip() + "\n")


def run(j):
    j.require("the journey's daemon starts", j.start_daemon())
    done = j.volee("agents", "setup")
    j.require("the run's own account is connected", done.returncode == 0, done.stdout + done.stderr)
    account = j.account_file()
    # The connection as 0.19.1 wrote it: the entry that held a question, and one of someone else's.
    settings = json.loads(J.read_text(account))
    command = [c for entry in settings["hooks"]["PreToolUse"] for h in entry["hooks"]
               for c in [h["command"]]][0].replace(" hook PreToolUse", " hook decide AskUserQuestion")
    settings["hooks"]["PreToolUse"].append({"matcher": "AskUserQuestion", "hooks": [
        {"type": "command", "command": command, "timeout": 1215}]})
    settings["hooks"]["Stop"].append(FOREIGN)
    J.write_text(account, json.dumps(settings, indent=2) + "\n")
    old = digest(account)

    def status():
        done = j.volee("agents", "status", "--agent", "claude")
        return done.stdout + done.stderr

    j.check("`volee agents status` says it is outdated and how to update it",
            "outdated" in status() and "agents setup" in status(), status())
    j.check("and reading it wrote nothing", digest(account) == old)

    # Start 1, at 80x24: asked; other keys and esc leave the file alone.
    ui = j.interface(cols=80, rows=24)
    j.require("volee asks to update the connection", ui.sees(QUESTION, timeout=30), ui.screen()[-300:])
    keep("R5-update-80x24.txt", ui.screen())
    j.check("it says what Enter and n do", ui.sees("[Enter] yes", "[n] no"))
    ui.keys("y", "Space", "x")
    j.check("other keys do not answer it", ui.sees(QUESTION))
    j.check("and the account file is as it was", digest(account) == old)
    ui.keys("Escape")
    j.check("esc closes it", ui.lacks(QUESTION))
    j.check("and the account file is as it was", digest(account) == old)
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))

    # Start 2, at 100x30: esc asked "later", so it comes back; n is remembered.
    ui = j.interface(cols=100, rows=30)
    j.require("esc was only 'later': it asks again", ui.sees(QUESTION, timeout=30))
    keep("R5-update-100x30.txt", ui.screen())
    time.sleep(1)  # The question opens by itself: its keys wait for half a second.
    ui.keys("n")
    j.check("n closes it", ui.lacks(QUESTION))
    j.check("and the account file is as it was", digest(account) == old)
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))
    ui = j.interface(cols=100, rows=30)
    j.require("volee starts", ui.sees("VOLEE", timeout=30))
    j.check("after n it does not ask again", ui.lacks(QUESTION, timeout=6))
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))
    j.check("`volee agents status` still says it is outdated", "outdated" in status(), status())
    j.check("and the account file is still as it was", digest(account) == old)

    # Start 3: the mark taken away, Enter writes.
    os.remove(os.path.join(j.state_dir, "connection-update-declined"))
    ui = j.interface(cols=100, rows=30)
    j.require("asked again with no mark", ui.sees(QUESTION, timeout=30))
    time.sleep(1)  # The question opens by itself: its keys wait for half a second.
    ui.keys("Enter")
    j.check("Enter says what it did", ui.sees("Claude Code connection", "Connected", timeout=20),
            ui.screen()[-400:])
    j.check("and the account file changed", j.wait(lambda: digest(account) != old, 10))
    after = J.read_text(account)
    j.check("the entry that held a question is gone", "decide AskUserQuestion" not in after)
    j.check("what is not volee's is still there", "not-volee-keep" in after)
    j.check("`volee agents status` says current", "current" in status(), status())
    ui.keys("Escape")
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))
    ui = j.interface(cols=100, rows=30)
    j.require("volee starts", ui.sees("VOLEE", timeout=30))
    j.check("a current connection is never asked about", ui.lacks(QUESTION, timeout=6))
    ui.keys("q")


if __name__ == "__main__":
    J.main("connection-update", run, description=__doc__)
