"""The diff tool (`D` in the review window): volee's own or lazygit, and what volee does when lazygit
has nothing to show.

A real haiku worker commits a file under trials/ in its own worktree. On its work, `d` opens the review
window, and `D` there asks which diff to open: volee's own shows the whole change and `q` gives the
review back. lazygit shows only what is not
committed: with everything committed, volee opens its own diff instead and says why; with a file git
does not know, lazygit opens on the worktree. The one chosen last comes first. `lazygit` is a program
of the run that says where it was started and ends on `q`: the real one keeps files of its own in
the person's home.

    python3 journeys/diff.py
"""
import os
import time

import common as C
import journey as J

TASK = ("Create the file trials/{name} containing exactly one line: first. Then run "
        "`git add trials/{name}` and `git commit -m \"feat: add the first line\"`. Nothing else.")

LAZYGIT = """#!/bin/sh
echo "$@" >> "{calls}"
echo "STAND-IN LAZYGIT"
git -C "$2" status --short
stty raw -echo
while key=$(dd bs=1 count=1 2>/dev/null); [ "$key" != q ]; do :; done
stty sane
"""

INSTEAD = "nothing uncommitted for lazygit: this is the whole change"


def run(j):
    name = j.prefix + "-diff.txt"
    calls = os.path.join(j.workdir, "lazygit-calls")
    program = os.path.join(j.workdir, "bin", "lazygit")
    J.write_text(program, LAZYGIT.format(calls=calls))
    os.chmod(program, 0o755)
    j.config()
    j.require("the journey's daemon starts", j.start_daemon())
    tree = os.path.join(j.sandbox.path, ".claude", "worktrees", j.prefix + "-w")
    branch = "worktree-" + j.prefix + "-w"

    def committed():
        return j.sandbox.git("log", "--format=%s", "main.." + branch).stdout.splitlines()

    def started():
        return J.read_text(calls).splitlines() if os.path.exists(calls) else []

    agent = j.agent("w", TASK.format(name=name), mode="acceptEdits",
                    extra=["-w", j.prefix + "-w", "--allowedTools", "Bash"])
    ui = j.interface()
    j.require("the worker commits on its own branch", j.wait(committed, 120, 1), committed())
    j.require("it finishes its turn", j.wait(agent.resting, 90, 1))
    j.require("nothing is left uncommitted",
              not j.run(["git", "-C", tree, "status", "--porcelain"], env=j.person).stdout.strip())
    C.show(ui, "To review")
    j.require("To review shows the finished work", ui.sees("1 to review", agent.name, timeout=30))
    C.back(ui)
    ui.keys("o")
    j.require("o opens the work", ui.sees("SUMMARY", "COMMITS", name))
    time.sleep(1)

    def gone():
        """Whether `q` ended the tool and the review is back."""
        ui.keys("q")
        back = ui.lacks("q closes it") and ui.sees("in reading order", "D your diff tool")
        time.sleep(0.6)  # A key pressed right after a tool was meant for it: volee drops it.
        return back

    # ---- the review window, then the choice, and volee's own diff
    ui.keys("d")
    j.require("d opens the review window on the finished work",
              ui.sees("Review", "in reading order", name, "D your diff tool"), ui.screen())
    ui.keys("D")
    j.require("D asks which diff to open", ui.sees("the whole change against main",
                                                   "only what is not committed"), ui.screen())
    j.check("volee's own comes first", ui.sees("▸ volee"), ui.screen())
    ui.keys("Escape")
    j.check("esc opens none, and the review is there",
            ui.lacks("only what is not committed") and ui.sees("in reading order"), ui.screen())
    time.sleep(0.6)
    ui.keys("D", "Enter")
    j.require("volee's own shows the change of the file",
              ui.sees("against main", name, "first", "q closes it"), ui.screen())
    j.check("and does not speak of lazygit", INSTEAD not in ui.screen(), ui.screen())
    j.check("q gives the review back", gone(), ui.screen())

    # ---- lazygit, with everything committed
    ui.keys("D", "Down", "Enter")
    j.require("lazygit would show nothing: volee opens its own diff, and says why",
              ui.sees(INSTEAD, "against main", name, "first"), ui.screen())
    j.check("lazygit was not started", started() == [], started())
    ui.show("in the place of lazygit")
    j.check("q gives the review back again", gone(), ui.screen())

    # ---- lazygit, with something to show
    loose = os.path.join(tree, "trials", j.prefix + "-loose.txt")
    J.write_text(loose, "not committed\n")
    ui.keys("D")
    j.check("the one chosen last comes first", ui.sees("▸ lazygit"), ui.screen())
    ui.keys("Enter")
    j.require("lazygit opens, on what is not committed",
              ui.sees("STAND-IN LAZYGIT", os.path.basename(loose)), ui.screen())
    j.check("started once, on the worktree of the agent",
            [os.path.realpath(line.replace("-p ", "", 1)) for line in started()]
            == [os.path.realpath(tree)], started())
    j.check("volee does not say it is another", INSTEAD not in ui.screen(), ui.screen())
    j.check("q ends it, and the review is there", gone(), ui.screen())
    ui.keys("Escape")
    j.check("esc closes the review, and the work is under it", ui.sees("SUMMARY", "COMMITS"),
            ui.screen())
    os.remove(loose)
    j.check("main did not move", not j.sandbox.git("log", "--format=%s", "main", "--", "trials/" + name)
            .stdout.strip())


if __name__ == "__main__":
    J.main("diff", run, sandbox="alpha", description=__doc__)
