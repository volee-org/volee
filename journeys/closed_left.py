"""A worker a closed mission left is listed under that mission, never on its own.

The person launches a mission (haiku) with no lead; its one worker commits a file. Nobody merges it, and
the mission is closed: its worktree stays, since nothing proves the work landed. The person
looks for that worker: it is not under On their own, `closed (1)` counts its mission, the
filter finds it, and it is a line under **Closed missions** in All. `space a c` on it opens
the window of that mission. Then a release takes the work, moves its file, and is squashed
into the default branch: the worker leaves the list, and its worktree stays. Proved by the
screen and the disk, never by an agent's words.

    python3 journeys/closed_left.py
"""
import json
import os
import time

import journey as J
import worktree_fixture as W
from common import listed, rest_for_good


def section(ui, title, until):
    """The lines of the screen from the heading `title` to the next one of `until`."""
    lines, found = [], False
    for line in ui.screen().split("\n"):
        if found and any(other in line for other in until):
            break
        found = found or title in line
        if found:
            lines.append(line)
    return "\n".join(lines)


def run(j):
    # The forge is a fake `gh`, and `origin` a name that is never fetched: what the
    # sandbox had is given back.
    git = j.sandbox.git
    gh = os.path.join(j.workdir, "bin", "gh")
    W.fake_gh(gh, os.path.join(j.workdir, "gh.log"), 0)
    ref, head = "refs/remotes/origin/main", "refs/remotes/origin/HEAD"
    had = "origin" in git("remote").stdout.split()
    before = git("rev-parse", "--verify", "--quiet", ref).stdout.strip()
    headed = git("symbolic-ref", "--quiet", head).returncode == 0
    if not had:
        git("remote", "add", "origin", "https://github.invalid/journeys/alpha.git")
    git("update-ref", ref, "main")
    if not headed:
        git("symbolic-ref", head, ref)
    try:
        _run(j, gh)
    finally:
        if not headed:
            git("symbolic-ref", "--delete", head)
        git("update-ref", ref, before) if before else git("update-ref", "-d", ref)
        if not had:
            git("remote", "remove", "origin")


def _run(j, gh):
    sandbox, git = j.sandbox.path, j.sandbox.git
    mission, worker = j.prefix + "-m", j.prefix + "-mw"
    branch = "mission/" + mission
    tree = os.path.join(sandbox, ".claude", "worktrees", mission)
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", ui.sees("1 Tree"))
    objective = ('Never release a worker. Launch exactly one worker named {} in the repository {} with this task: '
                 'create the file trials/{}.txt containing ok, run git add trials/{}.txt and '
                 "git commit -m 'feat: add ok'. Nothing else.").format(worker, sandbox, worker, worker)
    made = j.volee("launch", "mission", mission, objective, "--repo", sandbox, "--model", "haiku",
                   "--effort", "low", "--worker-model", "haiku", "--worker-effort", "low")
    j.require("the person launches a mission, with no lead", made.returncode == 0, made.stdout + made.stderr)

    def agents():
        found = listed(j)
        return found if all(n in found for n in (mission, worker)) else None
    found = j.wait(agents, 240, 2)
    j.require("volee lists the coordinator and the worker", found, sorted(listed(j)))
    for name in (mission, worker):
        j.ids.append(found[name]["session_id"])
    j._write_allowed()
    j.require("the worker committed on its branch", j.wait(
        lambda: git("rev-list", "--count", "main.." + branch).stdout.strip() == "1", 240, 2),
        git("log", "--oneline", "-3", branch).stdout)
    rest_for_good(j, "the mission rests for good, its coordinator told of its worker",
                  [mission, worker], [worker])
    done = j.volee("mission", "close", mission)
    j.require("the mission is closed", done.returncode == 0, done.stderr[:600])
    j.require("its worktree stays: nothing proves the work", os.path.isdir(tree), done.stdout[:900])

    # ---- where the person finds it --------------------------------------------------------
    ui.keys("Escape", "2")
    j.require("All has it under the closed missions", ui.sees("CLOSED MISSIONS", timeout=60), ui.screen())
    ui.show("All, after the close")
    alone = section(ui, "ON THEIR OWN", ["CLOSED MISSIONS"])
    j.check("nothing of the mission is on its own", mission not in alone and worker not in alone, alone)
    j.check("the rail counts its mission", ui.sees("closed (1)"), ui.screen())
    ui.keys("/")
    ui.type(worker)
    ui.keys("Enter")
    j.require("the filter finds it, and says what left it",
              ui.sees("left by the mission " + mission), ui.screen())
    for cols, rows in ((80, 24), (100, 30), (190, 50)):
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        time.sleep(0.8)
        shown = section(ui, "CLOSED MISSIONS", ["▸ worker"])
        j.check("it is under Closed missions at {}x{}".format(cols, rows), worker in shown, ui.screen())
        ui.show("All, found, {}x{}".format(cols, rows))
    ui.keys("Space", "a", "c")
    j.check("`space a c` on it is about that mission",
            ui.sees("tidy what " + mission + " left?", timeout=60), ui.screen())
    ui.keys("Escape")
    ui.keys("Escape", "1")
    j.check("the Tree shows it by itself", ui.sees("TREE · ") and worker in section(ui, "TREE · ", ["▸ worker"]), ui.screen())

    # ---- a release takes its work ------------------------------------------------------------
    release(j, gh, branch, worker)
    # The daemon asks the forge again after five minutes, or when it starts.
    j.require("the daemon starts again", j.stop_daemon() and j.start_daemon())
    j.check("once a release has the work, it leaves the list",
            j.wait(lambda: worker not in listed(j), 90, 2), listed(j).get(worker))
    j.check("its worktree and its branch are still there",
            os.path.isdir(tree) and branch in j.sandbox.read_branches(), sorted(j.sandbox.read_branches()))
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


def release(j, gh, branch, worker):
    """A pull request takes `branch`, moves its file, and is squashed into main."""
    path = j.sandbox.path
    tree, name = os.path.join(j.workdir, "release"), j.prefix + "-release"
    W.git(path, "worktree", "add", "-q", "-b", name, tree, branch)
    W.git(tree, "mv", "trials/{}.txt".format(worker), "trials/{}-moved.txt".format(worker))
    W.git(tree, "commit", "-q", "-m", "release")
    head = W.git(tree, "rev-parse", "HEAD")
    W.git(path, "worktree", "remove", tree)
    W.git(path, "merge", "-q", "--squash", name)
    W.git(path, "commit", "-q", "-m", "release (#9)")
    W.git(path, "update-ref", "refs/remotes/origin/main", "main")
    W.write(gh + ".merged", json.dumps([{
        "number": 9, "state": "MERGED", "headRefOid": head, "baseRefName": "main",
        "mergeCommit": {"oid": W.git(path, "rev-parse", "HEAD")}}]))


if __name__ == "__main__":
    J.main("closed-left", run, sandbox="alpha", description=__doc__)
