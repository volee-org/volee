"""Close keeps what only the person may give up: ignored files, programs, unlanded work.

A lead (haiku) starts four missions of one worker each; every worker commits one file on the
branch of its mission (`mission/<name>`) and rests. The journey then does what a person would:
it merges three of the four branches, one of them squashed (the second stays unmerged), puts a
folder `lab/` that git ignores (a line in the repository's `info/exclude`, put back at the end)
in the worktrees of the first and the third, and starts a `sleep` whose directory is inside the
fourth. Mission 1: `volee mission close --dry-run` announces `lab/ (3 files, ...)`; a plain
close keeps that worktree with its files, and the lab goes only with `--remove`, later too.
Mission 2: its worktree stays, for its work did not land; closing it again once the work is
merged takes it away. Mission 3: `close --remove <worktree>` removes the worktree with the lab.
Mission 4: the worktree the `sleep` runs in stays, and the report names the program, which
"seems left". With a worktree goes the branch volee created for it, squashed or merged, and
`git branch <name> <commit>` from the Journal brings it back; the unmerged branch, the one of a
kept worktree and one the journey made itself stay. The journey stops the `sleep` itself.
Proved by the disk, git and the command's own report, never by an agent's words.

    python3 journeys/close_keeps_sensitive.py
"""
import json
import os
import signal
import subprocess
import time

import common as C
import journey as J
import ours
from common import launch, listed, new_lead, rest_for_good, say_done
from worktrees import row_of, select, unfold

FILES = 3


def take_up(ui, mission):
    """In History, `c` on the line of `mission`: the window that takes up what it left."""
    for _ in range(4):
        ui.keys("c")
        if ui.sees("tidy what " + mission + " left?", timeout=10):
            return True
        ui.keys("Escape", "j")
    return False


def run(j):
    sandbox = j.sandbox.path
    lead = j.prefix + "-boss"
    # Its folder, its branch and what names its worktree: the mission's. Its worker is `-w`.
    m1, m2, m3, m4 = missions = [j.prefix + "-m" + n for n in "1234"]
    git = j.sandbox.git

    def tree(mission):
        return os.path.join(sandbox, ".claude", "worktrees", mission)

    def branch_of(mission):
        return "mission/" + mission

    def branches():
        return git("for-each-ref", "--format=%(refname:short)", "refs/heads").stdout.split()
    sleepers = []
    path = os.path.join(sandbox, ".git", "info", "exclude")
    before = J.read_text(path)
    # The folder `lab/` is made ignored through the repository's own exclude file, which
    # every worktree reads; it is put back as it was.
    exclude = open(path, "a", encoding="utf-8")
    try:
        _run(j, sandbox, lead, missions, tree, branch_of, branches, git, sleepers, exclude)
    finally:
        exclude.close()
        if before is None:
            os.remove(path)
        else:
            J.write_text(path, before)
        for process in sleepers:
            if ours.send(process, signal.SIGTERM):
                process.wait(timeout=10)
        # The worktrees and the branches go with the sandbox's own cleanup, once no agent
        # is in them any more, wherever the journey stopped.


def closed_listed(j, mission):
    """The mission leaves `volee mission ls` and shows in `--all`, closed. The listing is the
    daemon's last reading, which can trail the close by a moment: how long is said."""
    started = time.time()

    def closed():
        return (mission not in j.volee("mission", "ls").stdout
                and mission in j.volee("mission", "ls", "--all").stdout)
    ok = j.wait(closed, 30, 0.5)
    j.check("the mission is closed in `volee mission ls --all`", bool(ok),
            (j.volee("mission", "ls").stdout, j.volee("mission", "ls", "--all").stdout))
    j.say("{} listed as closed {:.1f} s after the command returned".format(mission, time.time() - started))


def order(j, mission, sandbox):
    """The one command a lead runs to start a mission with its worker."""
    worker = mission + "-w"
    return ('{} launch mission {} "Never release a worker. Launch exactly one worker named {} in '
            'the repository {} with this task: create the file trials/{}.txt containing ok, run '
            'git add on it and git commit -m \'feat: add ok\'. Nothing else." --repo {} '
            '--model haiku --effort low --worker-model haiku --worker-effort low'
            ).format(j.binary, mission, worker, sandbox, worker, sandbox)


