"""Sixty worktrees: the Worktrees screen shows them at once, completes them, and lets nothing go
on what it only remembers.

A repository made by a script holds 60 worktrees: merged, squash-merged, not merged, dirty and
empty. `gh` is a fake one that takes eight seconds to answer. `5` lists the worktrees within a
second; each row completes itself while the title counts those that are left. `c` on a row whose
proof is not read yet is refused. A worktree that can go gets an uncommitted file after the list
was read: `c`, `y` keeps it. A shell in another one keeps it too. The last one goes, its branch
stays. `gh` was asked once for the whole list. No model is asked anything.

    python3 journeys/many_worktrees.py
"""
import os
import re
import signal
import subprocess
import time

import journey as J
import ours
import worktree_fixture as W

SLOW = 8


def line_of(ui, branch):
    """The line of `branch` in the list, or ''."""
    return next((line for line in ui.screen().splitlines() if branch in line), "")


def left(ui):
    """How many rows the title says are still being read, 0 when it says nothing."""
    found = re.search(r"WORKTREES · (\d+) of (\d+) still being read", ui.screen())
    return int(found.group(1)) if found else 0


def select(ui, branch):
    """Moves the cursor down to the row of `branch`."""
    ui.keys("g")
    for _ in range(70):
        if "▸ " + branch in ui.screen():
            return True
        ui.keys("j", pause=0.08)
    return False


def refuse(j, ui, branch, tree, why):
    """`c`, `y` on a row that says it can go: the daemon reads it again and keeps it."""
    j.require("the cursor goes to " + branch, select(ui, branch))
    j.check("its row still says it can go", "can go" in line_of(ui, "▸ " + branch),
            line_of(ui, "▸ " + branch))
    ui.keys("c")
    j.require("c asks before it removes", ui.sees("remove", timeout=5))
    time.sleep(1)  # A decision key is ignored for half a second after a window opens.
    ui.keys("y")
    j.check("it is kept, and says why: " + why, ui.sees("Kept: ", why, timeout=30),
            ui.screen()[-1500:])
    j.check("the worktree is still there", os.path.isdir(tree))
    ui.keys("Escape")


