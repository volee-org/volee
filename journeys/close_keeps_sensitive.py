"""Close keeps what only the person may give up: ignored files, programs, unlanded work.

A lead (haiku) starts two missions of two workers each; every worker commits one file and
rests. The journey then does what a person would: it merges three of the four branches,
one of them squashed
(the fourth stays unmerged), puts a folder `lab/` that git ignores (a line in the
repository's `info/exclude`, put back at the end) in two worktrees, and starts a `sleep` whose directory is inside a third.
Mission 1: `volee mission close --dry-run` announces `lab/ (3 files, ...)`; a plain close
keeps that worktree with its files, and keeps the worktree of the worker whose work is not
merged. Closing mission 1 again takes up what stayed: the unmerged work, once merged, goes,
and the lab goes only with `--remove`; a last close says that nothing is left. Mission 2: the dry run announces the other `lab/` and the `sleep`, which "seems
left"; `close --remove <worktree>` removes the worktree with the lab, and keeps the one the
`sleep` runs in, naming the program. With a worktree goes the branch volee created for it, squashed or
merged, and `git branch <name> <commit>` from the Journal brings it back; the unmerged
branch, the one of a kept worktree and one the journey made itself stay. The journey stops the `sleep`
itself. Proved by the disk, git and the command's own report, never by an agent's words.

    python3 journeys/close_keeps_sensitive.py
"""
import json
import os
import signal
import subprocess
import time

import journey as J
from common import launch, listed, new_lead, rest_for_good
from worktrees import row_of, select, unfold

FILES = 3


def run(j):
    sandbox = j.sandbox.path
    lead = j.prefix + "-boss"
    m1, m2 = j.prefix + "-ma", j.prefix + "-mb"
    w1, w2, w3, w4 = (j.prefix + "-w" + n for n in "1234")
    workers = [w1, w2, w3, w4]
    git = j.sandbox.git

    def tree(worker):
        return os.path.join(sandbox, ".claude", "worktrees", worker)

    def branch_of(worker):
        return "worktree-" + worker

    def branches():
        return git("for-each-ref", "--format=%(refname:short)", "refs/heads").stdout.split()
    sleepers = []
    path = os.path.join(sandbox, ".git", "info", "exclude")
    before = J.read_text(path)
    # The folder `lab/` is made ignored through the repository's own exclude file, which
    # every worktree reads; it is put back as it was.
    exclude = open(path, "a", encoding="utf-8")
    try:
        _run(j, sandbox, lead, m1, m2, w1, w2, w3, w4, workers, tree, branch_of, branches, git,
             sleepers, exclude)
    finally:
        exclude.close()
        if before is None:
            os.remove(path)
        else:
            J.write_text(path, before)
        for process in sleepers:
            if process.poll() is None:
                process.send_signal(signal.SIGTERM)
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


def order(j, mission, names, sandbox):
    """The one command a lead runs to start a mission with these workers."""
    tasks = " and ".join(names)
    return ('{} launch mission {} "Launch exactly {} workers, one each named {} in the '
            'repository {}. Each one\'s task: create the file trials/<its name>.txt containing '
            'ok, run git add on it and git commit -m \'feat: add ok\'. Nothing else." --repo {} '
            '--model haiku --effort low --worker-model haiku --worker-effort low'
            ).format(j.binary, mission, len(names), tasks, sandbox, sandbox)


