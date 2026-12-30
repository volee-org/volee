"""The person closes a mission and decides what becomes of each work nothing proves (ADR 0058).

The person launches a mission (haiku) whose coordinator launches nobody, then three workers
of it; each commits a file. The first works on the branch of the mission. The work of the
second is carried there by hand, with a change: no diff finds it any more. Nobody has the
third's. The person closes the mission by keyboard: the window lists the three, each staying
unless they say otherwise, and offers the deduction for the second only. They agree to it, set
the third aside and touch nothing of the first. The mission closes: the first keeps its
worktree, under the closed mission; the two others lose theirs, their branches stay at their
commits, and the command of the Journal brings one back. Proved by the screen, git and the disk.

    python3 journeys/close_decisions.py
"""
import os
import time

import common as C
import journey as J
import worktree_fixture as W
from common import listed, rest_for_good
from mission_branch import journal
from worktrees import row_of, unfold

SIZES = ((80, 24), (100, 30), (190, 50))


def left_by(ui, mission):
    """What the Worktrees window shows under the heading `left by <mission>`, up to the next
    heading."""
    under, found = [], False
    for line in C.inside(ui):
        if "▾" in line:
            found = "left by " + mission in line
        elif found:
            under.append(line.strip())
    return "\n".join(under)


def run(j):
    path, git = j.sandbox.path, j.sandbox.git
    mission = j.prefix + "-m"
    names = [j.prefix + "-" + n for n in ("stay", "taken", "drop")]
    stay, taken, drop = names
    place = lambda name: os.path.join(path, ".claude", "worktrees", name)
    shared, branch = place(mission), "mission/" + mission
    # The forge answers that nothing is merged.
    W.fake_gh(os.path.join(j.workdir, "bin", "gh"), os.path.join(j.workdir, "gh.log"), 0)
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", C.up(ui))
    made = j.volee("launch", "mission", mission,
                   "Launch nobody and change nothing: the person launches the workers. Reply with the "
                   "single word ready, now and to every report.",
                   "--repo", path, "--model", "haiku", "--effort", "low")
    j.require("the person launches a mission", made.returncode == 0, made.stdout + made.stderr)
    j.require("volee lists its coordinator", j.wait(lambda: mission in listed(j), 120, 2))
    j.ids.append(listed(j)[mission]["session_id"])
    for name in names:
        task = ("Create the file trials/{0}.txt containing ok, run git add trials/{0}.txt and "
                "git commit -m 'feat: add {0}'. Do not deliver. Nothing else.").format(name)
        made = j.volee("launch", "worker", path, name, task, "--mission", mission,
                       "--model", "haiku", "--effort", "low")
        j.require("and its worker " + name, made.returncode == 0, made.stdout + made.stderr)
        j.require("which is listed", j.wait(lambda: name in listed(j), 120, 2), sorted(listed(j)))
        j.ids.append(listed(j)[name]["session_id"])
    j._write_allowed()
    j.check("the first is on the branch of the mission, the others beside it",
            os.path.isdir(shared) and not os.path.isdir(place(stay))
            and all(os.path.isdir(place(n)) for n in (taken, drop)))
    mine = {stay: branch, taken: "worktree-" + taken, drop: "worktree-" + drop}
    for name, on in mine.items():
        j.require("{} committed".format(name), j.wait(
            lambda: "feat: add " + name in git("log", "--format=%s", "main.." + on).stdout, 240, 2),
            git("log", "--oneline", "-3", on).stdout)
    rest_for_good(j, "the mission rests for good", [mission] + names, names)

    # ---- the second's work is carried into the mission's branch, and changed in part ----------
    text = os.path.join("trials", taken + ".txt")
    J.write_text(os.path.join(place(taken), text), "the first line\nthe second line\n")
    git("-C", place(taken), "commit", "-q", "-a", "--amend", "--no-edit")
    picked = git("-C", shared, "cherry-pick", mine[taken])
    j.require("its work is carried", picked.returncode == 0, picked.stderr)
    J.write_text(os.path.join(shared, text), "the first line\nwritten another way\n")
    git("-C", shared, "commit", "-q", "-a", "--amend", "--no-edit")
    tips = {name: git("rev-parse", on).stdout.strip() for name, on in mine.items()}

    # ---- the window ---------------------------------------------------------------------------
    def ask():
        ui.keys("Escape")
        j.require("the mission is selected", C.find(ui, mission), ui.screen())
        ui.keys("Space", "a", "c")
        return ui.sees("close mission", "stays, in Worktrees", timeout=60)
    j.require("the window lists what nothing proves", ask(), ui.screen())
    for cols, rows in SIZES:
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        time.sleep(0.8)
        shown = ui.screen()
        j.check("the choice and the keys are there at {}x{}".format(cols, rows),
                "▸ stays, in Worktrees" in shown and "tab what becomes of each" in shown
                and "enter close" in shown.replace("↵", "enter"), shown)
        ui.show("closing, {}x{}".format(cols, rows))

    def on(name):
        """The keys go to `name`, whichever its place is in the window."""
        for _ in names:
            ui.keys("Up")
        for _ in names:
            lines = ui.screen().split("\n")
            at = next((i for i, line in enumerate(lines) if "▸ " in line and (
                "stays, in Worktrees" in line or "remove its worktree" in line)), 0)
            why = next((line for line in reversed(lines[:at]) if ": no proof" in line), "")
            if name + ": no proof" in why:
                return True
            ui.keys("Down")
        return False
    j.require("the keys go to the second", on(taken), ui.screen())
    ui.keys("Tab")
    j.require("volee deduced who went on with it, and says that it deduced it",
              ui.sees("▸ remove its worktree: taken over (deduced) by"), ui.screen())
    j.require("the keys go to the third", on(drop), ui.screen())
    ui.keys("Tab")
    j.require("nobody has the third's: it can be set aside", ui.sees("▸ set aside"), ui.screen())
    ui.show("decided")
    time.sleep(1.2)
    ui.keys("Enter")

    # ---- what became of each --------------------------------------------------------------------
    j.require("the mission is closed", j.wait(lambda: journal(j, "close"), 120, 1), ui.screen())
    j.require("both worktrees went", j.wait(
        lambda: not any(os.path.isdir(place(n)) for n in (taken, drop)), 120, 1), ui.screen())
    ui.show("closed")
    j.check("the first keeps its worktree", os.path.isdir(shared))
    j.check("every branch is at its commit", all(
        git("rev-parse", on).stdout.strip() == tips[name] for name, on in mine.items()))
    said = journal(j, "aside")
    j.check("the Journal says who took the one over, and that the other was set aside",
            len(said) == 2 and sum("taken over (" in line for line in said) == 1, said)
    # The interface says once who the mission left (ADR 0082): only who Worktrees has under
    # left by. The one dropped is not: its worktree went and its work was set aside. The one
    # taken over is neither wanted nor refused: the window follows the last directory of an
    # agent (`cwd`), not its folder, so it is named only if it last stood under the worktree
    # of the mission, which no rule makes sure.
    if not ui.sees("It left ", timeout=30):
        ui.keys("Escape")  # The report of the close was still over it.
    j.require("the interface says once who the closed mission left",
              ui.sees(mission + " is closed", "It left ", "Nothing is lost", timeout=60), ui.screen())
    told = next((line for line in ui.screen().split("\n") if "It left " in line), "")
    j.check("it names the first, and not the one dropped",
            stay in told and drop not in told, told)
    ui.show("what the mission left, said once")
    ui.keys("Escape", "Escape")
    C.to_list(ui)
    # A closed mission leaves the list with its agents (ADR 0082): the one that stays is in
    # Worktrees, left by it.
    gone = j.wait(lambda: not any(n in listed(j) for n in names), 60, 1)
    C.show(ui, "Worktrees")
    j.check("the three left the list, and the first is in Worktrees, left by the closed mission",
            bool(gone) and j.wait(lambda: unfold(ui) or mine[stay][:24] in left_by(ui, mission), 30),
            (sorted(listed(j)), ui.screen()))
    j.check("the two others are not in Worktrees: the one taken over and the one dropped",
            row_of(ui, mine[taken]) == "" and row_of(ui, mine[drop]) == "",
            (row_of(ui, mine[taken]), row_of(ui, mine[drop])))
    C.back(ui)
    j.check("the worker that started from the mission's branch is not said to have taken it over",
            "taken over" not in ui.screen(), ui.screen())
    for cols, rows in SIZES:
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        time.sleep(0.8)
        ui.show("after, {}x{}".format(cols, rows))
    again = j.volee("resume")
    j.check("none of them is proposed to resume", not any(n in again.stdout for n in names),
            again.stdout)
    back = git("worktree", "add", place(drop), mine[drop])
    j.check("the third comes back whole", back.returncode == 0
            and os.path.isfile(os.path.join(place(drop), "trials", drop + ".txt")), back.stderr)
    git("worktree", "remove", place(drop))
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("close-decisions", run, sandbox="alpha", description=__doc__)