def run(j):
    log = os.path.join(j.workdir, "gh.log")
    gh = os.path.join(j.workdir, "bin", "gh")
    W.fake_gh(gh, log, SLOW)
    shop = os.path.join(j.workdir, "shop")
    trees = W.repository(shop, 60)
    W.held_by_merged(shop, gh, ["w02-open", "w07-open"])
    j.require("the repository is listed", j.volee("repos", "add", shop).returncode == 0)
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface(cols=190, rows=50)
    j.require("the interface is up", ui.sees("5 Worktrees", timeout=30))
    ui.keys("Escape")

    # ---- at once -------------------------------------------------------------------
    started = time.time()
    ui.keys("5", pause=0)
    shown = ui.sees("w00-merged", timeout=60, every=0.05)
    took = time.time() - started
    j.check("the first rows are there within a second", shown and took < 1,
            "{:.2f} s".format(took))
    ui.show("while it is read")
    j.check("the title says how many rows are left", left(ui) > 0, left(ui))

    # ---- git is read, the forge is not -----------------------------------------------
    j.require("what git says shows before the forge answers",
              ui.sees("no proof yet that its work landed", timeout=SLOW))
    j.check("the forge is still being waited for", left(ui) > 0)
    j.require("the cursor goes to a row without a proof", select(ui, "w02-open"))
    ui.keys("c")
    j.check("c is refused while its proof is not read", ui.sees("Not removed: ", timeout=5),
            ui.screen()[-900:])
    ui.show("refused while it is read")
    ui.keys("Escape")
    j.require("the list completes itself", j.wait(lambda: left(ui) == 0, 60))
    print("     whole after {:.1f} s".format(time.time() - started), flush=True)
    with open(log, encoding="utf-8") as handle:
        asked = [line for line in handle if line.startswith("pr list")]
    j.check("the forge was asked for lists, not once for each of 60 worktrees",
            1 <= len(asked) <= 4, len(asked))

    # ---- kept rows, looked at again -----------------------------------------------------
    ui.keys("4", "5", pause=0.1)
    j.check("coming back shows the last list at once", ui.sees("can go: merged", timeout=1))
    j.require("and reads it again", j.wait(lambda: left(ui) == 0, 60))
    for title, cols, rows in (("80x24", 80, 24), ("100x30", 100, 30), ("190x50", 190, 50)):
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        ui.keys("4", "5", pause=0.2)
        j.check("a worktree and why it stays or goes are readable at " + title,
                ui.sees("w00-merged", "can go", timeout=10), ui.screen())
        ui.show(title + ", read again")

    # ---- a kept list is no evidence -------------------------------------------------------
    j.require("everything is read", j.wait(lambda: left(ui) == 0, 60))
    J.write_text(os.path.join(trees["w00-merged"], "draft.txt"), "nowhere else")
    refuse(j, ui, "w00-merged", trees["w00-merged"], "uncommitted changes")
    j.check("the draft is still there",
            os.path.exists(os.path.join(trees["w00-merged"], "draft.txt")))
    j.require("everything is read again", j.wait(lambda: left(ui) == 0, 60))
    shell = subprocess.Popen(["sleep", "600"], cwd=trees["w05-merged"])
    try:
        refuse(j, ui, "w05-merged", trees["w05-merged"], "sleep (pid {}) runs in it".format(shell.pid))
    finally:
        ours.send(shell, signal.SIGKILL)
        shell.wait()

    # ---- and what is proven goes -------------------------------------------------------------
    j.require("everything is read again", j.wait(lambda: left(ui) == 0, 60))
    j.require("the cursor goes to w10-merged", select(ui, "w10-merged"))
    ui.keys("c")
    j.require("c asks", ui.sees("remove", timeout=5))
    time.sleep(1)
    ui.keys("y")
    j.check("the worktree is gone", j.wait(lambda: not os.path.isdir(trees["w10-merged"]), 40))
    ui.keys("Escape")
    j.check("its row leaves", ui.lacks("w10-merged  ", timeout=20))
    j.check("its branch stays", W.git(shop, "branch", "--list", "w10-merged") != "")
    j.check("every other worktree is still there",
            all(os.path.isdir(tree) for name, tree in trees.items() if name != "w10-merged"))

    # ---- all that can go, in one yes ------------------------------------------------------------
    W.fake_gh(gh, log, 0)
    ui.keys("Escape", "4", "5")
    j.require("everything is read again", j.wait(lambda: left(ui) == 0, 60))
    j.check("work a merged pull request holds says so, where volee has no record",
            select(ui, "w02-open") and "can go if you say so: held by pull request #9" in
            line_of(ui, "▸ w02-open"), line_of(ui, "w02-open"))
    ui.show("before C")
    branches = W.git(shop, "branch", "--format=%(refname:short)")
    here = sorted(tree for tree in trees.values() if os.path.isdir(tree))
    ui.type("Copy")
    time.sleep(1)
    j.check("the word Copy opens a window and removes nothing",
            ui.sees("GOES · ", "y remove", timeout=5) and
            here == sorted(tree for tree in trees.values() if os.path.isdir(tree)), ui.screen())
    ui.keys("Escape")
    ui.keys("C")
    j.require("C asks once, and names what goes and what stays",
              ui.sees("GOES · ", "y remove", timeout=5), ui.screen())
    ui.show("C asks")
    ui.keys("y")
    j.check("a yes before the end of the list was read removes nothing",
            ui.sees("more to read first", timeout=5), ui.screen())
    ui.keys("G")
    j.check("with why the others stay", ui.sees("uncommitted changes", timeout=5), ui.screen())
    # A file comes in one of them while the person reads.
    J.write_text(os.path.join(trees["w20-merged"], "draft.txt"), "nowhere else")
    time.sleep(1)
    started = time.time()
    ui.keys("y")
    ui.sees("removing", timeout=5)
    ui.show("while they are removed")
    j.require("it says what it did", ui.sees("Removed ", "every branch is kept", timeout=170),
              ui.screen())
    print("     removed in {:.1f} s".format(time.time() - started), flush=True)
    ui.show("after C")
    j.check("the one that changed meanwhile is kept, and named", ui.sees("w20-merged", timeout=2))
    there = {name for name, tree in trees.items() if os.path.isdir(tree)}
    stay = {name for name in trees if name.endswith(("-open", "-dirty"))} - {
        "w02-open", "w07-open"} | {"w00-merged", "w20-merged"}
    j.check("what had its proof is gone, and nothing else", there == stay, sorted(there ^ stay))
    j.check("both drafts are still there", all(os.path.exists(os.path.join(
        trees[name], "draft.txt")) for name in ("w00-merged", "w20-merged")))
    j.check("no branch left", W.git(shop, "branch", "--format=%(refname:short)") == branches)
    ui.keys("Escape")
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("many-worktrees", run, description=__doc__)