def _run(j, sandbox, lead, m1, m2, w1, w2, w3, w4, workers, tree, branch_of, branches, git, sleepers,
         exclude):
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", ui.sees("1 Tree"))
    task = ("Run exactly these two shell commands, one after the other, then stop and do "
            "nothing else:\n1. " + order(j, m1, [w1, w2], sandbox) + "\n2. "
            + order(j, m2, [w3, w4], sandbox))
    new_lead(j, ui, lead, task)
    launch(j, ui, lead)

    names = [lead, m1, m2] + workers

    def everyone():
        found = listed(j)
        return found if all(n in found for n in names) else None
    found = j.wait(everyone, 360, 2)
    j.require("volee lists the lead, two coordinators and four workers", found, sorted(listed(j)))
    for name in names[1:]:
        j.ids.append(found[name]["session_id"])
    j._write_allowed()
    j.require("the two missions are the lead's and each has its two workers",
              found[w1]["mission"] == found[w2]["mission"] == m1
              and found[w3]["mission"] == found[w4]["mission"] == m2,
              {w: found[w]["mission"] for w in workers})
    j.require("every worker committed on its branch", j.wait(
        lambda: all(git("rev-list", "--count", "main.." + branch_of(w)).stdout.strip() == "1"
                    for w in workers), 360, 2),
        [git("rev-list", "--count", "main.." + branch_of(w)).stdout.strip() for w in workers])
    rest_for_good(j, "the missions rest for good, their coordinators told of their workers",
                  [m1, m2] + workers, workers)

    # ---- what a person leaves behind -----------------------------------------------
    def lab(worker):
        folder = os.path.join(tree(worker), "lab")
        os.makedirs(folder)
        for number in range(FILES):
            with open(os.path.join(folder, "data-{}.bin".format(number)), "wb") as file:
                file.write(os.urandom(2048))
        return folder
    exclude.write("lab/\n")
    exclude.flush()
    labs = {w1: lab(w1), w3: lab(w3)}

    def clean(worker):
        return subprocess.run(["git", "-C", tree(worker), "status", "--porcelain"],
                              capture_output=True, text=True, check=False, env=j.person).stdout
    j.check("git sees nothing in the worktrees that hold a lab/: it is ignored, the tree clean",
            clean(w1) == "" and clean(w3) == "", (clean(w1), clean(w3)))
    sleeper = subprocess.Popen(["sleep", "600"], cwd=tree(w4), env=j.person)
    sleepers.append(sleeper)
    for worker in (w1, w3, w4):
        if worker == w3:
            git("merge", "--squash", branch_of(worker))
            merged = git("commit", "-m", "chore: squash " + worker)
        else:
            merged = git("merge", "--no-ff", "-m", "chore: merge " + worker, branch_of(worker))
        j.require("the person merged " + worker + " into main", merged.returncode == 0, merged.stderr)
    j.check("the fourth branch is not merged",
            git("merge-base", "--is-ancestor", branch_of(w2), "main").returncode != 0)

    # ---- mission 1: a lab, and work that did not land --------------------------------
    dry = j.volee("mission", "close", m1, "--dry-run")
    j.check("--dry-run exits 0 and changes nothing", dry.returncode == 0 and os.path.isdir(tree(w1))
            and os.path.isdir(tree(w2)), dry.stderr[:300])
    j.check("it announces the lab: `lab/ (3 files, ...)`",
            "lab/ ({} files".format(FILES) in dry.stdout, dry.stdout[:900])
    plan = json.loads(j.volee("mission", "close", m1, "--dry-run", "--json").stdout or "{}")
    kept = {k["name"]: k for k in plan.get("kept", [])}
    j.check("the plan keeps the worktree with the lab, and the one whose work did not land",
            w1 in kept and w2 in kept and not plan.get("tidied"), sorted(kept))
    j.check("and it names the word that lets the lab go: the worktree's folder",
            (kept.get(w1) or {}).get("consent") == w1, kept.get(w1))
    done = j.volee("mission", "close", m1)
    j.require("`volee mission close` closes the mission", done.returncode == 0, done.stderr[:300])
    j.check("the report says the lab is kept, with its files",
            "Kept the worktree of " + w1 in done.stdout and "lab/ ({} files".format(FILES) in done.stdout,
            done.stdout[:900])
    j.check("the worktree with the lab is still there, with all its files",
            all(os.path.exists(os.path.join(labs[w1], n)) for n in
                ["data-{}.bin".format(i) for i in range(FILES)]))
    j.check("the worktree whose work did not land is still there",
            os.path.isdir(tree(w2)) and "Kept the worktree of " + w2 in done.stdout, done.stdout[:900])
    j.check("the branches of the kept worktrees stay",
            branch_of(w1) in branches() and branch_of(w2) in branches())
    closed_listed(j, m1)

    # ---- mission 1 again: what stayed is taken up once its reason is gone ----------------
    j.check("the report names the command that takes up what stays",
            "taken up later" in done.stdout and "mission close " + m1 in done.stdout, done.stdout[-600:])
    # Its work is still to read, so its agent stays; the other's landed, so its agent leaves
    # the list, and its worktree stays in Worktrees with the reason (ADR 0028).
    left = j.wait(lambda: listed(j).get(w2, {}).get("left_by") == m1 and w1 not in listed(j), 30)
    j.check("the worker whose work did not land stays listed as left by the mission, the one whose "
            "work landed leaves the list", bool(left), {w: listed(j).get(w) for w in (w1, w2)})
    ui.keys("5")
    j.require("Worktrees lists the worktree with the lab, and says why it stays",
              j.wait(lambda: unfold(ui) or "lab/ ({} files".format(FILES) in row_of(
                  ui, branch_of(w1)), 30),
              ui.screen()[:3000])
    j.check("and the one whose work did not land, with its own reason",
            j.wait(lambda: "no proof that its work landed" in row_of(ui, branch_of(w2)), 30),
            row_of(ui, branch_of(w2)))
    ui.show("Worktrees, after the close")
    j.require("the cursor goes to the worktree with the lab", select(ui, branch_of(w1)))
    ui.keys("c")
    j.check("`c` does not remove it, and names the lab",
            ui.sees("Not removed: ", "lab/ ({} files".format(FILES), timeout=10)
            and os.path.isdir(labs[w1]), ui.screen()[-900:])
    ui.keys("1", ".")
    ui.keys("/")
    ui.type(w1)
    ui.keys("Enter")
    j.check("`.` brings back the agent whose work landed", ui.sees("▸ worker · " + w1), ui.screen()[:3000])
    ui.keys("Space", "a", "c")
    j.check("`space a c` on it offers to tidy what the mission left, and says that the lab stays",
            ui.sees("tidy what " + m1 + " left?", "lab/ ({} files".format(FILES), timeout=60),
            ui.screen()[:3000])
    ui.show("the window that takes up what stayed")
    ui.keys("Escape", "Escape", ".")
    merged = git("merge", "--no-ff", "-m", "chore: merge " + w2, branch_of(w2))
    j.require("the person merges the fourth branch", merged.returncode == 0, merged.stderr)
    # The worktree moves to a branch volee did not create, with a base that is said.
    subprocess.run(["git", "-C", tree(w2), "switch", "-q", "-c", "own-" + w2], check=True, env=j.person)
    git("branch", "-u", "main", "own-" + w2)
    again = j.volee("mission", "close", m1)
    j.check("closing the closed mission again removes the worktree whose work landed since",
            again.returncode == 0 and not os.path.isdir(tree(w2))
            and "is already closed" in again.stdout and "Removed the worktree of: " + w2 in again.stdout,
            again.stdout[:900] + again.stderr[:300])
    j.check("the branch volee created goes, the one it did not create stays, and both are said",
            branch_of(w2) not in branches() and "own-" + w2 in branches()
            and "Deleted the local branch " + branch_of(w2) in again.stdout
            and "Kept the branch own-" + w2 in again.stdout, (branches(), again.stdout[:900]))
    j.check("and still keeps the lab nobody gave up",
            os.path.isdir(labs[w1]) and "Kept the worktree of " + w1 in again.stdout, again.stdout[:900])
    again = j.volee("mission", "close", m1, "--remove", w1)
    j.check("`--remove` works after the close too: the lab's worktree goes",
            again.returncode == 0 and not os.path.isdir(tree(w1)), again.stdout[:900] + again.stderr[:300])

    def nothing_left():
        last = j.volee("mission", "close", m1)
        return last.returncode == 0 and "left nothing to tidy" in last.stdout
    j.check("a last close says that nothing is left, and exits 0", j.wait(nothing_left, 30, 1))
    j.check("the mission is listed once, closed once",
            j.volee("mission", "ls", "--all").stdout.count(m1) == 1, j.volee("mission", "ls", "--all").stdout)

    # ---- mission 2: a lab given up by name, a program that seems left --------------------
    rest_for_good(j, "the second mission still rests", [m2, w3, w4], [w3, w4])
    running = [s.get("name") for s in j.claude_sessions(unfiltered=True)
               if s.get("name") in (m1, w1, w2) and s.get("pid")]
    j.check("no report woke an agent of the closed mission", not running, running)
    dry = j.volee("mission", "close", m2, "--dry-run")
    j.check("the dry run announces the other lab/", "lab/ ({} files".format(FILES) in dry.stdout,
            dry.stdout[:900])
    plan = json.loads(j.volee("mission", "close", m2, "--dry-run", "--json").stdout or "{}")
    left = [p for p in plan.get("left", []) if p.get("pid") == sleeper.pid]
    j.check("and the sleep, started inside a worktree, is under `seems left`: its name, pid, directory",
            bool(left) and left[0].get("name") == "sleep"
            and os.path.realpath(left[0].get("cwd") or "") == os.path.realpath(tree(w4)),
            plan.get("left"))
    j.check("the text says it seems left and that nothing proves it",
            "seems left by the mission, but nothing proves it" in dry.stdout and str(sleeper.pid) in dry.stdout, dry.stdout[:900])
    plain = json.loads(j.volee("mission", "close", m2, "--dry-run", "--json").stdout or "{}")
    j.check("a plain close would keep the lab: no worktree to remove but the sleep's is a keeper too",
            w3 in {k["name"] for k in plain.get("kept", [])}, plain.get("kept"))
    j.check("the dry run deletes nothing", branch_of(w3) in branches())
    squashed = git("rev-parse", branch_of(w3)).stdout.strip()
    done = j.volee("mission", "close", m2, "--remove", w3)
    j.require("`close --remove <worktree>` closes the mission", done.returncode == 0, done.stderr[:300])
    j.check("the worktree whose lab the person gave up is removed, and its squashed branch",
            not os.path.isdir(tree(w3)) and branch_of(w3) not in branches()
            and "Removed the worktree of: " + w3 in done.stdout, done.stdout[:900])
    back = "git branch {} {}".format(branch_of(w3), squashed)
    j.check("the report gives the command that brings the branch back, and it does",
            back in done.stdout and git(*back.split()[1:]).returncode == 0
            and git("rev-parse", branch_of(w3)).stdout.strip() == squashed, done.stdout[:900])
    git("branch", "-D", branch_of(w3))
    j.check("the worktree the sleep runs in is kept, and the report names the program",
            os.path.isdir(tree(w4)) and "Kept the worktree of " + w4 in done.stdout
            and "seems left" in done.stdout and str(sleeper.pid) in done.stdout, done.stdout[:900])
    j.check("the sleep still runs: nothing proves that it is the mission's", sleeper.poll() is None)
    j.check("the branch of the kept worktree stays too", branch_of(w4) in branches())
    closed_listed(j, m2)
    sleeper.send_signal(signal.SIGTERM)
    j.check("the journey stops its sleep", j.wait(lambda: sleeper.poll() is not None, 10))

    # ---- what stayed can also go from Worktrees, by keyboard ------------------------------
    ui.keys("5")
    j.require("Worktrees says that the worktree the sleep was in can go",
              j.wait(lambda: unfold(ui) or "can go: merged into main" in row_of(
                  ui, branch_of(w4)), 30),
              ui.screen()[:3000])
    j.require("the cursor goes to its row", select(ui, branch_of(w4)))
    ui.keys("c")
    j.require("`c` asks", ui.sees("remove", timeout=5), ui.screen()[-900:])
    time.sleep(1)  # A decision key is ignored for half a second after a window opens.
    ui.keys("y")
    j.check("`y` removes the worktree, and its branch stays",
            j.wait(lambda: not os.path.isdir(tree(w4)), 60) and branch_of(w4) in branches(),
            ui.screen()[:3000])
    ui.keys("Escape", "1")
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("close-keeps-sensitive", run, sandbox="alpha", description=__doc__)
