"""Free room: what the worktrees weigh, and the builds of those no agent is in.

A repository of the run's own with four worktrees that hold a `target`. The Worktrees screen says
what is free and what each weighs. `Z` shows the folders and their sizes; `esc` removes nothing.
Then `y`: the build nobody uses goes; the one another worktree links to is not even offered; the
one a program works in stays, with the reason; files git ignores that no tool makes again stay.
With `disk.warn_below` above what is free, the top line says it. No agent is started.

    python3 journeys/free_room.py
"""
import os
import shutil
import signal
import subprocess
import time

import common as C
import journey as J
import ours


def run(j):
    app = j.scratch_repository("app")

    def git(*args):
        done = j.run(["git", "-C", app, *args], env=j.env)
        j.require("git " + args[0], done.returncode == 0, done.stderr)

    J.write_text(os.path.join(app, "Cargo.toml"), "")
    J.write_text(os.path.join(app, ".gitignore"), "target\nnotes\n.claude\n")
    git("add", "-A")
    git("commit", "-qm", "chore: a cargo project")
    trees = {}
    for name in ("free", "linked", "busy", "user", "holds"):
        trees[name] = os.path.join(app, ".claude", "worktrees", name)
        git("worktree", "add", "-q", "-b", name, trees[name])
        if name == "user":
            os.makedirs(os.path.join(trees[name], "deep", "er"))
            os.symlink(os.path.join(trees["linked"], "target"),
                       os.path.join(trees[name], "deep", "er", "cache"))
            continue
        for folder in ("target", "notes"):
            os.makedirs(os.path.join(trees[name], folder))
            with open(os.path.join(trees[name], folder, "blob"), "wb") as file:
                file.write(os.urandom(12_000_000))
    # Someone cloned a repository in this one: it may be the only copy.
    clone = os.path.join(trees["holds"], "target", "deep", "clone")
    os.makedirs(clone)
    j.run(["git", "-C", clone, "init", "-q"], env=j.env)
    # This program was built in the worktree, and runs from another folder.
    server = os.path.join(trees["busy"], "target", "server")
    shutil.copy("/bin/sleep", server)
    j.volee("repos", "add", app)
    j.config("  disk = { warn_below = 1000000 },\n")
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface(cwd=app)
    j.require("the Tree is up", C.up(ui))
    j.check("the top line says that little is free", ui.sees("GB free", timeout=20), ui.screen())
    C.show(ui, "Worktrees")
    j.require("the worktrees are weighed", ui.sees("24M", timeout=30), ui.screen())
    j.check("and the window says what is free", any(
        "worktrees" in line and " free" in line for line in C.inside(ui)), ui.screen())

    for cols, rows in ((80, 24), (100, 30), (190, 50)):
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        time.sleep(0.8)
        j.check("the weights, readable at {}x{}".format(cols, rows), ui.sees("24M"))
        ui.show("the weights, {}x{}".format(cols, rows))
        ui.keys("Z")
        j.check("Z shows what would go at {}x{}".format(cols, rows),
                ui.sees("app free", "target · at most 12"), ui.screen())
        shown = ui.screen()
        j.check("the linked build is not offered", "app linked" not in shown, shown)
        j.check("nor the one that holds a repository", "app holds" not in shown, shown)
        ui.show("what Z shows, {}x{}".format(cols, rows))
        ui.keys("Escape")
    holds = lambda name, folder: os.path.exists(os.path.join(trees[name], folder, "blob"))
    j.check("esc removes nothing", holds("free", "target") and holds("busy", "target"))

    # Words typed in the wrong place: a letter opens the window, another says yes.
    for word in ("Zany", "zany"):
        ui.type(word)
        time.sleep(1)
        ui.show("after the word " + word)
        j.check("the word {} removes nothing".format(word),
                holds("free", "target") and holds("busy", "target"), ui.screen())
        ui.keys("Escape", "Escape")
        C.show(ui, "Worktrees")

    program = subprocess.Popen([server, "600"], cwd="/")
    try:
        ui.keys("Z")
        j.require("Z asks again", ui.sees("y remove them"))
        time.sleep(1)
        ui.keys("y")
        j.require("it says what went and what stayed",
                  ui.sees("Removed target of free", "server (pid", timeout=60), ui.screen())
        ui.show("what came of it")
        j.check("the build nobody uses is gone", not os.path.exists(os.path.join(trees["free"], "target")))
        j.check("the one a program works in stays", holds("busy", "target"))
        j.check("the repository stays", os.path.isdir(os.path.join(clone, ".git")))
        j.check("the one another worktree links to stays", holds("linked", "target"))
        j.check("what no tool makes again stays", all(
            holds(name, "notes") for name in ("free", "linked", "busy")))
    finally:
        ours.send(program, signal.SIGTERM)
        program.wait()
    ui.keys("Escape")
    C.show(ui, "Journal")
    j.check("the journal has it", ui.sees("Removed target of free"), ui.screen())


if __name__ == "__main__":
    J.main("free-room", run, description=__doc__)