def _run(j, sandbox, lead, missions, tree, branch_of, branches, git, sleepers, exclude):
    m1, m2, m3, m4 = missions
    workers = [m + "-w" for m in missions]
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", C.up(ui))
    task = ("Run exactly these four shell commands, one after the other, then stop and do "
            "nothing else:\n" + "\n".join("{}. {}".format(n + 1, order(j, m, sandbox))
                                          for n, m in enumerate(missions)))
    new_lead(j, ui, lead, task)
    launch(j, ui, lead)

    names = [lead] + missions + workers

    def everyone():
        found = listed(j)
        return found if all(n in found for n in names) else None
    found = j.wait(everyone, 420, 2)
    # Claude Code may list a worker a moment before volee knows whose it is.
    found = j.wait(lambda: (lambda now: now and all(now[n]["mission"] for n in workers) and now)(
        everyone()), 15, 0.5) or found
    j.require("volee lists the lead, four coordinators and four workers", found, sorted(listed(j)))
    for name in names[1:]:
        j.ids.append(found[name]["session_id"])
    j._write_allowed()
    j.require("each worker is in its mission", all(
        found[m + "-w"]["mission"] == m for m in missions), {w: found[w]["mission"] for w in workers})
    j.require("every worker committed on the branch of its mission", j.wait(
        lambda: all(git("rev-list", "--count", "main.." + branch_of(m)).stdout.strip() == "1"
                    for m in missions), 360, 2),
        [git("rev-list", "--count", "main.." + branch_of(m)).stdout.strip() for m in missions])
    rest_for_good(j, "the missions rest for good, their coordinators told of their workers",
                  missions + workers, workers)
    for mission in missions:
        say_done(j, mission)

    # ---- what a person leaves behind -----------------------------------------------
    def lab(mission):
        folder = os.path.join(tree(mission), "lab")
        os.makedirs(folder)
        for number in range(FILES):
            with open(os.path.join(folder, "data-{}.bin".format(number)), "wb") as file:
                file.write(os.urandom(2048))
        return folder
    exclude.write("lab/\n")
    exclude.flush()
    labs = {m1: lab(m1), m3: lab(m3)}

    def clean(mission):
        return subprocess.run(["git", "-C", tree(mission), "status", "--porcelain"],
                              capture_output=True, text=True, check=False, env=j.person).stdout
    j.check("git sees nothing in the worktrees that hold a lab/: it is ignored, the tree clean",
            clean(m1) == "" and clean(m3) == "", (clean(m1), clean(m3)))
    sleeper = subprocess.Popen(["sleep", "600"], cwd=tree(m4), env=j.person)
    sleepers.append(sleeper)
    for mission in (m1, m3, m4):
        if mission == m3:
            git("merge", "--squash", branch_of(mission))
            merged = git("commit", "-m", "chore: squash " + mission)
        else:
            merged = git("merge", "--no-ff", "-m", "chore: merge " + mission, branch_of(mission))
        j.require("the person merged " + mission + " into main", merged.returncode == 0, merged.stderr)
    j.check("the second branch is not merged",
            git("merge-base", "--is-ancestor", branch_of(m2), "main").returncode != 0)

    # ---- mission 1: a lab ------------------------------------------------------------
    dry = j.volee("mission", "close", m1, "--dry-run")
    j.check("--dry-run exits 0 and changes nothing", dry.returncode == 0 and os.path.isdir(tree(m1)),
            dry.stderr[:300])
    j.check("it announces the lab: `lab/ (3 files, ...)`",
            "lab/ ({} files".format(FILES) in dry.stdout, dry.stdout[:900])
    plan = json.loads(j.volee("mission", "close", m1, "--dry-run", "--json").stdout or "{}")
    kept = {k["name"]: k for k in plan.get("kept", [])}
    j.check("the plan keeps the worktree with the lab", m1 in kept and not plan.get("tidied"), sorted(kept))
    j.check("and it names the word that lets the lab go: the worktree's folder",
            (kept.get(m1) or {}).get("consent") == m1, kept.get(m1))
    done = j.volee("mission", "close", m1)
    j.require("`volee mission close` closes the mission", done.returncode == 0, done.stderr[:300])
    j.check("the report says the lab is kept, with its files",
            "Kept the worktree of " + m1 in done.stdout and "lab/ ({} files".format(FILES) in done.stdout,
            done.stdout[:900])
    j.check("the worktree with the lab is still there, with all its files",
            all(os.path.exists(os.path.join(labs[m1], n)) for n in
                ["data-{}.bin".format(i) for i in range(FILES)]))
    j.check("its branch stays with it", branch_of(m1) in branches())
    j.check("the report names the command that takes up what stays",
            "taken up later" in done.stdout and "mission close " + m1 in done.stdout, done.stdout[-600:])
    closed_listed(j, m1)

    # ---- mission 2: work that did not land ----------------------------------------------
    done = j.volee("mission", "close", m2)
    j.require("the second mission closes too", done.returncode == 0, done.stderr[:300])
    j.check("the worktree whose work did not land is still there, with its branch",
            os.path.isdir(tree(m2)) and "Kept the worktree of " + m2 in done.stdout
            and branch_of(m2) in branches(), done.stdout[:900])
    closed_listed(j, m2)

    # ---- both again: what stayed is taken up once its reason is gone -----------------------
    # A closed mission leaves the list with its agents (ADR 0082): the one whose work did not
    # land is in Worktrees, left by its mission, with the reason (ADR 0028).
    w1, w2 = m1 + "-w", m2 + "-w"
    left = j.wait(lambda: w2 not in listed(j) and w1 not in listed(j), 30)
    C.show(ui, "Worktrees")
    j.check("the workers of both closed missions leave the list, and the one whose work did not "
            "land is in Worktrees, left by its mission",
            bool(left) and ui.sees("left by " + m2, timeout=30),
            ({w: listed(j).get(w) for w in (w1, w2)}, ui.screen()[:3000]))
    # The row has the start of the reason: its end is cut when the weight of the folder has come,
    # and the whole of it is read below, where `c` says it.
    j.require("Worktrees lists the worktree with the lab, and says why it stays",
              j.wait(lambda: unfold(ui) or "it holds files git ignores" in row_of(
                  ui, branch_of(m1)), 30),
              ui.screen()[:3000])
    j.check("and the one whose work did not land, with its own reason",
            j.wait(lambda: unfold(ui) or "no proof that its work landed" in row_of(
                ui, branch_of(m2)), 30),
            row_of(ui, branch_of(m2)))
    ui.show("Worktrees, after the closes")
    j.require("the cursor goes to the worktree with the lab", select(ui, branch_of(m1)))
    ui.keys("c")
    j.check("`c` does not remove it, and names the lab",
            ui.sees("Not removed: ", "lab/ ({} files".format(FILES), timeout=10)
            and os.path.isdir(labs[m1]), ui.screen()[-900:])
    C.back(ui)
    # No agent of a closed mission is on the tree to select (ADR 0082): History has it.
    ui.keys("H")
    j.check("History has the mission whose work landed, and its agent is not brought back",
            ui.sees(m1, timeout=30) and w1 not in listed(j), ui.screen())
    j.check("`c` on its line offers to tidy what the mission left, and says that the lab stays",
            take_up(ui, m1) and ui.sees("lab/ ({} files".format(FILES), timeout=60),
            ui.screen()[:3000])
    ui.show("the window that takes up what stayed")
    ui.keys("Escape", "Escape")
    merged = git("merge", "--no-ff", "-m", "chore: merge " + m2, branch_of(m2))
    j.require("the person merges the second branch", merged.returncode == 0, merged.stderr)
    again = j.volee("mission", "close", m2)
    j.check("closing the closed mission again removes the worktree whose work landed since",
            again.returncode == 0 and not os.path.isdir(tree(m2))
            and "is already closed" in again.stdout and "Removed the worktree of: " + m2 in again.stdout,
            again.stdout[:900] + again.stderr[:300])
    j.check("with the branch volee created, and it is said",
            branch_of(m2) not in branches()
            and "Deleted the local branch " + branch_of(m2) in again.stdout, (branches(), again.stdout[:900]))
    again = j.volee("mission", "close", m1)
    j.check("the lab nobody gave up is still kept",
            os.path.isdir(labs[m1]) and "Kept the worktree of " + m1 in again.stdout, again.stdout[:900])
    # The worktree moves to a branch volee did not create, with a base that is said.
    subprocess.run(["git", "-C", tree(m1), "switch", "-q", "-c", "own-" + m1], check=True, env=j.person)
    git("branch", "-u", "main", "own-" + m1)
    again = j.volee("mission", "close", m1, "--remove", m1)
    j.check("`--remove` works after the close too: the lab's worktree goes",
            again.returncode == 0 and not os.path.isdir(tree(m1)), again.stdout[:900] + again.stderr[:300])
    j.check("the branch volee did not create stays", "own-" + m1 in branches(), branches())

    def nothing_left():
        last = j.volee("mission", "close", m1)
        return last.returncode == 0 and "left nothing to tidy" in last.stdout
    j.check("a last close says that nothing is left, and exits 0", j.wait(nothing_left, 30, 1))
    # Its objective names it too.
    every = j.volee("mission", "ls", "--all").stdout
    j.check("the mission is listed once, closed once",
            sum(m1 in line.split()[:2] for line in every.splitlines()) == 1, every)

    # ---- mission 3: a lab given up by name -------------------------------------------------
    rest_for_good(j, "the other missions still rest", [m3, m4, m3 + "-w", m4 + "-w"],
                  [m3 + "-w", m4 + "-w"])
    running = [s.get("name") for s in j.claude_sessions(unfiltered=True)
               if s.get("name") in (m1, m2, w1, w2) and s.get("pid")]
    j.check("no report woke an agent of a closed mission", not running, running)
    dry = j.volee("mission", "close", m3, "--dry-run")
    j.check("the dry run announces the other lab/, and deletes nothing",
            "lab/ ({} files".format(FILES) in dry.stdout and branch_of(m3) in branches(), dry.stdout[:900])
    squashed = git("rev-parse", branch_of(m3)).stdout.strip()
    done = j.volee("mission", "close", m3, "--remove", m3)
    j.require("`close --remove <worktree>` closes the mission", done.returncode == 0, done.stderr[:300])
    j.check("the worktree whose lab the person gave up is removed, and its squashed branch",
            not os.path.isdir(tree(m3)) and branch_of(m3) not in branches()
            and "Removed the worktree of: " + m3 in done.stdout, done.stdout[:900])
    back = "git branch {} {}".format(branch_of(m3), squashed)
    j.check("the report gives the command that brings the branch back, and it does",
            back in done.stdout and git(*back.split()[1:]).returncode == 0
            and git("rev-parse", branch_of(m3)).stdout.strip() == squashed, done.stdout[:900])
    git("branch", "-D", branch_of(m3))

    # ---- mission 4: a program that seems left ------------------------------------------------
    dry = j.volee("mission", "close", m4, "--dry-run")
    plan = json.loads(j.volee("mission", "close", m4, "--dry-run", "--json").stdout or "{}")
    left = [p for p in plan.get("left", []) if p.get("pid") == sleeper.pid]
    j.check("the sleep, started inside a worktree, is under `seems left`: its name, pid, directory",
            bool(left) and left[0].get("name") == "sleep"
            and os.path.realpath(left[0].get("cwd") or "") == os.path.realpath(tree(m4)),
            plan.get("left"))
    j.check("the text says it seems left and that nothing proves it",
            "seems left by the mission, but nothing proves it" in dry.stdout and str(sleeper.pid) in dry.stdout, dry.stdout[:900])
    done = j.volee("mission", "close", m4)
    j.require("the fourth mission closes", done.returncode == 0, done.stderr[:300])
    j.check("the worktree the sleep runs in is kept, and the report names the program",
            os.path.isdir(tree(m4)) and "Kept the worktree of " + m4 in done.stdout
            and "seems left" in done.stdout and str(sleeper.pid) in done.stdout, done.stdout[:900])
    j.check("the sleep still runs: nothing proves that it is the mission's", sleeper.poll() is None)
    j.check("the branch of the kept worktree stays too", branch_of(m4) in branches())
    closed_listed(j, m4)
    ours.send(sleeper, signal.SIGTERM)
    j.check("the journey stops its sleep", j.wait(lambda: sleeper.poll() is not None, 10))

    # ---- what stayed can also go from Worktrees, by keyboard ------------------------------
    C.show(ui, "Worktrees")
    j.require("Worktrees says that the worktree the sleep was in can go",
              j.wait(lambda: unfold(ui) or "can go: merged into main" in row_of(
                  ui, branch_of(m4)), 30),
              ui.screen()[:3000])
    j.require("the cursor goes to its row", select(ui, branch_of(m4)))
    ui.keys("c")
    j.require("`c` asks", ui.sees("remove this worktree?", timeout=5), ui.screen()[-900:])
    time.sleep(1)  # A decision key is ignored for half a second after a window opens.
    ui.keys("y")
    j.check("`y` removes the worktree, and its branch stays",
            j.wait(lambda: not os.path.isdir(tree(m4)), 60) and branch_of(m4) in branches(),
            ui.screen()[:3000])
    ui.keys("Escape")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("close-keeps-sensitive", run, sandbox="alpha", description=__doc__)
