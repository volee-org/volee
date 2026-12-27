"""Work nobody took is put away by the person, and its branch stays.

A lead (haiku, linked by the person) launches a mission that one agent does; it commits a
file. The person ends both, the lead by `/exit`: volee does not start it again to read the
report on its worker, which waits for it. The mission stays in the list. The person finds it, reads what setting it aside does (`space a z`), first with a
file nobody else has, which keeps it, then for real: its worktree goes, its branch stays at
the same commit, its mission closes, its line leaves, and the command of the Journal brings it back. An agent
that asks for the same is refused by the daemon. Proved by the screen, git and the disk.

    python3 journeys/set_aside.py
"""
import json
import os
import socket
import time

import journey as J
from common import listed, state

SIZES = ((80, 24), (100, 30), (190, 50))


def call(j, method, params):
    """What a program of the machine can send to the daemon, without the interface."""
    with socket.socket(socket.AF_UNIX) as link:
        link.settimeout(60)
        link.connect(j.socket)
        link.sendall((json.dumps({"jsonrpc": "2.0", "id": 1, "method": method,
                                  "params": params}) + "\n").encode())
        with link.makefile() as answers:
            for line in answers:
                said = json.loads(line)
                if said.get("id") == 1:
                    return said
    return {}


def run(j):
    git, path = j.sandbox.git, j.sandbox.path
    name = j.prefix + "-solo"
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", ui.sees("1 Tree"))
    boss = j.agent("boss", "Reply with the single word ready.")
    j.require("the lead rests", j.wait(boss.resting, 90, 1))
    j.require("it is linked as a lead", j.wait(
        lambda: j.volee("link", boss.session_id, "lead").returncode == 0, 30, 2))
    task = ("Create the file trials/{0}.txt containing ok, run git add trials/{0}.txt and "
            "git commit -m 'feat: add ok'. Nothing else.").format(name)
    made = j.run([j.command, "launch", "worker", path, name, task, "--model", "haiku",
                  "--effort", "low"], env=dict(j.env, CLAUDE_CODE_SESSION_ID=boss.session_id))
    j.require("the lead launches a worker, with no mission", made.returncode == 0,
              made.stdout + made.stderr)
    found = j.wait(lambda: listed(j).get(name), 120, 2)
    j.require("volee lists it under its lead", found and j.wait(
        lambda: listed(j)[name].get("parent") == boss.session_id, 30, 1), listed(j).get(name))
    j.ids.append(found["session_id"])
    j._write_allowed()
    tree = os.path.join(path, ".claude", "worktrees", name)
    branch = "mission/" + name
    j.require("the worker committed on its branch", j.wait(
        lambda: git("rev-list", "--count", "main.." + branch).stdout.strip() == "1", 240, 2),
        git("log", "--oneline", "-3", branch).stdout)
    tip = git("rev-parse", branch).stdout.strip()
    j.require("it rests", j.wait(lambda: state(listed(j).get(name)) in ("idle", "done"), 90, 1))

    def select():
        ui.keys("Escape", "2", "/")
        ui.type(name)
        ui.keys("Enter")
        return ui.sees("▸ mission · " + name, timeout=30)

    j.require("the person selects it", select(), ui.screen())
    ui.keys("Space", "a", "k")
    j.require("the window that ends it is there", ui.sees("claude stop", timeout=30), ui.screen())
    time.sleep(1.2)
    ui.keys("y")
    j.require("the worker ended", j.wait(
        lambda: not listed(j).get(name, {}).get("alive", True), 60, 1), listed(j).get(name))
    ui.keys("Escape")
    j.check("while its lead runs, it stays under it",
            listed(j)[name].get("parent") == boss.session_id and "FORMER LEADS" not in ui.screen())

    # ---- the person quits its lead ------------------------------------------------------------------
    boss.pane.keys("Escape")
    boss.pane.type("/exit")
    boss.pane.keys("Enter")
    ended = lambda: not listed(j).get(boss.name, {}).get("alive", False)
    j.require("the lead ended", j.wait(ended, 90, 1), listed(j).get(boss.name))
    # It may have read the report on its worker right before; else the report waits for it.
    j.check("a report on its worker was read before that, or waits for it", j.wait(
        lambda: listed(j).get(boss.name, {}).get("report"), 30), listed(j).get(boss.name))
    # Its session would be resumed some 10 s after the end of the worker's turn.
    j.check("and it is not started again to read it", j.still(ended, 40, 60) and ended()
            and "resumed" not in (listed(j)[boss.name]["report"]["via"] or ""),
            listed(j).get(boss.name))
    ui.keys("Escape", "2")
    j.require("the mission it was all of stays, and its work can be set aside", select()
              and ui.sees("MISSIONS", "space a z", timeout=60), ui.screen())
    for cols, rows in SIZES:
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        time.sleep(0.8)
        j.check("it is there at {}x{}".format(cols, rows),
                ui.sees(name[:12], "space a z"), ui.screen())
        ui.show("what the lead left, {}x{}".format(cols, rows))

    # ---- what keeps it ------------------------------------------------------------------------
    draft = os.path.join(tree, "draft.txt")
    J.write_text(draft, "nobody else has it\n")
    ui.keys("Space", "a", "z")
    j.check("a file nobody else has keeps it, and is said",
            ui.sees("Kept: uncommitted changes", timeout=60), ui.screen())
    ui.show("kept")
    ui.keys("Escape")
    os.remove(draft)
    said = call(j, "worktrees.set_aside", {"path": tree, "tip": tip, "by": found["session_id"]})
    j.check("an agent that asks is refused",
            not said.get("result", {"ok": True})["ok"] and os.path.isdir(tree), said)

    # ---- the person reads it, and says yes ------------------------------------------------------
    j.require("it is selected again", select(), ui.screen())
    ui.keys("Space", "a", "z")
    j.require("the window says what goes and what stays",
              ui.sees("set this work aside?", "1 commit", "which was only that", timeout=60), ui.screen())
    for cols, rows in SIZES:
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        time.sleep(0.8)
        shown = ui.screen()
        j.check("whole at {}x{}".format(cols, rows),
                "git worktree add" in shown and "y set aside" in shown, shown)
        ui.show("set aside? {}x{}".format(cols, rows))
    ui.keys("n")
    j.check("n changes nothing", ui.lacks("set this work aside?") and os.path.isdir(tree))
    ui.keys("Space", "a", "z")
    j.require("asked again", ui.sees("set this work aside?", timeout=60), ui.screen())
    time.sleep(1.2)
    ui.keys("y")
    j.require("the worktree goes", j.wait(lambda: not os.path.isdir(tree), 60, 1), ui.screen())
    j.check("its branch is still at its commit", git("rev-parse", branch).stdout.strip() == tip)
    j.check("and it is said", ui.sees("Set aside the work of", timeout=30), ui.screen())
    ui.show("set aside")
    ui.keys("Escape")
    j.check("its line leaves the list", j.wait(lambda: name not in listed(j), 60, 1),
            listed(j).get(name))
    ui.keys("4")
    j.check("the Journal keeps it", ui.sees("aside", branch[:18], timeout=30), ui.screen())
    ui.show("the Journal")
    said = call(j, "journal.list", {"limit": 20})
    lines = [e["message"] for e in said.get("result", {}).get("entries", []) if e["kind"] == "aside"]
    back = lines[0].split("To take it up again: ")[-1] if lines else ""
    j.require("with the command that brings it back", back.startswith("git worktree add "), lines)
    done = j.run(["sh", "-c", back], cwd=path)
    j.check("which works", done.returncode == 0 and os.path.isfile(
        os.path.join(tree, "trials", name + ".txt")), done.stdout + done.stderr)
    ui.keys("Escape", "1", "q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("set-aside", run, sandbox="alpha", description=__doc__)
